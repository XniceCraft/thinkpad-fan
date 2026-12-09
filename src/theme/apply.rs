use gpui_kit::App;
use gpui_kit::component::{Theme, ThemeMode};

use crate::theme::tokens::{self, AppTokens};

pub fn apply(cx: &mut App) {
    let colors = tokens::light();
    Theme::change(ThemeMode::Light, None, cx);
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
        theme.colors.scrollbar_thumb = colors.bar_muted;
        theme.colors.scrollbar_thumb_hover = colors.ring;
    });
    cx.set_global(AppTokens::new(&colors));
}
