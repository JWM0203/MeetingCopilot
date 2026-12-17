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
    Checking(Receiver<Outcome>),
    Finished(Outcome),
}

impl Check {
    pub fn start(&mut self) {
        if matches!(self, Self::Checking(_)) {
            return;
        }
        let (tx, rx) = mpsc::channel();
        *self = match std::thread::Builder::new()
            .name("release-check".into())
            .spawn(move || {
                let _ = tx.send(check());
            }) {
            Ok(_) => Self::Checking(rx),
            Err(_) => Self::Finished(Err(Failure::Network)),
        };
    }

    pub fn poll(&mut self) {
        if let Self::Checking(rx) = self {
            match rx.try_recv() {
                Ok(result) => *self = Self::Finished(result),
                Err(TryRecvError::Empty) => {}
                Err(TryRecvError::Disconnected) => *self = Self::Finished(Err(Failure::Network)),
            }
        }
    }

    pub fn available(&self) -> bool {
        matches!(self, Self::Finished(Ok(Some(_))))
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

fn candidate(release: Release, current: &Version) -> Option<Update> {
    let tag = &release.tag_name;
    let number = tag
        .strip_prefix("native-v")
        .or_else(|| tag.strip_prefix('v'))
        .unwrap_or(tag);
    let version = Version::parse(number).ok()?;
    if release.draft
        || (current.pre.is_empty() && (release.prerelease || !version.pre.is_empty()))
        || !version.cmp_precedence(current).is_gt()
    {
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
        release.assets.iter().any(|a| {
            a.state == "uploaded"
                && a.size > 0
                && ((cfg!(windows) && a.name == setup) || a.name == zip)
        })
    });
    // Use only the validated SemVer tag under the fixed project origin.
    available.then(|| Update {
        version,
        page: format!("{TAG_PAGE}{tag}"),
    })
}

fn check() -> Outcome {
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
    )
}

fn fetch(client: &Client, api: &str, current: &Version) -> Outcome {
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
        for update in releases.into_iter().filter_map(|r| candidate(r, current)) {
            if best
                .as_ref()
                .is_none_or(|b| update.version.cmp_precedence(&b.version).is_gt())
            {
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

    fn eligible(release: serde_json::Value, current: &str) -> bool {
        candidate(
            serde_json::from_value(release).unwrap(),
            &Version::parse(current).unwrap(),
        )
        .is_some()
    }

    #[test]
    fn channel_and_semver_precedence() {
        assert!(eligible(release("0.2.0-beta.10"), "0.2.0-beta.3"));
        assert!(eligible(release("0.2.0"), "0.2.0-beta.10"));
        assert!(!eligible(release("0.2.0-beta.3"), "0.2.0-beta.10"));
        assert!(!eligible(release("0.3.0-beta.1"), "0.2.0"));
        assert!(!eligible(release("0.2.0+rebuild"), "0.2.0"));
        let mut beta = release("0.3.0");
        beta["prerelease"] = json!(true);
        assert!(!eligible(beta, "0.2.0"));
        let mut next = release("0.3.0");
        next["assets"][0]["name"] = json!(format!(
            "MeetingCopilot-Native-0.3.0-{}.zip",
            platform_suffix()
        ));
        assert!(eligible(next.clone(), "0.2.0"));
        next["draft"] = json!(true);
        assert!(!eligible(next, "0.2.0-beta.3"));
    }

    #[test]
    fn rejects_foreign_tags_and_incompatible_assets() {
        for tag in ["../other", "v1.0.0?next=bad", "nightly", "v1.0.0/../../x"] {
            let mut item = release("1.0.0");
            item["tag_name"] = json!(tag);
            assert!(!eligible(item, VERSION));
        }
        for name in [
            "MeetingCopilot-1.0.0-win-x64.exe",
            "MeetingCopilot-Native-1.0.0-preview-win-arm64-setup.exe",
            "MeetingCopilot-Native-1.0.0-preview-win-x64.zip.sha256",
            "MeetingCopilot-Native-0.9.0-preview-win-x64.zip",
        ] {
            let mut item = release("1.0.0");
            item["assets"][0]["name"] = json!(name);
            assert!(!eligible(item, "0.2.0-beta.3"));
        }
        let mut item = release("1.0.0");
        item["assets"][0]["state"] = json!("starter");
        assert!(!eligible(item, "0.2.0-beta.3"));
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
            let result = fetch(&client, &url, &Version::parse("0.2.0-beta.3").unwrap());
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
        let (tx, rx) = mpsc::channel();
        let mut state = Check::Checking(rx);
        state.start();
        state.poll();
        assert!(!state.available());
        tx.send(Ok(Some(Update {
            version: Version::new(1, 0, 0),
            page: format!("{TAG_PAGE}v1.0.0"),
        })))
        .unwrap();
        state.poll();
        assert!(state.available());
    }

    #[test]
    #[ignore = "Makes one public GitHub release lookup"]
    fn public_release_feed() {
        println!(
            "Available update: {:?}",
            check().expect("public GitHub releases")
        );
    }
}
