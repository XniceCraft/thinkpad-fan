use std::rc::Rc;

use gpui_kit::component::Disableable;
use gpui_kit::component::h_flex;
use gpui_kit::component::input::NumberInput;
use gpui_kit::prelude::{IntoElement, ParentElement, Styled};
use gpui_kit::{ClickEvent, Context, div};

use crate::components::ui::card::AppCard;
use crate::components::ui::choice::{AppChoiceGrid, ChoiceItem};
use crate::components::ui::segmented::SegmentHandler;
use crate::theme::tokens::{AppTokens, font_size, font_weight, radius, size, space};
use crate::types::Mode;

use super::HomePage;

impl HomePage {
    pub(crate) fn mode_card(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let handlers: Vec<SegmentHandler> = Mode::ALL
            .iter()
            .map(|mode| {
                let mode = *mode;
                let handler: SegmentHandler = Rc::new(cx.listener(
                    move |this: &mut HomePage, _: &ClickEvent, _, cx| {
                        this.set_mode(mode);
                        cx.notify();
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
            })
            .collect();

        AppCard::new()
            .child(
                div()
                    .text_size(font_size::lg())
                    .font_weight(font_weight::medium())
                    .child("Mode"),
            )
            .child(AppChoiceGrid::new("mode", items, self.mode.index()).on_select(handlers))
            .child(manual_control(self, cx))
    }
}

fn manual_control(page: &HomePage, cx: &mut Context<HomePage>) -> impl IntoElement {
    let c = *cx.global::<AppTokens>();
    let disabled = page.mode != Mode::Manual;
    h_flex()
        .h(size::control())
        .w_full()
        .pl(space::lg())
        .pr(space::xxs())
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
            div().w(size::manual_input_width()).child(
                NumberInput::new(&page.manual_input)
                    .stepper(false)
                    .disabled(disabled)
                    .accessibility_label("Manual fan level"),
            ),
        )
}
