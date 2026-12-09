use gpui_kit::component::{h_flex, v_flex};
use gpui_kit::prelude::{
    InteractiveElement, IntoElement, ParentElement, StatefulInteractiveElement, Styled,
};
use gpui_kit::{Context, div};

use crate::components::ui::card::AppCard;
use crate::theme::tokens::{AppTokens, font_size, font_weight, size, space};
use crate::types::LogEntry;

use super::HomePage;

impl HomePage {
    pub(crate) fn log_card(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let c = *cx.global::<AppTokens>();
        let log = self.fan.read(cx).log();
        AppCard::new()
            .grow()
            .child(
                div()
                    .text_size(font_size::lg())
                    .font_weight(font_weight::medium())
                    .child("Log"),
            )
            .child(
                v_flex()
                    .id("log-rows")
                    .flex_1()
                    .min_h_0()
                    .overflow_y_scroll()
                    .track_scroll(&self.log_scroll)
                    .children(log.iter().map(|entry| log_row(entry, c))),
            )
    }
}

fn log_row(entry: &LogEntry, c: AppTokens) -> impl IntoElement {
    h_flex()
        .h(size::log_row())
        .flex_shrink_0()
        .items_center()
        .gap(space::md())
        .border_b_1()
        .border_color(c.divider)
        .child(
            div()
                .w(size::log_time_column())
                .text_size(font_size::sm())
                .text_color(c.muted_foreground)
                .child(entry.time.clone()),
        )
        .child(
            div()
                .text_size(font_size::sm())
                .font_weight(if entry.source.is_smart() {
                    font_weight::semibold()
                } else {
                    font_weight::normal()
                })
                .text_color(c.foreground)
                .child(entry.source.label()),
        )
        .child(
            div()
                .flex_1()
                .min_w_0()
                .text_size(font_size::sm())
                .text_color(c.muted_foreground)
                .child(entry.message.clone()),
        )
}
