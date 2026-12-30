//! Optional, offline author support. Embed the original published QR images.
use super::*;

const ALIPAY: &[u8] = include_bytes!("../../docs/media/author-support-qr.jpg");
const WECHAT: &[u8] = include_bytes!("../../docs/media/author-support-wechat-qr.jpg");

pub fn heart(ui: &mut Ui, rect: Rect, p: Palette, en: bool) -> bool {
    let title = if en {
        "Support the author"
    } else {
        "支持作者"
    };
    let response = ui
        .interact(rect, ui.id().with("support-author"), Sense::click())
        .on_hover_cursor(egui::CursorIcon::PointingHand)
        .on_hover_text(title);
    response.widget_info(|| {
        egui::WidgetInfo::labeled(egui::WidgetType::Button, ui.is_enabled(), title)
    });
    let hot = response.hovered() || response.has_focus();
    let rose = if p.panel.r() < 100 {
        rgb(0xff779e)
    } else {
        rgb(0xb52c59)
    };
    ui.painter()
        .rect_filled(rect.shrink(2.), 8, alpha(rose, if hot { 35 } else { 15 }));
    if response.has_focus() {
        ui.painter().rect_stroke(
            rect.shrink(2.),
            8,
            Stroke::new(1., rose),
            egui::StrokeKind::Inside,
        );
    }
    // Paint the same small heart silhouette as MatchFrame, independent of fonts.
    let center = rect.center();
    let scale = if response.is_pointer_button_down_on() {
        0.82
    } else {
        0.9
    };
    let half = [
        (0., -5.2),
        (1.6, -7.),
        (3.3, -7.8),
        (5.2, -7.8),
        (7.2, -7.2),
        (8.8, -5.8),
        (9.8, -3.8),
        (9.9, -1.8),
        (9.3, 0.3),
        (8.1, 2.1),
        (6.1, 4.1),
        (3.3, 6.4),
        (0., 8.8),
    ];
    let mut path: Vec<_> = half
        .iter()
        .map(|&(x, y)| center + vec2(x, y) * scale)
        .collect();
    path.extend(
        half[1..half.len() - 1]
            .iter()
            .rev()
            .map(|&(x, y)| center + vec2(-x, y) * scale),
    );
    let mut mesh = egui::Mesh::default();
    mesh.colored_vertex(center, rose);
    for (index, &point) in path.iter().enumerate() {
        mesh.colored_vertex(point, rose);
        mesh.add_triangle(0, index as u32 + 1, ((index + 1) % path.len()) as u32 + 1);
    }
    ui.painter().add(egui::Shape::mesh(mesh));
    response.clicked()
}

fn texture(ctx: &egui::Context, name: &'static str, jpeg: &[u8]) -> Option<egui::TextureHandle> {
    let id = egui::Id::new(("support-code", name));
    if let Some(tex) = ctx.data(|d| d.get_temp::<egui::TextureHandle>(id)) {
        return Some(tex);
    }
    let img = image::load_from_memory(jpeg).ok()?.into_rgb8();
    let tex = ctx.load_texture(
        name,
        egui::ColorImage::from_rgb([img.width() as usize, img.height() as usize], img.as_raw()),
        egui::TextureOptions::LINEAR,
    );
    ctx.data_mut(|d| d.insert_temp(id, tex.clone()));
    Some(tex)
}

fn card(
    ui: &mut Ui,
    p: Palette,
    name: &'static str,
    label: &str,
    jpeg: &[u8],
    color: Color32,
    en: bool,
) {
    // Keep the image's original aspect ratio, with an additional white quiet zone.
    let (rect, _) = ui.allocate_exact_size(vec2(218., 246.), Sense::hover());
    ui.painter().rect_filled(rect, 10, p.field);
    let white = Rect::from_center_size(rect.center_top() + vec2(0., 109.), vec2(206., 206.));
    ui.painter().rect_filled(white, 7, Color32::WHITE);
    if let Some(tex) = texture(ui.ctx(), name, jpeg) {
        let size = tex.size_vec2();
        let target = Rect::from_center_size(white.center(), size * (184. / size.x.max(size.y)));
        ui.painter()
            .image(tex.id(), target, r(0., 0., 1., 1.), Color32::WHITE);
    } else {
        centre(
            ui,
            white,
            if en {
                "QR code unavailable"
            } else {
                "二维码不可用"
            },
            font(13.),
            rgb(0x333333),
        );
    }
    centre(
        ui,
        r(rect.left(), rect.bottom() - 30., rect.width(), 27.),
        label,
        bold(14.),
        color,
    );
}

pub fn show(ctx: &egui::Context, p: Palette, en: bool) -> bool {
    let mut close = false;
    let response = egui::Modal::new(egui::Id::new("support-author-modal"))
        .frame(
            egui::Frame::new()
                .fill(p.panel)
                .inner_margin(12.)
                .corner_radius(12.)
                .stroke(Stroke::new(1., p.line)),
        )
        .backdrop_color(Color32::from_black_alpha(125))
        .show(ctx, |ui| {
            ui.set_width(448.);
            ui.horizontal(|ui| {
                ui.label(
                    RichText::new(if en {
                        "Support the author"
                    } else {
                        "支持作者"
                    })
                    .font(bold(16.)),
                );
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    close = ui.button(if en { "Close" } else { "关闭" }).clicked();
                });
            });
            ui.vertical_centered(|ui| {
                ui.label(
                    RichText::new(if en {
                        "If MeetingCopilot helps, treat its author to a milk tea!"
                    } else {
                        "开源不易，好用可以请作者喝杯奶茶！"
                    })
                    .color(p.text)
                    .size(14.),
                );
            });
            ui.horizontal(|ui| {
                let dark = p.panel.r() < 100;
                card(
                    ui,
                    p,
                    "support-alipay",
                    if en { "Alipay" } else { "支付宝" },
                    ALIPAY,
                    if dark { rgb(0x7ec1ff) } else { rgb(0x176dcc) },
                    en,
                );
                card(
                    ui,
                    p,
                    "support-wechat",
                    if en { "WeChat Pay" } else { "微信支付" },
                    WECHAT,
                    if dark { rgb(0x5ee5a6) } else { rgb(0x176a40) },
                    en,
                );
            });
        });
    close || response.should_close()
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn heart_requires_a_click() {
        let ctx = egui::Context::default();
        let point = pos2(584., 26.);
        let mut clicked = false;
        for events in [
            vec![],
            vec![egui::Event::PointerMoved(point)],
            vec![egui::Event::PointerButton {
                pos: point,
                button: egui::PointerButton::Primary,
                pressed: true,
                modifiers: egui::Modifiers::NONE,
            }],
            vec![egui::Event::PointerButton {
                pos: point,
                button: egui::PointerButton::Primary,
                pressed: false,
                modifiers: egui::Modifiers::NONE,
            }],
        ] {
            let release = events
                .iter()
                .any(|e| matches!(e, egui::Event::PointerButton { pressed: false, .. }));
            let result = ctx.run(
                egui::RawInput {
                    screen_rect: Some(r(0., 0., 640., 380.)),
                    focused: true,
                    events,
                    ..Default::default()
                },
                |ctx| {
                    egui::CentralPanel::default().show(ctx, |ui| {
                        clicked = heart(ui, r(569., 10., 30., 32.), Palette::new(false), false);
                    });
                },
            );
            assert_eq!(clicked, release);
            assert!(result.platform_output.commands.is_empty());
        }
    }

    #[test]
    fn published_qr_assets_decode_and_both_localized_cards_render() {
        for (bytes, dimensions) in [(ALIPAY, (563, 605)), (WECHAT, (413, 422))] {
            let image = image::load_from_memory(bytes).expect("published QR JPEG");
            assert_eq!((image.width(), image.height()), dimensions);
        }
        for en in [false, true] {
            let ctx = egui::Context::default();
            // Match the production startup, which registers the custom bold family.
            crate::fonts(&ctx);
            let mut rendered = false;
            let output = ctx.run(
                egui::RawInput {
                    screen_rect: Some(r(0., 0., 640., 380.)),
                    ..Default::default()
                },
                |ctx| {
                    rendered = !show(ctx, Palette::new(en), en);
                },
            );
            assert!(rendered);
            for name in ["support-alipay", "support-wechat"] {
                assert!(ctx
                    .data(|d| d
                        .get_temp::<egui::TextureHandle>(egui::Id::new(("support-code", name))))
                    .is_some());
            }
            assert!(output.platform_output.commands.is_empty());
        }
    }
}
