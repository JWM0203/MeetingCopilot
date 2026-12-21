use super::*;
use crate::settings::{label, row, subtle, title, toggle};
use std::sync::atomic::Ordering;

#[derive(Clone, PartialEq)]
pub struct ScopeDraft {
    pub enabled: bool,
    pub selected: bool,
    pub paths: Vec<String>,
}
impl ScopeDraft {
    pub fn from_session(session: &Session) -> Self {
        Self {
            enabled: session.rag,
            selected: session.selected_only || !session.paths.is_empty(),
            paths: session.paths.clone(),
        }
    }
    pub fn valid(&self, docs: &[String]) -> bool {
        !self.enabled || !self.selected || self.paths.iter().any(|path| docs.contains(path))
    }
}
impl Desk {
    fn cancel_library_answers(&mut self, session_id: Option<&str>) {
        for session in &mut self.book.sessions {
            if session_id.is_some_and(|id| id != session.id) {
                continue;
            }
            for turn in &mut session.turns {
                if let Some(cancel) = self.active.remove(&turn.id) {
                    cancel.store(true, Ordering::Release);
                    turn.status = "error".into();
                    turn.error =
                        "资料范围已更改，请重新提问。 · Library changed. Ask again.".into();
                }
            }
        }
        self.auto = None;
        self.mark();
    }
    pub fn library_changed(&mut self, root_changed: bool) {
        self.cancel_library_answers(None);
        if !self.demo {
            ai::disable();
        }
        self.index_seq += 1;
        self.indexing = false;
        self.library_info.clear();
        self.docs.clear();
        self.scope_draft = None;
        if root_changed {
            // A matching relative filename in a different directory is not
            // evidence of user consent to use it, including after Undo.
            for session in self
                .book
                .sessions
                .iter_mut()
                .chain(self.undo.iter_mut().map(|(_, s)| s))
            {
                session.rag = false;
                session.paths.clear();
                session.selected_only = false;
            }
        }
        if self.cfg.library_active() {
            self.scan(false);
        }
    }

    pub fn set_library(&mut self, root: String, enabled: bool) {
        let root_changed = root != self.cfg.root;
        if !root_changed && enabled == self.cfg.library_enabled {
            return;
        }
        let cfg = Config {
            root,
            library_enabled: enabled,
            ..self.cfg.clone()
        };
        if !self.save_cfg(cfg) {
            return;
        }
        self.draft.root = self.cfg.root.clone();
        self.draft.library_enabled = enabled;
        self.library_changed(root_changed);
    }

    pub fn scope_valid(&self) -> bool {
        self.scope_draft.as_ref().is_none_or(|d| {
            d == &ScopeDraft::from_session(self.book.active()) || d.valid(&self.docs)
        })
    }

    pub fn save_scope(&mut self) {
        if !self.scope_valid() {
            return;
        }
        let Some(mut draft) = self.scope_draft.take() else {
            return;
        };
        if draft == ScopeDraft::from_session(self.book.active()) {
            return;
        }
        let sid = self.book.current_id.clone();
        self.cancel_library_answers(Some(&sid));
        if !draft.selected {
            draft.paths.clear();
        } else if draft.enabled {
            draft.paths.retain(|path| self.docs.contains(path));
        }
        let session = self.book.edit();
        session.rag = draft.enabled;
        session.selected_only = draft.selected;
        session.paths = draft.paths;
        self.mark();
    }

    fn scope(&mut self, ui: &mut Ui, p: Palette, en: bool) {
        let t = |a, b| label(en, a, b);
        title(ui, p, t("本次会议的范围", "Meeting scope"));
        let snapshot = ScopeDraft::from_session(self.book.active());
        let scope = self.scope_draft.get_or_insert_with(|| snapshot.clone());
        toggle(
            ui,
            p,
            t("本次会议使用资料库", "Use in this meeting"),
            &mut scope.enabled,
        );
        if scope.enabled {
            ui.horizontal_wrapped(|ui| {
                ui.radio_value(&mut scope.selected, false, t("全部资料", "All documents"));
                ui.radio_value(&mut scope.selected, true, t("仅选定资料", "Selected only"));
            });
            if scope.selected {
                if !self.docs.is_empty() {
                    egui::ScrollArea::vertical()
                        .id_salt("documents")
                        .max_height(185.)
                        .show(ui, |ui| {
                            for path in &self.docs {
                                let mut yes = scope.paths.contains(path);
                                if ui.checkbox(&mut yes, path).changed() {
                                    if yes {
                                        scope.paths.push(path.clone());
                                    } else {
                                        scope.paths.retain(|s| s != path);
                                    }
                                }
                            }
                        });
                }
                if !scope.valid(&self.docs) {
                    subtle(ui,p,t("请选择至少一份有效资料。未保存时仍使用原范围。","Select at least one available document. Until saved, the previous scope still applies."));
                }
            }
        }
        if scope != &snapshot {
            let valid = scope.valid(&self.docs);
            ui.horizontal_wrapped(|ui| {
                if ui
                    .add_enabled(valid, egui::Button::new(t("保存范围", "Save scope")))
                    .clicked()
                {
                    self.save_scope();
                }
                if ui
                    .button(t("放弃范围修改", "Discard scope changes"))
                    .clicked()
                {
                    self.scope_draft = None;
                }
            });
        }
    }

    pub fn files(&mut self, ui: &mut Ui, p: Palette, en: bool) {
        let t = |a, b| label(en, a, b);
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
                self.mark();
                self.warm();
            }
            if open {
                self.import(key)
            }
        }
        subtle(
                    ui,
                    p,
                    t(
                        "简历和岗位说明导入或移除后立即生效。支持 PDF、DOCX、Markdown 和纯文本。",
                        "Résumé and job changes take effect immediately. PDF, DOCX, Markdown and plain text are supported.",
                    ),
                );
        row(ui, p, t("默认资料", "Default document"), |ui| {
            if !self.draft.background_text.is_empty() && ui.small_button("×").clicked() {
                self.draft.background_name.clear();
                self.draft.background_text.clear();
            }
            let name = if self.draft.background_name.is_empty() {
                t("导入", "Import").into()
            } else {
                short(&self.draft.background_name, 16)
            };
            if ui.button(name).clicked() {
                self.import("background");
            }
        });
        subtle(ui,p,t("默认资料保存后用于未设置简历和岗位说明的会议。回答和会议声音开启后的预热会将适用资料发送到模型服务。","Save to use the default document when both meeting slots are empty. Answers and prewarming during meeting capture send applicable material to the model provider."));
        ui.separator();
        title(ui, p, t("本地资料库", "Local library"));
        subtle(ui,p,t("本地检索，可选离线 E5 模型。相关片段会随问题发送到回答模型。","Local search with optional offline E5. Matching excerpts are sent to your answer provider."));
        subtle(ui,p,t("开关和文件夹立即保存。关闭后保留范围，更换文件夹会重置所有会议的选择。","Switch and folder save immediately. Disabling keeps scopes. Changing folders resets them for all meetings."));
        let mut enabled = self.cfg.library_enabled;
        toggle(ui, p, t("启用资料库", "Enable library"), &mut enabled);
        if enabled != self.cfg.library_enabled {
            self.set_library(self.cfg.root.clone(), enabled);
        }
        if !self.cfg.root.is_empty() {
            ui.add(egui::Label::new(&self.cfg.root).wrap());
        }
        ui.horizontal_wrapped(|ui| {
            if ui.button(t("选择文件夹", "Choose folder")).clicked() {
                self.import("root")
            }
            if self.cfg.library_active() {
                if ui
                    .add_enabled(!self.indexing, egui::Button::new(t("扫描变更", "Refresh")))
                    .clicked()
                {
                    self.scan(false);
                }
                if ui
                    .add_enabled(!self.indexing, egui::Button::new(t("重建索引", "Rebuild")))
                    .clicked()
                {
                    self.scan(true);
                }
            }
        });
        if self.cfg.library_active() {
            subtle(ui, p, &self.library_info);
            self.scope(ui, p, en);
        } else if enabled {
            subtle(ui, p, t("请先选择文件夹。", "Choose a folder to begin."));
        }
        ui.separator();
        if !self.demo && electron_home().is_some() {
            if ui
                .button(t("读取旧版兼容设置", "Load compatible Electron settings"))
                .clicked()
            {
                self.import("legacy-settings");
            }
            subtle(
                ui,
                p,
                t(
                    "只预填兼容项，保存后生效。无法迁移的密钥请重新填写；不会启用旧版资料访问或录音。",
                    "Compatible settings are staged until saved. Re-enter unavailable keys. This does not enable legacy library access or capture.",
                ),
            );
        }
        if ui
            .button(t("导入旧版会话副本", "Import a sessions.json copy"))
            .clicked()
        {
            self.import("sessions")
        }
    }
}
