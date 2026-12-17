//! Loopback-only protocol tests. No microphone, network provider, or model needed.
use super::*;
use base64::{engine::general_purpose::STANDARD, Engine as _};
use std::{
    io::{BufRead, BufReader, Read, Write},
    net::{TcpListener, TcpStream},
    time::Duration,
};
use tungstenite::{
    handshake::server::{Request, Response},
    Message,
};

fn collector(me: bool) -> (Events, Receiver<Value>) {
    let (send, events) = mpsc::channel();
    (Events { me, send }, events)
}
fn server() -> (TcpListener, String) {
    let listener = TcpListener::bind(("127.0.0.1", 0)).unwrap();
    let addr = listener.local_addr().unwrap().to_string();
    (listener, addr)
}
fn accept(listener: TcpListener) -> TcpStream {
    listener.set_nonblocking(true).unwrap();
    let deadline = Instant::now() + Duration::from_secs(5);
    let s = loop {
        if let Ok((s, _)) = listener.accept() {
            break s;
        }
        assert!(Instant::now() < deadline, "Mock client never connected");
        std::thread::sleep(Duration::from_millis(10));
    };
    s.set_nonblocking(false).unwrap();
    s.set_read_timeout(Some(Duration::from_secs(5))).unwrap();
    s.set_write_timeout(Some(Duration::from_secs(5))).unwrap();
    s
}

#[test]
fn resample_preserves_clock_and_dc() {
    for rate in [8000, 16000, 44100, 48000, 96000] {
        let mut mono = dsp::Mono::new(rate);
        let mut out = Vec::new();
        for _ in 0..rate {
            mono.push(0.5, &mut out)
        }
        assert_eq!(out.len(), 16000);
        assert!(out.iter().all(|&s| s == 0.5));
    }
    let wav = dsp::wav(&[-2., 0., 2.]);
    assert_eq!(&wav[..4], b"RIFF");
    assert_eq!(&wav[8..16], b"WAVEfmt ");
    assert_eq!(&wav[24..28], &16000u32.to_le_bytes());
    assert_eq!(&wav[40..], &[6, 0, 0, 0, 0, 128, 0, 0, 255, 127]);
}

#[test]
fn vad_keeps_onset_rejects_clicks_and_drains_last_sentence() {
    let mut vad = Vad::new();
    for i in 0..50 {
        assert!(vad.push(&[0.; 320], 20 * (1 + i)).is_none())
    }
    for i in 0..15 {
        assert!(vad.push(&[0.25; 320], 1020 + i * 20).is_none())
    }
    for i in 0..14 {
        assert!(vad.push(&[0.; 320], 1320 + i * 20).is_none())
    }
    let clip = vad.push(&[0.; 320], 1600).unwrap();
    assert_eq!((clip.start, clip.end, clip.pcm.len()), (1000, 1300, 14400));
    assert_eq!(clip.pcm[4800], 0.25);
    vad.push(&[1.; 320], 1620);
    assert!(vad.flush().is_none());
    for i in 0..15 {
        vad.push(&[0.25; 320], 1640 + i * 20);
    }
    assert_eq!(vad.flush().unwrap().pcm.len(), 4800);
    assert!(vad.flush().is_none());
    for i in 0..499 {
        assert!(vad.push(&[0.2; 320], 2000 + i * 20).is_none())
    }
    assert_eq!(vad.push(&[0.2; 320], 11980).unwrap().pcm.len(), 160000);
}

#[test]
fn local_routing_never_uses_cloud_settings() {
    let mut cfg = Config::default();
    cfg.realtime.url = "ws://example.invalid".into();
    cfg.realtime.key = "cloud key".into();
    cfg.segment = cfg.realtime.clone();
    for (id, expected) in [
        ("fun-asr-nano", Model::Nano),
        ("paraformer-zh-streaming", Model::Paraformer),
        ("moss-transcribe-diarize", Model::Moss),
    ] {
        cfg.local_model = id.into();
        let Backend::Local(model, _, name) = Backend::select(&cfg).unwrap() else {
            panic!()
        };
        assert_eq!((model, name), (expected, id.to_owned()));
    }
    cfg.backend = "local".into();
    assert!(matches!(
        Backend::select(&cfg),
        Ok(Backend::Local(Model::Whisper, ..))
    ));
    cfg.backend = "cloud-realtime".into();
    assert!(Backend::select(&cfg).is_err());
    cfg.realtime.url = "wss://example.invalid/path".into();
    assert!(Backend::select(&cfg).is_ok());
    cfg.realtime.key.clear();
    assert!(Backend::select(&cfg).is_err());
    cfg.backend = "cloud".into();
    assert!(Backend::select(&cfg).is_err());
}

fn http_request(reader: &mut BufReader<TcpStream>) -> (String, Value) {
    let mut headers = String::new();
    loop {
        let mut line = String::new();
        assert_ne!(reader.read_line(&mut line).unwrap(), 0);
        if line == "\r\n" {
            break;
        }
        headers += &line.to_ascii_lowercase();
    }
    let len = headers
        .lines()
        .find_map(|h| h.strip_prefix("content-length: "))
        .unwrap()
        .parse::<usize>()
        .unwrap();
    let mut data = vec![0u8; len];
    reader.read_exact(&mut data).unwrap();
    (headers, serde_json::from_slice(&data).unwrap())
}

#[test]
fn segmented_wav_sent_only_for_voice_and_flushes_on_stop() {
    let (listener, addr) = server();
    let mock = thread::spawn(move || {
        let mut reader = BufReader::new(accept(listener));
        let (headers, body) = http_request(&mut reader);
        assert!(headers.contains("post /v1/chat/completions http/1.1"));
        assert!(headers.contains("authorization: bearer sample-segment"));
        assert_eq!(body["model"], "mock");
        assert!(body.get("asr_options").is_none());
        let part = &body["messages"][0]["content"][0]["input_audio"];
        assert_eq!(part["format"], "wav");
        let wav = STANDARD.decode(part["data"].as_str().unwrap()).unwrap();
        assert_eq!(wav.len(), 44 + 2 * (4800 + 8000));
        let reply = r#"{"choices":[{"message":{"content":"  末句  "}}]}"#;
        write!(
            reader.get_mut(),
            "HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
            reply.len(),
            reply
        )
        .unwrap();
    });
    let mut ep = Endpoint::at(&format!("http://{addr}/v1/"), "mock");
    ep.key = "sample-segment".into();
    let mut engine = Engine::Cloud(Cloud::new(ep).unwrap());
    let (sender, blocks) = mpsc::channel();
    sender
        .send(input::Packet {
            samples: vec![0.; 32000],
            end: 2000,
        })
        .unwrap();
    sender
        .send(input::Packet {
            samples: vec![0.2; 8000],
            end: 2500,
        })
        .unwrap();
    drop(sender);
    let (events, collector) = collector(true);
    engine.listen(blocks, "auto", &events).unwrap();
    mock.join().unwrap();
    let result = collector.try_recv().unwrap();
    assert_eq!(result["text"], "末句");
    assert_eq!(result["kind"], "segment");
    assert_eq!(result["me"], true);
    assert_eq!(result["start"], 2000);
    assert_eq!(result["end"], 2500);
    assert!(collector.try_recv().is_err());
}

#[test]
#[allow(clippy::result_large_err)] // tungstenite accept_hdr requires the unboxed HTTP response.
fn realtime_gate_duplex_partial_then_final_after_stop() {
    let (listener, addr) = server();
    let mock = thread::spawn(move || {
        let mut ws = tungstenite::accept_hdr(accept(listener), |req: &Request, res: Response| {
            assert!(!req.headers().contains_key("authorization"));
            Ok(res)
        })
        .unwrap();
        let start: Value = serde_json::from_str(ws.read().unwrap().to_text().unwrap()).unwrap();
        assert_eq!(start["header"]["action"], "run-task");
        assert_eq!(start["payload"]["parameters"]["language_hints"][0], "zh");
        assert_eq!(start["payload"]["parameters"]["sample_rate"], 16000);
        assert_eq!(start["payload"]["model"], "fun-asr-nano");
        let id = &start["header"]["task_id"];
        let event =
            |name: &str| Message::text(json!({"header":{"event":name,"task_id":id}}).to_string());
        let sentence = |text: &str, end: bool| {
            Message::text(json!({"header":{"event":"result-generated","task_id":id},
            "payload":{"output":{"sentence":{"text":text,"begin_time":300,"end_time":780,"sentence_end":end}}}}).to_string())
        };
        ws.send(event("task-started")).unwrap();
        let mut samples = Vec::new();
        loop {
            let frame = ws.read().unwrap();
            if let Message::Binary(bytes) = frame {
                if samples.is_empty() {
                    ws.send(sentence("临时", false)).unwrap()
                }
                samples.extend_from_slice(&bytes);
            } else {
                let end: Value = serde_json::from_str(frame.to_text().unwrap()).unwrap();
                assert_eq!(end["header"]["action"], "finish-task");
                assert_eq!(&end["header"]["task_id"], id);
                break;
            }
        }
        assert_eq!(samples.len(), 2 * 2 * 9600);
        assert!(samples[..4800 * 2].iter().all(|s| *s == 0));
        assert_eq!(
            &samples[4800 * 2..12800 * 2],
            &dsp::pcm16(&vec![0.25; 8000])
        );
        assert!(samples[12800 * 2..].iter().all(|s| *s == 0));
        ws.send(sentence("完成", true)).unwrap();
        ws.send(event("task-finished")).unwrap();
    });
    let ep = Endpoint::at(&format!("ws://{addr}"), "fun-asr-nano");
    let mut engine = Engine::Realtime(Box::new(Realtime::new(ep, "zh".into(), true)), None);
    let (sender, blocks) = mpsc::channel();
    sender
        .send(input::Packet {
            samples: vec![0.; 16000],
            end: 5000,
        })
        .unwrap();
    sender
        .send(input::Packet {
            samples: vec![0.25; 8000],
            end: 5500,
        })
        .unwrap();
    drop(sender);
    let (events, collector) = collector(false);
    engine.listen(blocks, "zh", &events).unwrap();
    mock.join().unwrap();
    assert_eq!(collector.try_recv().unwrap()["kind"], "asrConnecting");
    assert_eq!(collector.try_recv().unwrap()["kind"], "asrConnected");
    let p = collector.try_recv().unwrap();
    assert_eq!(p["kind"], "partial");
    assert_eq!(p["me"], false);
    let last = collector.try_recv().unwrap();
    assert_eq!(last["kind"], "segment");
    assert_eq!(last["text"], "完成");
    assert_eq!(last["start"], 5000);
    assert_eq!(last["end"], 5480);
}

#[test]
fn speech_is_not_filtered_by_its_first_words() {
    let (events, queue) = collector(true);
    for text in [
        "谢谢大家",
        "谢谢大家，下面开始讨论。",
        "订阅费用怎么计算？",
        "转发到群里。",
        "Thanks for watching the dashboard today.",
    ] {
        assert!(!whisper_boilerplate(text));
        events.text(true, text, 200, 500, 100);
        let e = queue.try_recv().unwrap();
        assert_eq!(e["kind"], "segment");
        assert_eq!(e["text"], text);
    }
    assert!(whisper_boilerplate("谢谢观看。"));
    assert!(whisper_boilerplate("Thanks for watching!"));
    events.text(true, "。", 0, 800, 0);
    assert_eq!(queue.try_recv().unwrap()["kind"], "partial");
}

#[test]
fn mimo_uses_selected_language_and_rejects_empty_sample_results() {
    for lang in ["zh", "en", "auto"] {
        let (listener, addr) = server();
        let mock = thread::spawn(move || {
            let mut reader = BufReader::new(accept(listener));
            let (headers, request) = http_request(&mut reader);
            assert!(headers.starts_with("post /v1/chat/completions http/1.1"));
            assert_eq!(request["model"], "mimo-v2.5-asr");
            assert_eq!(request["asr_options"]["language"], lang);
            assert_eq!(request["stream"], false);
            let audio = &request["messages"][0]["content"][0]["input_audio"];
            assert_eq!(audio["format"], "wav");
            let bytes = STANDARD.decode(audio["data"].as_str().unwrap()).unwrap();
            assert_eq!(&bytes[..4], b"RIFF");
            let text = if lang == "auto" { "  " } else { "测试" };
            let body = json!({"choices":[{"finish_reason":"stop","index":0,
                "message":{"content":text,"role":"assistant"}}]})
            .to_string();
            write!(
                reader.get_mut(),
                "HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
                body.len(),
                body
            )
            .unwrap();
        });
        let ep = Endpoint::at(
            &format!("http://{addr}/v1/chat/completions"),
            "mimo-v2.5-asr",
        );
        let cloud = Cloud::new(ep).unwrap();
        if lang == "auto" {
            assert!(cloud.probe(lang).unwrap_err().contains("No transcript"));
        } else {
            assert_eq!(cloud.transcribe(&[0.2; 8000], lang).unwrap(), "测试");
        }
        mock.join().unwrap();
    }
}

#[test]
fn delayed_realtime_words_arrive_during_input_stall_and_before_stop() {
    let (listener, addr) = server();
    let mock = thread::spawn(move || {
        let mut ws = tungstenite::accept(accept(listener)).unwrap();
        let start: Value = serde_json::from_str(ws.read().unwrap().to_text().unwrap()).unwrap();
        let id = start["header"]["task_id"].as_str().unwrap();
        assert!(uuid::Uuid::parse_str(id).is_ok());
        assert_eq!(start["header"]["streaming"], "duplex");
        assert_eq!(start["payload"]["model"], "fun-asr-realtime");
        assert_eq!(
            start["payload"]["parameters"]["language_hints"],
            json!(["en"])
        );
        let event = |event: &str| {
            Message::text(json!({"header":{"task_id":id,"event":event},"payload":{}}).to_string())
        };
        let sentence = |task: &str, text: &str, end: bool, heartbeat: bool| {
            Message::text(
                json!({
                    "header":{"task_id":task,"event":"result-generated","attributes":{}},
                    "payload":{"output":{"sentence":{
                        "begin_time":0,"end_time":if end {Some(50)} else {None},
                        "text":text,"heartbeat":heartbeat,"sentence_end":end,
                        "sentence_id":if heartbeat {0} else {1}
                    }},"usage":null}
                })
                .to_string(),
            )
        };
        // Task::wait uses short 200 ms reads. A slow acknowledgement is
        // allowed and must not immediately end the whole recognition task.
        thread::sleep(Duration::from_millis(260));
        ws.send(event("task-started")).unwrap();
        assert_eq!(ws.read().unwrap().into_data().len(), 2 * 800);
        // Both replies come after the opportunistic socket read has timed out.
        // No more input is sent until the receiver actually sees both replies.
        thread::sleep(Duration::from_millis(120));
        ws.send(sentence("other", "wrong task", true, false))
            .unwrap();
        ws.send(sentence(id, "heartbeat", false, true)).unwrap();
        ws.send(sentence(id, "谢", false, false)).unwrap();
        thread::sleep(Duration::from_millis(160));
        ws.send(sentence(id, "谢谢大家", true, false)).unwrap();
        let finish: Value = serde_json::from_str(ws.read().unwrap().to_text().unwrap()).unwrap();
        assert_eq!(finish["header"]["action"], "finish-task");
        assert_eq!(finish["header"]["task_id"], id);
        ws.send(event("task-finished")).unwrap();
    });
    let mut ep = Endpoint::at(
        &format!("ws://{addr}/api-ws/v1/inference"),
        "fun-asr-realtime",
    );
    ep.key = "fake-stream".into();
    let (events, queue) = collector(false);
    let (tx, packets) = mpsc::channel();
    let decoder = thread::spawn(move || {
        let mut engine = Engine::Realtime(Box::new(Realtime::new(ep, "en".into(), false)), None);
        engine.listen(packets, "en", &events)
    });
    tx.send(input::Packet {
        samples: vec![0.25; 800],
        end: 5000,
    })
    .unwrap();
    let next = || queue.recv_timeout(Duration::from_secs(3)).unwrap();
    assert_eq!(next()["kind"], "asrConnecting");
    assert_eq!(next()["kind"], "asrConnected");
    let partial = next();
    assert_eq!(partial["kind"], "partial");
    assert_eq!(partial["text"], "谢");
    let final_sentence = next();
    assert_eq!(final_sentence["kind"], "segment");
    assert_eq!(final_sentence["text"], "谢谢大家");
    assert_eq!(final_sentence["end"], 5000);
    assert_eq!(final_sentence["me"], false);
    drop(tx);
    decoder.join().unwrap().unwrap();
    mock.join().unwrap();
    assert!(queue.try_recv().is_err());
}

#[test]
fn realtime_finishes_after_idle_and_reopens_for_the_next_speaker_turn() {
    let (listener, addr) = server();
    let mock = thread::spawn(move || {
        let mut last_id = String::new();
        for words in ["第一句", "第二句"] {
            let mut ws = tungstenite::accept(accept(listener.try_clone().unwrap())).unwrap();
            let start: Value = serde_json::from_str(ws.read().unwrap().to_text().unwrap()).unwrap();
            let id = start["header"]["task_id"].as_str().unwrap();
            assert_ne!(last_id, id);
            last_id = id.to_owned();
            let event = |name: &str| {
                Message::text(json!({"header":{"task_id":id,"event":name}}).to_string())
            };
            ws.send(event("task-started")).unwrap();
            let mut size = 0;
            loop {
                match ws.read().unwrap() {
                    Message::Binary(data) => size += data.len(),
                    Message::Text(data) => {
                        let finish: Value = serde_json::from_str(&data).unwrap();
                        assert_eq!(finish["header"]["action"], "finish-task");
                        assert_eq!(finish["header"]["task_id"], id);
                        break;
                    }
                    _ => panic!("unexpected packet"),
                }
            }
            assert_eq!(size, if words == "第一句" { 161_600 } else { 1600 } * 2);
            thread::sleep(Duration::from_millis(240));
            ws.send(Message::text(json!({
                "header":{"event":"result-generated","task_id":id},
                "payload":{"output":{"sentence":{"text":words,"end_time":100,"sentence_end":true}}}
            }).to_string())).unwrap();
            ws.send(event("task-finished")).unwrap();
        }
    });
    let ep = Endpoint::at(&format!("ws://{addr}"), "paraformer-realtime-v2");
    let mut stream = Realtime::new(ep, "auto".into(), false);
    let (events, queue) = collector(false);
    stream.push(&[0.3; 1600], 100, &events).unwrap();
    // Supply 10 s of silence in the stream's own clock, without a wall-clock wait.
    for i in 1..=100 {
        stream.push(&[0.; 1600], 100 + i * 100, &events).unwrap();
    }
    assert!(!stream.is_open());
    stream.push(&[0.3; 1600], 10200, &events).unwrap();
    stream.flush(&events).unwrap();
    mock.join().unwrap();
    let all: Vec<Value> = queue.try_iter().collect();
    let kinds: Vec<_> = all.iter().map(|v| v["kind"].as_str().unwrap()).collect();
    assert_eq!(
        kinds,
        [
            "asrConnecting",
            "asrConnected",
            "segment",
            "asrWaiting",
            "asrConnecting",
            "asrConnected",
            "segment"
        ]
    );
    assert_eq!(all[2]["text"], "第一句");
    assert_eq!(all[6]["text"], "第二句");
    assert_eq!(all[6]["end"], 10200);
}

#[test]
fn bailian_rejected_handshake_exposes_status_but_no_audio_or_body() {
    let (listener, addr) = server();
    let mock = thread::spawn(move || {
        let mut reader = BufReader::new(accept(listener));
        loop {
            let mut line = String::new();
            assert_ne!(reader.read_line(&mut line).unwrap(), 0);
            if line == "\r\n" {
                break;
            }
        }
        reader.get_mut().write_all(
            b"HTTP/1.1 401 Unauthorized\r\nContent-Length: 6\r\nConnection: close\r\n\r\nsecret"
        ).unwrap();
    });
    let mut ep = Endpoint::at(
        &format!("ws://{addr}/api-ws/v1/inference"),
        "fun-asr-realtime",
    );
    ep.key = "example-key".into();
    let mut stream = Realtime::new(ep, "auto".into(), false);
    let (events, queue) = collector(false);
    let error = stream.push(&[0.3; 1600], 100, &events).unwrap_err();
    mock.join().unwrap();
    assert!(error.contains("401") && error.contains("INVALID_KEY"));
    assert!(!error.contains("example-key") && !error.contains("secret"));
    assert_eq!(queue.try_recv().unwrap()["kind"], "asrConnecting");
    assert!(queue.try_recv().is_err());
    assert!(!stream.is_open());
}

#[test]
#[allow(clippy::result_large_err)] // Same mandatory accept_hdr callback signature.
fn probe_sends_only_realtime_key_no_audio_and_redacts_failure() {
    for fail in [true, false] {
        let (listener, addr) = server();
        let mock = thread::spawn(move || {
            let mut ws =
                tungstenite::accept_hdr(accept(listener), |req: &Request, res: Response| {
                    assert_eq!(req.headers()["authorization"], "Bearer fake-stream");
                    Ok(res)
                })
                .unwrap();
            let start: Value = serde_json::from_str(ws.read().unwrap().to_text().unwrap()).unwrap();
            assert!(start["payload"]["parameters"]["language_hints"].is_null());
            let msg = json!({"header":{"event":if fail{"task-failed"}else{"task-started"},"error_message":"fake-stream"}});
            ws.send(Message::text(msg.to_string())).unwrap();
            if !fail {
                assert!(ws
                    .read()
                    .unwrap()
                    .to_text()
                    .unwrap()
                    .contains("finish-task"))
            }
        });
        let mut cfg = Config {
            backend: "cloud-realtime".into(),
            ..Config::default()
        };
        cfg.realtime.url = format!("ws://{addr}");
        cfg.realtime.key = "fake-stream".into();
        cfg.text.key = "fake-text".into();
        let result = probe(&cfg);
        assert_eq!(result.is_err(), fail);
        assert!(!result.unwrap_or_else(|e| e).contains("fake-"));
        mock.join().unwrap();
    }
}

#[test]
fn independent_stop_flags_and_no_probe_for_invalid_config() {
    let stop = Arc::new(AtomicBool::new(false));
    let other = Arc::new(AtomicBool::new(false));
    let second = Capture(other.clone());
    drop(Capture(stop.clone()));
    assert!(stop.load(Ordering::Acquire));
    assert!(!other.load(Ordering::Acquire));
    drop(second);
    let cfg = Config {
        backend: "invalid".into(),
        ..Config::default()
    };
    assert!(start(cfg, false, mpsc::channel().0).is_err());
}

#[test]
fn failed_input_never_loads_model_or_connects() {
    let (events, replies) = collector(false);
    let stop = Arc::new(AtomicBool::new(false));
    let backend = Backend::Local(Model::Nano, "missing.exe".into(), "fun-asr-nano".into());
    let result = run(backend, "auto", &events, &stop, |_, _| {
        Err("unplugged".into())
    });
    assert_eq!(result.unwrap_err(), "unplugged");
    assert!(stop.load(Ordering::Acquire));
    assert!(replies.try_recv().is_err());
}

#[test]
fn silent_input_does_not_open_any_cloud_connection() {
    for streaming in [true, false] {
        let (listener, addr) = server();
        let backend = if streaming {
            Backend::Streaming(Endpoint::at(&format!("ws://{addr}"), "mock"))
        } else {
            Backend::Segmented(Endpoint::at(&format!("http://{addr}"), "mock"))
        };
        let (events, replies) = collector(false);
        let stop = Arc::new(AtomicBool::new(false));
        run(backend, "auto", &events, &stop, |tx, ready| {
            ready.send(()).unwrap();
            tx.send(input::Packet {
                samples: vec![0.; 32_000],
                end: now(),
            })
            .unwrap();
            Ok(false)
        })
        .unwrap();
        listener.set_nonblocking(true).unwrap();
        assert_eq!(
            listener.accept().unwrap_err().kind(),
            std::io::ErrorKind::WouldBlock
        );
        assert!(replies.try_recv().is_err());
    }
}

#[test]
fn segment_probe_uses_the_fixture_and_redacts_http_errors() {
    let (listener, addr) = server();
    let mock = thread::spawn(move || {
        let mut reader = BufReader::new(accept(listener));
        let (headers, body) = http_request(&mut reader);
        assert!(headers.contains("authorization: bearer fake-segment"));
        assert!(!headers.contains("fake-stream"));
        let data = body["messages"][0]["content"][0]["input_audio"]["data"]
            .as_str()
            .unwrap();
        assert_eq!(
            STANDARD.decode(data).unwrap(),
            include_bytes!("../../../resources/test-audio/asr-test-en.wav")
        );
        write!(reader.get_mut(),"HTTP/1.1 401 Unauthorized\r\nContent-Length: 12\r\nConnection: close\r\n\r\nfake-segment").unwrap();
    });
    let mut cfg = Config {
        backend: "cloud".into(),
        language: "en".into(),
        ..Config::default()
    };
    cfg.segment.url = format!("http://{addr}/v1");
    cfg.segment.key = "fake-segment".into();
    cfg.realtime.key = "fake-stream".into();
    let error = probe(&cfg).unwrap_err();
    assert!(error.contains("401"));
    assert!(!error.contains("fake-"));
    mock.join().unwrap();
}

#[test]
fn whisper_auto_language_is_sticky_only_inside_its_own_stream() {
    let mut mic = WhisperLanguage("zh");
    let loopback = WhisperLanguage("zh");
    assert_eq!(mic.fixed("auto", false, 19199), Some("zh"));
    let detect = mic.fixed("auto", false, 19200);
    assert_eq!(detect, None);
    mic.observe(detect, "en");
    assert_eq!(mic.fixed("auto", true, 48000), Some("en"));
    assert_eq!(mic.fixed("auto", false, 1200), Some("en"));
    assert_eq!(loopback.fixed("auto", true, 48000), Some("zh"));
    let explicit = mic.fixed("chinese", false, 48000);
    assert_eq!(explicit, Some("zh"));
    mic.observe(explicit, "zh");
    assert_eq!(mic.0, "en");
    mic.observe(None, "invalid");
    assert_eq!(mic.0, "en");
    assert_eq!(loopback.fixed("en", true, 300), Some("en"));
}

#[test]
#[ignore = "Requires a cached multilingual faster-whisper model"]
fn cached_whisper_auto_routes_english_and_chinese() {
    let stop = Arc::new(AtomicBool::new(false));
    let host = Host::acquire(Model::Whisper, "", &stop).unwrap();
    let mut history = WhisperLanguage("zh");
    let en: &[u8] = include_bytes!("../../../resources/test-audio/asr-test-en.wav");
    let zh: &[u8] = include_bytes!("../../../resources/test-audio/asr-test-zh.wav");
    for (expected, clip) in [("en", en), ("zh", zh)] {
        let at = clip.windows(4).position(|tag| tag == b"data").unwrap() + 8;
        let len = u32::from_le_bytes(clip[at - 4..at].try_into().unwrap()) as usize;
        let samples: Vec<_> = clip[at..at + len]
            .chunks_exact(2)
            .map(|s| i16::from_le_bytes([s[0], s[1]]) as f32 / 32768.)
            .collect();
        let text = host
            .transcribe(&samples, "auto", false, &mut history)
            .unwrap()
            .unwrap();
        println!("Whisper auto {} -> {}, text={}", expected, history.0, text);
        assert!(!text.trim().is_empty());
        assert_eq!(history.0, expected);
    }
}

/// Set MC_TEST_LOCAL_MODEL to one of the settings IDs, or "whisper" with
/// MC_WHISPER_MODEL pointing to a local faster-whisper model directory.
#[test]
#[ignore = "Requires a populated local model cache and Python runtime"]
fn cached_local_model_recognizes_bundled_speech() {
    let model =
        std::env::var("MC_TEST_LOCAL_MODEL").unwrap_or_else(|_| "paraformer-zh-streaming".into());
    let cfg = Config {
        backend: if model == "whisper" {
            "local"
        } else {
            "local-realtime"
        }
        .into(),
        local_model: model.clone(),
        language: "zh".into(),
        ..Config::default()
    };
    let clip = include_bytes!("../../../resources/test-audio/asr-test-zh.wav");
    let at = clip.windows(4).position(|tag| tag == b"data").unwrap() + 8;
    let len = u32::from_le_bytes(clip[at - 4..at].try_into().unwrap()) as usize;
    let samples: Vec<_> = clip[at..at + len]
        .chunks_exact(2)
        .map(|s| i16::from_le_bytes([s[0], s[1]]) as f32 / 32768.)
        .collect();
    assert_eq!(samples.len(), 22080);
    let (events, queue) = collector(false);
    let stop = Arc::new(AtomicBool::new(false));
    let start = Instant::now();
    // Supply the whole utterance before model loading, then close the
    // synthetic source. Exercise cold-start buffering and the final flush.
    run(
        Backend::select(&cfg).unwrap(),
        &cfg.language,
        &events,
        &stop,
        |tx, ready| {
            let epoch = now() - 1380;
            for (i, block) in samples.chunks(1600).enumerate() {
                tx.send(input::Packet {
                    samples: block.to_vec(),
                    end: epoch + i as u64 * 100 + block.len() as u64 / 16,
                })
                .unwrap();
            }
            ready.send(()).unwrap();
            stop.store(true, Ordering::Release);
            Ok(true)
        },
    )
    .unwrap();
    let replies: Vec<_> = queue.try_iter().collect();
    println!(
        "local model={model} elapsed={:?} events={replies:?}",
        start.elapsed()
    );
    assert!(replies.iter().any(
        |e| e["kind"] == "segment" && e["text"].as_str().is_some_and(|s| !s.trim().is_empty())
    ));
}
