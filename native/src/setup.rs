use super::*;
use crate::settings::{label, row, subtle, title};

pub const PAGES: [Page; 4] = [Page::Plan, Page::Model, Page::Audio, Page::Review];
pub fn step(index: usize) -> Page {
    PAGES.get(index).copied().unwrap_or(Page::Plan)
}
pub const MIMO: &str = "https://api.xiaomimimo.com/v1";

fn set_preset(dst: &mut Endpoint, src: Endpoint) {
    if dst.url == src.url {
        dst.model = src.model;
    } else {
        *dst = src;
    }
}

fn select_plan(cfg: &mut Config, name: &str) {
    let presets = Config::default();
    match name {
        "recommended" | "transcription-only" => {
            cfg.backend = "cloud-realtime".into();
            set_preset(&mut cfg.realtime, presets.realtime);
            if name == "recommended" {
                set_preset(&mut cfg.text, presets.text);
            }
        }
        "mimo-simple" => {
            cfg.backend = "cloud".into();
            set_preset(&mut cfg.segment, presets.segment);
            set_preset(&mut cfg.text, Endpoint::at(MIMO, "mimo-v2.5-pro"));
        }
        "local" => cfg.backend = "local-realtime".into(),
        _ => {}
    }
    cfg.plan = name.into();
}

pub fn can_copy(cfg: &Config) -> bool {
    cfg.backend == "cloud"
        && cfg.segment.url == MIMO
        && cfg.text.url == MIMO
        && !sanitize_key(&cfg.segment.key).is_empty()
        && cfg.text.key.is_empty()
}
pub fn key_page(url: &str) -> Option<&'static str> {
    match url {
        MIMO => Some("https://platform.xiaomimimo.com/console/api-keys"),
        "https://api.deepseek.com/v1" => Some("https://platform.deepseek.com/api_keys"),
        "https://generativelanguage.googleapis.com/v1beta/openai" => {
            Some("https://aistudio.google.com/app/apikey")
        }
        "wss://dashscope.aliyuncs.com/api-ws/v1/inference" => {
            Some("https://bailian.console.aliyun.com/?tab=model")
        }
        _ => None,
    }
}

pub fn verdict(v: Verdict, en: bool) -> String {
    let age = now().saturating_sub(v.at) / 60000;
    let since = match age {
        0 => label(en, "刚刚", "just now").to_string(),
        1..60 => format!("{}{}", age, label(en, " 分钟前", " min ago")),
        60..1440 => format!("{}{}", age / 60, label(en, " 小时前", " h ago")),
        _ => format!("{}{}", age / 1440, label(en, " 天前", " d ago")),
    };
    let state = if v.ok {
        label(en, "通过", "Passed")
    } else {
        label(en, "失败", "Failed")
    };
    format!("{state} · {since}")
}

impl Desk {
    pub fn step_index(&self) -> usize {
        PAGES
            .iter()
            .position(|s| Some(*s) == self.page)
            .unwrap_or_default()
    }
    pub fn plans(&mut self, ui: &mut Ui, p: Palette) {
        let en = self.draft.ui_en;
        let t = |a, b| label(en, a, b);
        row(ui, p, t("界面语言", "Interface"), |ui| {
            ui.selectable_value(&mut self.draft.ui_en, true, "English");
            ui.selectable_value(&mut self.draft.ui_en, false, "中文");
        });
        title(ui, p, t("选择起步方案", "Starting point"));
        for (key, zh, eng) in [
            (
                "recommended",
                "百炼流式  +  DeepSeek",
                "Bailian streaming  +  DeepSeek",
            ),
            (
                "mimo-simple",
                "MiMo 分段  +  MiMo 回答",
                "MiMo speech  +  MiMo answers",
            ),
            (
                "transcription-only",
                "仅转写 · 百炼流式",
                "Speech only · Bailian",
            ),
            ("local", "本地转写", "Local speech"),
            (
                "advanced",
                "自定义 · 保留当前配置",
                "Custom · keep current settings",
            ),
        ] {
            if ui
                .selectable_label(self.draft.plan == key, t(zh, eng))
                .clicked()
            {
                select_plan(&mut self.draft, key);
            }
        }
        ui.add_space(10.);
        subtle(ui,p,t("设置中可随时重开向导。连接测试会发出样例请求，服务商可能计费。","Reopen setup in Settings. Connection tests use sample requests and may incur provider fees."));
    }
    pub fn review_setup(&mut self, ui: &mut Ui, p: Palette) {
        let en = self.draft.ui_en;
        let t = |a, b| label(en, a, b);
        title(ui, p, t("本次配置", "Configuration"));
        let asr = match self.draft.backend.as_str() {
            "cloud" => &self.draft.segment,
            "cloud-realtime" => &self.draft.realtime,
            _ => &self.draft.text,
        };
        let local = self.draft.backend.starts_with("local");
        let engine = match self.draft.backend.as_str() {
            "local" => "Whisper",
            "local-realtime" => &self.draft.local_model,
            _ => &asr.model,
        };
        for (role, name, model, ready) in [
            (0, t("语音识别", "Speech"), engine, local || asr.ready()),
            (
                1,
                t("文本模型", "Text"),
                self.draft.text.model.as_str(),
                self.draft.text.ready(),
            ),
            (
                2,
                t("视觉模型", "Vision"),
                self.draft.vision.model.as_str(),
                self.draft.vision.ready(),
            ),
        ] {
            let state = if !ready {
                t("未配置", "Unset").to_owned()
            } else {
                self.draft.verdicts[self.draft.test_slot(role)]
                    .map(|v| verdict(v, en))
                    .unwrap_or_else(|| t("未测试", "Untested").into())
            };
            row(ui, p, name, |ui| {
                ui.label(&state);
            });
            if ready {
                subtle(ui, p, &short(model, 30));
            }
        }
        subtle(
            ui,
            p,
            t(
                "录音由你手动开启。仅转写时可以留空回答模型。",
                "Start recording manually. Answer models are optional for speech only.",
            ),
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn plans_preserve_only_same_service_keys_and_never_share_automatically() {
        let mut c = Config::default();
        c.text.key = "deepseek".into();
        select_plan(&mut c, "transcription-only");
        assert_eq!(c.backend, "cloud-realtime");
        assert_eq!(c.text.key, "deepseek");
        c.segment.key = "mimo".into();
        select_plan(&mut c, "mimo-simple");
        assert!(can_copy(&c));
        assert_eq!(c.text.key, "");
        c.text.url.push_str(".invalid");
        assert!(!can_copy(&c));
        assert_eq!(key_page(&c.text.url), None);
        select_plan(&mut c, "recommended");
        assert_eq!(c.text.model, "deepseek-flash");
        assert!(c.text.key.is_empty());
        assert!(step(27) == Page::Plan);
    }
}
