//! Wire protocols shared with the packaged Python servers and the cloud providers.
use super::{
    dsp::{pcm16, wav, Vad},
    Events,
};
use crate::data::{now, uid, Endpoint};
use crate::provider_help as help;
use base64::{engine::general_purpose::STANDARD, Engine};
use reqwest::{blocking::Client, Url};
use serde_json::{json, Value};
use std::{
    io::{ErrorKind, Read},
    net::{TcpStream, ToSocketAddrs},
    time::{Duration, Instant},
};
use tungstenite::{client::IntoClientRequest, stream::MaybeTlsStream, Message, WebSocket};

const URL_ERROR: &str = "CONFIG_ERROR · 请检查识别地址 · Check the ASR URL";
const WS_ERROR: &str = "NETWORK_UNREACHABLE · 识别连接中断 · ASR connection lost";
const TIMEOUT: &str = "TIMEOUT · 识别服务超时 · ASR service timed out";
const REQUEST_ERROR: &str = "识别请求失败 · ASR request failed";

pub(super) fn validate(ep: &Endpoint, realtime: bool) -> Result<(), String> {
    let u = Url::parse(ep.url.trim()).map_err(|_| URL_ERROR)?;
    let loopback = matches!(u.host_str(), Some("127.0.0.1" | "[::1]" | "localhost"));
    let (secure, plain) = if realtime {
        ("wss", "ws")
    } else {
        ("https", "http")
    };
    if !(u.scheme() == secure || loopback && u.scheme() == plain)
        || !u.username().is_empty()
        || u.password().is_some()
        || u.fragment().is_some()
    {
        return Err(URL_ERROR.into());
    }
    if ep.model.trim().is_empty() || (!loopback && ep.key.trim().is_empty()) {
        return Err(help::CONFIG_ERROR.message());
    }
    Ok(())
}

pub(super) struct Cloud {
    client: Client,
    endpoint: Endpoint,
}
impl Cloud {
    pub fn new(endpoint: Endpoint) -> Result<Self, String> {
        validate(&endpoint, false)?;
        let mut builder = Client::builder()
            .redirect(reqwest::redirect::Policy::none())
            .retry(reqwest::retry::never())
            .connect_timeout(Duration::from_secs(6))
            .timeout(Duration::from_secs(18))
            .no_proxy();
        if !endpoint.proxy.trim().is_empty() {
            builder = builder.proxy(
                reqwest::Proxy::all(endpoint.proxy.trim())
                    .map_err(|_| help::PROXY_ERROR.message())?,
            );
        }
        let client = builder.build().map_err(|_| REQUEST_ERROR)?;
        Ok(Self { client, endpoint })
    }
    pub fn transcribe(&self, pcm: &[f32], language: &str) -> Result<String, String> {
        self.send(&wav(pcm), language)
    }
    pub fn probe(&self, language: &str) -> Result<(), String> {
        let clip: &[u8] = if super::language(language) == Some("en") {
            include_bytes!("../../../resources/test-audio/asr-test-en.wav")
        } else {
            include_bytes!("../../../resources/test-audio/asr-test-zh.wav")
        };
        if !self
            .send(clip, language)?
            .chars()
            .any(char::is_alphanumeric)
        {
            return Err(
                "PROVIDER_ERROR · 测试音频未返回文字 · No transcript for the test audio".into(),
            );
        }
        Ok(())
    }
    fn send(&self, audio: &[u8], language: &str) -> Result<String, String> {
        let base = self.endpoint.url.trim().trim_end_matches('/');
        let url = if base.ends_with("/chat/completions") {
            base.to_owned()
        } else {
            format!("{base}/chat/completions")
        };
        let mut request = self.client.post(url);
        let key = self.endpoint.key.trim();
        if !key.is_empty() {
            request = request.bearer_auth(key)
        }
        let model = self.endpoint.model.trim();
        let mut body = json!({
            "model":model,"stream":false,
            "messages":[{"role":"user","content":[{"type":"input_audio",
                "input_audio":{"data":STANDARD.encode(audio),"format":"wav"}}]}]
        });
        // MiMo's optional language setting is on the request, not the
        // input_audio part. Keep custom OpenAI-compatible requests portable.
        if model == "mimo-v2.5-asr" {
            body["asr_options"] = json!({"language":super::language(language).unwrap_or("auto")});
        }
        let response = request
            .json(&body)
            .send()
            .map_err(|e| help::network(&e, !self.endpoint.proxy.trim().is_empty()))?;
        let status = response.status();
        if !status.is_success() {
            let mut detail = Vec::new();
            if matches!(status.as_u16(), 400 | 422) {
                let _ = response.take(16384).read_to_end(&mut detail);
            }
            return Err(help::http(status.as_u16(), &detail));
        }
        let reply: Value =
            serde_json::from_reader(response.take(1 << 20)).map_err(|_| REQUEST_ERROR)?;
        if !reply["error"].is_null() {
            return Err(help::provider(&reply["error"])
                .unwrap_or(help::PROVIDER_ERROR)
                .message());
        }
        reply["choices"][0]["message"]["content"]
            .as_str()
            .map(|s| s.trim().to_owned())
            .ok_or_else(|| "识别响应格式错误 · Invalid ASR response".into())
    }
}

type Socket = WebSocket<MaybeTlsStream<TcpStream>>;
fn connect(endpoint: &Endpoint) -> Result<Socket, String> {
    validate(endpoint, true)?;
    let mut req = endpoint
        .url
        .trim()
        .into_client_request()
        .map_err(|_| URL_ERROR)?;
    let key = endpoint.key.trim();
    if !key.is_empty() {
        req.headers_mut().insert(
            "Authorization",
            format!("Bearer {key}")
                .parse()
                .map_err(|_| help::INVALID_KEY.message())?,
        );
    }
    let uri = req.uri();
    let host = uri.host().ok_or(URL_ERROR)?.trim_matches(['[', ']']);
    let port = uri
        .port_u16()
        .unwrap_or(if uri.scheme_str() == Some("wss") {
            443
        } else {
            80
        });
    let budget = Duration::from_secs(8);
    let began = Instant::now();
    let socket = (host, port)
        .to_socket_addrs()
        .map_err(|_| help::DNS_ERROR.message())?
        .find_map(|addr| {
            TcpStream::connect_timeout(&addr, budget.saturating_sub(began.elapsed())).ok()
        })
        .ok_or_else(|| help::NETWORK_UNREACHABLE.message())?;
    socket.set_nodelay(true).map_err(|_| WS_ERROR)?;
    socket
        .set_read_timeout(Some(budget))
        .map_err(|_| WS_ERROR)?;
    socket
        .set_write_timeout(Some(Duration::from_secs(5)))
        .map_err(|_| WS_ERROR)?;
    let config = tungstenite::protocol::WebSocketConfig::default()
        .max_message_size(Some(1 << 20))
        .max_frame_size(Some(1 << 20));
    let (ws, _) =
        tungstenite::client_tls_with_config(req, socket, Some(config), None).map_err(|error| {
            match error {
                tungstenite::HandshakeError::Failure(tungstenite::Error::Http(response)) => {
                    help::http(response.status().as_u16(), &[])
                }
                tungstenite::HandshakeError::Failure(tungstenite::Error::Tls(_)) => {
                    help::TLS_ERROR.message()
                }
                _ => help::NETWORK_UNREACHABLE.message(),
            }
        })?;
    Ok(ws)
}

struct Task {
    socket: Socket,
    id: String,
    epoch: u64,
    opened: u64,
    local: bool,
    pending: Vec<f32>,
    samples: u64,
    silence: usize,
    pad_nano: bool,
    last_input: Instant,
}
impl Task {
    fn open(
        ep: &Endpoint,
        lang: &str,
        epoch: u64,
        pad_nano: bool,
        events: &Events,
    ) -> Result<Self, String> {
        let opened = now();
        let mut socket = connect(ep)?;
        let id = uid();
        let mut parameters = json!({"sample_rate":16000,"format":"pcm"});
        if let Some(lang) = super::language(lang) {
            parameters["language_hints"] = json!([lang]);
        }
        let request = json!({
            "header":{"action":"run-task","task_id":id,"streaming":"duplex"},
            "payload":{"task_group":"audio","task":"asr","function":"recognition",
                       "model":ep.model.trim(),"parameters":parameters,"input":{}}
        });
        socket
            .send(Message::text(request.to_string()))
            .map_err(|_| WS_ERROR)?;
        let mut task = Self {
            socket,
            id,
            epoch,
            opened,
            local: ep.url.starts_with("ws://127.0.0.1:") && ep.key.is_empty(),
            pad_nano,
            pending: Vec::new(),
            samples: 0,
            silence: 0,
            last_input: Instant::now(),
        };
        task.wait("task-started", events)?;
        task.timeout(1)?;
        Ok(task)
    }
    fn timeout(&self, ms: u64) -> Result<(), String> {
        let tcp = match self.socket.get_ref() {
            MaybeTlsStream::Plain(s) => s,
            MaybeTlsStream::NativeTls(s) => s.get_ref(),
            _ => return Err(WS_ERROR.into()),
        };
        tcp.set_read_timeout(Some(Duration::from_millis(ms)))
            .map_err(|_| WS_ERROR.into())
    }
    fn wait(&mut self, event: &str, events: &Events) -> Result<(), String> {
        self.timeout(200)?;
        // Final decoding shares the local CPU/GPU across both channels.
        let seconds = if event == "task-started" {
            10
        } else if self.local {
            60
        } else {
            6
        };
        let deadline = Instant::now() + Duration::from_secs(seconds);
        while Instant::now() < deadline {
            if self.read(events)?.as_deref() == Some(event) {
                return Ok(());
            }
        }
        Err(TIMEOUT.into())
    }
    // Read timeouts are not fatal. Keep the parser alive across partial TCP frames.
    fn read(&mut self, events: &Events) -> Result<Option<String>, String> {
        let frame = match self.socket.read() {
            Ok(Message::Text(data)) => data,
            Ok(Message::Close(_)) => return Err(WS_ERROR.into()),
            Ok(_) => return Ok(Some(String::new())),
            Err(tungstenite::Error::Io(e))
                if matches!(e.kind(), ErrorKind::WouldBlock | ErrorKind::TimedOut) =>
            {
                return Ok(None)
            }
            Err(_) => return Err(WS_ERROR.into()),
        };
        let reply: Value =
            serde_json::from_str(&frame).map_err(|_| "无效识别响应 · Invalid ASR message")?;
        let header = &reply["header"];
        if header["task_id"]
            .as_str()
            .is_some_and(|id| !id.is_empty() && id != self.id)
        {
            return Ok(Some(String::new()));
        }
        let event = header["event"].as_str().unwrap_or_default();
        match event {
            "task-failed" => {
                return Err(help::provider(header)
                    .unwrap_or(help::PROVIDER_ERROR)
                    .message())
            }
            "result-generated" => {
                let s = &reply["payload"]["output"]["sentence"];
                if s["heartbeat"] != true {
                    let limit = self.epoch.saturating_add(self.samples / 16);
                    let start = self
                        .epoch
                        .saturating_add(s["begin_time"].as_u64().unwrap_or(0))
                        .min(limit);
                    let end = s["end_time"]
                        .as_u64()
                        .map(|n| self.epoch.saturating_add(n))
                        .unwrap_or(limit)
                        .clamp(start, limit);
                    events.text(
                        s["sentence_end"] == true,
                        s["text"].as_str().unwrap_or(""),
                        start,
                        end,
                        // Cold-start queue time belongs in end-to-end latency.
                        now().saturating_sub(end.max(self.opened)),
                    );
                }
            }
            _ => {}
        }
        Ok(Some(event.to_owned()))
    }
    fn write_pending(&mut self) -> Result<(), String> {
        if self.pending.is_empty() {
            return Ok(());
        }
        self.socket
            .send(Message::binary(pcm16(&self.pending)))
            .map_err(|_| WS_ERROR)?;
        self.samples += self.pending.len() as u64;
        self.pending.clear();
        Ok(())
    }
    fn push(&mut self, frame: &[f32], active: bool, events: &Events) -> Result<(), String> {
        self.last_input = Instant::now();
        self.silence = if active {
            0
        } else {
            self.silence + frame.len()
        };
        self.pending.extend_from_slice(frame);
        if self.pending.len() >= 1600 {
            self.exchange(events)?;
        }
        Ok(())
    }
    fn exchange(&mut self, events: &Events) -> Result<(), String> {
        self.write_pending()?;
        for _ in 0..32 {
            match self.read(events)?.as_deref() {
                Some("task-finished") => return Err(WS_ERROR.into()),
                None => break,
                _ => {}
            }
        }
        Ok(())
    }
    fn finish(mut self, events: &Events) -> Result<(), String> {
        let unpadded = self.samples + self.pending.len() as u64;
        // Nano buffers whole 600 ms blocks; finish-task alone discards a
        // partially filled block. Preserve the final phoneme on manual stop.
        if self.pad_nano {
            let remaining = (self.samples as usize + self.pending.len()) % 9600;
            if remaining > 0 {
                self.pending
                    .resize(self.pending.len() + 9600 - remaining, 0.)
            }
        }
        self.write_pending()?;
        self.samples = unpadded;
        let finish = json!({"header":{"action":"finish-task","task_id":self.id,"streaming":"duplex"},"payload":{"input":{}}});
        self.socket
            .send(Message::text(finish.to_string()))
            .map_err(|_| WS_ERROR)?;
        self.wait("task-finished", events)?;
        let _ = self.socket.close(None);
        Ok(())
    }
}

pub(super) struct Realtime {
    ep: Endpoint,
    lang: String,
    vad: Vad,
    task: Option<Task>,
    nano: bool,
}
impl Realtime {
    pub fn new(ep: Endpoint, lang: String, nano: bool) -> Self {
        Self {
            ep,
            lang,
            vad: Vad::new(),
            task: None,
            nano,
        }
    }
    pub fn probe(&self, events: &Events) -> Result<(), String> {
        let mut task = Task::open(&self.ep, &self.lang, now(), false, events)?;
        // task-started verifies model and credentials without sending audio.
        let finish = json!({"header":{"action":"finish-task","task_id":task.id,"streaming":"duplex"},"payload":{"input":{}}});
        let _ = task.socket.send(Message::text(finish.to_string()));
        let _ = task.socket.close(None);
        Ok(())
    }
    pub fn is_open(&self) -> bool {
        self.task.is_some()
    }
    pub fn poll(&mut self, events: &Events) -> Result<(), String> {
        if let Some(task) = &mut self.task {
            // A suspended input supplies neither speech nor the timed silence
            // that normally ends a task. Drain replies and close it when idle.
            if task.last_input.elapsed() >= Duration::from_secs(10) {
                self.flush(events)?;
                events.emit(json!({"kind":"asrWaiting"}));
            } else {
                task.exchange(events)?;
            }
        }
        Ok(())
    }
    pub fn push(&mut self, frame: &[f32], end: u64, events: &Events) -> Result<(), String> {
        let active = self.vad.voice(frame);
        if self.task.is_none() {
            if !active {
                self.vad.remember(frame);
                return Ok(());
            }
            let prior = self.vad.preroll();
            let epoch = end.saturating_sub((frame.len() + prior.len()) as u64 / 16);
            events.emit(json!({"kind":"asrConnecting"}));
            let mut task = Task::open(&self.ep, &self.lang, epoch, self.nano, events)?;
            events.emit(json!({"kind":"asrConnected"}));
            task.pending = prior;
            self.task = Some(task);
        }
        let task = self.task.as_mut().unwrap();
        task.push(frame, active, events)?;
        if task.silence >= 160_000 {
            self.flush(events)?;
            events.emit(json!({"kind":"asrWaiting"}));
        }
        Ok(())
    }
    pub fn flush(&mut self, events: &Events) -> Result<(), String> {
        if let Some(task) = self.task.take() {
            task.finish(events)?
        }
        Ok(())
    }
}
