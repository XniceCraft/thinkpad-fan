use gpui_kit::SharedString;
use gpui_kit::assets::IconName;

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
pub enum Mode {
    Bios,
    Smart,
    Max,
    Manual,
}

impl Mode {
    pub const ALL: [Mode; 4] = [Mode::Bios, Mode::Smart, Mode::Max, Mode::Manual];

    pub fn index(self) -> usize {
        match self {
            Mode::Bios => 0,
            Mode::Smart => 1,
            Mode::Max => 2,
            Mode::Manual => 3,
        }
    }

    pub fn label(self) -> SharedString {
        match self {
            Mode::Bios => "BIOS",
            Mode::Smart => "Smart",
            Mode::Max => "Max",
            Mode::Manual => "Manual",
        }
        .into()
    }

    pub fn icon(self) -> IconName {
        match self {
            Mode::Bios => IconName::Cpu,
            Mode::Smart => IconName::ChartLine,
            Mode::Max => IconName::Zap,
            Mode::Manual => IconName::SlidersHorizontal,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct FanLevel(u8);

impl FanLevel {
    pub const MIN: u8 = 0;
    pub const COUNT: u8 = 8;

    pub const fn new(value: u8) -> Self {
        Self(value)
    }

    pub const fn value(self) -> u8 {
        self.0
    }

    pub fn hex(self) -> SharedString {
        format!("0x{:02x}", self.0).into()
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

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LogSource {
    Smart,
    Fan,
}

impl LogSource {
    pub fn is_smart(self) -> bool {
        matches!(self, LogSource::Smart)
    }

    pub fn label(self) -> SharedString {
        match self {
            LogSource::Smart => "Smart:",
            LogSource::Fan => "Fan:",
        }
        .into()
    }
}

pub struct LogEntry {
    pub time: SharedString,
    pub source: LogSource,
    pub message: SharedString,
}

pub struct Sensor {
    pub index: u8,
    pub name: SharedString,
    pub temperature: i16,
}
