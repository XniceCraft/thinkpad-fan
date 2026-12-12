mod app;
mod components;
#[cfg(windows)]
mod elevate;
mod pages;
#[cfg(any(windows, target_os = "linux"))]
mod shutdown;
mod theme;
#[cfg(any(windows, target_os = "linux"))]
mod tray;

pub(crate) use thinkpad_fan::{providers, types};

use gpui_kit::application;
use gpui_kit::assets::AllAssets;

use crate::providers::fan::FanProvider;
use crate::theme::apply::apply;
use crate::theme::config;

fn main() {
    thinkpad_fan::debug::init();

    #[cfg(any(windows, target_os = "linux"))]
    shutdown::init();

    #[cfg(windows)]
    elevate::ensure_elevated();

    let application = application().with_assets(AllAssets);

    application.run(|cx| {
        gpui_kit::init(cx);
        FanProvider::init(cx);
        let mode = config::load().unwrap_or_else(|error| {
            thinkpad_fan::debug_log!("theme: load config failed: {error}");
            config::DEFAULT_MODE
        });
        apply(mode, cx);

        #[cfg(any(windows, target_os = "linux"))]
        if !tray::init(cx) {
            app::open(cx);
        }

        #[cfg(not(any(windows, target_os = "linux")))]
        app::open(cx);
    });
}
