use super::*;
use crate::settings::{label, subtle};
use serde_json::Value;
use std::sync::mpsc::{channel, Receiver};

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
            if !active && !self.demo {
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
                    subtle(ui, p, &self.inputs[i].info)
                }
            }
        });
        if !preview.error.is_empty() {
            subtle(ui, p, &preview.error)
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
            format!("{state} · {} frames", a.frames)
        };
        let protection = match self.protected {
            Some(true) => "on",
            Some(false) => "off",
            None => "unknown",
        };
        format!("MeetingCopilot {} · Windows x64\nASR   {engine}\nSystem   {}\nMic   {}\n{}\nProtection   {protection}\nText   {}   Vision   {}\nLibrary   {} · {} docs",env!("CARGO_PKG_VERSION"),input(0),input(1),self.hud_text(),self.cfg.text.ready(),self.cfg.vision.ready(),self.cfg.library_active(),self.docs.len())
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
