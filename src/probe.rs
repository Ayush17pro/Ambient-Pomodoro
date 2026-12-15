//! Developer probe: writes the synthesised layers as WAV files and the app icon
//! as a PNG, so both can be inspected without opening the app.
//!
//! Run with: `cargo run --release -- --probe`

use std::fs;
use std::path::PathBuf;

use crate::audio::dsp::{BrownNoise, LightRain, NoteKind, Voice};
use crate::audio::sample::{rain_on_leaves, SampleLoop};
use crate::platform::icon;

const SR: f32 = 48_000.0;

pub fn run(args: &[String]) {
    if args.iter().any(|a| a == "--probe-audio") {
        run_audio();
        return;
    }
    for monitor in crate::platform::win::monitors() {
        println!(
            "monitor {} rect {:?} work {:?} dpi {} primary {}",
            monitor.name, monitor.rect, monitor.work, monitor.dpi, monitor.primary
        );
        println!(
            "  anchor {:?}",
            crate::platform::win::anchor(&monitor, (340, 232), 24.0)
        );
    }

    let dir = std::env::temp_dir().join("ambient-pomodoro-probe");
    let _ = fs::create_dir_all(&dir);

    let mut rain = LightRain::new(SR, 11);
    let clip = rain_on_leaves().expect("bundled recording must decode");
    println!(
        "rain on leaves: {:.2} s recording, {} Hz",
        clip.seconds(),
        clip.rate
    );
    let mut leaves = SampleLoop::new(&clip, SR, 0.0, 1.0);
    let mut brown = BrownNoise::new(SR, 33);

    let seconds = 6.0;
    let n = (SR * seconds) as usize;
    let mut rain_buf = Vec::with_capacity(n);
    let mut leaves_buf = Vec::with_capacity(n);
    let mut brown_buf = Vec::with_capacity(n);
    for _ in 0..n {
        rain_buf.push(rain.next());
        leaves_buf.push(leaves.next());
        brown_buf.push(brown.next());
    }

    report("light_rain", &rain_buf);
    report("rain_on_leaves", &leaves_buf);
    report("brown_noise", &brown_buf);

    // The default mix, as configured in the app.
    let mut mix = Vec::with_capacity(n);
    for i in 0..n {
        let s = rain_buf[i] * 0.20 + leaves_buf[i] * 0.0 + brown_buf[i] * 0.70;
        mix.push((s * 0.7).tanh());
    }
    report("default_mix", &mix);

    let _ = write_wav(&dir.join("light_rain.wav"), &rain_buf);
    let _ = write_wav(&dir.join("rain_on_leaves.wav"), &leaves_buf);
    let _ = write_wav(&dir.join("brown_noise.wav"), &brown_buf);
    let _ = write_wav(&dir.join("default_mix.wav"), &mix);

    // The leaves recording on its own, for listening checks.
    let _ = write_wav(&dir.join("rain_on_leaves_solo.wav"), &leaves_buf);

    for (name, kind) in [
        ("chime_work_start", NoteKind::WorkStart),
        ("chime_work_end", NoteKind::WorkEnd),
        ("chime_break_start", NoteKind::BreakStart),
        ("chime_break_end", NoteKind::BreakEnd),
    ] {
        let mut voice = Voice::triggered(kind, SR);
        let mut buf = Vec::with_capacity((SR * 3.0) as usize);
        for _ in 0..(SR * 3.0) as usize {
            buf.push(voice.next(SR) * 0.55);
        }
        report(name, &buf);
        let _ = write_wav(&dir.join(format!("{name}.wav")), &buf);
    }

    let _ = fs::write(
        dir.join("icon.png"),
        encode_png(&icon::icon_rgba(64), 64, 64),
    );
    println!("probe output: {}", dir.display());
}

/// Open the real output device and confirm that samples reach it.
pub fn run_audio() {
    use crate::audio::engine::AudioEngine;
    use std::sync::atomic::Ordering;
    use std::time::Duration;

    let engine = AudioEngine::start();
    println!("audio device: {}", engine.status());
    if engine.error.is_some() {
        return;
    }

    let shared = &engine.shared;
    shared.playing.store(true, Ordering::Relaxed);
    for on in &shared.track_on {
        on.store(true, Ordering::Relaxed);
    }
    std::thread::sleep(Duration::from_millis(700));
    println!("ambient peak: {:.3}", engine.peak());

    engine.preview_chime(crate::audio::dsp::NoteKind::WorkEnd);
    std::thread::sleep(Duration::from_millis(250));
    println!("with chime peak: {:.3}", engine.peak());

    shared.track_on[0].store(false, Ordering::Relaxed);
    shared.track_on[2].store(false, Ordering::Relaxed);
    shared.track_vol[1].store(0.7f32.to_bits(), Ordering::Relaxed);
    std::thread::sleep(Duration::from_millis(300));
    println!("rain on leaves alone peak: {:.3}", engine.peak());

    shared.playing.store(false, Ordering::Relaxed);
    std::thread::sleep(Duration::from_millis(400));
    println!("after stopping, peak: {:.3}", engine.peak());

    println!(
        "toast delivered: {}",
        crate::platform::notify::toast("Ambient Pomodoro", "Native notifications are working.")
    );
}

fn report(name: &str, samples: &[f32]) {
    let peak = samples.iter().fold(0.0f32, |a, b| a.max(b.abs()));
    let rms = (samples.iter().map(|s| s * s).sum::<f32>() / samples.len() as f32).sqrt();
    let bad = samples.iter().filter(|s| !s.is_finite()).count();
    println!(
        "{name:>16}: peak {peak:.3}  rms {rms:.4}  rms_dbfs {:+.1} dB  invalid {bad}",
        20.0 * rms.max(1e-9).log10()
    );
}

fn write_wav(path: &PathBuf, samples: &[f32]) -> std::io::Result<()> {
    let mut data = Vec::with_capacity(44 + samples.len() * 2);
    let byte_len = (samples.len() * 2) as u32;
    data.extend_from_slice(b"RIFF");
    data.extend_from_slice(&(36 + byte_len).to_le_bytes());
    data.extend_from_slice(b"WAVEfmt ");
    data.extend_from_slice(&16u32.to_le_bytes());
    data.extend_from_slice(&1u16.to_le_bytes());
    data.extend_from_slice(&1u16.to_le_bytes());
    data.extend_from_slice(&(SR as u32).to_le_bytes());
    data.extend_from_slice(&(SR as u32 * 2).to_le_bytes());
    data.extend_from_slice(&2u16.to_le_bytes());
    data.extend_from_slice(&16u16.to_le_bytes());
    data.extend_from_slice(b"data");
    data.extend_from_slice(&byte_len.to_le_bytes());
    for s in samples {
        let v = (s.clamp(-1.0, 1.0) * i16::MAX as f32) as i16;
        data.extend_from_slice(&v.to_le_bytes());
    }
    fs::write(path, data)
}

fn crc32(data: &[u8]) -> u32 {
    let mut crc = 0xFFFF_FFFFu32;
    for byte in data {
        crc ^= *byte as u32;
        for _ in 0..8 {
            let mask = (crc & 1).wrapping_neg();
            crc = (crc >> 1) ^ (0xEDB8_8320 & mask);
        }
    }
    !crc
}

fn adler32(data: &[u8]) -> u32 {
    let (mut a, mut b) = (1u32, 0u32);
    for byte in data {
        a = (a + *byte as u32) % 65_521;
        b = (b + a) % 65_521;
    }
    (b << 16) | a
}

fn chunk(out: &mut Vec<u8>, kind: &[u8; 4], payload: &[u8]) {
    out.extend_from_slice(&(payload.len() as u32).to_be_bytes());
    out.extend_from_slice(kind);
    out.extend_from_slice(payload);
    let mut crc_input = Vec::with_capacity(4 + payload.len());
    crc_input.extend_from_slice(kind);
    crc_input.extend_from_slice(payload);
    out.extend_from_slice(&crc32(&crc_input).to_be_bytes());
}

fn encode_png(rgba: &[u8], width: u32, height: u32) -> Vec<u8> {
    let mut raw = Vec::with_capacity((width * height * 4 + height) as usize);
    for y in 0..height {
        raw.push(0);
        let start = (y * width * 4) as usize;
        raw.extend_from_slice(&rgba[start..start + (width * 4) as usize]);
    }

    // zlib stream with stored (uncompressed) deflate blocks
    let mut zlib = vec![0x78, 0x01];
    let mut offset = 0;
    while offset < raw.len() {
        let len = (raw.len() - offset).min(65_535);
        let final_block = offset + len >= raw.len();
        zlib.push(if final_block { 1 } else { 0 });
        zlib.extend_from_slice(&(len as u16).to_le_bytes());
        zlib.extend_from_slice(&(!(len as u16)).to_le_bytes());
        zlib.extend_from_slice(&raw[offset..offset + len]);
        offset += len;
    }
    zlib.extend_from_slice(&adler32(&raw).to_be_bytes());

    let mut png = vec![0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A];
    let mut ihdr = Vec::new();
    ihdr.extend_from_slice(&width.to_be_bytes());
    ihdr.extend_from_slice(&height.to_be_bytes());
    ihdr.extend_from_slice(&[8, 6, 0, 0, 0]);
    chunk(&mut png, b"IHDR", &ihdr);
    chunk(&mut png, b"IDAT", &zlib);
    chunk(&mut png, b"IEND", &[]);
    png
}
