use super::*;
use crate::settings::{label, toggle};

pub fn panel_controls(ui: &mut Ui, p: Palette, en: bool, cfg: &mut Config) {
    let (header, _) = ui.allocate_exact_size(vec2(ui.available_width(), 23.), Sense::hover());
    text(
        ui,
        header,
        label(en, "面板透明度", "Panel opacity"),
        bold(13.),
        p.fg,
    );
    ui.painter().text(
        header.right_center(),
        Align2::RIGHT_CENTER,
        format!("{}%", cfg.alpha),
        font(13.),
        p.accent,
    );
    let (track, response) =
        ui.allocate_exact_size(vec2(ui.available_width(), 24.), Sense::click_and_drag());
    if crate::menu::take_popup_focus(ui) || response.clicked() {
        response.request_focus()
    }
    let x0 = track.left() + 6.;
    let x1 = track.right() - 6.;
    if let Some(pt) = response.interact_pointer_pos() {
        let frac = ((pt.x - x0) / (x1 - x0)).clamp(0., 1.);
        cfg.alpha = 15 + (frac * 17.).round() as u8 * 5;
    }
    if response.has_focus() {
        ui.input_mut(|i| {
            if i.consume_key(egui::Modifiers::NONE, Key::ArrowLeft) {
                cfg.alpha = cfg.alpha.saturating_sub(5).max(15);
            }
            if i.consume_key(egui::Modifiers::NONE, Key::ArrowRight) {
                cfg.alpha = (cfg.alpha + 5).min(100);
            }
        })
    }
    let thumb = pos2(
        egui::lerp(x0..=x1, (cfg.alpha as f32 - 15.) / 85.),
        track.center().y,
    );
    let stroke = if p.panel.r() < 100 {
        rgb(0x404446)
    } else {
        rgb(0xced5d5)
    };
    ui.painter()
        .rect_filled(r(track.left(), thumb.y - 2., track.width(), 4.), 2, stroke);
    ui.painter().rect_filled(
        r(track.left(), thumb.y - 2., thumb.x - track.left(), 4.),
        2,
        p.accent,
    );
    ui.painter()
        .circle_filled(thumb, if response.dragged() { 8. } else { 7. }, p.fg);
    if response.has_focus() && ui.input(|i| i.key_pressed(Key::Tab)) {
        ui.painter().rect_stroke(
            track,
            4,
            Stroke::new(1., p.accent),
            egui::StrokeKind::Outside,
        );
    }
    ui.columns(4, |cols| {
        for (i, (v, zh, english)) in [
            (15, "通透", "Clear"),
            (55, "默认", "Default"),
            (80, "清晰", "Dense"),
            (100, "实色", "Solid"),
        ]
        .into_iter()
        .enumerate()
        {
            let c = &mut cols[i];
            let (rect, _) = c.allocate_exact_size(vec2(c.available_width(), 26.), Sense::hover());
            if button(
                c,
                zh,
                rect,
                label(en, zh, english),
                font(12.),
                p.dim,
                p,
                cfg.alpha == v,
            ) {
                cfg.alpha = v
            }
        }
    });
    ui.add_space(5.);
    toggle(
        ui,
        p,
        label(en, "背景磨砂", "Background blur"),
        &mut cfg.frost,
    );
}

fn scene_id() -> egui::Id {
    egui::Id::new("walkthrough_scene")
}
pub fn scene(ctx: &egui::Context) -> usize {
    ctx.data(|d| d.get_temp::<usize>(scene_id()).unwrap_or_default())
}
pub fn choose(ctx: &egui::Context, i: usize) {
    ctx.data_mut(|d| d.insert_temp(scene_id(), i))
}

impl Desk {
    pub fn quick_appearance(&mut self, ui: &mut Ui, p: Palette, en: bool) {
        let old = (self.cfg.alpha, self.cfg.frost);
        panel_controls(ui, p, en, &mut self.cfg);
        let changed = old != (self.cfg.alpha, self.cfg.frost);
        // Show every drag tick but commit only on release or keyboard change.
        let key = egui::Id::new("pending_appearance");
        if changed {
            ui.data_mut(|d| {
                if d.get_temp::<(u8, bool)>(key).is_none() {
                    d.insert_temp(key, old)
                }
            })
        }
        if !ui.input(|i| i.pointer.primary_down()) {
            let before = ui.data_mut(|d| d.remove_temp::<(u8, bool)>(key));
            if let Some(start) = before {
                if !self.save_cfg(self.cfg.clone()) {
                    (self.cfg.alpha, self.cfg.frost) = start;
                }
            }
        }
        if self.demo {
            ui.add_space(7.);
            ui.separator();
            ui.add_space(6.);
            let current = scene(ui.ctx());
            ui.columns(3, |cols| {
                for (i, (zh, english, symbol)) in [
                    ("桌面", "Desk", "\u{eb9f}"),
                    ("会议", "Call", "\u{e7f4}"),
                    ("文档", "Doc", "\u{e8a5}"),
                ]
                .into_iter()
                .enumerate()
                {
                    let c = &mut cols[i];
                    let (rect, _) =
                        c.allocate_exact_size(vec2(c.available_width(), 30.), Sense::hover());
                    if button(c, zh, rect, "", font(12.), p.text, p, false) {
                        choose(c.ctx(), i);
                    }
                    if i == current {
                        c.painter().rect_filled(rect, 6, p.pill);
                    }
                    let color = if i == current { p.fg } else { p.dim };
                    if i == 2 {
                        let center = rect.center() - vec2(14., 0.);
                        let icon = [
                            vec2(-4., -5.),
                            vec2(1., -5.),
                            vec2(4., -2.),
                            vec2(4., 5.),
                            vec2(-4., 5.),
                        ];
                        let points = icon.into_iter().map(|v| center + v).collect();
                        c.painter()
                            .add(egui::Shape::closed_line(points, Stroke::new(1., color)));
                        c.painter().hline(
                            center.x - 2.0..=center.x + 2.,
                            center.y + 1.,
                            Stroke::new(1., color),
                        );
                    } else {
                        centre(c, rect.translate(vec2(-14., 0.)), symbol, glyph(12.), color);
                    }
                    centre(
                        c,
                        rect.translate(vec2(9., 0.)),
                        label(en, zh, english),
                        font(12.),
                        color,
                    );
                }
            });
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use egui::{Event, FontFamily, Pos2, Shape};

    struct Panel {
        ctx: egui::Context,
        cfg: Config,
        en: bool,
    }

    impl Panel {
        fn new(en: bool) -> Self {
            let ctx = egui::Context::default();
            let mut fonts = egui::FontDefinitions::default();
            let family = fonts.families[&FontFamily::Proportional].clone();
            fonts
                .families
                .insert(FontFamily::Name("bold".into()), family);
            ctx.set_fonts(fonts);
            Self {
                ctx,
                cfg: Config::default(),
                en,
            }
        }

        fn frame(&mut self, events: Vec<Event>) -> egui::FullOutput {
            let input = egui::RawInput {
                screen_rect: Some(r(0., 0., 235., 190.)),
                events,
                focused: true,
                ..Default::default()
            };
            self.ctx.run(input, |ctx| {
                egui::CentralPanel::default()
                    .frame(egui::Frame::NONE)
                    .show(ctx, |ui| {
                        ui.spacing_mut().item_spacing = vec2(7., 2.);
                        panel_controls(ui, Palette::new(false), self.en, &mut self.cfg);
                    });
            })
        }

        // Hit what the user sees, independent of the ids used by the widgets.
        fn target(&mut self, find: impl Fn(&Shape) -> Option<Pos2>) -> Pos2 {
            self.frame(vec![])
                .shapes
                .iter()
                .find_map(|s| find(&s.shape))
                .expect("control should be painted")
        }

        fn pointer(&mut self, pos: Pos2, pressed: bool) {
            self.frame(vec![
                Event::PointerMoved(pos),
                Event::PointerButton {
                    pos,
                    button: egui::PointerButton::Primary,
                    pressed,
                    modifiers: egui::Modifiers::NONE,
                },
            ]);
        }

        fn click(&mut self, pos: Pos2) {
            self.pointer(pos, true);
            self.pointer(pos, false);
        }
    }

    #[test]
    fn each_visible_preset_selects_its_own_opacity() {
        for en in [false, true] {
            let mut panel = Panel::new(en);
            let frost = panel.cfg.frost;
            for (zh, english, expected) in [
                ("通透", "Clear", 15),
                ("默认", "Default", 55),
                ("清晰", "Dense", 80),
                ("实色", "Solid", 100),
            ] {
                let caption = label(en, zh, english);
                let pos = panel.target(|shape| match shape {
                    Shape::Text(t) if t.galley.text() == caption => {
                        Some(t.pos + t.galley.size() * 0.5)
                    }
                    _ => None,
                });
                panel.click(pos);
                assert_eq!(panel.cfg.alpha, expected, "{caption}");
                assert_eq!(panel.cfg.frost, frost);
            }
        }
    }

    #[test]
    fn dragging_slider_clamps_snaps_and_stops_on_release() {
        let mut panel = Panel::new(false);
        let center = panel.target(|shape| match shape {
            Shape::Rect(s) if s.rect.height() == 4. => Some(s.rect.center()),
            _ => None,
        });
        panel.pointer(center, true);
        for (x, expected) in [(0., 15), (235., 100), (150., 70)] {
            panel.frame(vec![Event::PointerMoved(pos2(x, center.y))]);
            assert_eq!(panel.cfg.alpha, expected, "drag to {x}");
        }
        panel.pointer(pos2(150., center.y), false);
        panel.frame(vec![Event::PointerMoved(center)]);
        assert_eq!(panel.cfg.alpha, 70);
    }

    #[test]
    fn blur_switch_toggles_without_changing_opacity() {
        let mut panel = Panel::new(false);
        let (alpha, frost) = (panel.cfg.alpha, panel.cfg.frost);
        let pos = panel.target(|shape| match shape {
            Shape::Rect(s) if s.rect.size() == vec2(34., 20.) => Some(s.rect.center()),
            _ => None,
        });
        for expected in [!frost, frost] {
            panel.click(pos);
            assert_eq!(panel.cfg.frost, expected);
            assert_eq!(panel.cfg.alpha, alpha);
        }
    }
}
