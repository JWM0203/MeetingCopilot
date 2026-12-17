//! One independent input per Capture. Only the selected ASR endpoint reaches
//! an audio worker. Credentials from other configuration slots stay out of it.
#[path = "asr/dsp.rs"]
mod dsp;
#[path = "asr/input.rs"]
mod input;
#[path = "asr/local.rs"]
mod local;
#[path = "asr/processing.rs"]
mod processing;
#[path = "asr/service.rs"]
mod service;
#[cfg(test)]
#[path = "asr/tests.rs"]
mod tests;

use crate::data::{now, Config, Endpoint};
use dsp::{Speech, Vad, BLOCK};
pub use input::devices;
use local::{Host, Model};
use serde_json::{json, Value};
use service::{Cloud, Realtime};
use std::{
    sync::{
        atomic::{AtomicBool, Ordering},
        mpsc::{self, Receiver, Sender},
        Arc, LazyLock,
    },
    thread,
    time::Instant,
};

type Stop = Arc<AtomicBool>;
pub struct Capture(Stop);
impl Drop for Capture {
    fn drop(&mut self) {
        self.0.store(true, Ordering::Release)
    }
}

struct Events {
    me: bool,
    send: Sender<Value>,
}
impl Events {
    fn emit(&self, mut value: Value) -> bool {
        value["me"] = json!(self.me);
        self.send.send(value).is_ok()
    }
    fn status(&self, msg: &str) {
        self.emit(json!({"kind":"audioStatus","message":msg}));
    }
    fn text(&self, finalized: bool, text: &str, start: u64, end: u64, infer: u64) {
        static JUNK: LazyLock<regex::Regex> = LazyLock::new(|| {
            regex::Regex::new(
            r#"(?i)^[\s"'“”]*(?:谢谢(?:观看|大家|收看)|请(?:不吝)?点赞|订阅|转发|打赏|字幕由.*(?:提供|制作)|字幕提供|(?:明镜|点点)栏目|thank you(?: so much)? for watching|thanks for watching|please (?:like and )?subscribe|subtitles? by)"#
        ).unwrap()
        });
        let text = text.trim();
        if !text.chars().any(char::is_alphanumeric) || JUNK.is_match(text) {
            if finalized {
                self.emit(json!({"kind":"partial","text":"","start":start,"end":end}));
            }
            return;
        }
        self.emit(json!({"kind":if finalized{"segment"}else{"partial"},"text":text,"start":start,"end":end,"infer":infer}));
    }
}

fn language(value: &str) -> Option<&'static str> {
    match value {
        "zh" | "chinese" => Some("zh"),
        "en" | "english" => Some("en"),
        _ => None,
    }
}

enum Backend {
    Streaming(Endpoint),
    Segmented(Endpoint),
    Local(Model, String, String),
}
impl Backend {
    fn select(cfg: &Config) -> Result<Self, String> {
        match cfg.backend.as_str() {
            "cloud-realtime" => {
                service::validate(&cfg.realtime, true)?;
                Ok(Self::Streaming(cfg.realtime.clone()))
            }
            "cloud" => {
                service::validate(&cfg.segment, false)?;
                Ok(Self::Segmented(cfg.segment.clone()))
            }
            "local-realtime" => Ok(Self::Local(
                Model::parse(&cfg.local_model)?,
                cfg.python.clone(),
                cfg.local_model.clone(),
            )),
            "local" => Ok(Self::Local(
                Model::Whisper,
                cfg.python.clone(),
                String::new(),
            )),
            _ => Err("未知识别方式 · Unknown ASR backend".into()),
        }
    }
    fn load(self, lang: &str, events: &Events, stop: &Stop) -> Result<Engine, String> {
        Ok(match self {
            Self::Streaming(ep) => {
                Engine::Realtime(Box::new(Realtime::new(ep, lang.into(), false)), None)
            }
            Self::Segmented(ep) => Engine::Cloud(Cloud::new(ep)?),
            Self::Local(model, python, id) => {
                events.status("正在准备本地模型，首次可能需要下载 · Loading local model");
                let host = Host::acquire(model, &python, stop)?;
                if model == Model::Whisper {
                    Engine::Whisper(host, WhisperLanguage("zh"))
                } else {
                    let ep = Endpoint::at(&format!("ws://127.0.0.1:{}", host.port), &id);
                    Engine::Realtime(
                        Box::new(Realtime::new(ep, lang.into(), model == Model::Nano)),
                        Some(host),
                    )
                }
            }
        })
    }
}

// The decoder process is shared but the language history belongs to a
// single capture. A new microphone or loopback stream always starts clean.
struct WhisperLanguage(&'static str);

impl WhisperLanguage {
    fn fixed(&self, requested: &str, partial: bool, samples: usize) -> Option<&'static str> {
        language(requested).or_else(|| (partial || samples < 19_200).then_some(self.0))
    }

    fn observe(&mut self, fixed: Option<&str>, decoded: &str) {
        if fixed.is_none() {
            self.0 = language(decoded).unwrap_or(self.0);
        }
    }
}

enum Engine {
    Realtime(Box<Realtime>, Option<Arc<Host>>),
    Cloud(Cloud),
    Whisper(Arc<Host>, WhisperLanguage),
}
impl Engine {
    fn status(&self, events: &Events) {
        match self {
            Self::Whisper(host, _) => events.status(if host.device() == "cuda" {
                "Whisper · CUDA"
            } else {
                "Whisper · CPU （INT8）"
            }),
            Self::Realtime(_, Some(_)) => events.status("本地模型已就绪 · Local model ready"),
            _ => {}
        }
    }
    fn infer(
        &mut self,
        clip: &Speech,
        finalized: bool,
        lang: &str,
        events: &Events,
    ) -> Result<(), String> {
        let before = Instant::now();
        let result = match self {
            Self::Whisper(host, history) => {
                host.transcribe(&clip.pcm, lang, !finalized, history)?
            }
            Self::Cloud(cloud) => Some(cloud.transcribe(&clip.pcm)?),
            Self::Realtime(..) => unreachable!(),
        };
        if let Some(text) = result {
            events.text(
                finalized,
                &text,
                clip.start,
                clip.end,
                before.elapsed().as_millis() as u64,
            );
            self.status(events);
        }
        Ok(())
    }
    fn listen(
        &mut self,
        packets: Receiver<input::Packet>,
        lang: &str,
        events: &Events,
    ) -> Result<(), String> {
        let mut vad = Vad::new();
        let mut partial_at = 0;
        for packet in packets {
            // Split at most every 20 ms, retaining each original packet's clock.
            let mut remaining = packet.samples.len();
            for block in packet.samples.chunks(BLOCK) {
                remaining -= block.len();
                let end = packet.end.saturating_sub(remaining as u64 / 16);
                if let Self::Realtime(rt, _) = self {
                    rt.push(block, end, events)?;
                    continue;
                }
                if let Some(clip) = vad.push(block, end) {
                    self.infer(&clip, true, lang, events)?;
                }
                if let (Self::Whisper(..), Some(clip)) = (&self, vad.current()) {
                    if clip.end > partial_at
                        && clip.end.saturating_sub(clip.start) >= 1400
                        && now().saturating_sub(clip.end) < 250
                    {
                        self.infer(clip, false, lang, events)?;
                        partial_at = clip.end + 1400;
                    }
                }
            }
        }
        if let Self::Realtime(rt, _) = self {
            rt.flush(events)?
        } else if let Some(clip) = vad.flush() {
            self.infer(&clip, true, lang, events)?
        }
        Ok(())
    }
}

fn run(
    backend: Backend,
    lang: &str,
    events: &Events,
    stop: &Stop,
    source: impl FnOnce(mpsc::SyncSender<input::Packet>, Sender<()>) -> Result<(), String> + Send,
) -> Result<(), String> {
    if stop.load(Ordering::Acquire) {
        return Ok(());
    }
    // WASAPI generally delivers 10 ms packets. Keep the first sentence in
    // memory during cold start. Stop explicitly on overflow; never skip audio.
    let (tx, rx) = mpsc::sync_channel(18_000);
    let (ready, started) = mpsc::channel();
    thread::scope(|scope| {
        let producer = scope.spawn(|| {
            let result = source(tx, ready);
            if result.is_err() {
                stop.store(true, Ordering::Release)
            }
            result
        });
        // Reap the device thread even if the decoder or a third-party binding panics.
        let guard = Capture(stop.clone());
        let result = if started.recv().is_ok() {
            match backend.load(lang, events, stop) {
                Ok(mut engine) => {
                    engine.status(events);
                    engine.listen(rx, lang, events)
                }
                Err(_) if stop.load(Ordering::Acquire) => Ok(()),
                Err(error) => Err(error),
            }
        } else {
            Ok(())
        };
        drop(guard);
        let capture = producer
            .join()
            .map_err(|_| "设备线程中断 · Device thread stopped")?;
        result.and(capture)
    })
}

pub fn start(cfg: Config, me: bool, send: Sender<Value>) -> Result<Capture, String> {
    let backend = Backend::select(&cfg)?;
    let (mic, lang) = (cfg.mic, cfg.language);
    let stop = Arc::new(AtomicBool::new(false));
    let worker = stop.clone();
    thread::Builder::new()
        .name(if me { "mic-asr" } else { "loopback-asr" }.into())
        .spawn(move || {
            let events = Events { me, send };
            let outcome = std::panic::catch_unwind(|| {
                run(backend, &lang, &events, &worker, |out, ready| {
                    input::capture(&mic, &events, worker.clone(), out, ready)
                })
            })
            .unwrap_or_else(|_| Err("识别线程中断 · ASR thread stopped".into()));
            if let Err(message) = outcome {
                events.emit(json!({"kind":"audioError","message":message}));
            }
            events.emit(json!({"kind":"audioStopped"}));
        })
        .map_err(|_| "无法启动识别 · Cannot start ASR")?;
    Ok(Capture(stop))
}

/// Local level meter only. The preview thread never receives a Config or any
/// service credentials. The settings page owns the returned cancellation handle.
pub fn preview(cfg: &Config, me: bool, tx: Sender<Value>) -> Result<Capture, String> {
    let mic = if me { cfg.mic.clone() } else { String::new() };
    let stop = Arc::new(AtomicBool::new(false));
    let worker = stop.clone();
    thread::Builder::new()
        .name("input-preview".into())
        .spawn(move || {
            let events = Events { me, send: tx };
            let outcome = std::panic::catch_unwind(|| input::preview(&mic,&events,worker.clone()))
                .unwrap_or_else(|_| Err("设备试听中断 · Device preview failed".into()));
            if let Err(message) = outcome {
                if !worker.load(Ordering::Acquire){
                    events.emit(json!({"kind":"audioError","state":input::failure_state(&message),"message":message}));
                }
            }
            events.emit(json!({"kind":"audioStopped"}));
        })
        .map_err(|_| "无法启动试听 · Cannot start preview")?;
    Ok(Capture(stop))
}

/// Explicit connection test only. Never opens an audio device.
pub fn probe(cfg: &Config) -> Result<String, String> {
    let events = Events {
        me: false,
        send: mpsc::channel().0,
    };
    let backend = Backend::select(cfg)?;
    let stop = Arc::new(AtomicBool::new(false));
    match backend.load(&cfg.language, &events, &stop)? {
        Engine::Cloud(cloud) => cloud.probe(&cfg.language)?,
        Engine::Realtime(rt, _host) => rt.probe(&events)?,
        Engine::Whisper(host, _) => return Ok(format!("Whisper · {}", host.device())),
    }
    Ok("识别服务已连接 · ASR connected".into())
}
