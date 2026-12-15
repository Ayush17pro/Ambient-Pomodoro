//! The audio engine: one output stream, a real-time mixer, lock-free control.
//!
//! The UI never locks the audio thread. Volumes live in atomics and one-shot
//! chimes travel through a channel, so moving a slider cannot glitch playback.

use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::sync::mpsc::{self, Receiver, Sender};
use std::sync::Arc;
use std::thread::{self, JoinHandle};
use std::time::Duration;

use super::dsp::{BrownNoise, LightRain, NoteKind, Voice};
use super::sample::{rain_on_leaves, SampleLoop};

pub const TRACKS: usize = 3;
pub const TRACK_NAMES: [&str; TRACKS] = ["Light Rain", "Rain on Leaves", "Brown Noise"];

#[derive(Clone, Copy, Debug)]
enum Command {
    Chime(NoteKind),
}

#[inline]
fn load_f32(slot: &AtomicU32) -> f32 {
    f32::from_bits(slot.load(Ordering::Relaxed))
}

/// Values shared between the UI thread and the audio callback.
pub struct Shared {
    pub playing: AtomicBool,
    pub master: AtomicU32,
    pub track_on: [AtomicBool; TRACKS],
    pub track_vol: [AtomicU32; TRACKS],
    pub notes_on: AtomicBool,
    pub notes_vol: AtomicU32,
    pub note_enabled: [AtomicBool; 4],
    /// Highest absolute sample of the last rendered buffer, for diagnostics.
    pub peak: AtomicU32,
}

impl Shared {
    fn new() -> Self {
        Self {
            playing: AtomicBool::new(false),
            master: AtomicU32::new(0.7f32.to_bits()),
            track_on: [
                AtomicBool::new(true),
                AtomicBool::new(true),
                AtomicBool::new(true),
            ],
            track_vol: [
                AtomicU32::new(0.20f32.to_bits()),
                AtomicU32::new(0.00f32.to_bits()),
                AtomicU32::new(0.70f32.to_bits()),
            ],
            notes_on: AtomicBool::new(true),
            notes_vol: AtomicU32::new(0.7f32.to_bits()),
            note_enabled: std::array::from_fn(|_| AtomicBool::new(true)),
            peak: AtomicU32::new(0),
        }
    }

    fn note_index(kind: NoteKind) -> usize {
        match kind {
            NoteKind::WorkStart => 0,
            NoteKind::WorkEnd => 1,
            NoteKind::BreakStart => 2,
            NoteKind::BreakEnd => 3,
        }
    }
}

struct Mixer {
    sr: f32,
    channels: usize,
    rain: [LightRain; 2],
    /// The bundled field recording, two heads slightly apart for width.
    leaves: [Option<SampleLoop>; 2],
    brown: [BrownNoise; 2],
    gains: [f32; TRACKS],
    master: f32,
    note_gain: f32,
    voices: [Voice; 6],
    commands: Receiver<Command>,
    smooth: f32,
}

impl Mixer {
    fn new(sr: f32, channels: usize, commands: Receiver<Command>) -> Self {
        Self {
            sr,
            channels,
            rain: [LightRain::new(sr, 0x51A1), LightRain::new(sr, 0x7C3D)],
            leaves: match rain_on_leaves() {
                Some(clip) => [
                    Some(SampleLoop::new(&clip, sr, 0.0, 1.0)),
                    Some(SampleLoop::new(&clip, sr, 3.71, 1.0)),
                ],
                None => [None, None],
            },
            brown: [BrownNoise::new(sr, 0x1D2F), BrownNoise::new(sr, 0x6A45)],
            gains: [0.0; TRACKS],
            master: 0.0,
            note_gain: 0.0,
            voices: [Voice::silent(); 6],
            commands,
            // ~25 ms parameter smoothing.
            smooth: 1.0 - (-1.0 / (0.025 * sr)).exp(),
        }
    }

    fn drain_commands(&mut self) {
        while let Ok(Command::Chime(kind)) = self.commands.try_recv() {
            if let Some(slot) = self.voices.iter_mut().find(|v| !v.is_active()) {
                *slot = Voice::triggered(kind, self.sr);
            }
        }
    }

    fn render_f32(&mut self, shared: &Shared, out: &mut [f32]) {
        self.drain_commands();

        let playing = shared.playing.load(Ordering::Relaxed);
        let target_master = if playing {
            load_f32(&shared.master).clamp(0.0, 1.0)
        } else {
            0.0
        };
        let mut target_gains = [0.0f32; TRACKS];
        if playing {
            for i in 0..TRACKS {
                target_gains[i] = if shared.track_on[i].load(Ordering::Relaxed) {
                    load_f32(&shared.track_vol[i]).clamp(0.0, 1.0)
                } else {
                    0.0
                };
            }
        }
        let notes_on = shared.notes_on.load(Ordering::Relaxed);
        // Preview playback must be audible even when the master chime switch is off.
        let any_voice = self.voices.iter().any(|v| v.is_active());
        let target_note = if notes_on || any_voice {
            load_f32(&shared.notes_vol).clamp(0.0, 1.0)
        } else {
            0.0
        };

        let channels = self.channels.max(1);
        let frames = out.len() / channels;
        let smooth = self.smooth;
        let mut peak = 0.0f32;

        for frame in 0..frames {
            // Smooth every parameter towards its target.
            for i in 0..TRACKS {
                self.gains[i] += (target_gains[i] - self.gains[i]) * smooth;
            }
            self.master += (target_master - self.master) * smooth;
            self.note_gain += (target_note - self.note_gain) * smooth;

            let (mut left, mut right) = (0.0f32, 0.0f32);
            if self.master > 0.0005 {
                left = self.rain[0].next() * self.gains[0] + self.brown[0].next() * self.gains[2];
                right = self.rain[1].next() * self.gains[0] + self.brown[1].next() * self.gains[2];
                if let Some(head) = self.leaves[0].as_mut() {
                    left += head.next() * self.gains[1];
                }
                if let Some(head) = self.leaves[1].as_mut() {
                    right += head.next() * self.gains[1];
                }
                left *= self.master;
                right *= self.master;
            }

            if self.note_gain > 0.0005 {
                let mut note = 0.0;
                for voice in self.voices.iter_mut() {
                    note += voice.next(self.sr);
                }
                note *= self.note_gain * 0.55;
                left += note;
                right += note;
            }

            left = soft_clip(left);
            right = soft_clip(right);
            let level = left.abs().max(right.abs());
            if level > peak {
                peak = level;
            }

            let base = frame * channels;
            match channels {
                1 => out[base] = (left + right) * 0.5,
                2 => {
                    out[base] = left;
                    out[base + 1] = right;
                }
                n => {
                    out[base] = left;
                    out[base + 1] = right;
                    for ch in out.iter_mut().skip(base + 2).take(n - 2) {
                        *ch = 0.0;
                    }
                }
            }
        }
        shared.peak.store(peak.to_bits(), Ordering::Relaxed);
    }
}

#[inline]
fn soft_clip(x: f32) -> f32 {
    // Smooth saturation: transparent below ~0.6, never exceeds 1.0.
    if x.abs() < 0.6 {
        x
    } else {
        let sign = if x < 0.0 { -1.0 } else { 1.0 };
        let over = x.abs() - 0.6;
        sign * (0.6 + 0.4 * (over / (1.0 + over)).min(1.0))
    }
}

enum Ready {
    Ok { sr: u32, name: String },
    Err(String),
}

/// A cloneable handle for background threads that need to play a chime.
#[derive(Clone)]
pub struct AudioHandle {
    shared: Arc<Shared>,
    commands: Sender<Command>,
}

impl AudioHandle {
    pub fn play_chime(&self, kind: NoteKind) {
        let index = Shared::note_index(kind);
        if !self.shared.notes_on.load(Ordering::Relaxed)
            || !self.shared.note_enabled[index].load(Ordering::Relaxed)
        {
            return;
        }
        let _ = self.commands.send(Command::Chime(kind));
    }
}

pub struct AudioEngine {
    pub shared: Arc<Shared>,
    commands: Sender<Command>,
    stop: Option<Sender<()>>,
    thread: Option<JoinHandle<()>>,
    pub sample_rate: u32,
    pub device_name: String,
    pub error: Option<String>,
}

impl AudioEngine {
    /// Build the output stream. Returns an engine even when audio is missing,
    /// with `error` set, so the UI can explain what happened.
    pub fn start() -> Self {
        let shared = Arc::new(Shared::new());
        let (cmd_tx, cmd_rx) = mpsc::channel::<Command>();
        let (stop_tx, stop_rx) = mpsc::channel::<()>();
        let (ready_tx, ready_rx) = mpsc::channel::<Ready>();

        let thread_shared = Arc::clone(&shared);
        let thread = thread::Builder::new().name("audio".into()).spawn(move || {
            match build_stream(thread_shared, cmd_rx) {
                Ok((stream, sr, name)) => {
                    let _ = ready_tx.send(Ready::Ok { sr, name });
                    if stream.play().is_err() {
                        // Some drivers accept a stream but refuse to start.
                    }
                    // Park until the app shuts down.
                    let _ = stop_rx.recv();
                    drop(stream);
                }
                Err(err) => {
                    let _ = ready_tx.send(Ready::Err(err));
                }
            }
        });

        let mut engine = Self {
            shared: Arc::clone(&shared),
            commands: cmd_tx,
            stop: Some(stop_tx),
            thread: thread.ok(),
            sample_rate: 0,
            device_name: String::new(),
            error: None,
        };

        match ready_rx.recv_timeout(Duration::from_secs(3)) {
            Ok(Ready::Ok { sr, name }) => {
                engine.sample_rate = sr;
                engine.device_name = name;
            }
            Ok(Ready::Err(err)) => {
                engine.error = Some(err);
            }
            Err(_) => {
                engine.error = Some("The audio device did not start in time.".into());
            }
        }
        engine
    }

    /// Play a chime for the settings preview, bypassing the enable toggles.
    pub fn preview_chime(&self, kind: NoteKind) {
        let _ = self.commands.send(Command::Chime(kind));
    }

    pub fn handle(&self) -> AudioHandle {
        AudioHandle {
            shared: Arc::clone(&self.shared),
            commands: self.commands.clone(),
        }
    }

    /// Peak sample of the most recent buffer, for diagnostics.
    pub fn peak(&self) -> f32 {
        f32::from_bits(self.shared.peak.load(Ordering::Relaxed))
    }

    pub fn status(&self) -> String {
        match &self.error {
            Some(err) => err.clone(),
            None => format!("{} · {} Hz", self.device_name, self.sample_rate),
        }
    }
}

impl Drop for AudioEngine {
    fn drop(&mut self) {
        if let Some(stop) = self.stop.take() {
            let _ = stop.send(());
        }
        if let Some(handle) = self.thread.take() {
            let _ = handle.join();
        }
    }
}

fn build_stream(
    shared: Arc<Shared>,
    commands: Receiver<Command>,
) -> Result<(cpal::Stream, u32, String), String> {
    let host = cpal::default_host();
    let device = host
        .default_output_device()
        .ok_or_else(|| "No audio output device was found.".to_string())?;
    let name = device
        .name()
        .unwrap_or_else(|_| "Default output".to_string());
    let supported = device
        .default_output_config()
        .map_err(|e| format!("No usable output format: {e}"))?;
    let sample_format = supported.sample_format();
    let config: cpal::StreamConfig = supported.config();
    let sr = config.sample_rate.0;
    let channels = config.channels as usize;

    let mut mixer = Mixer::new(sr as f32, channels, commands);
    let err_fn = |e| eprintln!("audio stream error: {e}");

    let stream = match sample_format {
        cpal::SampleFormat::F32 => {
            let shared = Arc::clone(&shared);
            let mut scratch = vec![0.0f32; 1024 * channels];
            device
                .build_output_stream(
                    &config,
                    move |data: &mut [f32], _| {
                        if scratch.len() < data.len() {
                            scratch.resize(data.len(), 0.0);
                        }
                        let buf = &mut scratch[..data.len()];
                        mixer.render_f32(&shared, buf);
                        data.copy_from_slice(buf);
                    },
                    err_fn,
                    None,
                )
                .map_err(|e| format!("Cannot open the output stream: {e}"))?
        }
        cpal::SampleFormat::I16 => {
            let shared = Arc::clone(&shared);
            let mut scratch = vec![0.0f32; 1024 * channels];
            device
                .build_output_stream(
                    &config,
                    move |data: &mut [i16], _| {
                        if scratch.len() < data.len() {
                            scratch.resize(data.len(), 0.0);
                        }
                        let buf = &mut scratch[..data.len()];
                        mixer.render_f32(&shared, buf);
                        for (dst, src) in data.iter_mut().zip(buf.iter()) {
                            *dst = (src.clamp(-1.0, 1.0) * i16::MAX as f32) as i16;
                        }
                    },
                    err_fn,
                    None,
                )
                .map_err(|e| format!("Cannot open the output stream: {e}"))?
        }
        cpal::SampleFormat::U16 => {
            let shared = Arc::clone(&shared);
            let mut scratch = vec![0.0f32; 1024 * channels];
            device
                .build_output_stream(
                    &config,
                    move |data: &mut [u16], _| {
                        if scratch.len() < data.len() {
                            scratch.resize(data.len(), 0.0);
                        }
                        let buf = &mut scratch[..data.len()];
                        mixer.render_f32(&shared, buf);
                        for (dst, src) in data.iter_mut().zip(buf.iter()) {
                            let v = src.clamp(-1.0, 1.0) * 0.5 + 0.5;
                            *dst = (v * u16::MAX as f32) as u16;
                        }
                    },
                    err_fn,
                    None,
                )
                .map_err(|e| format!("Cannot open the output stream: {e}"))?
        }
        other => return Err(format!("Unsupported sample format: {other:?}")),
    };

    Ok((stream, sr, name))
}
