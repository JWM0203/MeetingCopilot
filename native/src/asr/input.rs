//! The WASAPI owner must be able to stop even while an ASR provider is blocked.
use super::{
    dsp::{rms, Mono, BLOCK, HZ},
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
        mpsc::{self, SyncSender, TrySendError},
        Mutex,
    },
    time::{Duration, Instant},
};

const LOST: &str = "设备断开，请检查设备后手动重启 · Audio device lost. Restart input manually.";
const MISSING: &str =
    "设备不可用或名称重复，请刷新后重选 · Device missing or ambiguous. Refresh and reselect.";
const OVERFLOW: &str = "识别积压，已停止输入 · ASR backlog. Input stopped.";
const METER_OVERRUN: &str = "音频缓冲区已满 · Audio buffer overrun";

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
    fail: mpsc::Sender<&'static str>,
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
                let _ = fail.send(METER_OVERRUN);
            }
        },
        move |_| {
            let _ = error.send(LOST);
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
    fail: mpsc::Sender<&'static str>,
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
    let (fail, errors) = mpsc::channel();
    let stream = open(events.me, mic, tx, fail, stop.clone())?;
    if stop.load(Ordering::Acquire) {
        return Ok(());
    }
    stream.play().map_err(|_| LOST)?;
    pump(events, stop, recognition, stream, rx, errors)
}

fn pump<S>(
    events: &Events,
    stop: Stop,
    recognition: Option<(SyncSender<Packet>, mpsc::Sender<()>)>,
    stream: S,
    rx: mpsc::Receiver<Packet>,
    errors: mpsc::Receiver<&'static str>,
) -> Result<(), String> {
    if !events.emit(json!({"kind":"capturing","state":"running"})) {
        return Ok(());
    }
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
                levels.push(&packet.samples, Instant::now());
                last = Some(Instant::now());
                filled = 0;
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
    if let Some(out) = out {
        for packet in rx.try_iter() {
            if out.try_send(packet).is_err() {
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
        let events = Events { me: true, send };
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
        let worker =
            std::thread::spawn(move || pump(&events, stop, None, (source, keep), packets, errors));
        let limit = Duration::from_secs(3);
        assert_eq!(updates.recv_timeout(limit).unwrap()["kind"], "capturing");
        let report = updates.recv_timeout(limit).unwrap();
        drop(handle);
        assert_eq!(worker.join().unwrap(), Ok(()));
        assert_eq!(
            report,
            json!({"kind":"audio","me":true,"frames":1,"state":"ok","level":0.25})
        );
        assert!(updates.try_iter().all(|v| v["kind"] == "audio"));
    }
}
