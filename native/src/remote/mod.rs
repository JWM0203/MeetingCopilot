//! Remote Control. Only Desk can grant capabilities, access a provider or edit a meeting.
mod lan;
pub(crate) use lan::Lan;
mod net;
mod panel;
mod relay;
mod seal;
use crate::{
    asr,
    desk::{Desk, Input},
    now, Session,
};
use eframe::egui;
use net::{Command, Event, Hello, Peer, Server};
pub(crate) use relay::WideArea;
use serde_json::{json, Value};
use std::{
    collections::HashSet,
    sync::mpsc,
    time::{Duration, Instant},
};
use uuid::Uuid;

const PAIR_SECS: u64 = 60;
const RESUME_SECS: u64 = 90;
const LINES: usize = 60;
pub struct Remote {
    server: Server,
    sid: String,
    invite: Option<Uuid>,
    qr: Option<egui::TextureHandle>,
    copied_at: Option<Instant>,
    deadline: Instant,
    peer: Option<Peer>,
    resume: Option<Uuid>,
    code: String,
    approved: bool,
    allow_mic: bool,
    allow_ask: bool,
    requests: HashSet<Uuid>,
    requested: Option<String>,
    pub mic: Option<asr::BrowserMic>,
    last_ask: Option<Instant>,
    last_start: Option<Instant>,
    problem: &'static str,
    previous: Value,
    version: u64,
    last_push: Instant,
}

impl Remote {
    fn new(ctx: &egui::Context, sid: String) -> Result<Self, ()> {
        Ok(Self::with_server(Server::start(ctx)?, sid))
    }
    fn with_server(server: Server, sid: String) -> Self {
        let wait = if server.is_relay() { 300 } else { PAIR_SECS };
        Self {
            server,
            sid,
            invite: Some(Uuid::new_v4()),
            qr: None,
            copied_at: None,
            deadline: Instant::now() + Duration::from_secs(wait),
            peer: None,
            resume: None,
            code: String::new(),
            approved: false,
            allow_mic: false,
            allow_ask: false,
            requests: HashSet::new(),
            requested: None,
            mic: None,
            last_ask: None,
            last_start: None,
            problem: "",
            previous: Value::Null,
            version: 0,
            last_push: Instant::now(),
        }
    }
    fn join(&mut self, peer: Peer, hello: Hello, desk: &mut Desk) {
        if hello.resume.get_version_num() != 4 {
            return;
        }
        if let Some(key) = hello.invite {
            if self.invite != Some(key) || self.approved || Instant::now() >= self.deadline {
                return;
            }
            self.invite = None;
            self.qr = None;
            self.code = format!("{:06}", Uuid::new_v4().as_u128() % 1_000_000);
            self.resume = Some(hello.resume);
            self.deadline = Instant::now() + Duration::from_secs(PAIR_SECS);
        } else {
            let valid = match (self.resume, &peer.binding) {
                (Some(original), Some(binding)) => {
                    seal::resume_matches(binding, original, hello.resume)
                }
                (Some(original), None) => original == hello.resume,
                _ => false,
            };
            if !valid || (self.peer.is_none() && Instant::now() >= self.deadline) {
                return;
            }
            // The browser may notice network loss before our socket times out.
            if self.mic.is_some() {
                self.stop(desk, "interrupted")
            }
        }
        if let Some(code) = &peer.code {
            self.code.clone_from(code);
        }
        self.peer = Some(peer);
        self.previous = Value::Null;
    }
    fn stop(&mut self, desk: &mut Desk, reason: &'static str) {
        self.mic.take();
        if desk.inputs[1].browser && desk.inputs[1].active() {
            desk.capture(1)
        }
        self.problem = reason;
        self.previous = Value::Null;
    }
    fn start(&mut self, desk: &mut Desk, stream: u32) {
        if !self.allow_mic || stream == 0 || self.mic.is_some() {
            return;
        }
        if desk
            .inputs
            .iter()
            .any(|i| i.active() || i.stopping || i.switch_mic)
            || self
                .last_start
                .is_some_and(|t| t.elapsed() < Duration::from_millis(750))
        {
            self.problem = "busy";
            self.previous = Value::Null;
            return;
        }
        self.last_start = Some(Instant::now());
        let (tx, rx) = mpsc::channel();
        let Ok((mic, cap)) = asr::BrowserMic::open(&desk.cfg, stream, tx) else {
            self.problem = "asr";
            self.previous = Value::Null;
            return;
        };
        desk.previews = Default::default();
        let seq = desk.inputs[1].seq + 1;
        desk.inputs[1] = Input {
            seq,
            browser: true,
            origin: self.sid.clone(),
            stream: Some(cap),
            local_tail: desk.cfg.backend.starts_with("local"),
            stamp: now(),
            ..Default::default()
        };
        desk.begin = now();
        desk.forward_audio(rx, seq, 1);
        self.mic = Some(mic);
        self.problem = "";
        self.previous = Value::Null;
    }

    fn command(&mut self, desk: &mut Desk, cmd: Command) -> bool {
        if matches!(cmd, Command::Leave) {
            return false;
        }
        if !self.approved {
            return true;
        }
        match cmd {
            Command::Ask { segment, request } if self.allow_ask => {
                if self.requests.contains(&request) {
                    return true;
                }
                if self.requests.len() >= 512
                    || self
                        .last_ask
                        .is_some_and(|t| t.elapsed() < Duration::from_secs(1))
                    || !desk.active.is_empty()
                {
                    self.problem = "answerBusy";
                    self.previous = Value::Null;
                    return true;
                }
                let Some(line) = desk
                    .book
                    .active()
                    .segments
                    .iter()
                    .rev()
                    .take(LINES)
                    .find(|l| l.id == segment)
                else {
                    self.problem = "stale";
                    self.previous = Value::Null;
                    return true;
                };
                let q = line.text.clone();
                if q.trim().is_empty()
                    || !(if desk.cfg.vision_mode {
                        &desk.cfg.vision
                    } else {
                        &desk.cfg.text
                    })
                    .ready()
                {
                    self.problem = "model";
                    self.previous = Value::Null;
                    return true;
                }
                self.last_ask = Some(Instant::now());
                self.requests.insert(request);
                self.problem = "";
                desk.chosen = Some(segment);
                desk.ask("segment", q);
                self.requested = desk.book.active().turns.last().map(|t| t.id.clone());
            }
            Command::Cancel { turn } if self.allow_ask => {
                let id = turn.to_string();
                if self.requested.as_ref() == Some(&id) && desk.active.contains_key(&id) {
                    desk.cancel(&id)
                }
            }
            Command::Start { stream } => self.start(desk, stream),
            Command::Stop { stream } if self.mic.as_ref().is_some_and(|m| m.id() == stream) => {
                self.stop(desk, "")
            }
            _ => {}
        }
        true
    }
    fn contents(&self, desk: &Desk) -> Value {
        // Whitelist only visible meeting fields. Never send the Session, Turn, model URL,
        // filenames, prompts, errors, documents, provider diagnostics or Config.
        let session = desk.book.active();
        let lines = public_lines(session, desk.double);
        let turn = session.turns.iter().rev()
            .find(|t| matches!(t.kind.as_str(), "segment" | "continuous" | "free"))
            .map(|t| {
                let (lead, rest) = crate::render::split_answer(t.displayed_text());
                let brief = desk.cfg.brief;
                let cancel = self.allow_ask && self.requested.as_ref() == Some(&t.id)
                    && t.status == "streaming";
                json!({
                    "id": t.id, "q": clip(&t.label, 1200),
                    "body": clip(if brief {lead} else {t.displayed_text()}, 16000),
                    "lead": clip(lead, 16000), "rest": if brief {String::new()} else {clip(rest, 16000)},
                    "state": t.status, "cancel": cancel
                })
            });
        let input = &desk.inputs[1];
        let busy = desk.inputs.iter().any(|i| i.active() || i.stopping);
        let partial = desk
            .inputs
            .iter()
            .filter(|a| a.active() && !a.partial.is_empty())
            .map(|a| clip(&a.partial, 512))
            .collect::<Vec<_>>();
        let provider = match desk.cfg.backend.as_str() {
            "cloud-realtime" if desk.cfg.realtime.url.contains(".aliyuncs.com/") => "bailian",
            "cloud-realtime" | "cloud" => "cloud",
            _ => "local",
        };
        json!({"type":"state","sid":self.sid,"lines":lines,"turn":turn,"partial":partial,
        "mic":self.allow_mic,"ask":self.allow_ask,"translations":desk.double,
        "stream":self.mic.as_ref().map(|m|m.id()),"receiving":input.browser&&input.started&&input.frames>0,
        "silent":input.browser && input.started && input.signal=="silent",
        "level":if input.browser{(input.level*700.).clamp(0.,100.) as u8}else{0},
        "busy":busy,"problem":self.problem,"provider":provider})
    }
    fn send(&mut self, desk: &Desk) {
        let Some(peer) = self.peer.as_ref() else {
            return;
        };
        if self.previous != Value::Null && self.last_push.elapsed() < Duration::from_millis(65) {
            return;
        }
        self.last_push = Instant::now();
        let current = if self.approved {
            self.contents(desk)
        } else {
            if peer.binding.is_some() {
                json!({"type":"pending"})
            } else {
                json!({"type":"pending","code":self.code})
            }
        };
        if current == self.previous {
            return;
        }
        self.previous = current;
        self.version += 1;
        // A watch channel coalesces stalled readers to the newest bounded snapshot.
        let mut payload = self.previous.clone();
        payload["seq"] = json!(self.version);
        if let (Some(binding), Some(original)) = (&peer.binding, self.resume) {
            payload["proof"] = json!(seal::server_proof(binding, original));
        }
        peer.out.send_replace(Some(payload.to_string().into()));
    }
    fn tick(&mut self, desk: &mut Desk) -> bool {
        if desk.quitting || desk.book.current_id != self.sid || !self.server.alive() {
            return false;
        }
        // A tab can close immediately after sending Leave. Its receiver can
        // disappear before this UI tick drains the command queue. Only accept
        // that final Leave, never new work from an already detached peer.
        let mut disconnected = None;
        if self.peer.as_ref().is_some_and(|p| p.out.is_closed()) {
            disconnected = self.peer.take().map(|peer| peer.id);
            if self.approved {
                self.deadline = Instant::now() + Duration::from_secs(RESUME_SECS)
            }
            if self.mic.is_some() {
                self.stop(desk, "interrupted")
            }
        }
        if (!self.approved || self.peer.is_none()) && Instant::now() >= self.deadline {
            return false;
        }
        if self.mic.is_some() && !desk.inputs[1].browser {
            self.stop(desk, "asr")
        }
        for _ in 0..48 {
            let event = match self.server.rx.try_recv() {
                Ok(e) => e,
                Err(mpsc::TryRecvError::Empty) => break,
                Err(_) => return false,
            };
            let current = self.peer.as_ref().map(|p| p.id);
            match event {
                Event::Connect(peer, hello) => self.join(peer, hello, desk),
                Event::Control(id, Command::Leave)
                    if Some(id) == disconnected && current.is_none() =>
                {
                    return false
                }
                Event::Control(id, cmd) if Some(id) == current => {
                    let keep = self.command(desk, cmd);
                    if !keep {
                        return false;
                    }
                }
                Event::Pcm(id, data, at)
                    if Some(id) == current && self.approved && self.allow_mic =>
                {
                    if let Some(mic) = &mut self.mic {
                        if at.elapsed() > Duration::from_millis(700) || mic.push(&data).is_err() {
                            self.stop(desk, "gap")
                        }
                    }
                }
                _ => {}
            }
        }
        if self.mic.as_ref().is_some_and(|m| m.expired()) {
            self.stop(desk, "interrupted")
        }
        self.send(desk);
        true
    }
}
impl Drop for Remote {
    fn drop(&mut self) {
        if let Some(peer) = &self.peer {
            peer.out.send_replace(Some(r#"{"type":"revoked"}"#.into()));
        }
    }
}

fn clip(s: &str, limit: usize) -> String {
    s.chars().take(limit).collect()
}
fn public_lines(session: &Session, bilingual: bool) -> Vec<Value> {
    let n = session.segments.len();
    session.segments[n.saturating_sub(LINES)..]
        .iter()
        .map(|l| {
            let translation = if bilingual {
                l.translated().unwrap_or_default()
            } else {
                ""
            };
            json!({"id":l.id,"text":clip(&l.text,1200),"me":l.me,"ts":l.start_ts,
            "translation":clip(translation,1500),"translating":bilingual&&l.translating})
        })
        .collect()
}
impl Desk {
    pub(crate) fn poll_remote(&mut self) {
        if let Some(attempt) = &mut self.wan.starting {
            if self.quitting || self.book.current_id != attempt.sid {
                self.wan.starting = None;
            } else if let Some(result) = attempt.result() {
                let sid = attempt.sid.clone();
                self.wan.starting = None;
                match result {
                    Ok(server) => self.remote = Some(Remote::with_server(server, sid)),
                    Err(()) => self.wan.failed = true,
                }
            }
        }
        if self
            .lan
            .trial
            .as_ref()
            .is_some_and(|t| t.expires <= Instant::now())
        {
            if self.lan.open {
                self.close_remote();
            }
            self.lan.trial = None;
        }
        if let Some(mut r) = self.remote.take() {
            if r.tick(self) {
                self.remote = Some(r)
            } else {
                r.stop(self, "")
            }
        }
    }
    pub(crate) fn close_remote(&mut self) {
        self.wan.starting = None;
        if let Some(mut r) = self.remote.take() {
            r.stop(self, "")
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn recent_text_only_and_translation_requires_consent() {
        let mut session = Session::new("private meeting title");
        for i in 0..LINES + 2 {
            session.push(crate::Segment {
                text: format!("line {i}"),
                translation: "译文".into(),
                lang: "private metadata".into(),
                ..Default::default()
            });
        }
        let hidden = public_lines(&session, false);
        assert_eq!(hidden.len(), LINES);
        assert_eq!(hidden[0]["text"], "line 2");
        let json = serde_json::to_string(&hidden).unwrap();
        assert!(!json.contains("private") && !json.contains("译文"));
        assert_eq!(public_lines(&session, true)[0]["translation"], "译文");
    }

    #[test]
    fn browser_cannot_submit_prompts_keys_or_provider_settings() {
        for raw in [
            r#"{"type":"ask","segment":1,"request":"04d44147-0d11-4c90-8e8c-05c5ac8215c2","text":"extra"}"#,
            r#"{"type":"start","stream":4,"url":"https://example.invalid"}"#,
            r#"{"type":"settings","key":"test"}"#,
        ] {
            assert!(serde_json::from_str::<Command>(raw).is_err());
        }
    }
}
