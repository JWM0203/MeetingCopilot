//! The WASAPI owner must be able to stop even while an ASR provider is blocked.
use super::{
    dsp::{rms, Mono, BLOCK, HZ},
    Events, Stop,
};
use crate::data::now;
use cpal::{
    traits::{DeviceTrait, HostTrait, StreamTrait},
    FromSample, SampleFormat, SizedSample,
};
use serde_json::json;
use std::{
    sync::{
        atomic::Ordering,
        mpsc::{self, SyncSender, TrySendError},
    },
    time::{Duration, Instant},
};

const LOST: &str = "设备断开，请检查设备后手动重启 · Audio device lost. Restart input manually.";
const OVERFLOW: &str = "识别积压，已停止输入 · ASR backlog. Input stopped.";

pub fn devices() -> Vec<String> {
    cpal::default_host()
        .input_devices()
        .into_iter()
        .flatten()
        .filter_map(|d| d.name().ok())
        .collect()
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
                let _ = fail.send(OVERFLOW);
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
        host.input_devices()
            .ok()
            .and_then(|mut devices| devices.find(|d| d.name().ok().as_deref() == Some(mic)))
    }
    .ok_or("找不到指定设备 · Selected device unavailable")?;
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
    events.emit(json!({"kind":"capturing"}));
    if ready.send(()).is_err() {
        return Ok(());
    }
    let mut frames = 0u64;
    let mut meter = Instant::now();
    let mut peak = 0.0_f32;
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
                frames += 1;
                peak = peak.max(rms(&packet.samples));
                last = Some(Instant::now());
                filled = 0;
                if out.try_send(packet).is_err() {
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
                    if out
                        .try_send(Packet {
                            samples: vec![0.; BLOCK],
                            end: now(),
                        })
                        .is_err()
                    {
                        result = Err(OVERFLOW.into());
                        break;
                    }
                }
            }
        }
        if meter.elapsed() >= Duration::from_millis(100) {
            if !events.emit(json!({"kind":"audio","frames":frames,"level":peak})) {
                break;
            }
            peak = 0.;
            meter = Instant::now();
        }
    }
    drop(stream);
    for packet in rx.try_iter() {
        if out.try_send(packet).is_err() {
            return Err(OVERFLOW.into());
        }
    }
    result
}
