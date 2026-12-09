# Page & Routing Examples

Verify gpui / gpui-kit signatures for the pinned version before copying.

## Route enum

```rust
// src/routes.rs
use gpui::{AnyView, App, Window};

use crate::pages::{auth::sign_up::SignUpPage, home::HomePage};

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Route {
    Home,
    AuthSignUp,
}

impl Route {
    pub fn title(&self) -> &'static str {
        match self {
            Route::Home => "Home",
            Route::AuthSignUp => "Sign up",
        }
    }

    pub fn render(&self, window: &mut Window, cx: &mut App) -> AnyView {
        match self {
            Route::Home => cx.new(|cx| HomePage::new(window, cx)).into(),
            Route::AuthSignUp => cx.new(|cx| SignUpPage::new(window, cx)).into(),
        }
    }
}
```

## Router provider

```rust
// src/providers/router.rs
pub struct Router {
    current: Route,
}

struct GlobalRouter(Entity<Router>);

impl Global for GlobalRouter {}

impl Router {
    pub fn init(cx: &mut App) {
        let router = cx.new(|_| Self { current: Route::Home });
        cx.set_global(GlobalRouter(router));
    }

    pub fn current(cx: &App) -> Route {
        cx.global::<GlobalRouter>().0.read(cx).current.clone()
    }

    pub fn navigate(route: Route, cx: &mut App) {
        let router = cx.global::<GlobalRouter>().0.clone();
        router.update(cx, |this, cx| {
            this.current = route;
            cx.notify();
        });
    }
}
```

## Page

```rust
// src/pages/home.rs
use gpui::prelude::*;
use gpui::{Context, IntoElement, Window, div};
use gpui_kit::component::ActiveTheme;

use crate::components::ui::button::{AppButton, ButtonVariant};
use crate::providers::router::Router;
use crate::routes::Route;
use crate::theme::tokens::space;

pub struct HomePage;

impl HomePage {
    pub fn new(_window: &mut Window, _cx: &mut Context<Self>) -> Self {
        Self
    }
}

impl Render for HomePage {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        div()
            .size_full()
            .flex()
            .flex_col()
            .gap(space::md())
            .p(space::lg())
            .bg(cx.theme().background)
            .text_color(cx.theme().foreground)
            .child(
                AppButton::new("sign-up", "Sign up")
                    .variant(ButtonVariant::Default)
                    .on_click(|_, _, cx| {
                        Router::navigate(Route::AuthSignUp, cx);
                    }),
            )
    }
}
```

## Stateless component (`components/ui/`)

```rust
// src/components/ui/button.rs
#[derive(IntoElement)]
pub struct AppButton {
    id: ElementId,
    label: SharedString,
    variant: ButtonVariant,
    on_click: Option<Box<dyn Fn(&ClickEvent, &mut Window, &mut App) + 'static>>,
}

pub enum ButtonVariant {
    Default,
    Destructive,
    Ghost,
}

impl AppButton {
    pub fn new(id: impl Into<ElementId>, label: impl Into<SharedString>) -> Self {
        Self { id: id.into(), label: label.into(), variant: ButtonVariant::Default, on_click: None }
    }

    pub fn variant(mut self, variant: ButtonVariant) -> Self {
        self.variant = variant;
        self
    }

    pub fn on_click(mut self, f: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static) -> Self {
        self.on_click = Some(Box::new(f));
        self
    }
}

impl RenderOnce for AppButton {
    fn render(self, _window: &mut Window, cx: &mut App) -> impl IntoElement {
        // wrap the gpui-kit button here; map `self.variant` to semantic tokens
    }
}
```

## Page-local part

```text
pages/auth.rs              → pub mod sign_up;
pages/auth/sign_up.rs      → mod password_field;
pages/auth/sign_up/password_field.rs
```
