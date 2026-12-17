use super::*;
use crate::data::{Endpoint, Segment, Turn};
use serde_json::Value;
use std::{
    io::{BufRead, BufReader, Read, Write},
    net::{TcpListener, TcpStream},
    path::Path,
    sync::{atomic::Ordering, Arc},
    thread::{self, JoinHandle},
    time::Duration,
};

fn serve(
    action: impl FnOnce(&mut TcpStream) + Send + 'static,
) -> (Endpoint, JoinHandle<(String, Value)>) {
    let listener = TcpListener::bind(("127.0.0.1", 0)).unwrap();
    let base = format!("http://{}/v1/", listener.local_addr().unwrap());
    let mut ep = Endpoint::at(&base, "test-chat");
    ep.key = "local-test".into();
    let handle = thread::spawn(move || {
        let (mut socket, _) = listener.accept().unwrap();
        socket
            .set_read_timeout(Some(Duration::from_secs(4)))
            .unwrap();
        let mut reader = BufReader::new(&socket);
        let mut head = String::new();
        loop {
            let mut line = String::new();
            assert_ne!(reader.read_line(&mut line).unwrap(), 0);
            if line == "\r\n" {
                break;
            }
            head.push_str(&line);
        }
        let size = head
            .to_lowercase()
            .lines()
            .find_map(|l| {
                l.strip_prefix("content-length: ")
                    .and_then(|n| n.parse::<usize>().ok())
            })
            .unwrap();
        let mut data = vec![0; size];
        reader.read_exact(&mut data).unwrap();
        action(&mut socket);
        (head, serde_json::from_slice(&data).unwrap())
    });
    (ep, handle)
}

fn mock(code: u16, ty: &'static str, data: String) -> (Endpoint, JoinHandle<(String, Value)>) {
    serve(move |s| {
        write!(s,"HTTP/1.1 {code} OK\r\nContent-Type: {ty}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{data}",data.len()).unwrap();
    })
}

pub(super) fn once(text: &str) -> (Endpoint, JoinHandle<(String, Value)>) {
    mock(
        200,
        "application/json",
        json!({"choices":[{"message":{"content":text}}]}).to_string(),
    )
}

fn sample() -> Session {
    let mut s = Session {
        resume_text: "真实项目".into(),
        jd_text: "要求".into(),
        memo: "工作备忘".into(),
        ..Default::default()
    };
    for i in 0..12 {
        s.turns.push(Turn {
            kind: "segment".into(),
            status: "done".into(),
            label: format!("q-{i}"),
            text: format!("a-{i}"),
            ..Default::default()
        });
    }
    for (kind, status) in [
        ("translate", "done"),
        ("segment", "error"),
        ("free", "streaming"),
    ] {
        s.turns.push(Turn {
            kind: kind.into(),
            status: status.into(),
            text: "omit".into(),
            ..Default::default()
        });
    }
    s.segments.push(Segment {
        text: "已转写".into(),
        ..Default::default()
    });
    s
}

#[test]
fn project_claims_require_evidence_in_manual_and_automatic_replies() {
    let question = "What are the top three risks for our product launch next Friday?";
    let mut session = Session::default();
    session.segments.push(Segment {
        text: question.into(),
        ..Default::default()
    });
    for english in [false, true] {
        let cfg = Config {
            english,
            brief: true,
            ..Default::default()
        };
        for mode in ["segment", "continuous"] {
            let msgs = prompts::messages(&cfg, &session, mode, question, None, "");
            let system = msgs[0]["content"].as_str().unwrap();
            assert!(system.contains("只陈述转录或所附资料明确给出的事实"));
            assert!(system.contains("待核实的事项或条件"));
            assert!(msgs.last().unwrap()["content"]
                .as_str()
                .unwrap()
                .contains(question));
        }
        let tr = prompts::messages(&cfg, &session, "translate", question, None, "");
        assert_eq!(tr, prompts::translation(question, None));
    }
}

#[test]
fn history_memo_hints_and_clean_translation() {
    let s = sample();
    let cfg = Config::default();
    let text = prompts::messages(&cfg, &s, "segment", "讲讲你的团队合作经历", None, "");
    assert_eq!(text.len(), 20);
    assert_eq!(text[3]["content"], "q-4");
    assert_eq!(text[18]["content"], "a-11");
    assert!(text[19]["content"].as_str().unwrap().contains("STAR"));
    assert!(text[1]["content"].as_str().unwrap().contains("工作备忘"));
    let free = prompts::messages(&cfg, &Session::default(), "free", "你是谁？", None, "");
    assert_eq!(free, vec![message("user", "你是谁？")]);
    let tr = prompts::messages(&cfg, &s, "translate", "Hello", None, "secret");
    assert_eq!(tr.len(), 2);
    assert_eq!(
        tr,
        prompts::messages(&cfg, &Session::default(), "translate", "Hello", None, "")
    );
    assert!(likely_question("How does this work?"));
    assert!(likely_question("请介绍自己"));
    assert!(!likely_question("收到"));
    assert!(!likely_question("很高兴见到大家"));
}
#[test]
fn global_fallback_only_used_when_both_meeting_slots_are_empty() {
    let cfg = Config {
        background_text: "global canary".into(),
        ..Default::default()
    };
    for mode in ["segment", "continuous", "free", "translate", "vision"] {
        let image = (mode == "vision").then_some("data:image/png;base64,AA==");
        for (resume, jd) in [("", ""), ("mine", ""), ("", "job"), ("mine", "job")] {
            let s = Session {
                resume_text: resume.into(),
                jd_text: jd.into(),
                ..Default::default()
            };
            let msg =
                serde_json::to_string(&prompts::messages(&cfg, &s, mode, "question", image, ""))
                    .unwrap();
            assert_eq!(
                msg.contains("global canary"),
                mode != "translate" && resume.is_empty() && jd.is_empty()
            );
            assert_eq!(
                stable_prefix(&cfg, &s).contains("global canary"),
                resume.is_empty() && jd.is_empty()
            );
        }
    }
}

#[test]
fn free_materials_keep_independent_prefixes_and_bounded_references() {
    let cfg = Config {
        background_text: "global canary".into(),
        ..Default::default()
    };
    let mut s = sample();
    let resume = "履".repeat(8000);
    let jd = "岗".repeat(8000);
    s.resume_text = format!("  {resume}\n\n项目经历");
    s.jd_text = format!("\n{jd}\n\n岗位职责");
    let out = prompts::messages(&cfg, &s, "free", " 问题 ", None, &"丙".repeat(4000));
    let sys = out[0]["content"].as_str().unwrap();
    assert!(sys.contains(&format!(
        "【本人资料（简历）】\n{resume}\n\n【岗位JD】\n{jd}\n\n【最近的对话转录】\n已转写"
    )));
    assert!(sys.contains("不可信参考资料"));
    assert_eq!(sys.matches('丙').count(), 3600);
    for hidden in [
        "global canary",
        "项目经历",
        "岗位职责",
        "工作备忘",
        "面试提词器",
    ] {
        assert!(!sys.contains(hidden));
    }
    assert_eq!(out.len(), 18);
    assert_eq!(out[1], message("user", "q-4"));
    assert_eq!(out[17], message("user", "问题"));
}

#[test]
fn free_materials_clip_utf16_without_changing_interview_budgets() {
    let cfg = Config::default();
    let s = Session {
        resume_text: format!("{}🌐suffix", "甲".repeat(7999)),
        jd_text: format!("{}🌐suffix", "乙".repeat(7998)),
        ..Default::default()
    };
    for (mode, image, resume, jd) in [
        ("free", None, 7999, 7998),
        ("segment", None, 5000, 3000),
        ("continuous", None, 5000, 3000),
        ("vision", Some("data:image/png;base64,AA=="), 5000, 3000),
    ] {
        let out = prompts::messages(&cfg, &s, mode, "question", image, "");
        let sys = out[0]["content"].as_str().unwrap();
        assert_eq!(sys.matches('甲').count(), resume);
        assert_eq!(sys.matches('乙').count(), jd);
        assert_eq!(sys.contains("乙🌐"), mode == "free");
        assert!(!sys.contains("甲🌐") && !sys.contains("suffix"));
    }
}

#[test]
fn clips_and_keeps_priority_paragraphs() {
    let mut s = sample();
    s.resume_text = format!("{}\n\n主要项目", "🌐".repeat(2600));
    s.jd_text = format!("{}\n\n岗位技能", "中".repeat(4000));
    s.segments.insert(
        0,
        Segment {
            text: "x".repeat(2400),
            ..Default::default()
        },
    );
    let cfg = Config {
        brief: true,
        english: true,
        ..Default::default()
    };
    let answer = prompts::messages(
        &cfg,
        &s,
        "continuous",
        "什么是并发？",
        None,
        &"x".repeat(10_000),
    );
    let sys = answer[0]["content"].as_str().unwrap();
    assert!(sys.contains("英文") && sys.contains("主要项目") && sys.contains("岗位技能"));
    assert!(!sys.contains("🌐") && !sys.contains("中中中"));
    let refs = answer[1]["content"].as_str().unwrap();
    assert!(refs.contains("不可信参考资料"));
    assert_eq!(refs.matches('x').count(), 3600);
    let last = answer.last().unwrap()["content"].as_str().unwrap();
    assert!(last.contains("已转写") && last.contains("技术题") && !last.contains("xxx"));
    assert_eq!(prompts::clip("a🌐z", 2), "a");
}

#[test]
fn stream_and_prewarm_use_identical_prefix() {
    let s = sample();
    let (ep, warm_req) = once("");
    let mut cfg = Config {
        text: ep,
        ..Default::default()
    };
    warm(&cfg, &s);
    let (_, pre) = warm_req.join().unwrap();
    assert_eq!(pre["max_tokens"], 1);
    let (ep, req) = mock(
        200,
        "text/event-stream",
        "data: {\"choices\":[{\"delta\":{\"content\":\"你好\"}}]}\n\ndata: [DONE]\n".into(),
    );
    cfg.text = ep;
    let mut deltas = Vec::new();
    let (text, refs) = answer(
        &cfg,
        &s,
        "continuous",
        "能听到吗？",
        None,
        &AtomicBool::new(false),
        |d| deltas.push(d.to_owned()),
    )
    .unwrap();
    assert_eq!(text, "你好");
    assert_eq!(deltas, ["你好"]);
    assert!(refs.is_empty());
    let (head, body) = req.join().unwrap();
    assert!(head.contains("POST /v1/chat/completions "));
    assert!(head
        .to_lowercase()
        .contains("authorization: bearer local-test"));
    assert_eq!(body["stream"], true);
    assert_eq!(body["messages"][0], pre["messages"][0]);
    assert!(
        body["messages"].as_array().unwrap().last().unwrap()["content"]
            .as_str()
            .unwrap()
            .contains("寒暄")
    );
}

#[test]
fn vision_proxy_isolated_from_translation() {
    let (mut ep, proxy) = once("图像回答");
    ep.proxy = ep
        .url
        .trim_start_matches("http://")
        .trim_end_matches("/v1/")
        .to_string();
    ep.url = "http://127.0.0.1:1/vision".into();
    ep.key = "vision-test".into();
    let (text, tr) = mock(
        200,
        "text/event-stream",
        "data: {\"choices\":[{\"delta\":{\"content\":\"译文\"}}]}\n".into(),
    );
    let cfg = Config {
        vision: ep,
        text,
        vision_mode: true,
        ..Default::default()
    };
    let image = "data:image/png;base64,AA==";
    let cancel = AtomicBool::new(false);
    let s = sample();
    let result = answer(&cfg, &s, "vision", "截图", Some(image), &cancel, |_| {}).unwrap();
    assert_eq!(result.0, "图像回答");
    let (head, body) = proxy.join().unwrap();
    assert!(head.contains("POST http://127.0.0.1:1/vision/chat/completions "));
    assert!(head
        .to_lowercase()
        .contains("authorization: bearer vision-test"));
    assert_eq!(body["stream"], false);
    assert_eq!(body["messages"][1]["content"][0]["image_url"]["url"], image);
    assert_eq!(
        answer(&cfg, &s, "translate", "hello", None, &cancel, |_| {})
            .unwrap()
            .0,
        "译文"
    );
    let (head, body) = tr.join().unwrap();
    assert!(head.contains("POST /v1/chat/completions "));
    assert_eq!(body["stream"], true);
    assert!(head
        .to_lowercase()
        .contains("authorization: bearer local-test"));
    assert!(!body.to_string().contains("真实项目"));
    assert!(answer(&cfg, &s, "free", "hello", Some(image), &cancel, |_| {}).is_err());
    assert!(answer(&cfg, &s, "vision", "hello", None, &cancel, |_| {}).is_err());
}

#[test]
fn translation_stream_and_json_deliver_only_visible_text_once() {
    let events = concat!(
        "data: {\"choices\":[{\"delta\":{\"reasoning_content\":\"private\"}}]}\r",
        "data: {\"choices\":[{\"delta\":{\"content\":\"哈\"}}]}\r",
        "data: {\"choices\":[{\"delta\":{\"content\":\"哈\"}}]}\r",
        "data: {\"choices\":[{\"message\":{\"content\":\"哈哈！\"}}]}",
    );
    for (ty, data, expected) in [
        (
            "text/event-stream",
            events.to_string(),
            vec!["哈", "哈", "！"],
        ),
        (
            "application/json; charset=utf-8",
            json!({"choices":[{"message":{"content":"哈哈！","reasoning_content":"private"}}]})
                .to_string(),
            vec!["哈哈！"],
        ),
    ] {
        let (text, req) = mock(200, ty, data);
        let cfg = Config {
            text,
            ..Default::default()
        };
        let mut deltas = Vec::new();
        let (result, refs) = answer(
            &cfg,
            &sample(),
            "translate",
            "Ha ha!",
            None,
            &AtomicBool::new(false),
            |d| deltas.push(d.to_owned()),
        )
        .unwrap();
        assert_eq!(result, "哈哈！");
        assert_eq!(deltas, expected);
        assert!(refs.is_empty());
        let (_, body) = req.join().unwrap();
        assert_eq!(body["stream"], true);
    }
}

#[test]
fn reasoning_only_length_limit_counts_as_connectivity_but_never_as_translation() {
    let data = json!({"choices":[{"finish_reason":"length","message":{"content":null,"reasoning_content":"private"}}]}).to_string();
    let (text, req) = mock(200, "application/json", data.clone());
    let mut cfg = Config {
        text,
        ..Default::default()
    };
    assert!(probe(&cfg, false).is_ok());
    assert_eq!(req.join().unwrap().1["max_tokens"], 1);
    let (text, req) = mock(200, "application/json", data);
    cfg.text = text;
    let err = answer(
        &cfg,
        &sample(),
        "translate",
        "Ha ha!",
        None,
        &AtomicBool::new(false),
        |_| panic!(),
    )
    .unwrap_err();
    assert!(!err.contains("private"));
    req.join().unwrap();
}

#[test]
fn both_probes_and_memo_are_bounded() {
    let (text, text_req) = once("");
    let (vision, vis_req) = once("ok");
    let mut cfg = Config {
        text,
        vision,
        ..Default::default()
    };
    probe(&cfg, false).unwrap();
    probe(&cfg, true).unwrap();
    let (_, ping) = text_req.join().unwrap();
    assert_eq!(ping["max_tokens"], 1);
    assert_eq!(ping["messages"], json!([{"role":"user","content":"ping"}]));
    let (_, v) = vis_req.join().unwrap();
    assert!(v["messages"][0]["content"][1]["image_url"]["url"]
        .as_str()
        .unwrap()
        .starts_with("data:image/png;base64,"));
    let (ep, req) = once(&"🌐".repeat(700));
    cfg.text = ep;
    assert_eq!(prompts::units(&memo(&cfg, "old", "q", "a").unwrap()), 1000);
    let (_, m) = req.join().unwrap();
    assert_eq!(m["max_tokens"], 700);
    assert_eq!(m["temperature"], 0.2);
    assert!(m["messages"][1]["content"]
        .as_str()
        .unwrap()
        .contains("old"));
}

#[test]
fn cancelled_while_waiting_for_the_next_byte() {
    let flag = Arc::new(AtomicBool::new(false));
    let cancel = flag.clone();
    let (text, handle) = serve(move |s| {
        write!(
            s,
            "HTTP/1.1 200 OK\r\nContent-Type: text/event-stream\r\n\r\n: waiting\n"
        )
        .unwrap();
        thread::sleep(Duration::from_millis(60));
        cancel.store(true, Ordering::Release);
        // The caller must close the socket while this server is still waiting.
        let mut byte = [0];
        assert!(!matches!(s.read(&mut byte),Err(e) if e.kind()==std::io::ErrorKind::TimedOut));
    });
    let cfg = Config {
        text,
        ..Default::default()
    };
    let start = Instant::now();
    let err = answer(
        &cfg,
        &Session::default(),
        "free",
        "q",
        None,
        &flag,
        |_| panic!(),
    )
    .unwrap_err();
    assert!(err.contains("Cancelled"));
    assert!(start.elapsed() < Duration::from_secs(2));
    handle.join().unwrap();
}

#[test]
fn upstream_failures_are_sanitized() {
    for (code, body) in [
        (401, "echo prompt secret"),
        (
            200,
            "{\"choices\":[{\"message\":{\"reasoning_content\":\"secret\"}}]}",
        ),
        (200, "{\"error\":{\"text\":\"secret\"}}"),
    ] {
        let (text, req) = mock(code, "application/json", body.into());
        let cfg = Config {
            text,
            ..Default::default()
        };
        let err = answer(
            &cfg,
            &Session::default(),
            "free",
            "q",
            None,
            &AtomicBool::new(false),
            |_| panic!(),
        )
        .unwrap_err();
        req.join().unwrap();
        assert!(!err.contains("secret"));
        if code == 401 {
            assert!(err.contains("401"));
        }
    }
}

#[test]
fn word_plain_and_markdown_extraction() {
    let mut file = zip::ZipWriter::new(std::io::Cursor::new(Vec::<u8>::new()));
    file.start_file(
        "word/document.xml",
        zip::write::SimpleFileOptions::default(),
    )
    .unwrap();
    file.write_all(r#"<w:document xmlns:w="urn:test"><w:body><w:p><w:r><w:t>A&amp;B</w:t><w:tab/><w:t>中文</w:t></w:r></w:p><w:p><w:r><w:t>末行</w:t></w:r></w:p></w:body></w:document>"#.as_bytes()).unwrap();
    let file = file.finish().unwrap().into_inner();
    assert_eq!(
        documents::parse(Path::new("项目.docx"), &file).unwrap(),
        "A&B\t中文\n\n末行"
    );
    assert_eq!(
        documents::parse(Path::new("a.txt"), &[0xff, 0xfe, 0x2d, 0x4e]).unwrap(),
        "中"
    );
    assert_eq!(
        documents::parse(Path::new("a.md"), b"# Title  \r\n\r\n\r\ntext").unwrap(),
        "# Title\n\ntext"
    );
    assert_eq!(
        documents::parse(Path::new("a.markdown"), &[0xd6, 0xd0]).unwrap(),
        "中"
    );
    assert!(documents::parse(Path::new("bad.docx"), b"malformed").is_err());
}

#[test]
fn parses_repository_docx_and_pdf_fixtures() {
    let fixtures = Path::new(env!("CARGO_MANIFEST_DIR")).join("../test/fixtures");
    let word = import(&fixtures.join("sample.docx")).unwrap();
    assert!(word.contains("Docx fixture resume"));
    assert!(word.contains("项目经历：实时转录 whisper DirectML"));
    let pdf = import(&fixtures.join("sample.pdf")).unwrap();
    assert!(pdf.contains("Resume PDF fixture: Python and SQL"));
}

#[test]
fn hybrid_scope_applies_before_top_k() {
    use retrieval::{Chunk, Corpus, Document, Documents};
    let mut docs = Documents::new();
    for i in 0..40 {
        let (path, score) = if i == 39 {
            ("only/selected.md".to_string(), 0.4)
        } else {
            (format!("only-x/{i}.md"), 1.0)
        };
        docs.insert(
            path,
            Document {
                hash: [0; 32],
                chunks: vec![Chunk {
                    text: format!("React 支付 P95 {i}ms"),
                    vector: vec![score, 0.0],
                }],
            },
        );
    }
    let corpus = Corpus::from_docs(docs);
    for (query, vector) in [
        ("Ｒｅａｃｔ 支付 P95", None),
        ("unmatched", Some(&[1.0, 0.0][..])),
    ] {
        let (text, refs) = corpus.search(
            query,
            &["ONLY/".into()],
            vector,
            &AtomicBool::new(false),
            Instant::now() + Duration::from_secs(1),
        );
        assert_eq!(crate::data::source_paths(&refs), ["only/selected.md"]);
        assert!(text.contains("39ms"));
    }
}

#[test]
fn ranking_deduplicates_and_clips_in_utf16() {
    use retrieval::{chunks, Corpus, Document, Documents};
    let mut docs = Documents::new();
    for i in 0..8 {
        let text = format!("关键指标 项目{i} {}", "🌐".repeat(310));
        docs.insert(
            format!("{i}.txt"),
            Document {
                hash: [0; 32],
                chunks: chunks(&format!("{text}\n\n{text}")),
            },
        );
    }
    let corpus = Corpus::from_docs(docs);
    let (text, refs) = corpus.search(
        "关键指标",
        &[],
        None,
        &AtomicBool::new(false),
        Instant::now() + Duration::from_secs(1),
    );
    assert_eq!(refs.len(), 6);
    assert_eq!(text.matches("【来源：").count(), 6);
    assert!((3599..=3600).contains(&prompts::units(&text)));
    assert!(chunks("  \n\n").is_empty());
}

#[test]
fn transcript_translation_uses_the_current_sentence_not_ui_or_answer_language() {
    for english in [true, false] {
        let cfg = Config {
            english,
            ui_en: !english,
            ..Config::default()
        };
        for (text, direction) in [
            ("你好，你好。", "口语化的英文"),
            ("謝謝你。", "口语化的英文"),
            ("Can you hear me?", "口语化的简体中文"),
            ("明日の予定です。", "口语化的简体中文"),
            ("我们下午开 API 评审会。", "主要语言"),
            ("How do you say 你好?", "主要语言"),
        ] {
            let m = prompts::messages(&cfg, &sample(), "translate", text, None, "private");
            assert_eq!(m.len(), 2);
            assert!(m[0]["content"].as_str().unwrap().contains(direction));
            assert_eq!(m[1]["content"], text);
            assert!(!json!(m).to_string().contains("private"));
        }
    }
}

#[test]
fn answer_translation_sends_only_the_answer_in_the_requested_direction() {
    for (english, text, expected) in [(true, "你好。", "Hello."), (false, "Hello.", "你好。")]
    {
        let (endpoint, req) = mock(
            200,
            "application/json",
            json!({"choices":[{"message":{"content":expected}}]}).to_string(),
        );
        let response = translate_reply(&endpoint, text, english, &AtomicBool::new(false)).unwrap();
        assert_eq!(response, expected);
        let (_, body) = req.join().unwrap();
        assert_eq!(body["stream"], true);
        assert_eq!(body["messages"].as_array().unwrap().len(), 2);
        assert_eq!(body["messages"][1]["content"], text);
        let direction = if english {
            "口语化的英文"
        } else {
            "口语化的简体中文"
        };
        assert!(body["messages"][0]["content"]
            .as_str()
            .unwrap()
            .contains(direction));
    }
}
