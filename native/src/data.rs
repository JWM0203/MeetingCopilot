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
    env::var_os("MC_NATIVE_HOME")
        .map(PathBuf::from)
        .unwrap_or_else(|| profile_base().join("MeetingCopilotNative"))
}
fn profile_base() -> PathBuf {
    #[cfg(windows)]
    let base = PathBuf::from(env::var_os("APPDATA").expect("Windows profile required"));
    #[cfg(target_os = "macos")]
    let base = PathBuf::from(env::var_os("HOME").expect("macOS home required"))
        .join("Library/Application Support");
    base
}
/// A custom or disposable Native profile must not discover a real user profile.
pub fn electron_home() -> Option<PathBuf> {
    env::var_os("MC_NATIVE_HOME")
        .is_none()
        .then(|| profile_base().join("MeetingCopilot"))
}
#[cfg(windows)]
const SETTINGS_FILE: &str = "settings.dpapi";
#[cfg(target_os = "macos")]
const SETTINGS_FILE: &str = "settings.sealed";

pub fn resources() -> PathBuf {
    let dir = env::current_exe().unwrap().parent().unwrap().to_owned();
    #[cfg(target_os = "macos")]
    if dir.ends_with("Contents/MacOS") {
        return dir.parent().unwrap().join("Resources");
    }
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
#[derive(Clone, Copy, Deserialize, Serialize, PartialEq)]
pub struct Verdict {
    pub at: u64,
    pub ok: bool,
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
    /// Playback endpoint for system transcription and the microphone's local
    /// echo reference. Empty means Windows' default output at stream open.
    pub output: String,
    #[serde(default)]
    pub input_mode: String,
    pub python: String,
    pub root: String,
    pub library_enabled: bool,
    pub background_name: String,
    pub background_text: String,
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
    pub check_updates: bool,
    pub hud: bool,
    // Never resume automatic paid requests after a fresh launch.
    #[serde(skip)]
    pub continuous: bool,
    pub setup: bool,
    pub tray_notice_shown: bool,
    pub upgrade_notice_shown: bool,
    pub pre_wizard: bool,
    pub setup_step: usize,
    pub plan: String,
    pub verdicts: [Option<Verdict>; 6],
}
impl Default for Config {
    fn default() -> Self {
        Self {
            text: Endpoint::at("https://api.deepseek.com/v1", "deepseek-flash"),
            vision: Endpoint::at("https://api.xiaomimimo.com/v1", "mimo-v2.6-flash"),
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
            output: String::new(),
            input_mode: String::new(),
            python: String::new(),
            root: String::new(),
            library_enabled: false,
            background_name: String::new(),
            background_text: String::new(),
            english: false,
            brief: false,
            light: false,
            system_theme: false,
            ui_en: false,
            alpha: 55,
            scale: 100,
            frost: true,
            stealth: cfg!(windows),
            toggle: if cfg!(target_os = "macos") {
                "Ctrl+Alt+B"
            } else {
                "Ctrl+B"
            }
            .into(),
            shot: if cfg!(target_os = "macos") {
                "Ctrl+Alt+S"
            } else {
                "Ctrl+Shift+S"
            }
            .into(),
            launch: false,
            check_updates: false,
            hud: true,
            continuous: false,
            setup: false,
            tray_notice_shown: false,
            upgrade_notice_shown: false,
            pre_wizard: false,
            setup_step: 0,
            plan: String::new(),
            verdicts: [None; 6],
        }
    }
}
#[derive(Default, Clone, Deserialize, Serialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Segment {
    pub id: u64,
    pub text: String,
    pub lang: String,
    pub me: bool,
    pub start_ts: u64,
    pub end_ts: u64,
    pub translation: String,
    pub infer_ms: u64,
    pub e2e_ms: u64,
    #[serde(skip)]
    pub translating: bool,
}

/// Old profiles may have a verbatim copy as the translation. Keep the
/// stored source untouched and treat punctuation-only changes as echoes.
pub fn repeats_source(source: &str, candidate: &str) -> bool {
    fn letters(s: &str) -> impl Iterator<Item = char> + '_ {
        s.chars()
            .filter(|ch| ch.is_alphanumeric())
            .map(|ch| ch.to_ascii_lowercase())
    }
    letters(source).eq(letters(candidate))
}
impl Segment {
    pub fn translated(&self) -> Option<&str> {
        let text = self.translation.trim();
        (!text.is_empty() && !repeats_source(&self.text, text)).then_some(text)
    }
}
#[derive(Default, Clone, Deserialize, Serialize)]
#[serde(default, rename_all = "camelCase")]
pub struct SourceRef {
    #[serde(rename = "relativePath", alias = "path")]
    pub path: String,
    pub name: String,
    pub document_id: String,
    pub chunk_id: String,
    pub score: f64,
    pub excerpt: String,
}
pub fn source_paths(details: &[SourceRef]) -> Vec<String> {
    let mut paths = Vec::new();
    for item in details {
        if !paths.contains(&item.path) {
            paths.push(item.path.clone());
        }
    }
    paths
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
    #[serde(rename = "sourceDetails", skip_serializing_if = "Vec::is_empty")]
    pub source_details: Vec<SourceRef>,
    #[serde(rename = "replyTranslation", skip_serializing_if = "Option::is_none")]
    pub reply_translation: Option<ReplyTranslation>,
    #[serde(skip)]
    pub translating: bool,
}

#[derive(Clone, Deserialize, Serialize)]
pub struct ReplyTranslation {
    pub text: String,
    pub english: bool,
    pub visible: bool,
}

impl Turn {
    pub fn displayed_text(&self) -> &str {
        self.reply_translation
            .as_ref()
            .filter(|v| v.visible)
            .map_or(&self.text, |v| &v.text)
    }

    pub fn displayed_english(&self) -> bool {
        if let Some(v) = &self.reply_translation {
            return v.english == v.visible;
        }
        // Legacy replies don't record their language. Count words rather
        // than letters so an English product name cannot outweigh Chinese.
        let han = self
            .text
            .chars()
            .filter(|ch| matches!(ch, '\u{3400}'..='\u{9fff}' | '\u{f900}'..='\u{faff}'))
            .count();
        let words = self
            .text
            .split(|ch: char| !ch.is_ascii_alphabetic())
            .filter(|word| !word.is_empty())
            .count();
        words > han
    }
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
    /// Distinguish an empty restricted selection from explicit "all documents".
    pub selected_only: bool,
}
impl Session {
    pub fn display_name(&self, en: bool) -> &str {
        if !self.titled && matches!(self.name.as_str(), "新会议" | "New meeting") {
            if en {
                "New meeting"
            } else {
                "新会议"
            }
        } else {
            &self.name
        }
    }
    pub fn append_turn(&mut self, turn: Turn) {
        self.turns.push(turn);
        let excess = self.turns.len().saturating_sub(200);
        self.turns.drain(..excess);
    }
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
                if !s.lang.is_empty() {
                    last.lang = s.lang;
                }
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
            if let Some(translation) = line.translated() {
                text.push_str(translation);
                text.push('\n')
            }
        }
        text.push_str("\nAnswers\n-------\n");
        for t in &self.turns {
            text.push_str(&format!("\nQ: {}\nA: {}\n", t.label, t.displayed_text()));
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
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub electron_imported: bool,
}
impl Default for Book {
    fn default() -> Self {
        let s = Session::new("新会议");
        Self {
            current_id: s.id.clone(),
            sessions: vec![s],
            electron_imported: false,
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
                    // Legacy ASR timings were floating point and could include
                    // negative inferred latency from clocks with different epochs.
                    for key in ["startTs", "endTs", "inferMs", "e2eMs"] {
                        if let Some(value) = p.get_mut(key) {
                            if !value.is_u64() {
                                *value = json!(value.as_f64().unwrap_or(0.).round().max(0.) as u64);
                            }
                        }
                    }
                    if p["lang"].is_null() {
                        p["lang"] = json!("");
                    }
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
                    let mut details = Vec::new();
                    if let Some(refs) = t.get_mut("sources").and_then(Value::as_array_mut) {
                        for r in refs {
                            if r.is_object() {
                                let mut detail: SourceRef = serde_json::from_value(r.clone())?;
                                if detail.path.is_empty() {
                                    detail.path = detail.name.clone();
                                }
                                *r = json!(detail.path);
                                details.push(detail);
                            }
                        }
                    }
                    if !details.is_empty() {
                        t["sourceDetails"] = json!(details);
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
            if !s.resume_text.is_empty() && s.resume_name.is_empty() {
                s.resume_name = "Résumé".into();
            }
            if !s.jd_text.is_empty() && s.jd_name.is_empty() {
                s.jd_name = "JD".into();
            }
            if v["ragScope"].is_object() {
                s.rag = v["ragScope"]["enabled"] == true;
                if let Some(paths) = v["ragScope"].get("includePaths") {
                    s.paths = serde_json::from_value(paths.clone())?;
                }
            }
            s.selected_only |= !s.paths.is_empty();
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
            electron_imported: raw["electronImported"] == true,
        })
    }
    /// Give imported copies independent identifiers. Retain the user's selection
    /// but require a new opt-in before any excerpts can leave this profile.
    pub fn into_import(mut self) -> Self {
        for s in &mut self.sessions {
            if s.id == self.current_id {
                self.current_id = uid();
                s.id = self.current_id.clone();
            } else {
                s.id = uid();
            }
            s.rag = false;
            for t in &mut s.turns {
                t.id = uid();
            }
        }
        self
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
    #[cfg(not(target_os = "macos"))]
    let mut file = fs::File::create(&tmp)?;
    #[cfg(target_os = "macos")]
    let mut file = {
        use std::os::unix::fs::OpenOptionsExt;
        fs::OpenOptions::new()
            .create(true)
            .write(true)
            .truncate(true)
            .mode(0o600)
            .open(&tmp)?
    };
    file.write_all(content)?;
    file.sync_all()?;
    drop(file);
    fs::rename(tmp, path)
}
impl Config {
    pub fn test_slot(&self, role: usize) -> usize {
        match role {
            1 | 2 => role,
            _ => match self.backend.as_str() {
                "cloud" => 0,
                "cloud-realtime" => 3,
                "local" => 4,
                _ => 5,
            },
        }
    }
    pub fn same_test(&self, other: &Config, slot: usize) -> bool {
        match slot {
            1 => self.text == other.text,
            2 => self.vision == other.vision,
            _ if self.language != other.language => false,
            0 => self.segment == other.segment,
            3 => self.realtime == other.realtime,
            4 => self.python == other.python,
            5 => self.python == other.python && self.local_model == other.local_model,
            _ => false,
        }
    }
    pub fn invalidate_tests(&mut self, before: &Config) {
        for slot in 0..self.verdicts.len() {
            if !self.same_test(before, slot) {
                self.verdicts[slot] = None;
            }
        }
    }
    pub fn library_active(&self) -> bool {
        self.library_enabled && !self.root.trim().is_empty()
    }
    pub fn normalized(&self) -> Self {
        let mut cfg = self.clone();
        for e in [
            &mut cfg.text,
            &mut cfg.vision,
            &mut cfg.realtime,
            &mut cfg.segment,
        ] {
            e.key = sanitize_key(&e.key).to_owned();
            e.url = e.url.trim().trim_end_matches('/').to_owned();
            e.model = e.model.trim().to_owned();
        }
        cfg
    }
    pub fn same_route(&self, other: &Self, mic: bool) -> bool {
        (!mic || self.mic == other.mic) && self.output == other.output && self.same_asr_route(other)
    }
    pub fn same_asr_route(&self, other: &Self) -> bool {
        self.backend == other.backend
            && self.language == other.language
            && match self.backend.as_str() {
                "cloud" => self.segment == other.segment,
                "cloud-realtime" => self.realtime == other.realtime,
                "local" => self.python == other.python,
                _ => self.python == other.python && self.local_model == other.local_model,
            }
    }
    pub fn exists() -> io::Result<bool> {
        home().join(SETTINGS_FILE).try_exists()
    }
    pub fn load() -> io::Result<Self> {
        match fs::read(home().join(SETTINGS_FILE)) {
            Ok(cipher) => {
                let plain = crate::platform::crypt(&cipher, false)?;
                let raw: Value = serde_json::from_slice(&plain)?;
                let legacy = raw.get("libraryEnabled").is_none();
                let no_setup = raw.get("setup").is_none();
                let mut c: Self = serde_json::from_value(raw)?;
                if no_setup {
                    c.pre_wizard = true;
                }
                if legacy {
                    c.library_enabled = !c.root.is_empty();
                }
                c.alpha = c.alpha.clamp(15, 100);
                c.scale = c.scale.clamp(80, 130);
                Ok(c)
            }
            Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(Self {
                ui_en: crate::platform::prefer_english(),
                ..Default::default()
            }),
            Err(e) => Err(e),
        }
    }
    pub fn save(&self) -> io::Result<()> {
        let encrypted = crate::platform::crypt(&serde_json::to_vec(self)?, true)?;
        atomic(&home().join(SETTINGS_FILE), &encrypted)
    }
}

/// Remove only paired outer delimiters and authentication header prefixes.
pub fn sanitize_key(mut value: &str) -> &str {
    for _ in 0..8 {
        let prior = value;
        value = value.trim();
        for (start, end) in [
            ('"', '"'),
            ('\'', '\''),
            ('\x60', '\x60'),
            ('“', '”'),
            ('‘', '’'),
        ] {
            if let Some(inner) = value.strip_prefix(start).and_then(|v| v.strip_suffix(end)) {
                if !inner.is_empty() && !inner.contains(end) {
                    value = inner;
                }
                break;
            }
        }
        if value
            .get(..6)
            .is_some_and(|v| v.eq_ignore_ascii_case("bearer"))
            && value[6..].starts_with([' ', '\t'])
        {
            value = value[6..].trim_start_matches([' ', '\t']);
        }
        if prior == value {
            break;
        }
    }
    value
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn old_profiles_use_default_playback_and_keep_typed_routes_independent() {
        let old: Config = serde_json::from_value(json!({"mic":"USB mic"})).unwrap();
        assert!(old.output.is_empty() && old.input_mode.is_empty());
        let mut new = old.clone();
        new.input_mode = "both".into();
        assert!(old.same_route(&new, true) && old.same_route(&new, false));
        new.mic = "Headset".into();
        assert!(!old.same_route(&new, true));
        assert!(old.same_route(&new, false));
        new.mic = old.mic.clone();
        new.output = "HDMI".into();
        // Choosing a different render endpoint affects both the loopback and
        // the private mic reference, but does not switch the provider.
        assert!(!old.same_route(&new, false) && !old.same_route(&new, true));
        assert!(old.same_asr_route(&new));
        let saved = serde_json::to_value(new.normalized()).unwrap();
        assert_eq!(saved["output"], "HDMI");
        assert_eq!(saved["mic"], "USB mic");
        assert_eq!(saved["inputMode"], "both");
        new.backend = "cloud".into();
        assert!(!old.same_asr_route(&new));
    }

    #[test]
    fn pasted_key_hygiene_matches_the_legacy_slots() {
        assert_eq!(sanitize_key(" \n “  bEaReR\t'example' ” \r\n"), "example");
        assert_eq!(sanitize_key(r#""a"+"b""#), r#""a"+"b""#);
        assert_eq!(sanitize_key("'abc"), "'abc");
        assert_eq!(sanitize_key("bearer1"), "bearer1");
        assert_eq!(sanitize_key("中文"), "中文");
        let mut c = Config::default();
        for ep in [&mut c.text, &mut c.vision, &mut c.segment, &mut c.realtime] {
            ep.key = "Bearer\t\x60example\x60".into();
        }
        let c = c.normalized();
        for ep in [&c.text, &c.vision, &c.segment, &c.realtime] {
            assert_eq!(ep.key, "example");
        }
    }
    #[test]
    fn default_title_follows_ui_after_first_transcript_but_manual_titles_are_kept() {
        let mut s = Session::new("新会议");
        s.push(Segment {
            text: "Test".into(),
            ..Default::default()
        });
        assert_eq!(s.display_name(true), "New meeting");
        s.titled = true;
        assert_eq!(s.display_name(true), "新会议");
        assert_eq!(Session::new("New meeting").display_name(false), "新会议");
    }
    #[test]
    fn imported_sessions_preserve_order_details_and_selection_without_auto_sharing() {
        let file = json!({"currentId":"two","sessions":[{"id":"one","name":"first"},{"id":"two","name":"second","titled":true,
            "segments":[{"speaker":"me","lang":"en","text":"test","startTs":41.9,"endTs":90,"e2eMs":-3,"inferMs":7.5}],
            "turns":[{"id":"old","kind":"free","label":"q","status":"done","text":"ok","sources":[
                {"relativePath":"资料/note.md","name":"note.md","documentId":"abc","chunkId":"abc:0:1","score":0.02,"excerpt":"not exported"}
            ]}],"kbText":"private","ragScope":{"enabled":true,"includePaths":["资料/note.md"]}}]});
        let source = serde_json::to_vec(&file).unwrap();
        let copy = Book::parse(&source).unwrap().into_import();
        assert_eq!(copy.index(), 1);
        assert_eq!(copy.sessions[0].name, "first");
        let active = copy.active();
        assert_ne!(active.id, "two");
        assert_ne!(active.turns[0].id, "old");
        assert!(active.titled && !active.rag && active.selected_only);
        assert_eq!(active.paths, ["资料/note.md"]);
        assert_eq!(active.resume_text, "private");
        assert!(!active.resume_name.is_empty());
        assert_eq!(active.segments[0].lang, "en");
        assert_eq!(
            (
                active.segments[0].start_ts,
                active.segments[0].infer_ms,
                active.segments[0].e2e_ms
            ),
            (42, 8, 0)
        );
        let roundtrip = Book::parse(&serde_json::to_vec(&copy).unwrap()).unwrap();
        let detail = &roundtrip.active().turns[0].source_details[0];
        assert_eq!(detail.path, "资料/note.md");
        assert_eq!(detail.chunk_id, "abc:0:1");
        assert_eq!(detail.excerpt, "not exported");
        assert!(!active.export().contains("not exported"));
        assert!(!active.export().contains("private"));
        assert!(Book::parse(&source).unwrap().active().rag);
        assert!(Book::parse(
            br#"{"sessions":[{"ragScope":{"enabled":true,"includePaths":false}}]}"#
        )
        .is_err());
    }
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
