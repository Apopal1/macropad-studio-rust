#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]
mod app;
mod icons;
mod theme;
use std::path::PathBuf;
fn window_icon() -> eframe::egui::IconData {
    let mut rgba = Vec::with_capacity(64 * 64 * 4);
    for y in 0..64 {
        for x in 0..64 {
            let square = |v: usize| (6..58).contains(&v) && (v - 6) % 18 < 16;
            let pixel = if !square(x) || !square(y) {
                [25, 26, 31, 255]
            } else if y >= 42 && x < 22 {
                [255, 255, 255, 255]
            } else {
                [196, 245, 91, 255]
            };
            rgba.extend(pixel);
        }
    }
    eframe::egui::IconData {
        rgba,
        width: 64,
        height: 64,
    }
}
fn main() -> eframe::Result<()> {
    let args: Vec<String> = std::env::args().collect();
    let demo = args.iter().any(|a| a == "--demo");
    let data = args
        .iter()
        .position(|a| a == "--data-dir")
        .and_then(|i| args.get(i + 1))
        .map(PathBuf::from);
    let options = eframe::NativeOptions {
        viewport: eframe::egui::ViewportBuilder::default()
            .with_icon(window_icon())
            .with_inner_size([1280.0, 820.0])
            .with_min_inner_size([1050.0, 720.0])
            .with_title("Control Deck Studio 4"),
        renderer: eframe::Renderer::Glow,
        vsync: true,
        ..Default::default()
    };
    eframe::run_native(
        "Control Deck Studio 4",
        options,
        Box::new(move |cc| Ok(Box::new(app::Studio::new(cc, demo, data)))),
    )
}
