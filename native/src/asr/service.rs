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
    if !matches!(
        (realtime, ep.protocol.as_str()),
        (_, "") | (true, "openai-realtime") | (false, "openai-audio")
    ) {
        return Err(help::CONFIG_ERROR.message());
    }
    let u = Url::parse(ep.url.trim()).map_err(|_| URL_ERROR)?;
    let loopback = matches!(u.host_str(), Some("127.0.0.1" | "[::1]" | "localhost"));
    let (secure, plain) = if realtime {
        ("wss", "ws")
    } else {
        ("https", "http")
    };
    if !(u.scheme() == secure || loopback && u.scheme() == plain)
        || u.host_str().is_none()
        || !u.username().is_empty()
        || u.password().is_some()
        || u.fragment().is_some()
    {
        return Err(URL_ERROR.into());
    }
    if ep.model.trim().is_empty()
        || ep.model.chars().any(char::is_control)
        || (!loopback && ep.key.trim().is_empty())
    {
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
        let multipart = self.endpoint.protocol == "openai-audio";
        let path = if multipart {
            "/audio/transcriptions"
        } else {
            "/chat/completions"
        };
        let mut url = Url::parse(self.endpoint.url.trim()).map_err(|_| URL_ERROR)?;
        let base = url.path().trim_end_matches('/');
        if !base.ends_with(path) {
            url.set_path(&format!("{base}{path}"));
        }
        let model = self.endpoint.model.trim();
        let language_field = match (url.host_str(), url.port(), model) {
            (Some("api.groq.com"), None, _) => Some("language"),
            (Some("api.openai.com"), None, "gpt-transcribe") => Some("languages[]"),
            (
                Some("api.openai.com"),
                None,
                "whisper-1" | "gpt-4o-transcribe" | "gpt-4o-mini-transcribe",
            ) => Some("language"),
            _ => None,
        };
        let mut request = self.client.post(url);
        let key = self.endpoint.key.trim();
        if !key.is_empty() {
            request = request.bearer_auth(key)
        }
        if multipart {
            let boundary = format!("meetingcopilot-{}", uid());
            let body = audio_form(
                &boundary,
                model,
                audio,
                language_field.zip(super::language(language)),
            );
            request = request
                .header(
                    "Content-Type",
                    format!("multipart/form-data; boundary={boundary}"),
                )
                .body(body);
        } else {
            let mut body = json!({
                "model":model,"stream":false,
                "messages":[{"role":"user","content":[{"type":"input_audio",
                    "input_audio":{"data":STANDARD.encode(audio),"format":"wav"}}]}]
            });
            // Preserve the historical MiMo audio protocol.
            if model == "mimo-v2.5-asr" {
                body["asr_options"] =
                    json!({"language":super::language(language).unwrap_or("auto")});
            }
            request = request.json(&body);
        }
        let response = request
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
        let transcript = if multipart {
            &reply["text"]
        } else {
            &reply["choices"][0]["message"]["content"]
        };
        transcript
            .as_str()
            .map(|s| s.trim().to_owned())
            .ok_or_else(|| "识别响应格式错误 · Invalid ASR response".into())
    }
}

// Required fields only, for portability across OpenAI, Groq, SiliconFlow
// and other audio-transcriptions servers. No filesystem upload or temp file.
fn audio_form(boundary: &str, model: &str, wav: &[u8], language: Option<(&str, &str)>) -> Vec<u8> {
    let mut out = format!(
        "--{boundary}\r\nContent-Disposition: form-data; name=\"model\"\r\n\r\n{model}\r\n"
    )
    .into_bytes();
    if let Some((field, lang)) = language {
        out.extend(format!("--{boundary}\r\nContent-Disposition: form-data; name=\"{field}\"\r\n\r\n{lang}\r\n").as_bytes());
    }
    out.extend(format!("--{boundary}\r\nContent-Disposition: form-data; name=\"file\"; filename=\"speech.wav\"\r\nContent-Type: audio/wav\r\n\r\n").as_bytes());
    out.extend(wav);
    out.extend(format!("\r\n--{boundary}--\r\n").as_bytes());
    out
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
    openai: bool,
    resample: Resample24,
    item: Option<String>,
    partial: String,
    early_final: Option<(String, String)>,
    committed: bool,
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
        let openai = ep.protocol == "openai-realtime";
        let request = if openai {
            let mut transcription = json!({"model":ep.model.trim()});
            if matches!(ep.model.trim(), "gpt-live-transcribe" | "gpt-transcribe") {
                if let Some(lang) = super::language(lang) {
                    transcription["languages"] = json!([lang]);
                }
            }
            json!({"type":"session.update","session":{"type":"transcription",
                "audio":{"input":{"format":{"type":"audio/pcm","rate":24000},
                "transcription":transcription,"turn_detection":null}}}})
        } else {
            json!({
                "header":{"action":"run-task","task_id":id,"streaming":"duplex"},
                "payload":{"task_group":"audio","task":"asr","function":"recognition",
                           "model":ep.model.trim(),"parameters":parameters,"input":{}}
            })
        };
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
            openai,
            resample: Resample24::default(),
            item: None,
            partial: String::new(),
            early_final: None,
            committed: false,
        };
        task.wait(
            if openai {
                "session.updated"
            } else {
                "task-started"
            },
            events,
        )?;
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
        let seconds = if matches!(event, "task-started" | "session.updated") {
            10
        } else if self.openai {
            20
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
        if self.openai {
            return self.read_openai(&reply, events);
        }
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
    fn read_openai(&mut self, reply: &Value, events: &Events) -> Result<Option<String>, String> {
        let event = reply["type"].as_str().unwrap_or_default();
        match event {
            "error" | "conversation.item.input_audio_transcription.failed" => {
                return Err(help::provider(&reply["error"])
                    .unwrap_or(help::PROVIDER_ERROR)
                    .message())
            }
            "input_audio_buffer.committed" if self.committed => {
                let item = reply["item_id"]
                    .as_str()
                    .filter(|s| !s.is_empty())
                    .ok_or(REQUEST_ERROR)?;
                self.item = Some(item.to_owned());
                if let Some((id, text)) = self.early_final.take() {
                    if id == item {
                        self.emit_openai(true, &text, events);
                        return Ok(Some("transcription-completed".into()));
                    }
                }
            }
            "conversation.item.input_audio_transcription.delta" => {
                let id = reply["item_id"]
                    .as_str()
                    .filter(|s| !s.is_empty())
                    .ok_or(REQUEST_ERROR)?;
                if self.item.as_deref().is_none_or(|seen| seen == id) {
                    if let Some(delta) = reply["delta"].as_str() {
                        self.partial.push_str(delta);
                        if self.partial.len() > 1 << 20 {
                            return Err(REQUEST_ERROR.into());
                        }
                        self.emit_openai(false, &self.partial, events);
                    }
                }
            }
            "conversation.item.input_audio_transcription.completed" if self.committed => {
                let id = reply["item_id"]
                    .as_str()
                    .filter(|s| !s.is_empty())
                    .ok_or(REQUEST_ERROR)?;
                let text = reply["transcript"].as_str().ok_or(REQUEST_ERROR)?;
                if self.item.as_deref() == Some(id) {
                    self.emit_openai(true, text, events);
                    return Ok(Some("transcription-completed".into()));
                } else if self.item.is_none() {
                    self.early_final = Some((id.to_owned(), text.to_owned()));
                }
            }
            _ => {}
        }
        Ok(Some(event.to_owned()))
    }

    fn emit_openai(&self, finalized: bool, text: &str, events: &Events) {
        let end = self.epoch.saturating_add(self.samples / 16);
        events.text(
            finalized,
            text,
            self.epoch,
            end,
            now().saturating_sub(end.max(self.opened)),
        );
    }

    fn send_audio24(&mut self, audio: &[f32], flush: bool) -> Result<(), String> {
        let values = self.resample.push(audio, flush);
        if !values.is_empty() {
            let message =
                json!({"type":"input_audio_buffer.append","audio":STANDARD.encode(pcm16(&values))});
            self.socket
                .send(Message::text(message.to_string()))
                .map_err(|_| WS_ERROR)?;
        }
        Ok(())
    }

    fn write_pending(&mut self) -> Result<(), String> {
        if self.pending.is_empty() {
            return Ok(());
        }
        if self.openai {
            let pending = std::mem::take(&mut self.pending);
            self.send_audio24(&pending, false)?;
            self.samples += pending.len() as u64;
        } else {
            self.socket
                .send(Message::binary(pcm16(&self.pending)))
                .map_err(|_| WS_ERROR)?;
            self.samples += self.pending.len() as u64;
            self.pending.clear();
        }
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
        if self.openai {
            self.send_audio24(&[], true)?;
            // The protocol requires a nonempty, >=100ms buffered turn.
            if self.samples < 1600 {
                let _ = self.socket.close(None);
                return Ok(());
            }
            self.committed = true;
            self.socket
                .send(Message::text(
                    json!({"type":"input_audio_buffer.commit"}).to_string(),
                ))
                .map_err(|_| WS_ERROR)?;
            self.wait("transcription-completed", events)?;
            let _ = self.socket.close(None);
            return Ok(());
        }
        let finish = json!({"header":{"action":"finish-task","task_id":self.id,"streaming":"duplex"},"payload":{"input":{}}});
        self.socket
            .send(Message::text(finish.to_string()))
            .map_err(|_| WS_ERROR)?;
        self.wait("task-finished", events)?;
        let _ = self.socket.close(None);
        Ok(())
    }
}

// 16 kHz to 24 kHz, continuous 3:2 linear interpolation. Time is measured
// in 48 kHz ticks so chunks and odd sample counts cannot accumulate drift.
#[derive(Default)]
struct Resample24 {
    prev: Option<f32>,
    next: u8,
}
impl Resample24 {
    fn push(&mut self, audio: &[f32], flush: bool) -> Vec<f32> {
        let mut out = Vec::with_capacity(audio.len() * 3 / 2 + 3);
        for &v in audio {
            if let Some(a) = self.prev {
                while self.next <= 3 {
                    out.push(a + (v - a) * (f32::from(self.next) / 3.));
                    self.next += 2;
                }
                self.next -= 3;
            } else {
                out.push(v);
                self.next = 2;
            }
            self.prev = Some(v);
        }
        if flush {
            if let Some(v) = self.prev.take() {
                while self.next < 3 {
                    out.push(v);
                    self.next += 2;
                }
            }
            self.next = 0;
        }
        out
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
        // Handshake verifies model and credentials. Use Test speech for content.
        if task.openai {
            let _ = task.socket.close(None);
            return Ok(());
        }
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
        if task.silence >= 160_000
            || (task.openai && (task.silence >= 8000 || task.samples >= 480_000))
        {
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

#[cfg(test)]
mod tests {
    use super::*;
    use std::{
        io::{BufRead, BufReader, Write},
        net::TcpListener,
        sync::mpsc,
        thread,
    };

    fn listener() -> (TcpListener, String) {
        let socket = TcpListener::bind("127.0.0.1:0").unwrap();
        let address = socket.local_addr().unwrap().to_string();
        (socket, address)
    }
    fn accept(listener: TcpListener) -> TcpStream {
        listener.set_nonblocking(true).unwrap();
        let deadline = Instant::now() + Duration::from_secs(5);
        let sock = loop {
            match listener.accept() {
                Ok((socket, _)) => break socket,
                Err(e) if e.kind() == ErrorKind::WouldBlock && Instant::now() < deadline => {
                    thread::sleep(Duration::from_millis(10))
                }
                Err(e) => panic!("Mock accept: {e}"),
            }
        };
        sock.set_nonblocking(false).unwrap();
        sock.set_read_timeout(Some(Duration::from_secs(5))).unwrap();
        sock.set_write_timeout(Some(Duration::from_secs(5)))
            .unwrap();
        sock
    }

    #[test]
    fn standard_audio_multipart_wire_contract() {
        let (listener, addr) = listener();
        let worker = thread::spawn(move || {
            let mut r = BufReader::new(accept(listener));
            let mut head = String::new();
            loop {
                let mut line = String::new();
                assert_ne!(r.read_line(&mut line).unwrap(), 0);
                if line == "\r\n" {
                    break;
                }
                head.push_str(&line);
            }
            let headers = head.to_ascii_lowercase();
            assert!(headers.contains("post /v1/audio/transcriptions http/1.1"));
            assert!(headers.contains("authorization: bearer fake-key"));
            let boundary = head
                .lines()
                .find_map(|s| s.split_once("boundary=").map(|(_, b)| b))
                .unwrap();
            assert!(headers.contains("multipart/form-data"));
            let len = headers
                .lines()
                .find_map(|l| l.strip_prefix("content-length: "))
                .unwrap()
                .parse::<usize>()
                .unwrap();
            let mut bytes = vec![0; len];
            r.read_exact(&mut bytes).unwrap();
            assert!(bytes.windows(4).any(|x| x == b"RIFF"));
            assert!(bytes.windows(10).any(|x| x == b"speech.wav"));
            assert!(bytes.windows(10).any(|x| x == b"model-test"));
            assert!(bytes.ends_with(format!("--{boundary}--\r\n").as_bytes()));
            let reply = r#"{"text":"验证成功"}"#;
            write!(r.get_mut(), "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}", reply.len(), reply).unwrap();
        });
        let mut ep = Endpoint::at(
            &format!("http://{addr}/v1/audio/transcriptions"),
            "model-test",
        );
        ep.protocol = "openai-audio".into();
        ep.key = "fake-key".into();
        assert_eq!(
            Cloud::new(ep)
                .unwrap()
                .transcribe(&[0.1; 320], "auto")
                .unwrap(),
            "验证成功"
        );
        worker.join().unwrap();
    }

    #[test]
    fn realtime_openai_protocol_deltas_and_verified_final() {
        let (listener, addr) = listener();
        let worker = thread::spawn(move || {
            let mut ws = tungstenite::accept(accept(listener)).unwrap();
            let update: Value =
                serde_json::from_str(ws.read().unwrap().to_text().unwrap()).unwrap();
            assert_eq!(update["type"], "session.update");
            assert_eq!(update["session"]["audio"]["input"]["format"]["rate"], 24000);
            assert_eq!(
                update["session"]["audio"]["input"]["transcription"]["model"],
                "gpt-live-transcribe"
            );
            assert_eq!(
                update["session"]["audio"]["input"]["transcription"]["languages"],
                json!(["zh"])
            );
            assert!(update["session"]["audio"]["input"]["turn_detection"].is_null());
            let send = |ws: &mut WebSocket<TcpStream>, val: Value| {
                ws.send(Message::text(val.to_string())).unwrap()
            };
            send(&mut ws, json!({"type":"session.updated"}));
            let mut total = 0;
            loop {
                let msg = ws.read().unwrap();
                let v: Value = serde_json::from_str(msg.to_text().unwrap()).unwrap();
                if v["type"] == "input_audio_buffer.commit" {
                    break;
                }
                assert_eq!(v["type"], "input_audio_buffer.append");
                total += STANDARD.decode(v["audio"].as_str().unwrap()).unwrap().len();
                if total == 4798 {
                    send(
                        &mut ws,
                        json!({"type":"conversation.item.input_audio_transcription.delta","item_id":"one","delta":"暂"}),
                    );
                    send(
                        &mut ws,
                        json!({"type":"conversation.item.input_audio_transcription.delta","item_id":"one","delta":"定"}),
                    );
                }
            }
            assert_eq!(total, 9600);
            send(
                &mut ws,
                json!({"type":"input_audio_buffer.committed","item_id":"one"}),
            );
            send(
                &mut ws,
                json!({"type":"conversation.item.input_audio_transcription.completed","item_id":"other","transcript":"not ours"}),
            );
            send(
                &mut ws,
                json!({"type":"conversation.item.input_audio_transcription.completed","item_id":"one","transcript":"最终结果"}),
            );
        });
        let mut ep = Endpoint::at(
            &format!("ws://{addr}/v1/realtime?intent=transcription"),
            "gpt-live-transcribe",
        );
        ep.protocol = "openai-realtime".into();
        ep.key = "fake-key".into();
        let (send, recv) = mpsc::channel();
        let events = Events { me: false, send };
        let mut task = Task::open(&ep, "zh", now(), false, &events).unwrap();
        task.push(&[0.3; 1600], true, &events).unwrap();
        task.push(&[0.3; 1600], true, &events).unwrap();
        task.finish(&events).unwrap();
        worker.join().unwrap();
        let got: Vec<Value> = recv.try_iter().collect();
        assert!(got
            .iter()
            .any(|v| v["kind"] == "partial" && v["text"] == "暂定"));
        let final_texts: Vec<_> = got
            .iter()
            .filter(|v| v["kind"] == "segment")
            .map(|v| v["text"].as_str().unwrap())
            .collect();
        assert_eq!(final_texts, ["最终结果"]);
    }

    #[test]
    fn resample_24khz_retains_odd_chunk_phase() {
        let mut resample = Resample24::default();
        let mut out = resample.push(&[0.1; 1599], false);
        out.extend(resample.push(&[0.1; 14401], false));
        out.extend(resample.push(&[], true));
        assert_eq!(out.len(), 24000);
        assert!(out.iter().all(|x| (*x - 0.1).abs() < 0.00001));
        assert!(resample.prev.is_none());
        let mut resample = Resample24::default();
        let values = resample.push(&[0., 3., 6.], true);
        assert_eq!(values, [0., 2., 4., 6., 6.]);
    }

    #[test]
    fn protocols_do_not_cross() {
        let mut ep = Endpoint::at("https://example.invalid/v1", "sample");
        ep.key = "dummy".into();
        ep.protocol = "openai-realtime".into();
        assert!(validate(&ep, false).is_err());
        ep.url = "wss://example.invalid/v1".into();
        ep.protocol = "openai-audio".into();
        assert!(validate(&ep, true).is_err());
    }
}
