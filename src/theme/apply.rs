use gpui_kit::App;
use gpui_kit::component::{ActiveTheme, Theme, ThemeMode};

use crate::config;
use crate::theme::tokens::{self, AppTokens};

pub fn apply(mode: ThemeMode, cx: &mut App) {
    let colors = match mode {
        ThemeMode::Light => tokens::light(),
        ThemeMode::Dark => tokens::dark(),
    };
    cx.set_global(AppTokens::new(&colors));
    Theme::change(mode, None, cx);
    Theme::update(cx, |theme| {
        theme.radius = tokens::radius::md();
        theme.colors.background = colors.page;
        theme.colors.foreground = colors.foreground;
        theme.colors.border = colors.border;
        theme.colors.input = colors.border;
        theme.colors.ring = colors.ring;
        theme.colors.caret = colors.foreground;
        theme.colors.selection = colors.track;
        theme.colors.muted = colors.track;
        theme.colors.muted_foreground = colors.muted_foreground;
        theme.colors.primary = colors.selected;
        theme.colors.primary_foreground = colors.selected_foreground;
        theme.colors.primary_hover = colors.selected;
        theme.colors.primary_active = colors.selected;
        theme.colors.secondary = colors.track;
        theme.colors.secondary_foreground = colors.foreground;
        theme.colors.secondary_hover = colors.track_hover;
        theme.colors.secondary_active = colors.track_hover;
        theme.colors.popover = colors.surface;
        theme.colors.popover_foreground = colors.foreground;
        theme.colors.list = colors.surface;
        theme.colors.list_hover = colors.track;
        theme.colors.list_active = colors.track_hover;
        theme.colors.list_active_border = colors.border;
        theme.colors.list_even = colors.track;
        theme.colors.list_highlight_foreground = colors.foreground;
        theme.colors.title_bar = colors.surface;
        theme.colors.title_bar_border = colors.border;
        theme.colors.table = colors.surface;
        theme.colors.table_row_border = colors.border;
        theme.colors.table_head = colors.surface;
        theme.colors.table_head_foreground = colors.muted_foreground;
        theme.colors.table_even = colors.track;
        theme.colors.table_hover = colors.track;
        theme.colors.scrollbar = colors.surface;
        theme.colors.scrollbar_thumb = colors.border;
        theme.colors.scrollbar_thumb_hover = colors.ring;
    });
}

pub fn toggle(cx: &mut App) {
    let mode = if cx.theme().is_dark() {
        ThemeMode::Light
    } else {
        ThemeMode::Dark
    };
    apply(mode, cx);
    if let Err(error) = config::update_theme(mode, cx) {
        thinkpad_fan::debug_log!("theme: save config failed: {error}");
    }
}
