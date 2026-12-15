//! Procedural DSP for two ambient layers and the notification chimes.
//!
//! Light rain and brown noise are synthesised in real time: noise shaped by
//! filters and dense grains, and a leaky integrator. Rain on Leaves is a real
//! recording and lives in `sample.rs` instead.

use std::f32::consts::TAU;

#[derive(Clone, Copy)]
pub struct Rng(u32);

impl Rng {
    pub fn new(seed: u32) -> Self {
        Self(seed.wrapping_mul(2654435761).max(1))
    }

    pub fn next_u32(&mut self) -> u32 {
        let mut x = self.0;
        x ^= x << 13;
        x ^= x >> 17;
        x ^= x << 5;
        self.0 = x;
        x
    }

    /// Uniform white noise in [-1, 1].
    pub fn bipolar(&mut self) -> f32 {
        (self.next_u32() as f32 / u32::MAX as f32) * 2.0 - 1.0
    }

    /// Uniform white noise in [0, 1].
    pub fn unit(&mut self) -> f32 {
        self.next_u32() as f32 / u32::MAX as f32
    }

    pub fn range(&mut self, lo: f32, hi: f32) -> f32 {
        lo + (hi - lo) * self.unit()
    }
}

/// RBJ biquad, transposed direct form II.
#[derive(Clone, Copy, Default)]
pub struct Biquad {
    b0: f32,
    b1: f32,
    b2: f32,
    a1: f32,
    a2: f32,
    z1: f32,
    z2: f32,
}

impl Biquad {
    fn set(&mut self, b0: f32, b1: f32, b2: f32, a0: f32, a1: f32, a2: f32) {
        let inv = 1.0 / a0;
        self.b0 = b0 * inv;
        self.b1 = b1 * inv;
        self.b2 = b2 * inv;
        self.a1 = a1 * inv;
        self.a2 = a2 * inv;
    }

    pub fn lowpass(sr: f32, freq: f32, q: f32) -> Self {
        let mut b = Self::default();
        b.reset_lowpass(sr, freq, q);
        b
    }

    pub fn highpass(sr: f32, freq: f32, q: f32) -> Self {
        let mut b = Self::default();
        b.reset_highpass(sr, freq, q);
        b
    }

    pub fn bandpass(sr: f32, freq: f32, q: f32) -> Self {
        let mut b = Self::default();
        b.reset_bandpass(sr, freq, q);
        b
    }

    fn coefs(sr: f32, freq: f32, q: f32) -> (f32, f32, f32) {
        let freq = freq.clamp(20.0, sr * 0.45);
        let q = q.max(0.05);
        let w0 = TAU * freq / sr;
        let (sin, cos) = w0.sin_cos();
        let alpha = sin / (2.0 * q);
        (w0, cos, alpha)
    }

    pub fn reset_lowpass(&mut self, sr: f32, freq: f32, q: f32) {
        let (_, cos, alpha) = Self::coefs(sr, freq, q);
        let a0 = 1.0 + alpha;
        let b1 = 1.0 - cos;
        self.set(b1 * 0.5, b1, b1 * 0.5, a0, -2.0 * cos, 1.0 - alpha);
    }

    pub fn reset_highpass(&mut self, sr: f32, freq: f32, q: f32) {
        let (_, cos, alpha) = Self::coefs(sr, freq, q);
        let a0 = 1.0 + alpha;
        let b0 = (1.0 + cos) * 0.5;
        self.set(b0, -(1.0 + cos), b0, a0, -2.0 * cos, 1.0 - alpha);
    }

    pub fn reset_bandpass(&mut self, sr: f32, freq: f32, q: f32) {
        let (_, cos, alpha) = Self::coefs(sr, freq, q);
        let a0 = 1.0 + alpha;
        self.set(alpha, 0.0, -alpha, a0, -2.0 * cos, 1.0 - alpha);
    }

    #[inline]
    pub fn process(&mut self, x: f32) -> f32 {
        let y = self.b0 * x + self.z1;
        self.z1 = self.b1 * x - self.a1 * y + self.z2;
        self.z2 = self.b2 * x - self.a2 * y;
        y
    }
}

/// A short filtered noise burst, used for raindrops and leaf patter.
#[derive(Clone, Copy, Default)]
struct Grain {
    env: f32,
    decay: f32,
    gain: f32,
    filter: Option<Biquad>,
}

impl Grain {
    #[allow(clippy::too_many_arguments)]
    fn spawn(
        &mut self,
        rng: &mut Rng,
        sr: f32,
        lo: f32,
        hi: f32,
        q: f32,
        tau_lo: f32,
        tau_hi: f32,
        gain_lo: f32,
        gain_hi: f32,
    ) {
        *self = Self {
            env: 1.0,
            decay: (-1.0 / (sr * rng.range(tau_lo, tau_hi))).exp(),
            gain: rng.range(gain_lo, gain_hi),
            filter: Some(Biquad::bandpass(
                sr,
                rng.range(lo, hi),
                rng.range(q * 0.6, q * 1.6),
            )),
        };
    }

    #[inline]
    fn process(&mut self, noise: f32) -> f32 {
        if self.env < 1e-4 {
            return 0.0;
        }
        let filter = match self.filter.as_mut() {
            Some(f) => f,
            None => return 0.0,
        };
        let y = filter.process(noise) * self.env * self.gain;
        self.env *= self.decay;
        y
    }
}

/// Light rain: a steady high hiss with a fine patter of small drops.
pub struct LightRain {
    rng: Rng,
    hp: Biquad,
    lp: Biquad,
    grains: [Grain; 12],
    acc: f32,
    time: f64,
    sr: f32,
}

impl LightRain {
    pub fn new(sr: f32, seed: u32) -> Self {
        let mut rng = Rng::new(seed);
        let mut grains = [Grain::default(); 12];
        for g in grains.iter_mut() {
            // start with a few live grains so playback begins without a ramp-up
            g.spawn(&mut rng, sr, 1800.0, 7000.0, 3.0, 0.010, 0.045, 0.05, 0.20);
            g.env = rng.unit();
        }
        Self {
            rng,
            hp: Biquad::highpass(sr, 1500.0, 0.7),
            lp: Biquad::lowpass(sr, 8500.0, 0.7),
            grains,
            acc: 0.0,
            time: rng.range(0.0, 60.0) as f64,
            sr,
        }
    }

    #[inline]
    pub fn next(&mut self) -> f32 {
        let white = self.rng.bipolar();
        let hiss = self.lp.process(self.hp.process(white));

        self.acc += 110.0 / self.sr;
        while self.acc >= 1.0 {
            self.acc -= 1.0;
            let mut rng = self.rng;
            let slot = rng.next_u32() as usize % self.grains.len();
            self.rng = rng;
            self.grains[slot].spawn(
                &mut self.rng,
                self.sr,
                1700.0,
                7200.0,
                4.0,
                0.012,
                0.055,
                0.04,
                0.16,
            );
        }
        let mut patter = 0.0;
        for g in self.grains.iter_mut() {
            patter += g.process(white);
        }

        self.time += 1.0 / self.sr as f64;
        let t = self.time as f32;
        let slow = 2.0 * std::f32::consts::PI * t;
        let breathe = 1.0 + 0.055 * (slow * 0.041).sin() + 0.03 * (slow * 0.0117 + 1.3).sin();

        (hiss * 0.36 * breathe) + patter * 1.7
    }
}

/// Brown noise: leaky integration of white noise, gently low-passed.
pub struct BrownNoise {
    rng: Rng,
    acc: f32,
    dc: Biquad,
    smooth: Biquad,
}

impl BrownNoise {
    pub fn new(sr: f32, seed: u32) -> Self {
        Self {
            rng: Rng::new(seed),
            acc: 0.0,
            dc: Biquad::highpass(sr, 22.0, 0.7),
            smooth: Biquad::lowpass(sr, 1400.0, 0.6),
        }
    }

    #[inline]
    pub fn next(&mut self) -> f32 {
        let white = self.rng.bipolar();
        self.acc = self.acc * 0.995 + white * 0.02;
        let brown = self.dc.process(self.acc);
        self.smooth.process(brown) * 1.9
    }
}

// ---------------------------------------------------------------------------
// Notification chimes
// ---------------------------------------------------------------------------

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NoteKind {
    WorkStart,
    WorkEnd,
    BreakStart,
    BreakEnd,
}

const MAX_TONES: usize = 3;
const MAX_PARTIALS: usize = 3;

#[derive(Clone, Copy, Default)]
struct Tone {
    start: f32,
    freq: f32,
    amp: f32,
    tau: f32,
    attack: f32,
    phase: [f32; MAX_PARTIALS],
    ratios: [f32; MAX_PARTIALS],
    gains: [f32; MAX_PARTIALS],
}

#[derive(Clone, Copy)]
pub struct Voice {
    active: bool,
    age: f32,
    tones: [Tone; MAX_TONES],
    count: usize,
}

const SILENT: Tone = Tone {
    start: 0.0,
    freq: 0.0,
    amp: 0.0,
    tau: 1.0,
    attack: 0.005,
    phase: [0.0; MAX_PARTIALS],
    ratios: [1.0; MAX_PARTIALS],
    gains: [1.0; MAX_PARTIALS],
};

impl Voice {
    pub const fn silent() -> Self {
        Self {
            active: false,
            age: 0.0,
            tones: [SILENT; MAX_TONES],
            count: 0,
        }
    }

    pub fn triggered(kind: NoteKind, sr: f32) -> Self {
        let mut voice = Self::silent();
        voice.active = true;
        let mut add = |start: f32,
                       freq: f32,
                       amp: f32,
                       tau: f32,
                       attack: f32,
                       ratios: [f32; 3],
                       gains: [f32; 3]| {
            if voice.count < MAX_TONES {
                voice.tones[voice.count] = Tone {
                    start,
                    freq,
                    amp,
                    tau,
                    attack,
                    phase: [0.0; MAX_PARTIALS],
                    ratios,
                    gains,
                };
                voice.count += 1;
            }
        };
        let _ = sr;
        match kind {
            // Two quick rising notes: "begin".
            NoteKind::WorkStart => {
                add(
                    0.00,
                    659.25,
                    0.42,
                    0.30,
                    0.004,
                    [1.0, 2.0, 3.0],
                    [1.0, 0.22, 0.06],
                );
                add(
                    0.15,
                    987.77,
                    0.38,
                    0.40,
                    0.004,
                    [1.0, 2.0, 3.0],
                    [1.0, 0.18, 0.05],
                );
            }
            // Three descending warm notes: "work complete".
            NoteKind::WorkEnd => {
                add(
                    0.00,
                    880.00,
                    0.36,
                    0.65,
                    0.006,
                    [1.0, 2.02, 3.9],
                    [1.0, 0.20, 0.05],
                );
                add(
                    0.17,
                    659.25,
                    0.34,
                    0.70,
                    0.006,
                    [1.0, 2.02, 3.9],
                    [1.0, 0.20, 0.05],
                );
                add(
                    0.34,
                    440.00,
                    0.30,
                    0.95,
                    0.008,
                    [1.0, 2.02, 3.0],
                    [1.0, 0.16, 0.05],
                );
            }
            // Two low, very soft rising notes: "rest".
            NoteKind::BreakStart => {
                add(
                    0.00,
                    392.00,
                    0.40,
                    0.95,
                    0.045,
                    [1.0, 2.0, 3.0],
                    [1.0, 0.12, 0.035],
                );
                add(
                    0.14,
                    523.25,
                    0.34,
                    0.95,
                    0.055,
                    [1.0, 2.0, 3.0],
                    [1.0, 0.12, 0.035],
                );
            }
            // Two bright, short notes: "back to work".
            NoteKind::BreakEnd => {
                add(
                    0.00,
                    1046.50,
                    0.34,
                    0.32,
                    0.004,
                    [1.0, 2.76, 5.4],
                    [1.0, 0.22, 0.05],
                );
                add(
                    0.12,
                    783.99,
                    0.30,
                    0.38,
                    0.004,
                    [1.0, 2.76, 5.4],
                    [1.0, 0.22, 0.05],
                );
            }
        }
        voice
    }

    /// Mono sample for this voice, then advances its age.
    #[inline]
    pub fn next(&mut self, sr: f32) -> f32 {
        if !self.active {
            return 0.0;
        }
        let mut out = 0.0;
        let inv_sr = 1.0 / sr;
        for i in 0..self.count {
            let tone = &mut self.tones[i];
            let local = self.age - tone.start;
            if local < 0.0 {
                continue;
            }
            // Soft attack removes the click at note onset.
            let attack = 1.0 - (-local / tone.attack).exp();
            let env = attack * (-local / tone.tau).exp();
            if env < 1e-4 {
                // advance phases anyway to keep them coherent
                for p in 0..MAX_PARTIALS {
                    tone.phase[p] =
                        (tone.phase[p] + TAU * tone.freq * tone.ratios[p] * inv_sr) % TAU;
                }
                continue;
            }
            let mut sample = 0.0;
            for p in 0..MAX_PARTIALS {
                let inc = TAU * tone.freq * tone.ratios[p] * inv_sr;
                tone.phase[p] = (tone.phase[p] + inc) % TAU;
                sample += tone.gains[p] * tone.phase[p].sin();
            }
            out += sample * env * tone.amp;
        }
        self.age += inv_sr;
        if self.age > 6.0 {
            self.active = false;
        }
        out
    }

    pub fn is_active(&self) -> bool {
        self.active
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rms(samples: &[f32]) -> f32 {
        let sum: f32 = samples.iter().map(|s| s * s).sum();
        (sum / samples.len() as f32).sqrt()
    }

    #[test]
    fn layers_are_audible_and_finite() {
        let sr = 48_000.0;
        let mut rain = LightRain::new(sr, 11);
        let mut brown = BrownNoise::new(sr, 33);
        let mut a = Vec::new();
        let mut c = Vec::new();
        for _ in 0..(sr as usize * 3) {
            a.push(rain.next());
            c.push(brown.next());
        }
        for (name, buf) in [("rain", &a), ("brown", &c)] {
            let r = rms(buf);
            assert!(r > 0.01, "{name} too quiet: {r}");
            assert!(r < 0.5, "{name} too loud: {r}");
            assert!(
                buf.iter().all(|s| s.is_finite()),
                "{name} produced invalid samples"
            );
        }
    }

    #[test]
    fn chimes_decay_to_silence() {
        let sr = 48_000.0;
        for kind in [
            NoteKind::WorkStart,
            NoteKind::WorkEnd,
            NoteKind::BreakStart,
            NoteKind::BreakEnd,
        ] {
            let mut voice = Voice::triggered(kind, sr);
            let mut peak: f32 = 0.0;
            for _ in 0..(sr as usize * 6) {
                let s = voice.next(sr);
                assert!(s.is_finite());
                peak = peak.max(s.abs());
            }
            assert!(peak > 0.05, "chime {kind:?} is silent");
            assert!(!voice.is_active(), "chime {kind:?} never stopped");
        }
    }
}
