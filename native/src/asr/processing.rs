//! Microphone conditioning runs on the device owner, outside the WASAPI callback.
//! The render FIFO never enters the transcription or meter channel.
use super::dsp::HZ;
use sonora::{
    config::{AdaptiveDigital, EchoCanceller, GainController2, NoiseSuppression},
    AudioProcessing, Config, StreamConfig,
};
use std::collections::VecDeque;

const FRAME: usize = HZ as usize / 100;
const MAX_REFERENCE: usize = FRAME * 10;
const FAILED: &str = "麦克风音频处理失败，请重新开启 · Microphone processing failed";

pub(super) struct Processor {
    engine: AudioProcessing,
    aec: bool,
    reference: VecDeque<f32>,
    mic: [f32; FRAME],
    used: usize,
}

impl Processor {
    pub(super) fn new(aec: bool) -> Self {
        let config = Config {
            echo_canceller: aec.then(EchoCanceller::default),
            noise_suppression: Some(NoiseSuppression::default()),
            // Digital gain only. Never move the Windows input slider shared
            // with the meeting client, or start with a large fixed boost.
            gain_controller2: Some(GainController2 {
                adaptive_digital: Some(AdaptiveDigital {
                    initial_gain_db: 8.,
                    max_gain_db: 24.,
                    ..Default::default()
                }),
                ..Default::default()
            }),
            ..Default::default()
        };
        let engine = AudioProcessing::builder()
            .config(config)
            .capture_config(StreamConfig::new(HZ as _, 1))
            .render_config(StreamConfig::new(HZ as _, 1))
            .build();
        Self {
            engine,
            aec,
            reference: VecDeque::with_capacity(MAX_REFERENCE),
            mic: [0.; FRAME],
            used: 0,
        }
    }

    pub(super) fn render(&mut self, samples: &[f32]) -> Result<(), String> {
        if !self.aec {
            return Ok(());
        }
        let samples = &samples[samples.len().saturating_sub(MAX_REFERENCE)..];
        if !samples.iter().all(|x| x.is_finite()) {
            return Err(FAILED.into());
        }
        let discard = (self.reference.len() + samples.len()).saturating_sub(MAX_REFERENCE);
        self.reference.drain(..discard);
        self.reference.extend(samples);
        Ok(())
    }

    fn frame(&mut self) -> Result<[f32; FRAME], String> {
        let mut dst = [0.; FRAME];
        if self.aec {
            // Silent WASAPI render devices need not issue callbacks. Keep the
            // render clock ticking once per capture frame even during silence.
            let mut playback = [0.; FRAME];
            let count = FRAME.min(self.reference.len());
            for (target, sample) in playback.iter_mut().zip(self.reference.drain(..count)) {
                *target = sample;
            }
            self.engine
                .process_render_f32(&[&playback], &mut [&mut [0.; FRAME]])
                .map_err(|_| FAILED)?;
        }
        self.engine
            .process_capture_f32(&[&self.mic], &mut [&mut dst])
            .map_err(|_| FAILED)?;
        if !dst.iter().all(|x| x.is_finite()) {
            return Err(FAILED.into());
        }
        self.used = 0;
        Ok(dst.map(|x| x.clamp(-1., 1.)))
    }

    pub(super) fn capture(&mut self, mut samples: &[f32]) -> Result<Vec<f32>, String> {
        if !samples.iter().all(|x| x.is_finite()) {
            return Err(FAILED.into());
        }
        let mut result = Vec::with_capacity((samples.len() + self.used) / FRAME * FRAME);
        while !samples.is_empty() {
            let n = (FRAME - self.used).min(samples.len());
            self.mic[self.used..self.used + n].copy_from_slice(&samples[..n]);
            self.used += n;
            samples = &samples[n..];
            if self.used == FRAME {
                result.extend(self.frame()?);
            }
        }
        Ok(result)
    }

    pub(super) fn flush(&mut self) -> Result<Vec<f32>, String> {
        let n = self.used;
        if n == 0 {
            return Ok(Vec::new());
        }
        self.mic[n..].fill(0.);
        Ok(self.frame()?[..n].to_vec())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::asr::dsp::rms;

    fn speech(data: &[u8]) -> Vec<f32> {
        let i = data.windows(4).position(|tag| tag == b"data").unwrap() + 4;
        let bytes = u32::from_le_bytes(data[i..i + 4].try_into().unwrap()) as usize;
        data[i + 4..i + 4 + bytes]
            .chunks_exact(2)
            .map(|p| i16::from_le_bytes([p[0], p[1]]) as f32 / 32768.)
            .collect()
    }
    fn noise(n: usize) -> Vec<f32> {
        let mut state = 73u32;
        (0..n)
            .map(|_| {
                state = state.wrapping_mul(1664525).wrapping_add(1013904223);
                state as i32 as f32 / i32::MAX as f32
            })
            .collect()
    }
    fn simulate(aec: bool, reference: &[f32], input: &[f32]) -> Vec<f32> {
        let mut p = Processor::new(aec);
        let mut output = Vec::new();
        for (i, block) in input.chunks(FRAME).enumerate() {
            if let Some(play) = reference.get(i * FRAME..(i + 1) * FRAME) {
                p.render(play).unwrap();
            }
            output.extend(p.capture(block).unwrap());
        }
        output.extend(p.flush().unwrap());
        assert_eq!(input.len(), output.len());
        assert!(output.iter().all(|v| v.is_finite() && v.abs() <= 1.));
        output
    }

    #[test]
    fn arbitrary_packet_sizes_are_lossless_in_duration_and_bounded() {
        let mut p = Processor::new(true);
        p.render(&[0.; 5000]).unwrap();
        assert_eq!(p.reference.len(), MAX_REFERENCE);
        let mut total = 0;
        for i in [1, 79, 70, 320, 191, 17] {
            total += p.capture(&vec![0.; i]).unwrap().len();
        }
        assert_eq!(total + p.flush().unwrap().len(), 678);
        assert!(p.flush().unwrap().is_empty());
        assert!(p.capture(&[f32::NAN]).is_err());
        assert!(p.render(&[f32::INFINITY]).is_err());
    }

    #[test]
    fn noise_is_reduced_even_without_a_reference_device() {
        let input: Vec<_> = noise(2 * HZ as usize).iter().map(|x| 0.018 * x).collect();
        let out = simulate(false, &[], &input);
        let ratio = rms(&out[16000..]) / rms(&input[16000..]);
        println!("Steady noise level change: {:.2} dB", 20. * ratio.log10());
        assert!(ratio < 0.65);
    }

    #[test]
    fn adaptive_gain_raises_quiet_speech_but_limits_peaks() {
        let voice = speech(include_bytes!(
            "../../../resources/test-audio/asr-test-zh.wav"
        ));
        let mut input: Vec<_> = voice
            .iter()
            .cycle()
            .take(8 * 16000)
            .map(|&x| x * 0.05)
            .collect();
        input.extend([1.; FRAME * 2]);
        let out = simulate(false, &[], &input);
        let ratio = rms(&out[64000..128000]) / rms(&input[64000..128000]);
        println!("Quiet speech level change: {:.2} dB", 20. * ratio.log10());
        assert!(ratio > 1.35);
    }

    #[test]
    fn cancels_delayed_playback_without_muting_a_different_near_voice() {
        let source = speech(include_bytes!(
            "../../../resources/test-audio/asr-test-en.wav"
        ));
        let voice = speech(include_bytes!(
            "../../../resources/test-audio/asr-test-zh.wav"
        ));
        let n = 12 * 16000;
        let render: Vec<_> = source.iter().cycle().take(n).copied().collect();
        let mut echo = vec![0.; n];
        for i in 1200..n {
            echo[i] = render[i - 800] * 0.41 + render[i - 1165] * 0.15;
        }
        let mixed_at = 8 * 16000;
        let compare = simulate(false, &[], &echo[..mixed_at]);
        for (x, v) in echo[mixed_at..].iter_mut().zip(voice.iter().cycle()) {
            *x += *v;
        }
        let out = simulate(true, &render, &echo);
        let erle = rms(&compare[64000..mixed_at]) / rms(&out[64000..mixed_at]).max(1e-8);
        let near = rms(&out[mixed_at + 16000..]);
        println!(
            "Additional echo attenuation vs NS+AGC: {:.2} dB, double-talk RMS {:.4}",
            20. * erle.log10(),
            near
        );
        assert!(erle > 2.0);
        assert!(near > rms(&voice) * 0.12);
        let silent = simulate(true, &render[..16000], &[0.; 16000]);
        assert!(rms(&silent) < 0.001);
    }
}
