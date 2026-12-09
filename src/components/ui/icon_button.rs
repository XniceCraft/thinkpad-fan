use std::rc::Rc;

use gpui_kit::assets::IconName;
use gpui_kit::component::{Icon, Sizable, Size, h_flex};
use gpui_kit::prelude::{
    InteractiveElement, IntoElement, ParentElement, RenderOnce, StatefulInteractiveElement, Styled,
};
use gpui_kit::{App, ClickEvent, SharedString, Window};

use crate::theme::tokens::{AppTokens, radius, size};

pub type ClickHandler = Rc<dyn Fn(&ClickEvent, &mut Window, &mut App)>;

#[derive(IntoElement)]
pub struct AppIconButton {
    id: SharedString,
    icon: IconName,
    disabled: bool,
    handler: Option<ClickHandler>,
}

impl AppIconButton {
    pub fn new(id: impl Into<SharedString>, icon: IconName) -> Self {
        Self {
            id: id.into(),
            icon,
            disabled: false,
            handler: None,
        }
    }

    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    pub fn on_click(mut self, handler: ClickHandler) -> Self {
        self.handler = Some(handler);
        self
    }
}

impl RenderOnce for AppIconButton {
    fn render(self, _window: &mut Window, cx: &mut App) -> impl IntoElement {
        let c = *cx.global::<AppTokens>();
        let mut button = h_flex()
            .id(self.id)
            .size(size::control_small())
            .items_center()
            .justify_center()
            .rounded(radius::sm())
            .border_1()
            .border_color(c.border)
            .text_color(if self.disabled {
                c.muted_foreground
            } else {
                c.foreground
            });
        if !self.disabled {
            let handler = self.handler;
            button = button
                .hover(|style| style.bg(c.track))
                .on_click(move |event, window, cx| {
                    if let Some(handler) = &handler {
                        handler(event, window, cx);
                    }
                });
        }
        button.child(Icon::new(self.icon).with_size(Size::Small))
    }
}
