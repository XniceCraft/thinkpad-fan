use gpui_kit::component::input::{InputEvent, InputState};
use gpui_kit::component::{h_flex, v_flex};
use gpui_kit::prelude::{IntoElement, ParentElement, Render, Styled};
use gpui_kit::{AppContext as _, Context, Entity, ScrollHandle, Subscription, Window};

use crate::theme::tokens::{size, space};
use crate::types::{FanLevel, Layout, LogEntry, LogSource, Mode, Sensor, SensorFilter};

mod cpu_temp_card;
mod log_card;
mod mode_card;
mod sensors_card;

pub struct HomePage {
    layout: Layout,
    mode: Mode,
    smart_level: FanLevel,
    manual_level: FanLevel,
    sensor_filter: SensorFilter,
    manual_input: Entity<InputState>,
    sensors: Vec<Sensor>,
    log: Vec<LogEntry>,
    sensors_scroll: ScrollHandle,
    log_scroll: ScrollHandle,
    _manual_subscription: Subscription,
}

impl HomePage {
    pub fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let manual_level = FanLevel::new(4);
        let manual_input = cx.new(|cx| {
            InputState::new(window, cx)
                .default_value(manual_level.value().to_string())
                .step(1.0)
                .min(f64::from(FanLevel::MIN))
                .max(f64::from(FanLevel::COUNT - 1))
        });
        let manual_subscription = cx.subscribe_in(&manual_input, window, Self::on_manual_change);
        Self {
            layout: Layout::Default,
            mode: Mode::Smart,
            smart_level: FanLevel::new(4),
            manual_level,
            sensor_filter: SensorFilter::Active,
            manual_input,
            sensors: sensors(),
            log: log_entries(),
            sensors_scroll: ScrollHandle::default(),
            log_scroll: ScrollHandle::default(),
            _manual_subscription: manual_subscription,
        }
    }

    pub(crate) fn set_layout(&mut self, layout: Layout, cx: &mut Context<Self>) {
        self.layout = layout;
        cx.notify();
    }

    pub(crate) fn layout(&self) -> Layout {
        self.layout
    }

    fn on_manual_change(
        &mut self,
        input: &Entity<InputState>,
        event: &InputEvent,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if !matches!(event, InputEvent::Change) {
            return;
        }
        let Ok(value) = input.read(cx).value().parse::<u8>() else {
            return;
        };
        if value < FanLevel::COUNT && value != self.manual_level.value() {
            self.manual_level = FanLevel::new(value);
            cx.notify();
        }
    }

    fn set_mode(&mut self, mode: Mode) {
        self.mode = mode;
    }

    fn set_sensor_filter(&mut self, filter: SensorFilter) {
        self.sensor_filter = filter;
    }

    fn fan_level(&self) -> FanLevel {
        match self.mode {
            Mode::Manual => self.manual_level,
            Mode::Max => FanLevel::new(FanLevel::COUNT - 1),
            Mode::Bios | Mode::Smart => self.smart_level,
        }
    }

    fn visible_sensors(&self) -> &[Sensor] {
        match self.sensor_filter {
            SensorFilter::Active => &self.sensors[..1],
            SensorFilter::All => &self.sensors,
        }
    }
}

impl Render for HomePage {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        match self.layout {
            Layout::Default => self.default_layout(cx).into_any_element(),
            Layout::Compact => self.compact_layout(cx).into_any_element(),
        }
    }
}

impl HomePage {
    fn default_layout(&self, cx: &mut Context<Self>) -> impl IntoElement {
        h_flex()
            .w_full()
            .min_h_full()
            .items_start()
            .gap(space::xxl())
            .child(
                v_flex()
                    .w(size::left_column())
                    .flex_shrink_0()
                    .gap(space::xxl())
                    .child(self.cpu_temp_card(cx))
                    .child(self.sensors_card(cx)),
            )
            .child(
                v_flex()
                    .flex_1()
                    .min_w_0()
                    .gap(space::xxl())
                    .child(self.mode_card(cx))
                    .child(self.log_card(cx)),
            )
    }

    fn compact_layout(&self, cx: &mut Context<Self>) -> impl IntoElement {
        v_flex()
            .w_full()
            .min_h_full()
            .justify_start()
            .gap(space::xl())
            .child(self.cpu_temp_card_compact(cx))
            .child(self.mode_card(cx))
    }
}

fn sensors() -> Vec<Sensor> {
    vec![
        Sensor {
            index: 1,
            name: "cpu".into(),
            temperature: 70,
        },
        Sensor {
            index: 2,
            name: "aps".into(),
            temperature: 48,
        },
        Sensor {
            index: 3,
            name: "crd".into(),
            temperature: 44,
        },
        Sensor {
            index: 4,
            name: "gpu".into(),
            temperature: 54,
        },
        Sensor {
            index: 5,
            name: "pci".into(),
            temperature: 45,
        },
    ]
}

fn log_entries() -> Vec<LogEntry> {
    vec![
        LogEntry {
            time: "22:45:13".into(),
            source: LogSource::Smart,
            message: "Set fan control to 0x03 · OK".into(),
        },
        LogEntry {
            time: "22:49:02".into(),
            source: LogSource::Fan,
            message: "0x03 / Switch: 50 °C".into(),
        },
        LogEntry {
            time: "22:49:02".into(),
            source: LogSource::Smart,
            message: "Set fan control to 0x02 · OK".into(),
        },
        LogEntry {
            time: "22:56:11".into(),
            source: LogSource::Fan,
            message: "0x02 / Switch: 58 °C".into(),
        },
        LogEntry {
            time: "22:56:11".into(),
            source: LogSource::Smart,
            message: "Set fan control to 0x03 · OK".into(),
        },
        LogEntry {
            time: "23:05:03".into(),
            source: LogSource::Fan,
            message: "0x03 / Switch: 65 °C".into(),
        },
        LogEntry {
            time: "23:05:03".into(),
            source: LogSource::Smart,
            message: "Set fan control to 0x04 · OK".into(),
        },
    ]
}
