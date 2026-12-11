use gpui_kit::component::{h_flex, v_flex};
use gpui_kit::prelude::{FluentBuilder, IntoElement, ParentElement, Styled};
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
                    .child(temp_summary(temperature, max, c)),
            )
            .child(
                h_flex()
                    .border_t_1()
                    .border_color(c.divider)
                    .items_stretch()
                    .child(stat_field("Fan speed", speed_value(rpm, c), c))
                    .child(divider(c))
                    .child(stat_field("Fan level", level_value(level, mode, c), c))
                    .child(divider(c))
                    .child(stat_field("Mode", mode_value(mode, c), c)),
            )
    }
}

fn temp_summary(temperature: i16, max: i16, c: AppTokens) -> impl IntoElement {
    h_flex()
        .items_end()
        .justify_between()
        .child(temp_value(temperature, c))
        .child(max_value(max, c))
}

fn stat_field(label: &'static str, value: impl IntoElement, c: AppTokens) -> impl IntoElement {
    v_flex()
        .flex_1()
        .min_w_0()
        .p(space::xl())
        .gap(space::md())
        .child(field_label(label, c))
        .child(value)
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

fn field_label(text: &'static str, c: AppTokens) -> impl IntoElement {
    div()
        .text_size(font_size::sm())
        .text_color(c.muted_foreground)
        .child(text)
}

fn speed_value(rpm: Rpm, c: AppTokens) -> impl IntoElement {
    let idle = rpm.value() == 0;
    let value: SharedString = if idle {
        "N/A".into()
    } else {
        rpm.value().to_string().into()
    };
    h_flex()
        .items_end()
        .gap(space::xs())
        .child(
            div()
                .text_size(font_size::lg())
                .font_weight(font_weight::semibold())
                .text_color(if idle {
                    c.muted_foreground
                } else {
                    c.foreground
                })
                .child(value),
        )
        .when(!idle, |this| {
            this.child(
                div()
                    .text_size(font_size::xs())
                    .text_color(c.muted_foreground)
                    .child("RPM"),
            )
        })
}

fn level_value(level: FanLevel, mode: Mode, c: AppTokens) -> impl IntoElement {
    let bios = matches!(mode, Mode::Bios);
    let value: SharedString = if bios {
        "BIOS".into()
    } else {
        level.value().to_string().into()
    };
    v_flex()
        .gap(space::xxs())
        .child(
            div()
                .text_size(font_size::lg())
                .font_weight(font_weight::semibold())
                .text_color(c.foreground)
                .child(value),
        )
        .when(!bios, |this| this.child(level_bars(level, c)))
}

fn mode_value(mode: Mode, c: AppTokens) -> impl IntoElement {
    div()
        .text_size(font_size::lg())
        .font_weight(font_weight::semibold())
        .text_color(c.foreground)
        .child(mode.label())
}

fn level_bars(level: FanLevel, c: AppTokens) -> impl IntoElement {
    h_flex()
        .gap(space::xxs())
        .children((0..FanLevel::COUNT).map(move |value| {
            let filled = value <= level.value();
            div()
                .w(size::level_bar_width())
                .h(size::level_bar_height())
                .rounded(radius::full())
                .bg(if filled { c.bar } else { c.bar_muted })
        }))
}
