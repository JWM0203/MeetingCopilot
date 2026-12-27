//! Blocking entry points for the desktop's existing background jobs.
#[path = "ai/client.rs"]
mod client;
#[path = "ai/documents.rs"]
mod documents;
#[path = "ai/embed.rs"]
mod embed;
#[path = "ai/library.rs"]
mod library;
#[path = "ai/prompts.rs"]
mod prompts;
#[path = "ai/retrieval.rs"]
mod retrieval;
#[cfg(test)]
#[path = "ai/tests.rs"]
mod tests;

use crate::data::{source_paths, Config, Session, SourceRef};
use base64::{engine::general_purpose::STANDARD, Engine};
use client::{check, complete, Kind};
use prompts::message;
use serde_json::json;
use std::{sync::atomic::AtomicBool, time::Instant};

pub use documents::import;
pub use library::{chunk_count, disable, index, index_status, index_with_progress, reserve_index};
pub use prompts::likely_question;

pub fn answer(
    cfg: &Config,
    s: &Session,
    mode: &str,
    q: &str,
    image: Option<&str>,
    cancel: &AtomicBool,
    delta: impl FnMut(&str),
) -> Result<(String, Vec<String>), String> {
    answer_detailed(cfg, s, mode, q, image, cancel, delta)
        .map(|(text, refs)| (text, source_paths(&refs)))
}

pub fn answer_detailed(
    cfg: &Config,
    s: &Session,
    mode: &str,
    q: &str,
    image: Option<&str>,
    cancel: &AtomicBool,
    delta: impl FnMut(&str),
) -> Result<(String, Vec<SourceRef>), String> {
    check(cancel)?;
    match (mode, image) {
        ("vision", Some(url))
            if ["data:image/png;base64,", "data:image/jpeg;base64,"]
                .iter()
                .any(|prefix| {
                    url.strip_prefix(prefix)
                        .is_some_and(|rest| !rest.is_empty())
                }) => {}
        ("segment" | "continuous" | "free" | "translate", None) => {}
        _ => return Err("请求类型或截图无效 · Invalid mode or screenshot".into()),
    }
    let (endpoint, kind) = if mode == "translate" {
        (&cfg.text, Kind::Translation)
    } else if mode == "vision" || cfg.vision_mode {
        (&cfg.vision, Kind::Vision)
    } else {
        (&cfg.text, Kind::Answer)
    };
    let (context, sources) = library::retrieve(cfg, s, mode, q, cancel);
    check(cancel)?;
    let messages = prompts::messages(cfg, s, mode, q, image, &context);
    let result = complete(endpoint, messages, kind, cancel, delta)?;
    Ok((result, sources))
}

/// Translate the existing answer alone, without resubmitting a question,
/// screenshot, meeting transcript or retrieved documents.
pub fn translate_reply(
    endpoint: &crate::data::Endpoint,
    text: &str,
    english: bool,
    cancel: &AtomicBool,
) -> Result<String, String> {
    complete(
        endpoint,
        prompts::translation(text, Some(english)),
        Kind::Translation,
        cancel,
        |_| {},
    )
}

pub fn memo(cfg: &Config, old: &str, q: &str, a: &str) -> Result<String, String> {
    let text = complete(
        &cfg.text,
        prompts::memo(old, q, a),
        Kind::Memo,
        &AtomicBool::new(false),
        |_| {},
    )?;
    Ok(prompts::clip(text.trim(), 1000).to_owned())
}

pub fn warm(cfg: &Config, s: &Session) {
    warm_prefix(cfg, &stable_prefix(cfg, s))
}
pub fn stable_prefix(cfg: &Config, s: &Session) -> String {
    prompts::prefix(cfg, s)
}
pub fn warm_prefix(cfg: &Config, prefix: &str) {
    // Only the known legacy providers have a tested bounded cache warm-up.
    // A custom endpoint may have a different paid-request or token policy.
    let warm_supported = reqwest::Url::parse(cfg.text.url.trim())
        .ok()
        .is_some_and(|url| {
            url.scheme() == "https"
                && url.port().is_none()
                && match url.host_str() {
                    Some("api.deepseek.com") => matches!(
                        cfg.text.model.trim(),
                        "deepseek-flash"
                            | "deepseek-chat"
                            | "deepseek-v4-flash"
                            | "deepseek-reasoner"
                            | "deepseek-v4-pro"
                    ),
                    Some("api.xiaomimimo.com") => matches!(
                        cfg.text.model.trim(),
                        "mimo-v2.6-flash" | "mimo-v2.6-pro" | "mimo-v2.6-pro-ultraspeed"
                    ),
                    _ => false,
                }
        });
    if cfg.vision_mode || !cfg.text.ready() || !warm_supported {
        return;
    }
    let messages = vec![message("system", prefix), message("user", "ok")];
    let _ = complete(
        &cfg.text,
        messages,
        Kind::Warm,
        &AtomicBool::new(false),
        |_| {},
    );
}

pub fn probe(cfg: &Config, vision: bool) -> Result<String, String> {
    let (endpoint, kind, sample) = if vision {
        let png = STANDARD.encode(include_bytes!("../../resources/test-image.png"));
        (
            &cfg.vision,
            Kind::VisionTest,
            json!({"role":"user","content":[
                {"type":"text","text":"Reply with one word: ok"},
                {"type":"image_url","image_url":{"url":format!("data:image/png;base64,{png}")}}
            ]}),
        )
    } else {
        (
            &cfg.text,
            Kind::TextTest,
            message("user", "Reply with one word: OK"),
        )
    };
    let start = Instant::now();
    complete(
        endpoint,
        vec![sample],
        kind,
        &AtomicBool::new(false),
        |_| {},
    )?;
    Ok(format!(
        "连接成功 · Connected · {} ms",
        start.elapsed().as_millis()
    ))
}
