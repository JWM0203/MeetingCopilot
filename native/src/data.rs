use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::{
    env, fs,
    io::{self, Write},
    path::{Path, PathBuf},
    time::{SystemTime, UNIX_EPOCH},
};
use uuid::Uuid;

pub fn now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis() as u64
}
pub fn uid() -> String {
    Uuid::new_v4().to_string()
}
pub fn home() -> PathBuf {
    if let Some(dir) = env::var_os("MC_NATIVE_HOME") {
        return PathBuf::from(dir);
    }
    PathBuf::from(env::var_os("APPDATA").expect("Windows profile required"))
        .join("MeetingCopilotNative")
}
pub fn resources() -> PathBuf {
    let dir = env::current_exe().unwrap().parent().unwrap().to_owned();
    if cfg!(debug_assertions) && !dir.join("tools").is_dir() {
        return PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .parent()
            .unwrap()
            .to_owned();
    }
    dir
}
#[derive(Clone, Default, Deserialize, Serialize, PartialEq)]
#[serde(default)]
pub struct Endpoint {
    pub url: String,
    pub model: String,
    pub key: String,
    pub proxy: String,
}
impl Endpoint {
    pub fn at(url: &str, model: &str) -> Self {
        Self {
            url: url.into(),
            model: model.into(),
            ..Default::default()
        }
    }
    pub fn ready(&self) -> bool {
        ![&self.key, &self.url, &self.model]
            .iter()
            .any(|s| s.trim().is_empty())
    }
}
#[derive(Clone, Deserialize, Serialize, PartialEq)]
#[serde(default, rename_all = "camelCase")]
pub struct Config {
    pub text: Endpoint,
    pub vision: Endpoint,
    pub realtime: Endpoint,
    pub segment: Endpoint,
    pub vision_mode: bool,
    pub backend: String,
    pub local_model: String,
    pub language: String,
    pub mic: String,
    pub python: String,
    pub root: String,
    pub english: bool,
    pub brief: bool,
    pub light: bool,
    pub system_theme: bool,
    pub ui_en: bool,
    pub alpha: u8,
    pub scale: u8,
    pub frost: bool,
    pub stealth: bool,
    pub toggle: String,
    pub shot: String,
    pub launch: bool,
    pub hud: bool,
    pub continuous: bool,
    pub setup: bool,
}
impl Default for Config {
    fn default() -> Self {
        Self {
            text: Endpoint::at("https://api.deepseek.com/v1", "deepseek-flash"),
            vision: Endpoint::at("https://api.xiaomimimo.com/v1", "mimo-v2.5"),
            realtime: Endpoint::at(
                "wss://dashscope.aliyuncs.com/api-ws/v1/inference",
                "fun-asr-realtime",
            ),
            segment: Endpoint::at("https://api.xiaomimimo.com/v1", "mimo-v2.5-asr"),
            vision_mode: false,
            backend: "local-realtime".into(),
            local_model: "fun-asr-nano".into(),
            language: "auto".into(),
            mic: String::new(),
            python: String::new(),
            root: String::new(),
            english: false,
            brief: false,
            light: false,
            system_theme: false,
            ui_en: false,
            alpha: 55,
            scale: 100,
            frost: true,
            stealth: true,
            toggle: "Ctrl+B".into(),
            shot: "Ctrl+Shift+S".into(),
            launch: false,
            hud: false,
            continuous: false,
            setup: false,
        }
    }
}
#[derive(Default, Clone, Deserialize, Serialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Segment {
    pub id: u64,
    pub text: String,
    pub me: bool,
    pub start_ts: u64,
    pub end_ts: u64,
    pub translation: String,
    pub infer_ms: u64,
    pub e2e_ms: u64,
    #[serde(skip)]
    pub translating: bool,
}
#[derive(Default, Clone, Deserialize, Serialize)]
#[serde(default)]
pub struct Turn {
    pub id: String,
    pub label: String,
    pub kind: String,
    pub status: String,
    pub text: String,
    pub error: String,
    pub sources: Vec<String>,
}
#[derive(Default, Clone, Deserialize, Serialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Session {
    pub id: String,
    pub name: String,
    pub titled: bool,
    pub created_at: u64,
    pub segments: Vec<Segment>,
    pub turns: Vec<Turn>,
    pub resume_name: String,
    pub resume_text: String,
    pub jd_name: String,
    pub jd_text: String,
    pub memo: String,
    pub rag: bool,
    pub paths: Vec<String>,
}
impl Session {
    pub fn new(name: &str) -> Self {
        Self {
            id: uid(),
            name: name.into(),
            created_at: now(),
            ..Default::default()
        }
    }
    pub fn push(&mut self, mut s: Segment) -> u64 {
        s.text = s.text.trim().to_owned();
        if s.text.is_empty() {
            return self.segments.last().map_or(0, |line| line.id);
        }
        let utf16 = |t: &str| t.encode_utf16().count();
        if let Some(last) = self.segments.last_mut() {
            let gap = s.start_ts as i64 - last.end_ts as i64;
            let cjk = |c: char| matches!(c,'\u{3040}'..='\u{30ff}'|'\u{3400}'..='\u{9fff}'|'\u{f900}'..='\u{faff}');
            let space = if last.text.ends_with(cjk) || s.text.starts_with(cjk) {
                ""
            } else {
                " "
            };
            if s.me == last.me
                && last.translation.is_empty()
                && !last.translating
                && (-750..=2500).contains(&gap)
                && utf16(&last.text) + space.len() + utf16(&s.text) <= 600
            {
                last.text.push_str(space);
                last.text.push_str(&s.text);
                last.end_ts = s.end_ts;
                last.e2e_ms = s.e2e_ms;
                last.infer_ms = s.infer_ms;
                return last.id;
            }
        }
        s.id = self.segments.last().map_or(1, |l| l.id + 1);
        let id = s.id;
        self.segments.push(s);
        if self.segments.len() > 500 {
            self.segments.drain(..self.segments.len() - 500);
        }
        id
    }
    pub fn export(&self) -> String {
        let mut text = format!("{}\n\nTranscript\n----------\n", self.name);
        for line in &self.segments {
            text.push_str(&format!(
                "[{}] {}\n",
                if line.me { "Me" } else { "Them" },
                line.text
            ));
            if !line.translation.is_empty() {
                text.push_str(&line.translation);
                text.push('\n')
            }
        }
        text.push_str("\nAnswers\n-------\n");
        for t in &self.turns {
            text.push_str(&format!("\nQ: {}\nA: {}\n", t.label, t.text));
            if t.status != "done" {
                text.push_str(&format!("[{}]\n", t.status))
            }
        }
        text
    }
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Book {
    pub sessions: Vec<Session>,
    pub current_id: String,
}
impl Default for Book {
    fn default() -> Self {
        let s = Session::new("新会议");
        Self {
            current_id: s.id.clone(),
            sessions: vec![s],
        }
    }
}
impl Book {
    pub fn index(&self) -> usize {
        self.sessions
            .iter()
            .position(|s| s.id == self.current_id)
            .unwrap_or(0)
    }
    pub fn active(&self) -> &Session {
        &self.sessions[self.index()]
    }
    pub fn edit(&mut self) -> &mut Session {
        let i = self.index();
        &mut self.sessions[i]
    }
    pub fn add(&mut self, s: Session) {
        self.current_id = s.id.clone();
        self.sessions.insert(0, s)
    }
    pub fn parse(bytes: &[u8]) -> io::Result<Self> {
        let mut raw: Value = serde_json::from_slice(bytes)?;
        let mut sessions = Vec::new();
        for v in raw
            .get_mut("sessions")
            .and_then(Value::as_array_mut)
            .ok_or(io::ErrorKind::InvalidData)?
        {
            if !v.is_object() {
                return Err(io::ErrorKind::InvalidData.into());
            }
            if let Some(parts) = v.get_mut("segments").and_then(Value::as_array_mut) {
                for (i, p) in parts.iter_mut().enumerate() {
                    if !p.is_object() {
                        return Err(io::ErrorKind::InvalidData.into());
                    }
                    p["id"] = json!(i + 1);
                    if p["speaker"].is_string() {
                        p["me"] = json!(p["speaker"] == "me")
                    }
                }
            }
            if let Some(turns) = v.get_mut("turns").and_then(Value::as_array_mut) {
                for t in turns {
                    if !t.is_object() {
                        return Err(io::ErrorKind::InvalidData.into());
                    }
                    if let Some(refs) = t.get_mut("sources").and_then(Value::as_array_mut) {
                        for r in refs {
                            if r.is_object() {
                                *r = json!(r["relativePath"]
                                    .as_str()
                                    .or(r["name"].as_str())
                                    .unwrap_or(""))
                            }
                        }
                    }
                    if t["status"] == "streaming" {
                        t["status"] = json!("error");
                        t["error"] = json!("请求已中断")
                    }
                }
            }
            let mut s: Session = serde_json::from_value(v.clone())?;
            if s.resume_text.is_empty() {
                s.resume_text = v["kbText"].as_str().unwrap_or_default().into();
                s.resume_name = v["kbName"].as_str().unwrap_or_default().into()
            }
            if v["ragScope"].is_object() {
                s.rag = v["ragScope"]["enabled"] == true;
                s.paths = serde_json::from_value(v["ragScope"]["includePaths"].clone())
                    .unwrap_or_default()
            }
            if s.id.is_empty() || sessions.iter().any(|a: &Session| a.id == s.id) {
                s.id = uid()
            }
            sessions.push(s)
        }
        if sessions.is_empty() {
            return Ok(Self::default());
        }
        let current_id = raw["currentId"]
            .as_str()
            .filter(|id| sessions.iter().any(|s| s.id == *id))
            .unwrap_or(&sessions[0].id)
            .to_string();
        Ok(Self {
            sessions,
            current_id,
        })
    }
    pub fn load() -> io::Result<Self> {
        match fs::read(home().join("sessions.json")) {
            Ok(bytes) => Self::parse(&bytes),
            Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(Self::default()),
            Err(e) => Err(e),
        }
    }
    pub fn save(&self) -> io::Result<()> {
        atomic(&home().join("sessions.json"), &serde_json::to_vec(self)?)
    }
}
fn atomic(path: &Path, content: &[u8]) -> io::Result<()> {
    fs::create_dir_all(path.parent().unwrap())?;
    let tmp = path.with_extension("partial");
    let mut file = fs::File::create(&tmp)?;
    file.write_all(content)?;
    file.sync_all()?;
    drop(file);
    fs::rename(tmp, path)
}
impl Config {
    pub fn normalized(&self) -> Self {
        let mut cfg = self.clone();
        for e in [
            &mut cfg.text,
            &mut cfg.vision,
            &mut cfg.realtime,
            &mut cfg.segment,
        ] {
            e.key = e.key.trim().trim_matches(['"', '\'']).trim().to_owned();
            if let Some(k) = e.key.strip_prefix("Bearer ") {
                e.key = k.trim().to_owned()
            }
            e.url = e.url.trim().trim_end_matches('/').to_owned();
            e.model = e.model.trim().to_owned();
        }
        cfg
    }
    pub fn same_route(&self, other: &Self, mic: bool) -> bool {
        (!mic || self.mic == other.mic)
            && self.backend == other.backend
            && self.language == other.language
            && match self.backend.as_str() {
                "cloud" => self.segment == other.segment,
                "cloud-realtime" => self.realtime == other.realtime,
                "local" => self.python == other.python,
                _ => self.python == other.python && self.local_model == other.local_model,
            }
    }
    pub fn load() -> io::Result<Self> {
        match fs::read(home().join("settings.dpapi")) {
            Ok(cipher) => {
                let plain = crate::platform::crypt(&cipher, false)?;
                let mut c: Self = serde_json::from_slice(&plain)?;
                c.alpha = c.alpha.clamp(15, 100);
                c.scale = c.scale.clamp(80, 130);
                Ok(c)
            }
            Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(Self::default()),
            Err(e) => Err(e),
        }
    }
    pub fn save(&self) -> io::Result<()> {
        let encrypted = crate::platform::crypt(&serde_json::to_vec(self)?, true)?;
        atomic(&home().join("settings.dpapi"), &encrypted)
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn minimal_legacy_book() {
        let b=Book::parse(br#"{"sessions":[{"id":"old","name":"Untitled","turns":[{"text":"hi","status":"done"}]}],"currentId":null}"#).unwrap();
        assert_eq!(b.active().turns[0].text, "hi");
        assert!(b.active().segments.is_empty());
        assert!(Book::parse(br#"{"sessions":[{"segments":[42]}]}"#).is_err());
        assert!(Book::parse(br#"{"sessions":[false]}"#).is_err());
        assert!(Book::parse(b"123").is_err());
    }
    #[test]
    fn transfer() {
        let b=Book::parse(br#"{"sessions":[{"name":"A","id":"k","segments":[{"speaker":"me","text":"public"}],"turns":[{"status":"streaming","sources":[{"name":"name.md"}]}],"memo":"secret","kbText":"secret","ragScope":{"enabled":true,"includePaths":["a"]}}],"currentId":"k"}"#).unwrap();
        let s = b.active();
        assert!(s.segments[0].me);
        assert!(s.rag);
        assert_eq!(s.paths, vec!["a"]);
        assert_eq!(s.turns[0].sources, vec!["name.md"]);
        assert_eq!(s.turns[0].status, "error");
        assert_eq!(s.resume_text, "secret");
        assert!(!s.export().contains("secret"));
        assert!(Book::parse(b"bad").is_err())
    }
    #[test]
    fn sentences() {
        let mut s = Session::default();
        for (me, text) in [(false, "a"), (false, "b"), (true, "你"), (true, "好")] {
            s.push(Segment {
                text: text.into(),
                me,
                ..Default::default()
            });
        }
        assert_eq!(s.segments.len(), 2);
        assert_eq!(s.segments[0].text, "a b");
        assert_eq!(s.segments[1].text, "你好");
        s.segments[1].translating = true;
        s.push(Segment {
            me: true,
            text: "后续".into(),
            ..Default::default()
        });
        assert_eq!(s.segments.len(), 3)
    }
}
