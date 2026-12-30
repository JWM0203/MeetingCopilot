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
    Plan,
    Review,
}
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Menu {
    Sessions,
    More,
    Add,
    Size,
    Opacity,
    History,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Hint {
    Upgrade,
    Tray,
}
impl Hint {
    fn upgrade(cfg: &Config, imported: bool) -> Option<Self> {
        (!cfg.setup
            && !cfg.upgrade_notice_shown
            && cfg.setup_step == 0
            && cfg.plan.is_empty()
            && (cfg.pre_wizard || imported))
            .then_some(Self::Upgrade)
    }
}
#[derive(Default)]
pub struct Input {
    pub browser: bool,
    pub stream: Option<asr::Capture>,
    pub seq: u64,
    pub frames: u64,
    pub level: f32,
    pub partial: String,
    pub started: bool,
    pub signal: String,
    pub connecting: bool,
    pub connected: bool,
    pub error: String,
    pub segments: usize,
    pub processing: Option<bool>,
    pub info: String,
    pub stopping: bool,
    pub local_tail: bool,
    pub switch_mic: bool,
    pub stamp: u64,
    pub origin: String,
}
impl Input {
    pub fn active(&self) -> bool {
        self.stream.is_some() || self.started
    }
}
pub struct Desk {
    pub remote: Option<crate::remote::Remote>,
    pub lan: crate::remote::Lan,
    pub wan: crate::remote::WideArea,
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
    pub support_open: bool,
    pub recorder: shortcut_ui::Recorder,
    pub page: Option<Page>,
    pub guiding: bool,
    pub focus: bool,
    pub hidden: bool,
    pub hint: Option<Hint>,
    pub inputs: [Input; 2],
    pub previews: [crate::device_preview::Preview; 2],
    pub latencies: VecDeque<u64>,
    preview_mic: String,
    pub preview_output: String,
    pub outputs: Vec<String>,
    pub prompt: String,
    pub chosen: Option<u64>,
    pub range: Option<((u64, usize), (u64, usize))>,
    pub cursor: Option<usize>,
    pub double: bool,
    pub draft_double: bool,
    pub audio_asr: bool,
    pub notice: String,
    pub expires: u64,
    pub undo: Option<(usize, Session)>,
    pub rename: Option<String>,
    pub active: HashMap<String, Arc<AtomicBool>>,
    pub docs: Vec<String>,
    pub scope_draft: Option<crate::files::ScopeDraft>,
    pub indexing: bool,
    pub file_seq: u64,
    pub library_info: String,
    pub devices: Vec<String>,
    pub dirty: u64,
    pub stats: [u64; 2],
    pub tx: Sender<Value>,
    pub rx: Receiver<Value>,
    pub auto: Option<(String, u64, u64)>,
    pub memo: HashMap<String, VecDeque<(String, String)>>,
    pub warm_at: u64,
    last_prefix: String,
    prefix_until: u64,
    pub new_prompt: bool,
    pub shot_busy: bool,
    pub confirming: Option<&'static str>,
    pub scroll_answer: bool,
    pub updates: crate::updates::Check,
    pub probe_busy: bool,
    pub local_install: meeting_copilot_native::asr_install::Install,
    pub sample_run: bool,
    pub glass: Option<bool>,
    pub outline: Option<(i32, i32, i32)>,
    pub check_at: u64,
    pub begin: u64,
    pub demo_n: usize,
    pub scroll_end: bool,
    pub settings_message: String,
    pub index_seq: u64,
    pub requested_protection: bool,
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
            #[cfg(windows)]
            RawWindowHandle::Win32(w) => w.hwnd.get(),
            #[cfg(target_os = "macos")]
            RawWindowHandle::AppKit(w) => w.ns_view.as_ptr() as isize,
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
        // Hand-configured profiles keep their existing choices and can opt in.
        let first = !cfg.setup && !cfg.pre_wizard;
        let page = first.then(|| crate::setup::step(cfg.setup_step));
        let mut desk = Self {
            remote: None,
            lan: Default::default(),
            wan: Default::default(),
            hint: if demo {
                None
            } else {
                Hint::upgrade(&cfg, false)
            },
            requested_protection: cfg.stealth,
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
            support_open: false,
            page,
            guiding: first,
            inputs: Default::default(),
            previews: Default::default(),
            latencies: VecDeque::new(),
            preview_mic: String::new(),
            preview_output: String::new(),
            outputs: vec![],
            focus: false,
            hidden: false,
            prompt: String::new(),
            chosen: None,
            range: None,
            cursor: None,
            double: false,
            draft_double: false,
            audio_asr: false,
            notice: String::new(),
            expires: 0,
            undo: None,
            rename: None,
            active: Default::default(),
            docs: vec![],
            scope_draft: None,
            indexing: false,
            file_seq: 0,
            library_info: String::new(),
            devices: vec![],
            dirty: 0,
            stats: [0, 0],
            tx,
            rx,
            auto: None,
            memo: Default::default(),
            warm_at: 0,
            last_prefix: String::new(),
            prefix_until: 0,
            new_prompt: false,
            shot_busy: false,
            confirming: None,
            scroll_answer: true,
            updates: Default::default(),
            probe_busy: false,
            local_install: Default::default(),
            sample_run: false,
            quitting: false,
            glass: None,
            outline: None,
            check_at: now() + 2000,
            begin: now(),
            demo_n: 0,
            scroll_end: true,
            recorder: Default::default(),
            settings_message: String::new(),
            index_seq: 0,
        };
        if demo {
            desk.inputs[0].started = true;
            desk.inputs[1].started = true;
            desk.chosen = Some(5)
        }
        if !demo && desk.cfg.check_updates {
            desk.updates.start(desk.cfg.check_beta_updates);
        }
        if !demo && desk.cfg.library_active() {
            desk.scan(false)
        }
        if page == Some(Page::Audio) {
            desk.page(Page::Audio)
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
    // The OS readback drives the shield. Keep the live choice independent
    // from unrelated unsaved edits, even if saving preferences fails.
    pub fn set_protection(&mut self, enabled: bool) {
        if self.demo {
            self.note(self.t("演示不启用窗口保护", "Protection unavailable in demo"));
            return;
        }
        match platform::protect(self.hwnd, enabled) {
            Ok(actual) => {
                self.requested_protection = actual;
                self.protected = Some(actual);
                self.draft.stealth = actual;
                self.cfg.stealth = actual;
                if actual && self.hint == Some(Hint::Tray) {
                    self.hint = None;
                }
                if self.cfg.save().is_err() {
                    self.note(self.t(
                        "当前状态已生效，无法保存到下次启动",
                        "Applied now. Could not save for next launch.",
                    ));
                }
            }
            Err(error) => {
                self.requested_protection = enabled;
                self.protected = platform::protected(self.hwnd);
                self.note(error);
            }
        }
    }
    pub fn protection_warning(&self) -> bool {
        !self.demo && self.protected != Some(self.requested_protection)
    }
    pub fn queue_tray_hint(&mut self, tray_available: bool) {
        if !self.demo
            && !self.hidden
            && self.hint.is_none()
            && !self.cfg.tray_notice_shown
            && !self.requested_protection
            && !self.cfg.stealth
            && self.protected == Some(false)
            && tray_available
        {
            self.hint = Some(Hint::Tray);
        }
    }
    pub fn visible_hint(&self) -> Option<Hint> {
        if self.demo
            || self.hidden
            || self.quitting
            || self.protection_warning()
            || self.page.is_some()
            || self.menu.is_some()
            || self.support_open
            || self.rename.is_some()
            || self.confirming.is_some()
        {
            return None;
        }
        self.hint.filter(|hint| match hint {
            Hint::Upgrade => !self.cfg.setup,
            Hint::Tray => !self.requested_protection && !self.cfg.stealth,
        })
    }
    pub fn mark_hint_shown(&mut self, hint: Hint) {
        // Keep the banner dismissible for this visit, but never reissue it
        // on launch. Avoid retrying a failed save on every repaint.
        match hint {
            Hint::Tray if !self.cfg.tray_notice_shown => self.cfg.tray_notice_shown = true,
            Hint::Upgrade if !self.cfg.upgrade_notice_shown => {
                self.cfg.upgrade_notice_shown = true;
                // An explicit import can establish a legacy profile without a
                // native settings file. Keep setup optional on its next launch.
                self.cfg.pre_wizard = true;
            }
            _ => return,
        }
        if !self.demo && self.cfg.save().is_err() {
            self.note(self.t("无法保存提示记录。", "Could not save hint preferences."));
        }
    }
    pub fn note(&mut self, msg: impl Into<String>) {
        let raw = msg.into();
        self.notice = crate::device_preview::status_text(&raw, self.view().ui_en).to_owned();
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
        // The inline answer controls do not go through the settings sheet.
        let refresh =
            self.page.is_none() && (c.english != self.cfg.english || c.brief != self.cfg.brief);
        if !self.cfg.same_route(&c, true)
            || self.cfg.text != c.text
            || self.cfg.vision != c.vision
            || self.cfg.vision_mode != c.vision_mode
        {
            self.close_remote();
        }
        self.cfg = c;
        if refresh {
            self.warm();
        }
        true
    }
    pub fn page(&mut self, p: Page) {
        self.support_open = false;
        self.recorder = Default::default();
        if p == Page::Plan {
            if self.hint == Some(Hint::Upgrade) {
                self.hint = None;
            }
            self.guiding = true;
        } else if !crate::setup::PAGES.contains(&p) {
            self.guiding = false;
        }
        if self.page == Some(Page::Audio) && p != Page::Audio {
            self.previews = Default::default();
        }
        if self.page == Some(Page::Files) && p != Page::Files {
            self.file_seq += 1;
        }
        if self.page.is_none() {
            self.draft_double = self.double;
            self.draft = self.cfg.clone()
        }
        self.menu = None;
        self.page = Some(p);
        self.settings_message.clear();
        if p == Page::Audio {
            self.audio_asr = self.guiding || asr::validate_config(&self.draft).is_err();
        }
        if p == Page::Audio && !self.demo {
            self.preview_mic = self.draft.mic.clone();
            self.preview_output = self.draft.output.clone();
            self.outputs = asr::outputs();
            self.devices = asr::devices()
        }
    }
    pub fn close_page(&mut self) {
        self.recorder = Default::default();
        self.previews = Default::default();
        self.scope_draft = None;
        self.file_seq += 1;
        self.checked = None;
        self.probe_seq += 1;
        self.probe_busy = false;
        self.page = None;
        self.guiding = false;
        self.draft = self.cfg.clone();
        self.settings_message.clear();
    }
    pub fn apply(&mut self) {
        self.save_step(true)
    }
    pub fn save_step(&mut self, complete: bool) {
        if !self.scope_valid() {
            self.page(Page::Files);
            self.note(self.t(
                "请选择至少一份有效资料或放弃范围修改。",
                "Select a document or discard scope changes.",
            ));
            return;
        }
        let old = self.cfg.clone();
        let mut cfg = self.draft.normalized();
        cfg.setup = complete;
        cfg.pre_wizard = false;
        cfg.setup_step = if complete { 0 } else { self.step_index() };
        if meeting_copilot_native::shortcuts::same(&cfg.toggle, &cfg.shot) {
            self.note("快捷键重复 · Shortcut conflict");
            return;
        }
        if !self.demo && cfg.launch != old.launch {
            if let Err(m) = platform::auto_launch(cfg.launch) {
                self.note(m);
                return;
            }
        }
        let changed_keys = cfg.toggle != old.toggle || cfg.shot != old.shot;
        if changed_keys {
            if let Some(desktop) = &mut self.desktop {
                if let Err(key) = desktop.rebind(&cfg.toggle, &cfg.shot) {
                    if cfg.launch != old.launch {
                        let _ = platform::auto_launch(old.launch);
                    }
                    self.note(format!(
                        "快捷键不可用，请换一组按键（{key}） · Shortcut unavailable ({key})"
                    ));
                    return;
                }
            }
        }
        if !self.save_cfg(cfg.clone()) {
            if changed_keys {
                if let Some(desktop) = &mut self.desktop {
                    let _ = desktop.rebind(&old.toggle, &old.shot);
                }
            }
            if !self.demo && cfg.launch != old.launch {
                let _ = platform::auto_launch(old.launch);
            }
            return;
        }
        if old.root != cfg.root || old.library_enabled != cfg.library_enabled {
            self.library_changed(old.root != cfg.root)
        } else if old.python != cfg.python && cfg.library_active() {
            self.scan(false);
        }
        if old.text != cfg.text || old.vision_mode != cfg.vision_mode {
            self.last_prefix.clear();
            self.prefix_until = 0;
        }
        for i in 0..2 {
            if old.same_route(&cfg, i == 1) {
                continue;
            }
            self.inputs[i].error.clear();
            self.inputs[i].switch_mic = false;
            if self.inputs[i].active() {
                // Preserve an explicit device change on an already-live mic.
                // Never restart after an ASR route change or a failed stream.
                let switch = i == 1
                    && !self.inputs[i].browser
                    && old.same_route(&cfg, false)
                    && self.inputs[i].started;
                self.capture(i);
                if switch && self.demo {
                    self.capture(i);
                } else if switch {
                    self.inputs[i].switch_mic = true;
                    self.note(self.t("正在切换麦克风…", "Switching microphone…"));
                } else {
                    self.note("输入配置已更改，请手动重新开启 · Restart input to apply")
                }
            }
        }
        self.save_scope();
        self.hint = None;
        self.warm();
        if self.draft_double != self.double {
            self.bilingual();
        }
        self.close_page()
    }
    pub fn main_active(&self) -> bool {
        if self.inputs[1].browser && self.inputs[1].active() {
            return true;
        }
        match self.cfg.input_mode.as_str() {
            "both" => self.inputs.iter().any(|a| a.active() || a.switch_mic),
            "mic" => self.inputs[1].active() || self.inputs[1].switch_mic,
            _ => self.inputs[0].active(),
        }
    }
    pub fn toggle_transcription(&mut self) {
        if self.inputs[1].browser && self.inputs[1].active() {
            self.capture(1);
            return;
        }
        if self.cfg.input_mode == "mic" {
            self.capture(1);
            return;
        }
        if self.cfg.input_mode != "both" {
            self.capture(0);
            return;
        }
        if self.main_active() {
            for i in 0..2 {
                if self.inputs[i].active() || self.inputs[i].switch_mic {
                    self.capture(i);
                }
            }
            return;
        }
        if self.inputs.iter().any(|a| a.stopping) {
            self.note(self.t("正在结束上一段音频", "Finishing input"));
            return;
        }
        self.capture(0);
        // A preflight error on the main input must not start the microphone.
        if self.inputs[0].active() {
            self.capture(1);
        }
    }
    pub fn capture(&mut self, i: usize) {
        if self.inputs[1].browser {
            if i == 0 || self.inputs[1].stopping {
                self.note(self.t("请先停止网页收音", "Stop browser audio first"));
                return;
            }
            if let Some(r) = self.remote.as_mut() {
                r.mic.take();
            }
        }
        if std::mem::take(&mut self.inputs[i].switch_mic) {
            return;
        }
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
        if !self.inputs[i].active() {
            if !self.demo && asr::validate_config(&self.cfg).is_err() {
                self.page(Page::Audio);
                self.audio_asr = true;
                return;
            }
            self.previews = Default::default();
        }
        let first = !self.inputs.iter().any(Input::active);
        let inp = &mut self.inputs[i];
        if inp.active() {
            inp.stopping = !self.demo;
            inp.stamp = now();
            // Browser packets belong to the meeting that authorized the stream.
            // Book::add can select the next meeting before the old stream drains.
            if !inp.browser {
                inp.origin = self.book.current_id.clone();
            }
            inp.started = false;
            inp.processing = None;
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
            self.note(self.t("正在结束上一段音频", "Finishing input"));
            return;
        }
        let (out, events) = channel();
        let seq = inp.seq + 1;
        match asr::start(self.cfg.clone(), i == 1, out) {
            Ok(cap) => {
                *inp = Input {
                    seq,
                    stream: Some(cap),
                    local_tail: self.cfg.backend.starts_with("local"),
                    stamp: now(),
                    info: "…".into(),
                    ..Default::default()
                };
                self.forward_audio(events, seq, i);
                if first {
                    self.begin = now();
                }
            }
            Err(e) => {
                self.inputs[i].error = e.clone();
                self.note(e)
            }
        }
    }
    pub fn warm(&mut self) {
        self.warm_at = 0;
        if self.demo || !self.inputs[0].started || !self.cfg.text.ready() || self.cfg.vision_mode {
            return;
        }
        let prefix = ai::stable_prefix(&self.cfg, self.book.active());
        let stamp = now();
        if self.last_prefix == prefix && self.prefix_until > stamp {
            self.warm_at = self.prefix_until;
            return;
        }
        self.last_prefix = prefix.clone();
        self.prefix_until = stamp + 240_000;
        self.warm_at = self.prefix_until;
        let cfg = self.cfg.clone();
        thread::spawn(move || ai::warm_prefix(&cfg, &prefix));
    }
    pub(crate) fn forward_audio(&self, events: Receiver<Value>, seq: u64, i: usize) {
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
    }
    pub fn change(&mut self, i: usize) {
        self.close_remote();
        self.inputs[1].switch_mic = false;
        self.scope_draft = None;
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
        self.close_remote();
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
        self.close_remote();
        let i = self.book.index();
        let sid = self.book.current_id.clone();
        let mic = &mut self.inputs[1];
        if matches!(what, "transcript" | "delete") && mic.browser && mic.origin == sid {
            // Ignore final segments queued before the user discarded the transcript.
            *mic = Input {
                seq: mic.seq + 1,
                ..Default::default()
            };
        }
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
        self.close_remote();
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
            self.book.sessions[index].append_turn(showcase::reply(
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
        if matches!(kind.as_str(), "segment" | "continuous")
            && !cfg.vision_mode
            && sid == self.book.current_id
        {
            self.last_prefix = ai::stable_prefix(&cfg, &session);
            self.prefix_until = now() + 240_000;
            if self.inputs[0].started {
                self.warm_at = self.prefix_until;
            }
        }
        let cancel = Arc::new(AtomicBool::new(false));
        self.active.insert(id.clone(), cancel.clone());
        self.book.sessions[index].append_turn(Turn {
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
            let result = ai::answer_detailed(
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
                            json!({"kind":"answer","id":id,"sid":sid,"text":text,"sources":source_paths(&sources),"details":sources})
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
    fn set_reply_language(&mut self, english: bool) {
        self.scroll_answer = true;
        if self.cfg.english != english {
            let mut cfg = self.cfg.clone();
            cfg.english = english;
            if self.save_cfg(cfg) {
                self.draft.english = english;
            }
        }
    }

    pub fn toggle_reply_language(&mut self) {
        let Some(turn) = self.shown() else { return };
        if turn.translating || turn.status != "done" || turn.text.trim().is_empty() {
            return;
        }
        let english = !turn.displayed_english();
        let id = turn.id.clone();
        let sid = self.book.current_id.clone();
        let Some(turn) = self.book.edit().turns.iter_mut().find(|t| t.id == id) else {
            return;
        };
        if let Some(cached) = &mut turn.reply_translation {
            cached.visible = !cached.visible;
            self.set_reply_language(english);
            self.mark();
            return;
        }
        if self.demo {
            let text = showcase::reply(&turn.label, english, self.cfg.brief).text;
            turn.reply_translation = Some(ReplyTranslation {
                text,
                english,
                visible: true,
            });
            self.set_reply_language(english);
            return;
        }
        if !self.cfg.text.ready() {
            self.page(Page::Model);
            self.note(self.t("请配置文本模型", "Configure a text model"));
            return;
        }
        turn.translating = true;
        let original = turn.text.clone();
        let endpoint = self.cfg.text.clone();
        let tx = self.tx.clone();
        thread::spawn(move || {
            let text = ai::translate_reply(&endpoint, &original, english, &AtomicBool::new(false))
                .unwrap_or_default();
            enqueue(
                &tx,
                json!({"kind":"reply_translation", "sid":sid, "id":id, "original":original, "english":english, "text":text}),
            );
        });
    }

    pub fn translate(&mut self, id: u64) {
        let Some(line) = self.book.edit().segments.iter_mut().find(|l| l.id == id) else {
            return;
        };
        if line.translating {
            return;
        }
        if self.demo && !line.translation.is_empty() {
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
        // No meeting documents or conversation history enter a translation job.
        let cfg = Config {
            text: self.cfg.text.clone(),
            ..Default::default()
        };
        let sid = self.book.current_id.clone();
        let tx = self.tx.clone();
        thread::spawn(move || {
            let r = ai::answer(
                &cfg,
                &Session::default(),
                "translate",
                &original,
                None,
                &AtomicBool::new(false),
                |_| {},
            );
            enqueue(
                &tx,
                json!({"kind":"translation","sid":sid,"id":id,"original":original,"text":r.map(|v|v.0).unwrap_or_default()}),
            )
        });
    }
    pub fn scan(&mut self, rebuild: bool) {
        if self.demo || !self.cfg.library_active() {
            return;
        }
        self.index_seq += 1;
        self.indexing = true;
        let generation = ai::reserve_index();
        let (tx, cfg, seq) = (self.tx.clone(), self.cfg.clone(), self.index_seq);
        self.library_info = "正在索引… · Indexing".into();
        thread::spawn(move || {
            let mut last = 0;
            let result = ai::index_with_progress(
                &cfg,
                rebuild,
                generation,
                |phase, done, total, path| {
                    let stamp = now();
                    if done <= 1 || done == total || stamp.saturating_sub(last) > 120 {
                        enqueue(
                            &tx,
                            json!({"kind":"index_progress","seq":seq,"phase":phase,"done":done,"total":total,"path":path}),
                        );
                        last = stamp;
                    }
                },
            );
            let (dense, skipped) = ai::index_status();
            enqueue(
                &tx,
                match result {
                    Ok(docs) => {
                        json!({"kind":"index","seq":seq,"docs":docs,"dense":dense,"skipped":skipped,"chunks":ai::chunk_count()})
                    }
                    Err(e) => json!({"kind":"index","seq":seq,"error":e}),
                },
            )
        });
    }
    pub fn probe(&mut self, index: usize, sample: bool) {
        if self.probe_busy || self.demo {
            return;
        }
        self.probe_busy = true;
        self.sample_run = sample;
        self.settings_message = "正在测试… · Testing".into();
        self.probe_seq += 1;
        self.checked = Some((index, self.draft.clone()));
        let (tx, cfg, seq) = (self.tx.clone(), self.draft.normalized(), self.probe_seq);
        thread::spawn(move || {
            let result = if sample {
                asr::transcribe_sample(&cfg)
            } else if index == 0 {
                asr::probe(&cfg)
            } else {
                ai::probe(&cfg, index == 2)
            };
            enqueue(
                &tx,
                json!({"kind":"probe","seq":seq,"ok":result.is_ok(),"message":result.unwrap_or_else(|e|e)}),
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
        self.file_seq += 1;
        let seq = self.file_seq;
        thread::spawn(move || {
            let dialog = rfd::FileDialog::new();
            if slot == "root" {
                if let Some(p) = dialog.pick_folder() {
                    enqueue(&tx, json!({"kind":"root","path":p,"seq":seq}))
                }
            } else if slot == "sessions" {
                if let Some(p) = dialog.add_filter("MeetingCopilot", &["json"]).pick_file() {
                    match std::fs::read(p).and_then(|b| Book::parse(&b)) {
                        Ok(old) => {
                            let old = old.into_import();
                            enqueue(
                                &tx,
                                json!({"kind":"migrate","sessions":old.sessions,"current":old.current_id}),
                            )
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
                        json!({"kind":"material","sid":sid,"slot":slot,"seq":seq,"name":path.file_name().unwrap_or_default().to_string_lossy(),"text":text}),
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
        let beta_before = self.updates.beta_available(self.cfg.check_beta_updates);
        self.updates.poll();
        self.local_install.poll();
        if !self.demo
            && self.page.is_none()
            && !beta_before
            && self.updates.beta_available(self.cfg.check_beta_updates)
        {
            self.note(self.t(
                "发现 Beta 预发布版，可在设置中查看。",
                "Beta update available. See Settings.",
            ));
        }
        // Recheck once after a saved channel change; never overlap requests,
        // leak a stale Beta offer into the stable UI, or make demo requests.
        if !self.demo
            && self.page.is_none()
            && self.cfg.check_updates
            && self.updates.channel() != Some(self.cfg.check_beta_updates)
        {
            self.updates.start(self.cfg.check_beta_updates);
        }
        let t = now();
        if self.page == Some(Page::Audio) && self.draft.output != self.preview_output {
            self.preview_output = self.draft.output.clone();
            self.previews = Default::default();
        }
        if self.page == Some(Page::Audio) && self.draft.mic != self.preview_mic {
            self.preview_mic = self.draft.mic.clone();
            self.previews[1] = Default::default();
        }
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
        self.poll_remote();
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
            let max_wait = if self.quitting {
                60_000
            } else if input.local_tail {
                // Allow a cold model (up to 75 s) plus a final decode (up to 60 s).
                140_000
            } else {
                6500
            };
            if input.stopping && t > input.stamp + max_wait {
                if input.browser {
                    input.browser = false;
                    input.seq += 1;
                }
                input.switch_mic = false;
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
                if let Some((role, tested)) = &self.checked {
                    let slot = tested.test_slot(*role);
                    if self.draft.same_test(tested, slot) {
                        self.draft.verdicts[slot] = Some(Verdict {
                            ok: v["ok"] == true,
                            at: now(),
                        });
                    }
                }
                self.settings_message = s(&v, "message")
            }
            "root" => {
                if self.page == Some(Page::Files) && n(&v, "seq") == self.file_seq {
                    self.set_library(s(&v, "path"), self.cfg.library_enabled)
                }
            }
            "migrate" => {
                if let Ok(list) = serde_json::from_value::<Vec<Session>>(v["sessions"].clone()) {
                    if list.is_empty() {
                        return;
                    }
                    if let Some(hint) = Hint::upgrade(&self.cfg, true) {
                        self.hint = Some(hint);
                    }
                    for item in list.into_iter().rev() {
                        self.book.add(item)
                    }
                    let selected = s(&v, "current");
                    self.change(
                        self.book
                            .sessions
                            .iter()
                            .position(|item| item.id == selected)
                            .unwrap_or(0),
                    );
                    self.note("会话副本已导入 · Imported copies")
                }
            }
            "index_progress" if self.index_seq == n(&v, "seq") && self.indexing => {
                let phase = match v["phase"].as_str() {
                    Some("parsing") => self.t("解析文档", "Parsing"),
                    Some("embedding") => self.t("本地向量化", "Embedding"),
                    Some("packing") => self.t("整理索引", "Building index"),
                    _ => self.t("扫描资料库", "Scanning"),
                };
                self.library_info = if n(&v, "total") > 0 {
                    format!(
                        "{phase} · {} / {}  {}",
                        n(&v, "done"),
                        n(&v, "total"),
                        short(&s(&v, "path"), 36)
                    )
                } else {
                    phase.to_owned()
                };
            }
            "index" if self.index_seq == n(&v, "seq") => {
                self.indexing = false;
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
                        "{mode} · {} {} · {} {} · {} {}",
                        self.docs.len(),
                        self.t("份文档", "documents"),
                        n(&v, "chunks"),
                        self.t("个片段", "chunks"),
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
                if v["slot"] == "background" {
                    if self.page == Some(Page::Files) && n(&v, "seq") == self.file_seq {
                        self.draft.background_name = s(&v, "name");
                        self.draft.background_text = text;
                    }
                    return;
                }
                if let Some(i) = index {
                    let sess = &mut self.book.sessions[i];
                    if v["slot"] == "jd" {
                        sess.jd_name = s(&v, "name");
                        sess.jd_text = text
                    } else {
                        sess.resume_name = s(&v, "name");
                        sess.resume_text = text
                    }
                    self.mark();
                    if self.book.current_id == sid {
                        self.warm();
                    }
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
                        turn.source_details =
                            serde_json::from_value(v["details"].clone()).unwrap_or_default();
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
            "reply_translation" => {
                let Some(i) = index else { return };
                let id = s(&v, "id");
                let english = v["english"] == true;
                let current =
                    self.book.current_id == sid && self.shown().is_some_and(|t| t.id == id);
                let Some(turn) = self.book.sessions[i].turns.iter_mut().find(|t| {
                    t.id == id && t.translating && t.status == "done" && t.text == v["original"]
                }) else {
                    return;
                };
                turn.translating = false;
                if text.trim().is_empty() || repeats_source(&turn.text, &text) {
                    if current {
                        self.note(self.t(
                            "翻译未完成，已保留原回答",
                            "Translation failed. Original reply kept.",
                        ));
                    }
                    return;
                }
                turn.reply_translation = Some(ReplyTranslation {
                    text,
                    english,
                    visible: true,
                });
                // A delayed reply must not change the current meeting's preference.
                if current && self.page.is_none() {
                    self.set_reply_language(english);
                }
                self.mark();
            }
            "translation" => {
                if let Some(i) = index {
                    if let Some(line) = self.book.sessions[i]
                        .segments
                        .iter_mut()
                        .find(|l| l.id == n(&v, "id") && l.text == s(&v, "original"))
                    {
                        line.translating = false;
                        if text.trim().is_empty() {
                            self.note(self.t("翻译失败，请重试", "Translation failed. Try again."))
                        } else if !repeats_source(&line.text, &text) {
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
            "micProcessing" if me && a.active() && !a.stopping => {
                a.processing = Some(v["aec"] == true);
            }
            "audio" => {
                a.frames = n(&v, "frames");
                a.signal = s(&v, "state");
                a.level = v["level"].as_f64().unwrap_or(0.) as f32
            }
            "capturing" if a.stream.is_some() => {
                a.started = true;
                a.info.clear();
                if !me {
                    self.warm();
                }
            }
            "audioStatus" => a.info = s(&v, "message"),
            "asrConnecting" | "asrConnected" | "asrWaiting" => {
                a.connecting = kind == "asrConnecting";
                a.connected = kind == "asrConnected";
            }
            "audioError" | "audioStopped" => {
                a.browser = false;
                let switch = std::mem::take(&mut a.switch_mic)
                    && me
                    && a.stopping
                    && kind == "audioStopped"
                    && a.origin == self.book.current_id
                    && !self.quitting;
                a.stream.take();
                a.started = false;
                a.processing = None;
                a.stopping = false;
                a.local_tail = false;
                a.level = 0.;
                a.signal.clear();
                a.connecting = false;
                a.connected = false;
                a.info.clear();
                a.partial.clear();
                if !me {
                    self.warm_at = 0;
                }
                if kind == "audioError" {
                    a.error = s(&v, "message");
                    self.note(s(&v, "message"))
                } else if switch {
                    self.capture(1);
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
                a.segments += 1;
                let target = if !a.origin.is_empty() {
                    a.origin.clone()
                } else {
                    self.book.current_id.clone()
                };
                let Some(session) = self.book.sessions.iter_mut().find(|s| s.id == target) else {
                    return;
                };
                self.stats = [t.saturating_sub(end), n(&v, "infer")];
                self.latencies.push_back(self.stats[0]);
                if self.latencies.len() > 200 {
                    self.latencies.pop_front();
                }
                let id = session.push(Segment {
                    text,
                    lang: s(&v, "lang"),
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
    fn update_link_is_localized_and_opens_only_on_user_click() {
        use crate::updates::{Check, Update};
        let ctx = egui::Context::default();
        crate::fonts(&ctx);
        for (en, link, beta) in [
            (true, "View release", false),
            (false, "查看发布页", false),
            (true, "View release", true),
            (false, "查看发布页", true),
        ] {
            let url = if beta {
                "https://github.com/JWM0203/MeetingCopilot/releases/tag/native-v0.3.2-beta.1"
            } else {
                "https://github.com/JWM0203/MeetingCopilot/releases/tag/native-v0.3.2"
            };
            let mut desk = fixture();
            desk.page(Page::Other);
            desk.draft.ui_en = en;
            desk.draft.check_beta_updates = beta;
            desk.updates = Check::Finished(
                Ok(Some(Update {
                    version: semver::Version::parse(if beta { "0.3.2-beta.1" } else { "0.3.2" })
                        .unwrap(),
                    page: url.to_owned(),
                    beta,
                })),
                beta,
            );
            let mut frame = |events| {
                ctx.run(
                    egui::RawInput {
                        screen_rect: Some(r(0., 0., 374., 560.)),
                        focused: true,
                        events,
                        ..Default::default()
                    },
                    |ctx| {
                        egui::CentralPanel::default()
                            .frame(egui::Frame::NONE)
                            .show(ctx, |ui| {
                                desk.settings(ui, Palette::new(false), ui.max_rect(), false);
                            });
                    },
                )
            };
            frame(vec![]);
            let output = frame(vec![]);
            assert!(output.platform_output.commands.is_empty());
            let pos = output
                .shapes
                .iter()
                .find_map(|s| match &s.shape {
                    egui::Shape::Text(t) if t.galley.text() == link => {
                        Some(t.visual_bounding_rect().center())
                    }
                    _ => None,
                })
                .expect("release link visible");
            frame(vec![egui::Event::PointerMoved(pos)]);
            for pressed in [true, false] {
                let out = frame(vec![
                    egui::Event::PointerMoved(pos),
                    egui::Event::PointerButton {
                        pos,
                        button: egui::PointerButton::Primary,
                        pressed,
                        modifiers: egui::Modifiers::NONE,
                    },
                ]);
                let opens_release = out.platform_output.commands.iter().any(
                    |cmd| matches!(cmd, egui::OutputCommand::OpenUrl(target) if target.url == url),
                );
                assert_eq!(opens_release, !pressed);
            }
        }
    }

    #[test]
    fn upgrade_hint_needs_an_unconfigured_legacy_profile_or_import() {
        let mut cfg = Config::default();
        assert_eq!(Hint::upgrade(&cfg, false), None);
        assert_eq!(Hint::upgrade(&cfg, true), Some(Hint::Upgrade));
        cfg.setup_step = 2;
        assert_eq!(Hint::upgrade(&cfg, true), None);
        cfg.setup_step = 0;
        cfg.plan = "recommended".into();
        assert_eq!(Hint::upgrade(&cfg, true), None);
        cfg.plan.clear();
        cfg.pre_wizard = true;
        assert_eq!(Hint::upgrade(&cfg, false), Some(Hint::Upgrade));
        cfg.setup = true;
        assert_eq!(Hint::upgrade(&cfg, true), None);
        cfg.setup = false;
        cfg.pre_wizard = false;
        let mut d = fixture();
        d.cfg = cfg;
        d.event(json!({"kind":"migrate","sessions":[Session::new("sample")]}));
        assert_eq!(d.hint, Some(Hint::Upgrade));
        assert_eq!(d.visible_hint(), None); // demo suppresses banners
        d.mark_hint_shown(Hint::Upgrade);
        let reloaded: Config =
            serde_json::from_value(serde_json::to_value(&d.cfg).unwrap()).unwrap();
        assert!(reloaded.pre_wizard && !reloaded.setup);
        assert_eq!(Hint::upgrade(&reloaded, false), None);
        assert_eq!(Hint::upgrade(&reloaded, true), None);
    }
    #[test]
    fn tray_hint_waits_for_restore_and_requires_confirmed_protection_off() {
        let mut d = fixture();
        d.cfg.stealth = false;
        d.requested_protection = false;
        d.protected = Some(false);
        d.queue_tray_hint(true);
        assert_eq!(d.hint, None);
        d.demo = false;
        d.queue_tray_hint(false);
        assert_eq!(d.hint, None);
        for (requested, actual) in [(true, Some(false)), (false, None), (false, Some(true))] {
            d.requested_protection = requested;
            d.protected = actual;
            d.queue_tray_hint(true);
            assert_eq!(d.hint, None);
        }
        d.protected = Some(false);
        d.queue_tray_hint(true);
        d.hidden = true;
        assert_eq!(d.visible_hint(), None);
        d.hidden = false;
        d.menu = Some(Menu::More);
        assert_eq!(d.visible_hint(), None);
        d.menu = None;
        assert_eq!(d.visible_hint(), Some(Hint::Tray));
        d.demo = true;
        d.mark_hint_shown(Hint::Tray);
        d.hint = None;
        d.demo = false;
        d.queue_tray_hint(true);
        assert_eq!(d.hint, None);
        d.demo = true;
    }
    #[test]
    fn inline_hint_clicks_dismiss_or_open_setup_in_the_same_viewport() {
        for (hint, x, open) in [
            (Hint::Upgrade, 590., false),
            (Hint::Upgrade, 490., true),
            (Hint::Tray, 590., false),
        ] {
            let mut d = fixture();
            d.cfg.ui_en = true;
            d.hint = Some(hint);
            let ctx = egui::Context::default();
            let pos = pos2(x, 62.);
            for pressed in [None, Some(true), Some(false)] {
                let mut events = vec![egui::Event::PointerMoved(pos)];
                if let Some(pressed) = pressed {
                    events.push(egui::Event::PointerButton {
                        pos,
                        pressed,
                        button: egui::PointerButton::Primary,
                        modifiers: egui::Modifiers::NONE,
                    });
                }
                let output = ctx.run(
                    egui::RawInput {
                        screen_rect: Some(r(0., 0., 640., 380.)),
                        events,
                        ..Default::default()
                    },
                    |ctx| {
                        egui::CentralPanel::default()
                            .frame(egui::Frame::NONE)
                            .show(ctx, |ui| {
                                d.inline_hint(ui, Palette::new(false), r(0., 46., 640., 33.), hint);
                            });
                    },
                );
                assert_eq!(output.viewport_output.len(), 1);
            }
            assert_eq!(d.hint, None);
            assert_eq!(d.page == Some(Page::Plan), open);
            assert_eq!(d.guiding, open);
            assert_eq!(d.cfg.upgrade_notice_shown, hint == Hint::Upgrade);
            assert_eq!(d.cfg.tray_notice_shown, hint == Hint::Tray);
        }
    }
    #[test]
    fn mic_processing_tracks_only_the_current_live_microphone() {
        for stop in ["audioError", "audioStopped", "manual"] {
            let mut d = fixture();
            d.inputs[1].seq = 2;
            let update = |seq, me, aec| json!({"kind":"micProcessing","seq":seq,"me":me,"aec":aec});
            d.event(update(0, false, true));
            assert_eq!(d.inputs[0].processing, None);
            d.event(update(2, true, false));
            assert_eq!(d.inputs[1].processing, Some(false));
            d.event(update(2, true, true));
            d.event(update(1, true, false));
            assert_eq!(d.inputs[1].processing, Some(true));
            if stop == "manual" {
                d.capture(1)
            } else {
                d.event(json!({"kind":stop,"me":true,"seq":2}));
            }
            d.event(update(2, true, true));
            assert_eq!(d.inputs[1].processing, None);
        }
    }
    #[test]
    fn scope_must_be_explicit_and_cannot_expand_on_uncheck() {
        use crate::files::ScopeDraft;
        let mut d = fixture();
        d.set_library("original".into(), true);
        d.page(Page::Files);
        d.docs = vec!["ready.md".into(), "b.md".into()];
        d.scope_draft = Some(ScopeDraft {
            enabled: true,
            selected: true,
            paths: vec!["missing.md".into()],
        });
        d.apply();
        assert!(d.page == Some(Page::Files));
        assert!(!d.book.active().rag);
        d.scope_draft
            .as_mut()
            .unwrap()
            .paths
            .push("ready.md".into());
        d.save_scope();
        assert_eq!(d.book.active().paths, ["ready.md"]);
        d.scope_draft = Some(ScopeDraft {
            enabled: true,
            selected: true,
            paths: vec![],
        });
        assert!(!d.scope_valid());
        d.save_scope();
        assert!(d.book.active().selected_only);
        assert_eq!(d.book.active().paths, ["ready.md"]);
        d.close_page();
        assert!(d.scope_draft.is_none());
        d.scope_draft = Some(ScopeDraft {
            enabled: true,
            selected: false,
            paths: vec![],
        });
        d.save_scope();
        assert!(d.book.active().rag && !d.book.active().selected_only);
        assert!(d.book.active().paths.is_empty());
    }
    #[test]
    fn disabling_preserves_scopes_and_cancels_work_root_change_resets_even_undo() {
        let mut d = fixture();
        d.set_library("first".into(), true);
        let sid = d.book.current_id.clone();
        let id = d.book.active().turns[0].id.clone();
        let cancel = Arc::new(AtomicBool::new(false));
        d.active.insert(id.clone(), cancel.clone());
        let meeting = d.book.edit();
        meeting.rag = true;
        meeting.selected_only = true;
        meeting.paths = vec!["only.txt".into()];
        let previous = d.index_seq;
        d.set_library("first".into(), false);
        assert!(cancel.load(Ordering::Acquire));
        assert!(d.cfg.root == "first" && !d.cfg.library_active());
        assert!(d.book.active().rag);
        assert_eq!(d.book.active().paths, ["only.txt"]);
        d.event(json!({"kind":"answer","sid":sid,"id":id,"text":"late private data"}));
        d.event(json!({"kind":"index","seq":previous,"docs":["stale.txt"]}));
        assert_eq!(d.book.active().turns[0].status, "error");
        assert!(d.docs.is_empty());
        d.set_library("first".into(), true);
        assert_eq!(d.book.active().paths, ["only.txt"]);
        d.clear("delete");
        d.set_library("second".into(), true);
        d.restore();
        assert!(!d.book.active().rag);
        assert!(d.book.active().paths.is_empty());
        assert_eq!(d.book.current_id, sid);
    }
    #[test]
    fn copied_health_report_omits_user_fields() {
        let mut d = fixture();
        d.cfg.backend = "cloud".into();
        d.cfg.segment.model = "private model".into();
        d.cfg.segment.key = "private key".into();
        d.inputs[1].info = "private error".into();
        d.docs = vec!["private.md".into()];
        assert!(!d.diagnostic_summary().contains("private"));
        d.cfg.backend = "private backend".into();
        assert!(!d.diagnostic_summary().contains("private"));
    }
    #[test]
    fn connection_results_are_scoped_and_never_resurrect_a_replaced_key() {
        let mut d = fixture();
        d.page(Page::Model);
        d.draft.backend = "cloud-realtime".into();
        d.checked = Some((0, d.draft.clone()));
        d.event(json!({"kind":"probe","seq":0,"ok":true}));
        assert!(d.draft.verdicts[3].unwrap().ok);
        d.checked = Some((1, d.draft.clone()));
        d.draft.text.key = "new-key".into();
        d.event(json!({"kind":"probe","seq":0,"ok":true}));
        assert!(d.draft.verdicts[1].is_none());
        d.apply();
        let mut saved: Config =
            serde_json::from_value(serde_json::to_value(&d.cfg).unwrap()).unwrap();
        assert!(saved.verdicts[3].unwrap().ok);
        saved.realtime.model = "replacement".into();
        saved.invalidate_tests(&d.cfg);
        assert!(saved.verdicts[3].is_none());
    }
    #[test]
    fn bilingual_changes_wait_for_save_and_automatic_answers_reset_on_restart() {
        let mut d = fixture();
        d.page(Page::Audio);
        d.draft_double = true;
        d.close_page();
        assert!(!d.double);
        d.page(Page::Model);
        assert!(!d.draft_double);
        d.draft_double = true;
        d.draft.continuous = true;
        d.apply();
        assert!(d.double && d.cfg.continuous);
        let restored: Config =
            serde_json::from_value(serde_json::to_value(&d.cfg).unwrap()).unwrap();
        assert!(!restored.continuous);
        assert!(Config::default().hud);
    }
    #[test]
    fn answer_history_keeps_the_latest_two_hundred_turns() {
        let mut d = fixture();
        for i in 1..=205 {
            d.ask("free", format!("q{i}"));
        }
        let turns = &d.book.active().turns;
        assert_eq!(turns.len(), 200);
        assert_eq!(turns[0].label, "q6");
        assert_eq!(turns.last().unwrap().label, "q205");
    }
    #[test]
    fn final_samples_are_bounded_and_stale_file_dialog_does_not_overwrite_root() {
        let mut d = fixture();
        for _ in 0..206 {
            d.event(json!({"kind":"segment","text":"ok","seq":0,"start":now(),"end":now()}));
        }
        assert_eq!(d.latencies.len(), 200);
        d.event(json!({"kind":"segment","text":"late","seq":999,"end":0}));
        assert!(d.latencies.iter().all(|&n| n < 10000));
        d.page(Page::Files);
        let old = d.file_seq;
        d.close_page();
        d.page(Page::Files);
        d.event(json!({"kind":"root","path":"stale","seq":old}));
        assert!(d.cfg.root.is_empty());
    }
    #[test]
    fn prewarm_uses_existing_prefix_deadline_and_only_meeting_audio() {
        let mut d = fixture();
        d.cfg.text.key = "dummy".into();
        d.cfg.text.url = "http://127.0.0.1:1/v1".into();
        d.last_prefix = ai::stable_prefix(&d.cfg, d.book.active());
        d.prefix_until = now() + 60_000;
        d.demo = false;
        d.warm();
        let same = d.warm_at;
        d.inputs[0].started = false;
        d.warm();
        d.demo = true;
        assert_eq!(same, d.prefix_until);
        assert_eq!(d.warm_at, 0);
    }
    #[test]
    fn only_an_explicit_device_switch_can_reopen_a_live_microphone() {
        let mut d = fixture();
        d.page(Page::Audio);
        d.draft.mic = "other".into();
        d.apply();
        assert!(d.inputs[1].active());
        d.page(Page::Audio);
        d.draft.backend = "cloud".into();
        d.apply();
        assert!(!d.inputs[1].active() && !d.inputs[1].switch_mic);
        for action in 0..5 {
            d.inputs[1] = Input {
                switch_mic: true,
                stopping: true,
                origin: d.book.current_id.clone(),
                ..Default::default()
            };
            match action {
                0 => d.event(json!({"kind":"audioError","me":true,"seq":0})),
                1 => d.capture(1),
                2 => d.add(),
                3 => d.poll(),
                _ => {}
            }
            d.event(json!({"kind":"audioStopped","me":true,"seq":0}));
            assert_eq!(d.inputs[1].active(), action == 4);
        }
    }
    #[test]
    fn main_control_respects_saved_source_and_independent_mic() {
        for (mode, expected) in [
            ("", [true, false]),
            ("mic", [false, true]),
            ("both", [true, true]),
        ] {
            let mut d = fixture();
            d.inputs = Default::default();
            d.cfg.input_mode = mode.into();
            d.toggle_transcription();
            assert!(d.main_active());
            assert_eq!(d.inputs.each_ref().map(Input::active), expected);
            d.toggle_transcription();
            assert!(!d.inputs.iter().any(Input::active));
            if mode != "mic" {
                d.toggle_transcription();
                d.capture(1);
                d.toggle_transcription();
                assert!(!d.inputs[0].active());
                assert_eq!(d.inputs[1].active(), mode.is_empty());
            }
        }
    }
    #[test]
    fn invalid_cloud_route_never_opens_either_input() {
        for backend in ["cloud", "cloud-realtime"] {
            let mut d = fixture();
            d.inputs = Default::default();
            d.cfg.input_mode = "both".into();
            d.cfg.backend = backend.into();
            d.demo = false;
            d.toggle_transcription();
            d.demo = true;
            assert!(d.page == Some(Page::Audio) && d.audio_asr);
            assert!(!d.inputs.iter().any(Input::active));
        }
    }
    #[test]
    fn live_phase_is_localized_and_rejects_stale_results() {
        let mut d = fixture();
        d.inputs = Default::default();
        let a = &mut d.inputs[0];
        a.started = true;
        a.seq = 2;
        d.event(json!({"kind":"audioStatus","seq":2,"message":"正在加载 · Loading local model"}));
        assert_eq!(d.inputs[0].phase(true), "Loading");
        d.event(json!({"kind":"audioStatus","seq":2,"message":"Ready"}));
        d.event(json!({"kind":"audio","seq":2,"state":"silent"}));
        assert_eq!(d.inputs[0].phase(false), "未检测到声音");
        d.event(json!({"kind":"audio","seq":2,"state":"ok"}));
        d.event(json!({"kind":"asrConnecting","seq":2}));
        assert_eq!(d.inputs[0].phase(true), "Connecting");
        d.event(json!({"kind":"asrConnected","seq":2}));
        d.event(json!({"kind":"audioStopped","seq":1}));
        assert_eq!(d.inputs[0].phase(true), "Transcribing");
        d.event(json!({"kind":"audioError","seq":2,"message":"服务异常 · Server error"}));
        d.event(json!({"kind":"audioStopped","seq":2}));
        assert_eq!(d.inputs[0].phase(true), "Input error");
        assert_eq!(
            crate::device_preview::status_text(&d.inputs[0].error, true),
            "Server error"
        );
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
    fn requested_protection_failure_remains_visible_after_changing_preference() {
        let mut d = fixture();
        d.demo = false;
        d.requested_protection = true;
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
    fn browser_tail_never_follows_the_current_meeting_or_reappears_after_clear() {
        let mut d = fixture();
        let sid = d.book.current_id.clone();
        d.inputs[1] = Input {
            browser: true,
            started: true,
            origin: sid.clone(),
            ..Default::default()
        };
        d.add();
        d.capture(1);
        let tail =
            json!({"kind":"segment","text":"old browser tail","seq":0,"me":true,"start":now()});
        d.event(tail.clone());
        assert!(d.book.active().segments.is_empty());
        d.change(d.book.sessions.iter().position(|s| s.id == sid).unwrap());
        assert_eq!(
            d.book.active().segments.last().unwrap().text,
            "old browser tail"
        );
        d.clear("transcript");
        d.event(tail);
        assert!(d.book.active().segments.is_empty());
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
    fn echoed_translations_are_hidden_and_an_old_line_can_be_retranslated() {
        let mut d = fixture();
        let sid = d.book.current_id.clone();
        let segment = &mut d.book.edit().segments[0];
        segment.text = "你好，你好。".into();
        segment.translation = " 你好, 你好!".into();
        assert_eq!(segment.translated(), None);
        assert!(!d.book.active().export().contains("你好, 你好!"));
        for result in ["你好，你好。", "Hello, hello!", "你好你好"] {
            d.event(json!({"kind":"translation", "sid":sid, "id":1, "original":"你好，你好。", "text":result}));
        }
        assert_eq!(
            d.book.active().segments[0].translated(),
            Some("Hello, hello!")
        );
        assert!(d.book.active().export().contains("Hello, hello!"));
    }

    #[test]
    fn reply_language_switch_preserves_original_and_reuses_both_versions() {
        let mut d = fixture();
        let sid = d.book.current_id.clone();
        let t = d.book.edit().turns.last_mut().unwrap();
        t.text = "我们下午开会。".into();
        let id = t.id.clone();
        t.translating = true;
        let n = d.book.active().turns.len();
        d.event(
            json!({"kind":"reply_translation","sid":sid,"id":id,"english":true,
            "original":"我们下午开会。","text":"We meet this afternoon."}),
        );
        assert_eq!(
            d.shown().unwrap().displayed_text(),
            "We meet this afternoon."
        );
        assert!(d.cfg.english);
        assert!(d.book.active().export().contains("We meet this afternoon."));
        d.toggle_reply_language();
        assert_eq!(d.shown().unwrap().displayed_text(), "我们下午开会。");
        assert!(!d.cfg.english);
        d.toggle_reply_language();
        assert_eq!(
            d.shown().unwrap().displayed_text(),
            "We meet this afternoon."
        );
        assert_eq!(d.shown().unwrap().text, "我们下午开会。");
        assert_eq!(d.book.active().turns.len(), n);
        let stored = serde_json::to_vec(&d.book).unwrap();
        let loaded = Book::parse(&stored).unwrap();
        assert!(loaded.active().turns.last().unwrap().displayed_english());
    }

    #[test]
    fn failed_reply_translation_keeps_original_and_preferences() {
        let mut d = fixture();
        let sid = d.book.current_id.clone();
        let t = d.book.edit().turns.last_mut().unwrap();
        t.text = "原文".into();
        t.translating = true;
        let id = t.id.clone();
        d.event(json!({"kind":"reply_translation","sid":sid,"id":id,"english":true,"original":"原文","text":"原文"}));
        assert!(!d.cfg.english);
        let shown = d.shown().unwrap();
        assert!(!shown.translating);
        assert!(shown.reply_translation.is_none());
        assert_eq!(shown.displayed_text(), "原文");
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
