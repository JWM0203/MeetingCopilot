use super::*;
use serde_json::{json, Value};
use std::{
    collections::{HashMap, VecDeque},
    sync::{
        atomic::{AtomicBool, Ordering},
        mpsc::{channel, Receiver, Sender},
        Arc,
    },
    thread,
};
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Page {
    Look,
    Audio,
    Model,
    Files,
    Other,
    Help,
}
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Menu {
    Sessions,
    More,
    Add,
    Size,
    Opacity,
    History,
    Privacy,
}
#[derive(Default)]
pub struct Input {
    pub stream: Option<asr::Capture>,
    pub seq: u64,
    pub frames: u64,
    pub level: f32,
    pub partial: String,
    pub started: bool,
    pub info: String,
    pub stopping: bool,
    pub stamp: u64,
    pub origin: String,
}
impl Input {
    pub fn active(&self) -> bool {
        self.stream.is_some() || self.started
    }
}
pub struct Desk {
    pub cfg: Config,
    pub draft: Config,
    pub book: Book,
    pub hwnd: isize,
    pub desktop: Option<platform::Desktop>,
    pub protected: Option<bool>,
    pub quitting: bool,
    pub demo: bool,
    pub record: Option<showcase::Recording>,
    pub menu: Option<Menu>,
    pub page: Option<Page>,
    pub focus: bool,
    pub hidden: bool,
    pub inputs: [Input; 2],
    pub prompt: String,
    pub chosen: Option<u64>,
    pub range: Option<((u64, usize), (u64, usize))>,
    pub cursor: Option<usize>,
    pub double: bool,
    pub notice: String,
    pub expires: u64,
    pub undo: Option<(usize, Session)>,
    pub rename: Option<String>,
    pub active: HashMap<String, Arc<AtomicBool>>,
    pub docs: Vec<String>,
    pub library_info: String,
    pub devices: Vec<String>,
    pub dirty: u64,
    pub stats: [u64; 2],
    pub tx: Sender<Value>,
    pub rx: Receiver<Value>,
    pub auto: Option<(String, u64, u64)>,
    pub memo: HashMap<String, VecDeque<(String, String)>>,
    pub warm_at: u64,
    pub new_prompt: bool,
    pub shot_busy: bool,
    pub confirming: Option<&'static str>,
    pub scroll_answer: bool,
    pub probe_busy: bool,
    pub glass: Option<bool>,
    pub check_at: u64,
    pub begin: u64,
    pub demo_n: usize,
    pub scroll_end: bool,
    pub settings_message: String,
    pub index_seq: u64,
    pub launch_protection: bool,
    pub probe_seq: u64,
    pub checked: Option<(usize, Config)>,
}
pub fn s(v: &Value, k: &str) -> String {
    v[k].as_str().unwrap_or_default().to_owned()
}
fn n(v: &Value, k: &str) -> u64 {
    v[k].as_u64().unwrap_or_default()
}
pub fn enqueue(tx: &Sender<Value>, v: Value) {
    let _ = tx.send(v);
}
fn tell(tx: &Sender<Value>, m: &str) {
    enqueue(tx, json!({"kind":"notice","message":m}))
}
impl Desk {
    pub fn new(
        cc: &eframe::CreationContext<'_>,
        cfg: Config,
        book: Book,
        demo: bool,
        record: Option<showcase::Recording>,
    ) -> Self {
        let hwnd = match cc.window_handle().unwrap().as_raw() {
            RawWindowHandle::Win32(w) => w.hwnd.get(),
            _ => unreachable!(),
        };
        Self::from_window(hwnd, cfg, book, demo, record)
    }
    fn from_window(
        hwnd: isize,
        mut cfg: Config,
        mut book: Book,
        demo: bool,
        record: Option<showcase::Recording>,
    ) -> Self {
        if demo {
            showcase::sample(&mut cfg, &mut book)
        }
        let protected = if demo {
            Some(false)
        } else {
            platform::protect(hwnd, cfg.stealth).ok()
        };
        let desktop = (!demo).then(|| platform::Desktop::new(hwnd, &cfg.toggle, &cfg.shot));
        let (tx, rx) = channel();
        let first = !cfg.setup;
        let mut desk = Self {
            launch_protection: cfg.stealth,
            checked: None,
            probe_seq: 0,
            draft: cfg.clone(),
            cfg,
            book,
            hwnd,
            desktop,
            protected,
            demo,
            record,
            menu: None,
            page: first.then_some(Page::Model),
            inputs: Default::default(),
            focus: false,
            hidden: false,
            prompt: String::new(),
            chosen: None,
            range: None,
            cursor: None,
            double: false,
            notice: String::new(),
            expires: 0,
            undo: None,
            rename: None,
            active: Default::default(),
            docs: vec![],
            library_info: String::new(),
            devices: vec![],
            dirty: 0,
            stats: [0, 0],
            tx,
            rx,
            auto: None,
            memo: Default::default(),
            warm_at: 0,
            new_prompt: false,
            shot_busy: false,
            confirming: None,
            scroll_answer: true,
            probe_busy: false,
            quitting: false,
            glass: None,
            check_at: now() + 2000,
            begin: now(),
            demo_n: 0,
            scroll_end: true,
            settings_message: String::new(),
            index_seq: 0,
        };
        if demo {
            desk.inputs[0].started = true;
            desk.inputs[1].started = true;
            desk.chosen = Some(5)
        }
        if !demo && !desk.cfg.root.is_empty() {
            desk.scan(false)
        }
        desk
    }
    pub fn t<'a>(&self, zh: &'a str, en: &'a str) -> &'a str {
        if self.view().ui_en {
            en
        } else {
            zh
        }
    }
    pub fn view(&self) -> &Config {
        if self.page.is_some() {
            &self.draft
        } else {
            &self.cfg
        }
    }
    pub fn protection_warning(&self) -> bool {
        !self.demo && self.protected != Some(self.launch_protection)
    }
    pub fn note(&mut self, msg: impl Into<String>) {
        self.notice = msg.into();
        self.expires = now() + 4600;
    }
    pub fn mark(&mut self) {
        if self.dirty == 0 {
            self.dirty = now() + 400
        }
    }
    pub fn flush(&mut self) {
        if self.dirty == 0 || self.demo {
            return;
        }
        if self.book.save().is_err() {
            self.note("会话未保存，请检查写入权限 · Save failed");
            self.dirty = now() + 6000
        } else {
            self.dirty = 0
        }
    }
    pub fn save_cfg(&mut self, c: Config) -> bool {
        if !self.demo && c.save().is_err() {
            self.note("配置保存失败，已保留旧设置 · Save failed");
            return false;
        }
        self.cfg = c;
        true
    }
    pub fn page(&mut self, p: Page) {
        if self.page.is_none() {
            self.draft = self.cfg.clone()
        }
        self.menu = None;
        self.page = Some(p);
        self.settings_message.clear();
        if p == Page::Audio && !self.demo {
            self.devices = asr::devices()
        }
    }
    pub fn close_page(&mut self) {
        self.checked = None;
        self.probe_seq += 1;
        self.probe_busy = false;
        self.page = None;
        self.draft = self.cfg.clone();
        self.settings_message.clear();
    }
    pub fn apply(&mut self) {
        let old = self.cfg.clone();
        let mut cfg = self.draft.normalized();
        cfg.setup = true;
        if cfg.toggle.eq_ignore_ascii_case(&cfg.shot) && !cfg.toggle.is_empty() {
            self.note("快捷键重复 · Shortcut conflict");
            return;
        }
        if !self.demo && cfg.launch != old.launch {
            if let Err(m) = platform::auto_launch(cfg.launch) {
                self.note(m);
                return;
            }
        }
        if !self.save_cfg(cfg.clone()) {
            if !self.demo && cfg.launch != old.launch {
                let _ = platform::auto_launch(old.launch);
            }
            return;
        }
        if !self.demo && (old.toggle != cfg.toggle || old.shot != cfg.shot) {
            self.desktop.take();
            self.desktop = Some(platform::Desktop::new(self.hwnd, &cfg.toggle, &cfg.shot));
        }
        if old.root != cfg.root {
            if !self.demo {
                ai::disable()
            }
            self.docs.clear();
            self.index_seq += 1;
            self.library_info.clear();
            for item in &mut self.book.sessions {
                item.rag = false;
                item.paths.clear()
            }
            self.mark();
            if !cfg.root.is_empty() {
                self.scan(false)
            }
        }
        for i in 0..2 {
            if !old.same_route(&cfg, i == 1) && self.inputs[i].active() {
                self.capture(i);
                self.note("输入配置已更改，请手动重新开启 · Restart input to apply")
            }
        }
        self.close_page()
    }
    pub fn capture(&mut self, i: usize) {
        if self.quitting && !self.inputs[i].active() {
            return;
        }
        if !self.inputs[i].active()
            && self.page.is_some()
            && !self.cfg.same_route(&self.draft, i == 1)
        {
            self.note(self.t(
                "请先保存音频和识别设置，再开启输入。",
                "Save audio and ASR changes before starting.",
            ));
            return;
        }
        let inp = &mut self.inputs[i];
        if inp.active() {
            inp.stopping = !self.demo;
            inp.stamp = now();
            inp.origin = self.book.current_id.clone();
            inp.started = false;
            inp.partial.clear();
            inp.info.clear();
            inp.level = 0.;
            inp.stream.take();
            if i == 0 {
                self.auto = None;
                self.warm_at = 0
            }
            return;
        }
        if self.demo {
            inp.started = true;
            return;
        }
        if inp.stopping {
            self.note("正在结束上一段音频 · Finishing input");
            return;
        }
        let (out, events) = channel();
        let seq = inp.seq + 1;
        match asr::start(self.cfg.clone(), i == 1, out) {
            Ok(cap) => {
                *inp = Input {
                    seq,
                    stream: Some(cap),
                    stamp: now(),
                    info: "…".into(),
                    ..Default::default()
                };
                let tx = self.tx.clone();
                thread::spawn(move || {
                    for mut e in events {
                        e["seq"] = json!(seq);
                        e["me"] = json!(i == 1);
                        if tx.send(e).is_err() {
                            return;
                        }
                    }
                    enqueue(&tx, json!({"kind":"audioStopped","seq":seq,"me":i==1}));
                });
                if i == 0 {
                    self.begin = now();
                    self.warm()
                }
            }
            Err(e) => self.note(e),
        }
    }
    pub fn warm(&mut self) {
        if self.demo || self.cfg.text.key.is_empty() || self.cfg.vision_mode {
            return;
        }
        let s = self.book.active();
        if s.resume_text.is_empty() && s.jd_text.is_empty() {
            return;
        }
        self.warm_at = now() + 240_000;
        let (cfg, s) = (self.cfg.clone(), s.clone());
        thread::spawn(move || ai::warm(&cfg, &s));
    }
    pub fn change(&mut self, i: usize) {
        self.book.current_id = self.book.sessions[i].id.clone();
        self.chosen = None;
        self.range = None;
        self.prompt.clear();
        self.auto = None;
        self.cursor = None;
        self.scroll_end = true;
        self.scroll_answer = true;
        self.menu = None;
        self.rename = None;
        self.mark();
        if self.inputs[0].started {
            self.warm()
        }
    }
    pub fn add(&mut self) {
        let name = format!(
            "{} {}",
            self.t("会议", "Meeting"),
            self.book.sessions.len() + 1
        );
        self.book.add(Session::new(&name));
        self.change(0);
        self.rename = Some(name)
    }
    pub fn clear(&mut self, what: &str) {
        let i = self.book.index();
        let sid = self.book.current_id.clone();
        if what != "transcript" {
            for t in &mut self.book.sessions[i].turns {
                if let Some(cancel) = self.active.remove(&t.id) {
                    cancel.store(true, Ordering::Release);
                    t.status = "error".into();
                    t.error = "已取消 · Cancelled".into()
                }
            }
            self.memo.remove(&sid);
        }
        match what {
            "delete" => {
                self.undo = Some((i, self.book.sessions.remove(i)));
                if self.book.sessions.is_empty() {
                    self.book.add(Session::new(self.t("新会议", "New meeting")))
                }
                self.change(i.min(self.book.sessions.len() - 1))
            }
            "transcript" => {
                self.book.edit().segments.clear();
                self.chosen = None;
                self.range = None;
                self.auto = None
            }
            _ => {
                self.book.edit().turns.clear();
                self.book.edit().memo.clear();
                self.cursor = None
            }
        }
        self.mark()
    }
    pub fn restore(&mut self) {
        if let Some((i, item)) = self.undo.take() {
            let at = i.min(self.book.sessions.len());
            self.book.sessions.insert(at, item);
            self.change(at)
        }
    }
    pub fn ask(&mut self, mode: &str, q: String) {
        self.submit(self.book.current_id.clone(), mode.into(), q, None)
    }
    pub fn quit(&mut self, ctx: &egui::Context) {
        if self.demo || self.quitting || !self.inputs.iter().any(|a| a.active() || a.stopping) {
            ctx.send_viewport_cmd(Cmd::Close);
            return;
        }
        self.quitting = true;
        self.menu = None;
        self.auto = None;
        for i in 0..2 {
            if self.inputs[i].active() {
                self.capture(i);
            }
        }
        self.note(self.t("正在保存最后一段转写…", "Finishing the last transcript…"));
    }
    fn submit(&mut self, sid: String, kind: String, q: String, image: Option<String>) {
        if self.quitting || q.trim().is_empty() {
            return;
        }
        let Some(index) = self.book.sessions.iter().position(|s| s.id == sid) else {
            return;
        };
        if self.demo {
            self.book.sessions[index].turns.push(showcase::reply(
                &q,
                self.cfg.english,
                self.cfg.brief,
            ));
            self.cursor = None;
            self.scroll_answer = true;
            return;
        }
        if !(if kind == "vision" || self.cfg.vision_mode {
            &self.cfg.vision
        } else {
            &self.cfg.text
        })
        .ready()
        {
            self.page(Page::Model);
            self.note("请配置回答模型 · Configure an answer model");
            return;
        }
        let id = uid();
        if !self.book.sessions[index].titled
            && matches!(kind.as_str(), "segment" | "free" | "vision")
        {
            let item = &mut self.book.sessions[index];
            item.name = short(&q.split_whitespace().collect::<Vec<_>>().join(" "), 14);
            item.titled = true;
        }
        let cfg = self.cfg.clone();
        let session = self.book.sessions[index].clone();
        let cancel = Arc::new(AtomicBool::new(false));
        self.active.insert(id.clone(), cancel.clone());
        self.book.sessions[index].turns.push(Turn {
            id: id.clone(),
            label: q.clone(),
            status: "streaming".into(),
            kind: kind.clone(),
            ..Default::default()
        });
        if sid == self.book.current_id {
            self.cursor = None;
            self.scroll_answer = true
        }
        self.mark();
        let tx = self.tx.clone();
        thread::spawn(move || {
            let result = ai::answer(
                &cfg,
                &session,
                &kind,
                &q,
                image.as_deref(),
                &cancel,
                |delta| {
                    if !cancel.load(Ordering::Acquire) {
                        enqueue(&tx, json!({"kind":"delta","id":id,"sid":sid,"text":delta}))
                    }
                },
            );
            if !cancel.load(Ordering::Acquire) {
                enqueue(
                    &tx,
                    match result {
                        Ok((text, sources)) => {
                            json!({"kind":"answer","id":id,"sid":sid,"text":text,"sources":sources})
                        }
                        Err(m) => json!({"kind":"error","id":id,"sid":sid,"error":m}),
                    },
                )
            }
        });
    }
    pub fn cancel(&mut self, id: &str) {
        if let Some(c) = self.active.remove(id) {
            c.store(true, Ordering::Release)
        }
        if let Some(t) = self.book.edit().turns.iter_mut().find(|t| t.id == id) {
            t.status = "error".into();
            t.error = "已取消 · Cancelled".into()
        }
        self.mark()
    }
    fn summarize(&self, sid: &str) {
        let Some((q, a)) = self.memo.get(sid).and_then(|m| m.front()).cloned() else {
            return;
        };
        let Some(sess) = self.book.sessions.iter().find(|s| s.id == sid) else {
            return;
        };
        let (old, sid, tx, cfg) = (
            sess.memo.clone(),
            sid.to_owned(),
            self.tx.clone(),
            self.cfg.clone(),
        );
        thread::spawn(move || {
            let text = ai::memo(&cfg, &old, &q, &a).unwrap_or_default();
            enqueue(&tx, json!({"kind":"memo","sid":sid,"text":text}))
        });
    }
    pub fn translate(&mut self, id: u64) {
        let Some(line) = self.book.edit().segments.iter_mut().find(|l| l.id == id) else {
            return;
        };
        if line.translating {
            return;
        }
        if !line.translation.is_empty() {
            line.translation.clear();
            self.mark();
            return;
        }
        if self.demo {
            line.translation = showcase::translation(id).into();
            return;
        }
        if !self.cfg.text.ready() {
            self.page(Page::Model);
            self.note("请配置文本模型 · Configure a text model");
            return;
        }
        line.translating = true;
        let original = line.text.clone();
        let (cfg, session, tx) = (
            self.cfg.clone(),
            self.book.active().clone(),
            self.tx.clone(),
        );
        thread::spawn(move || {
            let r = ai::answer(
                &cfg,
                &session,
                "translate",
                &original,
                None,
                &AtomicBool::new(false),
                |_| {},
            );
            enqueue(
                &tx,
                json!({"kind":"translation","sid":session.id,"id":id,"original":original,"text":r.map(|v|v.0).unwrap_or_default()}),
            )
        });
    }
    pub fn scan(&mut self, rebuild: bool) {
        if self.demo || self.cfg.root.is_empty() {
            return;
        }
        self.index_seq += 1;
        let (tx, cfg, seq) = (self.tx.clone(), self.cfg.clone(), self.index_seq);
        self.library_info = "正在索引… · Indexing".into();
        thread::spawn(move || {
            let result = ai::index(&cfg, rebuild);
            let (dense, skipped) = ai::index_status();
            enqueue(
                &tx,
                match result {
                    Ok(docs) => {
                        json!({"kind":"index","seq":seq,"docs":docs,"dense":dense,"skipped":skipped})
                    }
                    Err(e) => json!({"kind":"index","seq":seq,"error":e}),
                },
            )
        });
    }
    pub fn probe(&mut self, index: usize) {
        if self.probe_busy || self.demo {
            return;
        }
        self.probe_busy = true;
        self.settings_message = "正在测试… · Testing".into();
        self.probe_seq += 1;
        self.checked = Some((index, self.draft.clone()));
        let (tx, cfg, seq) = (self.tx.clone(), self.draft.normalized(), self.probe_seq);
        thread::spawn(move || {
            let result = if index == 0 {
                asr::probe(&cfg)
            } else {
                ai::probe(&cfg, index == 2)
            };
            enqueue(
                &tx,
                json!({"kind":"probe","seq":seq,"message":result.unwrap_or_else(|e|e)}),
            )
        });
    }
    pub fn import(&mut self, slot: &str) {
        if self.demo {
            return;
        }
        let (tx, sid, slot) = (
            self.tx.clone(),
            self.book.current_id.clone(),
            slot.to_owned(),
        );
        thread::spawn(move || {
            let dialog = rfd::FileDialog::new();
            if slot == "root" {
                if let Some(p) = dialog.pick_folder() {
                    enqueue(&tx, json!({"kind":"root","path":p}))
                }
            } else if slot == "sessions" {
                if let Some(p) = dialog.add_filter("MeetingCopilot", &["json"]).pick_file() {
                    match std::fs::read(p).and_then(|b| Book::parse(&b)) {
                        Ok(mut old) => {
                            for s in &mut old.sessions {
                                s.id = uid();
                                s.rag = false;
                                s.paths.clear()
                            }
                            enqueue(&tx, json!({"kind":"migrate","sessions":old.sessions}))
                        }
                        Err(_) => tell(&tx, "无法导入会话 · Invalid sessions file"),
                    }
                }
            } else if let Some(path) = dialog
                .add_filter("Documents", &["txt", "md", "markdown", "pdf", "docx"])
                .pick_file()
            {
                match ai::import(&path) {
                    Ok(text) if !text.trim().is_empty() => enqueue(
                        &tx,
                        json!({"kind":"material","sid":sid,"slot":slot,"name":path.file_name().unwrap().to_string_lossy(),"text":text}),
                    ),
                    _ => tell(&tx, "文档为空或无法读取 · No readable text"),
                }
            }
        });
    }
    pub fn export(&self) {
        let text = self.book.active().export();
        let tx = self.tx.clone();
        thread::spawn(move || {
            if let Some(path) = rfd::FileDialog::new()
                .set_file_name("MeetingCopilot.txt")
                .save_file()
            {
                tell(
                    &tx,
                    if std::fs::write(path, text).is_ok() {
                        "已导出 · Exported"
                    } else {
                        "导出失败 · Export failed"
                    },
                )
            }
        });
    }
    pub fn shot(&mut self) {
        if self.demo {
            self.ask("vision", "解读示例截图".into());
            return;
        }
        if !self.cfg.vision.ready() {
            self.page(Page::Model);
            self.note("请配置视觉模型 · Configure a vision model");
            return;
        }
        if self.shot_busy {
            return;
        }
        self.shot_busy = true;
        self.menu = None;
        let (tx, sid, q) = (
            self.tx.clone(),
            self.book.current_id.clone(),
            self.prompt.clone(),
        );
        thread::spawn(move || {
            let e = match platform::select_region() {
                Ok(Some(img)) => json!({"kind":"shot","sid":sid,"q":q,"image":img}),
                Ok(None) => json!({"kind":"shot"}),
                Err(e) => json!({"kind":"shot","error":e}),
            };
            enqueue(&tx, e)
        });
    }
    pub fn poll(&mut self) {
        let t = now();
        if !self.demo && t >= self.check_at {
            self.protected = platform::protected(self.hwnd);
            self.check_at = t + 2000;
        }
        if self.dirty > 0 && t > self.dirty {
            self.flush()
        }
        if self.warm_at > 0 && t > self.warm_at {
            self.warm_at = 0;
            self.warm()
        }
        for _ in 0..256 {
            match self.rx.try_recv() {
                Ok(v) => self.event(v),
                Err(_) => break,
            }
        }
        if let Some((sid, id, when)) = &self.auto {
            if *when <= t {
                let q = self
                    .book
                    .active()
                    .segments
                    .last()
                    .filter(|l| {
                        !l.me && l.id == *id && self.cfg.continuous && sid == &self.book.current_id
                    })
                    .map(|l| l.text.clone());
                self.auto = None;
                if let Some(q) = q {
                    self.ask("continuous", q)
                }
            }
        }
        for input in &mut self.inputs {
            let max_wait = if self.quitting { 60_000 } else { 6500 };
            if input.stopping && t > input.stamp + max_wait {
                input.stopping = false
            }
        }
    }
    pub fn event(&mut self, v: Value) {
        let kind = s(&v, "kind");
        let sid = s(&v, "sid");
        let text = s(&v, "text");
        let index = self.book.sessions.iter().position(|sess| sess.id == sid);
        match kind.as_str() {
            "notice" => self.note(s(&v, "message")),
            "probe" if self.probe_seq == n(&v, "seq") => {
                self.probe_busy = false;
                self.settings_message = s(&v, "message")
            }
            "root" => {
                if self.page == Some(Page::Files) {
                    self.draft.root = s(&v, "path")
                }
            }
            "migrate" => {
                if let Ok(list) = serde_json::from_value::<Vec<Session>>(v["sessions"].clone()) {
                    for item in list {
                        self.book.add(item)
                    }
                    self.change(0);
                    self.note("会话副本已导入 · Imported copies")
                }
            }
            "index" if self.index_seq == n(&v, "seq") => {
                self.docs = serde_json::from_value(v["docs"].clone()).unwrap_or_default();
                let mode = if v["dense"] == true {
                    "E5"
                } else {
                    self.t("关键词检索", "Keyword search")
                };
                self.library_info = if v["error"].is_string() {
                    s(&v, "error")
                } else {
                    format!(
                        "{mode} · {} {} · {} {}",
                        self.docs.len(),
                        self.t("份文档", "documents"),
                        self.t("跳过", "Skipped"),
                        n(&v, "skipped")
                    )
                }
            }
            "shot" => {
                self.shot_busy = false;
                if v["image"].is_string() {
                    let mut q = s(&v, "q");
                    if self.book.current_id == sid && self.prompt == q {
                        self.prompt.clear()
                    }
                    if q.trim().is_empty() {
                        q = self.t("解读当前截图", "Explain the screenshot").into()
                    }
                    self.submit(sid, "vision".into(), q, Some(s(&v, "image")))
                } else if v["error"].is_string() {
                    self.note(s(&v, "error"))
                }
            }
            "material" => {
                if let Some(i) = index {
                    let sess = &mut self.book.sessions[i];
                    if v["slot"] == "jd" {
                        sess.jd_name = s(&v, "name");
                        sess.jd_text = text
                    } else {
                        sess.resume_name = s(&v, "name");
                        sess.resume_text = text
                    }
                    self.mark()
                }
            }
            "memo" => {
                if let Some(i) = index {
                    if let Some(q) = self.memo.get_mut(&sid) {
                        if q.pop_front().is_some() && !text.is_empty() {
                            self.book.sessions[i].memo = text;
                            self.mark()
                        }
                        self.summarize(&sid)
                    }
                }
            }
            "delta" | "answer" | "error" => {
                if let Some(i) = index {
                    let id = s(&v, "id");
                    if !self.active.contains_key(&id) {
                        return;
                    }
                    let Some(turn) = self.book.sessions[i].turns.iter_mut().find(|t| t.id == id)
                    else {
                        return;
                    };
                    if kind == "delta" {
                        turn.text.push_str(&text);
                        return;
                    }
                    self.active.remove(&id);
                    if kind == "error" {
                        turn.status = kind;
                        turn.error = s(&v, "error")
                    } else {
                        turn.status = "done".into();
                        turn.text = text;
                        turn.sources =
                            serde_json::from_value(v["sources"].clone()).unwrap_or_default();
                        if turn.kind != "vision"
                            && turn.kind != "translate"
                            && !self.cfg.text.key.is_empty()
                        {
                            let q = self.memo.entry(sid.clone()).or_default();
                            q.push_back((turn.label.clone(), turn.text.clone()));
                            if q.len() == 1 {
                                self.summarize(&sid)
                            }
                        }
                    }
                    self.mark()
                }
            }
            "translation" => {
                if let Some(i) = index {
                    if let Some(line) = self.book.sessions[i]
                        .segments
                        .iter_mut()
                        .find(|l| l.id == n(&v, "id") && l.text == s(&v, "original"))
                    {
                        line.translating = false;
                        if text.is_empty() {
                            self.note("翻译失败 · Translation failed")
                        } else {
                            line.translation = text;
                            self.mark()
                        }
                    }
                }
            }
            _ => self.audio_event(&kind, v),
        }
    }
    fn audio_event(&mut self, kind: &str, v: Value) {
        let me = v["me"] == true;
        let i = me as usize;
        let a = &mut self.inputs[i];
        if n(&v, "seq") != a.seq {
            return;
        }
        match kind {
            "audio" => {
                a.frames = n(&v, "frames");
                a.level = v["level"].as_f64().unwrap_or(0.) as f32
            }
            "capturing" if a.stream.is_some() => {
                a.started = true;
                a.info.clear()
            }
            "audioStatus" => a.info = s(&v, "message"),
            "audioError" | "audioStopped" => {
                a.stream.take();
                a.started = false;
                a.stopping = false;
                a.level = 0.;
                a.info.clear();
                a.partial.clear();
                if kind == "audioError" {
                    self.note(s(&v, "message"))
                }
            }
            "partial" if a.active() => a.partial = s(&v, "text"),
            "segment" => {
                a.partial.clear();
                let t = now();
                let end = v["end"].as_u64().unwrap_or(t);
                let text = s(&v, "text");
                if text.trim().is_empty() {
                    return;
                }
                let target = if !a.origin.is_empty() {
                    a.origin.clone()
                } else {
                    self.book.current_id.clone()
                };
                let Some(session) = self.book.sessions.iter_mut().find(|s| s.id == target) else {
                    return;
                };
                self.stats = [t.saturating_sub(end), n(&v, "infer")];
                let id = session.push(Segment {
                    text,
                    me,
                    start_ts: v["start"].as_u64().unwrap_or(end),
                    end_ts: end,
                    e2e_ms: self.stats[0],
                    infer_ms: self.stats[1],
                    ..Default::default()
                });
                if target == self.book.current_id {
                    let q = &session.segments.last().unwrap().text;
                    self.auto = (a.origin.is_empty()
                        && self.cfg.continuous
                        && !me
                        && ai::likely_question(q))
                    .then(|| (target, id, t + 1100));
                    if self.double {
                        self.translate(id)
                    }
                }
                self.mark()
            }
            _ => (),
        }
    }
}
impl Drop for Desk {
    fn drop(&mut self) {
        for c in self.active.values() {
            c.store(true, Ordering::Release)
        }
        self.inputs = Default::default();
        if !self.demo {
            ai::disable()
        }
        self.flush()
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    fn fixture() -> Desk {
        Desk::from_window(0, Config::default(), Book::default(), true, None)
    }
    #[test]
    fn pending_asr_change_can_stop_but_cannot_start_saved_cloud() {
        let mut d = fixture();
        d.cfg.backend = "cloud".into();
        d.page(Page::Audio);
        d.draft.backend = "local".into();
        d.capture(1);
        assert!(!d.inputs[1].active());
        d.capture(1);
        assert!(!d.inputs[1].active());
        assert!(d.inputs[0].active());
    }
    #[test]
    fn launch_protection_failure_remains_visible_after_changing_preference() {
        let mut d = fixture();
        d.demo = false;
        d.launch_protection = true;
        d.protected = Some(false);
        d.cfg.stealth = false;
        assert!(d.protection_warning());
        d.protected = Some(true);
        assert!(!d.protection_warning());
        d.protected = None;
        assert!(d.protection_warning());
        d.demo = true;
    }
    #[test]
    fn late_audio_after_timeout_stays_in_origin_and_stale_generation_is_ignored() {
        let mut d = fixture();
        let origin = d.book.current_id.clone();
        d.capture(0);
        d.inputs[0].stopping = true;
        d.inputs[0].stamp = 0;
        d.add();
        d.poll();
        assert!(!d.inputs[0].stopping);
        let late = json!({"kind":"segment","text":"tail","seq":0,"me":false,"start":now()});
        d.event(late.clone());
        assert_eq!(
            d.book
                .sessions
                .iter()
                .find(|s| s.id == origin)
                .unwrap()
                .segments
                .last()
                .unwrap()
                .text,
            "tail"
        );
        assert!(d.book.active().segments.is_empty());
        d.inputs[0] = Input {
            seq: 1,
            ..Default::default()
        };
        d.event(late);
        assert!(d.book.active().segments.is_empty());
        assert!(d.inputs[1].active());
    }
    #[test]
    fn cancelled_deltas_and_out_of_order_translations_are_discarded() {
        let mut d = fixture();
        let sid = d.book.current_id.clone();
        let id = d.book.active().turns[0].id.clone();
        let cancel = Arc::new(AtomicBool::new(false));
        d.active.insert(id.clone(), cancel.clone());
        d.cancel(&id);
        d.event(json!({"kind":"answer","sid":sid,"id":id,"text":"late"}));
        assert!(cancel.load(Ordering::Acquire));
        assert_eq!(d.book.active().turns[0].status, "error");
        d.event(json!({"kind":"translation","sid":sid,"id":1,"original":"wrong","text":"late"}));
        assert!(d.book.active().segments[0].translation.is_empty());
    }
    #[test]
    fn switched_meeting_receives_no_deltas_from_background_answer() {
        let mut d = fixture();
        let sid = d.book.current_id.clone();
        let id = d.book.active().turns[0].id.clone();
        d.active.insert(id.clone(), Default::default());
        d.add();
        d.event(
            json!({"kind":"answer","sid":sid,"id":id,"text":"previous","sources":["note.txt"]}),
        );
        assert!(d.book.active().turns.is_empty());
        assert_eq!(d.book.sessions[1].turns[0].text, "previous");
        assert_eq!(d.book.sessions[1].turns[0].sources, vec!["note.txt"]);
        d.clear("delete");
        assert_eq!(d.book.current_id, sid);
        d.restore();
        assert_eq!(d.book.sessions.len(), 2);
    }
    #[test]
    fn settings_preview_cancel_and_save_are_distinct() {
        let mut d = fixture();
        d.page(Page::Model);
        d.draft.backend = "cloud-realtime".into();
        d.draft.alpha = 20;
        d.page(Page::Audio);
        assert_eq!(d.view().backend, "cloud-realtime");
        d.close_page();
        assert_eq!(d.view().backend, "local-realtime");
        assert_eq!(d.cfg.alpha, 55);
        d.page(Page::Audio);
        d.draft.backend = "local".into();
        d.apply();
        assert_eq!(d.cfg.backend, "local");
    }
}
