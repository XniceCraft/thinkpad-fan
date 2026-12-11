use gpui_kit::assets::IconName;
use gpui_kit::component::{Icon, Sizable, Size, h_flex, v_flex};
use gpui_kit::prelude::{
    FluentBuilder, InteractiveElement, IntoElement, ParentElement, RenderOnce,
    StatefulInteractiveElement, Styled,
};
use gpui_kit::{App, SharedString, Window, div};

use crate::components::ui::segmented::SegmentHandler;
use crate::theme::tokens::{AppTokens, font_size, font_weight, radius, size, space};

pub struct ChoiceItem {
    pub icon: IconName,
    pub label: SharedString,
    pub disabled: bool,
}

#[derive(IntoElement)]
pub struct AppChoiceGrid {
    id: SharedString,
    items: Vec<ChoiceItem>,
    selected: usize,
    icon_only: bool,
    handlers: Vec<SegmentHandler>,
}

impl AppChoiceGrid {
    pub fn new(id: impl Into<SharedString>, items: Vec<ChoiceItem>, selected: usize) -> Self {
        Self {
            id: id.into(),
            items,
            selected,
            icon_only: false,
            handlers: Vec::new(),
        }
    }

    pub fn icon_only(mut self, icon_only: bool) -> Self {
        self.icon_only = icon_only;
        self
    }

    pub fn on_select(mut self, handlers: Vec<SegmentHandler>) -> Self {
        self.handlers = handlers;
        self
    }
}

impl RenderOnce for AppChoiceGrid {
    fn render(self, _window: &mut Window, cx: &mut App) -> impl IntoElement {
        let c = *cx.global::<AppTokens>();
        let mut row = h_flex().id(self.id.clone()).w_full().gap(space::md());

        for (ix, item) in self.items.iter().enumerate() {
            let selected = ix == self.selected;
            let handler = self.handlers.get(ix).cloned();
            let foreground = if item.disabled {
                c.muted_foreground
            } else if selected {
                c.selected_foreground
            } else {
                c.foreground
            };

            let mut button = v_flex()
                .id(SharedString::from(format!("{}-{}", self.id, item.label)))
                .flex_1()
                .h(size::control())
                .items_center()
                .justify_center()
                .rounded(radius::lg())
                .border_1()
                .border_color(if selected && !item.disabled {
                    c.selected
                } else {
                    c.border
                })
                .text_color(foreground)
                .when(selected && !item.disabled, |this| this.bg(c.selected))
                .when(!selected && !item.disabled, |this| {
                    this.hover(|style| style.bg(c.track))
                });
            let mut content = h_flex()
                .items_center()
                .justify_center()
                .gap(space::sm())
                .child(
                    Icon::new(item.icon)
                        .with_size(Size::Medium)
                        .text_color(foreground),
                );
            if !self.icon_only {
                content = content.child(
                    div()
                        .text_size(font_size::lg())
                        .font_weight(font_weight::medium())
                        .child(item.label.clone()),
                );
            }
            button = button.child(content);

            if !item.disabled
                && let Some(handler) = handler
            {
                button = button.on_click(move |event, window, cx| handler(event, window, cx));
            }
            row = row.child(button);
        }

        row
    }
}
