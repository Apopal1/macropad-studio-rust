//! Tint a bundled Lucide atlas. One texture per egui context, no runtime filesystem access.
use eframe::egui::{Color32, ColorImage, Id, Rect, TextureHandle, TextureOptions, Ui, pos2};

const NAMES: &[&str] = &[
    "copy",
    "clipboard",
    "calculator",
    "headphone-off",
    "play",
    "volume-x",
    "mic-off",
    "volume-1",
    "volume-2",
    "keyboard",
    "type",
    "app-window",
    "link",
    "skip-forward",
    "skip-back",
    "timer",
    "house",
    "layers",
    "repeat",
    "plus",
    "check",
    "search",
    "grip-vertical",
    "chevron-down",
    "chevron-right",
    "monitor",
    "audio-lines",
    "circle-check",
    "table",
    "layout-grid",
    "trash-2",
    "arrow-up",
    "arrow-down",
    "save",
    "activity",
    "settings",
    "pause",
    "x",
    "usb",
    "messages-square",
    "pencil",
    "arrow-up-right",
    "list-filter",
    "chevron-up",
    "list",
    "music",
    "radio",
    "file-image",
    "palette",
    "undo-2",
];

pub fn icon(ui: &Ui, rect: Rect, name: &str, color: Color32) {
    if !ui.is_rect_visible(rect) {
        return;
    }
    let Some(index) = NAMES.iter().position(|key| *key == name) else {
        debug_assert!(false, "Unknown icon {name}");
        return;
    };
    let ctx = ui.ctx();
    let id = Id::new("studio-lucide");
    // Load outside data() so that allocating a texture cannot re-enter the context lock.
    let cached = ctx.data(|map| map.get_temp::<TextureHandle>(id));
    let texture = cached.unwrap_or_else(|| {
        let atlas = image::load_from_memory(include_bytes!("../../../assets/lucide.png"))
            .expect("bundled atlas")
            .into_rgba8();
        let image = ColorImage::from_rgba_unmultiplied(
            [atlas.width() as usize, atlas.height() as usize],
            atlas.as_raw(),
        );
        let texture = ctx.load_texture("lucide", image, TextureOptions::LINEAR);
        ctx.data_mut(|map| map.insert_temp(id, texture.clone()));
        texture
    });
    let x = (index % 10) as f32;
    let y = (index / 10) as f32;
    let uv = Rect::from_min_max(pos2(x / 10., y / 5.), pos2((x + 1.) / 10., (y + 1.) / 5.));
    ui.painter().image(texture.id(), rect, uv, color);
}
