use super::*;
use crate::settings::{label, row, subtle, title};
use meeting_copilot_native::provider_help as help;

pub const PAGES: [Page; 4] = [Page::Plan, Page::Model, Page::Audio, Page::Review];
pub fn step(index: usize) -> Page {
    PAGES.get(index).copied().unwrap_or(Page::Plan)
}
pub const MIMO: &str = "https://api.xiaomimimo.com/v1";
const DEEPSEEK: &str = "https://api.deepseek.com/v1";
const BAILIAN: &str = "wss://dashscope.aliyuncs.com/api-ws/v1/inference";
const GEMINI: &str = "https://generativelanguage.googleapis.com/v1beta/openai";
const INTERNATIONAL: &str = "https://modelstudio.console.aliyun.com/?tab=playground";

fn set_preset(dst: &mut Endpoint, src: Endpoint) {
    if dst.url == src.url {
        dst.model = src.model;
        dst.protocol = src.protocol;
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
            set_preset(&mut cfg.text, Endpoint::at(MIMO, "mimo-v2.6-pro"));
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
        DEEPSEEK => Some("https://platform.deepseek.com/api_keys"),
        GEMINI => Some("https://aistudio.google.com/app/apikey"),
        BAILIAN | "https://dashscope.aliyuncs.com/compatible-mode/v1" => {
            Some("https://bailian.console.aliyun.com/?tab=model")
        }
        "https://api.openai.com/v1" | "wss://api.openai.com/v1/realtime?intent=transcription" => {
            Some("https://platform.openai.com/api-keys")
        }
        "https://api.groq.com/openai/v1" => Some("https://console.groq.com/keys"),
        "https://api.siliconflow.cn/v1" => Some("https://cloud.siliconflow.cn/account/ak"),
        _ => None,
    }
}

struct Guide {
    console: Option<&'static str>,
    docs: &'static str,
    steps: &'static [(&'static str, &'static str)],
}

// Select only from the static catalog, even when an endpoint was imported.
fn guide(url: &str, realtime: bool) -> Guide {
    match url {
        DEEPSEEK => Guide {
            console: Some("https://platform.deepseek.com/"),
            docs: "https://api-docs.deepseek.com/",
            steps: &[
                ("登录 DeepSeek 开放平台，进入「API keys」。", "Sign in to the DeepSeek platform and open API keys."),
                ("创建并命名密钥，立即复制完整内容，通常以 sk- 开头。", "Create and name a key. Copy it immediately. It usually starts with sk-."),
                ("粘贴到 API Key 栏，再点「测试连接」。余额不足时请查看控制台账单。", "Paste it into API Key and select Test connection. Check billing if the balance is low."),
            ],
        },
        BAILIAN => Guide {
            console: key_page(BAILIAN),
            docs: "https://help.aliyun.com/zh/model-studio/get-api-key",
            steps: &[
                ("登录阿里云中国大陆站，完成实名认证并开通百炼。", "Sign in to Alibaba Cloud China, verify your identity and activate Model Studio."),
                ("切到主账号的默认业务空间，从头像菜单进入「API-KEY」，创建并复制密钥。", "In the main account's default workspace, open API-KEY from your profile and create a key."),
                ("粘贴密钥并测试。权限不足时请检查业务空间及实时语音识别权限。", "Paste the key and test. If denied, check workspace and realtime ASR permissions."),
                ("国际站需使用对应地区的接入地址。国际站流式服务仍在验证中。", "International accounts need a matching regional endpoint. International streaming is still in beta."),
            ],
        },
        "https://dashscope.aliyuncs.com/compatible-mode/v1" => Guide {
            console: key_page(url),
            docs: "https://help.aliyun.com/zh/model-studio/compatibility-of-openai-with-dashscope",
            steps: &[
                ("在百炼控制台开通模型服务并创建 API Key。", "Activate Model Studio and create an API key."),
                ("预填为北京地域共享地址；可替换为同地域业务空间专属 Base URL。", "The preset uses the Beijing shared endpoint; your workspace-specific URL in the same region is also supported."),
                ("视觉模型需支持图片输入。密钥与地域必须一致。", "Vision models must support image input. The key and endpoint region must match."),
            ],
        },
        "https://api.openai.com/v1" | "wss://api.openai.com/v1/realtime?intent=transcription" => Guide {
            console: key_page(url),
            docs: if realtime {"https://developers.openai.com/api/docs/guides/realtime-transcription"} else {"https://developers.openai.com/api/docs/quickstart"},
            steps: &[
                ("在 OpenAI API 平台创建项目 API Key，检查 API 余额及模型权限。", "Create a project API key on the OpenAI API platform; check API billing and model access."),
                ("API 与 ChatGPT 订阅独立计费。直接粘贴密钥，测试所选模型。", "API billing is separate from ChatGPT subscriptions. Paste the key and test the selected model."),
            ],
        },
        "https://api.groq.com/openai/v1" => Guide {
            console: key_page(url),
            docs: "https://console.groq.com/docs/speech-to-text",
            steps: &[
                ("在 GroqCloud 创建 API Key，核对语音识别模型权限。", "Create a GroqCloud API key and check speech model access."),
                ("选择云端分段识别，预设会按 OpenAI Audio 协议上传 WAV。", "Choose cloud segments; the preset uploads WAV using OpenAI Audio."),
            ],
        },
        "https://api.siliconflow.cn/v1" => Guide {
            console: key_page(url),
            docs: "https://docs.siliconflow.cn/docs/userguide/quickstart",
            steps: &[
                ("在硅基流动中国站创建 API Key，从模型广场复制完整模型 ID。", "Create a China-region SiliconFlow API key and copy the full model ID from the model catalog."),
                ("分段识别选语音模型，文本与视觉必须选相应能力模型；国际站请用对应地址。", "Choose a speech model for segment ASR, or the matching text/vision model; use the matching international endpoint if needed."),
            ],
        },
        MIMO => Guide {
            console: Some("https://platform.xiaomimimo.com/"),
            docs: "https://mimo.mi.com/docs/zh-CN/quick-start/summary/first-api-call",
            steps: &[
                ("使用小米账号登录 MiMo 开放平台，进入「API Keys」。", "Sign in to MiMo with a Xiaomi account and open API Keys."),
                ("创建并命名密钥，立即复制完整密钥，通常以 sk- 开头。", "Create and name a key. Copy the complete key immediately. It usually starts with sk-."),
                ("粘贴密钥并测试。分段识别与文本模型可手动共用密钥，两个服务请分别测试。", "Paste the key and test. Segment speech and text can share a key manually. Test both services separately."),
            ],
        },
        GEMINI => Guide {
            console: key_page(GEMINI),
            docs: "https://ai.google.dev/gemini-api/docs/api-key",
            steps: &[
                ("登录 Google AI Studio，点击「Create API key」。", "Sign in to Google AI Studio and choose Create API key."),
                ("选择或创建 Google Cloud 项目，复制密钥并粘贴到这里。", "Select or create a Google Cloud project, then copy and paste the key here."),
                ("无法直连时，可填写已启动的本机代理，例如 127.0.0.1:7897。代理只用于视觉请求。", "If direct access fails, enter a running local proxy such as 127.0.0.1:7897. Only vision uses it."),
            ],
        },
        _ => Guide {
            console: None,
            docs: "https://github.com/JWM0203/MeetingCopilot",
            steps: if realtime { &[
                ("输入支持百炼实时语音协议的 WSS 地址、模型名和对应密钥。", "Enter the WSS endpoint, model and key for a DashScope-compatible streaming service."),
                ("请自行确认服务商和地区。更改地址会清空本栏密钥。", "Verify the provider and region. Changing the URL clears this key."),
            ] } else { &[
                ("填写可信的 OpenAI 兼容 HTTPS 地址、模型名和密钥。请确认模型支持所选输入类型。", "Enter a trusted OpenAI-compatible HTTPS endpoint, model and key. Verify the model accepts the selected input type."),
                ("程序会补齐 /chat/completions。更改地址会清空本栏密钥。", "The app appends /chat/completions when needed. Changing the URL clears this key."),
            ] },
        },
    }
}

pub fn field_help(
    ui: &mut Ui,
    p: Palette,
    en: bool,
    preset: Option<(&str, &str)>,
    realtime: bool,
    protocol: &str,
    segment: bool,
) {
    let t = |zh, english| label(en, zh, english);
    let (url, model) = preset.unwrap_or_default();
    let help = guide(url, realtime);
    egui::CollapsingHeader::new(t("获取密钥与填写说明", "Key and setup guide"))
        .id_salt(("provider-guide", realtime))
        .show(ui, |ui| {
            if preset.is_some() {
                subtle(ui, p, &format!("Base URL: {url}"));
                subtle(ui, p, &format!("Model ID: {model}"));
                for (i, &(zh, english)) in help.steps.iter().enumerate() {
                    subtle(ui, p, &format!("{}. {}", i+1, t(zh, english)));
                }
            } else {
                subtle(ui, p, t("填写服务商官方地址、完整模型 ID 和对应 API Key；确认协议及模型能力。", "Enter the provider's documented endpoint, full model ID and API key; verify protocol and model capability."));
            }
            if preset.is_some() {
                let use_for = match model {
                    "fun-asr-realtime" | "paraformer-realtime-v2" => t("适合会议实时字幕；原有阿里流式路线。", "For live meeting captions; existing DashScope streaming route."),
                    "gpt-live-transcribe" => t("适合需要增量字幕的 OpenAI API 用户。", "For OpenAI API users who need incremental captions."),
                    "gpt-transcribe" | "whisper-large-v3-turbo" | "FunAudioLLM/SenseVoiceSmall" => t("适合按语音片段返回的转写，不是逐字实时流。", "For clip-based speech transcription, not per-word live streaming."),
                    "qwen-flash" | "deepseek-flash" | "deepseek-v4-flash" => t("优先尝试在会议中的短问答；实际延迟请通过测试确认。", "Start here for short meeting answers; test actual latency."),
                    "gpt-6-luna" | "gemini-helium" => t("支持文本问答及截图理解；选择对应功能并实际测试。", "For text answers and screenshot understanding; select the role and test it."),
                    "qwen-plus" | "deepseek-v4-pro" | "mimo-v2.6-pro" => t("适合较复杂的问答；速度与实际费用以服务商为准。", "For more complex questions; check provider latency and billing."),
                    "qwen3-vl-plus" | "mimo-v2.6-flash" | "gemini-3.5-flash-lite" => t("用于截图理解；测试图片输入是否可用。", "For screenshot understanding; test image input."),
                    _ => "",
                };
                if !use_for.is_empty() {
                    subtle(ui, p, use_for);
                }
            }
            let (route, protocol_docs) = match protocol {
                "openai-audio" => ("/audio/transcriptions (multipart WAV → JSON text)", "https://developers.openai.com/api/docs/guides/speech-to-text"),
                "openai-realtime" => ("WebSocket transcription (session.update / audio buffer)", "https://developers.openai.com/api/docs/guides/realtime-transcription"),
                _ if realtime => ("DashScope WebSocket (run-task / finish-task)", "https://help.aliyun.com/zh/model-studio/fun-asr-realtime-websocket-api"),
                _ => ("/chat/completions", "https://developers.openai.com/api/reference/resources/chat/subresources/completions/methods/create"),
            };
            subtle(ui, p, route);
            if segment { subtle(ui, p, t("分段识别在语音片段结束后返回，不等同于实时增量字幕。", "Segment ASR returns text after a speech clip ends, not live partial captions.")); }
            ui.hyperlink_to(t("接口协议说明", "Protocol documentation"), protocol_docs);
            if model == "mimo-v2.5-asr" {
                subtle(ui, p, t("分段识别为 Beta，整句返回。需要逐字字幕可选择云端流式。", "Segment ASR is in beta. Choose cloud streaming for live partial captions."));
            }
            subtle(ui, p, t("费用由服务商收取。请勿在反馈或截图中分享密钥。", "Your provider handles billing. Keep keys out of screenshots and support messages."));
            ui.horizontal_wrapped(|ui| {
                if let Some(site) = help.console {
                    ui.hyperlink_to(t("控制台", "Console"), site);
                }
                ui.hyperlink_to(t("官方说明", "Documentation"), help.docs);
                if url == BAILIAN {
                    ui.hyperlink_to(t("国际站", "International"), INTERNATIONAL);
                }
            });
        });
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

// Retain only safe metadata per test slot. The persisted verdict deliberately
// contains no account identifiers or server text.
#[derive(Clone, Copy)]
struct Details {
    at: u64,
    elapsed: u64,
    status: Option<u16>,
    reason: help::Outcome,
}
impl Details {
    fn from_result(v: Verdict, slot: usize, raw: &str, started: u64) -> Self {
        let (reason, status) = if v.ok {
            (help::OK, None)
        } else if slot >= 4 {
            (help::LOCAL_ERROR, None)
        } else {
            help::decode(raw)
        };
        let measured = raw
            .strip_prefix("连接成功 · Connected · ")
            .and_then(|s| s.strip_suffix(" ms"))
            .and_then(|s| s.parse::<u64>().ok())
            .filter(|_| v.ok && matches!(slot, 1 | 2));
        Self {
            at: v.at,
            elapsed: measured.unwrap_or_else(|| v.at.saturating_sub(started)),
            status,
            reason,
        }
    }
    fn matches(self, v: Verdict) -> bool {
        self.at == v.at && (self.reason == help::OK) == v.ok
    }
    fn report(self, slot: usize) -> String {
        let role = match slot {
            0 => "ASR segment",
            1 => "Text",
            2 => "Vision",
            3 => "ASR realtime",
            4 => "Local Whisper",
            _ => "Local realtime",
        };
        let http = self
            .status
            .map_or(String::new(), |status| format!(" · HTTP {status}"));
        let t = self.at / 1000;
        format!(
            "{} · {}{}\n{:02}:{:02}:{:02} UTC · {} ms",
            role,
            self.reason.code,
            http,
            t / 3600 % 24,
            t / 60 % 60,
            t % 60,
            self.elapsed
        )
    }
}
fn detail_id(slot: usize) -> egui::Id {
    egui::Id::new(("connection-result", slot))
}
const START: &str = "connection-start";

impl Desk {
    pub fn test_connection(&mut self, ui: &Ui, role: usize) {
        self.test_service(ui, role, false);
    }
    pub fn test_speech(&mut self, ui: &Ui) {
        self.test_service(ui, 0, true);
    }
    fn test_service(&mut self, ui: &Ui, role: usize, sample: bool) {
        if !self.demo && !self.probe_busy {
            let start = now();
            self.probe(role, sample);
            ui.data_mut(|data| data.insert_temp(egui::Id::new(START), (self.probe_seq, start)));
        }
    }
    pub fn remember_probe(&self, ui: &Ui) {
        if self.probe_busy || self.settings_message.is_empty() {
            return;
        }
        let Some((role, cfg)) = &self.checked else {
            return;
        };
        let slot = cfg.test_slot(*role);
        let Some(v) = self.draft.verdicts[slot] else {
            return;
        };
        if !self.draft.same_test(cfg, slot) {
            return;
        }
        ui.data_mut(|data| {
            let Some((seq, started)) = data.remove_temp::<(u64, u64)>(egui::Id::new(START)) else {
                return;
            };
            if seq == self.probe_seq {
                data.insert_temp(
                    detail_id(slot),
                    Details::from_result(v, slot, &self.settings_message, started),
                );
            }
        });
    }

    pub fn probe_message(&self, ui: &mut Ui, p: Palette, role: usize) {
        let en = self.draft.ui_en;
        let t = |zh, english| label(en, zh, english);
        let slot = self.draft.test_slot(role);
        let trial = role == 0
            && self.sample_run
            && self.checked.as_ref().is_some_and(|(idx, c)| {
                *idx == role && c.test_slot(role) == slot && c.same_test(&self.draft, slot)
            });
        if self.probe_busy
            && self.checked.as_ref().is_some_and(|(index, cfg)| {
                *index == role && cfg.test_slot(role) == slot && cfg.same_test(&self.draft, slot)
            })
        {
            if !trial {
                subtle(ui, p, t("正在测试…", "Testing…"));
            }
            return;
        }
        let Some(v) = self.draft.verdicts[slot] else {
            return;
        };
        if trial && !self.settings_message.is_empty() {
            let result = if v.ok {
                format!(
                    "{}   {}",
                    t("识别结果", "Transcript"),
                    self.settings_message
                )
            } else {
                crate::device_preview::status_text(&self.settings_message, en).to_owned()
            };
            ui.add(
                egui::Label::new(RichText::new(result).size(14.).color(if v.ok {
                    p.accent
                } else {
                    p.fg
                }))
                .wrap(),
            );
            return;
        }
        let last = ui
            .data(|data| data.get_temp::<Details>(detail_id(slot)))
            .filter(|info| info.matches(v));
        let state = verdict(v, en);
        let Some(info) = last else {
            subtle(ui, p, &state);
            if !v.ok {
                subtle(
                    ui,
                    p,
                    t(
                        "请重新测试以查看当前排查建议。",
                        "Retest to see troubleshooting tips.",
                    ),
                );
            }
            return;
        };
        subtle(ui, p, &format!("{state} · {} ms", info.elapsed));
        if !v.ok {
            let reason = info.reason;
            ui.add(
                egui::Label::new(
                    RichText::new(t(reason.zh, reason.en))
                        .size(13.)
                        .color(p.text),
                )
                .wrap(),
            );
            if reason.retryable() {
                subtle(
                    ui,
                    p,
                    t(
                        "可以稍后手动重试，程序不会自动重发。",
                        "You can retry later. No automatic retry.",
                    ),
                );
            }
        }
        egui::CollapsingHeader::new(t("连接详情", "Connection details"))
            .id_salt(("connection-details", slot))
            .show(ui, |ui| {
                let report = info.report(slot);
                subtle(ui, p, crate::settings::service_name(&self.draft, slot, en));
                subtle(ui, p, &report);
                if ui.small_button(t("复制测试结果", "Copy result")).clicked() {
                    ui.ctx().copy_text(report);
                }
            });
    }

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
                "MiMo 分段  +  MiMo 回答 · Beta",
                "MiMo speech  +  MiMo answers · Beta",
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
        if !self.demo {
            subtle(
                ui,
                p,
                t(
                    "测试仅使用样例数据，云端服务可能计费。",
                    "Tests use sample data. Cloud provider fees may apply.",
                ),
            );
        }
        let asr = match self.draft.backend.as_str() {
            "cloud" => &self.draft.segment,
            "cloud-realtime" => &self.draft.realtime,
            _ => &self.draft.text,
        };
        let local = self.draft.backend.starts_with("local");
        for (role, name, ready) in [
            (0, t("语音识别", "Speech"), local || asr.ready()),
            (1, t("文本模型", "Text"), self.draft.text.ready()),
            (2, t("视觉模型", "Vision"), self.draft.vision.ready()),
        ] {
            let slot = self.draft.test_slot(role);
            let tested = self.draft.verdicts[slot].is_some();
            let mut run = false;
            row(ui, p, name, |ui| {
                if !ready {
                    ui.label(t("未配置", "Unset"));
                } else if !self.demo {
                    let action = if tested {
                        t("重新测试", "Retest")
                    } else {
                        t("测试连接", "Test")
                    };
                    run = ui
                        .add_enabled(!self.probe_busy, egui::Button::new(action))
                        .clicked();
                }
            });
            if run {
                self.test_connection(ui, role);
            }
            if ready {
                let model = crate::settings::service_name(&self.draft, slot, en);
                if !tested && !self.probe_busy {
                    subtle(ui, p, &format!("{model} · {}", t("未测试", "Untested")));
                } else {
                    subtle(ui, p, model);
                    self.probe_message(ui, p, role);
                }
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
    fn provider_classification_obeys_http_precedence_and_retry_rules() {
        use help::*;
        let old = include_str!("../../electron/providerErrors.ts");
        let retryable = old
            .split_once("const RETRYABLE:")
            .unwrap()
            .1
            .split_once("]);")
            .unwrap()
            .0;
        for reason in &ALL[..14] {
            assert!(old.contains(&format!("{}: {{", reason.code)));
            assert_eq!(
                retryable.contains(&format!("'{}'", reason.code)),
                reason.retryable()
            );
            assert!(!reason.zh.is_empty() && !reason.en.is_empty());
        }
        for (code, expected) in [
            (401, INVALID_KEY),
            (402, INSUFFICIENT_BALANCE),
            (403, PERMISSION_DENIED),
            (404, MODEL_NOT_FOUND),
            (407, PROXY_ERROR),
            (408, TIMEOUT),
            (429, RATE_LIMITED),
            (503, PROVIDER_ERROR),
            (400, REGION_MISMATCH),
        ] {
            let text = help::http(
                code,
                br#"{"error":{"message":"region mismatch sk-test-private"}}"#,
            );
            assert_eq!(decode(&text), (expected, Some(code)));
            assert!(!text.contains("sk-test-private"));
        }
    }

    #[test]
    fn ws_and_http_failures_never_echo_untrusted_fields() {
        use help::*;
        for (detail, expected) in [
            ("InvalidApiKey", INVALID_KEY),
            ("AccessDenied", PERMISSION_DENIED),
            ("Arrearage", INSUFFICIENT_BALANCE),
            ("Throttling", RATE_LIMITED),
            ("InvalidParameter model", MODEL_NOT_FOUND),
            ("region mismatch", REGION_MISMATCH),
            ("InternalError", PROVIDER_ERROR),
        ] {
            let header = serde_json::json!({"event":"task-failed","error_code":detail,
                "error_message":"Authorization: Bearer sk-fake", "request_id":"sk-fake"});
            let reason = provider(&header).unwrap();
            assert_eq!(reason, expected);
            let msg = reason.message();
            assert!(!msg.contains("sk-fake"));
            assert_eq!(decode(&msg), (expected, None));
        }
    }

    #[test]
    fn connection_details_only_copy_validated_metadata_and_match_the_verdict() {
        let v = Verdict {
            ok: false,
            at: 3_723_000,
        };
        let untrusted = r"HTTP 401 · INVALID_KEY · C:\private\sk-secret?proxy=foo";
        let d = Details::from_result(v, 3, untrusted, v.at - 120);
        assert_eq!(
            d.report(3),
            "ASR realtime · INVALID_KEY · HTTP 401\n01:02:03 UTC · 120 ms"
        );
        assert!(d.matches(v));
        assert!(!d.matches(Verdict { at: v.at + 1, ..v }));
        assert!(!d.matches(Verdict { ok: true, ..v }));
        let ok = Verdict { ok: true, ..v };
        let d = Details::from_result(ok, 1, "连接成功 · Connected · 25 ms", v.at - 90);
        assert_eq!(d.elapsed, 25);
        for raw in [
            untrusted,
            "HTTP 777 · OK · private",
            "private",
            "Bearer sk-secret",
        ] {
            for slot in 0..6 {
                let report = Details::from_result(v, slot, raw, v.at).report(slot);
                assert!(
                    !report.contains("private")
                        && !report.contains("secret")
                        && !report.contains("OK")
                );
            }
        }
    }

    #[test]
    fn all_external_help_links_come_from_the_original_catalog() {
        let original = include_str!("../../shared/providerCatalog.ts");
        assert!(original.contains(&format!("'{INTERNATIONAL}'")));
        for endpoint in [MIMO, BAILIAN, DEEPSEEK, GEMINI, ""] {
            let support = guide(endpoint, false);
            for site in [support.console, Some(support.docs), key_page(endpoint)]
                .into_iter()
                .flatten()
            {
                assert!(site.starts_with("https://"));
                assert!(original.contains(&format!("'{site}'")));
            }
            assert!(support
                .steps
                .iter()
                .all(|(a, b)| !a.is_empty() && !b.is_empty()));
        }
        for endpoint in [
            "https://dashscope.aliyuncs.com/compatible-mode/v1",
            "https://api.openai.com/v1",
            "wss://api.openai.com/v1/realtime?intent=transcription",
            "https://api.groq.com/openai/v1",
            "https://api.siliconflow.cn/v1",
        ] {
            let support = guide(endpoint, endpoint.starts_with("wss:"));
            assert!(support.console.is_some());
            assert!(support.docs.starts_with("https://"));
            assert!(key_page(endpoint).is_some());
            assert!(support
                .steps
                .iter()
                .all(|(zh, en)| !zh.is_empty() && !en.is_empty()));
        }
        let custom = "https://relay.invalid/api.deepseek.com/v1";
        assert!(key_page(custom).is_none() && guide(custom, false).console.is_none());
    }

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
