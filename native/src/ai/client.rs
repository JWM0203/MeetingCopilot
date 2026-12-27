use crate::data::Endpoint;
use crate::provider_help as help;
use reqwest::{Client, Proxy, Url};
use serde_json::{json, Value};
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

const CANCELLED: &str = "已取消 · Cancelled";
const INVALID: &str = "模型返回的数据无效 · Invalid model response";
const NO_ANSWER: &str = "未收到回答正文，请核对模型 · No answer text";
const MAX_RESPONSE: usize = 8 * 1024 * 1024;

#[derive(Clone, Copy, PartialEq)]
pub(super) enum Kind {
    Answer,
    Translation,
    Vision,
    Memo,
    Warm,
    TextTest,
    VisionTest,
}

impl Kind {
    fn streaming(self) -> bool {
        matches!(self, Self::Answer | Self::Translation)
    }
}

pub(super) fn check(cancel: &AtomicBool) -> Result<(), String> {
    if cancel.load(Ordering::Acquire) {
        Err(CANCELLED.into())
    } else {
        Ok(())
    }
}

fn request(e: &Endpoint, messages: Vec<Value>, kind: Kind) -> Result<(Url, Value), String> {
    let bad_url = help::CONFIG_ERROR.message();
    if !e.ready() {
        return Err(bad_url);
    }
    let mut url = Url::parse(e.url.trim()).map_err(|_| bad_url.clone())?;
    let loopback = matches!(url.host_str(), Some("127.0.0.1" | "[::1]" | "localhost"));
    if !(url.scheme() == "https" || (loopback && url.scheme() == "http"))
        || !url.username().is_empty()
        || url.password().is_some()
        || url.host_str().is_none()
        || url.fragment().is_some()
    {
        return Err(bad_url);
    }
    let base = url.path().trim_end_matches('/');
    if base.ends_with("/chat/completions") {
        let path = base.to_owned();
        url.set_path(&path);
    } else {
        url.set_path(&format!("{base}/chat/completions"));
    }
    let mut model = e.model.trim();
    let mut body = json!({"messages":messages,"stream":kind.streaming()});
    if !matches!(kind, Kind::Vision | Kind::VisionTest) {
        // A relay may use the same model name but reject provider-specific fields.
        let official = url.scheme() == "https" && url.port().is_none();
        let mimo = official
            && url.host_str() == Some("api.xiaomimimo.com")
            && matches!(
                model,
                "mimo-v2.6-flash" | "mimo-v2.6-pro" | "mimo-v2.6-pro-ultraspeed"
            );
        let translating = kind == Kind::Translation;
        // MiMo 2.6 defaults to thinking mode and disallows custom sampling there.
        let deepseek = official
            && url.host_str() == Some("api.deepseek.com")
            && matches!(
                model,
                "deepseek-flash"
                    | "deepseek-chat"
                    | "deepseek-v4-flash"
                    | "deepseek-reasoner"
                    | "deepseek-v4-pro"
            );
        // Use standards-only requests for unfamiliar compatible models.
        // Optional sampling and token fields are not universally accepted.
        if deepseek || (mimo && translating) {
            body["temperature"] = json!(match kind {
                Kind::TextTest => 0.,
                Kind::Memo => 0.2,
                _ => 0.5,
            });
        }
        if deepseek || mimo {
            if matches!(kind, Kind::TextTest | Kind::Warm) {
                body["max_tokens"] = json!(if kind == Kind::Warm { 1 } else { 256 });
            }
            if kind == Kind::Memo {
                body["max_tokens"] = json!(700);
            }
        } else if official
            && url.host_str() == Some("api.openai.com")
            && matches!(kind, Kind::TextTest | Kind::Warm | Kind::Memo)
        {
            body["max_completion_tokens"] = json!(if kind == Kind::Memo { 700 } else { 256 });
        }
        if mimo && translating {
            body["thinking"] = json!({"type":"disabled"});
        } else if official && url.host_str() == Some("api.deepseek.com") {
            match model {
                "deepseek-flash" | "deepseek-chat" => {
                    model = "deepseek-flash";
                    body["thinking"] = json!({"type":"disabled"});
                }
                "deepseek-v4-flash" | "deepseek-reasoner" => {
                    model = "deepseek-v4-flash";
                    body["thinking"] = json!({"type":if translating {"disabled"} else {"enabled"}});
                }
                "deepseek-v4-pro" if translating => {
                    body["thinking"] = json!({"type":"disabled"});
                }
                _ => {}
            }
        }
    }
    body["model"] = json!(model);
    Ok((url, body))
}

fn content(value: &Value) -> Result<Option<&str>, String> {
    if value.get("error").is_some_and(|v| !v.is_null()) {
        return Err(help::provider(&value["error"])
            .unwrap_or(help::PROVIDER_ERROR)
            .message());
    }
    let choice = &value["choices"][0];
    Ok(choice["delta"]["content"]
        .as_str()
        .or_else(|| choice["message"]["content"].as_str()))
}

#[derive(Default)]
struct Events {
    pending: Vec<u8>,
    text: String,
}
impl Events {
    fn push(
        &mut self,
        bytes: &[u8],
        cancel: &AtomicBool,
        delta: &mut impl FnMut(&str),
    ) -> Result<bool, String> {
        // Buffer bytes, not lossy chunks. CRLF and multibyte characters may
        // both straddle network reads. Providers often omit the blank SSE line.
        for part in bytes.split_inclusive(|&b| matches!(b, b'\r' | b'\n')) {
            check(cancel)?;
            self.pending.extend_from_slice(part);
            if !part.ends_with(b"\n") && !part.ends_with(b"\r") {
                continue;
            }
            let line = std::str::from_utf8(&self.pending)
                .map_err(|_| INVALID)?
                .trim_start_matches('\u{feff}');
            if let Some(data) = line.strip_prefix("data:").map(str::trim) {
                if data == "[DONE]" {
                    self.pending.clear();
                    return Ok(true);
                }
                if !data.is_empty() {
                    let event: Value = serde_json::from_str(data).map_err(|_| INVALID)?;
                    if let Some(t) = content(&event)?.filter(|v| !v.is_empty()) {
                        // Some gateways repeat the completed message after streaming deltas.
                        // Repeated delta tokens themselves are significant and must be kept.
                        let t = if event["choices"][0]["delta"]["content"].is_string() {
                            t
                        } else {
                            t.strip_prefix(&self.text).unwrap_or(t)
                        };
                        if !t.is_empty() {
                            self.text.push_str(t);
                            delta(t);
                        }
                    }
                }
            }
            self.pending.clear();
        }
        Ok(false)
    }
}

async fn send(
    e: &Endpoint,
    messages: Vec<Value>,
    kind: Kind,
    cancel: &AtomicBool,
    mut delta: impl FnMut(&str),
    timeout: Duration,
) -> Result<String, String> {
    check(cancel)?;
    let (url, body) = request(e, messages, kind)?;
    // Never replay a paid request. Separate clients also isolate vision proxy
    // configuration from text and other parallel requests.
    let mut builder = Client::builder()
        .no_proxy()
        .redirect(reqwest::redirect::Policy::none())
        .retry(reqwest::retry::never())
        .timeout(timeout);
    if matches!(kind, Kind::Vision | Kind::VisionTest) && !e.proxy.trim().is_empty() {
        let address = e.proxy.trim();
        let address = if address.contains("://") {
            address.to_owned()
        } else {
            format!("http://{address}")
        };
        let proxy = Proxy::all(address).map_err(|_| help::PROXY_ERROR.message())?;
        builder = builder.proxy(proxy);
    }
    let proxied = matches!(kind, Kind::Vision | Kind::VisionTest) && !e.proxy.trim().is_empty();
    let transport = |err| help::network(&err, proxied);
    let client = builder.build().map_err(transport)?;
    let key = crate::data::sanitize_key(&e.key);
    if key.is_empty() {
        return Err(help::CONFIG_ERROR.message());
    }
    let req = client.post(url).bearer_auth(key).json(&body);
    check(cancel)?;
    let mut res = req.send().await.map_err(transport)?;
    if !res.status().is_success() {
        let status = res.status().as_u16();
        let mut detail = Vec::new();
        if matches!(status, 400 | 422) {
            while let Ok(Some(chunk)) = res.chunk().await {
                if detail.len() + chunk.len() > 16384 {
                    break;
                }
                detail.extend_from_slice(&chunk);
            }
        }
        return Err(help::http(status, &detail));
    }
    let stream = kind.streaming()
        && !res
            .headers()
            .get("content-type")
            .and_then(|h| h.to_str().ok())
            .is_some_and(|h| h.to_ascii_lowercase().starts_with("application/json"));
    let mut events = Events::default();
    let mut raw = Vec::new();
    let mut total = 0;
    while let Some(chunk) = res.chunk().await.map_err(transport)? {
        check(cancel)?;
        total += chunk.len();
        if total > MAX_RESPONSE {
            return Err(INVALID.into());
        }
        if stream {
            if events.push(&chunk, cancel, &mut delta)? {
                break;
            }
        } else {
            raw.extend_from_slice(&chunk);
        }
    }
    check(cancel)?;
    if stream {
        if !events.pending.is_empty() {
            events.push(b"\n", cancel, &mut delta)?;
        }
        if events.text.trim().is_empty() {
            return Err(NO_ANSWER.into());
        }
        return Ok(events.text);
    }
    let value: Value = serde_json::from_slice(&raw).map_err(|_| INVALID)?;
    let text = content(&value)?;
    let choice = &value["choices"][0];
    // Cache warming may finish before a reasoning model emits text. An explicit test must return text.
    if kind == Kind::Warm
        && text.is_none()
        && choice["finish_reason"] == "length"
        && choice["message"]["reasoning_content"].is_string()
    {
        return Ok(String::new());
    }
    let text = text.ok_or(NO_ANSWER)?.trim();
    if text.is_empty() && kind != Kind::Warm {
        return Err(NO_ANSWER.into());
    }
    if kind.streaming() || kind == Kind::Vision {
        delta(text);
    }
    Ok(text.to_owned())
}

pub(super) fn complete(
    e: &Endpoint,
    messages: Vec<Value>,
    kind: Kind,
    cancel: &AtomicBool,
    delta: impl FnMut(&str),
) -> Result<String, String> {
    check(cancel)?;
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .map_err(|_| help::NETWORK_UNREACHABLE.message())?;
    let timeout = Duration::from_secs(if matches!(kind, Kind::TextTest | Kind::VisionTest) {
        15
    } else {
        60
    });
    // The caller owns this worker thread. Re-poll the same pinned future to
    // observe cancellation even while waiting for DNS, headers or a stalled body.
    let result = runtime.block_on(async {
        let mut job = std::pin::pin!(send(e, messages, kind, cancel, delta, timeout));
        loop {
            check(cancel)?;
            if let Ok(result) = tokio::time::timeout(Duration::from_millis(40), job.as_mut()).await
            {
                check(cancel)?;
                return result;
            }
        }
    });
    runtime.shutdown_background();
    result
}

#[cfg(test)]
mod tests {
    use super::*;
    fn endpoint(base: &str, model: &str) -> Endpoint {
        let mut ep = Endpoint::at(base, model);
        ep.key = "dummy".into();
        ep
    }
    #[test]
    fn official_deepseek_only() {
        let body = |url, model| {
            request(&endpoint(url, model), vec![], Kind::Answer)
                .unwrap()
                .1
        };
        let official = "https://api.deepseek.com/v1/";
        assert_eq!(
            body(official, "deepseek-flash")["thinking"]["type"],
            "disabled"
        );
        assert_eq!(
            body(official, "deepseek-reasoner")["model"],
            "deepseek-v4-flash"
        );
        assert_eq!(
            body(official, "deepseek-v4-flash")["thinking"]["type"],
            "enabled"
        );
        assert!(body(official, "deepseek-v4-pro").get("thinking").is_none());
        for base in [
            "https://api.deepseek.com.example/v1",
            "https://api.deepseek.com:111/v1",
            "https://relay.invalid/v1",
        ] {
            let relay = body(base, "deepseek-chat");
            assert_eq!(relay["model"], "deepseek-chat");
            assert!(relay.get("thinking").is_none());
        }
        for base in [
            "http://api.deepseek.com/v1",
            "https://user@api.deepseek.com/v1",
            "file:///v1",
        ] {
            assert!(request(&endpoint(base, "deepseek-chat"), vec![], Kind::Answer).is_err());
        }
    }
    #[test]
    fn translation_stays_streaming_and_disables_supported_reasoning_only() {
        let body = |url, model, kind| request(&endpoint(url, model), vec![], kind).unwrap().1;
        let deepseek = "https://api.deepseek.com/v1";
        let mimo = "https://api.xiaomimimo.com/v1";
        for (model, id) in [
            ("deepseek-chat", "deepseek-flash"),
            ("deepseek-flash", "deepseek-flash"),
            ("deepseek-reasoner", "deepseek-v4-flash"),
            ("deepseek-v4-flash", "deepseek-v4-flash"),
            ("deepseek-v4-pro", "deepseek-v4-pro"),
        ] {
            let tr = body(deepseek, model, Kind::Translation);
            assert_eq!(tr["model"], id);
            assert_eq!(tr["stream"], true);
            assert_eq!(tr["thinking"]["type"], "disabled");
        }
        for model in [
            "mimo-v2.6-flash",
            "mimo-v2.6-pro",
            "mimo-v2.6-pro-ultraspeed",
        ] {
            let tr = body(mimo, model, Kind::Translation);
            assert_eq!(tr["model"], model);
            assert_eq!(tr["stream"], true);
            assert_eq!(tr["thinking"]["type"], "disabled");
            for kind in [Kind::Answer, Kind::Memo, Kind::Warm, Kind::TextTest] {
                let normal = body(mimo, model, kind);
                assert!(normal.get("thinking").is_none());
                assert!(normal.get("temperature").is_none());
            }
        }
        for (url, model) in [
            ("https://relay.invalid/v1", "deepseek-reasoner"),
            ("https://api.xiaomimimo.com.example/v1", "mimo-v2.6-pro"),
            ("https://api.xiaomimimo.com:111/v1", "mimo-v2.6-flash"),
            (mimo, "custom"),
            (deepseek, "custom"),
        ] {
            let tr = body(url, model, Kind::Translation);
            assert_eq!(tr, body(url, model, Kind::Answer));
            assert!(tr.get("thinking").is_none());
            assert!(tr.get("temperature").is_none());
        }
    }
    #[test]
    fn custom_and_openai_parameter_contract() {
        let image = vec![
            json!({"role":"user","content":[{"type":"text","text":"describe"},{"type":"image_url","image_url":{"url":"data:image/png;base64,abc"}}]}),
        ];
        for url in [
            "https://dashscope.aliyuncs.com/compatible-mode/v1",
            "https://relay.invalid/v1/chat/completions",
        ] {
            let (target, body) = request(
                &endpoint(url, "qwen3-vl-plus"),
                image.clone(),
                Kind::VisionTest,
            )
            .unwrap();
            assert!(target.path().ends_with("/chat/completions"));
            assert_eq!(body["messages"], json!(image));
            assert_eq!(body["model"], "qwen3-vl-plus");
            assert!(body.get("temperature").is_none());
        }
        for model in ["gemini-3.5-flash-lite", "gemini-helium"] {
            let (target, body) = request(
                &endpoint(
                    "https://generativelanguage.googleapis.com/v1beta/openai",
                    model,
                ),
                image.clone(),
                Kind::VisionTest,
            )
            .unwrap();
            assert_eq!(target.path(), "/v1beta/openai/chat/completions");
            assert_eq!(body["model"], model);
            assert_eq!(body["messages"], json!(image));
            assert!(body.get("temperature").is_none());
            assert!(body.get("max_tokens").is_none());
        }
        let (_, body) = request(
            &endpoint("https://api.openai.com/v1", "gpt-6-luna"),
            vec![],
            Kind::TextTest,
        )
        .unwrap();
        assert_eq!(body["max_completion_tokens"], 256);
        assert!(body.get("max_tokens").is_none());
        assert!(body.get("temperature").is_none());
        let (_, body) = request(
            &endpoint("https://relay.invalid/v1", "arbitrary"),
            vec![],
            Kind::TextTest,
        )
        .unwrap();
        assert!(body.get("temperature").is_none());
        assert!(body.get("max_tokens").is_none());
    }
    #[test]
    fn sse_split_every_byte() {
        let data=": note\r\ndata: {\"choices\":[{\"delta\":{\"reasoning_content\":\"private\"}}]}\r\n\
        data: {\"choices\":[{\"delta\":{\"content\":\"测试🌎\"}}]}\r\n\
        data: {\"choices\":[{\"message\":{\"content\":\"ok\"}}]}\ndata: [DONE]\r\ndata: malformed\n";
        let cancel = AtomicBool::new(false);
        let mut events = Events::default();
        let mut output = Vec::new();
        for byte in data.as_bytes().chunks(1) {
            if events
                .push(byte, &cancel, &mut |s| output.push(s.to_owned()))
                .unwrap()
            {
                break;
            }
        }
        assert_eq!(events.text, "测试🌎ok");
        assert_eq!(output, ["测试🌎", "ok"]);
        for line in ["data: {\"error\":\"secret\"}\n", "data: broken\n"] {
            let err = Events::default()
                .push(line.as_bytes(), &cancel, &mut |_| {})
                .unwrap_err();
            assert!(!err.contains("secret"));
        }
    }
}
