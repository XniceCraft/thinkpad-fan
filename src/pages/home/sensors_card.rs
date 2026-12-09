use std::rc::Rc;

use gpui_kit::component::{h_flex, v_flex};
use gpui_kit::prelude::{
    FluentBuilder, InteractiveElement, IntoElement, ParentElement, StatefulInteractiveElement,
    Styled,
};
use gpui_kit::{ClickEvent, Context, div};

use crate::components::ui::card::AppCard;
use crate::components::ui::segmented::{AppSegmented, SegmentHandler};
use crate::theme::tokens::{AppTokens, font_size, font_weight, radius, size, space};
use crate::types::{Sensor, SensorFilter};

use super::HomePage;

impl HomePage {
    pub(crate) fn sensors_card(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let c = *cx.global::<AppTokens>();
        let handlers: Vec<SegmentHandler> = SensorFilter::ALL
            .iter()
            .map(|filter| {
                let filter = *filter;
                let handler: SegmentHandler = Rc::new(cx.listener(
                    move |this: &mut HomePage, _: &ClickEvent, _, cx| {
                        this.set_sensor_filter(filter);
                        cx.notify();
                    },
                ));
                handler
            })
            .collect();
        let items = SensorFilter::ALL
            .iter()
            .map(|filter| filter.label())
            .collect();
        let sensors = self.fan.read(cx).snapshot().sensors.as_slice();
        let visible: Vec<&Sensor> = match self.sensor_filter {
            SensorFilter::Active => sensors
                .iter()
                .filter(|sensor| sensor.temperature.value() > 0)
                .collect(),
            SensorFilter::All => sensors.iter().collect(),
        };

        AppCard::new()
            .grow()
            .child(
                h_flex()
                    .justify_between()
                    .items_center()
                    .child(
                        div()
                            .text_size(font_size::lg())
                            .font_weight(font_weight::medium())
                            .child("Temperature sensors"),
                    )
                    .child(
                        AppSegmented::new("sensors", items, self.sensor_filter.index())
                            .height(size::control_small())
                            .on_select(handlers),
                    ),
            )
            .child(
                v_flex()
                    .flex_1()
                    .min_h_0()
                    .border_1()
                    .border_color(c.border)
                    .rounded(radius::md())
                    .overflow_hidden()
                    .child(
                        div()
                            .id("sensor-rows")
                            .flex_1()
                            .min_h_0()
                            .overflow_y_scroll()
                            .track_scroll(&self.sensors_scroll)
                            .children(visible.iter().enumerate().map(|(ix, sensor)| {
                                sensor_row(sensor, ix + 1 == visible.len(), c)
                            })),
                    ),
            )
    }
}

fn sensor_row(sensor: &Sensor, last: bool, c: AppTokens) -> impl IntoElement {
    h_flex()
        .h(size::table_row())
        .flex_shrink_0()
        .items_center()
        .px(space::lg())
        .when(!last, |this| this.border_b_1().border_color(c.divider))
        .child(
            div()
                .w(size::sensor_index_column())
                .text_size(font_size::md())
                .text_color(c.muted_foreground)
                .child(sensor.index.to_string()),
        )
        .child(
            div()
                .flex_1()
                .text_size(font_size::md())
                .text_color(c.foreground)
                .child(sensor.name.clone()),
        )
        .child(
            h_flex()
                .w(size::sensor_temp_column())
                .justify_end()
                .items_end()
                .gap(space::xs())
                .child(
                    div()
                        .text_size(font_size::md())
                        .text_color(c.foreground)
                        .child(sensor.temperature.value().to_string()),
                )
                .child(
                    div()
                        .text_size(font_size::xs())
                        .text_color(c.muted_foreground)
                        .child("°C"),
                ),
        )
}
