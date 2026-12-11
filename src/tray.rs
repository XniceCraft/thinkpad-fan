use std::cell::RefCell;
use std::time::Duration;

use gpui_kit::{App, QuitMode};
use thinkpad_fan::debug_log;
use tray_icon::menu::{Menu, MenuEvent, MenuItem, PredefinedMenuItem};
use tray_icon::{Icon, MouseButton, MouseButtonState, TrayIcon, TrayIconBuilder, TrayIconEvent};

use crate::app;
use crate::providers::fan::FanProvider;
use crate::types::fan::Mode;

const ICON_SIZE: u16 = 32;
const EVENT_POLL: Duration = Duration::from_millis(100);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Action {
    Open,
    Mode(Mode),
    Exit,
}

fn action_for(id: &str) -> Option<Action> {
    match id {
        "open" => Some(Action::Open),
        "bios" => Some(Action::Mode(Mode::Bios)),
        "smart" => Some(Action::Mode(Mode::Smart)),
        "max" => Some(Action::Mode(Mode::Max)),
        "manual" => Some(Action::Mode(Mode::Manual)),
        "exit" => Some(Action::Exit),
        _ => None,
    }
}

thread_local! {
    static TRAY: RefCell<Option<TrayIcon>> = const { RefCell::new(None) };
}

#[derive(Debug, thiserror::Error)]
enum TrayError {
    #[error("{0}")]
    Menu(#[from] tray_icon::menu::Error),
    #[error("{0}")]
    Icon(#[from] tray_icon::BadIcon),
    #[error("{0}")]
    Build(#[from] tray_icon::Error),
}

pub fn init(cx: &mut App) -> bool {
    match build(cx) {
        Ok(()) => {
            cx.set_quit_mode(QuitMode::Explicit);
            true
        }
        Err(error) => {
            debug_log!("tray: {error}");
            false
        }
    }
}

fn build(cx: &mut App) -> Result<(), TrayError> {
    let open = MenuItem::with_id("open", "Open", true, None);
    let bios = MenuItem::with_id("bios", "BIOS", true, None);
    let smart = MenuItem::with_id("smart", "Smart", true, None);
    let max = MenuItem::with_id("max", "Max", true, None);
    let manual = MenuItem::with_id("manual", "Manual", true, None);
    let exit = MenuItem::with_id("exit", "Exit", true, None);
    let separator = PredefinedMenuItem::separator();

    let menu = Menu::new();
    menu.append_items(&[&open, &bios, &smart, &max, &manual, &separator, &exit])?;

    let tray = TrayIconBuilder::new()
        .with_tooltip("TPFanControl")
        .with_icon(icon()?)
        .with_menu(Box::new(menu))
        .with_menu_on_left_click(false)
        .build()?;

    TRAY.with(|slot| *slot.borrow_mut() = Some(tray));
    spawn_events(cx);
    Ok(())
}

fn icon() -> Result<Icon, tray_icon::BadIcon> {
    let radius = f32::from(ICON_SIZE) / 2.0;
    let center = radius - 0.5;
    let mut rgba = Vec::with_capacity(usize::from(ICON_SIZE) * usize::from(ICON_SIZE) * 4);
    for y in 0..ICON_SIZE {
        for x in 0..ICON_SIZE {
            let dx = f32::from(x) - center;
            let dy = f32::from(y) - center;
            let distance = (dx * dx + dy * dy).sqrt();
            let pixel = if distance > radius - 1.0 {
                [0, 0, 0, 0]
            } else if distance > 5.0 && (2.0 * dy.atan2(dx)).sin().abs() > 0.72 {
                [255, 255, 255, 255]
            } else {
                [31, 111, 235, 255]
            };
            rgba.extend_from_slice(&pixel);
        }
    }
    Icon::from_rgba(rgba, u32::from(ICON_SIZE), u32::from(ICON_SIZE))
}

fn spawn_events(cx: &mut App) {
    let menu_events = MenuEvent::receiver();
    let tray_events = TrayIconEvent::receiver();
    cx.spawn(async move |cx| {
        loop {
            for event in menu_events.try_iter() {
                cx.update(|app| handle(&event.id.0, app));
            }
            for event in tray_events.try_iter() {
                if matches!(
                    event,
                    TrayIconEvent::Click {
                        button: MouseButton::Left,
                        button_state: MouseButtonState::Up,
                        ..
                    }
                ) {
                    cx.update(app::toggle);
                }
            }
            cx.background_executor().timer(EVENT_POLL).await;
        }
    })
    .detach();
}

fn handle(id: &str, cx: &mut App) {
    match action_for(id) {
        Some(Action::Open) => app::open_or_focus(cx),
        Some(Action::Mode(mode)) => set_mode(mode, cx),
        Some(Action::Exit) => exit(cx),
        None => {}
    }
}

fn set_mode(mode: Mode, cx: &mut App) {
    FanProvider::global(cx).update(cx, |fan, cx| {
        if let Err(error) = fan.set_mode(mode, cx) {
            debug_log!("tray: {} failed: {error}", mode.label());
        }
    });
}

fn exit(cx: &mut App) {
    FanProvider::global(cx).update(cx, |fan, _| fan.shutdown());
    TRAY.with(|slot| slot.borrow_mut().take());
    cx.quit();
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn maps_menu_ids_to_actions() {
        assert!(matches!(action_for("open"), Some(Action::Open)));
        assert!(matches!(action_for("bios"), Some(Action::Mode(Mode::Bios))));
        assert!(matches!(
            action_for("smart"),
            Some(Action::Mode(Mode::Smart))
        ));
        assert!(matches!(action_for("max"), Some(Action::Mode(Mode::Max))));
        assert!(matches!(
            action_for("manual"),
            Some(Action::Mode(Mode::Manual))
        ));
        assert!(matches!(action_for("exit"), Some(Action::Exit)));
        assert!(action_for("unknown").is_none());
    }

    #[test]
    fn icon_builds() {
        assert!(icon().is_ok());
    }
}
