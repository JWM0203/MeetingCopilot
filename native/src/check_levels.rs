//! macOS hardware check. Use the real Settings meters, never a recognizer.
use super::{asr, Config};
use std::{
    sync::mpsc,
    time::{Duration, Instant},
};

unsafe extern "C" {
    fn mc_check_mic_permission() -> bool;
}

pub fn run() -> Result<(), String> {
    eprintln!("Requesting microphone access");
    let mic = unsafe { mc_check_mic_permission() };
    eprintln!("Microphone authorized={mic}. Opening system meter.");
    let cfg = Config::default();
    let (tx, rx) = mpsc::channel();
    let system = asr::preview(&cfg, false, tx.clone())?;
    let start = Instant::now();
    let mut input = None;
    let mut frames = [0; 2];
    let mut peak = [0.0_f64; 2];
    let mut stopped = [false, !mic];
    let mut reference = false;
    let mut pending = mic;
    let mut held = Some(system);
    while start.elapsed() < Duration::from_secs(14) {
        if pending && start.elapsed() >= Duration::from_secs(4) {
            pending = false;
            eprintln!("Opening mic meter");
            input = Some(asr::preview(&cfg, true, tx.clone())?);
        }
        if held.is_some() && start.elapsed() >= Duration::from_secs(11) {
            drop(held.take());
            drop(input.take());
        }
        if stopped == [true, true] {
            break;
        }
        if let Ok(event) = rx.recv_timeout(Duration::from_millis(50)) {
            let i = usize::from(event["me"].as_bool().unwrap_or(false));
            match event["kind"].as_str() {
                Some("audio") => {
                    let n = event["frames"].as_u64().unwrap_or_default();
                    if n > 0 && frames[i] == 0 {
                        eprintln!("source={i} first frames");
                    }
                    frames[i] = n;
                    peak[i] = peak[i].max(event["level"].as_f64().unwrap_or_default());
                }
                Some("micProcessing") => reference = event["aec"].as_bool().unwrap_or_default(),
                Some("audioError") => eprintln!("source={i} error={}", event["message"]),
                Some("audioStopped") => stopped[i] = true,
                _ => {}
            }
        }
    }
    eprintln!(
        "system packets={} peak={:.6} stopped={}",
        frames[0], peak[0], stopped[0]
    );
    eprintln!(
        "mic packets={} peak={:.6} stopped={} reference={reference}",
        frames[1], peak[1], stopped[1]
    );
    Ok(())
}
