//! One authorized microphone. No device capture, audio files or secondary DSP.
//! The audio clock is based on samples, independent of network packet jitter.
use super::*;
use std::time::Duration;

struct Decoder {
    stream: u32,
    sequence: u32,
    rate: u32,
    mono: dsp::Mono,
    first: Instant,
    epoch: u64,
}

impl Decoder {
    fn new(stream: u32) -> Self {
        Self {
            stream,
            sequence: 0,
            rate: 0,
            mono: dsp::Mono::new(dsp::HZ),
            first: Instant::now(),
            epoch: 0,
        }
    }

    fn decode(&mut self, bytes: &[u8]) -> Result<input::Packet, &'static str> {
        if bytes.len() < 20 || &bytes[..4] != b"MCR1" {
            return Err("format");
        }
        let word = |i| u32::from_le_bytes(bytes[i..i + 4].try_into().unwrap());
        let rate = word(12);
        let size = rate / 50;
        if !matches!(rate, 16000 | 24000 | 32000 | 44100 | 48000 | 96000)
            || bytes.len() != 20 + 2 * size as usize
            || word(4) != self.stream
            || word(8) != self.sequence
            || word(16) != self.sequence.wrapping_mul(size)
            || (self.rate != 0 && rate != self.rate)
        {
            return Err("sequence");
        }
        if self.sequence == 0 {
            self.rate = rate;
            self.mono = dsp::Mono::new(rate);
            self.epoch = now().saturating_sub(20);
            self.first = Instant::now();
        }
        let offset = self.sequence as u64 * 20;
        let elapsed = self.first.elapsed().as_millis() as u64;
        if offset > elapsed + 500 || elapsed > offset + 1200 {
            return Err("clock");
        }
        let mut samples = Vec::with_capacity(BLOCK);
        for pair in bytes[20..].chunks_exact(2) {
            self.mono.push(
                i16::from_le_bytes([pair[0], pair[1]]) as f32 / 32768.,
                &mut samples,
            );
        }
        self.sequence += 1;
        Ok(input::Packet {
            samples,
            end: self.epoch + offset + 20,
        })
    }
}

pub struct BrowserMic {
    decoder: Decoder,
    tx: mpsc::SyncSender<input::Packet>,
    ready: Option<Sender<()>>,
    events: Events,
    peak: f32,
    last: Instant,
    signal: Option<Instant>,
}

impl BrowserMic {
    pub fn open(cfg: &Config, stream: u32, send: Sender<Value>) -> Result<(Self, Capture), String> {
        let backend = Backend::select(cfg)?;
        let language = cfg.language.clone();
        // Allow a short cold start. A stalled decoder must not accumulate minutes of speech.
        let (tx, rx) = mpsc::sync_channel(200);
        let (ready, opened) = mpsc::channel();
        let stop = Arc::new(AtomicBool::new(false));
        let cancel = stop.clone();
        let events = Events {
            me: true,
            send: send.clone(),
        };
        thread::Builder::new()
            .name("browser-asr".into())
            .spawn(move || {
                let events = Events { me: true, send };
                if opened.recv().is_ok() {
                    let result = std::panic::catch_unwind(|| {
                        let mut engine = backend.load(&language, &events, &cancel)?;
                        engine.status(&events);
                        engine.listen(rx, &language, &events)
                    })
                    .unwrap_or_else(|_| Err("浏览器语音识别中断 · Browser ASR stopped".to_owned()));
                    if let Err(message) = result {
                        events.emit(json!({"kind":"audioError","message":message}));
                    }
                }
                events.emit(json!({"kind":"audioStopped"}));
            })
            .map_err(|_| "Browser audio worker failed")?;
        let mic = Self {
            decoder: Decoder::new(stream),
            tx,
            ready: Some(ready),
            events,
            peak: 0.,
            last: Instant::now(),
            signal: None,
        };
        Ok((mic, Capture(stop)))
    }
    pub fn id(&self) -> u32 {
        self.decoder.stream
    }
    pub fn expired(&self) -> bool {
        self.last.elapsed() > Duration::from_millis(if self.ready.is_some() { 4000 } else { 1700 })
    }
    pub fn push(&mut self, data: &[u8]) -> Result<(), &'static str> {
        let packet = self.decoder.decode(data)?;
        let level = dsp::rms(&packet.samples);
        self.tx.try_send(packet).map_err(|_| "busy")?;
        self.last = Instant::now();
        self.peak = self.peak.max(level);
        if level > 0.004 {
            self.signal = Some(self.last)
        }
        if let Some(open) = self.ready.take() {
            self.events
                .emit(json!({"kind":"capturing","state":"running"}));
            open.send(()).map_err(|_| "closed")?;
        }
        let frames = self.decoder.sequence;
        if frames == 1 || frames.is_multiple_of(5) {
            let state = if self.signal.is_some_and(|t| t.elapsed().as_millis() < 2500) {
                "ok"
            } else if frames < 125 {
                "running"
            } else {
                "silent"
            };
            self.events
                .emit(json!({"kind":"audio","state":state,"level":self.peak,"frames":frames}));
            self.peak = 0.;
        }
        Ok(())
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    fn packet(rate: u32, i: u32) -> Vec<u8> {
        let mut v = b"MCR1".to_vec();
        for x in [37u32, i, rate, i.wrapping_mul(rate / 50)] {
            v.extend(x.to_le_bytes())
        }
        for _ in 0..rate / 50 {
            v.extend(16384i16.to_le_bytes())
        }
        v
    }
    #[test]
    fn pcm_clock_and_sequence() {
        for rate in [16000, 24000, 32000, 44100, 48000, 96000] {
            let mut d = Decoder::new(37);
            let first = d.decode(&packet(rate, 0)).unwrap();
            assert_eq!(first.samples.len(), 320);
            assert!(first.samples.iter().all(|x| (x - 0.5).abs() < 1e-5));
            for invalid in [vec![], packet(rate, 0), packet(rate, 2), packet(8000, 1)] {
                assert!(d.decode(&invalid).is_err());
            }
            assert_eq!(d.decode(&packet(rate, 1)).unwrap().end, first.end + 20);
        }
    }
    #[test]
    fn no_spoofed_stream_or_runaway_buffer() {
        let mut d = Decoder::new(39);
        assert!(d.decode(&packet(16000, 0)).is_err());
        let mut d = Decoder::new(37);
        assert!((0..40).any(|i| d.decode(&packet(16000, i)).is_err()));
    }
}
