#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod dex;
mod pdf;
#[cfg(feature = "desktop")]
mod pipeline;
mod platform;
mod render;
mod scrape;
mod sort;
mod text;
mod ui;

#[cfg(feature = "desktop")]
fn main() {
    use dioxus::desktop::{Config, LogicalSize, WindowBuilder};

    let initial_url = std::env::args().nth(1);
    let window = WindowBuilder::new()
        .with_title("Pokémon Inserts")
        .with_inner_size(LogicalSize::new(1360.0, 860.0))
        .with_min_inner_size(LogicalSize::new(900.0, 640.0))
        .with_always_on_top(false);
    let cfg = Config::new().with_window(window);

    dioxus::LaunchBuilder::desktop()
        .with_cfg(cfg)
        .with_context(ui::InitialArgs { initial_url })
        .launch(ui::app);
}

#[cfg(all(feature = "web", not(feature = "desktop")))]
fn main() {
    dioxus::LaunchBuilder::web().launch(ui::app);
}
