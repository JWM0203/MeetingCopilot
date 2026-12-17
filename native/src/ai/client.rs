use crate::data::Endpoint;
use reqwest::{Client, Proxy, Url};
use serde_json::{json, Value};
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

const CANCELLED: &str = "已取消 · Cancelled";
const INVALID: &str = "模型返回的数据无效 · Invalid model response";
const NETWORK: &str = "连接中断，请检查网络和代理 · Check network and proxy";
const TIMEOUT: &str = "模型请求超时 · Request timed out";
const NO_ANSWER: &str = "未收到回答正文，请核对模型 · No answer text";
const MAX_RESPONSE: usize = 8 * 1024 * 1024;

#[derive(Clone, Copy, PartialEq)]
pub(super) enum Kind {
    Answer,
    Vision,
    Memo,
    Warm,
    TextTest,
    VisionTest,
}

pub(super) fn check(cancel: &AtomicBool) -> Result<(), String> {
    if cancel.load(Ordering::Acquire) {
        Err(CANCELLED.into())
    } else {
        Ok(())
    }
}

fn request(e: &Endpoint, messages: Vec<Value>, kind: Kind) -> Result<(Url, Value), String> {
    let bad_url = "请检查模型地址 · Invalid endpoint";
    if !e.ready() {
        return Err("请填写模型、地址和密钥 · Check model, endpoint and key".into());
    }
    let mut url = Url::parse(e.url.trim()).map_err(|_| bad_url)?;
    let loopback = matches!(url.host_str(), Some("127.0.0.1" | "[::1]" | "localhost"));
    if !(url.scheme() == "https" || (loopback && url.scheme() == "http"))
        || !url.username().is_empty()
        || url.password().is_some()
        || url.host_str().is_none()
        || url.fragment().is_some()
    {
        return Err(bad_url.into());
    }
    let base = url.path().trim_end_matches('/');
    if base.ends_with("/chat/completions") {
        let path = base.to_owned();
        url.set_path(&path);
    } else {
        url.set_path(&format!("{base}/chat/completions"));
    }
    let mut model = e.model.trim();
    let mut body = json!({"messages":messages,"stream":kind==Kind::Answer});
    if !matches!(kind, Kind::Vision | Kind::VisionTest) {
        body["temperature"] = json!(match kind {
            Kind::TextTest => 0.,
            Kind::Memo => 0.2,
            _ => 0.5,
        });
        if matches!(kind, Kind::TextTest | Kind::Warm) {
            body["max_tokens"] = json!(1);
        }
        if kind == Kind::Memo {
            body["max_tokens"] = json!(700);
        }
        if url.scheme() == "https"
            && url.host_str() == Some("api.deepseek.com")
            && url.port().is_none()
        {
            // Preserve relay bodies, including when the model name happens to match.
            match model {
                "deepseek-flash" | "deepseek-chat" => {
                    model = "deepseek-flash";
                    body["thinking"] = json!({"type":"disabled"});
                }
                "deepseek-v4-flash" | "deepseek-reasoner" => {
                    model = "deepseek-v4-flash";
                    body["thinking"] = json!({"type":"enabled"});
                }
                _ => {}
            }
        }
    }
    body["model"] = json!(model);
    Ok((url, body))
}

fn transport(err: reqwest::Error) -> String {
    // URLs, prompt text, screenshots and provider bodies may contain secrets.
    if err.is_timeout() {
        TIMEOUT.into()
    } else {
        NETWORK.into()
    }
}

fn http_error(code: u16) -> String {
    let tip = match code {
        401 | 403 => "请核对密钥和权限 · Check key and access",
        404 => "请核对地址和模型名称 · Check endpoint and model",
        429 => "请检查配额或稍后重试 · Check quota or retry later",
        400 | 422 => "模型不支持该请求 · Check model capabilities",
        _ => "请求失败 · Request failed",
    };
    format!("HTTP {code} · {tip}")
}

fn content(value: &Value) -> Result<Option<&str>, String> {
    if value.get("error").is_some_and(|v| !v.is_null()) {
        return Err("模型服务返回错误 · Provider error".into());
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
        for part in bytes.split_inclusive(|&b| b == b'\n') {
            check(cancel)?;
            self.pending.extend_from_slice(part);
            if !part.ends_with(b"\n") {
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
                        self.text.push_str(t);
                        delta(t);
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
        let proxy = Proxy::all(address).map_err(|_| "代理地址无效 · Invalid proxy")?;
        builder = builder.proxy(proxy);
    }
    let client = builder.build().map_err(transport)?;
    let key = e.key.trim().trim_matches(['"', '\'']).trim();
    let key = key.strip_prefix("Bearer ").unwrap_or(key).trim();
    if key.is_empty() {
        return Err("请填写密钥 · Missing key".into());
    }
    let req = client.post(url).bearer_auth(key).json(&body);
    check(cancel)?;
    let mut res = req.send().await.map_err(transport)?;
    if !res.status().is_success() {
        return Err(http_error(res.status().as_u16()));
    }
    let stream = kind == Kind::Answer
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
    let text = content(&value)?.ok_or(NO_ANSWER)?.trim();
    if text.is_empty() && !matches!(kind, Kind::TextTest | Kind::Warm) {
        return Err(NO_ANSWER.into());
    }
    if matches!(kind, Kind::Vision | Kind::Answer) {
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
        .map_err(|_| NETWORK)?;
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
