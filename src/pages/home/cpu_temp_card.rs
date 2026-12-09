use gpui_kit::component::{h_flex, v_flex};
use gpui_kit::prelude::{IntoElement, ParentElement, Styled};
use gpui_kit::{Context, SharedString, div};

use crate::components::ui::card::AppCard;
use crate::theme::tokens::{AppTokens, font_size, font_weight, radius, size, space};
use crate::types::{FanLevel, Mode};

use super::HomePage;

impl HomePage {
    pub(crate) fn cpu_temp_card(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let c = *cx.global::<AppTokens>();
        let level = self.fan_level();
        let label: SharedString = match self.mode {
            Mode::Manual => "Manual".into(),
            Mode::Bios => "BIOS".into(),
            Mode::Smart | Mode::Max => level.hex(),
        };
        AppCard::new()
            .padding(space::none())
            .gap(space::none())
            .child(
                v_flex()
                    .p(space::xxl())
                    .gap(space::lg())
                    .child(section_label("CPU temperature", c))
                    .child(
                        h_flex()
                            .items_end()
                            .justify_between()
                            .child(temp_value(c))
                            .child(max_value(c)),
                    ),
            )
            .child(
                h_flex()
                    .border_t_1()
                    .border_color(c.divider)
                    .child(fan_speed_column(c))
                    .child(divider(c))
                    .child(fan_level_column(level, label, c)),
            )
    }

    pub(crate) fn cpu_temp_card_compact(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let c = *cx.global::<AppTokens>();
        let level = self.fan_level();
        AppCard::new()
            .padding(space::none())
            .gap(space::none())
            .child(
                v_flex()
                    .p(space::xl())
                    .gap(space::lg())
                    .child(section_label("CPU temperature", c))
                    .child(temp_value(c)),
            )
            .child(
                h_flex()
                    .border_t_1()
                    .border_color(c.divider)
                    .child(compact_fan_column("Fan 1", 4868, c))
                    .child(divider(c))
                    .child(compact_fan_column("Fan 2", 4352, c))
                    .child(divider(c))
                    .child(compact_level_column(level, c)),
            )
    }
}

fn section_label(text: &'static str, c: AppTokens) -> impl IntoElement {
    div()
        .text_size(font_size::lg())
        .font_weight(font_weight::medium())
        .text_color(c.muted_foreground)
        .child(text)
}

fn temp_value(c: AppTokens) -> impl IntoElement {
    h_flex()
        .items_end()
        .gap(space::xs())
        .child(
            div()
                .text_size(font_size::display())
                .font_weight(font_weight::bold())
                .text_color(c.accent)
                .child("70"),
        )
        .child(
            div()
                .pb(space::md())
                .text_size(font_size::xl())
                .font_weight(font_weight::medium())
                .text_color(c.accent)
                .child("°C"),
        )
}

fn max_value(c: AppTokens) -> impl IntoElement {
    v_flex()
        .items_end()
        .gap(space::xxs())
        .child(
            div()
                .text_size(font_size::sm())
                .font_weight(font_weight::medium())
                .text_color(c.muted_foreground)
                .child("MAX"),
        )
        .child(
            h_flex()
                .items_end()
                .gap(space::xs())
                .child(
                    div()
                        .text_size(font_size::xxl())
                        .font_weight(font_weight::semibold())
                        .text_color(c.foreground)
                        .child("84"),
                )
                .child(
                    div()
                        .pb(space::xxs())
                        .text_size(font_size::md())
                        .font_weight(font_weight::medium())
                        .text_color(c.muted_foreground)
                        .child("°C"),
                ),
        )
}

fn divider(c: AppTokens) -> impl IntoElement {
    div().w(size::hairline()).bg(c.divider)
}

fn fan_speed_column(c: AppTokens) -> impl IntoElement {
    v_flex()
        .flex_1()
        .pl(space::xxl())
        .pr(space::xxl())
        .py(space::lg())
        .gap(space::md())
        .child(
            div()
                .text_size(font_size::md())
                .text_color(c.muted_foreground)
                .child("Fan speed"),
        )
        .child(fan_speed_row("Fan 1", 4868, c))
        .child(fan_speed_row("Fan 2", 4352, c))
}

fn fan_speed_row(name: &'static str, rpm: u32, c: AppTokens) -> impl IntoElement {
    h_flex()
        .items_end()
        .justify_between()
        .child(
            div()
                .text_size(font_size::md())
                .text_color(c.muted_foreground)
                .child(name),
        )
        .child(
            h_flex()
                .items_end()
                .gap(space::xs())
                .child(
                    div()
                        .text_size(font_size::lg())
                        .font_weight(font_weight::semibold())
                        .text_color(c.foreground)
                        .child(rpm.to_string()),
                )
                .child(
                    div()
                        .text_size(font_size::xs())
                        .text_color(c.muted_foreground)
                        .child("RPM"),
                ),
        )
}

fn fan_level_column(level: FanLevel, label: SharedString, c: AppTokens) -> impl IntoElement {
    v_flex()
        .w(size::fan_level_column())
        .flex_shrink_0()
        .pl(space::xxl())
        .pr(space::xxl())
        .py(space::lg())
        .gap(space::lg())
        .child(
            div()
                .text_size(font_size::md())
                .text_color(c.muted_foreground)
                .child("Fan level"),
        )
        .child(
            h_flex()
                .items_end()
                .gap(space::sm())
                .child(
                    div()
                        .text_size(font_size::xxl())
                        .font_weight(font_weight::semibold())
                        .text_color(c.foreground)
                        .child(level.value().to_string()),
                )
                .child(
                    div()
                        .pb(space::xs())
                        .text_size(font_size::sm())
                        .text_color(c.muted_foreground)
                        .child(label),
                ),
        )
        .child(level_bars(level, c))
}

fn compact_fan_column(name: &'static str, rpm: u32, c: AppTokens) -> impl IntoElement {
    v_flex()
        .flex_1()
        .pl(space::xxl())
        .pr(space::xxl())
        .py(space::lg())
        .gap(space::md())
        .child(
            div()
                .text_size(font_size::md())
                .text_color(c.muted_foreground)
                .child(name),
        )
        .child(
            h_flex()
                .items_end()
                .gap(space::xs())
                .child(
                    div()
                        .text_size(font_size::xl())
                        .font_weight(font_weight::semibold())
                        .text_color(c.foreground)
                        .child(rpm.to_string()),
                )
                .child(
                    div()
                        .pb(space::xxs())
                        .text_size(font_size::xs())
                        .text_color(c.muted_foreground)
                        .child("RPM"),
                ),
        )
}

fn compact_level_column(level: FanLevel, c: AppTokens) -> impl IntoElement {
    v_flex()
        .flex_1()
        .pl(space::xxl())
        .pr(space::xxl())
        .py(space::lg())
        .gap(space::md())
        .child(
            div()
                .text_size(font_size::md())
                .text_color(c.muted_foreground)
                .child(format!("Level {}", level.hex())),
        )
        .child(
            h_flex()
                .items_end()
                .gap(space::sm())
                .child(
                    div()
                        .text_size(font_size::xxl())
                        .font_weight(font_weight::semibold())
                        .text_color(c.foreground)
                        .child(level.value().to_string()),
                )
                .child(level_bars(level, c)),
        )
}

fn level_bars(level: FanLevel, c: AppTokens) -> impl IntoElement {
    h_flex()
        .gap(space::xs())
        .children((0..FanLevel::COUNT).map(move |value| {
            let filled = value < level.value();
            div()
                .w(size::level_bar_width())
                .h(size::level_bar_height())
                .rounded(radius::full())
                .bg(if filled { c.bar } else { c.bar_muted })
        }))
}
