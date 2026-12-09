mod app;
mod components;
mod pages;
mod theme;
mod types;

use gpui_kit::assets::AllAssets;
use gpui_kit::{AppContext, TitlebarOptions, WindowBounds, WindowOptions, application};

use crate::app::AppRoot;
use crate::theme::apply::apply;
use crate::theme::tokens::size;

fn main() {
    application().with_assets(AllAssets).run(|cx| {
        gpui_kit::init(cx);
        apply(cx);
        let options = WindowOptions {
            window_bounds: Some(WindowBounds::Windowed(size::window_bounds())),
            window_min_size: Some(size::window_min_size()),
            titlebar: Some(TitlebarOptions {
                title: Some("TPFanControl".into()),
                appears_transparent: true,
                traffic_light_position: None,
            }),
            ..WindowOptions::default()
        };
        if let Err(error) = gpui_kit::open_window(options, cx, |window, cx| {
            cx.new(|cx| AppRoot::new(window, cx))
        }) {
            eprintln!("failed to open window: {error}");
        }
    });
}
