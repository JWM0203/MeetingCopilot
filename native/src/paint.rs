use super::*;
pub fn fonts(ctx: &egui::Context) {
    let mut set = egui::FontDefinitions::default();
    #[cfg(windows)]
    {
        let dir = std::path::PathBuf::from(
            std::env::var_os("WINDIR").unwrap_or_else(|| "C:/Windows".into()),
        )
        .join("Fonts");
        for (name, file) in [
            ("Latin", "segoeui.ttf"),
            ("Zh", "msyh.ttc"),
            ("Bold", "seguisb.ttf"),
            ("BoldZh", "msyhbd.ttc"),
            ("Symbols", "segmdl2.ttf"),
            ("Jp", "meiryo.ttc"),
            ("Tw", "msjh.ttc"),
        ] {
            // YaHei already covers the Chinese UI. Keep JhengHei as a fallback
            // for installations without YaHei instead of copying both collections.
            if name == "Tw" && set.font_data.contains_key("Zh") {
                continue;
            }
            if let Ok(data) = std::fs::read(dir.join(file)) {
                let mut face = egui::FontData::from_owned(data);
                // The second face in these Windows collections is the UI family.
                if matches!(name, "Zh" | "BoldZh" | "Tw") {
                    face.index = 1;
                }
                set.font_data.insert(name.to_string(), face.into());
            }
        }
    }
    #[cfg(target_os = "macos")]
    for (name, file) in [
        ("Latin", "HelveticaNeue.ttc"),
        ("Zh", "STHeiti Light.ttc"),
        ("BoldZh", "STHeiti Medium.ttc"),
    ] {
        if let Ok(bytes) = std::fs::read(std::path::Path::new("/System/Library/Fonts").join(file)) {
            set.font_data
                .insert(name.to_owned(), egui::FontData::from_owned(bytes).into());
        }
    }
    let sys = set.families[&FontFamily::Proportional].clone();
    for (family, faces) in [
        (FontFamily::Proportional, vec!["Latin", "Zh", "Tw", "Jp"]),
        (
            FontFamily::Name("bold".into()),
            vec!["Bold", "BoldZh", "Zh", "Tw", "Jp"],
        ),
        (FontFamily::Name("icon".into()), vec!["Symbols"]),
    ] {
        let mut list: Vec<String> = faces
            .into_iter()
            .filter(|f| set.font_data.contains_key(*f))
            .map(|f| f.to_owned())
            .collect();
        list.extend(sys.clone());
        set.families.insert(family, list);
    }
    ctx.set_fonts(set);
    ctx.style_mut(|style| {
        style.interaction.show_tooltips_only_when_still = true;
        style.text_styles.insert(egui::TextStyle::Body, font(14.));
        style.text_styles.insert(egui::TextStyle::Button, font(13.));
        style.spacing.button_padding = vec2(9., 5.);
        style.spacing.item_spacing = vec2(7., 6.);
        style.spacing.interact_size = vec2(26., 26.);
        style.spacing.scroll = egui::style::ScrollStyle::thin();
        style.animation_time = 0.08;
    });
}
pub fn font(sz: f32) -> FontId {
    FontId::proportional(sz)
}
pub fn bold(sz: f32) -> FontId {
    FontId::new(sz, FontFamily::Name("bold".into()))
}
pub fn glyph(sz: f32) -> FontId {
    FontId::new(sz, FontFamily::Name("icon".into()))
}
pub fn r(x: f32, y: f32, w: f32, h: f32) -> Rect {
    Rect::from_min_size(pos2(x, y), vec2(w.max(0.), h.max(0.)))
}
pub fn rgb(x: u32) -> Color32 {
    Color32::from_rgb((x >> 16) as u8, (x >> 8) as u8, x as u8)
}
pub fn alpha(c: Color32, a: u8) -> Color32 {
    Color32::from_rgba_unmultiplied(c.r(), c.g(), c.b(), a)
}
#[derive(Clone, Copy)]
pub struct Palette {
    pub base: Color32,
    pub fg: Color32,
    pub text: Color32,
    pub dim: Color32,
    pub line: Color32,
    pub accent: Color32,
    pub muted: Color32,
    pub field: Color32,
    pub pill: Color32,
    pub panel: Color32,
    pub inverse: Color32,
}
impl Palette {
    pub fn new(light: bool) -> Self {
        let col = |a, b| rgb(if light { b } else { a });
        Self {
            base: col(0x14171b, 0xffffff),
            fg: col(0xffffff, 0x0f191f),
            text: col(0xf0f3f5, 0x16292d),
            dim: col(0xbcc7ce, 0x445456),
            line: alpha(col(0xffffff, 0x102627), if light { 45 } else { 6 }),
            accent: col(0xa9fbd2, 0x096747),
            muted: alpha(col(0x0d2828, 0xeffff7), 88),
            field: col(0x24292d, 0xf7f9f8),
            pill: alpha(col(0xffffff, 0x152321), if light { 18 } else { 4 }),
            panel: col(0x191b1e, 0xffffff),
            inverse: col(0x123728, 0xffffff),
        }
    }
}
pub fn section(ui: &mut Ui, id: &str, rect: Rect) -> Ui {
    let mut child = ui.new_child(
        egui::UiBuilder::new()
            .id_salt(id)
            .max_rect(rect)
            .layout(egui::Layout::top_down(egui::Align::Min)),
    );
    child.set_clip_rect(rect.intersect(ui.clip_rect()));
    child
}
pub fn text(ui: &Ui, rect: Rect, t: &str, f: FontId, c: Color32) {
    ui.painter()
        .with_clip_rect(rect.intersect(ui.clip_rect()))
        .text(rect.left_center(), Align2::LEFT_CENTER, t, f, c);
}
#[cfg(target_os = "macos")]
fn apple_symbol(ui: &Ui, rect: Rect, t: &str, size: f32, c: Color32) -> bool {
    let name = match t {
        "\u{e70d}" => "chevron.down",
        "\u{e710}" => "plus",
        "\u{e711}" => "xmark",
        "\u{e712}" => "ellipsis",
        "\u{e713}" => "gearshape",
        "\u{e720}" => "mic",
        "\u{e722}" => "camera.viewfinder",
        "\u{e72c}" => "arrow.clockwise",
        "\u{e74a}" => "arrow.up",
        "\u{e768}" => "play.fill",
        "\u{e769}" => "pause.fill",
        "\u{e81c}" => "clock.arrow.circlepath",
        "\u{e8c1}" => "character.bubble",
        "\u{e8c8}" => "doc.on.doc",
        "\u{ec54}" => "speaker.wave.2",
        "\u{e7f4}" => "video",
        "\u{eb9f}" => "photo",
        "\u{e8a5}" => "doc.text",
        "\u{e890}" => "eye.slash",
        _ => return false,
    };
    unsafe extern "C" {
        fn mc_icon(name: *const std::ffi::c_char, pixels: *mut u8) -> bool;
    }
    let id = egui::Id::new(("apple-symbol", name));
    let cached = ui.ctx().data_mut(|d| d.get_temp::<egui::TextureHandle>(id));
    let tex = if let Some(tex) = cached {
        tex
    } else {
        let text = std::ffi::CString::new(name).unwrap();
        let mut rgba = vec![255; 64 * 64 * 4];
        if !unsafe { mc_icon(text.as_ptr(), rgba.as_mut_ptr()) } {
            return false;
        }
        let tex = ui.ctx().load_texture(
            name,
            egui::ColorImage::from_rgba_unmultiplied([64, 64], &rgba),
            egui::TextureOptions::LINEAR,
        );
        ui.ctx().data_mut(|d| d.insert_temp(id, tex.clone()));
        tex
    };
    let side = (size * 1.12).min(rect.height()).min(rect.width());
    ui.painter().image(
        tex.id(),
        Rect::from_center_size(rect.center(), vec2(side, side)),
        Rect::from_min_max(pos2(0., 0.), pos2(1., 1.)),
        c,
    );
    true
}
pub fn centre(ui: &Ui, rect: Rect, t: &str, f: FontId, c: Color32) {
    #[cfg(target_os = "macos")]
    if apple_symbol(ui, rect, t, f.size, c) {
        return;
    }
    ui.painter()
        .with_clip_rect(rect.intersect(ui.clip_rect()))
        .text(rect.center(), Align2::CENTER_CENTER, t, f, c);
}
#[allow(clippy::too_many_arguments)]
pub fn button(
    ui: &mut Ui,
    id: &str,
    rect: Rect,
    t: &str,
    f: FontId,
    c: Color32,
    p: Palette,
    on: bool,
) -> bool {
    let res = ui
        .interact(rect, ui.id().with(id), Sense::click())
        .on_hover_cursor(egui::CursorIcon::PointingHand);
    if on || res.hovered() || res.has_focus() {
        ui.painter().rect_filled(
            rect,
            6,
            if on {
                alpha(p.accent, if p.panel.r() < 100 { 6 } else { 25 })
            } else {
                p.pill
            },
        );
    }
    centre(ui, rect, t, f, if on { p.accent } else { c });
    res.clicked()
}
pub fn icon(ui: &mut Ui, id: &str, rect: Rect, t: &str, p: Palette, on: bool) -> bool {
    button(ui, id, rect, t, glyph(16.), p.text, p, on)
}
pub fn line(ui: &Ui, x: f32, y: f32, x1: f32, y1: f32, c: Color32) {
    ui.painter()
        .line_segment([pos2(x, y), pos2(x1, y1)], Stroke::new(1., c));
}
/// The prototype uses a 24-unit SVG viewBox rendered at 18 points.
pub fn focus_icon(ui: &Ui, center: Pos2, panel: bool, color: Color32) {
    let scale = 18. / 24.;
    let pen = Stroke::new(1.65 * scale, color);
    let at = |x: f32, y: f32| center + vec2(x - 12., y - 12.) * scale;
    if panel {
        ui.painter().rect_stroke(
            Rect::from_min_max(at(3., 4.), at(21., 20.)),
            2,
            pen,
            egui::StrokeKind::Middle,
        );
        ui.painter().line_segment([at(9., 4.), at(9., 20.)], pen);
    } else {
        for x in [-1., 1.] {
            for y in [-1., 1.] {
                let corner = center + vec2(8. * x, 8. * y) * scale;
                ui.painter()
                    .line_segment([corner, corner - vec2(5. * x * scale, 0.)], pen);
                ui.painter()
                    .line_segment([corner, corner - vec2(0., 5. * y * scale)], pen);
            }
        }
    }
}

pub fn wave(ui: &Ui, at: Pos2, count: usize, v: f32, c: Color32) {
    for i in 0..count {
        let h = if count == 5 {
            [3., 8., 11., 6., 3.][i]
        } else {
            1. + v * [
                2., 5., 3., 7., 3., 9., 6., 3., 5., 8., 5., 7., 4., 2., 5., 1.,
            ][i % 16]
        };
        let x = at.x + i as f32 * if count == 5 { 4.3 } else { 3.8 };
        ui.painter().line_segment(
            [pos2(x, at.y - h), pos2(x, at.y + h)],
            Stroke::new(if count == 5 { 2.4 } else { 1.9 }, c),
        );
    }
}
pub fn paragraph(ui: &mut Ui, t: &str, f: FontId, c: Color32, spacing: f32) -> egui::Response {
    let mut job = egui::text::LayoutJob::default();
    let height = f.size * spacing;
    job.append(
        t,
        0.,
        egui::TextFormat {
            font_id: f,
            color: c,
            line_height: Some(height),
            ..Default::default()
        },
    );
    ui.add(egui::Label::new(job).wrap().selectable(true))
}
pub fn mmss(ms: u64) -> String {
    let n = ms / 1000;
    format!("{:02}:{:02}", n / 60, n % 60)
}
pub fn short(t: &str, n: usize) -> String {
    let mut out = t.chars().take(n).collect::<String>();
    if t.len() > out.len() {
        out.push('…')
    }
    out
}
