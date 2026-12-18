#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod app;
mod components;
mod config;
#[cfg(windows)]
mod elevate;
mod icon;
mod instance;
mod pages;
#[cfg(any(windows, target_os = "linux"))]
mod shutdown;
mod theme;
#[cfg(any(windows, target_os = "linux"))]
mod tray;

pub(crate) use thinkpad_fan::{logic, providers, types};

use gpui_kit::application;
use gpui_kit::assets::AllAssets;

use crate::config::Settings;
use crate::theme::apply::apply;

fn main() {
    thinkpad_fan::debug::init();

    #[cfg(any(windows, target_os = "linux"))]
    shutdown::init();

    #[cfg(windows)]
    elevate::ensure_elevated();

    let Some(_instance) = instance::acquire() else {
        thinkpad_fan::debug_log!("instance: another process is already running");
        return;
    };

    let application = application().with_assets(AllAssets);

    application.run(|cx| {
        gpui_kit::init(cx);
        let (settings, invalid_config) = match config::load() {
            Ok(config::LoadOutcome::Ready(settings)) => (settings, false),
            Ok(config::LoadOutcome::Invalid) => (Settings::default(), true),
            Err(error) => {
                thinkpad_fan::debug_log!("config: load failed: {error}");
                (Settings::default(), false)
            }
        };
        cx.set_global(settings);
        apply(settings.theme, cx);
        if thinkpad_fan::services::fan::is_thinkpad() {
            app::launch(cx, settings.smart, invalid_config);
        } else {
            app::open_thinkpad_warning(cx, settings.smart, invalid_config);
        }
    });
}
