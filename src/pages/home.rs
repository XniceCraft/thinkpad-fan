use gpui_kit::component::WindowExt;
use gpui_kit::component::input::{InputEvent, InputState};
use gpui_kit::component::{h_flex, v_flex};
use gpui_kit::prelude::{IntoElement, ParentElement, Render, Styled};
use gpui_kit::{AppContext as _, Context, Entity, ScrollHandle, Subscription, Window};

use crate::providers::fan::{FanNotice, FanProvider};
use crate::theme::tokens::{size, space};
use crate::types::{FanLevel, Layout, SensorFilter};

mod cpu_temp_card;
mod log_card;
mod mode_card;
mod sensors_card;

pub struct HomePage {
    layout: Layout,
    sensor_filter: SensorFilter,
    manual_input: Entity<InputState>,
    fan: Entity<FanProvider>,
    sensors_scroll: ScrollHandle,
    log_scroll: ScrollHandle,
    _manual_subscription: Subscription,
    _fan_subscription: Subscription,
}

impl HomePage {
    pub fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let fan = FanProvider::global(cx);
        let manual_level = fan.read(cx).manual_level();
        let manual_input = cx.new(|cx| {
            InputState::new(window, cx)
                .default_value(manual_level.value().to_string())
                .step(1.0)
                .min(f64::from(FanLevel::MIN))
                .max(f64::from(FanLevel::COUNT - 1))
        });
        let manual_subscription = cx.subscribe_in(&manual_input, window, Self::on_manual_change);
        let fan_subscription = cx.observe(&fan, |_, _, cx| cx.notify());
        Self {
            layout: Layout::Default,
            sensor_filter: SensorFilter::Active,
            manual_input,
            fan,
            sensors_scroll: ScrollHandle::default(),
            log_scroll: ScrollHandle::default(),
            _manual_subscription: manual_subscription,
            _fan_subscription: fan_subscription,
        }
    }

    pub(crate) fn set_layout(&mut self, layout: Layout, cx: &mut Context<Self>) {
        self.layout = layout;
        cx.notify();
    }

    pub(crate) fn layout(&self) -> Layout {
        self.layout
    }

    fn on_manual_change(
        &mut self,
        input: &Entity<InputState>,
        event: &InputEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if !matches!(event, InputEvent::Change) {
            return;
        }
        let Ok(value) = input.read(cx).value().parse::<u8>() else {
            return;
        };
        let Some(level) = FanLevel::new(value) else {
            return;
        };
        if level.value() == self.fan.read(cx).manual_level().value() {
            return;
        }
        if let Err(error) = self
            .fan
            .update(cx, |fan, cx| fan.set_manual_level(level, cx))
        {
            window.push_notification(FanNotice::from_error(&error).message(), cx);
        }
    }

    fn set_sensor_filter(&mut self, filter: SensorFilter) {
        self.sensor_filter = filter;
    }
}

impl Render for HomePage {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        match self.layout {
            Layout::Default => self.default_layout(cx).into_any_element(),
            Layout::Compact => self.compact_layout(cx).into_any_element(),
        }
    }
}

impl HomePage {
    fn default_layout(&self, cx: &mut Context<Self>) -> impl IntoElement {
        h_flex()
            .w_full()
            .min_h_full()
            .items_start()
            .gap(space::xxl())
            .child(
                v_flex()
                    .w(size::left_column())
                    .flex_shrink_0()
                    .gap(space::xxl())
                    .child(self.cpu_temp_card(cx))
                    .child(self.sensors_card(cx)),
            )
            .child(
                v_flex()
                    .flex_1()
                    .min_w_0()
                    .gap(space::xxl())
                    .child(self.mode_card(cx))
                    .child(self.log_card(cx)),
            )
    }

    fn compact_layout(&self, cx: &mut Context<Self>) -> impl IntoElement {
        v_flex()
            .w_full()
            .min_h_full()
            .justify_start()
            .gap(space::xl())
            .child(self.cpu_temp_card_compact(cx))
            .child(self.mode_card(cx))
    }
}
