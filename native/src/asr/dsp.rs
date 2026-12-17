//! Device-independent speech processing. All thresholds are in 16 kHz mono samples.
use std::collections::VecDeque;

pub(super) const HZ: u32 = 16_000;
pub(super) const BLOCK: usize = 320;
const PREROLL: usize = 4800;

/// Integrate across source sample boundaries, including fractional samples at
/// 44.1 kHz. Keep phase between WASAPI packets to avoid cumulative clock drift.
pub(super) struct Mono {
    rate: u32,
    phase: u32,
    sum: f32,
}
impl Mono {
    pub fn new(rate: u32) -> Self {
        Self {
            rate,
            phase: 0,
            sum: 0.,
        }
    }
    pub fn push(&mut self, value: f32, out: &mut Vec<f32>) {
        let mut remaining = HZ;
        while remaining > 0 {
            let weight = remaining.min(self.rate - self.phase);
            self.sum += value * weight as f32;
            self.phase += weight;
            remaining -= weight;
            if self.phase == self.rate {
                out.push((self.sum / self.rate as f32).clamp(-1., 1.));
                self.phase = 0;
                self.sum = 0.;
            }
        }
    }
}

pub(super) fn rms(samples: &[f32]) -> f32 {
    (samples.iter().map(|v| v * v).sum::<f32>() / samples.len().max(1) as f32).sqrt()
}

pub(super) struct Speech {
    pub pcm: Vec<f32>,
    pub start: u64,
    pub end: u64,
}

pub(super) struct Vad {
    noise: f32,
    ring: VecDeque<f32>,
    open: Option<Speech>,
    voiced: usize,
    quiet: usize,
}
impl Vad {
    pub fn new() -> Self {
        Self {
            noise: 0.004,
            ring: VecDeque::new(),
            open: None,
            voiced: 0,
            quiet: 0,
        }
    }
    pub fn voice(&mut self, frame: &[f32]) -> bool {
        let level = rms(frame);
        if level > (self.noise * 3.).max(0.004) {
            return true;
        }
        self.noise = (self.noise * 1.02).min(level.max(0.001));
        false
    }
    pub fn remember(&mut self, frame: &[f32]) {
        self.ring.extend(frame);
        self.ring.drain(..self.ring.len().saturating_sub(PREROLL));
    }
    pub fn preroll(&mut self) -> Vec<f32> {
        self.ring.drain(..).collect()
    }
    pub fn current(&self) -> Option<&Speech> {
        self.open.as_ref()
    }
    pub fn push(&mut self, frame: &[f32], end: u64) -> Option<Speech> {
        let active = self.voice(frame);
        if self.open.is_none() {
            if !active {
                self.remember(frame);
                return None;
            }
            self.open = Some(Speech {
                pcm: self.preroll(),
                start: end.saturating_sub(frame.len() as u64 / 16),
                end,
            });
        }
        let clip = self.open.as_mut().unwrap();
        clip.pcm.extend_from_slice(frame);
        if active {
            self.quiet = 0;
            self.voiced += frame.len();
            clip.end = end;
        } else {
            self.quiet += frame.len();
        }
        if self.quiet >= 4800 || clip.pcm.len() >= 160_000 {
            self.flush()
        } else {
            None
        }
    }
    pub fn flush(&mut self) -> Option<Speech> {
        let voiced = self.voiced;
        self.voiced = 0;
        self.quiet = 0;
        self.ring.clear();
        self.open.take().filter(|_| voiced >= 4000)
    }
}

pub(super) fn pcm16(samples: &[f32]) -> Vec<u8> {
    samples
        .iter()
        .flat_map(|v| {
            let scale = if *v < 0. { 32768. } else { 32767. };
            ((*v * scale) as i16).to_le_bytes()
        })
        .collect()
}
pub(super) fn wav(samples: &[f32]) -> Vec<u8> {
    let pcm = pcm16(samples);
    let len = pcm.len() as u32;
    let mut out = Vec::with_capacity(pcm.len() + 44);
    out.extend_from_slice(b"RIFF");
    out.extend_from_slice(&(36 + len).to_le_bytes());
    out.extend_from_slice(b"WAVEfmt ");
    out.extend_from_slice(&16u32.to_le_bytes());
    out.extend_from_slice(&1u16.to_le_bytes()); // integer PCM
    out.extend_from_slice(&1u16.to_le_bytes()); // mono
    out.extend_from_slice(&HZ.to_le_bytes());
    out.extend_from_slice(&(2 * HZ).to_le_bytes());
    out.extend_from_slice(&2u16.to_le_bytes());
    out.extend_from_slice(&16u16.to_le_bytes());
    out.extend_from_slice(b"data");
    out.extend_from_slice(&len.to_le_bytes());
    out.extend(pcm);
    out
}
