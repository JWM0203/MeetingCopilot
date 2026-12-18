use super::*;
use crate::settings::{label, subtle};
use serde_json::Value;
use std::sync::mpsc::{channel, Receiver};

pub fn missing_asr(cfg: &Config, en: bool) -> &'static str {
    let key_missing = match cfg.backend.as_str() {
        "cloud-realtime" => cfg.realtime.key.trim().is_empty(),
        "cloud" => cfg.segment.key.trim().is_empty(),
        _ => false,
    };
    if key_missing {
        label(
            en,
            "缺少语音识别密钥。填写并保存，或切换到本地识别。",
            "Enter and save an ASR key or choose a local engine.",
        )
    } else {
        label(
            en,
            "请检查识别服务地址和模型。",
            "Check the speech endpoint and model.",
        )
    }
}

// Translate only internal bilingual status strings. User speech is never passed here.
pub fn status_text(raw: &str, en: bool) -> &str {
    let mut fields = raw.rsplit(" · ");
    if let (Some(english), Some(chinese)) = (fields.next(), fields.next()) {
        if chinese.chars().any(|ch| ('一'..='鿿').contains(&ch)) && english.is_ascii() {
            return label(en, chinese, english);
        }
    }
    raw
}

impl desk::Input {
    pub fn phase(&self, en: bool) -> &'static str {
        let t = |a, b| label(en, a, b);
        if !self.error.is_empty() {
            return t("输入异常", "Input error");
        }
        if self.stopping {
            return t("收尾中", "Finishing");
        }
        if !self.active() {
            return t("已暂停", "Paused");
        }
        if !self.started {
            return t("开启设备", "Opening");
        }
        if self.info.contains("Loading local model") {
            return t("加载模型", "Loading");
        }
        if self.connecting {
            return t("连接识别", "Connecting");
        }
        if self.signal == "silent" {
            return t("未检测到声音", "No sound");
        }
        if self.connected || !self.partial.is_empty() {
            return t("转写中", "Transcribing");
        }
        if self.signal == "ok" {
            return t("收到声音", "Signal");
        }
        t("等待声音", "Waiting")
    }
}

impl Desk {
    pub fn live_status(&self) -> &'static str {
        let en = self.cfg.ui_en;
        if self.demo {
            return self.t("正在聆听", "Listening");
        }
        if self.inputs[1].browser {
            return if self.inputs[1].started && self.inputs[1].signal == "ok" {
                self.t("网页麦克风", "Browser mic")
            } else {
                self.inputs[1].phase(en)
            };
        }
        if let Some(input) = self.inputs.iter().find(|a| !a.error.is_empty()) {
            return input.phase(en);
        }
        if let Some(input) = self
            .inputs
            .iter()
            .filter(|a| a.active() || a.stopping)
            .max_by_key(|a| (a.signal == "ok", a.connecting, a.started))
        {
            return input.phase(en);
        }
        self.t("已暂停", "Paused")
    }
}

#[derive(Default)]
pub struct Preview {
    live: Option<asr::Capture>,
    rx: Option<Receiver<Value>>,
    level: f32,
    state: String,
    error: String,
    processing: Option<bool>,
}
impl Preview {
    fn poll(&mut self) {
        let Some(rx) = &self.rx else { return };
        for event in rx.try_iter() {
            match event["kind"].as_str() {
                Some("micProcessing") => self.processing = event["aec"].as_bool(),
                Some("audio") => {
                    self.level = event["level"].as_f64().unwrap_or(0.) as f32;
                    self.state = desk::s(&event, "state");
                }
                Some("audioError") => {
                    self.error = desk::s(&event, "message");
                    self.state = desk::s(&event, "state");
                }
                Some("audioStopped") => {
                    self.processing = None;
                    self.live = None;
                    self.level = 0.;
                }
                _ => {}
            }
        }
    }
    fn start(&mut self, cfg: &Config, me: bool) {
        *self = Self::default();
        let (tx, rx) = channel();
        match asr::preview(cfg, me, tx) {
            Ok(live) => {
                self.live = Some(live);
                self.rx = Some(rx);
                self.state = "running".into()
            }
            Err(e) => {
                self.error = e;
            }
        }
    }
}
impl Desk {
    pub fn meter(&mut self, ui: &mut Ui, p: Palette, i: usize, active: bool) {
        let en = self.draft.ui_en;
        let t = |a, b| label(en, a, b);
        let preview = &mut self.previews[i];
        preview.poll();
        let level = if self.demo && active {
            if i == 0 {
                20
            } else {
                13
            }
        } else if preview.live.is_some() {
            (preview.level.sqrt() * 48.) as i32
        } else {
            (self.inputs[i].level.sqrt() * 48.) as i32
        };
        let (bar, _) = ui.allocate_exact_size(vec2(ui.available_width(), 6.), Sense::hover());
        let step = bar.width() / 30.;
        for j in 0..30 {
            ui.painter().rect_filled(
                r(bar.left() + j as f32 * step, bar.top(), step - 3., 5.),
                2,
                if j < level && (active || preview.live.is_some()) {
                    p.accent
                } else {
                    p.line
                },
            );
        }
        ui.horizontal(|ui| {
            if !active && !self.demo && !self.inputs[1].browser {
                let live = preview.live.is_some();
                let action = if live {
                    t("停止检测", "Stop test")
                } else {
                    t("本地检测", "Test locally")
                };
                if ui.small_button(action).clicked() {
                    if live {
                        *preview = Preview::default()
                    } else {
                        preview.start(&self.draft, i == 1)
                    }
                }
                let name = match preview.state.as_str() {
                    "running" => t("正在检测…", "Checking…"),
                    "ok" => t("检测到声音", "Signal detected"),
                    "silent" if i == 0 => t("请播放一段会议声音", "Play a sound"),
                    "silent" => t("请检查麦克风和权限", "Check mic permissions"),
                    _ => t("只看音量，不发送音频", "Meter only, no upload"),
                };
                if preview.error.is_empty() {
                    subtle(ui, p, name);
                }
            } else if active {
                if self.inputs[i].info.is_empty() {
                    subtle(ui, p, t("16 kHz · 单声道", "16 kHz · mono"))
                } else {
                    subtle(ui, p, status_text(&self.inputs[i].info, en))
                }
            }
        });
        if !preview.error.is_empty() {
            subtle(ui, p, status_text(&preview.error, en))
        }
        if !self.inputs[i].error.is_empty() {
            subtle(ui, p, status_text(&self.inputs[i].error, en));
        } else if active && !self.demo && self.inputs[i].signal == "silent" {
            subtle(
                ui,
                p,
                if i == 0 {
                    t(
                        "未检测到声音，请核对会议的播放设备。",
                        "No sound. Check the meeting's output device.",
                    )
                } else {
                    t(
                        "未检测到声音，请检查麦克风是否静音。",
                        "No sound. Check the microphone mute switch.",
                    )
                },
            );
        }
        if i == 1 && !self.demo {
            let mode = if active {
                self.inputs[i].processing
            } else {
                preview.processing
            };
            match mode {
                Some(true) => subtle(
                    ui,
                    p,
                    t(
                        "消回声 · 降噪 · 自动增益",
                        "Echo cancellation · Noise reduction · Auto gain",
                    ),
                ),
                Some(false) => subtle(
                    ui,
                    p,
                    t(
                        "降噪 · 自动增益，回放参考不可用",
                        "Noise reduction · Auto gain. Playback reference unavailable.",
                    ),
                ),
                None => {}
            }
        }
    }
    pub fn hud_text(&self) -> String {
        if self.demo {
            return self.t("680 ms · 演示", "680 ms · Demo").into();
        }
        if self.latencies.is_empty() {
            return self.t("等待转写…", "Waiting for speech…").into();
        }
        let mut values: Vec<u64> = self.latencies.iter().copied().collect();
        values.sort_unstable();
        let pct = |p: usize| values[(values.len() * p).div_ceil(100) - 1];
        format!(
            "{} ms · {} {} ms · P50 {} · P95 {}",
            self.stats[0],
            self.t("推理", "Infer"),
            self.stats[1],
            pct(50),
            pct(95)
        )
    }
    pub fn diagnostic_summary(&self) -> String {
        // Copy only known flags and counters. Model names and errors are user input.
        let engine = match self.cfg.backend.as_str() {
            name @ ("cloud" | "cloud-realtime" | "local" | "local-realtime") => name,
            _ => "custom",
        };
        let input = |i: usize| {
            let a = &self.inputs[i];
            let state = if a.stopping {
                "closing"
            } else if a.started {
                "live"
            } else if a.active() {
                "opening"
            } else {
                "idle"
            };
            format!(
                "{state} · {} frames · {} final · {}",
                a.frames,
                a.segments,
                a.phase(true)
            )
        };
        let protection = match self.protected {
            Some(true) => "on",
            Some(false) => "off",
            None => "unknown",
        };
        let system = if cfg!(target_os = "macos") {
            if cfg!(target_arch = "aarch64") {
                "macOS arm64"
            } else {
                "macOS x64"
            }
        } else {
            "Windows x64"
        };
        format!("MeetingCopilot {} · {system}\nASR   {engine}\nSystem   {}\nMic   {}\n{}\nProtection   {protection}\nText   {}   Vision   {}\nLibrary   {} · {} docs",env!("CARGO_PKG_VERSION"),input(0),input(1),self.hud_text(),self.cfg.text.ready(),self.cfg.vision.ready(),self.cfg.library_active(),self.docs.len())
    }
    pub fn asr_label(&self) -> String {
        match self.cfg.backend.as_str() {
            "local" => std::env::var("MC_WHISPER_MODEL")
                .ok()
                .filter(|s| !s.is_empty())
                .map(|_| "Whisper (custom)".to_owned())
                .unwrap_or_else(|| "Whisper large-v3-turbo".into()),
            "local-realtime" => self.cfg.local_model.clone(),
            "cloud-realtime" => self.cfg.realtime.model.clone(),
            "cloud" => self.cfg.segment.model.clone(),
            _ => "Unknown".into(),
        }
    }
}
