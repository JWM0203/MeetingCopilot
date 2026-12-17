use super::*;
use crate::settings::{label, row, subtle, title, toggle};
use egui::{Id, Order};

// Stored in the current egui context only. There is a single active popup.
#[derive(Clone)]
struct Navigation {
    menu: Menu,
    opener: Id,
    selected: usize,
    count: usize,
    tabbing: bool,
}

fn navigation_id() -> Id {
    Id::new("mc-menu-navigation")
}

fn opener_id(ui: &Ui, menu: Menu) -> Id {
    let base = ui.id().with(Id::new("base"));
    base.with(match menu {
        Menu::More => "more",
        Menu::Add => "add",
        Menu::Sessions => "session",
        Menu::History => "history",
        Menu::Privacy => "privacy",
        Menu::Opacity => "opacity",
        // The answer scroll area and its horizontal toolbar each add a child Ui.
        Menu::Size => {
            return base
                .with(Id::new("answer"))
                .with(Id::from("child"))
                .with(Id::from("child"))
                .with("Aa")
        }
    })
}

/// Called by the first interactive control inside a preview popup.
pub(crate) fn take_popup_focus(ui: &Ui) -> bool {
    let id = ui.layer_id().id.with("initial-focus");
    ui.data_mut(|d| d.remove_temp::<bool>(id).unwrap_or(false))
}

fn focus_opener(ctx: &egui::Context) {
    if let Some(nav) = ctx.data(|d| d.get_temp::<Navigation>(navigation_id())) {
        ctx.memory_mut(|m| m.request_focus(nav.opener));
        ctx.data_mut(|d| {
            d.remove::<Navigation>(navigation_id());
            d.insert_temp(navigation_id().with("restored"), nav.opener);
        });
        ctx.request_repaint();
    }
}

fn moved_index(current: usize, count: usize, down: bool) -> usize {
    if count == 0 {
        return 0;
    }
    if down {
        (current + 1) % count
    } else {
        (current + count - 1) % count
    }
}

fn source_count(session: &Session, docs: &[String]) -> usize {
    let files = if !session.rag {
        0
    } else if session.paths.is_empty() && !session.selected_only {
        docs.len()
    } else {
        docs.iter().filter(|p| session.paths.contains(p)).count()
    };
    files + usize::from(!session.resume_text.is_empty()) + usize::from(!session.jd_text.is_empty())
}

fn speech_turn(session: &Session, chosen: Option<u64>) -> Option<(usize, u64)> {
    let line = chosen.and_then(|id| session.segments.iter().find(|s| s.id == id));
    session
        .turns
        .iter()
        .enumerate()
        .rev()
        .find_map(|(i, turn)| {
            if !matches!(turn.kind.as_str(), "segment" | "continuous") {
                return None;
            }
            let candidate =
                line.or_else(|| session.segments.iter().rev().find(|s| s.text == turn.label))?;
            (candidate.text == turn.label).then_some((i, candidate.id))
        })
}

impl Desk {
    /// Return to an existing answer without making a second paid request.
    pub fn return_to_speech(&mut self) {
        if let Some((index, line)) = speech_turn(self.book.active(), self.chosen) {
            self.chosen = Some(line);
            self.cursor = (index + 1 < self.book.active().turns.len()).then_some(index);
            self.scroll_answer = true;
        } else {
            self.focus = false;
            self.scroll_end = true;
            self.note(self.t("请点选发言后提词", "Select a transcript line for an answer"));
        }
    }

    pub fn menu_keys(&mut self, ctx: &egui::Context) -> bool {
        if self.menu.is_none() {
            ctx.data_mut(|d| d.remove::<Navigation>(navigation_id()));
            // egui considers all focused widgets keyboard input, even icon
            // buttons. Release a restored button for unmodified letter keys,
            // while leaving text editors and Space/Enter activation alone.
            let id = navigation_id().with("restored");
            if let Some(opener) = ctx.data(|d| d.get_temp::<Id>(id)) {
                let still_focused = ctx.memory(|m| m.has_focus(opener));
                let letter = ctx.input(|i| i.events.iter().any(|e| matches!(e,
                    egui::Event::Key {key:Key::F|Key::H|Key::M|Key::N|Key::R|Key::T|Key::Slash,pressed:true,repeat:false,modifiers,..}
                        if modifiers.is_none()
                )));
                if !still_focused || letter {
                    ctx.data_mut(|d| d.remove::<Id>(id));
                    if still_focused
                        && ctx
                            .read_response(opener)
                            .is_some_and(|r| r.sense == Sense::click())
                    {
                        ctx.memory_mut(|m| m.surrender_focus(opener));
                    }
                }
            }
        }
        if self.page.is_none() && self.rename.is_none() && self.confirming.is_none() {
            let command = ctx.input(|i| {
                i.events.iter().find_map(|event| match event {
                    egui::Event::Key {
                        key: key @ (Key::K | Key::Comma),
                        pressed: true,
                        repeat: false,
                        modifiers,
                        ..
                    } if modifiers.command && !modifiers.alt && !modifiers.shift => Some(*key),
                    _ => None,
                })
            });
            if let Some(key) = command {
                ctx.input_mut(|i| {
                    i.consume_key(egui::Modifiers::COMMAND, key);
                });
                if key == Key::Comma {
                    self.page(Page::Look);
                } else if self.menu == Some(Menu::More) {
                    self.menu = None;
                    focus_opener(ctx);
                } else {
                    self.menu = Some(Menu::More);
                }
                return true;
            }
        }
        let Some(item) = self.menu else { return false };
        if ctx.input(|i| i.key_pressed(Key::Escape)) {
            self.menu = None;
            focus_opener(ctx);
            return true;
        }
        if item == Menu::Opacity {
            // Let egui handle Tab within the preview and dismiss it as soon as
            // keyboard focus leaves the preview's own layer.
            let tab = ctx.input(|i| i.key_pressed(Key::Tab));
            if let Some(mut nav) = ctx.data(|d| d.get_temp::<Navigation>(navigation_id())) {
                if nav.menu == item && nav.tabbing {
                    let focus = ctx
                        .memory(|m| m.focused())
                        .and_then(|id| ctx.read_response(id));
                    if focus.is_none_or(|r| r.layer_id.id != Id::new(("menu", item as u8))) {
                        self.menu = None;
                        ctx.data_mut(|d| d.remove::<Navigation>(navigation_id()));
                        return true;
                    }
                }
                nav.tabbing = tab;
                ctx.data_mut(|d| d.insert_temp(navigation_id(), nav));
                if tab {
                    ctx.request_repaint();
                }
            }
            return true;
        }
        if ctx.input(|i| i.key_pressed(Key::Tab)) {
            self.menu = None;
            focus_opener(ctx);
            return true;
        }
        if item != Menu::Privacy {
            let up = ctx.input(|i| i.key_pressed(Key::ArrowUp));
            let down = ctx.input(|i| i.key_pressed(Key::ArrowDown));
            if up || down {
                ctx.data_mut(|d| {
                    if let Some(mut nav) = d.get_temp::<Navigation>(navigation_id()) {
                        nav.selected = moved_index(nav.selected, nav.count, down);
                        d.insert_temp(navigation_id(), nav);
                    }
                });
                ctx.request_repaint();
            }
        }
        true
    }

    pub fn popup(&mut self, ui: &mut Ui, p: Palette, same: bool) {
        let item = self.menu.unwrap();
        let anchor = match item {
            Menu::Sessions => pos2(18., 50.),
            Menu::More => pos2(ui.max_rect().right() - 239., 46.),
            Menu::Opacity => pos2(
                ui.max_rect().right()
                    - if ui.max_rect().width() >= 858. {
                        422.
                    } else {
                        370.
                    },
                52.,
            ),
            Menu::Privacy => pos2(ui.max_rect().right() - 315., 49.),
            Menu::History => pos2(ui.max_rect().right() - 340., 100.),
            _ => pos2(
                (ui.max_rect().right() * 0.4).max(128.),
                (ui.max_rect().bottom() - 288.).max(45.),
            ),
        };
        let ctx = ui.ctx().clone();
        let mut dismiss = false;
        let cached = ctx.data(|d| d.get_temp::<Navigation>(navigation_id()));
        let fresh = !same || cached.as_ref().is_none_or(|n| n.menu != item);
        let mut nav = if fresh {
            let opener = if item == Menu::History
                && cached.as_ref().is_some_and(|nav| nav.menu == Menu::More)
            {
                opener_id(ui, Menu::More)
            } else {
                opener_id(ui, item)
            };
            Navigation {
                menu: item,
                opener,
                selected: 0,
                count: 0,
                tabbing: false,
            }
        } else {
            cached.unwrap()
        };
        nav.count = 0;
        let preview = matches!(item, Menu::Privacy | Menu::Opacity);
        let popup = egui::Area::new(egui::Id::new(("menu", item as u8)))
            .order(Order::Foreground)
            .fixed_pos(anchor)
            .movable(false);
        let pop = popup.show(&ctx, |ui| {
            if fresh && preview {
                let id = ui.layer_id().id.with("initial-focus");
                ui.data_mut(|d| d.insert_temp(id, true));
            }
            egui::Frame::popup(ui.style())
                .fill(if item == Menu::Opacity && p.panel.r() < 100 {
                    rgb(0x25282b)
                } else {
                    p.panel
                })
                .corner_radius(12)
                .inner_margin(if item == Menu::Opacity { 15 } else { 10 })
                .show(ui, |ui| {
                    let width = match item {
                        Menu::History => 290.,
                        Menu::Opacity => 235.,
                        Menu::Privacy => 259.,
                        _ => 201.,
                    };
                    ui.set_width(width);
                    ui.spacing_mut().item_spacing.y = 2.;
                    egui::ScrollArea::vertical()
                        .max_height(ctx.screen_rect().height() - anchor.y - 33.)
                        .show(ui, |ui| {
                            dismiss = self.menu_body(ui, p, item, width, &mut nav);
                        });
                });
        });
        ctx.data_mut(|d| d.insert_temp(navigation_id(), nav));
        if dismiss {
            self.menu = None;
            if self.page.is_none()
                && self.confirming.is_none()
                && self.rename.is_none()
                && !self.hidden
            {
                focus_opener(&ctx);
            }
        } else if same && pop.response.clicked_elsewhere() {
            self.menu = None
        }
    }
    fn menu_body(
        &mut self,
        ui: &mut Ui,
        p: Palette,
        item: Menu,
        width: f32,
        nav: &mut Navigation,
    ) -> bool {
        let ctx = ui.ctx().clone();
        let en = self.cfg.ui_en;
        let t = |a, b| label(en, a, b);
        let mut dismiss = false;
        let mut action = |ui: &mut Ui, name: &str, hot: &str| {
            let (rect, resp) = ui.allocate_exact_size(vec2(width, 29.), Sense::click());
            let selected = nav.count == nav.selected;
            nav.count += 1;
            if selected {
                if !ctx.memory(|m| m.has_focus(resp.id)) {
                    resp.request_focus();
                    resp.scroll_to_me(None);
                    ctx.request_repaint();
                }
                ctx.memory_mut(|m| {
                    m.set_focus_lock_filter(
                        resp.id,
                        egui::EventFilter {
                            vertical_arrows: true,
                            horizontal_arrows: true,
                            ..Default::default()
                        },
                    )
                });
            }
            if resp.hovered() || selected {
                ui.painter().rect_filled(rect, 6, p.pill);
            }
            let mut content = rect.shrink2(vec2(8., 0.));
            if !hot.is_empty() {
                let badge = ui.painter().text(
                    rect.right_center() - vec2(8., 0.),
                    Align2::RIGHT_CENTER,
                    hot,
                    font(12.),
                    p.dim,
                );
                content.max.x = badge.left() - 5.;
            }
            text(ui, content, name, font(13.), p.text);
            resp.clicked()
        };
        match item {
            Menu::Privacy => {
                title(ui, p, t("隐身模式", "Capture protection"));
                let state = match self.protected {
                    _ if self.demo => t("演示未启用", "Demo only"),
                    Some(true) => t("已开启", "On"),
                    Some(false) => t("已关闭", "Off"),
                    None => t("无法确认", "Unknown"),
                };
                row(ui, p, t("当前窗口", "This window"), |ui| {
                    ui.label(RichText::new(state).color(if self.protected == Some(true) {
                        p.accent
                    } else {
                        p.text
                    }));
                });
                ui.separator();
                let mut next = self.cfg.stealth;
                toggle(
                    ui,
                    p,
                    t("下次启动开启隐身", "Protect on next launch"),
                    &mut next,
                );
                if next != self.cfg.stealth {
                    let mut cfg = self.cfg.clone();
                    cfg.stealth = next;
                    self.save_cfg(cfg);
                }
                ui.add_space(4.);
                subtle(
                    ui,
                    p,
                    if self.demo {
                        t(
                            "仅预览开关。演示窗口仍可被共享或录制。",
                            "Preview only. The demo can still be recorded.",
                        )
                    } else if self.protection_warning() {
                        t(
                            "保护状态与启动设置不符，请暂停共享并检查。",
                            "Unexpected protection state. Pause sharing and check.",
                        )
                    } else if self.launch_protection != self.cfg.stealth {
                        t(
                            "完整退出并重启后生效。当前窗口状态未变。",
                            "Quit and reopen to apply. This window is unchanged.",
                        )
                    } else if self.protected == Some(true) {
                        t(
                            "请只共享目标文档。直接共享此窗口可能露出下层内容。",
                            "Share the intended document. Sharing this window can expose what is behind it.",
                        )
                    } else {
                        t(
                            "共享前请从接收端核对效果。",
                            "Check the receiver’s view before sharing.",
                        )
                    },
                );
                ui.add_space(6.);
            }
            Menu::Opacity => {
                self.quick_appearance(ui, p, en);
            }
            Menu::Size => {
                for (v, zh, eng) in [
                    (87, "小", "Small"),
                    (100, "标准", "Standard"),
                    (122, "大", "Large"),
                ] {
                    if action(ui, t(zh, eng), if v == self.cfg.scale { "✓" } else { "" }) {
                        let mut c = self.cfg.clone();
                        c.scale = v;
                        self.save_cfg(c);
                        dismiss = true
                    }
                }
            }
            Menu::History => {
                title(ui, p, t("回答历史", "Previous answers"));
                if self.book.active().turns.is_empty() {
                    subtle(ui, p, t("暂无回答", "No answers yet"));
                }
                for (i, turn) in self.book.active().turns.iter().enumerate().rev() {
                    if action(ui, &short(&turn.label, 19), "") {
                        self.cursor = Some(i);
                        self.scroll_answer = true;
                        dismiss = true
                    }
                }
            }
            Menu::Sessions => {
                if action(ui, t("新建会议", "New meeting"), "+") {
                    self.add();
                    dismiss = true
                }
                if action(ui, t("重命名", "Rename"), "") {
                    self.rename = Some(self.book.active().display_name(en).to_owned());
                    dismiss = true
                }
                if action(ui, t("导出转写与问答", "Export transcript & Q&A"), "TXT") {
                    self.export();
                    dismiss = true
                }
                if action(ui, t("删除当前会议", "Delete meeting"), "") {
                    self.confirming = Some("delete");
                    dismiss = true
                }
                if self.undo.is_some() && action(ui, t("撤销删除", "Undo delete"), "") {
                    self.restore();
                    dismiss = true
                }
                ui.separator();
                for i in 0..self.book.sessions.len() {
                    let s = &self.book.sessions[i];
                    if action(
                        ui,
                        &short(s.display_name(en), 13),
                        if s.id == self.book.current_id {
                            "✓"
                        } else {
                            ""
                        },
                    ) {
                        self.change(i);
                        dismiss = true;
                        break;
                    }
                }
            }
            Menu::Add => {
                title(ui, p, t("快捷提问", "Quick questions"));
                for (zh, eng) in [
                    ("总结会议", "Summarize meeting"),
                    ("列出行动项", "List next actions"),
                ] {
                    if action(ui, t(zh, eng), "") {
                        self.ask("free", t(zh, eng).into());
                        dismiss = true
                    }
                }
                if action(ui, t("回到当前发言", "Back to current line"), "") {
                    self.return_to_speech();
                    dismiss = true;
                }
                ui.separator();
                if action(
                    ui,
                    t("截图提问", "Ask about a region"),
                    if self.demo { t("示例", "Demo") } else { "" },
                ) {
                    self.shot();
                    dismiss = true
                }
                let available = if self.cfg.library_active() || self.demo {
                    self.docs.as_slice()
                } else {
                    &[]
                };
                let count = source_count(self.book.active(), available);
                let badge = if count == 0 {
                    String::new()
                } else if en {
                    count.to_string()
                } else {
                    format!("{count} 份")
                };
                if action(ui, t("会议资料库", "Meeting library"), &badge) {
                    self.page(Page::Files)
                }
                if action(ui, t("回答与模型", "Answer models"), "") {
                    self.page(Page::Model)
                }
                if !self.demo {
                    ui.separator();
                }
                if !self.demo && action(ui, t("导入简历", "Import résumé"), "") {
                    self.import("resume");
                    dismiss = true
                }
                if !self.demo && action(ui, t("导入岗位说明", "Import job description"), "") {
                    self.import("jd");
                    dismiss = true
                }
            }
            Menu::More => {
                title(ui, p, t("常用操作", "Common actions"));
                if action(
                    ui,
                    t("持续回答", "Continuous answers"),
                    if self.cfg.continuous {
                        t("✓ 开", "✓ On")
                    } else {
                        t("关", "Off")
                    },
                ) {
                    let mut c = self.cfg.clone();
                    c.continuous = !c.continuous;
                    if self.save_cfg(c) {
                        let message = if self.cfg.continuous {
                            t("已开启持续回答", "Continuous answers enabled")
                        } else {
                            self.auto = None;
                            t(
                                "点选发言后提词",
                                "Select a transcript line to get an answer",
                            )
                        };
                        self.note(message);
                    }
                    dismiss = true
                }
                let focus = if self.focus {
                    t("显示转写", "Show transcript")
                } else {
                    t("专注提词", "Focus mode")
                };
                if action(ui, focus, "F") {
                    self.focus = !self.focus;
                    dismiss = true
                }
                let bilingual = if self.double {
                    t("关闭双语转写", "Hide translations")
                } else {
                    t("双语转写", "Bilingual transcript")
                };
                if action(ui, bilingual, if self.double { "✓  T" } else { "T" }) {
                    self.bilingual();
                    dismiss = true
                }
                let dark = ui.visuals().dark_mode;
                let theme = if dark {
                    t("切换到浅色", "Switch to light")
                } else {
                    t("切换到深色", "Switch to dark")
                };
                if action(ui, theme, "") {
                    let mut c = self.cfg.clone();
                    c.light = dark;
                    c.system_theme = false;
                    self.save_cfg(c);
                    dismiss = true
                }
                if action(ui, t("隐藏窗口", "Hide window"), "H") {
                    self.hide(&ctx, true);
                    dismiss = true;
                }
                ui.separator();
                if action(ui, t("会议资料库", "Meeting library"), "") {
                    self.page(Page::Files)
                }
                if action(
                    ui,
                    t("截图提问", "Ask about a region"),
                    if self.demo { t("示例", "Demo") } else { "" },
                ) {
                    self.shot();
                    dismiss = true
                }
                if action(ui, t("导出转写与问答", "Export meeting"), "TXT") {
                    self.export();
                    dismiss = true
                }
                ui.separator();
                if action(ui, t("音频与诊断", "Audio & diagnostics"), "") {
                    self.page(Page::Audio)
                }
                if action(ui, t("快捷键与延迟", "Shortcuts & latency"), "") {
                    self.page(Page::Other)
                }
                if action(ui, t("设置", "Settings"), "Ctrl ,") {
                    self.page(Page::Look)
                }
                if action(ui, t("帮助与诊断", "Help & diagnostics"), "") {
                    self.page(Page::Help)
                }
                ui.separator();
                if action(ui, t("回答历史", "Answer history"), "›") {
                    self.menu = Some(Menu::History)
                }
                if action(ui, t("清空转写", "Clear transcript"), "") {
                    self.confirming = Some("transcript");
                    dismiss = true
                }
                if action(ui, t("清空回答", "Clear answers"), "") {
                    self.confirming = Some("answers");
                    dismiss = true
                }
                ui.separator();
                if action(ui, t("退出", "Quit"), "") {
                    self.quit(&ctx);
                    dismiss = true
                }
            }
        }
        dismiss
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn arrows_wrap_in_both_directions_including_short_lists() {
        assert_eq!(moved_index(0, 6, false), 5);
        assert_eq!(moved_index(5, 6, true), 0);
        assert_eq!(moved_index(3, 6, false), 2);
        assert_eq!(moved_index(0, 1, true), 0);
        assert_eq!(moved_index(0, 0, false), 0);
    }

    #[test]
    fn back_to_speech_uses_the_matching_answer_without_duplicate_requests() {
        let session = Session {
            segments: vec![
                Segment {
                    id: 3,
                    text: "alpha".into(),
                    ..Default::default()
                },
                Segment {
                    id: 4,
                    text: "beta".into(),
                    ..Default::default()
                },
                Segment {
                    id: 5,
                    text: "not answered".into(),
                    ..Default::default()
                },
            ],
            turns: [
                ("segment", "alpha"),
                ("continuous", "beta"),
                ("free", "alpha"),
                ("vision", "beta"),
            ]
            .into_iter()
            .map(|(kind, label)| Turn {
                kind: kind.into(),
                label: label.into(),
                ..Default::default()
            })
            .collect(),
            ..Default::default()
        };
        assert_eq!(speech_turn(&session, Some(3)), Some((0, 3)));
        assert_eq!(speech_turn(&session, None), Some((1, 4)));
        assert_eq!(speech_turn(&session, Some(5)), None);
    }

    #[test]
    fn count_only_material_in_scope_including_an_explicit_empty_scope() {
        let docs = vec!["a".into(), "b".into()];
        let mut session = Session {
            resume_text: "material".into(),
            ..Default::default()
        };
        assert_eq!(source_count(&session, &docs), 1);
        session.rag = true;
        assert_eq!(source_count(&session, &docs), 3);
        session.selected_only = true;
        assert_eq!(source_count(&session, &docs), 1);
        session.paths = vec!["a".into(), "deleted".into()];
        assert_eq!(source_count(&session, &docs), 2);
    }
}
