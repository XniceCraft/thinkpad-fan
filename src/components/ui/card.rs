use gpui_kit::component::v_flex;
use gpui_kit::prelude::{FluentBuilder, IntoElement, ParentElement, RenderOnce, Styled};
use gpui_kit::{AnyElement, App, Pixels, Window};

use crate::theme::tokens::{AppTokens, radius, space};

#[derive(IntoElement)]
pub struct AppCard {
    children: Vec<AnyElement>,
    padding: Pixels,
    gap: Pixels,
    grow: bool,
}

impl AppCard {
    pub fn new() -> Self {
        Self {
            children: Vec::new(),
            padding: space::xxl(),
            gap: space::xxl(),
            grow: false,
        }
    }

    pub fn padding(mut self, padding: Pixels) -> Self {
        self.padding = padding;
        self
    }

    pub fn gap(mut self, gap: Pixels) -> Self {
        self.gap = gap;
        self
    }

    pub fn grow(mut self) -> Self {
        self.grow = true;
        self
    }
}

impl Default for AppCard {
    fn default() -> Self {
        Self::new()
    }
}

impl ParentElement for AppCard {
    fn extend(&mut self, elements: impl IntoIterator<Item = AnyElement>) {
        self.children.extend(elements);
    }
}

impl RenderOnce for AppCard {
    fn render(self, _window: &mut Window, cx: &mut App) -> impl IntoElement {
        let c = *cx.global::<AppTokens>();
        v_flex()
            .bg(c.surface)
            .border_1()
            .border_color(c.border)
            .rounded(radius::card())
            .overflow_hidden()
            .p(self.padding)
            .gap(self.gap)
            .when(self.grow, |this| this.flex_1().min_h_0())
            .when(!self.grow, Styled::flex_shrink_0)
            .children(self.children)
    }
}
