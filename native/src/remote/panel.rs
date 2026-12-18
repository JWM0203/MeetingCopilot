use super::*;
use crate::{
    settings::{label, subtle, title, toggle},
    Palette,
};
use qrcode::{Color, QrCode};

fn qr(ctx: &egui::Context, link: &str) -> Option<egui::TextureHandle> {
    let encoded = QrCode::new(link.as_bytes()).ok()?;
    let n = encoded.width();
    let mut pixels = egui::ColorImage::new([n + 8, n + 8], egui::Color32::WHITE);
    for y in 0..n {
        for x in 0..n {
            if encoded[(x, y)] == Color::Dark {
                pixels[(x + 4, y + 4)] = egui::Color32::BLACK;
            }
        }
    }
    Some(ctx.load_texture("pair", pixels, egui::TextureOptions::NEAREST))
}
impl Desk {
    pub(crate) fn remote_settings(&mut self, ui: &mut egui::Ui, p: Palette, en: bool) {
        let t = |zh, eng| label(en, zh, eng);
        title(
            ui,
            p,
            t("连接浏览器 · 实验", "Connect browser · Experimental"),
        );
        if self.wan.starting.is_some() {
            ui.horizontal(|ui| {
                ui.spinner();
                ui.label(t("正在建立加密中继…", "Connecting to relay…"));
                if ui.button(t("取消", "Cancel")).clicked() {
                    self.wan.starting = None;
                }
            });
            ui.ctx().request_repaint_after(Duration::from_millis(160));
            return;
        }
        let Some(mut r) = self.remote.take() else {
            let configured = ["MC_REMOTE_BIND", "MC_REMOTE_CERT", "MC_REMOTE_KEY"]
                .iter()
                .any(|key| std::env::var_os(key).is_some());
            let start = ui
                .horizontal(|ui| {
                    let start = ui
                        .button(if configured {
                            t("开启临时配对", "Start pairing")
                        } else {
                            t("本机测试", "Local test")
                        })
                        .clicked();
                    if !configured
                        && ui
                            .selectable_label(self.lan.open, t("局域网 · 手机", "LAN · Phone"))
                            .clicked()
                    {
                        self.wan.open = false;
                        if self.lan.open {
                            self.lan.open = false;
                        } else {
                            self.lan.refresh();
                        }
                    }
                    if ui
                        .selectable_label(self.wan.open, t("跨网 · 4G", "Internet"))
                        .clicked()
                    {
                        self.wan.open = !self.wan.open;
                        self.wan.failed = false;
                        self.lan.open = false;
                    }
                    start
                })
                .inner;
            if self.wan.open && !start {
                subtle(ui,p,t("经 tunnl.gg 临时中继，手机免装证书。网页由第三方转发，语音和文字另行加密。仅在信任此服务时开启。",
                    "Temporary tunnl.gg relay. No certificate setup. Audio and text are encrypted separately. Use only if you trust this service to deliver the page."));
                if ui
                    .button(t("开启跨网配对", "Start internet pairing"))
                    .clicked()
                {
                    self.wan.starting =
                        relay::Attempt::start(ui.ctx(), self.book.current_id.clone()).ok();
                    self.wan.failed = self.wan.starting.is_none();
                }
                if self.wan.failed {
                    subtle(
                        ui,
                        p,
                        t(
                            "中继不可用，请检查网络与 OpenSSH 后重试。",
                            "Relay unavailable. Check your network and OpenSSH.",
                        ),
                    );
                }
                return;
            }
            let lan = self.lan.open && self.lan.panel(ui, p, en);
            if start || lan {
                let sid = self.book.current_id.clone();
                let result = if lan {
                    self.lan
                        .trial
                        .as_ref()
                        .ok_or(())
                        .and_then(|trial| Server::trial(ui.ctx(), trial))
                        .map(|server| Remote::with_server(server, sid))
                } else {
                    self.lan.open = false;
                    Remote::new(ui.ctx(), sid)
                };
                match result {
                    Ok(r) => self.remote = Some(r),
                    Err(_) => self.note(t(
                        "请检查本机地址和 HTTPS 证书",
                        "Check the local address and HTTPS certificate",
                    )),
                }
            }
            return;
        };
        let mut end = false;
        let left = r
            .deadline
            .saturating_duration_since(Instant::now())
            .as_secs()
            + 1;
        if let Some(invite) = r.invite {
            let link = r.server.link(invite);
            if r.qr.is_none() {
                r.qr = qr(ui.ctx(), &link);
            }
            ui.horizontal(|ui| {
                if let Some(image) = r.qr.as_ref() {
                    let size = 4. * image.size()[0] as f32 / ui.ctx().pixels_per_point().max(1.);
                    ui.image((image.id(), egui::Vec2::splat(size.clamp(124., 164.))));
                }
                ui.vertical(|ui| {
                    ui.label(format!("{} · {} s", t("等待连接", "Waiting"), left));
                    if r.server.host.starts_with("127.") {
                        subtle(ui, p, t("仅本机浏览器", "This computer only"));
                    }
                    subtle(ui, p, &r.server.host);
                    if r.server.is_relay() {
                        subtle(
                            ui,
                            p,
                            t(
                                "扫码后核对域名，点 Continue to site。",
                                "Check the site name, then select Continue to site.",
                            ),
                        );
                    } else if std::env::var_os("MC_REMOTE_CERT").is_some() {
                        if ui.button(t("打开网页", "Open browser")).clicked() {
                            ui.ctx().open_url(egui::OpenUrl::new_tab(link.clone()));
                        }
                    } else if self.lan.open {
                        subtle(
                            ui,
                            p,
                            t(
                                "仅供已核对证书的测试设备。",
                                "Only for devices that verified the certificate.",
                            ),
                        );
                    } else {
                        subtle(
                            ui,
                            p,
                            t(
                                "临时测试证书，仅供本机自动验证。",
                                "Test certificate for local automation only.",
                            ),
                        );
                    }
                    let copied = r
                        .copied_at
                        .is_some_and(|at| at.elapsed() < Duration::from_secs(2));
                    if ui
                        .button(if copied {
                            t("已复制", "Copied")
                        } else {
                            t("复制链接", "Copy link")
                        })
                        .clicked()
                    {
                        ui.ctx().copy_text(link.clone());
                        r.copied_at = Some(Instant::now());
                    }
                    end = ui.button(t("关闭配对", "Close pairing")).clicked();
                });
            });
            // The URL and QR are the same one-use invitation. Never log or save it.
            ui.add_space(4.);
            ui.add(
                egui::Label::new(egui::RichText::new(link).monospace().size(12.).color(p.dim))
                    .wrap()
                    .selectable(true),
            );
        } else if !r.approved {
            ui.heading(format!("{}  {}", t("核对码", "Check code"), r.code));
            subtle(
                ui,
                p,
                t(
                    "核对后允许此网页查看当前会议的转写、译文和回答。",
                    "Match the code to share this meeting’s transcript, translations and replies.",
                ),
            );
            ui.horizontal(|ui| {
                if ui
                    .add_enabled(
                        r.peer.is_some(),
                        egui::Button::new(t("确认配对", "Confirm")),
                    )
                    .clicked()
                {
                    r.approved = true;
                    r.previous = Value::Null;
                }
                end = ui.button(t("拒绝", "Reject")).clicked();
            });
        } else {
            ui.horizontal(|ui| {
                let status = if r.peer.is_some() {
                    t("已连接", "Connected").to_owned()
                } else {
                    format!("{} · {} s", t("等待重连", "Reconnecting"), left)
                };
                ui.label(egui::RichText::new(status).color(p.accent));
                end = ui.button(t("断开并撤销", "Revoke")).clicked();
            });
            toggle(
                ui,
                p,
                t("允许网页提问", "Allow questions"),
                &mut r.allow_ask,
            );
            toggle(
                ui,
                p,
                t("允许网页麦克风", "Allow browser microphone"),
                &mut r.allow_mic,
            );
            if !r.allow_mic && r.mic.is_some() {
                r.stop(self, "")
            }
            if !r.allow_ask {
                if let Some(id) = r.requested.take() {
                    if self.active.contains_key(&id) {
                        self.cancel(&id)
                    }
                }
            }
            let mut auto = self.double;
            toggle(
                ui,
                p,
                t("自动翻译新发言", "Translate new speech"),
                &mut auto,
            );
            if auto != self.double {
                self.double = auto;
                self.draft_double = auto;
            }
            let provider = match self.cfg.backend.as_str() {
                "cloud-realtime" | "cloud" => t("云端识别", "Cloud ASR"),
                _ => t("本地识别", "Local ASR"),
            };
            if r.mic.is_some() {
                ui.horizontal(|ui| {
                    ui.label(format!("{} · {}", provider, self.live_status()));
                    crate::paint::wave(
                        ui,
                        ui.cursor().left_center() + egui::vec2(28., 0.),
                        10,
                        (self.inputs[1].level * 7.).min(1.),
                        p.accent,
                    );
                    ui.add_space(62.);
                    if ui.button(t("停止", "Stop")).clicked() {
                        r.stop(self, "")
                    }
                });
            } else if matches!(r.problem, "gap" | "interrupted") {
                subtle(
                    ui,
                    p,
                    t(
                        "网页收音已中断，请在网页重新开始。",
                        "Audio interrupted. Restart in the browser.",
                    ),
                );
            } else {
                subtle(
                    ui,
                    p,
                    &format!(
                        "{} · {}",
                        provider,
                        t(
                            "翻译与提问使用桌面模型，可能计费。",
                            "Translation and answers may incur charges."
                        )
                    ),
                );
            }
        }
        if end {
            r.stop(self, "");
            if let Some(id) = r.requested.as_ref() {
                if self.active.contains_key(id) {
                    self.cancel(id)
                }
            }
        } else {
            self.remote = Some(r)
        }
    }
}
