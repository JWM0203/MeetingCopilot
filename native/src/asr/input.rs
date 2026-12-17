//! The WASAPI owner must be able to stop even while an ASR provider is blocked.
use super::{
    dsp::{rms, Mono, BLOCK, HZ},
    processing::Processor,
    Events, Stop,
};
use crate::data::now;
use cpal::{
    platform::{WasapiDevice, WasapiHost},
    traits::{DeviceTrait, HostTrait, StreamTrait},
    FromSample, SampleFormat, SizedSample,
};
use serde_json::json;
use std::{
    sync::{
        atomic::Ordering,
        mpsc::{self, Receiver, SyncSender, TryRecvError, TrySendError},
        Mutex,
    },
    time::{Duration, Instant},
};

const LOST: &str = "设备断开，请检查设备后手动重启 · Audio device lost. Restart input manually.";
const MISSING: &str =
    "设备不可用或名称重复，请刷新后重选 · Device missing or ambiguous. Refresh and reselect.";
const OVERFLOW: &str = "识别积压，已停止输入 · ASR backlog. Input stopped.";
const METER_OVERRUN: &str = "音频缓冲区已满 · Audio buffer overrun";
const REFERENCE_PACKETS: usize = 16;
const REFERENCE_HORIZON_MS: u64 = 100;

// CPAL 0.15 exposes WASAPI endpoint identity through Eq (IMMDevice::GetId),
// but does not expose the ID itself. A repeated display name therefore gets
// a per-process token. Never resolve a stale choice by enumeration order.
struct Binding<T> {
    name: String,
    endpoint: T,
    token: String,
}

fn identify<T: Eq + Clone>(
    known: &mut Vec<Binding<T>>,
    active: Vec<(String, T)>,
) -> Vec<(String, T)> {
    for (name, endpoint) in &active {
        if !known
            .iter()
            .any(|b| b.endpoint == *endpoint && b.name == *name)
        {
            known.push(Binding {
                name: name.clone(),
                endpoint: endpoint.clone(),
                token: uuid::Uuid::new_v4().simple().to_string()[..12].to_string(),
            });
        }
    }
    active
        .into_iter()
        .map(|(name, endpoint)| {
            let mut same = known.iter().filter(|b| b.name == name);
            if same.clone().nth(1).is_some() {
                let matched = same
                    .find(|b| b.endpoint == endpoint)
                    .expect("endpoint just registered");
                (format!("[{}] {}", matched.token, name), endpoint)
            } else {
                (name, endpoint)
            }
        })
        .collect()
}

fn endpoints() -> Result<Vec<(String, WasapiDevice)>, String> {
    static KNOWN: Mutex<Vec<Binding<WasapiDevice>>> = Mutex::new(Vec::new());
    let host = WasapiHost::new().map_err(|_| MISSING)?;
    let active = host
        .input_devices()
        .map_err(|_| MISSING)?
        .filter_map(|d| Some((d.name().ok()?.trim().to_owned(), d)))
        .filter(|(name, _)| !name.is_empty())
        .collect();
    let mut known = KNOWN.lock().map_err(|_| MISSING)?;
    Ok(identify(&mut known, active))
}

fn selected<T>(available: Vec<(String, T)>, mic: &str) -> Result<T, String> {
    let mut choices = available.into_iter().filter(|(name, _)| name == mic);
    match (choices.next(), choices.next()) {
        (Some((_, dev)), None) => Ok(dev),
        _ => Err(MISSING.into()),
    }
}

pub fn devices() -> Vec<String> {
    endpoints()
        .unwrap_or_default()
        .into_iter()
        .map(|(name, _)| name)
        .collect()
}

pub(super) fn failure_state(message: &str) -> &'static str {
    if matches!(message, MISSING | LOST) {
        "no-device"
    } else {
        "failed"
    }
}

pub(super) struct Packet {
    pub samples: Vec<f32>,
    pub end: u64,
}

fn stream<T: SizedSample>(
    dev: &cpal::Device,
    fmt: &cpal::StreamConfig,
    tx: SyncSender<Packet>,
    fail: SyncSender<&'static str>,
    stop: Stop,
) -> Result<cpal::Stream, String>
where
    f32: FromSample<T>,
{
    let channels = fmt.channels as usize;
    let rate = fmt.sample_rate.0 as usize;
    let mut mono = Mono::new(fmt.sample_rate.0);
    let error = fail.clone();
    dev.build_input_stream(
        fmt,
        move |data: &[T], _| {
            if stop.load(Ordering::Relaxed) {
                return;
            }
            let end = now();
            let output_len = (data.len() / channels * HZ as usize).div_ceil(rate);
            let mut samples = Vec::with_capacity(output_len);
            for src in data.chunks_exact(channels) {
                let value = src.iter().map(|v| v.to_sample::<f32>()).sum::<f32>() / channels as f32;
                mono.push(if value.is_finite() { value } else { 0. }, &mut samples);
            }
            if !samples.is_empty()
                && matches!(
                    tx.try_send(Packet { samples, end }),
                    Err(TrySendError::Full(_))
                )
            {
                let _ = fail.try_send(METER_OVERRUN);
            }
        },
        move |_| {
            let _ = error.try_send(LOST);
        },
        None,
    )
    .map_err(|_| {
        "无法打开设备，请检查权限及独占模式 · Check device access and exclusive mode.".into()
    })
}

fn open(
    me: bool,
    mic: &str,
    tx: SyncSender<Packet>,
    fail: SyncSender<&'static str>,
    stop: Stop,
) -> Result<cpal::Stream, String> {
    let host = cpal::default_host();
    // CPAL's Windows backend sets AUDCLNT_STREAMFLAGS_LOOPBACK when an
    // input stream is built from a render device. Never substitute a mic.
    let device = if !me {
        host.default_output_device()
    } else if mic.is_empty() {
        host.default_input_device()
    } else {
        Some(selected(endpoints()?, mic)?.into())
    }
    .ok_or(MISSING)?;
    let config = if me {
        device.default_input_config()
    } else {
        device.default_output_config()
    }
    .map_err(|_| "无法读取音频格式 · Cannot read device format")?;
    let fmt = config.config();
    if fmt.channels == 0 || fmt.sample_rate.0 == 0 {
        return Err(LOST.into());
    }
    match config.sample_format() {
        SampleFormat::F32 => stream::<f32>(&device, &fmt, tx, fail, stop),
        SampleFormat::I16 => stream::<i16>(&device, &fmt, tx, fail, stop),
        SampleFormat::I32 => stream::<i32>(&device, &fmt, tx, fail, stop),
        SampleFormat::I64 => stream::<i64>(&device, &fmt, tx, fail, stop),
        SampleFormat::U8 => stream::<u8>(&device, &fmt, tx, fail, stop),
        _ => Err("不支持的音频格式 · Unsupported audio format".into()),
    }
}

/// Private render reference. The microphone owns it regardless of whether
/// the user is also transcribing system output. No meter or ASR sink here.
struct Reference<S> {
    stream: Option<S>,
    packets: Receiver<Packet>,
    errors: Receiver<&'static str>,
    ahead: Option<Packet>,
}

impl Reference<cpal::Stream> {
    fn start(stop: Stop) -> Result<Self, String> {
        let (tx, packets) = mpsc::sync_channel(REFERENCE_PACKETS);
        let (fail, errors) = mpsc::sync_channel(2);
        let stream = open(false, "", tx, fail, stop.clone())?;
        if stop.load(Ordering::Acquire) {
            return Err(LOST.into());
        }
        stream.play().map_err(|_| LOST)?;
        Ok(Self {
            stream: Some(stream),
            packets,
            errors,
            ahead: None,
        })
    }
}

impl<S> Reference<S> {
    // A missing render packet is common when output is silent. Processor
    // consumes just the required samples for each mic block, filling gaps
    // with zeroes and limiting queued render history to 100 ms.
    fn feed(
        &mut self,
        end: u64,
        mut render: impl FnMut(&[f32]) -> Result<(), String>,
    ) -> Result<bool, String> {
        if self.stream.is_some()
            && self
                .errors
                .try_iter()
                .take(2)
                .any(|message| message != METER_OVERRUN)
        {
            return Ok(false);
        }
        // Never wait for the render clock. Cap work even if the other
        // device is producing callbacks faster than we can consume them.
        for _ in 0..=REFERENCE_PACKETS {
            let packet = if let Some(next) = self.ahead.take() {
                next
            } else {
                match self.packets.try_recv() {
                    Ok(packet) => packet,
                    Err(TryRecvError::Empty) => break,
                    Err(TryRecvError::Disconnected) => return Ok(self.stream.is_none()),
                }
            };
            if packet.end > end {
                self.ahead = Some(packet);
                break;
            }
            if end.saturating_sub(packet.end) <= REFERENCE_HORIZON_MS {
                render(&packet.samples)?;
            }
        }
        Ok(true)
    }
}

struct Microphone<S> {
    processor: Processor,
    reference: Option<Reference<S>>,
    last_end: u64,
}
impl<S> Microphone<S> {
    fn new(reference: Option<Reference<S>>, events: &Events) -> Self {
        let aec = reference.is_some();
        let processor = Processor::new(aec);
        events.emit(json!({"kind":"micProcessing","aec":aec}));
        Self {
            processor,
            reference,
            last_end: 0,
        }
    }
    fn process(&mut self, packet: Packet, events: &Events) -> Result<Packet, String> {
        let mut tail = None;
        if let Some(reference) = &mut self.reference {
            if !reference.feed(packet.end, |samples| self.processor.render(samples))? {
                // The render endpoint vanished. Drain the previous DSP's
                // partial block before continuing with NS and AGC only.
                self.reference = None;
                tail = Some(self.processor.flush()?);
                self.processor = Processor::new(false);
                events.emit(json!({"kind":"micProcessing","aec":false}));
            }
        }
        self.last_end = packet.end;
        let processed = self.processor.capture(&packet.samples)?;
        let samples = if let Some(mut pending) = tail {
            pending.extend(processed);
            pending
        } else {
            processed
        };
        Ok(Packet {
            samples,
            end: self.last_end,
        })
    }
    fn stop_reference(&mut self) {
        if let Some(reference) = &mut self.reference {
            reference.stream.take();
        }
    }
    fn flush(&mut self) -> Result<Packet, String> {
        Ok(Packet {
            samples: self.processor.flush()?,
            end: self.last_end,
        })
    }
}

pub(super) fn capture(
    mic: &str,
    events: &Events,
    stop: Stop,
    out: SyncSender<Packet>,
    ready: mpsc::Sender<()>,
) -> Result<(), String> {
    monitor(mic, events, stop, Some((out, ready)))
}

pub(super) fn preview(mic: &str, events: &Events, stop: Stop) -> Result<(), String> {
    // No provider, transcription queue, file, or inference process in preview mode.
    monitor(mic, events, stop, None)
}

struct Meter {
    start: Instant,
    signal: Option<Instant>,
    peak: f32,
    frames: u64,
}
impl Meter {
    fn new(start: Instant) -> Self {
        Self {
            start,
            signal: None,
            peak: 0.,
            frames: 0,
        }
    }
    fn push(&mut self, samples: &[f32], now: Instant) {
        let level = rms(samples);
        self.peak = self.peak.max(level);
        self.frames += 1;
        if level > 0.004 {
            self.signal = Some(now)
        }
    }
    fn report(&mut self, now: Instant) -> serde_json::Value {
        let window = Duration::from_millis(2500);
        let state = if self
            .signal
            .is_some_and(|last| now.duration_since(last) < window)
        {
            "ok"
        } else if now.duration_since(self.start) < window {
            "running"
        } else {
            "silent"
        };
        let level = std::mem::take(&mut self.peak);
        json!({"kind":"audio","frames":self.frames,"level":level,"state":state})
    }
}

fn monitor(
    mic: &str,
    events: &Events,
    stop: Stop,
    recognition: Option<(SyncSender<Packet>, mpsc::Sender<()>)>,
) -> Result<(), String> {
    if stop.load(Ordering::Acquire) {
        return Ok(());
    }
    let (tx, rx) = mpsc::sync_channel(128);
    let (fail, errors) = mpsc::sync_channel(2);
    let stream = open(events.me, mic, tx, fail, stop.clone())?;
    if stop.load(Ordering::Acquire) {
        return Ok(());
    }
    let reference = if events.me {
        Reference::start(stop.clone()).ok()
    } else {
        None
    };
    if stop.load(Ordering::Acquire) {
        return Ok(());
    }
    stream.play().map_err(|_| LOST)?;
    pump(events, stop, recognition, (stream, reference), rx, errors)
}

fn pump<S>(
    events: &Events,
    stop: Stop,
    recognition: Option<(SyncSender<Packet>, mpsc::Sender<()>)>,
    streams: (S, Option<Reference<S>>),
    rx: mpsc::Receiver<Packet>,
    errors: mpsc::Receiver<&'static str>,
) -> Result<(), String> {
    if !events.emit(json!({"kind":"capturing","state":"running"})) {
        return Ok(());
    }
    let (stream, reference) = streams;
    let mut mic = events.me.then(|| Microphone::new(reference, events));
    let out = if let Some((out, ready)) = recognition {
        if ready.send(()).is_err() {
            return Ok(());
        }
        Some(out)
    } else {
        None
    };
    let mut meter = Instant::now();
    let mut levels = Meter::new(meter);
    let mut last = None;
    let mut filled = 0;
    let mut result = Ok(());
    while !stop.load(Ordering::Acquire) {
        if let Ok(message) = errors.try_recv() {
            result = Err(message.into());
            break;
        }
        match rx.recv_timeout(Duration::from_millis(20)) {
            Ok(packet) => {
                last = Some(Instant::now());
                filled = 0;
                let packet = if let Some(mic) = &mut mic {
                    mic.process(packet, events)?
                } else {
                    packet
                };
                if packet.samples.is_empty() {
                    continue;
                }
                levels.push(&packet.samples, Instant::now());
                if out
                    .as_ref()
                    .is_some_and(|sink| sink.try_send(packet).is_err())
                {
                    result = Err(OVERFLOW.into());
                    break;
                }
            }
            Err(mpsc::RecvTimeoutError::Disconnected) => {
                result = Err(LOST.into());
                break;
            }
            Err(mpsc::RecvTimeoutError::Timeout) => {
                // A render endpoint may deliver no callbacks while nothing plays.
                // Supply just enough timed silence to close VAD and idle WS tasks.
                if !events.me
                    && last.is_some_and(|t| t.elapsed() >= Duration::from_millis(80))
                    && filled < 550
                {
                    filled += 1;
                    if out.as_ref().is_some_and(|sink| {
                        sink.try_send(Packet {
                            samples: vec![0.; BLOCK],
                            end: now(),
                        })
                        .is_err()
                    }) {
                        result = Err(OVERFLOW.into());
                        break;
                    }
                }
            }
        }
        if meter.elapsed() >= Duration::from_millis(100) {
            if !events.emit(levels.report(Instant::now())) {
                break;
            }
            meter = Instant::now();
        }
    }
    drop(stream);
    if let Some(mic) = &mut mic {
        mic.stop_reference()
    }
    if let Some(out) = out {
        for packet in rx.try_iter() {
            let packet = if let Some(mic) = &mut mic {
                mic.process(packet, events)?
            } else {
                packet
            };
            if packet.samples.is_empty() {
                continue;
            }
            if out.try_send(packet).is_err() {
                return Err(OVERFLOW.into());
            }
        }
        if let Some(mic) = &mut mic {
            let packet = mic.flush()?;
            if !packet.samples.is_empty() && out.try_send(packet).is_err() {
                return Err(OVERFLOW.into());
            }
        }
    }
    result
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::{atomic::AtomicBool, Arc};

    // Intentionally silent. A quiet room is a valid result. Exercise the same
    // local preview as the settings screen with an unusable ASR configuration.
    #[test]
    #[ignore = "Opens the physical default microphone and private loopback for three seconds"]
    fn real_microphone_preview_local_only() {
        let cfg = crate::data::Config {
            backend: "preview-only".into(),
            ..Default::default()
        };
        let (send, updates) = mpsc::channel();
        let handle = super::super::preview(&cfg, true, send).unwrap();
        let mut opened = false;
        let mut aec = None;
        let mut frames = 0;
        let mut ticks = 0;
        let mut signal = false;
        let mut deadline = Instant::now() + Duration::from_secs(8);
        while Instant::now() < deadline {
            let event =
                match updates.recv_timeout(deadline.saturating_duration_since(Instant::now())) {
                    Ok(event) => event,
                    Err(mpsc::RecvTimeoutError::Timeout) => break,
                    Err(_) => panic!("Preview ended before stop"),
                };
            assert_eq!(event["me"], true);
            match event["kind"].as_str() {
                Some("capturing") => {
                    assert!(!opened);
                    opened = true;
                    deadline = Instant::now() + Duration::from_secs(3);
                }
                Some("micProcessing") => aec = Some(event["aec"].as_bool().unwrap()),
                Some("audio") => {
                    assert!(opened && aec.is_some());
                    assert!(event.as_object().unwrap().keys().all(|k| matches!(
                        k.as_str(),
                        "kind" | "me" | "state" | "level" | "frames"
                    )));
                    let level = event["level"].as_f64().unwrap();
                    assert!((0.0..=1.0).contains(&level));
                    let total = event["frames"].as_u64().unwrap();
                    assert!(total >= frames);
                    frames = total;
                    ticks += 1;
                    signal |= event["state"] == "ok";
                }
                Some("audioError") => panic!("Local microphone unavailable: {}", event["message"]),
                _ => panic!("Unexpected preview event"),
            }
        }
        drop(handle);
        let until = Instant::now() + Duration::from_secs(4);
        loop {
            let event = updates
                .recv_timeout(until.saturating_duration_since(Instant::now()))
                .expect("Missing audioStopped");
            match event["kind"].as_str() {
                Some("audioStopped") => break,
                Some("micProcessing") => aec = Some(event["aec"].as_bool().unwrap()),
                Some("audio") => {}
                _ => panic!("Unexpected preview shutdown event"),
            }
        }
        assert!(
            opened && ticks > 0 && frames > 0,
            "No microphone frames reached the local meter"
        );
        let enabled = aec.expect("Missing microphone processing state");
        println!("Local mic preview. AEC enabled={enabled}, frames={frames}, meter ticks={ticks}, signal={signal}, stopped=true");
    }

    fn packet(end: u64, level: f32, len: usize) -> Packet {
        Packet {
            end,
            samples: vec![level; len],
        }
    }

    fn mock_reference<S>(
        stream: S,
    ) -> (Reference<S>, SyncSender<Packet>, SyncSender<&'static str>) {
        let (tx, packets) = mpsc::sync_channel(REFERENCE_PACKETS);
        let (fail, errors) = mpsc::sync_channel(2);
        (
            Reference {
                stream: Some(stream),
                packets,
                errors,
                ahead: None,
            },
            tx,
            fail,
        )
    }

    #[test]
    fn render_clock_drops_stale_packets_and_holds_future_samples() {
        let (mut reference, tx, fail) = mock_reference(());
        tx.send(packet(80, 0.8, 160)).unwrap();
        tx.send(packet(290, 0.25, 160)).unwrap();
        tx.send(packet(310, 0.5, 160)).unwrap();
        fail.try_send(METER_OVERRUN).unwrap();
        let mut seen = Vec::new();
        let mut render = |samples: &[f32]| {
            seen.push(samples[0]);
            Ok(())
        };
        assert!(reference.feed(300, &mut render).unwrap());
        assert!(reference.feed(305, &mut render).unwrap());
        assert!(reference.feed(310, &mut render).unwrap());
        assert!(reference.feed(9999, &mut render).unwrap());
        assert_eq!(seen, vec![0.25, 0.5]);
        tx.try_send(packet(10000, 0.2, 160)).unwrap();
        assert_eq!(
            reference.feed(10000, |_| Err("render failure".into())),
            Err("render failure".into())
        );
        drop(tx);
        assert!(!reference.feed(10010, |_| unreachable!()).unwrap());
    }

    #[test]
    fn render_loss_preserves_processed_tail_and_keeps_mic_processing() {
        let (send, updates) = mpsc::channel();
        let events = Events { me: true, send };
        let (reference, tx, fail) = mock_reference(());
        let mut mic = Microphone::new(Some(reference), &events);
        assert_eq!(updates.try_recv().unwrap()["aec"], true);
        assert!(mic
            .process(packet(100, 0., 91), &events)
            .unwrap()
            .samples
            .is_empty());
        fail.try_send(LOST).unwrap();
        let transition = mic.process(packet(110, 0., 171), &events).unwrap();
        assert_eq!(updates.try_recv().unwrap()["aec"], false);
        assert!(tx.try_send(packet(120, 1., 160)).is_err());
        let tail = mic.flush().unwrap();
        assert_eq!(transition.samples.len() + tail.samples.len(), 262);
        assert_eq!(tail.end, 110);
        assert!(updates.try_recv().is_err());
    }

    #[test]
    fn unavailable_reference_does_not_bypass_processor() {
        let (send, updates) = mpsc::channel();
        let events = Events { me: true, send };
        let mut mic = Microphone::<()>::new(None, &events);
        assert_eq!(
            updates.try_recv().unwrap(),
            json!({"kind":"micProcessing","aec":false,"me":true})
        );
        assert!(mic
            .process(packet(10, 0.3, 80), &events)
            .unwrap()
            .samples
            .is_empty());
        assert_eq!(
            mic.process(packet(15, 0.3, 80), &events)
                .unwrap()
                .samples
                .len(),
            160
        );
    }

    #[test]
    fn processing_errors_stop_without_delivering_raw_audio() {
        for invalid_reference in [true, false] {
            let (send, updates) = mpsc::channel();
            let events = Events { me: true, send };
            let (reference, render, _fail) = mock_reference(());
            let (input, packets) = mpsc::sync_channel(4);
            let (_keep, errors) = mpsc::channel();
            let (out, audio) = mpsc::sync_channel(4);
            let (ready, _started) = mpsc::channel();
            let stop = Arc::new(AtomicBool::new(false));
            render
                .try_send(packet(
                    80,
                    if invalid_reference { f32::NAN } else { 0. },
                    160,
                ))
                .unwrap();
            input
                .try_send(packet(
                    90,
                    if invalid_reference { 0.8 } else { f32::NAN },
                    160,
                ))
                .unwrap();
            drop(input);
            let result = pump(
                &events,
                stop,
                Some((out, ready)),
                ((), Some(reference)),
                packets,
                errors,
            );
            assert!(result.is_err());
            assert!(audio.try_recv().is_err());
            assert!(updates.try_iter().all(|event| event["kind"] != "audio"));
        }
    }

    #[test]
    fn mic_pump_keeps_playback_private_in_preview_and_live_capture() {
        for live in [false, true] {
            let (send, updates) = mpsc::channel();
            let events = Events { me: true, send };
            let (primary, primary_closed) = mpsc::channel::<()>();
            let (aux, aux_closed) = mpsc::channel::<()>();
            let (reference, render, _fail) = mock_reference(aux);
            let (input, packets) = mpsc::sync_channel(8);
            let (_keep, errors) = mpsc::channel();
            let (out, audio) = mpsc::sync_channel(8);
            let (ready, started) = mpsc::channel();
            render.try_send(packet(100, 0.9, 640)).unwrap();
            input.try_send(packet(100, 0., 640)).unwrap();
            input.try_send(packet(105, 0., 75)).unwrap();
            let stop = Arc::new(AtomicBool::new(false));
            let handle = super::super::Capture(stop.clone());
            let worker = std::thread::spawn(move || {
                pump(
                    &events,
                    stop,
                    live.then_some((out, ready)),
                    (primary, Some(reference)),
                    packets,
                    errors,
                )
            });
            let limit = Duration::from_secs(4);
            assert_eq!(updates.recv_timeout(limit).unwrap()["kind"], "capturing");
            assert_eq!(updates.recv_timeout(limit).unwrap()["aec"], true);
            let report = updates.recv_timeout(limit).unwrap();
            drop(handle);
            worker.join().unwrap().unwrap();
            assert!(primary_closed.recv().is_err() && aux_closed.recv().is_err());
            assert_eq!(report["kind"], "audio");
            assert!(report["level"].as_f64().unwrap() < 0.004);
            assert_ne!(report["state"], "ok");
            assert_eq!(started.try_recv().is_ok(), live);
            let samples: Vec<_> = audio.try_iter().flat_map(|p| p.samples).collect();
            assert_eq!(samples.len(), if live { 715 } else { 0 });
            assert!(rms(&samples) < 0.004);
        }
    }

    #[test]
    fn duplicate_names_never_resolve_by_position_or_stale_selection() {
        let mut known = Vec::new();
        let mic = |id| ("USB mic".to_owned(), id);
        let first = identify(&mut known, vec![mic(1)]);
        assert_eq!(selected(first, "USB mic"), Ok(1));
        let available = identify(&mut known, vec![mic(1), mic(2)]);
        let choice = available[0].0.clone();
        assert_ne!(choice, available[1].0);
        assert!(selected(available, "USB mic").is_err());
        let reordered = identify(&mut known, vec![mic(2), mic(1)]);
        assert_eq!(selected(reordered, &choice), Ok(1));
        let unplugged = identify(&mut known, vec![mic(2)]);
        assert!(selected(unplugged.clone(), &choice).is_err());
        assert!(selected(unplugged, "USB mic").is_err());
        let replacement = identify(&mut Vec::new(), vec![mic(2)]);
        assert!(selected(replacement, &choice).is_err());
        assert!(selected(vec![mic(1), mic(2)], "USB mic").is_err());
    }

    #[test]
    fn preview_meter_reports_idle_and_recent_sound_without_samples() {
        let start = Instant::now();
        let mut levels = Meter::new(start);
        let time = |ms| start + Duration::from_millis(ms);
        assert_eq!(levels.report(start)["state"], "running");
        levels.push(&[0.001; 320], time(2000));
        assert_eq!(levels.report(time(2500))["state"], "silent");
        levels.push(&[0.5; 320], time(3100));
        assert_eq!(
            levels.report(time(3200)),
            json!({"kind":"audio","state":"ok","frames":2,"level":0.5})
        );
        assert_eq!(levels.report(time(5599))["state"], "ok");
        assert_eq!(levels.report(time(5600))["state"], "silent");
        assert_eq!(failure_state(MISSING), "no-device");
        assert_eq!(failure_state(LOST), "no-device");
        assert_eq!(failure_state(METER_OVERRUN), "failed");
    }

    #[test]
    fn preview_pump_emits_meter_only_and_handle_releases_source() {
        let (send, updates) = mpsc::channel();
        let events = Events { me: false, send };
        let (source, packets) = mpsc::sync_channel(8);
        let (keep, errors) = mpsc::channel();
        source
            .send(Packet {
                samples: vec![0.25; 1600],
                end: 100,
            })
            .unwrap();
        let stop = Arc::new(AtomicBool::new(false));
        let handle = super::super::Capture(stop.clone());
        let worker = std::thread::spawn(move || {
            pump(&events, stop, None, ((source, keep), None), packets, errors)
        });
        let limit = Duration::from_secs(3);
        assert_eq!(updates.recv_timeout(limit).unwrap()["kind"], "capturing");
        let report = updates.recv_timeout(limit).unwrap();
        drop(handle);
        assert_eq!(worker.join().unwrap(), Ok(()));
        assert_eq!(
            report,
            json!({"kind":"audio","me":false,"frames":1,"state":"ok","level":0.25})
        );
        assert!(updates.try_iter().all(|v| v["kind"] == "audio"));
    }
}

// Explicit opt-in because this fixture plays a quiet signal through the default speakers.
#[cfg(test)]
#[path = "room_test.rs"]
mod room_test;
