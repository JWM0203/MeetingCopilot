use super::*;
use egui::{Align, Layout, Order};
fn label<'a>(en: bool, zh: &'a str, eng: &'a str) -> &'a str {
    if en {
        eng
    } else {
        zh
    }
}
fn title(ui: &mut Ui, p: Palette, t: &str) {
    ui.add_space(6.);
    ui.label(RichText::new(t).font(bold(13.)).color(p.accent));
    ui.add_space(2.);
}
fn subtle(ui: &mut Ui, p: Palette, t: &str) {
    ui.add(egui::Label::new(RichText::new(t).size(12.).color(p.dim)).wrap());
}
fn row(ui: &mut Ui, p: Palette, t: &str, ctrl: impl FnOnce(&mut Ui)) {
    ui.horizontal(|ui| {
        ui.set_min_height(28.);
        ui.label(RichText::new(t).font(font(13.)).color(p.text));
        ui.with_layout(Layout::right_to_left(Align::Center), ctrl);
    });
}
fn toggle(ui: &mut Ui, p: Palette, t: &str, on: &mut bool) {
    row(ui, p, t, |ui| {
        let (rect, btn) = ui.allocate_exact_size(vec2(34., 20.), Sense::click());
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
        let width = ui.available_width().clamp(90., 210.);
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
        for (v, name) in options.iter().rev() {
            if ui.selectable_label(*value == *v, *name).clicked() {
                *value = *v
            }
        }
    })
}
fn slider(ui: &mut Ui, p: Palette, en: bool, cfg: &mut Config) {
    row(ui, p, label(en, "面板透明度", "Panel opacity"), |ui| {
        ui.label(RichText::new(format!("{}%", cfg.alpha)).color(p.accent));
    });
    ui.spacing_mut().slider_width = ui.available_width() - 4.;
    ui.add(
        egui::Slider::new(&mut cfg.alpha, 15..=100)
            .step_by(5.)
            .show_value(false)
            .trailing_fill(true),
    );
    ui.columns(4, |cols| {
        for (i, (v, zh, eng)) in [
            (15, "通透", "Clear"),
            (55, "默认", "Default"),
            (80, "清晰", "Dense"),
            (100, "实色", "Solid"),
        ]
        .iter()
        .enumerate()
        {
            if cols[i]
                .selectable_label(cfg.alpha == *v, label(en, zh, eng))
                .clicked()
            {
                cfg.alpha = *v
            }
        }
    });
}
fn endpoint(
    ui: &mut Ui,
    p: Palette,
    en: bool,
    ep: &mut Endpoint,
    list: &[(&str, &str, &str)],
    vision: bool,
    demo: bool,
) -> bool {
    let name = list
        .iter()
        .find(|(_, url, m)| ep.url == *url && ep.model == *m)
        .map_or(label(en, "自定义", "Custom"), |v| v.0);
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
    let url = ep.url.clone();
    edit(ui, p, "URL", &mut ep.url, false);
    if ep.url != url {
        ep.key.clear()
    }
    edit(ui, p, label(en, "模型名", "Model"), &mut ep.model, false);
    if !demo {
        edit(ui, p, "API Key", &mut ep.key, true)
    }
    if vision {
        edit(ui, p, label(en, "独立代理", "Proxy"), &mut ep.proxy, false)
    }
    let mut test = false;
    ui.horizontal(|ui| {
        if demo {
            ui.label(label(en, "离线演示", "Offline demo"));
            return;
        }
        test = ui
            .button(label(en, "测试连接", "Test connection"))
            .clicked();
        if !ep.key.is_empty() && ui.button(label(en, "清除密钥", "Clear key")).clicked() {
            ep.key.clear()
        }
    });
    test
}
impl Desk {
    fn probe_message(&self, ui: &mut Ui, p: Palette, index: usize) {
        if self
            .checked
            .as_ref()
            .is_some_and(|(slot, cfg)| *slot == index && cfg == &self.draft)
            && !self.settings_message.is_empty()
        {
            subtle(ui, p, &self.settings_message);
        }
    }
    pub fn settings(&mut self, ui: &mut Ui, p: Palette, b: Rect, tight: bool) {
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
                ne: 12,
                sw: 0,
                se: 12,
            },
            p.panel,
        );
        line(ui, x, y, x, y + h, p.line);
        centre(
            ui,
            r(x + pad - 3., y, 24., head),
            "\u{e713}",
            glyph(16.),
            p.dim,
        );
        let name = if !self.cfg.setup {
            t("首次配置", "First setup")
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
        let tw = (w - 22.) / 5.;
        for (i, (pg, zh, english)) in [
            (Page::Look, "外观", "Look"),
            (Page::Audio, "音频", "Audio"),
            (Page::Model, "模型", "Models"),
            (Page::Files, "资料库", "Files"),
            (Page::Other, "其他", "More"),
        ]
        .iter()
        .enumerate()
        {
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
            if on {
                ui.painter().rect_filled(
                    r(rect.center().x - 16., rect.bottom() - 2., 32., 2.),
                    1,
                    p.accent,
                );
            }
        }
        let top = y + head + 34.;
        line(ui, x, top, x + w, top, p.line);
        let mut sc = section(
            ui,
            "sheet",
            r(x + pad, top + 2., w - 2. * pad, h - head - 38. - tail),
        );
        let sheet = egui::ScrollArea::vertical()
            .id_salt(("tabs", page as usize))
            .auto_shrink([false, false]);
        sheet.show(&mut sc, |ui| {
            ui.set_min_width(ui.available_width() - 3.0);
            ui.spacing_mut().item_spacing.y = 6.;
            self.sheet_body(ui, p, page, tight);
            ui.add_space(12.);
        });
        line(ui, x, h - tail, x + w, h - tail, p.line);
        let cy = h - tail / 2.;
        let status = if self.demo {
            t("演示", "Demo")
        } else if self.probe_busy {
            t("正在测试…", "Testing…")
        } else if self.launch_protection != self.draft.stealth {
            t("下次启动生效", "On restart")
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
    fn sheet_body(&mut self, ui: &mut Ui, p: Palette, page: Page, tight: bool) {
        let en = self.draft.ui_en;
        let t = |a, b| label(en, a, b);
        match page {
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
                slider(ui, p, en, &mut self.draft);
                ui.separator();
                toggle(
                    ui,
                    p,
                    t("背景磨砂", "Background blur"),
                    &mut self.draft.frost,
                );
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
                    &[(false, "中文"), (true, "English")],
                );
            }
            Page::Audio => {
                title(ui, p, t("输入设备", "Inputs"));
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
                    let active = self.inputs[i].active();
                    let mut a = active;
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
                    let level = if self.demo && a {
                        if i == 0 {
                            20
                        } else {
                            13
                        }
                    } else {
                        (self.inputs[i].level.sqrt() * 48.) as i32
                    };
                    let (meter, _) =
                        ui.allocate_exact_size(vec2(ui.available_width(), 7.), Sense::hover());
                    let length = meter.width() / 30.;
                    for j in 0..30 {
                        ui.painter().rect_filled(
                            r(
                                meter.left() + j as f32 * length,
                                meter.top(),
                                length - 3.,
                                6.,
                            ),
                            2,
                            if j < level && a { p.accent } else { p.line },
                        );
                    }
                    if !self.inputs[i].info.is_empty() {
                        subtle(ui, p, &self.inputs[i].info)
                    }
                }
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
                if ui.button(t("刷新设备", "Refresh inputs")).clicked() && !self.demo {
                    self.devices = asr::devices()
                }
                ui.separator();
                self.recognition(ui, p, en);
                if ui
                    .button(t("服务状态与诊断", "Service diagnostics"))
                    .clicked()
                {
                    self.page(Page::Help)
                }
            }
            Page::Model => {
                if !self.cfg.setup {
                    title(ui, p, t("选择起步方案", "Start with a preset"));
                    ui.horizontal_wrapped(|ui| {
                        if ui.button(t("本地转写", "Local")).clicked() {
                            self.draft.backend = "local-realtime".into()
                        }
                        if ui.button(t("百炼流式", "Realtime")).clicked() {
                            self.draft.backend = "cloud-realtime".into()
                        }
                        if ui.button("MiMo").clicked() {
                            self.draft.backend = "cloud".into();
                            if self.draft.text.url != "https://api.xiaomimimo.com/v1" {
                                self.draft.text =
                                    Endpoint::at("https://api.xiaomimimo.com/v1", "mimo-v2.5-pro")
                            }
                        }
                    });
                    subtle(
                        ui,
                        p,
                        t(
                            "仅转写时，回答模型可留空。",
                            "You can skip the answer model for transcription only.",
                        ),
                    );
                }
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
                self.recognition(ui, p, en);
                ui.separator();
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
                    &[(false, "中文"), (true, "English")],
                );
                toggle(
                    ui,
                    p,
                    t("多模态回答", "Vision answers"),
                    &mut self.draft.vision_mode,
                );
                ui.separator();
                title(ui, p, t("文本模型与翻译", "Text and translation"));
                if ui
                    .push_id("text", |ui| {
                        endpoint(
                            ui,
                            p,
                            en,
                            &mut self.draft.text,
                            &[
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
                                    "MiMo V2.5 Pro",
                                    "https://api.xiaomimimo.com/v1",
                                    "mimo-v2.5-pro",
                                ),
                            ],
                            false,
                            self.demo,
                        )
                    })
                    .inner
                {
                    self.probe(1)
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
                            &[
                                ("MiMo V2.5", "https://api.xiaomimimo.com/v1", "mimo-v2.5"),
                                (
                                    "Gemini Flash",
                                    "https://generativelanguage.googleapis.com/v1beta/openai",
                                    "gemini-2.5-flash",
                                ),
                            ],
                            true,
                            self.demo,
                        )
                    })
                    .inner
                {
                    self.probe(2)
                }
                self.probe_message(ui, p, 2);
            }
            Page::Files => {
                title(ui, p, t("本次会议", "This meeting"));
                for (key, zh, english) in [
                    ("resume", "简历", "Résumé"),
                    ("jd", "岗位说明", "Job description"),
                ] {
                    let name = if key == "resume" {
                        &self.book.active().resume_name
                    } else {
                        &self.book.active().jd_name
                    };
                    let display = if name.is_empty() {
                        t("导入", "Import").into()
                    } else {
                        short(name, 16)
                    };
                    let set = !name.is_empty();
                    let mut clear = false;
                    let mut open = false;
                    row(ui, p, t(zh, english), |ui| {
                        if set && ui.small_button("×").clicked() {
                            clear = true
                        }
                        if ui.button(display).clicked() {
                            open = true
                        }
                    });
                    if clear {
                        let sess = self.book.edit();
                        if key == "resume" {
                            sess.resume_name.clear();
                            sess.resume_text.clear()
                        } else {
                            sess.jd_name.clear();
                            sess.jd_text.clear()
                        }
                        self.mark()
                    }
                    if open {
                        self.import(key)
                    }
                }
                subtle(
                    ui,
                    p,
                    t(
                        "支持 PDF、DOCX、Markdown 和纯文本。",
                        "PDF, DOCX, Markdown and text files.",
                    ),
                );
                ui.separator();
                title(ui, p, t("本地资料库", "Local library"));
                subtle(ui,p,t("本地检索，可选离线 E5 模型。相关片段会随问题发送到回答模型。","Local search with optional offline E5. Matching excerpts are sent to your answer provider."));
                if !self.draft.root.is_empty() {
                    ui.label(&self.draft.root);
                }
                ui.horizontal_wrapped(|ui| {
                    if ui.button(t("选择文件夹", "Choose folder")).clicked() {
                        self.import("root")
                    }
                    if !self.draft.root.is_empty() {
                        if ui.button(t("关闭", "Disable")).clicked() {
                            self.draft.root.clear()
                        }
                        if self.cfg.root == self.draft.root
                            && ui.button(t("重建索引", "Rebuild")).clicked()
                        {
                            self.scan(true)
                        }
                    }
                });
                subtle(ui, p, &self.library_info);
                if !self.cfg.root.is_empty() && self.draft.root == self.cfg.root {
                    title(ui, p, t("本次会议的范围", "Meeting scope"));
                    subtle(
                        ui,
                        p,
                        t(
                            "范围修改即时生效。全不选时使用全部资料。",
                            "Scope changes apply immediately. Select none for all documents.",
                        ),
                    );
                    let mut changed = false;
                    let sess = self.book.edit();
                    let old = sess.rag;
                    toggle(
                        ui,
                        p,
                        t("本会话使用资料库", "Use this library"),
                        &mut sess.rag,
                    );
                    if sess.rag {
                        for path in &self.docs {
                            let mut yes = sess.paths.contains(path);
                            if ui.checkbox(&mut yes, path).changed() {
                                if yes {
                                    sess.paths.push(path.clone())
                                } else {
                                    sess.paths.retain(|s| s != path)
                                }
                                changed = true
                            }
                        }
                    }
                    if changed || old != sess.rag {
                        self.mark()
                    }
                }
                ui.separator();
                if ui
                    .button(t("导入旧版会话副本", "Import a sessions.json copy"))
                    .clicked()
                {
                    self.import("sessions")
                }
            }
            Page::Other => {
                title(ui, p, t("共享与录屏", "Sharing and recording"));
                let state = match self.protected {
                    _ if self.demo => t("演示未启用", "Demo only"),
                    Some(true) => t("已开启", "On"),
                    Some(false) => t("已关闭", "Off"),
                    None => t("无法确认", "Unknown"),
                };
                row(ui, p, t("当前窗口保护", "Current protection"), |ui| {
                    ui.label(RichText::new(state).color(p.accent));
                });
                toggle(
                    ui,
                    p,
                    t("下次启动保护窗口", "Protect on next launch"),
                    &mut self.draft.stealth,
                );
                subtle(
                    ui,
                    p,
                    t(
                        "完整退出再启动后生效。请在接收端核实共享效果。",
                        "Applies on full restart. Verify with the receiver before sharing.",
                    ),
                );
                ui.separator();
                title(ui, p, t("快捷键与启动", "Shortcuts and startup"));
                edit(
                    ui,
                    p,
                    t("显示或隐藏", "Show / hide"),
                    &mut self.draft.toggle,
                    false,
                );
                edit(
                    ui,
                    p,
                    t("框选提问", "Region capture"),
                    &mut self.draft.shot,
                    false,
                );
                if let Some(d) = &self.desktop {
                    if !d.warning.is_empty() {
                        subtle(ui, p, &d.warning)
                    }
                }
                toggle(
                    ui,
                    p,
                    t("开机启动", "Start with Windows"),
                    &mut self.draft.launch,
                );
                toggle(ui, p, t("显示延迟 HUD", "Latency HUD"), &mut self.draft.hud);
                if ui.button(t("帮助与诊断", "Help & diagnostics")).clicked() {
                    self.page(Page::Help)
                }
            }
            Page::Help => {
                title(ui, p, t("服务诊断", "Service diagnostics"));
                let report=format!("MeetingCopilot · Windows x64\nASR   {}  {}\nSystem   {} frames\nMic   {} frames\nLatency   {} ms · infer   {} ms\nProtection   {:?}\nText   {}   Vision   {}",self.cfg.backend,self.cfg.local_model,self.inputs[0].frames,self.inputs[1].frames,self.stats[0],self.stats[1],self.protected,self.cfg.text.ready(),self.cfg.vision.ready());
                ui.monospace(&report);
                if ui.button(t("复制诊断信息", "Copy diagnostics")).clicked() {
                    ui.ctx().copy_text(report);
                    self.note(t("已复制", "Copied"))
                }
                title(ui, p, t("窗口快捷键", "In-window keys"));
                for (k, zh, eng) in [
                    ("F", "专注提词", "Focus"),
                    ("M", "我的麦克风", "Microphone"),
                    ("Space", "会议声音", "Meeting"),
                    ("T", "双语转写", "Translate"),
                    ("R", "重新回答", "Retry"),
                    ("Ctrl + K", "更多操作", "More actions"),
                    ("Ctrl + ,", "设置", "Settings"),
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
        title(ui, p, t("语音识别（ASR）", "Speech recognition · ASR"));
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
                ui.label("Whisper large-v3-turbo");
            }
            "cloud-realtime" => {
                if endpoint(
                    ui,
                    p,
                    en,
                    &mut self.draft.realtime,
                    &[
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
                    ],
                    false,
                    self.demo,
                ) {
                    self.probe(0)
                }
            }
            _ => {
                if endpoint(
                    ui,
                    p,
                    en,
                    &mut self.draft.segment,
                    &[("MiMo ASR", "https://api.xiaomimimo.com/v1", "mimo-v2.5-asr")],
                    false,
                    self.demo,
                ) {
                    self.probe(0)
                }
            }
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
                .button(t("测试本地识别服务", "Test local ASR service"))
                .clicked()
            {
                self.probe(0)
            }
        }
        self.probe_message(ui, p, 0);
        select(
            ui,
            p,
            "asr-language",
            t("识别语言", "Language"),
            &mut self.draft.language,
            &[
                ("auto", t("自动检测", "Auto")),
                ("zh", "中文"),
                ("en", "English"),
            ],
        );
    }
}

impl Desk {
    pub fn popup(&mut self, ui: &mut Ui, p: Palette, same: bool) {
        let item = self.menu.unwrap();
        let anchor = match item {
            Menu::Sessions => pos2(18., 50.),
            Menu::More => pos2(ui.max_rect().right() - 239., 46.),
            Menu::Opacity => pos2(ui.max_rect().right() - 302., 46.),
            Menu::Privacy => pos2(ui.max_rect().right() - 315., 49.),
            Menu::History => pos2(ui.max_rect().right() - 340., 100.),
            _ => pos2(
                (ui.max_rect().right() * 0.4).max(128.),
                (ui.max_rect().bottom() - 288.).max(45.),
            ),
        };
        let ctx = ui.ctx().clone();
        let mut dismiss = false;
        let popup = egui::Area::new(egui::Id::new(("menu", item as u8)))
            .order(Order::Foreground)
            .fixed_pos(anchor)
            .movable(false);
        let pop = popup.show(&ctx, |ui| {
            egui::Frame::popup(ui.style())
                .fill(p.panel)
                .corner_radius(12)
                .inner_margin(10)
                .show(ui, |ui| {
                    let width = match item {
                        Menu::History => 290.,
                        Menu::Opacity | Menu::Privacy => 259.,
                        _ => 201.,
                    };
                    ui.set_width(width);
                    ui.spacing_mut().item_spacing.y = 2.;
                    egui::ScrollArea::vertical()
                        .max_height(ctx.screen_rect().height() - anchor.y - 33.)
                        .show(ui, |ui| {
                            dismiss = self.menu_body(ui, p, item, width);
                        });
                });
        });
        if dismiss || same && pop.response.clicked_elsewhere() {
            self.menu = None
        }
    }
    fn menu_body(&mut self, ui: &mut Ui, p: Palette, item: Menu, width: f32) -> bool {
        let ctx = ui.ctx().clone();
        let en = self.cfg.ui_en;
        let t = |a, b| label(en, a, b);
        let mut dismiss = false;
        let action = |ui: &mut Ui, name: &str, hot: &str| {
            let (rect, resp) = ui.allocate_exact_size(vec2(width, 29.), Sense::click());
            if resp.hovered() || resp.has_focus() {
                ui.painter().rect_filled(rect, 6, p.pill);
            }
            text(ui, rect.shrink2(vec2(8., 0.)), name, font(13.), p.text);
            if !hot.is_empty() {
                ui.painter().text(
                    rect.right_center() - vec2(8., 0.),
                    Align2::RIGHT_CENTER,
                    hot,
                    font(12.),
                    p.dim,
                );
            }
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
                let old = self.cfg.alpha;
                slider(ui, p, en, &mut self.cfg);
                if old != self.cfg.alpha && ctx.input(|i| !i.pointer.primary_down()) {
                    let _ = self.save_cfg(self.cfg.clone());
                }
                if !self.demo && ui.input(|i| i.pointer.any_released()) && self.cfg.save().is_err()
                {
                    self.note("未能保存透明度 · Save failed")
                }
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
                    self.rename = Some(self.book.active().name.clone());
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
                        &short(&s.name, 13),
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
                for (zh, eng) in [
                    ("总结本次会议", "Summarize this meeting"),
                    ("列出行动项", "List next actions"),
                ] {
                    if action(ui, t(zh, eng), "") {
                        self.ask("free", t(zh, eng).into());
                        dismiss = true
                    }
                }
                ui.separator();
                if action(ui, t("截图提问", "Ask about a region"), "") {
                    self.shot();
                    dismiss = true
                }
                if action(ui, t("会议资料库", "Meeting library"), "") {
                    self.page(Page::Files)
                }
                if action(ui, t("导入简历", "Import résumé"), "") {
                    self.import("resume");
                    dismiss = true
                }
                if action(ui, t("导入岗位说明", "Import job description"), "") {
                    self.import("jd");
                    dismiss = true
                }
                if action(ui, t("回答与模型", "Answer models"), "") {
                    self.page(Page::Model)
                }
            }
            Menu::More => {
                if action(
                    ui,
                    t("持续回答", "Continuous answers"),
                    if self.cfg.continuous { "✓" } else { "" },
                ) {
                    let mut c = self.cfg.clone();
                    c.continuous = !c.continuous;
                    self.save_cfg(c);
                    dismiss = true
                }
                if action(ui, t("专注提词", "Focus mode"), "F") {
                    self.focus = !self.focus;
                    dismiss = true
                }
                if action(ui, t("双语转写", "Translate"), "T") {
                    self.bilingual();
                    dismiss = true
                }
                if action(ui, t("切换主题", "Switch theme"), "") {
                    let mut c = self.cfg.clone();
                    c.light = !c.light;
                    c.system_theme = false;
                    self.save_cfg(c);
                    dismiss = true
                }
                if action(ui, t("回答历史", "Answer history"), "›") {
                    self.menu = Some(Menu::History)
                }
                ui.separator();
                if action(ui, t("截图提问", "Ask about a region"), "") {
                    self.shot();
                    dismiss = true
                }
                if action(ui, t("会议资料库", "Meeting library"), "") {
                    self.page(Page::Files)
                }
                if action(ui, t("导出转写与问答", "Export meeting"), "TXT") {
                    self.export();
                    dismiss = true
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
                if action(ui, t("帮助与诊断", "Help & diagnostics"), "") {
                    self.page(Page::Help)
                }
                if action(ui, t("设置", "Settings"), "Ctrl ,") {
                    self.page(Page::Look)
                }
                if action(ui, t("隐藏窗口", "Hide window"), "H") {
                    self.hide(&ctx, true)
                }
                if action(ui, t("退出", "Quit"), "") {
                    self.quit(&ctx)
                }
            }
        }
        dismiss
    }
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
