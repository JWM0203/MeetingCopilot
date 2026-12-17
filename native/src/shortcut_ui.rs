use super::*;
use egui::{Event, Modifiers, RawInput};
use global_hotkey::hotkey::Modifiers as Mods;
use meeting_copilot_native::shortcuts::{caption, names, parse, same};
use settings::{label, row, subtle};

#[cfg(test)]
mod tests {
    use super::*;
    fn press(rec: &mut Recorder, draft: &mut Config, key: Key, modifiers: Modifiers) {
        let mut raw = RawInput {
            focused: true,
            modifiers,
            events: vec![
                Event::Key {
                    key,
                    physical_key: Some(key),
                    pressed: true,
                    modifiers,
                    repeat: false,
                },
                Event::Text("ignored".into()),
            ],
            ..Default::default()
        };
        rec.input(&mut raw, draft);
        assert!(raw.events.is_empty());
    }

    #[test]
    fn plain_letters_conflict_escape_clear_and_function_keys() {
        let mut r = Recorder::default();
        let mut draft = Config {
            toggle: "Ctrl+S".into(),
            shot: "control+KeyB".into(),
            ..Default::default()
        };
        r.begin(Slot::Toggle);
        press(&mut r, &mut draft, Key::S, Modifiers::SHIFT);
        assert!(r.error.is_some());
        press(&mut r, &mut draft, Key::B, Modifiers::CTRL);
        assert!(r.error.is_some());
        assert_eq!(draft.toggle, "Ctrl+S");
        press(&mut r, &mut draft, Key::Escape, Modifiers::NONE);
        assert!(r.active.is_none());
        assert_eq!(draft.toggle, "Ctrl+S");
        r.begin(Slot::Shot);
        press(&mut r, &mut draft, Key::Backspace, Modifiers::NONE);
        assert_eq!(draft.shot, "");
        r.begin(Slot::Shot);
        press(&mut r, &mut draft, Key::F8, Modifiers::NONE);
        assert_eq!(draft.shot, "F8");
    }

    #[test]
    fn focus_loss_and_already_registered_keys_do_not_fire_actions() {
        let cfg = Config::default();
        let mut draft = cfg.clone();
        let mut rec = Recorder::default();
        rec.begin(Slot::Toggle);
        assert!(rec.registered("shot", &cfg, &mut draft));
        assert!(rec.error.is_some());
        assert_eq!(draft.toggle, cfg.toggle);
        assert!(rec.registered("toggle", &cfg, &mut draft));
        assert!(rec.active.is_none());
        assert!(same(&cfg.toggle, &draft.toggle));
        rec.begin(Slot::Shot);
        rec.input(
            &mut RawInput {
                focused: false,
                ..Default::default()
            },
            &mut draft,
        );
        assert!(!rec.registered("toggle", &cfg, &mut draft));
        assert_eq!(draft.shot, cfg.shot);
    }

    #[test]
    fn click_each_button_and_record_without_text_entry() {
        let ctx = egui::Context::default();
        crate::fonts(&ctx);
        let mut rec = Recorder::default();
        let mut draft = Config::default();
        let frame = |rec: &mut Recorder, draft: &Config, events| {
            ctx.run(
                RawInput {
                    screen_rect: Some(r(0., 0., 360., 180.)),
                    focused: true,
                    events,
                    ..Default::default()
                },
                |ctx| {
                    egui::CentralPanel::default()
                        .show(ctx, |ui| rec.show(ui, Palette::new(false), true, draft));
                },
            )
        };
        for slot in [Slot::Toggle, Slot::Shot] {
            frame(&mut rec, &draft, vec![]);
            let output = frame(&mut rec, &draft, vec![]);
            let text = caption(
                if slot == Slot::Toggle {
                    &draft.toggle
                } else {
                    &draft.shot
                },
                MAC,
            );
            let pos = output
                .shapes
                .iter()
                .find_map(|s| match &s.shape {
                    egui::Shape::Text(t) if t.galley.text() == text => {
                        Some(t.visual_bounding_rect().center())
                    }
                    _ => None,
                })
                .expect("visible shortcut button");
            frame(&mut rec, &draft, vec![Event::PointerMoved(pos)]);
            for pressed in [true, false] {
                frame(
                    &mut rec,
                    &draft,
                    vec![
                        Event::PointerMoved(pos),
                        Event::PointerButton {
                            pos,
                            button: egui::PointerButton::Primary,
                            pressed,
                            modifiers: Modifiers::NONE,
                        },
                    ],
                );
            }
            assert!(rec.active == Some(slot));
            if slot == Slot::Toggle {
                let flags = if MAC {
                    Modifiers::MAC_CMD
                } else {
                    Modifiers::CTRL | Modifiers::SHIFT
                };
                press(&mut rec, &mut draft, Key::B, flags);
                assert!(same(
                    &draft.toggle,
                    if MAC { "command+B" } else { "Ctrl+Shift+B" }
                ));
            } else {
                press(
                    &mut rec,
                    &mut draft,
                    Key::Num7,
                    Modifiers::CTRL | Modifiers::ALT,
                );
                assert!(same(&draft.shot, "Ctrl+Alt+7"));
            }
            assert!(rec.active.is_none());
        }
    }
}

const MAC: bool = cfg!(target_os = "macos");

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Slot {
    Toggle,
    Shot,
}

#[derive(Default)]
pub struct Recorder {
    active: Option<Slot>,
    held: Mods,
    error: Option<(&'static str, &'static str)>,
}

fn modifiers(m: Modifiers) -> Mods {
    let mut result = Mods::empty();
    result.set(Mods::CONTROL, m.ctrl);
    result.set(Mods::ALT, m.alt);
    result.set(Mods::SHIFT, m.shift);
    result.set(Mods::SUPER, m.mac_cmd);
    // egui's cross-platform command flag is Ctrl on Windows. Query only
    // the two logo keys while this focused widget is actively recording.
    #[cfg(windows)]
    unsafe {
        use windows_sys::Win32::UI::Input::KeyboardAndMouse::{GetKeyState, VK_LWIN, VK_RWIN};
        result.set(
            Mods::SUPER,
            GetKeyState(VK_LWIN.into()) < 0 || GetKeyState(VK_RWIN.into()) < 0,
        );
    }
    result
}

impl Recorder {
    pub fn begin(&mut self, slot: Slot) {
        *self = Self {
            active: Some(slot),
            ..Default::default()
        };
    }

    fn accept(&mut self, draft: &mut Config, value: &str) {
        let (target, other) = match self.active {
            Some(Slot::Toggle) => (&mut draft.toggle, &draft.shot),
            Some(Slot::Shot) => (&mut draft.shot, &draft.toggle),
            None => return,
        };
        if !value.is_empty() && parse(value).is_none() {
            self.error = Some(if MAC {
                (
                    "加按 Ctrl、Option 或 Cmd，或使用功能键。",
                    "Add Ctrl, Option or Cmd, or use a function key.",
                )
            } else {
                (
                    "加按 Ctrl、Alt 或 Win，或使用功能键。",
                    "Add Ctrl, Alt or Win, or use a function key.",
                )
            });
        } else if same(value, other) {
            self.error = Some((
                "另一项已使用此组合，请重新按键。",
                "Already in use here. Try a different shortcut.",
            ));
        } else {
            *target = caption(value, MAC);
            *self = Self::default();
        }
    }

    pub fn input(&mut self, raw: &mut RawInput, draft: &mut Config) {
        if self.active.is_none() {
            return;
        }
        if !raw.focused
            || raw
                .events
                .iter()
                .any(|e| matches!(e, Event::WindowFocused(false)))
        {
            *self = Self::default();
            return;
        }
        self.held = modifiers(raw.modifiers);
        raw.events.retain(|event| {
            let (key, mods) = match event {
                Event::Key {
                    key,
                    physical_key,
                    modifiers,
                    pressed: true,
                    repeat: false,
                    ..
                } => (physical_key.unwrap_or(*key), *modifiers),
                Event::Copy => (Key::C, raw.modifiers),
                Event::Cut => (Key::X, raw.modifiers),
                Event::Paste(_) => (Key::V, raw.modifiers),
                Event::Key { .. } | Event::Text(_) | Event::Ime(_) => return false,
                _ => return true,
            };
            if self.active.is_none() {
                return false;
            }
            if key == Key::Escape {
                *self = Self::default();
                return false;
            }
            let flags = modifiers(mods);
            if flags.is_empty() && matches!(key, Key::Backspace | Key::Delete) {
                self.accept(draft, "");
            } else {
                let mut parts = names(flags, MAC);
                parts.push(match key {
                    Key::Equals | Key::Plus => "Equal",
                    Key::OpenBracket => "BracketLeft",
                    Key::CloseBracket => "BracketRight",
                    Key::Backtick => "Backquote",
                    _ => key.name(),
                });
                self.accept(draft, &parts.join("+"));
            }
            false
        });
    }

    // The OS may consume a registered shortcut before the window sees it.
    pub fn registered(&mut self, action: &str, cfg: &Config, draft: &mut Config) -> bool {
        if self.active.is_none() {
            return false;
        }
        let value = match action {
            "toggle" => &cfg.toggle,
            "shot" => &cfg.shot,
            _ => return false,
        };
        self.accept(draft, value);
        true
    }

    pub fn show(&mut self, ui: &mut Ui, p: Palette, en: bool, draft: &Config) {
        let t = |zh, eng| label(en, zh, eng);
        for (slot, title, value) in [
            (Slot::Toggle, t("显示或隐藏", "Show / hide"), &draft.toggle),
            (Slot::Shot, t("框选提问", "Region capture"), &draft.shot),
        ] {
            let active = self.active == Some(slot);
            row(ui, p, title, |ui| {
                let caption = if active {
                    if self.held.is_empty() {
                        t("按下组合键…", "Press keys…").to_owned()
                    } else {
                        format!("{}+…", names(self.held, MAC).join("+"))
                    }
                } else if value.is_empty() {
                    t("未设置", "Set shortcut").to_owned()
                } else {
                    caption(value, MAC)
                };
                let (rect, btn) = ui
                    .allocate_exact_size(vec2(ui.available_width().min(198.), 32.), Sense::click());
                let btn = btn.on_hover_cursor(egui::CursorIcon::PointingHand);
                let hot = active || btn.has_focus() || btn.hovered();
                let g = ui.painter();
                g.rect_filled(rect, 8, if active { alpha(p.accent, 24) } else { p.field });
                g.rect_stroke(
                    rect,
                    8,
                    Stroke::new(1., if hot { p.accent } else { p.line }),
                    egui::StrokeKind::Inside,
                );
                let mut size = 13.;
                while size > 9.
                    && g.layout_no_wrap(caption.clone(), font(size), p.text)
                        .size()
                        .x
                        > rect.width() - 14.
                {
                    size -= 1.;
                }
                centre(
                    ui,
                    rect,
                    &caption,
                    font(size),
                    if active {
                        p.accent
                    } else if value.is_empty() {
                        p.dim
                    } else {
                        p.text
                    },
                );
                if btn.clicked() {
                    btn.surrender_focus();
                    if active {
                        *self = Self::default()
                    } else {
                        self.begin(slot);
                        btn.scroll_to_me(Some(egui::Align::Center));
                    }
                } else if active && (btn.clicked_elsewhere() || !ui.is_rect_visible(rect)) {
                    *self = Self::default();
                }
            });
        }
        if let Some((zh, eng)) = self.error {
            ui.colored_label(p.accent, RichText::new(t(zh, eng)).size(12.));
        } else if self.active.is_some() {
            subtle(
                ui,
                p,
                t(
                    "Esc 取消　·　退格键清除",
                    "Esc to cancel · Backspace to clear",
                ),
            );
        }
    }
}
