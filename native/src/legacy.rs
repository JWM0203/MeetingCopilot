//! Read-only bridge from Electron's same-user profile. No Chromium DB, browser
//! permissions, original files, or document indexes are modified.
use crate::data::{Book, Config, Endpoint, Session};
use serde_json::Value;
use std::{
    collections::HashSet,
    fs::{self, File},
    io::{self, Read},
    path::Path,
};

fn read_optional(path: &Path, max: u64) -> io::Result<Option<Vec<u8>>> {
    match fs::symlink_metadata(path) {
        Ok(meta) if !meta.is_file() || meta.len() > max => {
            return Err(io::ErrorKind::InvalidData.into())
        }
        Ok(_) => {}
        Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(None),
        Err(e) => return Err(e),
    }
    let mut bytes = Vec::new();
    File::open(path)?.take(max + 1).read_to_end(&mut bytes)?;
    if bytes.len() as u64 > max {
        return Err(io::ErrorKind::InvalidData.into());
    }
    Ok(Some(bytes))
}

fn fingerprint(session: &Session) -> io::Result<[u8; 32]> {
    // RAG is a separate Native opt-in, and manual imports assign fresh IDs.
    // Ignore these differences when identifying an already imported copy.
    let mut value = serde_json::to_value(session)?;
    if let Some(fields) = value.as_object_mut() {
        fields.remove("id");
        fields.remove("rag");
    }
    if let Some(turns) = value["turns"].as_array_mut() {
        for turn in turns {
            if let Some(fields) = turn.as_object_mut() {
                fields.remove("id");
            }
        }
    }
    let bytes = serde_json::to_vec(&value)?;
    let digest = ring::digest::digest(&ring::digest::SHA256, &bytes);
    let mut result = [0; 32];
    result.copy_from_slice(digest.as_ref());
    Ok(result)
}

pub fn merge_history(dir: &Path, native: &Book, fresh: bool) -> io::Result<Option<(Book, usize)>> {
    if native.electron_imported {
        return Ok(None);
    }
    let Some(bytes) = read_optional(&dir.join("sessions.json"), 128 * 1024 * 1024)? else {
        return Ok(None);
    };
    let raw: Value = serde_json::from_slice(&bytes)?;
    let sessions = raw["sessions"]
        .as_array()
        .ok_or(io::ErrorKind::InvalidData)?;
    if sessions.is_empty() {
        return Ok(None);
    }
    if !sessions
        .iter()
        .all(|s| s["id"].as_str().is_some_and(|id| !id.is_empty()) && s["turns"].is_array())
    {
        return Err(io::ErrorKind::InvalidData.into());
    }
    let old = Book::parse(&bytes)?.into_import();
    let known: HashSet<_> = native
        .sessions
        .iter()
        .map(fingerprint)
        .collect::<io::Result<_>>()?;
    let mut new = Vec::new();
    for session in old.sessions {
        if !known.contains(&fingerprint(&session)?) {
            new.push(session);
        }
    }
    let count = new.len();
    let current_id = if fresh && new.iter().any(|s| s.id == old.current_id) {
        old.current_id
    } else {
        native.current_id.clone()
    };
    if !fresh || new.is_empty() {
        new.extend(native.sessions.iter().cloned());
    }
    Ok(Some((
        Book {
            sessions: new,
            current_id,
            electron_imported: true,
        },
        count,
    )))
}

#[derive(Default, Copy, Clone)]
pub struct SettingsReview {
    pub keys_to_reenter: usize,
}
fn choice<'a>(value: &'a Value, allowed: &[&str]) -> Option<&'a str> {
    value.as_str().filter(|s| allowed.contains(s))
}
fn setting(value: &Value) -> Option<&str> {
    value
        .as_str()
        .map(str::trim)
        .filter(|s| !s.is_empty() && s.len() <= 4096 && !s.contains(char::is_control))
}

fn route(dst: &mut Endpoint, old: &Value, websocket: bool, review: &mut SettingsReview) -> bool {
    if !old.is_object() {
        return false;
    }
    let key = old["apiKeyEnc"].as_str().filter(|s| !s.is_empty());
    let Some(url) = setting(&old["baseUrl"]) else {
        review.keys_to_reenter += usize::from(key.is_some());
        return false;
    };
    let Some(model) = setting(&old["model"]) else {
        review.keys_to_reenter += usize::from(key.is_some());
        return false;
    };
    let Ok(parsed) = reqwest::Url::parse(url) else {
        review.keys_to_reenter += usize::from(key.is_some());
        return false;
    };
    let loopback = parsed.host_str().is_some_and(|host| {
        host == "localhost"
            || host
                .trim_matches(['[', ']'])
                .parse::<std::net::IpAddr>()
                .is_ok_and(|ip| ip.is_loopback())
    });
    let scheme = parsed.scheme();
    let secure = scheme == if websocket { "wss" } else { "https" };
    let valid = (secure || loopback && scheme == if websocket { "ws" } else { "http" })
        && parsed.host().is_some()
        && parsed.username().is_empty()
        && parsed.password().is_none()
        && parsed.query().is_none()
        && parsed.fragment().is_none();
    if !valid || setting(&old["proxyUrl"]).is_some() {
        review.keys_to_reenter += usize::from(key.is_some());
        return false;
    }
    let url = url.trim_end_matches('/');
    // An explicit settings import may prefill an unconfigured slot, but must
    // never redirect an existing Native credential to a different endpoint.
    if !dst.key.is_empty() {
        return dst.url.trim_end_matches('/') == url && dst.model == model;
    }
    dst.url = url.into();
    dst.model = model.into();
    // Electron safeStorage blobs are deliberately not imported. Native uses
    // its own protected profile; reuse only a matching credential already in it.
    review.keys_to_reenter += usize::from(key.is_some());
    true
}
fn map_settings(raw: &Value, mut cfg: Config) -> io::Result<(Config, SettingsReview)> {
    if !raw.is_object()
        || raw
            .get("version")
            .is_some_and(|v| !matches!(v.as_u64(), Some(1 | 2)))
        || !["llm", "asr", "ui"].iter().any(|k| raw[k].is_object())
    {
        return Err(io::ErrorKind::InvalidData.into());
    }
    let mut review = SettingsReview::default();
    let llm = &raw["llm"];
    route(&mut cfg.text, llm, false, &mut review);
    let vision = route(&mut cfg.vision, &raw["vision"], false, &mut review);
    if let Some(v) = llm["answerWithVision"].as_bool() {
        cfg.vision_mode = v && vision;
    }
    if let Some(lang) = choice(&llm["answerLang"], &["english", "chinese"]) {
        cfg.english = lang == "english";
    }
    let asr = &raw["asr"];
    let cloud = route(&mut cfg.segment, &asr["cloud"], false, &mut review);
    let realtime = route(&mut cfg.realtime, &asr["realtime"], true, &mut review);
    if let Some(backend) = choice(
        &asr["backend"],
        &["local", "local-realtime", "cloud", "cloud-realtime"],
    ) {
        if backend != "cloud" && backend != "cloud-realtime"
            || backend == "cloud" && cloud
            || backend == "cloud-realtime" && realtime
        {
            cfg.backend = backend.into();
        }
    }
    if let Some(lang) = choice(&asr["language"], &["auto", "chinese", "english"]) {
        cfg.language = match lang {
            "chinese" => "zh",
            "english" => "en",
            _ => "auto",
        }
        .into();
    }
    if let Some(model) = choice(
        &asr["localRealtime"]["model"],
        &[
            "fun-asr-nano",
            "paraformer-zh-streaming",
            "moss-transcribe-diarize",
        ],
    ) {
        cfg.local_model = model.into();
    }
    let ui = &raw["ui"];
    if let Some(lang) = choice(&ui["lang"], &["zh", "en"]) {
        cfg.ui_en = lang == "en";
    }
    if let Some(theme) = choice(&ui["theme"], &["light", "dark", "system"]) {
        cfg.light = theme == "light";
        cfg.system_theme = theme == "system";
    }
    if let Some(opacity) = ui["opacity"].as_f64() {
        cfg.alpha = if opacity == 0.94 {
            55
        } else {
            (opacity.clamp(0.15, 1.) * 100.).round() as u8
        };
    }
    if let Some(scale) = choice(&ui["fontScale"], &["small", "medium", "large"]) {
        cfg.scale = match scale {
            "small" => 90,
            "large" => 110,
            _ => 100,
        };
    }
    // Capture, screen protection, startup, folder permissions, hotkeys and
    // device IDs deliberately stay under the Native user's control.
    Ok((cfg, review))
}

pub fn read_settings(dir: &Path, native: Config) -> io::Result<Option<(Config, SettingsReview)>> {
    let Some(bytes) = read_optional(&dir.join("settings.json"), 1024 * 1024)? else {
        return Ok(None);
    };
    map_settings(&serde_json::from_slice(&bytes)?, native).map(Some)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    use std::path::PathBuf;

    struct Fixture(PathBuf);
    impl Fixture {
        fn new() -> Self {
            let path = std::env::temp_dir().join(format!("mc-legacy-{}", crate::data::uid()));
            fs::create_dir(&path).unwrap();
            Self(path)
        }
        fn put(&self, name: &str, value: &Value) {
            fs::write(self.0.join(name), serde_json::to_vec(value).unwrap()).unwrap();
        }
    }
    impl Drop for Fixture {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }
    fn old_history() -> Value {
        json!({
            "currentId":"old-b",
            "sessions":[
                {"id":"old-a","name":"另一场","createdAt":41,"turns":[]},
                {"id":"old-b","name":"旧会议","createdAt":42,
                 "segments":[{"id":"old-text","text":"原文","speaker":"me","startTs":1.25,"e2eMs":-1,"translation":"Translated"}],
                 "turns":[{"id":"old-answer","kind":"free","label":"问题","text":"回答","status":"done"}],
                 "kbText":"演示资料","memo":"演示摘要","ragScope":{"enabled":true,"includePaths":["demo.md"]}}
            ]
        })
    }
    fn settings() -> Value {
        json!({
            "version":2,"llm":{"baseUrl":"https://example.test/v1","model":"fiction","apiKeyEnc":"fixture","answerLang":"english"},
            "asr":{"language":"chinese","backend":"cloud-realtime",
                   "realtime":{"baseUrl":"wss://example.test/asr","model":"fiction-asr","apiKeyEnc":"fixture"}},
            "ui":{"lang":"en","theme":"system","opacity":0.94,"fontScale":"large","autoLaunch":true,"stealth":false},
            "audio":{"micEnabled":true,"micDeviceId":"electron-only"},
            "rag":{"enabled":true,"rootPath":"/not-selected"}
        })
    }

    #[test]
    fn fresh_history_restores_active_transcript_and_answers_once() {
        let f = Fixture::new();
        f.put("sessions.json", &old_history());
        let orig = fs::read(f.0.join("sessions.json")).unwrap();
        let (merged, count) = merge_history(&f.0, &Book::default(), true)
            .unwrap()
            .unwrap();
        let saved = serde_json::to_vec(&merged).unwrap();
        let loaded = Book::parse(&saved).unwrap();
        assert_eq!(count, 2);
        assert_eq!(loaded.sessions.len(), 2);
        let active = loaded.active();
        assert_eq!(
            (&*active.name, &*active.memo, &*active.resume_text),
            ("旧会议", "演示摘要", "演示资料")
        );
        assert_eq!(
            (&*active.segments[0].text, &*active.segments[0].translation),
            ("原文", "Translated")
        );
        assert!(active.segments[0].me && !active.rag);
        assert_eq!(&active.paths, &["demo.md"]);
        assert_eq!(&active.turns[0].text, "回答");
        assert_ne!(active.id, "old-b");
        assert_ne!(active.turns[0].id, "old-answer");
        assert!(merge_history(&f.0, &loaded, false).unwrap().is_none());
        assert_eq!(fs::read(f.0.join("sessions.json")).unwrap(), orig);
    }

    #[test]
    fn existing_native_and_manual_copies_are_not_replaced_or_duplicated() {
        let f = Fixture::new();
        let raw = old_history();
        f.put("sessions.json", &raw);
        let mut live = Book::parse(&serde_json::to_vec(&raw).unwrap())
            .unwrap()
            .into_import();
        live.sessions.remove(0);
        live.add(Session::new("Native work"));
        let active = live.current_id.clone();
        let (merged, count) = merge_history(&f.0, &live, false).unwrap().unwrap();
        assert_eq!((count, merged.sessions.len()), (1, 3));
        assert_eq!(merged.current_id, active);
        assert_eq!(merged.active().name, "Native work");
        assert!(merged.electron_imported);
        assert_eq!(live.sessions.len(), 2);
    }

    #[test]
    fn missing_empty_corrupt_or_invalid_legacy_inputs_do_not_commit() {
        let f = Fixture::new();
        let live = Book::default();
        assert!(merge_history(&f.0, &live, false).unwrap().is_none());
        f.put("sessions.json", &json!({"sessions":[]}));
        assert!(merge_history(&f.0, &live, false).unwrap().is_none());
        f.put("sessions.json", &json!({"sessions":[{"id":"old"}]}));
        assert!(merge_history(&f.0, &live, false).is_err());
        fs::write(f.0.join("sessions.json"), b"{").unwrap();
        assert!(merge_history(&f.0, &live, false).is_err());
        f.put("settings.json", &json!({"version":99,"ui":{}}));
        assert!(read_settings(&f.0, Config::default()).is_err());
        assert!(!live.electron_imported);
        assert_eq!(live.sessions.len(), 1);
    }

    #[test]
    fn settings_restore_with_explicit_allowlist_and_no_permissions() {
        let (c, report) = map_settings(&settings(), Config::default()).unwrap();
        assert_eq!(c.text.url, "https://example.test/v1");
        assert_eq!(c.realtime.model, "fiction-asr");
        assert_eq!(c.backend, "cloud-realtime");
        assert_eq!(c.language, "zh");
        assert!(c.ui_en && c.english && c.system_theme);
        assert_eq!((c.alpha, c.scale), (55, 110));
        assert_eq!(report.keys_to_reenter, 2);
        assert!(c.text.key.is_empty() && c.mic.is_empty() && c.root.is_empty());
        assert!(!c.continuous && !c.launch && !c.library_enabled);
        assert_eq!(c.stealth, Config::default().stealth);
    }

    #[test]
    fn existing_credentials_and_unsupported_routes_are_not_redirected() {
        let mut raw = settings();
        raw["asr"]["realtime"]["baseUrl"] = json!("ws://example.test/asr");
        raw["vision"] = json!({"baseUrl":"https://example.test/v1","model":"vision","apiKeyEnc":"fake","proxyUrl":"127.0.0.1:7897"});
        let mut before = Config::default();
        before.text.key = "native".into();
        let expected = before.text.clone();
        let (cfg, report) = map_settings(&raw, before).unwrap();
        assert!(cfg.text == expected);
        assert_eq!(cfg.backend, "local-realtime");
        assert_eq!(report.keys_to_reenter, 2);
    }

    #[test]
    fn encrypted_or_obfuscated_secrets_are_not_imported() {
        let f = Fixture::new();
        let mut raw = settings();
        raw["asr"]["realtime"]["apiKeyEnc"] = json!("plain:ZmljdGlvbmFs");
        f.put("settings.json", &raw);
        let (restored, review) = read_settings(&f.0, Config::default()).unwrap().unwrap();
        assert!(restored.text.key.is_empty());
        assert!(restored.realtime.key.is_empty());
        assert_eq!(review.keys_to_reenter, 2);
    }
}
