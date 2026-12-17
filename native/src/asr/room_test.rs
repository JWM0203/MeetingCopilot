//! Real-room check. No file or network I/O. Only aggregate metrics leave this test.
use super::*;
use std::sync::{atomic::AtomicBool, Arc};

#[link(name = "winmm")]
unsafe extern "system" {
    fn PlaySoundW(sound: *const u8, module: usize, flags: u32) -> i32;
}

fn phrase(wav: &[u8]) -> Vec<i16> {
    let i = wav.windows(4).position(|w| w == b"data").unwrap() + 4;
    let len = u32::from_le_bytes(wav[i..i + 4].try_into().unwrap()) as usize;
    wav[i + 4..i + 4 + len]
        .chunks_exact(2)
        .map(|b| i16::from_le_bytes([b[0], b[1]]))
        .collect()
}

fn test_signal() -> Vec<u8> {
    let en = phrase(include_bytes!(
        "../../../resources/test-audio/asr-test-en.wav"
    ));
    let zh = phrase(include_bytes!(
        "../../../resources/test-audio/asr-test-zh.wav"
    ));
    let mut pcm = Vec::new();
    for phrase in [&zh, &en, &en, &zh, &en, &zh, &zh] {
        let peak = phrase.iter().map(|x| x.unsigned_abs()).max().unwrap() as f32;
        pcm.extend(
            phrase
                .iter()
                .flat_map(|x| ((*x as f32 * 2850. / peak) as i16).to_le_bytes()),
        );
    }
    let mut wave = b"RIFF".to_vec();
    wave.extend((pcm.len() as u32 + 36).to_le_bytes());
    wave.extend(b"WAVEfmt ");
    wave.extend(16u32.to_le_bytes());
    wave.extend(1u16.to_le_bytes());
    wave.extend(1u16.to_le_bytes());
    wave.extend(HZ.to_le_bytes());
    wave.extend((HZ * 2).to_le_bytes());
    wave.extend(2u16.to_le_bytes());
    wave.extend(16u16.to_le_bytes());
    wave.extend(b"data");
    wave.extend((pcm.len() as u32).to_le_bytes());
    wave.extend(pcm);
    wave
}

// Measure coherent playback leakage. Allow arbitrary capture and filter delays,
// and exclude the first three seconds for filter adaptation.
fn projection(render: &[f32], audio: &[f32]) -> (f64, f64, f64) {
    let n = audio.len().min(render.len());
    let start = HZ as usize * 3;
    let end = n - 4000;
    let r = &render[start..end];
    let mut max_cross = 0f64;
    let mut peak_lag = 0;
    for lag in -1600..4000 {
        let offset = (start as i32 + lag) as usize;
        let a = &audio[offset..offset + r.len()];
        let mut acc = [0f64; 4];
        for i in (0..r.len() - 4).step_by(4) {
            for k in 0..4 {
                acc[k] += f64::from(a[i + k]) * f64::from(r[i + k]);
            }
        }
        let cross = acc.iter().sum::<f64>().abs();
        if cross > max_cross {
            max_cross = cross;
            peak_lag = lag;
        }
    }
    let energy = r
        .iter()
        .map(|x| f64::from(*x).powi(2))
        .sum::<f64>()
        .max(1e-18);
    let amplitude = max_cross / (energy * r.len() as f64).sqrt();
    (
        amplitude,
        amplitude / f64::from(rms(&audio[start..end])).max(1e-12),
        peak_lag as f64 / 16.,
    )
}

#[test]
#[ignore = "Plays 9.825 s of quiet speech and opens the microphone. Requires MC_PLAY_TEST_SIGNAL=1"]
fn real_room_echo() {
    assert_eq!(
        std::env::var("MC_PLAY_TEST_SIGNAL").as_deref(),
        Ok("1"),
        "Requires explicit permission to play a test signal"
    );
    let wave = test_signal();
    let stop = Arc::new(AtomicBool::new(false));
    let (tx, rx) = mpsc::sync_channel(128);
    let (fail, errors) = mpsc::sync_channel(2);
    let requested = std::env::var("MC_ROOM_MIC").unwrap_or_default();
    let input = open(Source::Microphone(&requested), tx, fail, stop.clone()).unwrap();
    let mut reference = Reference::start("", stop.clone()).unwrap();
    let mut aec = Processor::new(true);
    let mut comparison = Processor::new(false);
    let mut far = Vec::new();
    let mut raw = Vec::new();
    let mut enhanced = Vec::new();
    let mut control = Vec::new();
    input.play().unwrap();
    let start = Instant::now();
    let speaker = std::thread::spawn(move || {
        // SND_MEMORY | SND_NODEFAULT | SND_NOSTOP, synchronous for buffer lifetime.
        unsafe { PlaySoundW(wave.as_ptr(), 0, 0x0016) != 0 }
    });
    while start.elapsed() < Duration::from_millis(10200) {
        assert!(errors.try_recv().is_err(), "Device error");
        let packet = rx.recv_timeout(Duration::from_millis(500)).unwrap();
        assert!(reference
            .feed(packet.end, |x| {
                if far.is_empty() {
                    far.resize(raw.len(), 0.);
                }
                far.extend(x);
                aec.render(x)
            })
            .unwrap());
        raw.extend(&packet.samples);
        enhanced.extend(aec.capture(&packet.samples).unwrap());
        control.extend(comparison.capture(&packet.samples).unwrap());
    }
    stop.store(true, Ordering::Release);
    drop(reference);
    drop(input);
    assert!(speaker.join().unwrap(), "No playback");
    enhanced.extend(aec.flush().unwrap());
    control.extend(comparison.flush().unwrap());
    println!(
        "Seconds: loopback={:.2}, mic={:.2}",
        far.len() as f64 / 16000.,
        raw.len() as f64 / 16000.
    );
    assert!(far.len() > 9 * 16000 && raw.len() > 9 * 16000);
    let db = |v: f64| 20. * v.max(1e-12).log10();
    let mut stats = Vec::new();
    for (name, audio) in [("raw", &raw), ("control", &control), ("echo", &enhanced)] {
        let (leak, corr, lag) = projection(&far, audio);
        println!("{name}: level={:.2} dBFS, coherent={:.2} dBFS, correlation={corr:.4}, delay={lag:.2} ms",db(rms(audio) as f64),db(leak));
        stats.push((leak, corr));
    }
    assert!(
        stats[0].1 >= 0.055 && stats[1].1 >= 0.04,
        "Not enough measurable speaker leakage for a room verdict"
    );
    let gain = db(stats[1].0) - db(stats[2].0);
    println!("Additional suppression relative to NS+AGC: {gain:.2} dB");
    assert!(gain >= 3., "Insufficient reduction of playback");
}
