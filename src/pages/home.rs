use gpui_kit::component::{WindowExt, h_flex, v_flex};
use gpui_kit::prelude::{IntoElement, ParentElement, Render, Styled};
use gpui_kit::{Context, Entity, ScrollHandle, Subscription, Window};

use crate::config::Settings;
use crate::providers::fan::FanProvider;
use crate::theme::tokens::{size, space};
use crate::types::{Layout, SensorFilter};

mod cpu_temp_card;
mod log_card;
mod mode_card;
mod sensors_card;

pub struct HomePage {
    layout: Layout,
    sensor_filter: SensorFilter,
    fan: Entity<FanProvider>,
    sensors_scroll: ScrollHandle,
    _fan_subscription: Subscription,
}

impl HomePage {
    pub fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let fan = FanProvider::global(cx);
        let fan_subscription = cx.observe_in(&fan, window, |_, fan, window, cx| {
            let notices = fan.update(cx, |fan, _| fan.take_notices());
            for notice in notices {
                window.push_notification(notice.message(), cx);
            }
            cx.notify();
        });
        Self {
            layout: cx.global::<Settings>().layout,
            sensor_filter: SensorFilter::Active,
            fan,
            sensors_scroll: ScrollHandle::default(),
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
            .h_full()
            .min_h_0()
            .items_stretch()
            .gap(space::lg())
            .child(
                v_flex()
                    .w(size::left_column())
                    .flex_shrink_0()
                    .min_h_0()
                    .gap(space::lg())
                    .child(self.cpu_temp_card(cx))
                    .child(self.sensors_card(cx)),
            )
            .child(
                v_flex()
                    .flex_1()
                    .min_w_0()
                    .min_h_0()
                    .gap(space::lg())
                    .child(self.mode_card(cx))
                    .child(self.log_card(cx)),
            )
    }

    fn compact_layout(&self, cx: &mut Context<Self>) -> impl IntoElement {
        v_flex()
            .w_full()
            .min_h_full()
            .justify_start()
            .gap(space::lg())
            .child(self.cpu_temp_card(cx))
            .child(self.mode_card(cx))
    }
}
