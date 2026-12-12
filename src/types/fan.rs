use gpui_kit::SharedString;
use gpui_kit::assets::IconName;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Default)]
pub struct Celsius(i16);

impl Celsius {
    pub const fn new(value: i16) -> Self {
        Self(value)
    }

    pub const fn value(self) -> i16 {
        self.0
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Default)]
pub struct Rpm(u16);

impl Rpm {
    pub const fn new(value: u16) -> Self {
        Self(value)
    }

    pub const fn value(self) -> u16 {
        self.0
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub struct FanLevel(u8);

impl FanLevel {
    pub const MIN: u8 = 0;
    pub const MAX: u8 = 7;

    pub const fn new(value: u8) -> Option<Self> {
        if value <= Self::MAX {
            Some(Self(value))
        } else {
            None
        }
    }

    pub const fn value(self) -> u8 {
        self.0
    }

    pub const fn max() -> Self {
        Self(Self::MAX)
    }

    pub fn hex(self) -> SharedString {
        format!("0x{:02x}", self.0).into()
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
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

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LogSource {
    Smart,
    Fan,
    Debug,
}

impl LogSource {
    pub fn is_smart(self) -> bool {
        matches!(self, LogSource::Smart)
    }

    pub fn label(self) -> SharedString {
        match self {
            LogSource::Smart => "Smart:",
            LogSource::Fan => "Fan:",
            LogSource::Debug => "Debug:",
        }
        .into()
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LogEntry {
    pub time: SharedString,
    pub source: LogSource,
    pub message: SharedString,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Sensor {
    pub index: u8,
    pub name: SharedString,
    pub temperature: Celsius,
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Snapshot {
    pub sensors: Vec<Sensor>,
    pub fan: Rpm,
    pub fan_valid: bool,
}

impl Snapshot {
    pub fn new(sensors: Vec<Sensor>, fan: Rpm) -> Self {
        Self {
            sensors,
            fan,
            fan_valid: true,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rejects_level_above_seven() {
        assert!(FanLevel::new(0).is_some());
        assert!(FanLevel::new(7).is_some());
        assert!(FanLevel::new(8).is_none());
    }
}
