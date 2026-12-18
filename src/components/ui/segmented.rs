use std::rc::Rc;

use gpui_kit::component::h_flex;
use gpui_kit::prelude::{
    InteractiveElement, IntoElement, ParentElement, RenderOnce, StatefulInteractiveElement, Styled,
};
use gpui_kit::{App, ClickEvent, Pixels, SharedString, Window};

use crate::theme::tokens::{AppTokens, font_size, font_weight, radius, size, space};

pub type SegmentHandler = Rc<dyn Fn(&ClickEvent, &mut Window, &mut App)>;

#[derive(IntoElement)]
pub struct AppSegmented {
    id: SharedString,
    items: Vec<SharedString>,
    selected: usize,
    height: Pixels,
    handlers: Vec<SegmentHandler>,
}

impl AppSegmented {
    pub fn new(id: impl Into<SharedString>, items: Vec<SharedString>, selected: usize) -> Self {
        Self {
            id: id.into(),
            items,
            selected,
            height: size::segmented(),
            handlers: Vec::new(),
        }
    }

    pub fn height(mut self, height: Pixels) -> Self {
        self.height = height;
        self
    }

    pub fn on_select(mut self, handlers: Vec<SegmentHandler>) -> Self {
        self.handlers = handlers;
        self
    }
}

impl RenderOnce for AppSegmented {
    fn render(self, _window: &mut Window, cx: &mut App) -> impl IntoElement {
        let c = *cx.global::<AppTokens>();
        let mut row = h_flex()
            .id(self.id.clone())
            .h(self.height)
            .p(space::xxs())
            .gap(space::xxs())
            .rounded(radius::md())
            .bg(c.track)
            .border_1()
            .border_color(c.border);

        for (ix, item) in self.items.iter().enumerate() {
            let selected = ix == self.selected;
            let handler = self.handlers.get(ix).cloned();
            let mut segment = h_flex()
                .id((self.id.clone(), ix))
                .flex_1()
                .h_full()
                .items_center()
                .justify_center()
                .px(space::lg())
                .rounded(radius::sm())
                .text_size(font_size::sm())
                .font_weight(font_weight::medium());
            segment = if selected {
                segment
                    .bg(c.selected)
                    .text_color(c.selected_foreground)
                    .border_1()
                    .border_color(c.selected)
            } else {
                segment
                    .text_color(c.muted_foreground)
                    .hover(|style| style.text_color(c.foreground))
            };
            if let Some(handler) = handler {
                segment = segment.on_click(move |event, window, cx| handler(event, window, cx));
            }
            row = row.child(segment.child(item.clone()));
        }

        row
    }
}
