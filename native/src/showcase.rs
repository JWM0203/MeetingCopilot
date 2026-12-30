//! An in-memory walkthrough. Recording uses the app's own render target.
use super::*;
use std::path::PathBuf;

pub const LINES: [(&str, u64, bool); 7] = [
    ("这周两间教室都试过了吗？", 683, false),
    (
        "都试过了。老师说打开浏览器就能投票，比上周顺手多了。",
        696,
        true,
    ),
    ("学生那边呢？还有人掉线吗？", 707, false),
    (
        "二班有三位同学掉线，都坐在后排，当时大家正好在一起登录。",
        713,
        true,
    ),
    ("那下周能直接推广到整个年级吗？", 740, false),
    ("如果周三还是掉线，有没有备用方案？", 759, false),
    ("那谁来跟年级组沟通？", 778, false),
];
pub fn translation(id: u64) -> &'static str {
    [
        "Have both classes tried it?",
        "Teachers can open a browser and start a poll.",
        "Did any students disconnect?",
        "Three students at the back of class two lost their connection.",
        "Can we roll this out to the entire grade next week?",
        "What is our backup plan for Wednesday?",
        "Who will update the grade team?",
    ]
    .get(id.saturating_sub(1) as usize)
    .copied()
    .unwrap_or("")
}
pub fn reply(q: &str, en: bool, brief: bool) -> Turn {
    let (lead, body) = if q.contains("备用") && en {
        (
            "I’ll stagger sign-ins.",
            "I’ll record the time and seat numbers, then work with our network team.",
        )
    } else if en {
        ("I’d start with one more class.","On Wednesday I’ll run another full-class test and watch for dropouts in the back row. If it goes well, I’ll send the guide to the grade team on Friday.")
    } else if q.contains("备用") {
        (
            "我会先分批登录，让课照常上。",
            "我把掉线的位置和时间记下来，课后再请网管一起排查。全年级推广先等一等。",
        )
    } else if q.contains("沟通") {
        (
            "我来跟年级组沟通。",
            "周三测试结束后，我把结果发到群里。周五再同步操作指南。",
        )
    } else if q.contains("推广") {
        ("我建议先加一个班。","周三我会让全班再一起登录一次，看看后排还掉不掉线。没问题的话，周五就把操作指南发给年级组。")
    } else {
        (
            "二班有三位同学掉线。",
            "他们都坐在后排。我想先对调前后排设备，看看问题是跟着设备走，还是跟座位有关。",
        )
    };
    Turn {
        id: uid(),
        kind: "segment".into(),
        label: q.into(),
        status: "done".into(),
        text: if brief {
            lead.into()
        } else {
            format!("{lead}\n{body}")
        },
        ..Default::default()
    }
}
pub fn sample(cfg: &mut Config, b: &mut Book) {
    cfg.setup = true;
    cfg.hud = false;
    cfg.continuous = true;
    cfg.stealth = false;
    let s = b.edit();
    s.created_at = now() - 746000;
    s.name = "课堂投票试点复盘".into();
    for (t, sec, me) in LINES.iter().take(5) {
        let at = s.created_at + sec * 1000;
        s.push(Segment {
            me: *me,
            text: t.to_string(),
            start_ts: at,
            end_ts: at + 2000,
            ..Default::default()
        });
    }
    s.turns.push(reply(LINES[4].0, false, false));
}
pub fn backdrop(ui: &Ui, area: Rect, blur: bool) {
    // These assets are the prototype's empty backdrops, never screenshots of a user's desktop.
    let scene = appearance::scene(ui.ctx());
    let id = egui::Id::new(("demo-scene", scene, blur));
    let texture = ui
        .data(|d| d.get_temp::<egui::TextureHandle>(id))
        .unwrap_or_else(|| {
            let bytes: &[u8] = match (scene, blur) {
                (1, true) => include_bytes!("../demo/conference-blur.jpg"),
                (1, false) => include_bytes!("../demo/conference.jpg"),
                (2, true) => include_bytes!("../demo/document-blur.jpg"),
                (2, false) => include_bytes!("../demo/document.jpg"),
                (_, true) => include_bytes!("../demo/lake-blur.jpg"),
                (_, false) => include_bytes!("../demo/lake.jpg"),
            };
            let img = image::load_from_memory(bytes)
                .expect("embedded demo scene")
                .to_rgb8();
            let tex = ui.ctx().load_texture(
                "demo-scene",
                egui::ColorImage::from_rgb(
                    [img.width() as usize, img.height() as usize],
                    img.as_raw(),
                ),
                egui::TextureOptions::LINEAR,
            );
            ui.data_mut(|d| d.insert_temp(id, tex.clone()));
            tex
        });
    ui.painter()
        .image(texture.id(), area, r(0., 0., 1., 1.), Color32::WHITE);
}
pub struct Recording {
    dir: PathBuf,
    idx: usize,
    wait: u8,
}
impl Recording {
    pub fn new(dir: PathBuf) -> Self {
        std::fs::create_dir_all(&dir).unwrap();
        Self {
            dir,
            idx: 0,
            wait: 3,
        }
    }
    pub fn step(&mut self, ctx: &egui::Context, app: &mut Desk) {
        let shot = ctx.input(|i| {
            i.events.iter().find_map(|e| {
                if let egui::Event::Screenshot { image, .. } = e {
                    Some(image.clone())
                } else {
                    None
                }
            })
        });
        if let Some(img) = shot {
            let bytes: Vec<u8> = img
                .pixels
                .iter()
                .flat_map(|c| c.to_srgba_unmultiplied())
                .collect();
            image::save_buffer(
                self.dir.join(format!("{:02}.png", self.idx)),
                &bytes,
                img.width() as u32,
                img.height() as u32,
                image::ColorType::Rgba8,
            )
            .unwrap();
            self.idx += 1;
            self.wait = 2;
            match self.idx {
                1 => app.next_sample(),
                2 => app.focus = true,
                3 => {
                    app.focus = false;
                    app.page(Page::Look)
                }
                4..=7 => app.draft.alpha = 55 + (self.idx - 3) as u8 * 10,
                8 => {
                    app.draft.alpha = 70;
                    app.draft.light = true
                }
                9 => app.page(Page::Model),
                10 => app.draft.backend = "cloud-realtime".into(),
                11 => app.page(Page::Audio),
                12 => {
                    app.close_page();
                    app.menu = Some(Menu::Add)
                }
                13 => {
                    app.menu = None;
                    app.cfg.light = true;
                    app.cfg.alpha = 85;
                    app.focus = true
                }
                14 => {
                    app.focus = false;
                    app.cfg.ui_en = true;
                    app.cfg.english = true;
                    app.ask("segment", LINES[5].0.into())
                }
                15 => {
                    app.cfg.ui_en = false;
                    app.cfg.english = false;
                    app.ask("segment", LINES[5].0.into());
                    app.cfg.light = false;
                    app.page(Page::Files)
                }
                16 => app.page(Page::Other),
                17 => {
                    app.close_page();
                    app.menu = Some(Menu::More)
                }
                18 => {
                    app.menu = None;
                    ctx.send_viewport_cmd(Cmd::InnerSize(vec2(640., 380.)));
                    self.wait = 5;
                }
                19 => {
                    app.cfg.english = false;
                    app.cfg.alpha = 55;
                    app.toggle_reply_language();
                    ctx.send_viewport_cmd(Cmd::InnerSize(vec2(940., 560.)));
                    self.wait = 5;
                }
                20 => {
                    app.page(Page::Audio);
                    app.audio_asr = true;
                    app.draft.backend = "local".into();
                }
                21 => app.draft.backend = "cloud".into(),
                22 => app.draft.backend = "cloud-realtime".into(),
                23 => app.draft.backend = "local-realtime".into(),
                24 => {
                    app.close_page();
                    app.menu = Some(Menu::Opacity);
                }
                25..=30 => app.cfg.alpha = [40, 25, 15, 40, 75, 100][self.idx - 25],
                31 => {
                    app.cfg.alpha = 55;
                    app.cfg.frost = false;
                }
                32 => {
                    app.cfg.frost = true;
                }
                33 => {
                    appearance::choose(ctx, 1);
                    app.cfg.frost = false;
                }
                34 => app.cfg.frost = true,
                35 => {
                    appearance::choose(ctx, 2);
                    app.cfg.frost = false;
                }
                36 => app.cfg.frost = true,
                37 => {
                    app.menu = None;
                    appearance::choose(ctx, 0);
                    app.page(Page::Plan);
                }
                38 => app.page(Page::Model),
                39 => app.page(Page::Audio),
                40 => app.page(Page::Review),
                41 => {
                    app.close_page();
                    if !app.double {
                        app.bilingual();
                    }
                    app.scroll_end = true;
                }
                42 => app.page(Page::Other),
                43 => app.recorder.begin(shortcut_ui::Slot::Toggle),
                44 | 45 => {
                    let modifiers = if cfg!(target_os = "macos") {
                        egui::Modifiers::MAC_CMD
                    } else {
                        egui::Modifiers::CTRL | egui::Modifiers::ALT
                    };
                    let mut input = egui::RawInput {
                        focused: true,
                        modifiers,
                        ..Default::default()
                    };
                    if self.idx == 45 {
                        input.events.push(egui::Event::Key {
                            key: Key::J,
                            physical_key: Some(Key::J),
                            pressed: true,
                            repeat: false,
                            modifiers,
                        });
                    }
                    app.recorder.input(&mut input, &mut app.draft);
                }
                46 => app.draft.ui_en = true,
                47 => {
                    app.close_page();
                    app.cfg.ui_en = true;
                    app.cfg.english = true;
                    app.ask("segment", LINES[5].0.into());
                    app.scroll_end = true;
                }
                48 => {
                    app.support_open = true;
                }
                49 => {
                    app.cfg.ui_en = false;
                    app.cfg.light = true;
                    ctx.send_viewport_cmd(Cmd::InnerSize(vec2(640., 380.)));
                    self.wait = 5;
                }
                50 => {
                    app.support_open = false;
                    ctx.send_viewport_cmd(Cmd::InnerSize(vec2(940., 560.)));
                    self.wait = 5;
                }
                51 => {
                    app.page(Page::Other);
                    app.draft.check_beta_updates = true;
                    app.updates = crate::updates::Check::Finished(
                        Ok(Some(crate::updates::Update {
                            version: semver::Version::parse("0.3.2-beta.1").unwrap(),
                            page: "https://github.com/JWM0203/MeetingCopilot/releases".into(),
                            beta: true,
                        })),
                        true,
                    );
                }
                _ => ctx.send_viewport_cmd(Cmd::Close),
            }
        }
        if self.wait == 1 {
            ctx.send_viewport_cmd(Cmd::Screenshot(Default::default()))
        }
        self.wait = self.wait.saturating_sub(1);
        ctx.request_repaint()
    }
}
impl Desk {
    pub fn next_sample(&mut self) {
        if !self.demo {
            return;
        }
        let i = 5 + self.demo_n % 2;
        self.demo_n += 1;
        let (question, sec, me) = LINES[i];
        let s = self.book.edit();
        let ts = s.created_at + sec * 1000;
        self.chosen = Some(s.push(Segment {
            text: question.into(),
            start_ts: ts,
            end_ts: ts + 2000,
            me,
            ..Default::default()
        }));
        self.scroll_end = true;
        if self.cfg.continuous {
            self.ask("continuous", question.into())
        }
    }
}
