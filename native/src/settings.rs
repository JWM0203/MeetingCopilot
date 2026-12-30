use super::*;
use egui::{Align, Layout};
const ISSUES: &str = "https://github.com/JWM0203/MeetingCopilot/issues/new/choose";
// Public introduction link from the project README.
const REDNOTE: &str = "https://www.xiaohongshu.com/discovery/item/6a50ddc800000000080027a6?source=webshare&xhsshare=pc_web&xsec_token=YBsteWYkixo34xXwfYeNXKL1SFbiOeg7mxQAZyq7wQIc4=&xsec_source=pc_share";
pub(crate) fn label<'a>(en: bool, zh: &'a str, eng: &'a str) -> &'a str {
    if en {
        eng
    } else {
        zh
    }
}
pub(crate) fn title(ui: &mut Ui, p: Palette, t: &str) {
    ui.add_space(6.);
    ui.label(RichText::new(t).font(font(12.)).color(p.dim));
    ui.add_space(2.);
}
pub(crate) fn subtle(ui: &mut Ui, p: Palette, t: &str) {
    ui.add(egui::Label::new(RichText::new(t).size(12.).color(p.dim)).wrap());
}
pub(crate) fn row(ui: &mut Ui, p: Palette, t: &str, ctrl: impl FnOnce(&mut Ui)) {
    let menu = ui.layer_id().order == egui::Order::Foreground;
    let line = ui
        .horizontal(|ui| {
            ui.set_min_height(if menu { 28. } else { 43. });
            ui.label(RichText::new(t).font(font(13.)).color(p.text));
            ui.with_layout(Layout::right_to_left(Align::Center), ctrl);
        })
        .response
        .rect;
    if !menu {
        ui.painter().hline(
            line.x_range(),
            line.bottom() + 2.,
            Stroke::new(0.7, alpha(p.dim, 30)),
        );
    }
}
pub(crate) fn toggle(ui: &mut Ui, p: Palette, t: &str, on: &mut bool) {
    row(ui, p, t, |ui| {
        let (rect, btn) = ui.allocate_exact_size(vec2(34., 20.), Sense::click());
        if crate::menu::take_popup_focus(ui) {
            btn.request_focus()
        }
        if btn.clicked() {
            *on = !*on
        }
        ui.painter()
            .rect_filled(rect, 10, if *on { p.accent } else { alpha(p.dim, 139) });
        ui.painter().circle_filled(
            rect.center() + vec2(if *on { 7. } else { -7. }, 0.),
            7.,
            p.panel,
        );
        if btn.has_focus() {
            ui.painter().rect_stroke(
                rect.expand(2.),
                11,
                Stroke::new(1., p.accent),
                egui::StrokeKind::Outside,
            );
        }
    })
}
fn select(
    ui: &mut Ui,
    p: Palette,
    id: &str,
    title: &str,
    value: &mut String,
    items: &[(&str, &str)],
) {
    let current = items
        .iter()
        .find(|(k, _)| *k == value)
        .map_or_else(|| value.clone(), |(_, v)| v.to_string());
    row(ui, p, title, |ui| {
        let width = (ui
            .painter()
            .layout_no_wrap(current.clone(), font(13.), p.text)
            .size()
            .x
            + 49.)
            .clamp(90., ui.available_width().clamp(92., 210.));
        egui::ComboBox::from_id_salt(id)
            .width(width)
            .selected_text(current)
            .truncate()
            .show_ui(ui, |ui| {
                ui.set_min_width(width - 12.);
                for (v, name) in items {
                    if ui.selectable_label(*value == *v, *name).clicked() {
                        *value = v.to_string()
                    }
                }
            });
    });
}
fn edit(ui: &mut Ui, p: Palette, t: &str, value: &mut String, password: bool) {
    row(ui, p, t, |ui| {
        ui.add(
            egui::TextEdit::singleline(value)
                .password(password)
                .font(font(13.))
                .desired_width(ui.available_width().min(227.)),
        );
    });
}
fn options<T: Copy + PartialEq>(
    ui: &mut Ui,
    p: Palette,
    t: &str,
    value: &mut T,
    options: &[(T, &str)],
) {
    row(ui, p, t, |ui| {
        let part = (ui.available_width() / options.len() as f32).min(55.);
        let (bar, _) =
            ui.allocate_exact_size(vec2(part * options.len() as f32, 32.), Sense::hover());
        ui.painter().rect_filled(bar, 8, p.pill);
        for (i, (v, name)) in options.iter().enumerate() {
            let item = r(
                bar.left() + i as f32 * part + 2.,
                bar.top() + 2.,
                part - 4.,
                28.,
            );
            if *value == *v {
                ui.painter().rect_filled(item, 6, p.field);
            }
            if button(
                ui,
                name,
                item,
                name,
                font(12.),
                if *value == *v { p.fg } else { p.dim },
                p,
                false,
            ) {
                *value = *v
            }
        }
    })
}
const TEXT_PRESETS: &[(&str, &str, &str)] = &[
    (
        "DeepSeek Flash",
        "https://api.deepseek.com/v1",
        "deepseek-flash",
    ),
    (
        "DeepSeek V4 Flash",
        "https://api.deepseek.com/v1",
        "deepseek-v4-flash",
    ),
    (
        "DeepSeek V4 Pro",
        "https://api.deepseek.com/v1",
        "deepseek-v4-pro",
    ),
    (
        "MiMo V2.6 Pro",
        "https://api.xiaomimimo.com/v1",
        "mimo-v2.6-pro",
    ),
];
const VISION_PRESETS: &[(&str, &str, &str)] = &[
    (
        "MiMo V2.6 Flash",
        "https://api.xiaomimimo.com/v1",
        "mimo-v2.6-flash",
    ),
    (
        "Gemini Flash",
        "https://generativelanguage.googleapis.com/v1beta/openai",
        "gemini-2.5-flash",
    ),
];
const REALTIME_PRESETS: &[(&str, &str, &str)] = &[
    (
        "fun-asr-realtime",
        "wss://dashscope.aliyuncs.com/api-ws/v1/inference",
        "fun-asr-realtime",
    ),
    (
        "paraformer-realtime-v2",
        "wss://dashscope.aliyuncs.com/api-ws/v1/inference",
        "paraformer-realtime-v2",
    ),
];
const SEGMENT_PRESETS: &[(&str, &str, &str)] = &[(
    "MiMo ASR · Beta",
    "https://api.xiaomimimo.com/v1",
    "mimo-v2.5-asr",
)];
type Preset = (&'static str, &'static str, &'static str);
fn preset(ep: &Endpoint, list: &[Preset]) -> Option<Preset> {
    let base = ep.url.trim().trim_end_matches('/');
    list.iter()
        .copied()
        .find(|(_, url, model)| base.eq_ignore_ascii_case(url) && ep.model == *model)
}

pub(crate) fn service_name(cfg: &Config, slot: usize, en: bool) -> &'static str {
    let found = match slot {
        0 => preset(&cfg.segment, SEGMENT_PRESETS),
        1 => preset(&cfg.text, TEXT_PRESETS),
        2 => preset(&cfg.vision, VISION_PRESETS),
        3 => preset(&cfg.realtime, REALTIME_PRESETS),
        4 => return "Whisper",
        _ => {
            return match cfg.local_model.as_str() {
                "fun-asr-nano" => "Fun-ASR-Nano",
                "paraformer-zh-streaming" => "Paraformer",
                "moss-transcribe-diarize" => "MOSS",
                _ => label(en, "本地模型", "Local model"),
            }
        }
    };
    found.map_or(label(en, "自定义", "Custom"), |item| item.0)
}
fn endpoint(
    ui: &mut Ui,
    p: Palette,
    en: bool,
    ep: &mut Endpoint,
    list: &[Preset],
    saved: &Endpoint,
    mode: (bool, bool, bool),
) -> bool {
    let (vision, demo, busy) = mode;
    let name = preset(ep, list).map_or(label(en, "自定义", "Custom"), |item| item.0);
    row(ui, p, label(en, "预设", "Preset"), |ui| {
        egui::ComboBox::from_id_salt("preset")
            .selected_text(name)
            .width(ui.available_width().min(206.))
            .truncate()
            .show_ui(ui, |ui| {
                for (opt, url, model) in list {
                    if ui.selectable_label(*opt == name, *opt).clicked() {
                        if ep.url != *url {
                            ep.key.clear()
                        }
                        ep.url = url.to_string();
                        ep.model = model.to_string()
                    }
                }
                if ui
                    .selectable_label(
                        name == label(en, "自定义", "Custom"),
                        label(en, "自定义", "Custom"),
                    )
                    .clicked()
                {
                    ep.key.clear();
                    ep.url.clear();
                    ep.model.clear()
                }
            });
    });
    if demo {
        return false;
    }
    let url = ep.url.clone();
    edit(ui, p, "URL", &mut ep.url, false);
    if ep.url != url {
        ep.key.clear()
    }
    edit(ui, p, label(en, "模型名", "Model"), &mut ep.model, false);
    edit(ui, p, "API Key", &mut ep.key, true);
    if vision {
        edit(ui, p, label(en, "独立代理", "Proxy"), &mut ep.proxy, false)
    }
    let mut test = false;
    let selected = preset(ep, list).map(|(_, url, model)| (url, model));
    ui.horizontal_wrapped(|ui| {
        test = ui
            .add_enabled(
                !busy,
                egui::Button::new(label(en, "测试连接", "Test connection")),
            )
            .clicked();
        if !ep.key.is_empty() && ui.button(label(en, "清除密钥", "Clear key")).clicked() {
            ep.key.clear()
        }
        if ep.url == saved.url
            && ep.key != saved.key
            && !saved.key.is_empty()
            && ui.button(label(en, "撤销", "Undo")).clicked()
        {
            ep.key.clone_from(&saved.key);
        }
        if let Some(site) = selected.and_then(|(url, _)| crate::setup::key_page(url)) {
            ui.hyperlink_to(label(en, "申请密钥", "Get key"), site);
        }
    });
    let realtime = list
        .first()
        .is_some_and(|(_, url, _)| url.starts_with("wss:"));
    crate::setup::field_help(ui, p, en, selected, realtime);
    test
}
impl Desk {
    pub fn settings(&mut self, ui: &mut Ui, p: Palette, b: Rect, tight: bool) {
        self.remember_probe(ui);
        let page = self.page.unwrap();
        let en = self.draft.ui_en;
        let t = |a, b| label(en, a, b);
        let (x, y, w, h) = (b.left(), b.top(), b.width(), b.height());
        let pad = if tight { 15. } else { 21. };
        let head = if tight { 42. } else { 53. };
        let tail = if tight { 49. } else { 59. };
        ui.painter().rect_filled(
            b,
            egui::CornerRadius {
                nw: 0,
                ne: if self.demo {
                    12
                } else {
                    crate::platform::WINDOW_RADIUS
                },
                sw: 0,
                se: if self.demo {
                    12
                } else {
                    crate::platform::WINDOW_RADIUS
                },
            },
            p.panel,
        );
        line(ui, x, y, x, y + h, p.line);
        let drag = ui.interact(
            r(x, y, w - 48., head),
            ui.id().with("settings-title"),
            Sense::drag(),
        );
        if drag.drag_started() {
            ui.ctx().send_viewport_cmd(Cmd::StartDrag);
        }
        centre(
            ui,
            r(x + pad - 3., y, 24., head),
            "\u{e713}",
            glyph(16.),
            p.dim,
        );
        let name = if self.guiding {
            t("快速配置", "Quick setup")
        } else if page == Page::Help {
            t("帮助与诊断", "Help & diagnostics")
        } else {
            t("设置", "Settings")
        };
        text(
            ui,
            r(x + pad + 25., y, w - 105., head),
            name,
            bold(16.),
            p.fg,
        );
        if icon(
            ui,
            "cancel",
            r(x + w - 43., y + (head - 29.) / 2., 30., 29.),
            "\u{e711}",
            p,
            false,
        ) {
            self.close_page();
            return;
        }
        let tabs: &[_] = if self.guiding {
            &[
                (Page::Plan, "方案", "Plan"),
                (Page::Model, "模型", "Models"),
                (Page::Audio, "音频", "Audio"),
                (Page::Review, "确认", "Review"),
            ]
        } else {
            &[
                (Page::Look, "外观", "Look"),
                (Page::Audio, "音频", "Audio"),
                (Page::Model, "模型", "Models"),
                (Page::Files, "资料库", "Files"),
                (Page::Other, "其他", "More"),
            ]
        };
        let tw = (w - 22.) / tabs.len() as f32;
        for (i, (pg, zh, english)) in tabs.iter().enumerate() {
            let rect = r(x + 11. + i as f32 * tw, y + head, tw, 34.);
            let on = *pg == page;
            if button(
                ui,
                zh,
                rect,
                t(zh, english),
                font(13.),
                if on { p.accent } else { p.dim },
                p,
                false,
            ) {
                self.page(*pg)
            }
            if *pg == Page::Other && !on && self.updates.available(self.draft.check_beta_updates) {
                ui.painter()
                    .circle_filled(rect.center() + vec2(21., -7.), 3., p.accent);
            }
            if on {
                ui.painter().rect_filled(
                    r(rect.center().x - 16., rect.bottom() - 2., 32., 2.),
                    1,
                    p.accent,
                );
            }
        }
        let mut top = y + head + 34.;
        line(ui, x, top, x + w, top, p.line);
        if page == Page::Audio {
            let bar = r(x + pad, top + 10., w - 2. * pad, 32.);
            ui.painter().rect_filled(bar, 8, p.field);
            for (index, (asr, label)) in [
                (false, t("输入设备", "Inputs")),
                (true, t("语音识别", "Speech recognition")),
            ]
            .into_iter()
            .enumerate()
            {
                let part = bar.width() / 2.;
                let rect = r(
                    bar.left() + part * index as f32,
                    bar.top(),
                    part,
                    bar.height(),
                )
                .shrink(2.);
                let selected = self.audio_asr == asr;
                if button(
                    ui,
                    if asr { "asr-tab" } else { "input-tab" },
                    rect,
                    label,
                    font(13.),
                    if selected { p.accent } else { p.dim },
                    p,
                    selected,
                ) && !selected
                {
                    self.audio_asr = asr;
                    self.previews = Default::default();
                }
            }
            top += 45.;
        }
        let mut sc = section(
            ui,
            "sheet",
            r(
                x + pad,
                top + 2.,
                w - 2. * pad,
                b.bottom() - top - 4. - tail,
            ),
        );
        let sheet = egui::ScrollArea::vertical()
            .id_salt(("tabs", page as usize, page == Page::Audio && self.audio_asr))
            .auto_shrink([false, false]);
        let sheet = if self.record.is_some() && page == Page::Other {
            sheet.vertical_scroll_offset(195.)
        } else {
            sheet
        };
        sheet.show(&mut sc, |ui| {
            let style = ui.style_mut();
            style.spacing.combo_width = 82.;
            style.spacing.interact_size.y = 32.;
            style.spacing.button_padding = vec2(10., 6.);
            for w in [
                &mut style.visuals.widgets.inactive,
                &mut style.visuals.widgets.hovered,
                &mut style.visuals.widgets.active,
            ] {
                w.weak_bg_fill = p.field;
                w.bg_fill = p.field;
                w.bg_stroke = Stroke::new(1., p.line);
                w.corner_radius = egui::CornerRadius::same(8);
            }
            ui.set_min_width(ui.available_width() - 3.0);
            ui.add_space(8.);
            ui.spacing_mut().item_spacing.y = 6.;
            let before = self.draft.clone();
            self.sheet_body(ui, p, page, tight);
            if self.page.is_some() {
                self.draft.invalidate_tests(&before);
            }
            ui.add_space(12.);
        });
        line(ui, x, h - tail, x + w, h - tail, p.line);
        let cy = h - tail / 2.;
        if self.guiding {
            let index = self.step_index();
            if button(
                ui,
                "finish-later",
                r(x + pad, cy - 16., 106., 32.),
                t("保存并稍后继续", "Save for later"),
                font(12.),
                p.dim,
                p,
                false,
            ) {
                self.save_step(false);
                return;
            }
            if index > 0
                && button(
                    ui,
                    "prev-step",
                    r(x + w - 157., cy - 16., 67., 32.),
                    t("上一步", "Back"),
                    font(13.),
                    p.dim,
                    p,
                    false,
                )
            {
                self.page(crate::setup::step(index - 1));
            }
            let next = r(x + w - 87., cy - 16., 70., 32.);
            ui.painter().rect_filled(next, 7, p.accent);
            let last = index + 1 == crate::setup::PAGES.len();
            if button(
                ui,
                "next-step",
                next,
                if last {
                    t("完成", "Finish")
                } else {
                    t("下一步", "Next")
                },
                bold(13.),
                p.inverse,
                p,
                false,
            ) {
                if last {
                    self.apply()
                } else {
                    self.page(crate::setup::step(index + 1))
                }
            }
            return;
        }
        let status = if self.demo {
            t("演示", "Demo")
        } else if self.probe_busy {
            if self.sample_run {
                t("正在转写样本…", "Testing speech…")
            } else {
                t("正在测试…", "Testing…")
            }
        } else {
            ""
        };
        text(
            ui,
            r(x + pad, cy - 14., w - 158. - pad, 28.),
            status,
            font(12.),
            p.dim,
        );
        if button(
            ui,
            "cancel-drawer",
            r(x + w - 145., cy - 16., 59., 32.),
            t("取消", "Cancel"),
            font(13.),
            p.dim,
            p,
            false,
        ) {
            self.close_page()
        }
        let save = r(x + w - 79., cy - 16., 61., 32.);
        ui.painter().rect_filled(save, 7, p.accent);
        if button(
            ui,
            "save",
            save,
            t("保存", "Save"),
            bold(13.),
            p.inverse,
            p,
            false,
        ) {
            self.apply()
        }
    }
    fn update_settings(&mut self, ui: &mut Ui, p: Palette, en: bool) {
        use crate::updates::{Check, Failure, VERSION};
        let t = |zh, eng| label(en, zh, eng);
        title(ui, p, t("软件更新", "Software updates"));
        let checking = matches!(self.updates, Check::Checking(..));
        let caption = if checking {
            t("检查中…", "Checking…")
        } else if matches!(self.updates, Check::Finished(Err(_), beta) if beta == self.draft.check_beta_updates)
        {
            t("重试", "Retry")
        } else {
            t("检查更新", "Check for updates")
        };
        row(ui, p, &format!("v{VERSION}"), |ui| {
            let btn = egui::Button::new(RichText::new(caption).font(font(13.)).color(p.accent))
                .fill(alpha(p.accent, 20))
                .corner_radius(6.)
                .min_size(vec2(90., 28.));
            if ui.add_enabled(!checking && !self.demo, btn).clicked() {
                self.updates.start(self.draft.check_beta_updates);
            }
        });
        match &self.updates {
            Check::Finished(Ok(Some(update)), beta) if *beta == self.draft.check_beta_updates => {
                ui.horizontal_wrapped(|ui| {
                    ui.label(
                        RichText::new(format!(
                            "{} v{}",
                            if update.beta {
                                t("发现 Beta 预发布版", "Beta update available")
                            } else {
                                t("发现新版", "Update available")
                            },
                            update.version
                        ))
                        .color(p.accent)
                        .size(13.),
                    );
                    ui.hyperlink_to(t("查看发布页", "View release"), &update.page);
                });
            }
            Check::Finished(Ok(None), beta) if *beta == self.draft.check_beta_updates => subtle(
                ui,
                p,
                t("暂无可用的原生版更新", "No newer native release available"),
            ),
            Check::Finished(Err(error), beta) if *beta == self.draft.check_beta_updates => subtle(
                ui,
                p,
                match error {
                    Failure::RateLimit => t(
                        "GitHub 请求频繁，请稍后重试",
                        "GitHub rate limit reached. Try again later.",
                    ),
                    Failure::Network => t(
                        "无法连接 GitHub，请检查网络后重试",
                        "Cannot reach GitHub. Check your connection.",
                    ),
                    Failure::Invalid => t(
                        "未能读取完整版本信息，请稍后重试",
                        "Incomplete release information. Try again later.",
                    ),
                },
            ),
            _ => {}
        }
        if !self.demo || self.draft.check_beta_updates {
            ui.add_enabled_ui(!self.demo, |ui| {
            toggle(
                ui,
                p,
                t("启动时检查更新", "Check on startup"),
                &mut self.draft.check_updates,
            );
            toggle(
                ui,
                p,
                t("同时提醒 Beta 版本", "Include Beta releases"),
                &mut self.draft.check_beta_updates,
            );
            subtle(
                ui,
                p,
                t(
                    "Beta 为测试版，可能不稳定；仅提示，由你决定是否下载。",
                    "Beta versions may be unstable. Notifications only; downloading is your choice.",
                ),
            );
            });
        }
    }

    fn sheet_body(&mut self, ui: &mut Ui, p: Palette, page: Page, tight: bool) {
        let en = self.draft.ui_en;
        let t = |a, b| label(en, a, b);
        match page {
            Page::Plan => self.plans(ui, p),
            Page::Review => self.review_setup(ui, p),
            Page::Look => {
                title(ui, p, t("主题", "Theme"));
                ui.columns(2, |cols| {
                    for (i, col) in cols.iter_mut().enumerate() {
                        let day = i == 1;
                        let on = day == self.draft.light;
                        let (a, resp) = col.allocate_exact_size(
                            vec2(col.available_width() - 3., if tight { 48. } else { 65. }),
                            Sense::click(),
                        );
                        let pa = Palette::new(day);
                        col.painter().rect_filled(a, 7, rgb(0x7f9d9d));
                        let window = a.shrink2(vec2(12., 8.));
                        col.painter().rect_filled(window, 5, pa.panel);
                        for j in 0..4 {
                            col.painter().rect_filled(
                                r(
                                    window.left() + 8.,
                                    window.top() + 6. + j as f32 * 6.,
                                    window.width() * 0.25,
                                    2.5,
                                ),
                                2,
                                pa.dim,
                            );
                        }
                        for j in 0..3 {
                            col.painter().rect_filled(
                                r(
                                    window.center().x - 8.,
                                    window.top() + 6. + j as f32 * 8.,
                                    window.width() * 0.46,
                                    4.,
                                ),
                                2,
                                if j == 0 { pa.accent } else { pa.text },
                            );
                        }
                        if on {
                            col.painter().rect_stroke(
                                a.expand(2.),
                                9,
                                Stroke::new(1.5, p.accent),
                                egui::StrokeKind::Outside,
                            );
                        }
                        let (caption, click) =
                            col.allocate_exact_size(vec2(a.width(), 19.), Sense::click());
                        centre(
                            col,
                            caption,
                            if day {
                                t("浅色", "Light")
                            } else {
                                t("深色", "Dark")
                            },
                            font(12.),
                            if on { p.accent } else { p.dim },
                        );
                        if resp.clicked() || click.clicked() {
                            self.draft.light = day;
                            self.draft.system_theme = false
                        }
                    }
                });
                toggle(
                    ui,
                    p,
                    t("跟随系统", "Match system"),
                    &mut self.draft.system_theme,
                );
                ui.separator();
                crate::appearance::panel_controls(ui, p, en, &mut self.draft);
                options(
                    ui,
                    p,
                    t("提词字号", "Type size"),
                    &mut self.draft.scale,
                    &[
                        (87, t("小", "S")),
                        (100, t("标准", "M")),
                        (122, t("大", "L")),
                    ],
                );
                options(
                    ui,
                    p,
                    t("界面语言", "Interface"),
                    &mut self.draft.ui_en,
                    &[(false, t("中文", "Chinese")), (true, "English")],
                );
            }
            Page::Audio if self.audio_asr => {
                self.recognition(ui, p, en);
                ui.separator();
                toggle(
                    ui,
                    p,
                    t("双语转写", "Bilingual transcript"),
                    &mut self.draft_double,
                );
                if !self.guiding
                    && ui
                        .button(t("服务状态与诊断", "Service diagnostics"))
                        .clicked()
                {
                    self.page(Page::Help)
                }
            }
            Page::Audio => {
                select(
                    ui,
                    p,
                    "inputMode",
                    t("开始转写时", "On start"),
                    &mut self.draft.input_mode,
                    &[
                        ("", t("会议声音", "System audio")),
                        ("both", t("会议声音和麦克风", "System + mic")),
                        ("mic", t("仅麦克风", "Mic only")),
                    ],
                );
                if !self.cfg.same_route(&self.draft, true) {
                    subtle(
                        ui,
                        p,
                        t(
                            "当前输入使用已保存的配置。请保存改动后再开启。",
                            "Live inputs use the saved settings. Save changes before starting.",
                        ),
                    );
                }
                for i in 0..2 {
                    let active = self.inputs[i].active() || self.inputs[i].switch_mic;
                    let mut a = active;
                    if self.guiding && !active {
                        ui.label(if i == 0 {
                            t("会议声音", "System audio")
                        } else {
                            t("我的麦克风", "Microphone")
                        });
                    } else {
                        toggle(
                            ui,
                            p,
                            if i == 0 {
                                t("会议声音", "System audio")
                            } else {
                                t("我的麦克风", "Microphone")
                            },
                            &mut a,
                        );
                        if a != active {
                            self.capture(i)
                        }
                    }
                    self.meter(ui, p, i, active);
                    if i == 0 {
                        let mut outputs = vec![("", t("系统默认", "Default device"))];
                        outputs.extend(self.outputs.iter().map(|s| (s.as_str(), s.as_str())));
                        select(
                            ui,
                            p,
                            "outputDevice",
                            t("播放设备", "Output"),
                            &mut self.draft.output,
                            &outputs,
                        );
                    }
                }
                let before = self.draft.mic.clone();
                let mut items = vec![("", t("系统默认", "Default device"))];
                items.extend(self.devices.iter().map(|s| (s.as_str(), s.as_str())));
                select(
                    ui,
                    p,
                    "micDevice",
                    t("麦克风", "Microphone"),
                    &mut self.draft.mic,
                    &items,
                );
                if self.draft.mic != before {
                    self.previews[1] = Default::default();
                }
                if ui.button(t("刷新设备", "Refresh inputs")).clicked() && !self.demo {
                    self.outputs = asr::outputs();
                    self.devices = asr::devices()
                }
            }
            Page::Model => {
                if !self.demo {
                    subtle(
                        ui,
                        p,
                        t(
                            "测试连接会发送示例请求，服务商可能计费。",
                            "Testing uses a sample request. Provider charges may apply.",
                        ),
                    )
                }
                ui.add_space(5.);
                title(ui, p, t("回答偏好", "Answers"));
                toggle(
                    ui,
                    p,
                    t("持续回答", "Continuous answers"),
                    &mut self.draft.continuous,
                );
                options(
                    ui,
                    p,
                    t("回答长度", "Length"),
                    &mut self.draft.brief,
                    &[(true, t("简短", "Brief")), (false, t("标准", "Full"))],
                );
                options(
                    ui,
                    p,
                    t("回答语言", "Language"),
                    &mut self.draft.english,
                    &[(false, t("中文", "Chinese")), (true, "English")],
                );
                toggle(
                    ui,
                    p,
                    t("多模态回答", "Vision answers"),
                    &mut self.draft.vision_mode,
                );
                ui.separator();
                title(ui, p, t("文本模型与翻译", "Text and translation"));
                if !self.demo
                    && crate::setup::can_copy(&self.draft)
                    && ui
                        .button(t(
                            "复制 MiMo 语音密钥到文本模型",
                            "Copy MiMo speech key to text",
                        ))
                        .clicked()
                {
                    self.draft.text.key.clone_from(&self.draft.segment.key);
                }
                if ui
                    .push_id("text", |ui| {
                        endpoint(
                            ui,
                            p,
                            en,
                            &mut self.draft.text,
                            TEXT_PRESETS,
                            &self.cfg.text,
                            (false, self.demo, self.probe_busy),
                        )
                    })
                    .inner
                {
                    self.test_connection(ui, 1)
                }
                self.probe_message(ui, p, 1);
                ui.separator();
                title(ui, p, t("视觉模型与截图", "Vision and screenshots"));
                if ui
                    .push_id("vision", |ui| {
                        endpoint(
                            ui,
                            p,
                            en,
                            &mut self.draft.vision,
                            VISION_PRESETS,
                            &self.cfg.vision,
                            (true, self.demo, self.probe_busy),
                        )
                    })
                    .inner
                {
                    self.test_connection(ui, 2)
                }
                self.probe_message(ui, p, 2);
            }
            Page::Files => self.files(ui, p, en),
            Page::Other => {
                if !self.demo {
                    self.remote_settings(ui, p, en);
                    ui.separator();
                }
                title(ui, p, t("共享与录屏", "Sharing and recording"));
                {
                    let mut on = self.protected == Some(true);
                    toggle(ui, p, t("隐身模式", "Capture protection"), &mut on);
                    if on != (self.protected == Some(true)) {
                        self.set_protection(on);
                    }
                    subtle(
                        ui,
                        p,
                        if self.demo {
                            t("演示窗口不启用保护。", "Protection is off in this demo.")
                        } else if self.protection_warning() {
                            t(
                                "保护未确认，请暂停共享。",
                                "Protection unconfirmed. Pause sharing.",
                            )
                        } else if cfg!(target_os = "macos") {
                            t("部分录屏方式仍可见。请在接收端确认，必要时只共享目标窗口。","Some recorders can still see this window. Check the receiver’s view or share a specific window.")
                        } else {
                            t(
                                "立即生效。共享时请从接收端确认。",
                                "Applies immediately. Check the receiver’s view.",
                            )
                        },
                    );
                }
                ui.separator();
                self.update_settings(ui, p, en);
                ui.separator();
                title(ui, p, t("快捷键与启动", "Shortcuts and startup"));
                self.recorder.show(ui, p, en, &self.draft);
                if let Some(d) = &self.desktop {
                    if !d.warning.is_empty() {
                        subtle(ui, p, &d.warning)
                    }
                }
                toggle(
                    ui,
                    p,
                    if cfg!(target_os = "macos") {
                        t("登录时启动", "Start at login")
                    } else {
                        t("开机启动", "Start with Windows")
                    },
                    &mut self.draft.launch,
                );
                toggle(ui, p, t("显示延迟 HUD", "Latency HUD"), &mut self.draft.hud);
                if ui
                    .button(t("重新运行配置向导", "Run setup again"))
                    .clicked()
                {
                    self.page(Page::Plan)
                }
                if ui.button(t("帮助与诊断", "Help & diagnostics")).clicked() {
                    self.page(Page::Help)
                }
                ui.separator();
                title(ui, p, t("反馈", "Feedback"));
                ui.horizontal_wrapped(|ui| {
                    ui.hyperlink_to(t("GitHub 提交问题", "GitHub Issues"), ISSUES);
                    ui.separator();
                    ui.hyperlink_to(t("小红书项目帖", "RedNote post"), REDNOTE);
                });
                ui.separator();
            }
            Page::Help => {
                title(ui, p, t("服务诊断", "Service diagnostics"));
                if !self.demo {
                    subtle(
                        ui,
                        p,
                        t(
                            "测试会使用当前填写的配置，服务商可能计费。",
                            "Tests use the current fields and may incur provider fees.",
                        ),
                    );
                    for (role, zh, eng) in [
                        (0, "语音识别", "Speech"),
                        (1, "文本与翻译", "Text"),
                        (2, "截图问答", "Vision"),
                    ] {
                        let mut run = false;
                        row(ui, p, t(zh, eng), |ui| {
                            run = ui
                                .add_enabled(
                                    !self.probe_busy,
                                    egui::Button::new(t("测试连接", "Test")),
                                )
                                .clicked();
                        });
                        if run {
                            self.test_connection(ui, role);
                        }
                        self.probe_message(ui, p, role);
                    }
                    ui.horizontal_wrapped(|ui| {
                        if ui.button(t("语音识别", "Speech")).clicked() {
                            self.page(Page::Audio);
                            self.audio_asr = true;
                        }
                        if ui.button(t("回答模型", "Answer models")).clicked() {
                            self.page(Page::Model);
                        }
                    });
                }
                title(ui, p, t("运行状态", "Runtime"));
                if self.cfg.backend == "local" {
                    ui.label(self.asr_label());
                } else {
                    ui.label(service_name(&self.cfg, self.cfg.test_slot(0), en));
                }
                let report = self.diagnostic_summary();
                ui.monospace(&report);
                if ui.button(t("复制诊断信息", "Copy diagnostics")).clicked() {
                    ui.ctx().copy_text(report);
                    self.note(t("已复制", "Copied"))
                }
                title(ui, p, t("窗口快捷键", "In-window keys"));
                for (k, zh, eng) in [
                    ("F", "专注提词", "Focus"),
                    ("/", "追问", "Follow-up"),
                    ("Esc", "关闭面板", "Dismiss"),
                    ("N", "演示下一句", "Next demo line"),
                    ("M", "我的麦克风", "Microphone"),
                    ("Space", "开始或暂停转写", "Start or pause"),
                    ("T", "双语转写", "Translate"),
                    ("R", "重新回答", "Retry"),
                    (
                        if cfg!(target_os = "macos") {
                            "Cmd + K"
                        } else {
                            "Ctrl + K"
                        },
                        "更多操作",
                        "More actions",
                    ),
                    (
                        if cfg!(target_os = "macos") {
                            "Cmd + ,"
                        } else {
                            "Ctrl + ,"
                        },
                        "设置",
                        "Settings",
                    ),
                    ("H", "隐藏", "Hide"),
                ] {
                    row(ui, p, t(zh, eng), |ui| {
                        ui.monospace(k);
                    });
                }
                subtle(ui,p,t("拖动标题栏可移动，右下角可调整大小。系统声音与麦克风可独立开启。","Drag the title bar to move or the lower right to resize. Record each source independently."));
            }
        }
    }
    fn recognition(&mut self, ui: &mut Ui, p: Palette, en: bool) {
        let t = |a, b| label(en, a, b);
        select(
            ui,
            p,
            "backend",
            t("识别方式", "Engine"),
            &mut self.draft.backend,
            &[
                ("local-realtime", t("本地实时", "Local realtime")),
                ("local", t("本地 Whisper", "Local Whisper")),
                ("cloud-realtime", t("云端流式", "Cloud realtime")),
                ("cloud", t("云端分段", "Cloud segments")),
            ],
        );
        if !self.demo && asr::validate_config(&self.draft).is_err() {
            let why = crate::device_preview::missing_asr(&self.draft, en);
            ui.add(egui::Label::new(RichText::new(why).color(p.fg).size(13.)).wrap());
        } else if !self.demo {
            let cloud = self.draft.backend.starts_with("cloud");
            let enabled = !self.probe_busy && !self.local_install.running();
            ui.horizontal_wrapped(|ui| {
                if ui
                    .add_enabled(enabled, egui::Button::new(t("试转写", "Test speech")))
                    .clicked()
                {
                    self.test_speech(ui);
                }
                subtle(
                    ui,
                    p,
                    if cloud {
                        t(
                            "仅发送内置语音，可能计费",
                            "Built-in sample only. Charges may apply.",
                        )
                    } else {
                        t("内置语音 · 不开麦克风", "Built-in audio · Mic off")
                    },
                );
            });
        }
        self.probe_message(ui, p, 0);
        match self.draft.backend.as_str() {
            "local-realtime" => select(
                ui,
                p,
                "local",
                t("本地模型", "Local model"),
                &mut self.draft.local_model,
                &[
                    ("fun-asr-nano", "Fun-ASR-Nano"),
                    (
                        "paraformer-zh-streaming",
                        t("Paraformer 流式", "Paraformer streaming"),
                    ),
                    (
                        "moss-transcribe-diarize",
                        t("MOSS 0.9B（实验）", "MOSS 0.9B (experimental)"),
                    ),
                ],
            ),
            "local" => {
                let model = std::env::var("MC_WHISPER_MODEL")
                    .ok()
                    .filter(|value| !value.is_empty())
                    .unwrap_or_else(|| "large-v3-turbo".into());
                let name = if model.len() <= 35
                    && model
                        .chars()
                        .all(|ch| ch.is_ascii_alphanumeric() || "-._".contains(ch))
                {
                    &model
                } else {
                    t("自定义模型", "Custom model")
                };
                ui.label(format!("Whisper {name}"));
            }
            "cloud-realtime" => {
                if endpoint(
                    ui,
                    p,
                    en,
                    &mut self.draft.realtime,
                    REALTIME_PRESETS,
                    &self.cfg.realtime,
                    (false, self.demo, self.probe_busy),
                ) {
                    self.test_connection(ui, 0)
                }
            }
            _ => {
                if endpoint(
                    ui,
                    p,
                    en,
                    &mut self.draft.segment,
                    SEGMENT_PRESETS,
                    &self.cfg.segment,
                    (false, self.demo, self.probe_busy),
                ) {
                    self.test_connection(ui, 0)
                }
            }
        }
        if self.draft.backend == "local-realtime"
            && self.draft.local_model == "paraformer-zh-streaming"
        {
            subtle(
                ui,
                p,
                t("此模型只识别中文。", "This model recognizes Chinese only."),
            );
        } else if self.draft.backend == "local-realtime"
            && self.draft.local_model == "moss-transcribe-diarize"
        {
            subtle(
                ui,
                p,
                t(
                    "实验模型，等一句说完后显示结果。",
                    "Experimental. Displays final segments only.",
                ),
            );
        }
        if !self.demo && (self.draft.backend.starts_with("local") || self.local_install.running()) {
            self.local_asr_install_ui(ui, p, en);
        }
        if self.draft.backend.starts_with("local") && !self.demo {
            edit(ui, p, "Python", &mut self.draft.python, false);
            subtle(
                ui,
                p,
                t(
                    "按需启动本地模型，首次可能需要下载。",
                    "Local models start on demand and may require a download.",
                ),
            );
            if ui
                .add_enabled(
                    !self.probe_busy && !self.local_install.running(),
                    egui::Button::new(t("测试本地识别服务", "Test local ASR service")),
                )
                .clicked()
            {
                self.test_connection(ui, 0)
            }
        }
        select(
            ui,
            p,
            "asr-language",
            t("识别语言", "Language"),
            &mut self.draft.language,
            &[
                ("auto", t("自动检测", "Auto")),
                ("zh", t("中文", "Chinese")),
                ("en", "English"),
            ],
        );
    }
}

impl Desk {
    pub fn dialog(&mut self, ui: &mut Ui, p: Palette) {
        let ctx = ui.ctx().clone();
        let en = self.cfg.ui_en;
        let t = |a, b| label(en, a, b);
        let confirm = self.confirming;
        let title = match confirm {
            Some("delete") => t("删除当前会议？", "Delete this meeting?"),
            Some("answers") => t("清空本次会议的回答？", "Clear the answers?"),
            Some(_) => t("清空本次会议的转写？", "Clear the transcript?"),
            None => t("会议名称", "Meeting name"),
        };
        egui::Window::new(title)
            .anchor(Align2::CENTER_CENTER, vec2(0., 0.))
            .collapsible(false)
            .resizable(false)
            .show(&ctx, |ui| {
                ui.set_width(285.);
                let mut apply = false;
                if let Some(s) = &mut self.rename {
                    let e = ui.add(
                        egui::TextEdit::singleline(s)
                            .char_limit(54)
                            .desired_width(285.),
                    );
                    if e.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter)) {
                        apply = true
                    }
                }
                ui.horizontal(|ui| {
                    if ui.button(t("取消", "Cancel")).clicked() {
                        self.rename = None;
                        self.confirming = None
                    }
                    apply |= ui
                        .button(RichText::new(t("确定", "Confirm")).color(p.accent))
                        .clicked();
                });
                if apply {
                    if let Some(s) = self.rename.take() {
                        if !s.trim().is_empty() {
                            self.book.edit().name = s.trim().into();
                            self.book.edit().titled = true;
                            self.mark()
                        }
                    }
                    if let Some(what) = self.confirming.take() {
                        self.clear(what)
                    }
                }
            });
    }
}

impl Desk {
    fn local_asr_install_ui(&mut self, ui: &mut Ui, p: Palette, en: bool) {
        use meeting_copilot_native::asr_install::{self, Model, Phase, State};
        let t = |zh, eng| label(en, zh, eng);
        let selected = Model::from_route(&self.draft.backend, &self.draft.local_model);
        let busy = self.local_install.running();
        title(ui, p, t("一键安装本地识别", "Install local recognition"));
        subtle(ui,p,t("轻量安装包不含推理环境和权重。点击安装才会联网，按需下载公开模型和独立 Python 环境，不调用付费 API，不录音。Fun-ASR-Nano 官方完整模型约 2.15 GB，推理依赖另计。CPU 或 Mac 建议预留 10 GB，Windows CUDA 建议预留 20 GB。", "The lightweight app does not bundle weights or the runtime. Clicking Install downloads the public model and an isolated Python runtime; no paid API or microphone. Fun-ASR-Nano model files are about 2.15 GB, plus inference dependencies. Allow 10 GB free disk for CPU/Mac or 20 GB for Windows CUDA."));
        if let Some(model) = selected {
            if !model.automatic_supported() {
                subtle(ui,p,t("当前系统或芯片仅支持测试已有环境，不能自动安装此模型。", "This OS/architecture can test an existing environment, but cannot install this model automatically."));
            }
            if model.custom_whisper() {
                subtle(
                    ui,
                    p,
                    t(
                        "自定义 Whisper 模型请沿用手动安装方式。",
                        "Use manual installation for a custom Whisper model.",
                    ),
                );
            }
            if let Some(path) = asr_install::python(model) {
                subtle(
                    ui,
                    p,
                    t(
                        "检测到以前通过内置语音验证的环境。",
                        "An environment previously verified with built-in speech is available.",
                    ),
                );
                if !busy
                    && ui
                        .button(t("使用已安装环境", "Use installed runtime"))
                        .clicked()
                {
                    self.draft.python = path.to_string_lossy().into_owned();
                }
            }
            if model.supports_mirror() {
                ui.add_enabled(
                    !busy,
                    egui::Checkbox::new(
                        &mut self.local_install.prefer_mirror,
                        t(
                            "改用模型作者的 Hugging Face 官方镜像下载",
                            "Use the publisher's official Hugging Face mirror",
                        ),
                    ),
                );
                subtle(ui,p,t("默认 ModelScope（国内推荐）。如果当前网络下载较慢，可改选同一模型的 HF 官方镜像，安装后校验文件哈希，不会自动切换下载源。已有完整缓存优先复用。","ModelScope is the default (recommended in mainland China). Choose the same publisher's HF mirror if your network is slow. File hashes are verified; the app does not switch sources automatically. Complete existing caches are reused first."));
            }
            if cfg!(windows) && model != Model::Whisper {
                ui.add_enabled(
                    !busy,
                    egui::Checkbox::new(
                        &mut self.local_install.cpu_only,
                        t(
                            "新装 CPU 版依赖（仍优先复用已验证环境）",
                            "CPU packages for new runtime (verified existing runtime reused first)",
                        ),
                    ),
                );
            }
            let can_install = !busy
                && !self.probe_busy
                && !self.main_active()
                && !self.inputs.iter().any(|i| i.active())
                && !model.custom_whisper();
            if ui
                .add_enabled(
                    can_install,
                    egui::Button::new(t(
                        "同意下载并安装／验证",
                        "Install and verify (allow downloads)",
                    )),
                )
                .clicked()
            {
                self.local_install.start(model, self.draft.python.clone());
            }
        }
        match &self.local_install.state {
            State::Idle => {}
            State::Busy(phase, bytes) => {
                let name = match phase {
                    Phase::Existing => t("检查已有环境", "Checking existing runtime"),
                    Phase::Python => t("下载并校验 Python", "Downloading and checking Python"),
                    Phase::Unpack => t("解压 Python", "Extracting Python"),
                    Phase::Dependencies => t("安装推理依赖", "Installing inference dependencies"),
                    Phase::Gpu => t("准备兼容的推理后端", "Preparing inference backend"),
                    Phase::Weights => t(
                        "获取模型权重（可能耗时较长）",
                        "Downloading model weights (may take a while)",
                    ),
                    Phase::WeightsMirror => t(
                        "检查缓存／按选择下载官方 HF 同权重",
                        "Checking cache / downloading the selected official HF checkpoint",
                    ),
                    Phase::Test => t(
                        "离线试转写，验证环境",
                        "Verifying with offline sample speech",
                    ),
                };
                ui.label(format!(
                    "{}: {name}",
                    self.local_install.model.map(Model::label).unwrap_or("ASR")
                ));
                if let Some((a, b)) = bytes {
                    ui.add(egui::ProgressBar::new(*a as f32 / *b as f32).show_percentage());
                } else {
                    ui.spinner();
                }
                if ui.button(t("取消安装", "Cancel installation")).clicked() {
                    self.local_install.cancel();
                }
            }
            State::Ready(path) => {
                ui.label(format!(
                    "{}: {}",
                    self.local_install.model.map(Model::label).unwrap_or("ASR"),
                    t(
                        "已通过真实离线试转写。",
                        "Real offline sample transcription passed.",
                    )
                ));
                if self.local_install.model == selected
                    && ui
                        .button(t(
                            "使用此环境（随后保存设置）",
                            "Use this runtime (then save settings)",
                        ))
                        .clicked()
                {
                    self.draft.python = path.to_string_lossy().into_owned();
                }
            }
            State::Failed(code) => {
                ui.label(format!(
                    "{}: {code}",
                    t(
                        "安装或验证失败，可重试",
                        "Install or verification failed; retry available"
                    )
                ));
                subtle(ui,p,t("日志位于应用数据目录 asr-runtime-v1/logs/last-install.log。原有配置、会话和模型缓存不受影响。","See asr-runtime-v1/logs/last-install.log in app data. Existing settings, sessions and model caches are preserved."));
            }
            State::Cancelled => {
                ui.label(t(
                    "已取消。可重新安装，已缓存权重会优先复用。",
                    "Cancelled. Retry to reuse cached model files.",
                ));
            }
        }
    }
}

#[cfg(test)]
mod catalog_tests {
    use super::*;
    #[test]
    fn provider_guide_needs_exact_model_endpoint_and_capability() {
        let mut cfg = Config::default();
        cfg.text.url = " HTTPS://API.DEEPSEEK.COM/v1/// ".into();
        assert_eq!(service_name(&cfg, 1, true), "DeepSeek Flash");
        cfg.text.model = "deepseek-flash-custom".into();
        assert_eq!(service_name(&cfg, 1, true), "Custom");
        cfg.text = cfg.vision.clone();
        assert!(preset(&cfg.text, TEXT_PRESETS).is_none());
        cfg.vision.url.push_str("?token=sk-private");
        assert_eq!(service_name(&cfg, 2, true), "Custom");
        cfg.text = Endpoint::at(
            "https://relay.invalid/api.deepseek.com/v1",
            "deepseek-flash",
        );
        assert_eq!(service_name(&cfg, 1, true), "Custom");
    }
    #[test]
    fn native_service_choices_track_the_original_catalog_by_role() {
        use std::collections::BTreeSet;
        let original = include_str!("../../shared/providerCatalog.ts");
        let pattern =
            regex::Regex::new(r"(?s)capability: '([^']+)'.*?baseUrl: '([^']*)'.*?model: '([^']*)'")
                .unwrap();
        let mut expected = BTreeSet::new();
        for found in pattern.captures_iter(original) {
            let (_, [role, url, model]) = found.extract();
            if !url.is_empty() {
                // Preserve the old Electron catalog. The native preview replaces
                // the retired MiMo language and vision IDs, leaving ASR alone.
                let model = match (role, url, model) {
                    ("text-llm", crate::setup::MIMO, "mimo-v2.5-pro") => "mimo-v2.6-pro",
                    ("vision", crate::setup::MIMO, "mimo-v2.5") => "mimo-v2.6-flash",
                    _ => model,
                };
                expected.insert((role, url, model));
            }
        }
        let mut actual = BTreeSet::new();
        for (role, choices) in [
            ("text-llm", TEXT_PRESETS),
            ("vision", VISION_PRESETS),
            ("asr-realtime", REALTIME_PRESETS),
            ("asr-segment", SEGMENT_PRESETS),
        ] {
            for &(_, url, model) in choices {
                assert!(crate::setup::key_page(url).is_some());
                actual.insert((role, url, model));
            }
        }
        assert_eq!(expected, actual);
    }
}
