//! Opt-in metadata checks only. Never download or execute release assets.
use reqwest::{blocking::Client, header, StatusCode};
use semver::Version;
use serde::Deserialize;
use std::{
    io::Read,
    sync::mpsc::{self, Receiver, TryRecvError},
    time::{Duration, Instant},
};

pub const VERSION: &str = env!("CARGO_PKG_VERSION");
const API: &str = "https://api.github.com/repos/JWM0203/MeetingCopilot/releases";
const TAG_PAGE: &str = "https://github.com/JWM0203/MeetingCopilot/releases/tag/";
const LIMIT: u64 = 4 * 1024 * 1024;

#[derive(Deserialize)]
struct Release {
    tag_name: String,
    draft: bool,
    prerelease: bool,
    assets: Vec<Asset>,
}

#[derive(Deserialize)]
struct Asset {
    name: String,
    state: String,
    size: u64,
}

#[derive(Debug, PartialEq, Eq)]
pub struct Update {
    pub version: Version,
    pub page: String,
    pub beta: bool,
}

#[derive(Debug, PartialEq, Eq)]
pub enum Failure {
    Network,
    RateLimit,
    Invalid,
}

type Outcome = Result<Option<Update>, Failure>;

#[derive(Default)]
pub enum Check {
    #[default]
    Idle,
    Checking(Receiver<Outcome>, bool),
    Finished(Outcome, bool),
}

impl Check {
    pub fn start(&mut self, include_beta: bool) {
        if matches!(self, Self::Checking(..)) {
            return;
        }
        let (tx, rx) = mpsc::channel();
        *self = match std::thread::Builder::new()
            .name("release-check".into())
            .spawn(move || {
                let _ = tx.send(check(include_beta));
            }) {
            Ok(_) => Self::Checking(rx, include_beta),
            Err(_) => Self::Finished(Err(Failure::Network), include_beta),
        };
    }

    pub fn poll(&mut self) {
        if let Self::Checking(rx, include_beta) = self {
            match rx.try_recv() {
                Ok(result) => *self = Self::Finished(result, *include_beta),
                Err(TryRecvError::Empty) => {}
                Err(TryRecvError::Disconnected) => {
                    *self = Self::Finished(Err(Failure::Network), *include_beta)
                }
            }
        }
    }

    pub fn channel(&self) -> Option<bool> {
        match self {
            Self::Idle => None,
            Self::Checking(_, beta) | Self::Finished(_, beta) => Some(*beta),
        }
    }

    pub fn available(&self, include_beta: bool) -> bool {
        matches!(self, Self::Finished(Ok(Some(_)), beta) if *beta == include_beta)
    }

    pub fn beta_available(&self, include_beta: bool) -> bool {
        include_beta && matches!(self, Self::Finished(Ok(Some(update)), true) if update.beta)
    }
}

fn platform_suffix() -> &'static str {
    if cfg!(target_os = "macos") {
        if cfg!(target_arch = "aarch64") {
            "macos-arm64"
        } else {
            "macos-x64"
        }
    } else {
        "win-x64"
    }
}

fn candidate(release: Release, current: &Version, include_beta: bool) -> Option<Update> {
    let tag = &release.tag_name;
    let number = tag
        .strip_prefix("native-v")
        .or_else(|| tag.strip_prefix('v'))
        .unwrap_or(tag);
    let version = Version::parse(number).ok()?;
    let beta = release.prerelease || !version.pre.is_empty();
    if release.draft || (!include_beta && beta) || !version.cmp_precedence(current).is_gt() {
        return None;
    }
    // Match native packages, including the version, platform and architecture.
    // A newer Electron-only tag or a checksum alone is not a native upgrade.
    let available = ["-preview", ""].iter().any(|track| {
        let base = format!(
            "MeetingCopilot-Native-{version}{track}-{}",
            platform_suffix()
        );
        let setup = format!("{base}-setup.exe");
        let zip = format!("{base}.zip");
        let dmg = format!("{base}.dmg");
        release.assets.iter().any(|a| {
            a.state == "uploaded"
                && a.size > 0
                && ((cfg!(windows) && a.name == setup)
                    || (cfg!(target_os = "macos") && a.name == dmg)
                    || a.name == zip)
        })
    });
    // Use only the validated SemVer tag under the fixed project origin.
    available.then(|| Update {
        version,
        page: format!("{TAG_PAGE}{tag}"),
        beta,
    })
}

fn check(include_beta: bool) -> Outcome {
    let client = Client::builder()
        .https_only(true)
        .redirect(reqwest::redirect::Policy::none())
        .user_agent("MeetingCopilot-UpdateCheck")
        .connect_timeout(Duration::from_secs(5))
        .build()
        .map_err(|_| Failure::Network)?;
    fetch(
        &client,
        API,
        &Version::parse(VERSION).expect("Cargo package version"),
        include_beta,
    )
}

fn fetch(client: &Client, api: &str, current: &Version, include_beta: bool) -> Outcome {
    let end = Instant::now() + Duration::from_secs(15);
    let mut best: Option<Update> = None;
    for page in 1..=3 {
        let budget = end
            .checked_duration_since(Instant::now())
            .ok_or(Failure::Network)?;
        let response = client
            .get(format!("{api}?per_page=100&page={page}"))
            .header(header::ACCEPT, "application/vnd.github+json")
            .timeout(budget)
            .send()
            .map_err(|_| Failure::Network)?;
        if response.status() == StatusCode::TOO_MANY_REQUESTS
            || (response.status() == StatusCode::FORBIDDEN
                && (response
                    .headers()
                    .get("x-ratelimit-remaining")
                    .is_some_and(|value| value == "0")
                    || response.headers().contains_key(header::RETRY_AFTER)))
        {
            return Err(Failure::RateLimit);
        }
        if response.status() != StatusCode::OK {
            return Err(Failure::Network);
        }
        // Do not follow server-supplied URLs. Request each page at the fixed origin.
        let more = response
            .headers()
            .get_all(header::LINK)
            .iter()
            .any(|v| v.to_str().is_ok_and(|s| s.contains("rel=\"next\"")));
        let mut bytes = Vec::new();
        response
            .take(LIMIT + 1)
            .read_to_end(&mut bytes)
            .map_err(|_| Failure::Network)?;
        if bytes.len() as u64 > LIMIT {
            return Err(Failure::Invalid);
        }
        let releases: Vec<Release> =
            serde_json::from_slice(&bytes).map_err(|_| Failure::Invalid)?;
        for update in releases
            .into_iter()
            .filter_map(|r| candidate(r, current, include_beta))
        {
            if best.as_ref().is_none_or(|b| {
                let precedence = update.version.cmp_precedence(&b.version);
                precedence.is_gt() || (precedence.is_eq() && b.beta && !update.beta)
            }) {
                best = Some(update);
            }
        }
        if !more {
            return Ok(best);
        }
    }
    // Never report "up to date" after an incomplete lookup.
    Err(Failure::Invalid)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    use std::io::{BufRead, BufReader, Write};
    use std::net::TcpListener;

    fn release(n: &str) -> serde_json::Value {
        json!({
            "tag_name":format!("v{n}"), "draft":false, "prerelease":n.contains('-'),
            "html_url":"https://example.invalid/untrusted",
            "assets":[{"state":"uploaded","size":42,
                "name":format!("MeetingCopilot-Native-{n}-preview-{}{}",platform_suffix(),if cfg!(windows){"-setup.exe"}else{".zip"})}]
        })
    }

    fn eligible(release: serde_json::Value, current: &str, include_beta: bool) -> bool {
        candidate(
            serde_json::from_value(release).unwrap(),
            &Version::parse(current).unwrap(),
            include_beta,
        )
        .is_some()
    }

    #[test]
    fn channel_and_semver_precedence() {
        assert!(eligible(release("0.2.0-beta.10"), "0.2.0-beta.3", true));
        assert!(eligible(release("0.2.0"), "0.2.0-beta.10", true));
        assert!(!eligible(release("0.2.0-beta.3"), "0.2.0-beta.10", true));
        assert!(!eligible(release("0.3.0-beta.1"), "0.2.0", false));
        assert!(eligible(release("0.3.0-beta.1"), "0.2.0", true));
        assert!(!eligible(release("0.3.0-beta.1"), "0.2.0-beta.3", false));
        assert!(!eligible(release("0.2.0+rebuild"), "0.2.0", false));
        let mut beta = release("0.3.0");
        beta["prerelease"] = json!(true);
        assert!(!eligible(beta.clone(), "0.2.0", false));
        assert!(eligible(beta, "0.2.0", true));
        let mut next = release("0.3.0");
        next["assets"][0]["name"] = json!(format!(
            "MeetingCopilot-Native-0.3.0-{}.zip",
            platform_suffix()
        ));
        assert!(eligible(next.clone(), "0.2.0", false));
        next["draft"] = json!(true);
        assert!(!eligible(next, "0.2.0-beta.3", true));
    }

    #[test]
    fn prereleases_are_explicitly_labeled_and_stable_remains_eligible() {
        let current = Version::parse("0.2.0").unwrap();
        let mut numeric = release("0.3.1");
        numeric["tag_name"] = json!("native-v0.3.1");
        numeric["prerelease"] = json!(true);
        let row = || serde_json::from_value(numeric.clone()).unwrap();
        assert!(candidate(row(), &current, false).is_none());
        let offer = candidate(row(), &current, true).unwrap();
        assert!(offer.beta);
        assert_eq!(offer.page, format!("{TAG_PAGE}native-v0.3.1"));
        let stable = candidate(
            serde_json::from_value(release("0.3.2")).unwrap(),
            &current,
            true,
        )
        .unwrap();
        assert!(!stable.beta);
        assert!(stable.version > offer.version);
        assert!(candidate(
            serde_json::from_value(release("0.3.2")).unwrap(),
            &current,
            false
        )
        .is_some());
        #[cfg(target_os = "macos")]
        {
            let mut item = release("0.3.3");
            item["assets"][0]["name"] = json!(format!(
                "MeetingCopilot-Native-0.3.3-{}.dmg",
                platform_suffix()
            ));
            assert!(eligible(item, "0.3.2", false));
        }
    }

    #[test]
    fn rejects_foreign_tags_and_incompatible_assets() {
        for tag in ["../other", "v1.0.0?next=bad", "nightly", "v1.0.0/../../x"] {
            let mut item = release("1.0.0");
            item["tag_name"] = json!(tag);
            assert!(!eligible(item, VERSION, false));
        }
        for name in [
            "MeetingCopilot-1.0.0-win-x64.exe",
            "MeetingCopilot-Native-1.0.0-preview-win-arm64-setup.exe",
            "MeetingCopilot-Native-1.0.0-preview-win-x64.zip.sha256",
            "MeetingCopilot-Native-0.9.0-preview-win-x64.zip",
        ] {
            let mut item = release("1.0.0");
            item["assets"][0]["name"] = json!(name);
            assert!(!eligible(item, "0.2.0-beta.3", true));
        }
        let mut item = release("1.0.0");
        item["assets"][0]["state"] = json!("starter");
        assert!(!eligible(item, "0.2.0-beta.3", true));
    }

    fn fixture(replies: Vec<(u16, &str, String)>) -> Outcome {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let url = format!("http://{}/releases", listener.local_addr().unwrap());
        std::thread::scope(|scope| {
            let server=scope.spawn(move || {
                for (index,(status,extra,body)) in replies.into_iter().enumerate() {
                    let (mut stream,_) = listener.accept().unwrap();
                    let mut lines=BufReader::new(&stream).lines().map(Result::unwrap);
                    assert_eq!(lines.next().unwrap(),format!("GET /releases?per_page=100&page={} HTTP/1.1",index+1));
                    for header in lines.take_while(|v|!v.is_empty()) {
                        assert!(!header.to_ascii_lowercase().starts_with("authorization:"));
                    }
                    write!(stream,"HTTP/1.1 {status} Test\r\nConnection: close\r\n{extra}Content-Length: {}\r\n\r\n{body}", body.len()).unwrap();
                }
            });
            let client = Client::builder()
                .no_proxy()
                .redirect(reqwest::redirect::Policy::none())
                .build()
                .unwrap();
            let result = fetch(
                &client,
                &url,
                &Version::parse("0.2.0-beta.3").unwrap(),
                true,
            );
            server.join().unwrap();
            result
        })
    }

    #[test]
    fn paged_checks_only_use_fixed_origin_and_return_the_highest_release() {
        let result = fixture(vec![
            (
                200,
                "Link: <https://example.invalid/page2>; rel=\"next\"\r\n",
                json!([release("0.2.0-beta.5")]).to_string(),
            ),
            (
                200,
                "",
                json!([release("0.2.0-beta.12"), release("0.2.0-beta.4")]).to_string(),
            ),
        ])
        .unwrap()
        .unwrap();
        assert_eq!(result.page, format!("{TAG_PAGE}v0.2.0-beta.12"));
    }

    #[test]
    fn failed_checks_never_report_up_to_date() {
        assert_eq!(fixture(vec![(200, "", "[]".into())]), Ok(None));
        for (status, headers, error) in [
            (429, "", Failure::RateLimit),
            (403, "X-RateLimit-Remaining: 0\r\n", Failure::RateLimit),
            (502, "", Failure::Network),
            (
                302,
                "Location: https://example.invalid\r\n",
                Failure::Network,
            ),
            (200, "", Failure::Invalid),
        ] {
            assert_eq!(fixture(vec![(status, headers, "html".into())]), Err(error));
        }
    }

    #[test]
    fn checks_are_opt_in_and_do_not_overlap() {
        let old: crate::Config = serde_json::from_str("{}").unwrap();
        assert!(!old.check_updates);
        assert!(!old.check_beta_updates);
        let (tx, rx) = mpsc::channel();
        let mut state = Check::Checking(rx, true);
        state.start(false);
        state.poll();
        assert!(!state.available(true));
        tx.send(Ok(Some(Update {
            version: Version::new(1, 0, 0),
            page: format!("{TAG_PAGE}v1.0.0"),
            beta: true,
        })))
        .unwrap();
        state.poll();
        assert!(state.available(true));
        assert!(!state.available(false));
        assert!(state.beta_available(true));
        assert!(!state.beta_available(false));
        assert_eq!(state.channel(), Some(true));
    }

    #[test]
    #[ignore = "Makes one public GitHub release lookup"]
    fn public_release_feed() {
        println!(
            "Available update: {:?}",
            check(false).expect("public GitHub releases")
        );
    }
}
