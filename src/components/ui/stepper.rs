use gpui_kit::assets::IconName;
use gpui_kit::component::h_flex;
use gpui_kit::prelude::{IntoElement, ParentElement, RenderOnce, Styled};
use gpui_kit::{App, SharedString, Window, div};

use crate::components::ui::icon_button::{AppIconButton, ClickHandler, IconButtonVariant};
use crate::theme::tokens::{AppTokens, font_size, font_weight, size, space};

#[derive(IntoElement)]
pub struct AppStepper {
    id: SharedString,
    value: SharedString,
    disabled: bool,
    decrement_disabled: bool,
    increment_disabled: bool,
    on_decrement: Option<ClickHandler>,
    on_increment: Option<ClickHandler>,
}

impl AppStepper {
    pub fn new(id: impl Into<SharedString>, value: impl Into<SharedString>) -> Self {
        Self {
            id: id.into(),
            value: value.into(),
            disabled: false,
            decrement_disabled: false,
            increment_disabled: false,
            on_decrement: None,
            on_increment: None,
        }
    }

    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    pub fn decrement_disabled(mut self, disabled: bool) -> Self {
        self.decrement_disabled = disabled;
        self
    }

    pub fn increment_disabled(mut self, disabled: bool) -> Self {
        self.increment_disabled = disabled;
        self
    }

    pub fn on_decrement(mut self, handler: ClickHandler) -> Self {
        self.on_decrement = Some(handler);
        self
    }

    pub fn on_increment(mut self, handler: ClickHandler) -> Self {
        self.on_increment = Some(handler);
        self
    }
}

impl RenderOnce for AppStepper {
    fn render(self, _window: &mut Window, cx: &mut App) -> impl IntoElement {
        let c = *cx.global::<AppTokens>();
        let mut decrement = AppIconButton::new(
            SharedString::from(format!("{}-decrement", self.id)),
            IconName::Minus,
        )
        .variant(IconButtonVariant::PrimarySubtle)
        .disabled(self.disabled || self.decrement_disabled);
        if let Some(handler) = self.on_decrement {
            decrement = decrement.on_click(handler);
        }
        let mut increment = AppIconButton::new(
            SharedString::from(format!("{}-increment", self.id)),
            IconName::Plus,
        )
        .variant(IconButtonVariant::PrimarySubtle)
        .disabled(self.disabled || self.increment_disabled);
        if let Some(handler) = self.on_increment {
            increment = increment.on_click(handler);
        }
        h_flex()
            .h(size::control_small())
            .items_center()
            .gap(space::sm())
            .child(decrement)
            .child(
                div()
                    .w(size::stepper_value())
                    .text_center()
                    .text_size(font_size::md())
                    .font_weight(font_weight::medium())
                    .text_color(if self.disabled {
                        c.muted_foreground
                    } else {
                        c.foreground
                    })
                    .child(self.value),
            )
            .child(increment)
    }
}
