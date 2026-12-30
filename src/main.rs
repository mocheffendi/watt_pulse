mod model;
mod app;

use dioxus::desktop::tao::window::Icon;
use dioxus::desktop::{Config, LogicalSize, WindowBuilder};

fn load_icon() -> Option<Icon> {
    // 64x64 RGBA raw icon generated from logo_watt_pulse2.png
    const RGBA: &[u8] = include_bytes!("../logo_watt_pulse2_64.rgba");
    Icon::from_rgba(RGBA.to_vec(), 64, 64).ok()
}

fn main() {
    let mut window = WindowBuilder::new()
        .with_title("Watt Pulse")
        .with_inner_size(LogicalSize::new(1360.0, 820.0));

    if let Some(icon) = load_icon() {
        window = window.with_window_icon(Some(icon));
    }

    let config = Config::new()
        .with_window(window)
        .with_menu(None)
        .with_disable_context_menu(true);

    dioxus::LaunchBuilder::desktop()
        .with_cfg(config)
        .launch(app::App);
}
