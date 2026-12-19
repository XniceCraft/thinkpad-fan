use gpui_kit::assets::IconName;
use gpui_kit::component::button::{Button, ButtonVariants};
use gpui_kit::component::dialog::DialogFooter;
use gpui_kit::component::scroll::ScrollableElement as _;
use gpui_kit::component::slider::{Slider, SliderEvent, SliderState};
use gpui_kit::component::switch::Switch;
use gpui_kit::component::{Icon, Sizable, Size, WindowExt, h_flex, v_flex};
use gpui_kit::prelude::{InteractiveElement, IntoElement, ParentElement, Render, Styled};
use gpui_kit::{App, AppContext as _, Context, Entity, SharedString, Subscription, Window, div};

use crate::config::{self, Settings};
use crate::logic::smart_curve::{MAX_THRESHOLD, MIN_THRESHOLD, SmartCurve};
use crate::providers::fan::FanProvider;
use crate::theme::tokens::{AppTokens, font_size, font_weight, radius, size, space};

const BAND_COUNT: usize = 8;
const MAX_BAND_INDEX: usize = 7;

pub fn open(window: &mut Window, cx: &mut App) {
    let view = cx.new(|cx| SettingsDialog::new(window, cx));
    window.open_dialog(cx, move |dialog, _, cx| {
        let c = *cx.global::<AppTokens>();
        let reset_view = view.clone();
        let save_view = view.clone();
        let ok_view = view.clone();
        dialog
            .width(size::settings_dialog_width())
            .centered()
            .title(breadcrumb(c))
            .on_ok(move |_, window, cx| {
                let curve = ok_view.read(cx).draft;
                save_curve(curve, window, cx);
                true
            })
            .child(view.clone())
            .footer(
                DialogFooter::new()
                    .child(
                        Button::new("settings-reset")
                            .outline()
                            .small()
                            .icon(IconName::RotateCcw)
                            .label("Reset")
                            .on_click(move |_, window, cx| {
                                reset_view.update(cx, |this, cx| this.reset(window, cx));
                            }),
                    )
                    .child(
                        Button::new("settings-cancel")
                            .outline()
                            .small()
                            .label("Cancel")
                            .on_click(|_, window, cx| window.close_dialog(cx)),
                    )
                    .child(
                        Button::new("settings-save")
                            .primary()
                            .small()
                            .label("Save")
                            .on_click(move |_, window, cx| {
                                let curve = save_view.read(cx).draft;
                                save_curve(curve, window, cx);
                                window.close_dialog(cx);
                            }),
                    ),
            )
    });
}

fn breadcrumb(c: AppTokens) -> impl IntoElement {
    h_flex()
        .items_center()
        .gap(space::sm())
        .text_size(font_size::md())
        .child(
            div()
                .font_weight(font_weight::normal())
                .text_color(c.muted_foreground)
                .child("Settings"),
        )
        .child(
            div()
                .text_color(c.muted_foreground)
                .child(Icon::new(IconName::ChevronRight).with_size(Size::XSmall)),
        )
        .child(
            div()
                .font_weight(font_weight::semibold())
                .text_color(c.foreground)
                .child("Fan Curve"),
        )
}

pub struct SettingsDialog {
    draft: SmartCurve,
    sliders: [Entity<SliderState>; BAND_COUNT],
    _subscriptions: Vec<Subscription>,
}

impl SettingsDialog {
    fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let draft = cx.global::<Settings>().smart;
        let thresholds = draft.thresholds();
        let max_value = draft.max_threshold().unwrap_or(MAX_THRESHOLD);
        let sliders: [Entity<SliderState>; BAND_COUNT] = std::array::from_fn(|index| {
            let initial = if index < MAX_BAND_INDEX {
                thresholds[index]
            } else {
                max_value
            };
            cx.new(|_| {
                SliderState::new()
                    .min(f32::from(MIN_THRESHOLD))
                    .max(f32::from(MAX_THRESHOLD))
                    .step(1.0)
                    .default_value(f32::from(initial))
            })
        });

        let subscriptions = sliders
            .iter()
            .enumerate()
            .map(|(index, slider)| {
                cx.subscribe_in(slider, window, move |this, slider, event, window, cx| {
                    let SliderEvent::Change(value) = event else {
                        return;
                    };
                    this.handle_slider_change(index, round_temp(value.end()), slider, window, cx);
                })
            })
            .collect();

        Self {
            draft,
            sliders,
            _subscriptions: subscriptions,
        }
    }

    fn handle_slider_change(
        &mut self,
        index: usize,
        raw: i16,
        slider: &Entity<SliderState>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if index < MAX_BAND_INDEX {
            self.draft = self.draft.with_threshold_clamped(index, raw);
            let clamped = self.draft.thresholds()[index];
            if clamped != raw {
                slider.update(cx, |state, cx| {
                    state.set_value(f32::from(clamped), window, cx);
                });
            }
        } else if self.draft.max_threshold().is_some() {
            self.draft = self.draft.with_max_clamped(Some(raw));
            if let Some(clamped) = self.draft.max_threshold()
                && clamped != raw
            {
                slider.update(cx, |state, cx| {
                    state.set_value(f32::from(clamped), window, cx);
                });
            }
        }
        cx.notify();
    }

    fn reset(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.draft = SmartCurve::default();
        self.sync_sliders(window, cx);
        cx.notify();
    }

    fn toggle_max(&mut self, enabled: bool, window: &mut Window, cx: &mut Context<Self>) {
        self.draft = self.draft.with_max_enabled(enabled);
        if let Some(max) = self.draft.max_threshold() {
            self.sliders[MAX_BAND_INDEX].update(cx, |state, cx| {
                state.set_value(f32::from(max), window, cx);
            });
        }
        cx.notify();
    }

    fn sync_sliders(&self, window: &mut Window, cx: &mut Context<Self>) {
        let thresholds = self.draft.thresholds();
        for (index, threshold) in thresholds.iter().enumerate() {
            self.sliders[index].update(cx, |state, cx| {
                state.set_value(f32::from(*threshold), window, cx);
            });
        }
        if let Some(max) = self.draft.max_threshold() {
            self.sliders[MAX_BAND_INDEX].update(cx, |state, cx| {
                state.set_value(f32::from(max), window, cx);
            });
        }
    }

    fn equalizer_band(&self, index: usize, c: AppTokens) -> impl IntoElement {
        let is_max = index == MAX_BAND_INDEX;
        let max_threshold = self.draft.max_threshold();
        let disabled = is_max && max_threshold.is_none();
        let value_text: SharedString = if is_max {
            max_threshold.map_or_else(|| "Off".into(), |value| format!("{value}°C").into())
        } else {
            format!("{}°C", self.draft.thresholds()[index]).into()
        };
        let label_text: SharedString = if is_max {
            "Max".into()
        } else {
            format!("L{}", index + 1).into()
        };

        v_flex()
            .flex_1()
            .min_w(size::eq_band_min_width())
            .items_center()
            .gap(space::xs())
            .child(
                div()
                    .text_size(font_size::xs())
                    .font_weight(font_weight::medium())
                    .text_color(if disabled {
                        c.muted_foreground
                    } else {
                        c.foreground
                    })
                    .child(value_text),
            )
            .child(
                div()
                    .h(size::eq_slider_height())
                    .w_full()
                    .flex()
                    .items_center()
                    .justify_center()
                    .flex_none()
                    .child(
                        Slider::new(&self.sliders[index])
                            .vertical()
                            .h_full()
                            .disabled(disabled)
                            .accessibility_label(label_text.clone()),
                    ),
            )
            .child(
                div()
                    .text_size(font_size::xs())
                    .text_color(c.muted_foreground)
                    .child(label_text),
            )
    }

    fn max_toggle_row(&self, c: AppTokens, cx: &mut Context<Self>) -> impl IntoElement {
        h_flex()
            .w_full()
            .items_center()
            .justify_between()
            .gap(space::lg())
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .text_size(font_size::md())
                    .font_weight(font_weight::medium())
                    .text_color(c.foreground)
                    .child("Toggle Max Speed"),
            )
            .child(
                Switch::new("smart-max-switch")
                    .checked(self.draft.max_threshold().is_some())
                    .accessibility_label("Toggle Max Speed")
                    .on_change(cx.listener(|this, checked, window, cx| {
                        this.toggle_max(*checked, window, cx);
                    })),
            )
    }
}

fn save_curve(curve: SmartCurve, window: &mut Window, cx: &mut App) {
    FanProvider::global(cx).update(cx, |fan, cx| fan.set_smart_curve(curve, cx));
    if let Err(error) = config::update_smart(curve, cx) {
        thinkpad_fan::debug_log!("config: save smart curve failed: {error}");
        window.push_notification("Could not save fan curve settings.", cx);
    }
}

impl Render for SettingsDialog {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let c = *cx.global::<AppTokens>();

        v_flex().w_full().pt(space::sm()).child(
            v_flex()
                .w_full()
                .bg(c.surface)
                .border_1()
                .border_color(c.border)
                .rounded(radius::card())
                .p(space::lg())
                .gap(space::lg())
                .child(
                    h_flex()
                        .id("fan-curve-equalizer")
                        .w_full()
                        .overflow_x_scrollbar()
                        .justify_between()
                        .gap(space::sm())
                        .py(space::xs())
                        .children((0..BAND_COUNT).map(|index| self.equalizer_band(index, c))),
                )
                .child(div().w_full().h(size::hairline()).bg(c.divider))
                .child(self.max_toggle_row(c, cx)),
        )
    }
}

fn round_temp(value: f32) -> i16 {
    let clamped = value
        .round()
        .clamp(f32::from(MIN_THRESHOLD), f32::from(MAX_THRESHOLD));
    (MIN_THRESHOLD..=MAX_THRESHOLD)
        .find(|candidate| (f32::from(*candidate) - clamped).abs() < 0.5)
        .unwrap_or(MIN_THRESHOLD)
}
