use gpui_kit::SharedString;
use gpui_kit::assets::IconName;

pub mod fan;

pub use fan::{Celsius, FanLevel, LogEntry, LogSource, Mode, Rpm, Sensor, Snapshot};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Layout {
    Default,
    Compact,
}

impl Layout {
    pub const ALL: [Layout; 2] = [Layout::Default, Layout::Compact];

    pub fn index(self) -> usize {
        match self {
            Layout::Default => 0,
            Layout::Compact => 1,
        }
    }

    pub fn label(self) -> SharedString {
        match self {
            Layout::Default => "Default",
            Layout::Compact => "Compact",
        }
        .into()
    }

    pub fn icon(self) -> IconName {
        match self {
            Layout::Default => IconName::LayoutGrid,
            Layout::Compact => IconName::Smartphone,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SensorFilter {
    Active,
    All,
}

impl SensorFilter {
    pub const ALL: [SensorFilter; 2] = [SensorFilter::Active, SensorFilter::All];

    pub fn index(self) -> usize {
        match self {
            SensorFilter::Active => 0,
            SensorFilter::All => 1,
        }
    }

    pub fn label(self) -> SharedString {
        match self {
            SensorFilter::Active => "Active",
            SensorFilter::All => "All",
        }
        .into()
    }
}
