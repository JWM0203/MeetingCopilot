//! Run the bundled speech through the normal decoder. Never open a user's
//! device or inject the trial into meeting history, translation or answers.
use super::*;

pub(super) fn sample(language: &str) -> Vec<f32> {
    let wav: &[u8] = if language == "en" {
        include_bytes!("../../../resources/test-audio/asr-test-en.wav")
    } else {
        include_bytes!("../../../resources/test-audio/asr-test-zh.wav")
    };
    let offset = wav.windows(4).position(|chunk| chunk == b"data").unwrap() + 4;
    let len = u32::from_le_bytes(wav[offset..offset + 4].try_into().unwrap()) as usize;
    wav[offset + 4..offset + 4 + len]
        .chunks_exact(2)
        .map(|p| i16::from_le_bytes([p[0], p[1]]) as f32 / 32768.)
        .collect()
}

/// A connection alone is insufficient. Return only finalized words from ASR.
pub fn transcribe_sample(cfg: &Config) -> Result<String, String> {
    let backend = Backend::select(cfg)?;
    let pcm = sample(&cfg.language);
    let (send, replies) = mpsc::channel();
    let events = Events { me: false, send };
    let stop = Arc::new(AtomicBool::new(false));
    let realtime = cfg.backend == "cloud-realtime";
    run(backend, &cfg.language, &events, &stop, |tx, ready| {
        ready.send(()).map_err(|_| "ASR stopped")?;
        let stamp = now();
        let mut end = stamp;
        // Keep the cloud stream at normal playback speed. Pad with silence
        // so a final utterance can close even when speech ends abruptly.
        let padded = pcm
            .into_iter()
            .chain(std::iter::repeat_n(0., 9600))
            .collect::<Vec<_>>();
        for block in padded.chunks(1600) {
            end += block.len() as u64 / 16;
            if realtime {
                thread::sleep(std::time::Duration::from_millis(
                    end.saturating_sub(now()).min(100),
                ));
            }
            if tx
                .send(input::Packet {
                    samples: block.to_vec(),
                    end,
                })
                .is_err()
            {
                break;
            }
        }
        Ok(true)
    })?;
    let words = replies
        .try_iter()
        .filter(|e| e["kind"] == "segment")
        .filter_map(|e| e["text"].as_str().map(str::to_owned))
        .collect::<Vec<_>>()
        .join(" ");
    if words.trim().is_empty() {
        Err("NO_TRANSCRIPT · 识别未返回文字，请检查模型和语言。 · No transcript returned. Check model and language.".into())
    } else {
        Ok(words.chars().take(80).collect())
    }
}

/// Verify through a fresh owned sidecar and the normal decoder without
/// touching microphone inputs, cloud endpoints, history or meeting settings.
pub fn verify_local_sample(id: &str, python: &str) -> Result<String, String> {
    if python.is_empty() || !std::path::Path::new(python).is_file() {
        return Err("Invalid Python executable".into());
    }
    let model = if id == "whisper" {
        Model::Whisper
    } else {
        Model::parse(id)?
    };
    let stop = Arc::new(AtomicBool::new(false));
    let host = Host::acquire_verified(model, python, &stop)?;
    let mut engine = if model == Model::Whisper {
        Engine::Whisper(host, WhisperLanguage("zh"))
    } else {
        let ep = Endpoint::at(&format!("ws://127.0.0.1:{}", host.port), id);
        Engine::Realtime(
            Box::new(Realtime::new(ep, "zh".into(), model == Model::Nano)),
            Some(host),
        )
    };
    let (send, replies) = mpsc::channel();
    let events = Events { me: false, send };
    let (tx, rx) = mpsc::channel();
    let mut end = now().saturating_sub(5000);
    let pcm = sample("zh")
        .into_iter()
        .chain(std::iter::repeat_n(0., 9600))
        .collect::<Vec<_>>();
    for block in pcm.chunks(1600) {
        end += block.len() as u64 / 16;
        tx.send(input::Packet {
            samples: block.to_vec(),
            end,
        })
        .map_err(|_| "ASR stopped")?;
    }
    drop(tx);
    engine.listen(rx, "zh", &events)?;
    let words = replies
        .try_iter()
        .filter(|e| e["kind"] == "segment")
        .filter_map(|e| e["text"].as_str().map(str::to_owned))
        .collect::<Vec<_>>()
        .join(" ");
    if !words.chars().any(char::is_alphanumeric) {
        return Err("No finalized transcript from local model".into());
    }
    Ok(words)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn sample_is_voiced_and_cloud_without_a_key_is_rejected() {
        for lang in ["zh", "en"] {
            let audio = sample(lang);
            assert!(audio.len() > 16000 && audio.len() < 48000);
            assert!(dsp::rms(&audio) > 0.01);
        }
        for route in ["cloud", "cloud-realtime"] {
            let cfg = Config {
                backend: route.into(),
                ..Config::default()
            };
            assert!(transcribe_sample(&cfg)
                .unwrap_err()
                .starts_with("CONFIG_ERROR"));
        }
    }
}
