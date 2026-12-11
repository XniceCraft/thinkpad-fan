use std::rc::Rc;

use gpui_kit::component::WindowExt;
use gpui_kit::component::h_flex;
use gpui_kit::prelude::{IntoElement, ParentElement, Styled};
use gpui_kit::{ClickEvent, Context, Window, div};

use crate::components::ui::card::AppCard;
use crate::components::ui::choice::{AppChoiceGrid, ChoiceItem};
use crate::components::ui::icon_button::ClickHandler;
use crate::components::ui::segmented::SegmentHandler;
use crate::components::ui::stepper::AppStepper;
use crate::providers::fan::FanNotice;
use crate::theme::tokens::{AppTokens, font_size, font_weight, radius, size, space};
use crate::types::{FanLevel, Layout, Mode};

use super::HomePage;

impl HomePage {
    pub(crate) fn mode_card(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let fan = self.fan.read(cx);
        let mode = fan.mode();
        let capabilities = fan.capabilities();
        let handlers: Vec<SegmentHandler> = Mode::ALL
            .iter()
            .map(|mode| {
                let mode = *mode;
                let handler: SegmentHandler = Rc::new(cx.listener(
                    move |this: &mut HomePage, _: &ClickEvent, window, cx| {
                        if let Err(error) = this.fan.update(cx, |fan, cx| fan.set_mode(mode, cx)) {
                            window.push_notification(FanNotice::from_error(&error).message(), cx);
                        }
                    },
                ));
                handler
            })
            .collect();
        let items: Vec<ChoiceItem> = Mode::ALL
            .iter()
            .map(|mode| ChoiceItem {
                icon: mode.icon(),
                label: mode.label(),
                disabled: !capabilities.supports(*mode),
            })
            .collect();

        AppCard::new()
            .child(
                div()
                    .text_size(font_size::lg())
                    .font_weight(font_weight::medium())
                    .child("Mode"),
            )
            .child(
                AppChoiceGrid::new("mode", items, mode.index())
                    .icon_only(self.layout() == Layout::Compact)
                    .on_select(handlers),
            )
            .child(manual_control(self, cx))
    }
}

fn manual_control(page: &HomePage, cx: &mut Context<HomePage>) -> impl IntoElement {
    let c = *cx.global::<AppTokens>();
    let level = page.fan.read(cx).manual_level();
    let disabled = {
        let fan = page.fan.read(cx);
        fan.mode() != Mode::Manual || !fan.capabilities().manual
    };
    let decrement: ClickHandler = Rc::new(cx.listener(|this, _: &ClickEvent, window, cx| {
        adjust_manual(this, false, window, cx);
    }));
    let increment: ClickHandler = Rc::new(cx.listener(|this, _: &ClickEvent, window, cx| {
        adjust_manual(this, true, window, cx);
    }));

    h_flex()
        .h(size::control())
        .w_full()
        .pl(space::lg())
        .pr(space::sm())
        .items_center()
        .justify_between()
        .border_1()
        .border_color(c.border)
        .rounded(radius::md())
        .child(
            div()
                .text_size(font_size::md())
                .text_color(c.muted_foreground)
                .child("Manual"),
        )
        .child(
            AppStepper::new("manual", level.value().to_string())
                .disabled(disabled)
                .decrement_disabled(level.value() == FanLevel::MIN)
                .increment_disabled(level.value() == FanLevel::MAX)
                .on_decrement(decrement)
                .on_increment(increment),
        )
}

fn adjust_manual(
    page: &mut HomePage,
    increment: bool,
    window: &mut Window,
    cx: &mut Context<HomePage>,
) {
    let current = page.fan.read(cx).manual_level().value();
    let value = if increment {
        current.saturating_add(1)
    } else {
        current.saturating_sub(1)
    };
    let Some(level) = FanLevel::new(value) else {
        return;
    };
    if let Err(error) = page
        .fan
        .update(cx, |fan, cx| fan.set_manual_level(level, cx))
    {
        window.push_notification(FanNotice::from_error(&error).message(), cx);
    }
}
