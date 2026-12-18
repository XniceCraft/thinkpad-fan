use std::rc::Rc;

#[cfg(target_os = "linux")]
use gpui_kit::Decorations;
use gpui_kit::assets::IconName;
use gpui_kit::component::{ActiveTheme, Icon, Sizable, Size, WindowExt, h_flex, v_flex};
use gpui_kit::prelude::{
    FluentBuilder, InteractiveElement, IntoElement, ParentElement, Render,
    StatefulInteractiveElement, Styled,
};
use gpui_kit::{
    AnyWindowHandle, App, AppContext as _, Bounds, Context, Entity, MouseButton, ScrollHandle,
    SharedString, Task, TaskExt, TitlebarOptions, Window, WindowBounds, WindowControlArea,
    WindowOptions, div,
};

use crate::components::ui::icon_button::AppIconButton;
use crate::config::{self, Settings};
use crate::icon;
use crate::logic::smart_curve::SmartCurve;
use crate::pages::home::HomePage;
use crate::providers::fan::FanProvider;
use crate::theme::apply;
use crate::theme::tokens::{AppTokens, font_size, font_weight, radius, size, space};
use crate::types::Layout;

fn open_view<V: Render + 'static>(
    cx: &mut App,
    build: impl FnOnce(&mut Window, &mut Context<V>) -> V + 'static,
) -> Task<gpui_kit::Result<(AnyWindowHandle, Entity<V>)>> {
    gpui_kit::open_window(window_options(cx), cx, |window, cx| {
        cx.new(|cx| build(window, cx))
    })
}

fn build_window(cx: &mut App) -> Task<gpui_kit::Result<(AnyWindowHandle, Entity<AppRoot>)>> {
    open_view(cx, AppRoot::new)
}

fn build_prompt_window(
    cx: &mut App,
) -> Task<gpui_kit::Result<(AnyWindowHandle, Entity<PromptRoot>)>> {
    open_view(cx, |_, _| PromptRoot)
}

pub fn launch(cx: &mut App, smart: SmartCurve, invalid_config: bool) {
    #[cfg(windows)]
    let available = FanProvider::init(cx, smart);
    #[cfg(not(windows))]
    FanProvider::init(cx, smart);
    #[cfg(windows)]
    if !available {
        crate::elevate::show_pawnio_warning();
    }
    if invalid_config {
        open_invalid_config(cx);
    } else {
        show_main(cx);
    }
}

fn show_main(cx: &mut App) {
    #[cfg(any(windows, target_os = "linux"))]
    if !crate::tray::init(cx) {
        open(cx);
    }
    #[cfg(not(any(windows, target_os = "linux")))]
    open(cx);
}

pub fn open_thinkpad_warning(cx: &mut App, smart: SmartCurve, invalid_config: bool) {
    let opened = build_prompt_window(cx);
    cx.spawn(async move |cx| {
        let handle = match opened.await {
            Ok((handle, _view)) => handle,
            Err(error) => {
                thinkpad_fan::debug_log!("window: thinkpad warning failed: {error:?}");
                return;
            }
        };
        if let Err(error) = handle.update(cx, |_root, window, cx| {
            window.open_alert_dialog(cx, move |alert, _, _| {
                alert
                    .title("Unsupported hardware")
                    .description(
                        "Thinkpad Fan is intended for Lenovo ThinkPad laptops. Running it on other hardware can write to an unsupported embedded controller and may damage the device. Continue only if you understand the risk.",
                    )
                    .confirm()
                    .ok_text("Continue")
                    .cancel_text("Exit")
                    .show_cancel(true)
                    .centered()
                    .on_ok(move |_, window, cx| {
                        launch(cx, smart, invalid_config);
                        window.remove_window();
                        false
                    })
                    .on_cancel(|_, _, cx| {
                        cx.quit();
                        true
                    })
            });
        }) {
            thinkpad_fan::debug_log!("window: thinkpad warning failed: {error:?}");
        }
    })
    .detach();
}

pub fn open(cx: &mut App) {
    build_window(cx).detach_and_log_err(cx);
}

pub fn open_invalid_config(cx: &mut App) {
    let opened = build_window(cx);
    cx.spawn(async move |cx| {
        let handle = match opened.await {
            Ok((handle, _view)) => handle,
            Err(error) => {
                thinkpad_fan::debug_log!("window: invalid config prompt failed: {error:?}");
                return;
            }
        };
        if let Err(error) = handle.update(cx, |_root, window, cx| {
            window.open_alert_dialog(cx, |alert, _, _| {
                alert
                    .title("Invalid config")
                    .description(
                        "The config file contains invalid values. Reset config replaces it with defaults (theme, layout, smart levels). Exit leaves it unchanged.",
                    )
                    .confirm()
                    .ok_text("Reset config")
                    .cancel_text("Exit")
                    .centered()
                    .on_ok(|_, _, cx| {
                        if let Err(error) = config::reset() {
                            thinkpad_fan::debug_log!("config: reset failed: {error}");
                        }
                        #[cfg(any(windows, target_os = "linux"))]
                        let _ = crate::tray::init(cx);
                        true
                    })
                    .on_cancel(|_, _, cx| {
                        FanProvider::global(cx).update(cx, |fan, _| fan.shutdown());
                        cx.quit();
                        true
                    })
            });
        }) {
            thinkpad_fan::debug_log!("window: invalid config prompt failed: {error:?}");
        }
    })
    .detach();
}

pub fn open_or_focus(cx: &mut App) {
    let Some(handle) = cx.windows().first().copied() else {
        open(cx);
        return;
    };
    if let Err(error) = handle.update(cx, |_, window, _| window.activate_window()) {
        thinkpad_fan::debug_log!("window: activate failed: {error}");
    }
}

pub fn toggle(cx: &mut App) {
    let Some(handle) = cx.windows().first().copied() else {
        open(cx);
        return;
    };
    if let Err(error) = handle.update(cx, |_, window, _| window.remove_window()) {
        thinkpad_fan::debug_log!("window: remove failed: {error}");
    }
}

pub fn window_options(cx: &App) -> WindowOptions {
    let bounds = match cx.global::<Settings>().layout {
        Layout::Default => size::window_bounds(),
        Layout::Compact => Bounds {
            origin: size::window_bounds().origin,
            size: size::compact_size(),
        },
    };
    WindowOptions {
        window_bounds: Some(WindowBounds::Windowed(bounds)),
        window_min_size: Some(size::window_min_size()),
        titlebar: Some(TitlebarOptions {
            title: Some("Thinkpad Fan".into()),
            appears_transparent: true,
            traffic_light_position: None,
        }),
        icon: icon::window_icon(),
        app_id: Some("thinkpad-fan".into()),
        ..WindowOptions::default()
    }
}

struct PromptRoot;

impl Render for PromptRoot {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let c = *cx.global::<AppTokens>();
        div().size_full().bg(c.page)
    }
}

pub struct AppRoot {
    home: Entity<HomePage>,
    content_scroll: ScrollHandle,
}

impl AppRoot {
    pub fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        Self {
            home: cx.new(|cx| HomePage::new(window, cx)),
            content_scroll: ScrollHandle::default(),
        }
    }

    fn title_bar(&self, window: &Window, cx: &App) -> impl IntoElement {
        let c = *cx.global::<AppTokens>();
        let layout = self.home.read(cx).layout();

        let brand = h_flex()
            .items_center()
            .gap(space::md())
            .child(gpui_kit::img(icon::logo_image()).size(size::icon_button()))
            .child(
                div()
                    .text_size(font_size::lg())
                    .font_weight(font_weight::semibold())
                    .child("Thinkpad Fan"),
            );

        h_flex()
            .h(size::title_bar())
            .flex_shrink_0()
            .items_center()
            .justify_between()
            .pr(space::lg())
            .bg(c.surface)
            .border_b_1()
            .border_color(c.border)
            .child(
                h_flex()
                    .id("title-bar-drag")
                    .flex_1()
                    .h_full()
                    .min_w_0()
                    .items_center()
                    .pl(space::xl())
                    .window_control_area(WindowControlArea::Drag)
                    .on_mouse_down(MouseButton::Left, |_, window, _| {
                        if !window.default_prevented() {
                            window.start_window_move();
                        }
                    })
                    .child(brand),
            )
            .child(
                h_flex()
                    .items_center()
                    .gap(space::lg())
                    .pl(space::lg())
                    .child(self.layout_switch(layout, cx))
                    .child(theme_toggle(cx))
                    .when(uses_custom_window_controls(window), |this| {
                        this.child(window_controls(c))
                    }),
            )
    }

    fn layout_switch(&self, active: Layout, cx: &App) -> impl IntoElement {
        let c = *cx.global::<AppTokens>();
        let compact = active == Layout::Compact;
        let mut track = h_flex()
            .p(space::xxs())
            .gap(space::xxs())
            .rounded(radius::lg())
            .bg(c.track)
            .border_1()
            .border_color(c.border);

        for layout in Layout::ALL {
            let selected = layout == active;
            let home = self.home.clone();
            let mut segment = h_flex()
                .id((SharedString::from("layout"), layout.index()))
                .items_center()
                .gap(space::sm())
                .h(size::control_small())
                .px(space::md())
                .rounded(radius::md())
                .text_size(font_size::sm())
                .font_weight(font_weight::medium());
            segment = if selected {
                segment
                    .bg(c.surface)
                    .text_color(c.foreground)
                    .border_1()
                    .border_color(c.border)
            } else {
                segment
                    .text_color(c.muted_foreground)
                    .hover(|style| style.bg(c.track_hover).text_color(c.foreground))
            };
            segment = segment
                .child(Icon::new(layout.icon()).with_size(Size::Small))
                .on_click(move |_, window, cx| {
                    home.update(cx, |page, cx| page.set_layout(layout, cx));
                    if let Err(error) = config::update_layout(layout, cx) {
                        thinkpad_fan::debug_log!("config: save ui failed: {error}");
                    }
                    window.resize(match layout {
                        Layout::Default => size::window_size(),
                        Layout::Compact => size::compact_size(),
                    });
                });
            if !compact {
                segment = segment.child(layout.label());
            }
            track = track.child(segment);
        }

        track
    }
}

impl Render for AppRoot {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let c = *cx.global::<AppTokens>();
        let layout = self.home.read(cx).layout();
        let padding = match layout {
            Layout::Default => space::xxl(),
            Layout::Compact => space::xl(),
        };
        v_flex()
            .size_full()
            .bg(c.page)
            .child(self.title_bar(window, cx))
            .child(
                div()
                    .id("app-content")
                    .flex_1()
                    .min_h_0()
                    .w_full()
                    .overflow_y_scroll()
                    .track_scroll(&self.content_scroll)
                    .child(
                        v_flex()
                            .when(layout == Layout::Default, |this| this.h_full().min_h_0())
                            .when(layout == Layout::Compact, Styled::min_h_full)
                            .w_full()
                            .p(padding)
                            .child(self.home.clone()),
                    ),
            )
    }
}

fn theme_toggle(cx: &App) -> impl IntoElement {
    let icon = if cx.theme().is_dark() {
        IconName::Sun
    } else {
        IconName::Moon
    };
    AppIconButton::new("theme-toggle", icon).on_click(Rc::new(|_, _, cx| apply::toggle(cx)))
}

fn uses_custom_window_controls(window: &Window) -> bool {
    #[cfg(target_os = "linux")]
    {
        matches!(window.window_decorations(), Decorations::Client { .. })
    }
    #[cfg(not(target_os = "linux"))]
    {
        let _ = window;
        true
    }
}

fn window_controls(c: AppTokens) -> impl IntoElement {
    h_flex()
        .items_center()
        .gap(space::xs())
        .child(window_button(
            c,
            "window-minimize",
            IconName::Minus,
            |window| window.minimize_window(),
        ))
        .child(window_button(
            c,
            "window-maximize",
            IconName::Square,
            |window| window.zoom_window(),
        ))
        .child(window_button(
            c,
            "window-close",
            IconName::Close,
            Window::remove_window,
        ))
}

fn window_button(
    c: AppTokens,
    id: &'static str,
    icon: IconName,
    action: fn(&mut Window),
) -> impl IntoElement {
    div()
        .id(id)
        .flex()
        .size(size::icon_button())
        .items_center()
        .justify_center()
        .rounded(radius::sm())
        .text_color(c.muted_foreground)
        .hover(|style| style.bg(c.track).text_color(c.foreground))
        .on_mouse_down(MouseButton::Left, |_, window, cx| {
            window.prevent_default();
            cx.stop_propagation();
        })
        .on_click(move |_, window, _| action(window))
        .child(Icon::new(icon).with_size(Size::Small))
}
