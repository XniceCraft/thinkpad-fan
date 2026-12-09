use gpui_kit::component::{h_flex, v_flex};
use gpui_kit::prelude::{IntoElement, ParentElement, Styled};
use gpui_kit::{Context, SharedString, div};

use crate::components::ui::card::AppCard;
use crate::theme::tokens::{AppTokens, font_size, font_weight, radius, size, space};
use crate::types::{Celsius, FanLevel, Mode, Rpm};

use super::HomePage;

impl HomePage {
    pub(crate) fn cpu_temp_card(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let c = *cx.global::<AppTokens>();
        let fan = self.fan.read(cx);
        let level = fan.current_level();
        let mode = fan.mode();
        let temperature = fan.hottest().map_or(0, Celsius::value);
        let max = fan.session_max().value();
        let rpm = fan.snapshot().fan;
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
                            .child(temp_value(temperature, c))
                            .child(max_value(max, c)),
                    ),
            )
            .child(
                h_flex()
                    .border_t_1()
                    .border_color(c.divider)
                    .child(fan_speed_column(rpm, c))
                    .child(divider(c))
                    .child(fan_level_column(level, mode, c)),
            )
    }

    pub(crate) fn cpu_temp_card_compact(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let c = *cx.global::<AppTokens>();
        let fan = self.fan.read(cx);
        let level = fan.current_level();
        let temperature = fan.hottest().map_or(0, Celsius::value);
        let rpm = fan.snapshot().fan;
        AppCard::new()
            .padding(space::none())
            .gap(space::none())
            .child(
                v_flex()
                    .p(space::xl())
                    .gap(space::lg())
                    .child(section_label("CPU temperature", c))
                    .child(temp_value(temperature, c)),
            )
            .child(
                h_flex()
                    .border_t_1()
                    .border_color(c.divider)
                    .child(compact_fan_column("Fan", Some(rpm), c))
                    .child(divider(c))
                    .child(compact_level_column(level, fan.mode(), c)),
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

fn temp_value(temperature: i16, c: AppTokens) -> impl IntoElement {
    h_flex()
        .items_end()
        .gap(space::xs())
        .child(
            div()
                .text_size(font_size::display())
                .font_weight(font_weight::bold())
                .text_color(c.accent)
                .child(temperature.to_string()),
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

fn max_value(max: i16, c: AppTokens) -> impl IntoElement {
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
                        .child(max.to_string()),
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

fn fan_speed_column(rpm: Rpm, c: AppTokens) -> impl IntoElement {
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
        .child(fan_speed_row("Fan", Some(rpm), c))
}

fn fan_speed_row(name: &'static str, rpm: Option<Rpm>, c: AppTokens) -> impl IntoElement {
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
                        .child(rpm_text(rpm)),
                )
                .child(
                    div()
                        .text_size(font_size::xs())
                        .text_color(c.muted_foreground)
                        .child("RPM"),
                ),
        )
}

fn fan_level_column(level: FanLevel, mode: Mode, c: AppTokens) -> impl IntoElement {
    let column = v_flex()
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
        );
    if matches!(mode, Mode::Bios) {
        return column.child(
            div()
                .text_size(font_size::xxl())
                .font_weight(font_weight::semibold())
                .text_color(c.foreground)
                .child("BIOS"),
        );
    }
    let label: SharedString = match mode {
        Mode::Manual => "Manual".into(),
        Mode::Smart => level.hex(),
        Mode::Max => "Max".into(),
        Mode::Bios => "BIOS".into(),
    };
    column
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

fn compact_fan_column(name: &'static str, rpm: Option<Rpm>, c: AppTokens) -> impl IntoElement {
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
                        .child(rpm_text(rpm)),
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

fn compact_level_column(level: FanLevel, mode: Mode, c: AppTokens) -> impl IntoElement {
    let header: SharedString = match mode {
        Mode::Max => "Max".into(),
        Mode::Bios => "BIOS".into(),
        Mode::Manual | Mode::Smart => format!("Level {}", level.hex()).into(),
    };
    let column = v_flex()
        .flex_1()
        .pl(space::xxl())
        .pr(space::xxl())
        .py(space::lg())
        .gap(space::md())
        .child(
            div()
                .text_size(font_size::md())
                .text_color(c.muted_foreground)
                .child(header),
        );
    if matches!(mode, Mode::Bios) {
        return column;
    }
    column.child(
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

fn rpm_text(rpm: Option<Rpm>) -> SharedString {
    match rpm {
        Some(rpm) => rpm.value().to_string().into(),
        None => "—".into(),
    }
}

fn level_bars(level: FanLevel, c: AppTokens) -> impl IntoElement {
    h_flex()
        .gap(space::xs())
        .children((0..FanLevel::COUNT).map(move |value| {
            let filled = value <= level.value();
            div()
                .w(size::level_bar_width())
                .h(size::level_bar_height())
                .rounded(radius::full())
                .bg(if filled { c.bar } else { c.bar_muted })
        }))
}
