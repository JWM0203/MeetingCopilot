use super::*;
use crate::desk::Hint;
use egui::Align;
use std::time::Duration;
impl eframe::App for Desk {
    fn raw_input_hook(&mut self, _: &egui::Context, input: &mut egui::RawInput) {
        if self.hidden {
            self.recorder = Default::default();
        }
        if self.record.is_none() {
            self.recorder.input(input, &mut self.draft);
        }
    }
    fn clear_color(&self, _: &egui::Visuals) -> [f32; 4] {
        [0.; 4]
    }
    fn update(&mut self, ctx: &egui::Context, _: &mut eframe::Frame) {
        self.poll();
        if self.quitting {
            if !self.inputs.iter().any(|i| i.stopping) {
                self.flush();
                ctx.send_viewport_cmd(Cmd::Close);
                return;
            }
        } else if !self.demo
            && ctx.input(|i| i.viewport().close_requested())
            && self.inputs.iter().any(|a| a.active() || a.stopping)
        {
            ctx.send_viewport_cmd(Cmd::CancelClose);
            self.quit(ctx);
        }
        if let Some(mut rec) = self.record.take() {
            rec.step(ctx, self);
            self.record = Some(rec)
        }
        let last_menu = self.menu;
        let light = if self.view().system_theme {
            ctx.system_theme()
                .map_or(self.view().light, |v| v == egui::Theme::Light)
        } else {
            self.view().light
        };
        #[cfg(target_os = "macos")]
        if !self.demo && self.requested_protection && self.protected != Some(true) {
            self.tray_actions(ctx, light);
            // Never draw the meeting into the ordinary surface on a failed frame.
            // Render only a recovery action. Require an explicit click to go back.
            egui::CentralPanel::default().show(ctx, |ui| {
                ui.centered_and_justified(|ui| {
                    if ui.button(self.t(
                        "保护不可用。请先停止共享，再点此关闭隐身并恢复窗口。",
                        "Protection unavailable. Stop sharing, then click to turn it off and restore.",
                    )).clicked() {
                        self.set_protection(false);
                    }
                });
            });
            ctx.request_repaint_after(Duration::from_millis(250));
            return;
        }
        self.keys(ctx, light);
        let blur = self.view().frost && self.view().alpha < 100;
        if !self.demo && self.glass != Some(blur) {
            platform::glass(self.hwnd, blur);
            self.glass = Some(blur);
            if self.protected.is_some() {
                self.protected = platform::protected(self.hwnd)
            }
        }
        if ctx.style().visuals.dark_mode == light {
            ctx.set_visuals(if light {
                egui::Visuals::light()
            } else {
                egui::Visuals::dark()
            })
        }
        let p = Palette::new(light);
        let a = self.view().alpha;
        ctx.style_mut(|s| {
            s.url_in_tooltip = false;
            s.explanation_tooltips = false;
            s.visuals.selection.bg_fill = alpha(p.accent, 66);
            s.visuals.selection.stroke = Stroke::new(1., p.accent);
            s.visuals.widgets.active.fg_stroke.color = p.accent;
            s.visuals.widgets.hovered.fg_stroke.color = p.fg;
            s.visuals.override_text_color = Some(p.text);
            s.visuals.extreme_bg_color = p.field;
            s.visuals.panel_fill = p.panel;
            s.visuals.window_fill = p.panel;
        });
        egui::CentralPanel::default()
            .frame(egui::Frame::NONE)
            .show(ctx, |ui| {
                let bounds = ui.max_rect();
                let radius = if self.demo {
                    12
                } else {
                    platform::WINDOW_RADIUS
                };
                if self.demo {
                    showcase::backdrop(ui, bounds, blur)
                } else {
                    let px = |v: f32| (v * ctx.pixels_per_point()).round() as i32;
                    let outline = (px(bounds.width()), px(bounds.height()), px(radius as f32));
                    if self.outline != Some(outline)
                        && !self.hidden
                        && platform::clip_corners(self.hwnd, outline.0, outline.1, outline.2)
                    {
                        self.outline = Some(outline);
                        self.protected = platform::protected(self.hwnd);
                    }
                }
                ui.painter().rect_filled(
                    bounds,
                    radius,
                    alpha(p.base, (a as f32 * 2.55).round() as u8),
                );
                ui.painter().rect_stroke(
                    bounds.shrink(0.5),
                    radius,
                    Stroke::new(1., p.line),
                    egui::StrokeKind::Inside,
                );
                let w = bounds.width();
                let h = bounds.height();
                let tight = w <= 750. || h <= 465.;
                let drawer = self.page.is_some();
                let sheet_w = if tight { 338. } else { 374. };
                let main_w = w;
                let th = if tight { 46. } else { 58. };
                let main = r(0., 0., main_w, h);
                let mut base = section(ui, "base", main);
                if drawer || self.confirming.is_some() || self.rename.is_some() || self.support_open
                {
                    base.disable()
                }
                self.header(&mut base, p, r(0., 0., main_w, th), tight);
                let lh = if self.protection_warning() { 26. } else { 0. };
                if lh > 0. {
                    text(
                        &base,
                        r(14., th, w - 28., lh),
                        self.t(
                            "窗口保护未确认，请暂停敏感内容的共享。",
                            "Window protection unconfirmed. Pause sensitive sharing.",
                        ),
                        font(12.),
                        rgb(0xffb692),
                    )
                }
                let mut top = th + lh;
                if let Some(hint) = self.visible_hint() {
                    let strip = r(0., top, main_w, 33.);
                    self.inline_hint(&mut base, p, strip, hint);
                    top = strip.bottom();
                }
                let left = if self.focus {
                    0.
                } else {
                    (w * if tight { 0.40 } else { 0.38 }).round()
                };
                if left > 0. {
                    self.transcript(&mut base, p, r(0., top, left, h - top), tight)
                }
                let width = (main_w - left).min(832.);
                self.reading(
                    &mut base,
                    p,
                    r(left + (main_w - left - width) / 2., top, width, h - top),
                    tight || main_w < 490.,
                );
                if drawer {
                    // The sheet overlays the live meeting. Its header and the
                    // exposed area move the same protected top-level window.
                    let exposed = r(0., 0., w - sheet_w, h);
                    ui.painter()
                        .rect_filled(exposed, 0, alpha(rgb(0x101618), 40));
                    let shade = ui.interact(
                        exposed,
                        ui.id().with("sheet-backdrop"),
                        Sense::click_and_drag(),
                    );
                    if shade.drag_started() {
                        ctx.send_viewport_cmd(Cmd::StartDrag);
                    }
                    if shade.clicked() {
                        self.close_page()
                    } else {
                        self.settings(ui, p, r(w - sheet_w, 0., sheet_w, h), tight)
                    }
                }
                if self.menu.is_some() {
                    self.popup(ui, p, last_menu == self.menu)
                }
                if self.rename.is_some() || self.confirming.is_some() {
                    self.dialog(ui, p)
                }
                if self.support_open && support::show(ctx, p, self.cfg.ui_en) {
                    self.support_open = false;
                }
                if self.expires > now() && !self.notice.is_empty() {
                    let gal = ui.painter().layout(
                        self.notice.clone(),
                        font(13.),
                        p.fg,
                        w.min(510.) - 34.,
                    );
                    let rc =
                        Rect::from_center_size(pos2(w / 2., h - 42.), gal.size() + vec2(30., 18.));
                    ui.painter().rect_filled(rc, 9, p.panel);
                    ui.painter().rect_stroke(
                        rc,
                        9,
                        Stroke::new(1., p.line),
                        egui::StrokeKind::Inside,
                    );
                    ui.painter().galley(rc.min + vec2(15., 9.), gal, p.fg)
                }
                if !drawer && self.menu.is_none() && !self.hidden && !self.support_open {
                    let corner = r(w - 15., h - 15., 15., 15.);
                    let resp = ui
                        .interact(corner, ui.id().with("resize"), Sense::drag())
                        .on_hover_cursor(egui::CursorIcon::ResizeNwSe);
                    if resp.drag_started() {
                        ctx.send_viewport_cmd(Cmd::BeginResize(egui::ResizeDirection::SouthEast))
                    }
                }
            });
        #[cfg(target_os = "macos")]
        if !self.demo && self.requested_protection {
            // Last pass, after drawers, inline tooltips and overlays.
            let view = self.hwnd;
            ctx.debug_painter().add(egui::PaintCallback {
                rect: ctx.screen_rect(),
                callback: std::sync::Arc::new(eframe::egui_glow::CallbackFn::new(
                    move |info, _| {
                        let [w, h] = info.screen_size_px;
                        platform::present_protected(view, w as i32, h as i32);
                    },
                )),
            });
        }
        // Window input and tray commands wake the event loop independently.
        // Poll slow background work without keeping an idle window animated.
        let delay =
            if self.active.is_empty() && !self.inputs.iter().any(|i| i.active() || i.stopping) {
                if self.dirty != 0
                    || self.probe_busy
                    || self.local_install.running()
                    || self.shot_busy
                    || self.page.is_some()
                {
                    200
                } else {
                    950
                }
            } else if self.hidden {
                180
            } else if !self.active.is_empty() {
                65
            } else {
                100
            };
        let delay = if self.remote.is_some() {
            delay.min(150)
        } else {
            delay
        };
        ctx.request_repaint_after(Duration::from_millis(delay));
    }
}
impl Desk {
    pub(crate) fn inline_hint(&mut self, ui: &mut Ui, p: Palette, strip: Rect, hint: Hint) {
        self.mark_hint_shown(hint);
        let upgrade = hint == Hint::Upgrade;
        let message = if upgrade {
            self.t(
                "可用配置向导检查现有设置并测试连接。",
                "Review your settings and test connections in the setup wizard.",
            )
        } else if cfg!(target_os = "macos") {
            self.t(
                "从菜单栏的声波图标恢复窗口或退出。",
                "Use the waveform in the menu bar to show the window or quit.",
            )
        } else {
            self.t(
                "隐藏后仍在运行。点击托盘图标恢复窗口，右键打开菜单退出。",
                "Click the tray icon to restore the window. Right-click to find Quit.",
            )
        };
        ui.painter().rect_filled(strip, 0, p.muted);
        line(
            ui,
            strip.left(),
            strip.bottom(),
            strip.right(),
            strip.bottom(),
            p.line,
        );
        let y = strip.center().y - 13.;
        let dismiss = r(strip.right() - 90., y, 78., 26.);
        let action = r(dismiss.left() - 114., y, 110., 26.);
        let edge = if upgrade {
            action.left()
        } else {
            dismiss.left()
        };
        text(
            ui,
            r(16., strip.top(), edge - 20., strip.height()),
            message,
            font(12.),
            p.text,
        );
        if upgrade
            && button(
                ui,
                "review-setup",
                action,
                self.t("检查配置", "Check setup"),
                font(12.),
                p.accent,
                p,
                false,
            )
        {
            self.page(Page::Plan);
        }
        if button(
            ui,
            "dismiss-hint",
            dismiss,
            if upgrade {
                self.t("暂时跳过", "Not now")
            } else {
                self.t("知道了", "Got it")
            },
            font(12.),
            p.dim,
            p,
            false,
        ) {
            self.hint = None;
        }
    }

    pub fn hide(&mut self, ctx: &egui::Context, hidden: bool) {
        if hidden && self.demo {
            ctx.send_viewport_cmd(Cmd::Minimized(true));
            return;
        }
        if hidden && self.desktop.as_ref().is_none_or(|d| !d.can_hide()) {
            self.note(self.t(
                "未检测到可用的恢复快捷键或托盘。",
                "No shortcut or tray to restore the window.",
            ));
            return;
        }
        if hidden && !self.hidden {
            // Never delay hiding or create a shell notification. Queue one
            // in-window explanation for the next successful restore.
            if self.hint == Some(Hint::Tray) && self.cfg.tray_notice_shown {
                self.hint = None;
            }
            self.queue_tray_hint(self.desktop.as_ref().is_some_and(|d| d.tray_available()));
        }
        // Keep winit processing menu events and graceful shutdown while
        // hidden, including when capture protection is off.
        if !self.demo {
            if !platform::cloak(self.hwnd, hidden) {
                self.note(self.t(
                    "无法切换窗口显示状态。",
                    "Unable to change window visibility.",
                ));
                return;
            }
            self.protected = platform::protected(self.hwnd);
        } else {
            ctx.send_viewport_cmd(Cmd::Visible(!hidden));
        }
        self.hidden = hidden;
        self.menu = None;
        self.support_open = false;
        if !hidden {
            ctx.send_viewport_cmd(Cmd::Focus)
        }
    }
    fn tray_actions(&mut self, ctx: &egui::Context, light: bool) {
        let protected = self.requested_protection || self.protected != Some(false);
        let actions = self
            .desktop
            .as_mut()
            .map(|d| {
                d.set_tray_state(self.cfg.ui_en, light, protected, self.hidden);
                d.poll()
            })
            .unwrap_or_default();
        for action in actions {
            #[cfg(target_os = "macos")]
            if self.requested_protection
                && self.protected != Some(true)
                && !matches!(
                    action.as_str(),
                    "unprotect-show" | "show" | "hide" | "toggle" | "quit"
                )
            {
                continue;
            }
            if self
                .recorder
                .registered(&action, &self.cfg, &mut self.draft)
            {
                continue;
            }
            match action.as_str() {
                "toggle" => self.hide(ctx, !self.hidden),
                "show" => self.hide(ctx, false),
                "hide" => self.hide(ctx, true),
                #[cfg(target_os = "macos")]
                "protect" => self.set_protection(true),
                #[cfg(target_os = "macos")]
                "unprotect-show" => {
                    self.set_protection(false);
                    if self.protected == Some(false) {
                        self.hide(ctx, false);
                    }
                }
                "audio" => {
                    self.hide(ctx, false);
                    self.page(Page::Audio);
                }
                "shot" => self.shot(),
                "capture" => self.toggle_transcription(),
                "quit" => self.quit(ctx),
                "settings" | "help" => {
                    self.hide(ctx, false);
                    self.page(if action == "settings" {
                        Page::Look
                    } else {
                        Page::Help
                    })
                }
                _ => (),
            }
        }
    }
    fn keys(&mut self, ctx: &egui::Context, light: bool) {
        self.tray_actions(ctx, light);
        if !ctx.input(|i| i.focused) || self.hidden {
            return;
        }
        if self.support_open {
            if ctx.input(|i| i.key_pressed(Key::Escape)) {
                self.support_open = false;
            }
            return;
        }
        if self.menu_keys(ctx) {
            return;
        }
        if ctx.input(|i| i.key_pressed(Key::Escape)) {
            if self.rename.take().is_some()
                || self.confirming.take().is_some()
                || self.menu.take().is_some()
            {
                return;
            }
            if self.page.is_some() {
                self.close_page()
            } else if ctx.wants_keyboard_input() {
                ctx.memory_mut(|m| m.stop_text_input())
            } else if self.range.take().is_none() {
                if self.focus {
                    self.focus = false
                } else {
                    self.return_to_speech()
                }
            }
            return;
        }
        if ctx.wants_keyboard_input()
            || self.page.is_some()
            || self.rename.is_some()
            || self.confirming.is_some()
        {
            return;
        }
        if ctx.input(|i| i.modifiers.command && i.key_pressed(Key::C)) {
            if let Some(s) = self.selection() {
                ctx.copy_text(s)
            }
        }
        if ctx.input(|i| !i.modifiers.is_none()) || self.menu.is_some() {
            return;
        }
        let key = |k| {
            ctx.input(|i|i.events.iter().any(|e|matches!(e,egui::Event::Key{key,pressed:true,repeat:false,modifiers,..} if *key==k&&modifiers.is_none())))
        };
        if key(Key::F) {
            self.focus = !self.focus
        }
        if key(Key::M) {
            self.capture(1)
        }
        if key(Key::H) {
            self.hide(ctx, true)
        }
        if key(Key::Space) {
            self.toggle_transcription()
        }
        if key(Key::N) {
            self.next_sample()
        }
        if key(Key::R) {
            self.retry()
        }
        if key(Key::T) {
            self.bilingual()
        }
        if key(Key::Slash) {
            self.new_prompt = true
        }
    }
    fn toggle(&mut self, menu: Menu) {
        self.menu = if self.menu == Some(menu) {
            None
        } else {
            Some(menu)
        }
    }
    fn header(&mut self, ui: &mut Ui, p: Palette, bar: Rect, tight: bool) {
        let (w, h) = (bar.width(), bar.height());
        let y = bar.center().y;
        let drag = ui.interact(bar, ui.id().with("move"), Sense::drag());
        if drag.drag_started() {
            ui.ctx().send_viewport_cmd(Cmd::StartDrag)
        }
        line(ui, 0., h, w, h, p.line);
        wave(ui, pos2(if tight { 16. } else { 25. }, y), 5, 1., p.accent);
        let wide = w > 858.;
        if wide {
            text(ui, r(57., 0., 110., h), "MeetingCopilot", bold(13.8), p.fg);
            line(ui, 172., y - 8., 172., y + 8., p.line)
        }
        let start = if wide {
            183.
        } else if tight {
            44.
        } else {
            54.
        };
        let mut x = w - if tight { 12. } else { 18. };
        let name = self.book.active().display_name(self.cfg.ui_en).to_owned();
        let btn = if tight { 30. } else { 35. };
        x -= btn;
        if icon(
            ui,
            "more",
            r(x, y - 16., btn, 32.),
            "\u{e712}",
            p,
            self.menu == Some(Menu::More),
        ) {
            self.toggle(Menu::More)
        }
        x -= btn;
        if support::heart(ui, r(x, y - 16., btn, 32.), p, self.cfg.ui_en) {
            self.menu = None;
            self.support_open = true;
        }
        x -= if wide { 65. } else { btn };
        if button(
            ui,
            "settings",
            r(x, y - 16., if wide { 65. } else { btn }, 32.),
            "",
            font(13.),
            p.text,
            p,
            false,
        ) {
            self.page(Page::Look)
        }
        centre(ui, r(x, y - 16., btn, 32.), "\u{e713}", glyph(16.), p.text);
        if self.updates.available(self.cfg.check_beta_updates) {
            let tint = if self.updates.beta_available(self.cfg.check_beta_updates) {
                rgb(0xe5a348)
            } else {
                p.accent
            };
            ui.painter()
                .circle_filled(pos2(x + btn - 7., y - 8.), 3., tint);
        }
        if wide {
            text(
                ui,
                r(x + 32., y - 16., 37., 32.),
                self.t("设置", "Prefs"),
                font(13.),
                p.text,
            )
        }
        x -= btn + 4.;
        self.shield(ui, p, r(x, y - 16., btn, 32.));
        x -= 57.;
        if button(
            ui,
            "opacity",
            r(x, y - 16., 56., 32.),
            "",
            font(13.),
            p.text,
            p,
            false,
        ) {
            self.toggle(Menu::Opacity)
        }
        let c = pos2(x + 12., y);
        ui.painter().circle_stroke(c, 7., Stroke::new(1.25, p.text));
        let points: Vec<_> = (0..=16)
            .map(|i| c + egui::Vec2::angled((i as f32 / 16. + 0.69) * std::f32::consts::PI) * 6.65)
            .collect();
        ui.painter()
            .add(egui::Shape::convex_polygon(points, p.text, Stroke::NONE));
        centre(
            ui,
            r(x + 21., y - 16., 34., 32.),
            &format!("{}%", self.cfg.alpha),
            font(12.),
            p.text,
        );
        x -= btn;
        let focus_rect = Rect::from_center_size(pos2(x + btn / 2., y), vec2(btn.min(32.), 32.));
        let focus = ui
            .interact(focus_rect, ui.id().with("focus"), Sense::click())
            .on_hover_cursor(egui::CursorIcon::PointingHand);
        if focus.hovered() || focus.has_focus() {
            ui.painter().rect_filled(focus_rect, 7, alpha(p.fg, 11));
        }
        focus_icon(
            ui,
            focus_rect.center(),
            self.focus,
            if focus.hovered() { p.fg } else { p.text },
        );
        if focus.clicked() {
            self.focus = !self.focus
        }
        x -= 9.;
        line(ui, x, y - 10., x, y + 10., p.line);
        x -= btn + 8.;
        let mic = self.inputs[1].active() || self.inputs[1].switch_mic;
        if icon(
            ui,
            "mic",
            r(x, y - 16., btn, 32.),
            if mic { "\u{e720}" } else { "\u{ec54}" },
            p,
            mic,
        ) {
            self.capture(1)
        }
        x -= btn;
        if icon(
            ui,
            "record",
            r(x, y - 16., btn, 32.),
            if self.main_active() {
                "\u{e769}"
            } else {
                "\u{e768}"
            },
            p,
            !self.main_active(),
        ) {
            self.toggle_transcription()
        }
        if w > 430. {
            x -= 58.;
            let millis = if self.demo {
                746000 + self.demo_n as u64 * 19000
            } else if self.inputs.iter().any(|a| a.active()) {
                now().saturating_sub(self.begin)
            } else {
                0
            };
            centre(
                ui,
                r(x, y - 16., 55., 32.),
                &mmss(millis),
                FontId::monospace(14.),
                p.text,
            );
            if w > 940. {
                x -= 72.;
                let v = if self.demo {
                    1.
                } else {
                    (self.inputs[0].level.max(self.inputs[1].level) * 7.).clamp(0., 1.)
                };
                wave(
                    ui,
                    pos2(x, y),
                    16,
                    v,
                    if self.inputs.iter().any(|a| a.started) {
                        p.accent
                    } else {
                        p.dim
                    },
                )
            }
        }
        let avail = (x - start - if self.demo { 52. } else { 8. }).max(30.);
        let limit = (ui
            .painter()
            .layout_no_wrap(name.clone(), bold(14.), p.text)
            .size()
            .x
            + 35.)
            .min(avail);
        if button(
            ui,
            "session",
            r(start, y - 16., limit, 32.),
            "",
            font(14.),
            p.text,
            p,
            false,
        ) {
            self.toggle(Menu::Sessions)
        }
        text(
            ui,
            r(start + 5., 0., limit - 22., h),
            &name,
            bold(14.),
            p.fg,
        );
        centre(
            ui,
            r(start + limit - 18., 0., 17., h),
            "\u{e70d}",
            glyph(10.),
            p.dim,
        );
        if self.demo {
            let badge = r(start + limit + 8., y - 10., 36., 20.);
            ui.painter()
                .rect_stroke(badge, 5, Stroke::new(1., p.line), egui::StrokeKind::Inside);
            centre(ui, badge, self.t("演示", "Demo"), font(11.), p.dim)
        }
    }
    fn shield(&mut self, ui: &mut Ui, p: Palette, rect: Rect) {
        let on = self.protected == Some(true);
        let tint = match self.protected {
            _ if self.demo => p.text,
            Some(true) => p.accent,
            Some(false) => p.text,
            None => {
                if self.view().light {
                    rgb(0x993609)
                } else {
                    rgb(0xffbf8e)
                }
            }
        };
        if button(ui, "privacy", rect, "", font(13.), tint, p, on) {
            self.menu = None;
            self.set_protection(!on);
        }
        let c = rect.center();
        let pen = Stroke::new(1.45, tint);
        ui.painter().add(egui::Shape::closed_line(
            vec![
                c + vec2(0., -8.),
                c + vec2(6.5, -5.),
                c + vec2(6., 2.),
                c + vec2(4., 5.),
                c + vec2(0., 8.),
                c + vec2(-4., 5.),
                c + vec2(-6., 2.),
                c + vec2(-6.5, -5.),
            ],
            pen,
        ));
        if on {
            ui.painter().add(egui::Shape::line(
                vec![c + vec2(-3., 0.), c + vec2(-1., 2.), c + vec2(3., -2.)],
                pen,
            ));
        } else if self.protected.is_none() {
            ui.painter()
                .text(c, Align2::CENTER_CENTER, "?", bold(11.), tint);
        } else if !self.demo {
            ui.painter()
                .line_segment([c - vec2(7., 7.), c + vec2(7., 7.)], pen);
        }
    }
    pub fn bilingual(&mut self) {
        self.double = !self.double;
        if self.demo {
            for item in &mut self.book.edit().segments {
                item.translation = if self.double {
                    showcase::translation(item.id).into()
                } else {
                    String::new()
                };
            }
            return;
        }
        if self.double {
            if let Some(id) = self
                .book
                .active()
                .segments
                .last()
                .filter(|s| s.translated().is_none())
                .map(|l| l.id)
            {
                self.translate(id)
            }
        }
    }
    fn selection(&self) -> Option<String> {
        let (a, b) = self.range?;
        let (from, to) = (a.min(b), a.max(b));
        let mut lines = vec![];
        for l in &self.book.active().segments {
            if l.id < from.0 || l.id > to.0 {
                continue;
            }
            let start = if l.id == from.0 { from.1 } else { 0 };
            let end = if l.id == to.0 {
                to.1
            } else {
                l.text.chars().count()
            };
            let text = l
                .text
                .chars()
                .skip(start)
                .take(end.saturating_sub(start))
                .collect::<String>();
            if !text.is_empty() {
                lines.push(text)
            }
        }
        (!lines.is_empty()).then(|| lines.join("\n"))
    }
    fn transcript(&mut self, base: &mut Ui, p: Palette, bounds: Rect, tight: bool) {
        let ui = &mut section(base, "transcript", bounds);
        let (x, y, w, h) = (bounds.left(), bounds.top(), bounds.width(), bounds.height());
        let pad = if tight { 15. } else { 24. };
        let top = if tight { 44. } else { 64. };
        let bottom = if tight { 37. } else { 60. };
        let hh = y + top / 2.;
        ui.painter().rect_filled(bounds, 0, alpha(p.base, 48));
        line(ui, w - 1., y, w - 1., y + h, p.line);
        for j in 0..3 {
            let ty = hh - 5. + j as f32 * 5.;
            line(ui, pad, ty, pad + 15. - j as f32 * 4., ty, p.dim)
        }
        text(
            ui,
            r(x + pad + 23., y, w - 100., top),
            self.t("实时转写", "Transcript"),
            bold(14.),
            p.fg,
        );
        if icon(
            ui,
            "bilingual",
            r(w - pad - 26., hh - 15., 32., 30.),
            "\u{e8c1}",
            p,
            self.double,
        ) {
            self.bilingual()
        }
        let mut sc = section(ui, "messages", r(x, y + top, w, h - top - bottom));
        let mut translate = None;
        let mut ask = None;
        egui::ScrollArea::vertical()
            .id_salt(&self.book.current_id)
            .auto_shrink([false, false])
            .stick_to_bottom(true)
            .show(&mut sc, |ui| {
                ui.spacing_mut().item_spacing.y = if tight { 4. } else { 14. };
                let size = if tight { 13. } else { 14.75 };
                let pad_y = if tight { 5. } else { 10. };
                if self.book.active().segments.is_empty() {
                    ui.add_space(8.);
                    ui.horizontal(|ui| {
                        ui.add_space(pad - 6.);
                        let active = self.inputs.iter().any(|a| a.active() || a.stopping);
                        let failure = self.inputs.iter().any(|a| !a.error.is_empty());
                        let label = if active || failure {
                            self.live_status()
                        } else {
                            match self.cfg.input_mode.as_str() {
                                "both" => self.t("转写双方声音", "Transcribe both"),
                                "mic" => self.t("转写麦克风", "Transcribe mic"),
                                _ => self.t("转写会议声音", "Transcribe system audio"),
                            }
                        };
                        if ui.button(RichText::new(label).color(p.accent)).clicked() {
                            if active || failure {
                                self.page(Page::Audio);
                            } else {
                                self.toggle_transcription();
                            }
                        }
                    });
                }
                let mut hovering = None;
                for entry in &self.book.active().segments {
                    let selected = self.chosen == Some(entry.id);
                    let mut job = egui::text::LayoutJob::default();
                    job.append(
                        &entry.text,
                        0.,
                        egui::TextFormat {
                            font_id: font(size),
                            color: if selected { p.fg } else { p.text },
                            line_height: Some(size * 1.67),
                            ..Default::default()
                        },
                    );
                    job.wrap.max_width = w - 2. * pad - 4.;
                    let gal = ui.painter().layout_job(job);
                    let trans = entry.translated().map(|translation| {
                        ui.painter().layout(
                            translation.to_owned(),
                            font(13.),
                            p.dim,
                            w - 2. * pad - 4.,
                        )
                    });
                    let body = if tight { 20. } else { 25. };
                    let rh = pad_y * 2.
                        + body
                        + gal.size().y
                        + trans.as_ref().map_or(0., |g| g.size().y + 5.);
                    let (row, _) = ui.allocate_exact_size(vec2(w - 3., rh), Sense::hover());
                    if !ui.is_rect_visible(row) {
                        continue;
                    }
                    // Omit the clipped tail of a short message while following the live transcript.
                    if row.top() < ui.clip_rect().top() - 1.
                        && row.height() < ui.clip_rect().height() * 0.5
                        && row.bottom() - ui.clip_rect().top() < body + size * 1.61 + pad_y
                        && !selected
                    {
                        continue;
                    }
                    let frame = row.shrink2(vec2((pad * 0.5).floor(), 0.));
                    let hover = ui.rect_contains_pointer(row);
                    if selected || hover {
                        ui.painter().rect_filled(
                            frame,
                            10,
                            if selected { p.muted } else { p.pill },
                        );
                    }
                    if selected {
                        ui.painter().rect_filled(
                            r(frame.left(), frame.top() + 9., 2., rh - 18.),
                            2,
                            p.accent,
                        );
                    }
                    let yy = row.top() + pad_y;
                    let who = if entry.me {
                        self.t("我", "Me")
                    } else {
                        self.t("对方", "Them")
                    };
                    text(
                        ui,
                        r(pad, yy, 39., 19.),
                        who,
                        bold(12.),
                        if selected { p.accent } else { p.dim },
                    );
                    let pos = pad
                        + if entry.me {
                            24.
                        } else if self.view().ui_en {
                            41.
                        } else {
                            34.
                        };
                    text(
                        ui,
                        r(pos, yy, 58., 19.),
                        &mmss(entry.start_ts.saturating_sub(self.book.active().created_at)),
                        FontId::monospace(12.),
                        p.dim,
                    );
                    if selected || hover {
                        if button(
                            ui,
                            &format!("tr{}", entry.id),
                            r(w - pad - 76., yy - 2., 25., 23.),
                            if entry.translating { "…" } else { "\u{e8c1}" },
                            if entry.translating {
                                font(12.)
                            } else {
                                glyph(14.)
                            },
                            p.dim,
                            p,
                            trans.is_some(),
                        ) {
                            translate = Some(entry.id)
                        }
                        if button(
                            ui,
                            &format!("ask{}", entry.id),
                            r(w - pad - 50., yy - 2., 53., 23.),
                            self.t("    提词", "   Ask"),
                            font(12.),
                            p.accent,
                            p,
                            false,
                        ) {
                            ask = Some((entry.id, entry.text.clone()))
                        }
                        star(ui, pos2(w - pad - 41., yy + 9.), p.accent);
                    }
                    let origin = pos2(pad, yy + body);
                    let area = Rect::from_min_size(origin, vec2(w - pad * 2., gal.size().y));
                    let resp = ui
                        .interact(
                            area,
                            ui.id().with(("row", entry.id)),
                            Sense::click_and_drag(),
                        )
                        .on_hover_cursor(egui::CursorIcon::Text);
                    if resp.clicked() {
                        ask = Some((entry.id, entry.text.clone()));
                        self.range = None
                    }
                    if let Some(pos) = ui.input(|i| i.pointer.interact_pos()) {
                        if hover {
                            hovering =
                                Some((entry.id, gal.cursor_from_pos(pos - origin).ccursor.index))
                        }
                    }
                    if resp.drag_started() {
                        if let Some(down) = ui.input(|i| i.pointer.press_origin()) {
                            let point =
                                (entry.id, gal.cursor_from_pos(down - origin).ccursor.index);
                            self.range = Some((point, point))
                        }
                    }
                    if let Some((a, b)) = self.range {
                        let (from, to) = (a.min(b), a.max(b));
                        let mut offset = 0;
                        if entry.id >= from.0 && entry.id <= to.0 {
                            for row in &gal.rows {
                                let left = if from.0 == entry.id {
                                    from.1.saturating_sub(offset)
                                } else {
                                    0
                                };
                                let right = if to.0 == entry.id {
                                    to.1.saturating_sub(offset)
                                } else {
                                    row.glyphs.len()
                                };
                                let x0 = row.x_offset(left.min(row.glyphs.len()));
                                let x1 = row.x_offset(right.min(row.glyphs.len()));
                                if x1 > x0 {
                                    ui.painter().rect_filled(
                                        r(
                                            origin.x + x0,
                                            origin.y + row.rect.top(),
                                            x1 - x0,
                                            row.height(),
                                        ),
                                        2,
                                        alpha(p.accent, 79),
                                    );
                                }
                                offset += row.char_count_including_newline()
                            }
                        }
                    }
                    let last = origin + vec2(0., gal.size().y + 4.);
                    ui.painter().galley(origin, gal, p.text);
                    if let Some(g) = trans {
                        ui.painter().galley(last, g, p.dim)
                    }
                }
                if let (Some((a, _)), Some(point)) = (self.range, hovering) {
                    if ui.input(|i| i.pointer.primary_down()) {
                        self.range = Some((a, point))
                    }
                }
                for input in &self.inputs {
                    if !input.partial.is_empty() {
                        paragraph(ui, &input.partial, font(size), p.dim, 1.5);
                    }
                }
                if self.scroll_end {
                    ui.scroll_to_cursor(Some(Align::BOTTOM));
                    self.scroll_end = false
                }
            });
        if let Some(id) = translate {
            self.translate(id)
        }
        if let Some((id, t)) = ask {
            self.chosen = Some(id);
            self.auto = None;
            self.ask("segment", t)
        }
        let by = y + h - bottom / 2.;
        if let Some(t) = self.selection() {
            if button(
                ui,
                "selection",
                r(pad, by - 14., w - 2. * pad - 38., 28.),
                self.t("回答所选文字", "Ask selection"),
                font(13.),
                p.accent,
                p,
                true,
            ) {
                self.ask("segment", t);
                self.range = None
            }
            if icon(
                ui,
                "clear",
                r(w - pad - 28., by - 14., 28., 28.),
                "\u{e711}",
                p,
                false,
            ) {
                self.range = None
            }
        } else {
            let state = self.live_status();
            // Reserve a separate lane for the level indicator, including for
            // longer labels such as "Transcribing" and "未检测到声音".
            let health = r(
                pad - 6.,
                by - 14.,
                (w - 2. * pad - 83.).clamp(42., 127.),
                28.,
            );
            if button(ui, "health", health, "", font(12.), p.dim, p, false) {
                self.page(Page::Audio)
            }
            text(
                ui,
                r(pad + 17., by - 14., health.width() - 23., 28.),
                state,
                font(12.),
                p.dim,
            );
            let power = if self.demo {
                0.54
            } else {
                self.inputs[0]
                    .level
                    .max(self.inputs[1].level)
                    .sqrt()
                    .clamp(0., 1.)
            };
            wave(
                ui,
                pos2(pad - 1., by),
                3,
                power,
                if self.inputs.iter().any(|a| a.started) {
                    p.accent
                } else {
                    p.dim
                },
            );
            if self.demo {
                if button(
                    ui,
                    "next",
                    r(w - pad - 64., by - 14., 70., 28.),
                    self.t("下一句  ›", "Next  ›"),
                    font(12.),
                    p.dim,
                    p,
                    false,
                ) {
                    self.next_sample()
                }
            } else if button(
                ui,
                "follow",
                r(w - pad - 85., by - 14., 92., 28.),
                self.t("回到最新 ↓", "Latest ↓"),
                font(12.),
                p.dim,
                p,
                false,
            ) {
                self.scroll_end = true
            }
        }
    }
    pub(crate) fn shown(&self) -> Option<&Turn> {
        let turns = &self.book.active().turns;
        turns.get(self.cursor.unwrap_or(turns.len().saturating_sub(1)))
    }
    fn retry(&mut self) {
        if let Some(t) = self.shown() {
            if t.status == "streaming" {
                return;
            }
            if t.kind == "vision" {
                self.shot()
            } else {
                self.ask(&t.kind.clone(), t.label.clone())
            }
        }
    }
    fn reading(&mut self, ui: &mut Ui, p: Palette, bounds: Rect, tight: bool) {
        let pad = if tight {
            17.
        } else if self.focus {
            42.
        } else {
            34.
        };
        let off = if tight { 45. } else { 66. };
        let (x, y, w, h) = (
            bounds.left() + pad,
            bounds.top(),
            bounds.width() - pad * 2.,
            bounds.height(),
        );
        let hy = y + off / 2.;
        if self.focus {
            focus_icon(ui, pos2(x + 8., hy), true, p.dim);
            if button(
                ui,
                "back",
                r(x - 5., hy - 15., 105., 30.),
                self.t("     显示转写", "     Transcript"),
                font(13.),
                p.dim,
                p,
                false,
            ) {
                self.focus = false
            }
        } else {
            star(ui, pos2(x + 10., hy), p.accent);
            text(
                ui,
                r(x + 26., y, w - 148., off),
                self.t("回答建议", "Suggested reply"),
                bold(if tight { 13. } else { 14. }),
                p.fg,
            )
        }
        let bw = if tight { 43. } else { 52. };
        let bx = x + w - bw * 2. - 5.;
        if self.book.active().turns.len() > 1
            && w > 330.
            && icon(
                ui,
                "history",
                r(bx - 39., hy - 15., 29., 30.),
                "\u{e81c}",
                p,
                false,
            )
        {
            self.toggle(Menu::History)
        }
        ui.painter()
            .rect_filled(r(bx, hy - 15., bw * 2. + 5., 30.), 8, alpha(p.base, 138));
        for (i, short) in [true, false].into_iter().enumerate() {
            let rect = r(bx + 2. + i as f32 * bw, hy - 12., bw, 24.);
            if self.view().brief == short {
                ui.painter().rect_filled(rect, 6, p.field);
            }
            if button(
                ui,
                if short { "brief" } else { "normal" },
                rect,
                if short {
                    self.t("简短", "Brief")
                } else {
                    self.t("标准", "Full")
                },
                font(12.),
                if self.view().brief == short {
                    p.fg
                } else {
                    p.dim
                },
                p,
                false,
            ) {
                let mut cfg = self.cfg.clone();
                cfg.brief = short;
                self.save_cfg(cfg);
            }
        }
        let hud = self.cfg.hud;
        let bottom = if tight { 63. } else { 84. } + if hud { 21. } else { 0. };
        if hud
            && button(
                ui,
                "hud",
                r(x, bounds.bottom() - 29., w, 22.),
                &self.hud_text(),
                font(11.),
                p.dim,
                p,
                false,
            )
        {
            self.page(Page::Other)
        }
        let mut reading = section(ui, "answer", r(x, y + off, w, h - off - bottom));
        egui::ScrollArea::vertical()
            .id_salt("reading")
            .auto_shrink([false, false])
            .show(&mut reading, |ui| {
                if self.scroll_answer {
                    ui.scroll_to_cursor(Some(Align::TOP));
                    self.scroll_answer = false
                }
                ui.add_space(if tight { 5. } else { 26. });
                let Some(turn) = self.shown().cloned() else {
                    ui.add_space(if tight { 8. } else { 36. });
                    paragraph(
                        ui,
                        self.t(
                            "选一句发言，看看怎么回答。",
                            "Select a line for a suggested reply.",
                        ),
                        bold(if tight { 17. } else { 21. }),
                        p.fg,
                        1.6,
                    );
                    ui.add_space(7.);
                    if !self.cfg.text.ready()
                        && !self.cfg.vision_mode
                        && ui
                            .button(
                                RichText::new(self.t("配置回答模型", "Configure answer model"))
                                    .color(p.accent),
                            )
                            .clicked()
                    {
                        self.page(Page::Model)
                    }
                    return;
                };
                if self.focus
                    || turn.kind == "free"
                    || turn.kind == "vision"
                    || self.cursor.is_some()
                {
                    paragraph(ui, &turn.label, font(14.), p.dim, 1.55);
                    ui.add_space(7.);
                }
                let sz = if tight {
                    16.
                } else if self.focus {
                    24.
                } else {
                    19.5
                } * self.view().scale as f32
                    / 100.;
                let (lead, body) = split_answer(turn.displayed_text());
                if !lead.is_empty() {
                    let mut job = egui::text::LayoutJob::default();
                    let mark = if self.demo {
                        [
                            "加一个班",
                            "分批登录",
                            "one more class",
                            "stagger sign-ins",
                            "三位同学",
                        ]
                        .into_iter()
                        .find(|m| lead.contains(m))
                    } else {
                        None
                    };
                    let part = |job: &mut egui::text::LayoutJob, t: &str, c| {
                        job.append(
                            t,
                            0.,
                            egui::TextFormat {
                                font_id: bold(sz * 1.32),
                                extra_letter_spacing: sz * 0.025,
                                color: c,
                                line_height: Some(sz * 2.01),
                                ..Default::default()
                            },
                        )
                    };
                    if let Some(m) = mark {
                        let (a, b) = lead.split_once(m).unwrap();
                        part(&mut job, a, p.fg);
                        part(&mut job, m, p.accent);
                        part(&mut job, b, p.fg)
                    } else {
                        part(&mut job, lead, p.fg)
                    }
                    ui.add(egui::Label::new(job).wrap().selectable(true));
                }
                if !self.view().brief && !body.is_empty() {
                    ui.add_space(if tight { 3. } else { 13. });
                    paragraph(ui, body, font(sz), p.text, 1.84);
                }
                if !turn.error.is_empty() {
                    paragraph(ui, &turn.error, font(13.), rgb(0xe79875), 1.45);
                }
                if !turn.sources.is_empty() {
                    ui.collapsing(
                        format!("{} · {}", self.t("参考资料", "Sources"), turn.sources.len()),
                        |ui| {
                            if turn.source_details.is_empty() {
                                for v in &turn.sources {
                                    ui.label(v);
                                }
                            } else {
                                for source in &turn.source_details {
                                    ui.label(RichText::new(&source.path).color(p.accent));
                                    if !source.excerpt.is_empty() {
                                        ui.label(&source.excerpt);
                                    }
                                }
                            }
                        },
                    );
                }
                ui.add_space(if tight { 6. } else { 14. });
                ui.horizontal(|ui| {
                    if turn.status == "streaming" {
                        ui.spinner();
                        if ui.button(self.t("停止回答", "Cancel")).clicked() {
                            self.cancel(&turn.id)
                        }
                    } else {
                        for (label, f, action) in [
                            ("\u{e8c8}", glyph(15.), 0),
                            ("\u{e72c}", glyph(15.), 1),
                            (
                                if turn.displayed_english() {
                                    self.t("中", "ZH")
                                } else {
                                    "EN"
                                },
                                font(13.),
                                2,
                            ),
                            ("Aa", font(16.), 3),
                        ] {
                            let (rect, _) = ui.allocate_exact_size(vec2(30., 28.), Sense::hover());
                            if action == 2 {
                                if turn.translating {
                                    egui::Spinner::new()
                                        .size(14.)
                                        .color(p.accent)
                                        .paint_at(ui, rect);
                                    continue;
                                }
                                if turn.status != "done" || turn.text.trim().is_empty() {
                                    continue;
                                }
                            }
                            if button(ui, label, rect, label, f, p.dim, p, false) {
                                match action {
                                    0 => {
                                        ui.ctx().copy_text(if self.view().brief {
                                            lead.to_owned()
                                        } else {
                                            turn.displayed_text().to_owned()
                                        });
                                        self.note(self.t("已复制回答", "Copied"))
                                    }
                                    1 => self.retry(),
                                    2 => self.toggle_reply_language(),
                                    _ => self.toggle(Menu::Size),
                                }
                            }
                        }
                        if let Some(i) = self.cursor {
                            if i > 0 && ui.small_button("‹").clicked() {
                                self.cursor = Some(i - 1);
                                self.scroll_answer = true
                            }
                            if ui.small_button("›").clicked() {
                                self.cursor =
                                    (i + 1 < self.book.active().turns.len() - 1).then_some(i + 1);
                                self.scroll_answer = true
                            }
                        }
                    }
                });
            });
        let height = if tight { 40. } else { 52. };
        let iy = bounds.bottom() - bottom + 8.;
        let mid = iy + height / 2.;
        let entry = r(x, iy, w, height);
        ui.painter().rect_filled(entry, 13, p.field);
        ui.painter()
            .rect_stroke(entry, 13, Stroke::new(1., p.line), egui::StrokeKind::Inside);
        if icon(
            ui,
            "add",
            r(x + 6., mid - 15., 30., 30.),
            "\u{e710}",
            p,
            self.menu == Some(Menu::Add),
        ) {
            self.toggle(Menu::Add)
        }
        let mut ix = x + 42.;
        if self.cfg.vision_mode {
            if icon(
                ui,
                "shot",
                r(ix - 5., mid - 15., 30., 30.),
                "\u{e722}",
                p,
                self.shot_busy,
            ) {
                self.shot()
            }
            ix += 33.
        }
        let hint = self.t("追问这场会议…", "Ask about this meeting…");
        let response = ui.put(
            r(ix, mid - 14., x + w - ix - 54., 28.),
            egui::TextEdit::singleline(&mut self.prompt)
                .font(font(14.))
                .hint_text(hint)
                .frame(false)
                .vertical_align(Align::Center)
                .desired_width(f32::INFINITY),
        );
        if self.new_prompt {
            response.request_focus();
            self.new_prompt = false
        }
        let send = r(x + w - 40., mid - 15., 30., 30.);
        let enabled = !self.prompt.trim().is_empty();
        ui.painter()
            .rect_filled(send, 9, if enabled { p.accent } else { p.pill });
        if (button(
            ui,
            "send",
            send,
            "\u{e74a}",
            glyph(15.),
            if enabled { p.inverse } else { p.dim },
            p,
            false,
        ) || response.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter)))
            && enabled
        {
            let q = self.prompt.trim().to_string();
            self.ask("free", q);
            if self.page.is_none() {
                self.prompt.clear()
            }
        }
    }
}
fn star(ui: &Ui, at: Pos2, c: Color32) {
    let a = vec2(7., 0.);
    let b = vec2(0., 8.);
    for x in [1., -1.] {
        for y in [1., -1.] {
            ui.painter()
                .add(egui::epaint::QuadraticBezierShape::from_points_stroke(
                    [at + a * x, at, at + b * y],
                    false,
                    Color32::TRANSPARENT,
                    Stroke::new(1.55, c),
                ));
        }
    }
    line(ui, at.x + 6., at.y - 9., at.x + 6., at.y - 5., c);
    line(ui, at.x + 4., at.y - 7., at.x + 8., at.y - 7., c)
}
pub(crate) fn split_answer(text: &str) -> (&str, &str) {
    let end = text
        .char_indices()
        .find_map(|(i, c)| {
            matches!(c, '。' | '！' | '？' | '\n' | '!' | '?')
                .then_some(i + c.len_utf8())
                .or_else(|| (c == '.' && text[i + 1..].starts_with(' ')).then_some(i + 1))
        })
        .unwrap_or(text.len());
    let (a, b) = text.split_at(end);
    (a.trim(), b.trim())
}
