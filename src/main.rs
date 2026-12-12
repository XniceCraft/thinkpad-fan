#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod app;
mod components;
mod config;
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

use crate::config::Settings;
use crate::providers::fan::FanProvider;
use crate::theme::apply::apply;

fn main() {
    thinkpad_fan::debug::init();

    #[cfg(any(windows, target_os = "linux"))]
    shutdown::init();

    #[cfg(windows)]
    elevate::ensure_elevated();

    let application = application().with_assets(AllAssets);

    application.run(|cx| {
        gpui_kit::init(cx);
        let available = FanProvider::init(cx);
        #[cfg(windows)]
        if !available {
            elevate::show_pawnio_warning();
        }
        let settings = config::load().unwrap_or_else(|error| {
            thinkpad_fan::debug_log!("config: load failed: {error}");
            Settings::default()
        });
        cx.set_global(settings);
        apply(settings.theme, cx);

        #[cfg(any(windows, target_os = "linux"))]
        if !tray::init(cx) {
            app::open(cx);
        }

        #[cfg(not(any(windows, target_os = "linux")))]
        app::open(cx);
    });
}
