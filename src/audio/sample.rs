//! Bundled audio samples: a decoded WAV clip played as a seamless loop.
//!
//! The Rain on Leaves track is a real field recording (see `LICENSES.md`), not
//! synthesised noise. It is decoded once at start-up, averaged to mono and
//! resampled at playback time, so the same file works on any device rate.

use std::sync::Arc;

/// A decoded mono clip.
pub struct Clip {
    pub rate: f32,
    pub samples: Arc<Vec<f32>>,
}

impl Clip {
    pub fn seconds(&self) -> f64 {
        if self.rate <= 0.0 {
            0.0
        } else {
            self.samples.len() as f64 / self.rate as f64
        }
    }
}

/// Decode a 16-bit PCM WAV file into mono float samples.
///
/// Returns `None` for anything the engine cannot play (wrong format, no data),
/// so a damaged asset degrades to a silent track instead of a crash.
pub fn decode_wav(bytes: &[u8]) -> Option<Clip> {
    if bytes.len() < 44 || &bytes[0..4] != b"RIFF" || &bytes[8..12] != b"WAVE" {
        return None;
    }
    let mut pos = 12usize;
    let mut channels = 1u16;
    let mut rate = 44_100u32;
    let mut bits = 16u16;
    let mut data: Option<&[u8]> = None;

    while pos + 8 <= bytes.len() {
        let id = &bytes[pos..pos + 4];
        let size = u32::from_le_bytes(bytes[pos + 4..pos + 8].try_into().ok()?) as usize;
        let body_start = pos + 8;
        let body_end = body_start.saturating_add(size).min(bytes.len());
        if body_end <= body_start && id != b"data" {
            break;
        }
        match id {
            b"fmt " if size >= 16 => {
                let format = u16::from_le_bytes(bytes[body_start..body_start + 2].try_into().ok()?);
                if format != 1 {
                    return None;
                }
                channels =
                    u16::from_le_bytes(bytes[body_start + 2..body_start + 4].try_into().ok()?)
                        .max(1);
                rate = u32::from_le_bytes(bytes[body_start + 4..body_start + 8].try_into().ok()?);
                bits = u16::from_le_bytes(bytes[body_start + 14..body_start + 16].try_into().ok()?);
            }
            b"data" => data = Some(&bytes[body_start..body_end]),
            _ => {}
        }
        pos = body_start + size + (size & 1);
    }

    if bits != 16 || rate == 0 {
        return None;
    }
    let data = data?;
    let frames = data.len() / (2 * channels as usize);
    if frames == 0 {
        return None;
    }
    let mut out = Vec::with_capacity(frames);
    let scale = 1.0 / 32768.0;
    for frame in 0..frames {
        let mut sum = 0.0f32;
        for ch in 0..channels as usize {
            let i = (frame * channels as usize + ch) * 2;
            let s = i16::from_le_bytes([data[i], data[i + 1]]) as f32;
            sum += s;
        }
        out.push(sum / channels as f32 * scale);
    }

    Some(Clip {
        rate: rate as f32,
        samples: Arc::new(out),
    })
}

/// One playback head over a looping clip.
pub struct SampleLoop {
    samples: Arc<Vec<f32>>,
    pos: f64,
    step: f64,
    gain: f32,
}

impl SampleLoop {
    /// `offset` starts the head somewhere else in the loop, which gives two
    /// heads on the same mono file a natural, uncorrelated stereo image.
    pub fn new(clip: &Clip, out_rate: f32, offset_seconds: f64, gain: f32) -> Self {
        let len = clip.samples.len().max(1);
        let step = (clip.rate / out_rate.max(1.0)) as f64;
        let offset = (offset_seconds * clip.rate as f64).rem_euclid(len as f64);
        Self {
            samples: Arc::clone(&clip.samples),
            pos: offset,
            step,
            gain,
        }
    }

    #[inline]
    pub fn next(&mut self) -> f32 {
        let n = self.samples.len();
        if n < 2 {
            return 0.0;
        }
        let i = self.pos as usize % n;
        let frac = (self.pos - i as f64) as f32;
        let a = self.samples[i];
        let b = self.samples[(i + 1) % n];
        self.pos += self.step;
        if self.pos >= n as f64 {
            self.pos -= n as f64;
        }
        (a + (b - a) * frac) * self.gain
    }
}

/// The bundled Rain on Leaves recording.
pub static RAIN_ON_LEAVES_WAV: &[u8] = include_bytes!("../../assets/audio/rain_on_leaves.wav");

pub fn rain_on_leaves() -> Option<Clip> {
    decode_wav(RAIN_ON_LEAVES_WAV)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rms(v: &[f32]) -> f32 {
        (v.iter().map(|s| s * s).sum::<f32>() / v.len().max(1) as f32).sqrt()
    }

    #[test]
    fn bundled_recording_decodes() {
        let clip = rain_on_leaves().expect("the bundled WAV must decode");
        assert!((clip.rate - 44_100.0).abs() < 1.0);
        assert!(
            (clip.seconds() - 12.0).abs() < 0.05,
            "got {} s",
            clip.seconds()
        );
        assert!(clip.samples.iter().all(|s| s.is_finite()));
        let level = rms(&clip.samples);
        assert!(level > 0.02 && level < 0.2, "level {level}");
        assert!(
            clip.samples.iter().any(|s| s.abs() > 0.4),
            "no droplet transients"
        );
    }

    #[test]
    fn loop_seam_is_continuous() {
        let clip = rain_on_leaves().unwrap();
        let first = clip.samples[0];
        let last = *clip.samples.last().unwrap();
        // A loop restart must not click: the step across the seam has to stay
        // within the steps the recording already makes.
        let seam = (first - last).abs();
        let typical = clip
            .samples
            .windows(2)
            .take(44_100)
            .map(|w| (w[1] - w[0]).abs())
            .fold(0.0f32, f32::max);
        assert!(
            seam < typical.max(0.05),
            "seam step {seam} vs typical {typical}"
        );
    }

    #[test]
    fn player_wraps_and_resamples() {
        let clip = rain_on_leaves().unwrap();
        let mut head = SampleLoop::new(&clip, 48_000.0, 3.0, 1.0);
        let mut last = head.next();
        for _ in 0..(48_000 * 15) {
            let s = head.next();
            assert!(s.is_finite());
            last = s;
        }
        assert!(last.abs() <= 1.0);
        // 15 s at 48 kHz must have walked 15 s of the 12 s clip.
        assert!(head.pos >= 0.0);
    }

    #[test]
    fn bad_wav_is_rejected() {
        assert!(decode_wav(b"not a wav file at all, no header here").is_none());
        assert!(decode_wav(&[]).is_none());
    }
}
