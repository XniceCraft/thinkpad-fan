use std::cell::RefCell;
use std::time::{Duration, Instant};

use gpui_kit::{App, QuitMode};
use thinkpad_fan::debug_log;
use tray_icon::menu::{Menu, MenuEvent, MenuItem, PredefinedMenuItem};
use tray_icon::{Icon, MouseButton, MouseButtonState, TrayIcon, TrayIconBuilder, TrayIconEvent};

use crate::app;
use crate::providers::fan::FanProvider;
use crate::types::fan::{Celsius, Mode};

const EVENT_POLL: Duration = Duration::from_millis(100);
const ICON_REFRESH: Duration = Duration::from_secs(1);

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
        .with_tooltip("Thinkpad Fan")
        .with_icon(icon_for(None, tray_icon_size())?)
        .with_menu(Box::new(menu))
        .with_menu_on_left_click(false)
        .build()?;

    TRAY.with(|slot| *slot.borrow_mut() = Some(tray));
    spawn_events(cx);
    Ok(())
}

#[cfg(windows)]
#[allow(unsafe_code)]
fn tray_icon_size() -> u16 {
    use windows_sys::Win32::UI::WindowsAndMessaging::{GetSystemMetrics, SM_CXSMICON};

    // SAFETY: SM_CXSMICON is a valid metric with no preconditions.
    let size = unsafe { GetSystemMetrics(SM_CXSMICON) };
    u16::try_from(size).unwrap_or(32).clamp(16, 64)
}

#[cfg(not(windows))]
fn tray_icon_size() -> u16 {
    32
}

fn icon_for(temp: Option<Celsius>, size: u16) -> Result<Icon, tray_icon::BadIcon> {
    let (background, foreground) = match temp {
        Some(temp) => colors(temp.value()),
        None => ([107, 114, 128], [255, 255, 255]),
    };
    let text: Vec<[u8; 5]> =
        temp.map_or_default(|temp| temp.value().to_string().chars().filter_map(glyph).collect());
    let (scale, text_width, text_height) = text_geometry(text.len(), size);
    let origin_x = (i32::from(size) - text_width) / 2;
    let origin_y = (i32::from(size) - text_height) / 2;
    let center = f32::from(size) / 2.0 - 0.5;
    let mut rgba = Vec::with_capacity(usize::from(size) * usize::from(size) * 4);
    for y in 0..size {
        for x in 0..size {
            let dx = f32::from(x) - center;
            let dy = f32::from(y) - center;
            let distance = (dx * dx + dy * dy).sqrt();
            let blade = temp.is_none()
                && distance > f32::from(size) / 6.0
                && (2.0 * dy.atan2(dx)).sin().abs() > 0.72;
            let rgb = if text_pixel(
                &text,
                i32::from(x) - origin_x,
                i32::from(y) - origin_y,
                scale,
            ) {
                foreground
            } else if blade {
                [255, 255, 255]
            } else {
                background
            };
            let pixel = if inside_rounded(x, y, size) {
                [rgb[0], rgb[1], rgb[2], 255]
            } else {
                [0, 0, 0, 0]
            };
            rgba.extend_from_slice(&pixel);
        }
    }
    Icon::from_rgba(rgba, u32::from(size), u32::from(size))
}

fn colors(value: i16) -> ([u8; 3], [u8; 3]) {
    match value {
        ..=59 => ([74, 222, 128], [24, 24, 27]),
        60..=69 => ([163, 230, 53], [24, 24, 27]),
        70..=79 => ([250, 204, 21], [24, 24, 27]),
        80..=89 => ([251, 146, 60], [24, 24, 27]),
        _ => ([248, 113, 113], [24, 24, 27]),
    }
}

fn glyph(ch: char) -> Option<[u8; 5]> {
    Some(match ch {
        '0' => [0b111, 0b101, 0b101, 0b101, 0b111],
        '1' => [0b010, 0b110, 0b010, 0b010, 0b111],
        '2' => [0b111, 0b001, 0b111, 0b100, 0b111],
        '3' => [0b111, 0b001, 0b111, 0b001, 0b111],
        '4' => [0b101, 0b101, 0b111, 0b001, 0b001],
        '5' => [0b111, 0b100, 0b111, 0b001, 0b111],
        '6' => [0b111, 0b100, 0b111, 0b101, 0b111],
        '7' => [0b111, 0b001, 0b001, 0b010, 0b010],
        '8' => [0b111, 0b101, 0b111, 0b101, 0b111],
        '9' => [0b111, 0b101, 0b111, 0b001, 0b111],
        '-' => [0, 0, 0b111, 0, 0],
        _ => return None,
    })
}

fn text_geometry(count: usize, size: u16) -> (i32, i32, i32) {
    let count = i32::try_from(count).unwrap_or(0);
    let mut scale = i32::from(size / 8).max(1);
    let width = |scale: i32| {
        if count == 0 {
            0
        } else {
            count * 4 * scale - scale
        }
    };
    while width(scale) > i32::from(size) - 2 && scale > 1 {
        scale -= 1;
    }
    (scale, width(scale), 5 * scale)
}

fn text_pixel(text: &[[u8; 5]], x: i32, y: i32, scale: i32) -> bool {
    let stride = 4 * scale;
    if x < 0 || y < 0 || y >= 5 * scale || x % stride >= 3 * scale {
        return false;
    }
    let Some(glyph) = text.get(usize::try_from(x / stride).unwrap_or(usize::MAX)) else {
        return false;
    };
    let Some(bits) = glyph.get(usize::try_from(y / scale).unwrap_or(usize::MAX)) else {
        return false;
    };
    bits & (1 << (2 - (x % stride) / scale)) != 0
}

fn inside_rounded(x: u16, y: u16, size: u16) -> bool {
    let size = f32::from(size);
    let corner = size / 8.0;
    let px = f32::from(x) + 0.5;
    let py = f32::from(y) + 0.5;
    let dx = px - px.clamp(corner, size - corner);
    let dy = py - py.clamp(corner, size - corner);
    dx * dx + dy * dy <= corner * corner
}

fn refresh_icon(temp: Option<Celsius>, size: u16) {
    let icon = match icon_for(temp, size) {
        Ok(icon) => icon,
        Err(error) => {
            debug_log!("tray: icon failed: {error}");
            return;
        }
    };
    TRAY.with(|slot| {
        if let Some(tray) = slot.borrow().as_ref()
            && let Err(error) = tray.set_icon(Some(icon))
        {
            debug_log!("tray: set icon failed: {error}");
        }
    });
}

fn spawn_events(cx: &mut App) {
    let menu_events = MenuEvent::receiver();
    let tray_events = TrayIconEvent::receiver();
    cx.spawn(async move |cx| {
        let mut last_check: Option<Instant> = None;
        let mut last_state: Option<(Option<i16>, u16)> = None;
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
            if last_check.is_none_or(|checked| checked.elapsed() >= ICON_REFRESH) {
                last_check = Some(Instant::now());
                let hottest = cx.update(|app| FanProvider::global(app).read(app).hottest());
                let value = hottest.map(Celsius::value);
                let size = tray_icon_size();
                let state = (value, size);
                if last_state != Some(state) {
                    last_state = Some(state);
                    refresh_icon(hottest, size);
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
        for size in [16_u16, 20, 24, 32] {
            assert!(icon_for(None, size).is_ok());
            assert!(icon_for(Some(Celsius::new(72)), size).is_ok());
            assert!(icon_for(Some(Celsius::new(100)), size).is_ok());
        }
    }

    #[test]
    fn color_bands_change_with_temperature() {
        assert_eq!(colors(40).0, [74, 222, 128]);
        assert_eq!(colors(59).0, [74, 222, 128]);
        assert_eq!(colors(60).0, [163, 230, 53]);
        assert_eq!(colors(69).0, [163, 230, 53]);
        assert_eq!(colors(70).0, [250, 204, 21]);
        assert_eq!(colors(79).0, [250, 204, 21]);
        assert_eq!(colors(80).0, [251, 146, 60]);
        assert_eq!(colors(89).0, [251, 146, 60]);
        assert_eq!(colors(90).0, [248, 113, 113]);
        assert_eq!(colors(65).1, [24, 24, 27]);
        assert_eq!(colors(70).1, [24, 24, 27]);
        assert_eq!(colors(40).1, [24, 24, 27]);
        assert_eq!(colors(85).1, [24, 24, 27]);
        assert_eq!(colors(95).1, [24, 24, 27]);
    }

    #[test]
    fn glyphs_cover_digits_and_minus() {
        for ch in "0123456789-".chars() {
            assert!(glyph(ch).is_some());
        }
        assert!(glyph('x').is_none());
    }

    #[test]
    fn marks_scaled_glyph_pixels() {
        if let Some(eight) = glyph('8') {
            let text = [eight];
            assert!(text_pixel(&text, 0, 0, 2));
            assert!(text_pixel(&text, 5, 0, 2));
            assert!(!text_pixel(&text, 6, 0, 2));
            assert!(!text_pixel(&text, 2, 2, 2));
            assert!(!text_pixel(&text, -1, 0, 2));
            assert!(text_pixel(&text, 8, 14, 3));
            assert!(!text_pixel(&text, 9, 0, 3));
        }
    }

    #[test]
    fn glyph_geometry_fills_icon() {
        assert_eq!(text_geometry(0, 32), (4, 0, 20));
        assert_eq!(text_geometry(1, 32), (4, 12, 20));
        assert_eq!(text_geometry(2, 32), (4, 28, 20));
        assert_eq!(text_geometry(3, 32), (2, 22, 10));
        assert_eq!(text_geometry(2, 16), (2, 14, 10));
        assert_eq!(text_geometry(2, 20), (2, 14, 10));
        assert_eq!(text_geometry(2, 24), (3, 21, 15));
        assert_eq!(text_geometry(3, 16), (1, 11, 5));
        assert_eq!(text_geometry(3, 24), (2, 22, 10));
    }

    #[test]
    fn rounded_mask_keeps_edges_and_cuts_corners() {
        assert!(inside_rounded(0, 16, 32));
        assert!(inside_rounded(16, 0, 32));
        assert!(inside_rounded(31, 16, 32));
        assert!(inside_rounded(2, 2, 32));
        assert!(inside_rounded(0, 8, 16));
        assert!(!inside_rounded(0, 0, 32));
        assert!(!inside_rounded(31, 31, 32));
        assert!(!inside_rounded(0, 1, 32));
        assert!(!inside_rounded(0, 0, 16));
    }
}
