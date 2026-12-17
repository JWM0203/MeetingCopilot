//! First-party migration over an authenticated pipe, under the profile lock.
//! No paths, command-line secrets, meeting content or general settings imports.
use super::{asr, Config, Endpoint};
use std::io::{IsTerminal, Read};

#[derive(serde::Deserialize)]
#[serde(deny_unknown_fields)]
struct Pair {
    text: Endpoint,
    realtime: Endpoint,
    brief: bool,
    english: bool,
}
const INVALID: &str = "Invalid provider pair";
fn merge(mut cfg: Config, pair: Pair) -> Result<Config, String> {
    let mut text = pair.text;
    let mut realtime = pair.realtime;
    text.proxy.clear();
    realtime.proxy.clear();
    let uri = reqwest::Url::parse(&realtime.url).map_err(|_| INVALID)?;
    if !text.ready()
        || !realtime.ready()
        || !matches!(
            text.url.trim_end_matches('/'),
            "https://api.deepseek.com" | "https://api.deepseek.com/v1"
        )
        || !text.model.starts_with("deepseek-")
        || uri.scheme() != "wss"
        || uri.port().is_some()
        || !uri.username().is_empty()
        || uri.password().is_some()
        || uri.query().is_some()
        || uri.fragment().is_some()
        || !uri.host_str().is_some_and(|host| {
            host == "dashscope.aliyuncs.com" || host.ends_with(".maas.aliyuncs.com")
        })
        || !realtime.model.starts_with("fun-asr")
    {
        return Err(INVALID.into());
    }
    cfg.realtime = realtime;
    cfg.text = text;
    cfg.backend = "cloud-realtime".into();
    cfg.vision_mode = false;
    cfg.brief = pair.brief;
    cfg.english = pair.english;
    cfg.plan = "custom".into();
    cfg.setup = true;
    cfg.pre_wizard = false;
    cfg.setup_step = 0;
    cfg.verdicts[1] = None;
    cfg.verdicts[3] = None;
    cfg = cfg.normalized();
    asr::validate_config(&cfg).map_err(|_| INVALID)?;
    Ok(cfg)
}
pub fn run() -> Result<(), String> {
    let stdin = std::io::stdin();
    if stdin.is_terminal() {
        return Err("Use a private input pipe".into());
    }
    let mut bytes = Vec::new();
    stdin
        .lock()
        .take(32769)
        .read_to_end(&mut bytes)
        .map_err(|_| INVALID)?;
    let pair = serde_json::from_slice::<Pair>(&bytes);
    let length = bytes.len();
    bytes.fill(0);
    if length > 32768 {
        return Err(INVALID.into());
    }
    let cfg = merge(
        Config::load().map_err(|_| "Cannot read existing settings")?,
        pair.map_err(|_| INVALID)?,
    )?;
    cfg.save().map_err(|_| "Cannot seal settings")?;
    let saved = Config::load().map_err(|_| "Cannot verify saved settings")?;
    if saved.realtime != cfg.realtime
        || saved.text != cfg.text
        || saved.backend != "cloud-realtime"
        || saved.vision_mode
    {
        return Err("Provider verification failed".into());
    }
    println!("Encrypted ASR and text settings verified");
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn example() -> Pair {
        let mut cfg = Config::default();
        cfg.text.key = "test".into();
        cfg.realtime.key = "test".into();
        Pair {
            text: cfg.text,
            realtime: cfg.realtime,
            brief: true,
            english: false,
        }
    }

    #[test]
    fn migration_preserves_devices_privacy_and_other_credentials() {
        let mut before = Config {
            stealth: true,
            mic: "External".into(),
            ..Config::default()
        };
        before.vision.key = "local-only".into();
        let mut pair = example();
        pair.text.proxy = "http://localhost".into();
        let merged = merge(before, pair).unwrap();
        assert!(merged.setup && merged.stealth && merged.brief);
        assert_eq!(merged.backend, "cloud-realtime");
        assert_eq!(merged.mic, "External");
        assert_eq!(merged.vision.key, "local-only");
        assert!(merged.text.proxy.is_empty() && !merged.continuous && !merged.vision_mode);
    }

    #[test]
    fn migration_requires_both_expected_providers() {
        for addr in [
            "wss://dashscope.aliyuncs.com.invalid/path",
            "ws://dashscope.aliyuncs.com/path",
            "wss://other@demo.maas.aliyuncs.com/",
        ] {
            let mut pair = example();
            pair.realtime.url = addr.into();
            assert!(merge(Config::default(), pair).is_err());
        }
        let mut pair = example();
        pair.text.url = "https://api.deepseek.com.invalid".into();
        assert!(merge(Config::default(), pair).is_err());
        let mut pair = example();
        pair.realtime.key.clear();
        assert!(merge(Config::default(), pair).is_err());
        assert!(serde_json::from_str::<Pair>(
            r#"{"text":{},"realtime":{},"brief":true,"english":false,"vision":{}}"#
        )
        .is_err());
    }
}
