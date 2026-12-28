use eframe::egui::*;

pub const BG: Color32 = Color32::from_rgb(16, 17, 21);
pub const PANEL: Color32 = Color32::from_rgb(26, 27, 32);
pub const CARD: Color32 = Color32::from_rgb(37, 38, 44);
pub const LINE: Color32 = Color32::from_rgb(60, 63, 71);
pub const TEXT: Color32 = Color32::from_rgb(244, 244, 246);
pub const MUTED: Color32 = Color32::from_rgb(182, 186, 198);
pub const MINT: Color32 = Color32::from_rgb(196, 245, 91);
pub const RED: Color32 = Color32::from_rgb(255, 151, 151);
pub const SELECTED: Color32 = Color32::from_rgb(50, 59, 35);

pub fn tint(i: u8) -> Color32 {
    match i {
        1 => Color32::from_rgb(123, 212, 255),
        2 => Color32::from_rgb(189, 166, 255),
        3 => Color32::from_rgb(255, 202, 135),
        4 => Color32::from_rgb(255, 152, 187),
        _ => MINT,
    }
}

pub fn bold(size: f32) -> FontId {
    FontId::new(size, FontFamily::Name("Inter Bold".into()))
}

pub fn setup(ctx: &Context) {
    let mut fonts = FontDefinitions::default();
    for (name, data) in [
        (
            "inter",
            include_bytes!("../../../assets/Inter-Regular.ttf").as_slice(),
        ),
        (
            "inter-bold",
            include_bytes!("../../../assets/Inter-Bold.ttf").as_slice(),
        ),
        (
            "deck",
            include_bytes!("../../../assets/DejaVuSans.ttf").as_slice(),
        ),
    ] {
        fonts
            .font_data
            .insert(name.into(), FontData::from_static(data).into());
    }
    let body = fonts.families.entry(FontFamily::Proportional).or_default();
    body.insert(0, "deck".into());
    body.insert(0, "inter".into());
    let mut strong = body.clone();
    strong.insert(0, "inter-bold".into());
    fonts
        .families
        .insert(FontFamily::Name("Inter Bold".into()), strong);
    ctx.set_fonts(fonts);
    let mut v = Visuals::dark();
    v.panel_fill = PANEL;
    v.window_fill = PANEL;
    v.extreme_bg_color = BG;
    v.faint_bg_color = CARD;
    v.override_text_color = Some(TEXT);
    v.selection.bg_fill = Color32::from_rgb(62, 80, 31);
    v.selection.stroke = stroke(1.5, MINT);
    v.widgets.inactive.bg_fill = CARD;
    v.widgets.inactive.weak_bg_fill = CARD;
    v.widgets.inactive.fg_stroke = stroke(1.0, TEXT);
    v.widgets.inactive.bg_stroke = stroke(1.0, LINE);
    v.widgets.hovered.bg_fill = Color32::from_rgb(48, 50, 57);
    v.widgets.hovered.weak_bg_fill = v.widgets.hovered.bg_fill;
    v.widgets.hovered.bg_stroke = stroke(1.0, MINT);
    v.widgets.active.bg_fill = SELECTED;
    v.widgets.active.weak_bg_fill = SELECTED;
    v.widgets.active.bg_stroke = stroke(1.5, MINT);
    v.widgets.noninteractive.bg_stroke = stroke(1.0, LINE);
    v.window_stroke = stroke(1.0, LINE);
    ctx.set_visuals(v);
    ctx.style_mut(|s| {
        s.text_styles
            .insert(TextStyle::Body, FontId::proportional(15.0));
        s.text_styles.insert(TextStyle::Button, bold(14.0));
        s.text_styles
            .insert(TextStyle::Small, FontId::proportional(13.0));
        s.text_styles.insert(TextStyle::Heading, bold(23.0));
        s.spacing.item_spacing = vec2(8.0, 10.0);
        s.spacing.button_padding = vec2(12.0, 8.0);
        s.spacing.interact_size = vec2(34.0, 34.0);
        s.animation_time = 0.0;
    });
}

pub fn eyebrow(ui: &mut Ui, s: &str) {
    ui.label(RichText::new(s).font(bold(12.0)).color(MUTED));
}
pub fn muted(ui: &mut Ui, s: impl Into<String>) {
    ui.label(RichText::new(s.into()).color(MUTED));
}
pub fn primary(ui: &mut Ui, s: &str, enabled: bool) -> Response {
    ui.add_enabled(
        enabled,
        Button::new(RichText::new(s).color(BG).font(bold(14.0)))
            .fill(MINT)
            .corner_radius(7),
    )
}
pub fn button_with_icon(
    ui: &mut Ui,
    glyph: &str,
    label: &str,
    width: f32,
    primary: bool,
) -> Response {
    let response = ui.add_sized(
        [width, 38.0],
        Button::new("")
            .corner_radius(7)
            .fill(if primary { MINT } else { CARD }),
    );
    response.widget_info(|| WidgetInfo::labeled(WidgetType::Button, ui.is_enabled(), label));
    let rect = response.rect;
    let color = if primary { BG } else { TEXT };
    let galley = ui.painter().layout_no_wrap(label.into(), bold(14.0), color);
    let start = (rect.center().x - (galley.size().x + 25.0) / 2.0).max(rect.left() + 4.0);
    crate::icons::icon(
        ui,
        Rect::from_center_size(pos2(start + 8.0, rect.center().y), Vec2::splat(16.0)),
        glyph,
        color,
    );
    ui.painter().with_clip_rect(rect).galley(
        pos2(start + 25.0, rect.center().y - galley.size().y / 2.0),
        galley,
        color,
    );
    response
}
pub fn card() -> Frame {
    Frame::new()
        .fill(CARD)
        .stroke(stroke(1.0, LINE))
        .corner_radius(12)
        .inner_margin(18)
}
pub fn stroke(width: f32, color: Color32) -> Stroke {
    Stroke::new(width, color)
}
