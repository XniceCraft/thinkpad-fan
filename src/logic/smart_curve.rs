use crate::types::fan::{Celsius, FanLevel};

pub const MIN_THRESHOLD: i16 = 30;
pub const MAX_THRESHOLD: i16 = 100;
const DEFAULT_THRESHOLDS: [i16; 7] = [45, 50, 55, 60, 68, 75, 83];
const DEFAULT_MAX: i16 = 90;
const LAST_LEVEL_INDEX: usize = DEFAULT_THRESHOLDS.len() - 1;
const FULL_SPEED_RANK: u8 = FanLevel::MAX + 1;
const HYSTERESIS: i16 = 3;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Target {
    Level(FanLevel),
    FullSpeed,
}

impl Target {
    const fn rank(self) -> u8 {
        match self {
            Self::Level(level) => level.value(),
            Self::FullSpeed => FULL_SPEED_RANK,
        }
    }

    const fn from_rank(rank: u8) -> Self {
        match FanLevel::new(rank) {
            Some(level) => Self::Level(level),
            None => Self::FullSpeed,
        }
    }

    pub fn level(self) -> FanLevel {
        match self {
            Self::Level(level) => level,
            Self::FullSpeed => FanLevel::max(),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SmartCurve {
    thresholds: [i16; 7],
    max: Option<i16>,
}

impl Default for SmartCurve {
    fn default() -> Self {
        Self {
            thresholds: DEFAULT_THRESHOLDS,
            max: Some(DEFAULT_MAX),
        }
    }
}

impl SmartCurve {
    pub fn new(thresholds: [i16; 7], max: Option<i16>) -> Option<Self> {
        let ordered = thresholds.windows(2).all(|pair| pair[0] < pair[1])
            && max.is_none_or(|max| max > thresholds[LAST_LEVEL_INDEX]);
        ordered.then_some(Self { thresholds, max })
    }

    pub const fn thresholds(self) -> [i16; 7] {
        self.thresholds
    }

    pub const fn max_threshold(self) -> Option<i16> {
        self.max
    }

    pub fn level_bounds(self, index: usize) -> (i16, i16) {
        let min = if index == 0 {
            MIN_THRESHOLD
        } else {
            self.thresholds[index - 1].saturating_add(1)
        };
        let max = if index >= LAST_LEVEL_INDEX {
            self.max
                .map_or(MAX_THRESHOLD - 1, |value| value.saturating_sub(1))
        } else {
            self.thresholds[index + 1].saturating_sub(1)
        };
        (min, max.max(min))
    }

    #[must_use]
    pub fn with_threshold_clamped(mut self, index: usize, value: i16) -> Self {
        if index >= self.thresholds.len() {
            return self;
        }
        let (min, max) = self.level_bounds(index);
        self.thresholds[index] = value.clamp(min, max);
        self
    }

    pub fn max_bounds(self) -> (i16, i16) {
        let min = self.thresholds[LAST_LEVEL_INDEX].saturating_add(1);
        (min, MAX_THRESHOLD.max(min))
    }

    #[must_use]
    pub fn with_max_clamped(mut self, value: Option<i16>) -> Self {
        self.max = value.map(|value| {
            let (min, max) = self.max_bounds();
            value.clamp(min, max)
        });
        self
    }

    #[must_use]
    pub fn with_max_enabled(self, enabled: bool) -> Self {
        if enabled {
            if self.max.is_some() {
                return self;
            }
            let candidate = DEFAULT_MAX.max(self.thresholds[LAST_LEVEL_INDEX].saturating_add(1));
            self.with_max_clamped(Some(candidate))
        } else {
            self.with_max_clamped(None)
        }
    }

    pub fn target_for(self, temperature: Celsius, current: Target) -> Target {
        let raw = self.raw_rank(temperature.value());
        let held = if raw >= current.rank()
            || temperature.value() <= self.threshold_at(current.rank()) - HYSTERESIS
        {
            raw
        } else {
            current.rank()
        };
        Target::from_rank(held)
    }

    fn raw_rank(self, temperature: i16) -> u8 {
        if self.max.is_some_and(|max| temperature >= max) {
            return FULL_SPEED_RANK;
        }
        let mut rank = 0;
        for threshold in self.thresholds {
            if threshold > temperature {
                break;
            }
            rank += 1;
        }
        rank
    }

    fn threshold_at(self, rank: u8) -> i16 {
        match rank {
            0 => 0,
            rank if rank <= FanLevel::MAX => self.thresholds[usize::from(rank) - 1],
            _ => match self.max {
                Some(max) => max,
                None => self.thresholds[LAST_LEVEL_INDEX],
            },
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn level(value: u8) -> FanLevel {
        FanLevel::new(value).unwrap_or_else(|| panic!("invalid test level"))
    }

    fn target(value: u8) -> Target {
        Target::Level(level(value))
    }

    fn curve(thresholds: [i16; 7], max: Option<i16>) -> SmartCurve {
        SmartCurve::new(thresholds, max).unwrap_or_else(|| panic!("invalid test curve"))
    }

    #[test]
    fn maps_temperature_to_target() {
        let curve = SmartCurve::default();
        assert_eq!(curve.target_for(Celsius::new(30), target(0)), target(0));
        assert_eq!(curve.target_for(Celsius::new(52), target(0)), target(2));
        assert_eq!(curve.target_for(Celsius::new(70), target(0)), target(5));
        assert_eq!(curve.target_for(Celsius::new(89), target(0)), target(7));
        assert_eq!(
            curve.target_for(Celsius::new(90), target(0)),
            Target::FullSpeed
        );
    }

    #[test]
    fn holds_level_inside_hysteresis_band() {
        let curve = SmartCurve::default();
        assert_eq!(curve.target_for(Celsius::new(68), target(5)), target(5));
        assert_eq!(curve.target_for(Celsius::new(66), target(5)), target(5));
        assert_eq!(curve.target_for(Celsius::new(64), target(5)), target(4));
    }

    #[test]
    fn holds_full_speed_inside_hysteresis_band() {
        let curve = SmartCurve::default();
        assert_eq!(
            curve.target_for(Celsius::new(89), Target::FullSpeed),
            Target::FullSpeed
        );
        assert_eq!(
            curve.target_for(Celsius::new(86), Target::FullSpeed),
            target(7)
        );
    }

    #[test]
    fn custom_curve_maps_temperature() {
        let curve = curve([40, 50, 60, 70, 80, 85, 90], Some(95));
        assert_eq!(curve.target_for(Celsius::new(39), target(0)), target(0));
        assert_eq!(curve.target_for(Celsius::new(40), target(0)), target(1));
        assert_eq!(curve.target_for(Celsius::new(86), target(0)), target(6));
        assert_eq!(
            curve.target_for(Celsius::new(95), target(0)),
            Target::FullSpeed
        );
    }

    #[test]
    fn caps_at_level_7_when_max_is_off() {
        let curve = curve([40, 50, 60, 70, 80, 85, 90], None);
        assert_eq!(curve.target_for(Celsius::new(110), target(0)), target(7));
    }

    #[test]
    fn rejects_invalid_thresholds() {
        assert!(SmartCurve::new([45, 45, 55, 60, 68, 75, 83], Some(90)).is_none());
        assert!(SmartCurve::new([45, 50, 55, 60, 68, 75, 83], Some(83)).is_none());
        assert!(SmartCurve::new([45, 50, 55, 60, 68, 75, 83], Some(82)).is_none());
        assert!(SmartCurve::new([45, 50, 55, 60, 68, 75, 83], Some(90)).is_some());
        assert!(SmartCurve::new([45, 50, 55, 60, 68, 75, 83], None).is_some());
    }

    #[test]
    fn clamps_thresholds_against_adjacent_levels() {
        let base = SmartCurve::default();

        assert_eq!(base.with_threshold_clamped(0, 10).thresholds()[0], 30);
        assert_eq!(base.with_threshold_clamped(0, 60).thresholds()[0], 49);
        assert_eq!(base.with_threshold_clamped(3, 52).thresholds()[3], 56);
        assert_eq!(base.with_threshold_clamped(3, 75).thresholds()[3], 67);
        assert_eq!(base.with_threshold_clamped(6, 95).thresholds()[6], 89);
        assert_eq!(base.with_max_clamped(Some(80)).max_threshold(), Some(84));
        assert_eq!(base.with_max_clamped(Some(120)).max_threshold(), Some(100));
    }

    #[test]
    fn toggles_max_threshold_and_respects_level_7() {
        let disabled = SmartCurve::default().with_max_enabled(false);
        assert_eq!(disabled.max_threshold(), None);
        assert_eq!(disabled.with_threshold_clamped(6, 100).thresholds()[6], 99);

        let reenabled = disabled
            .with_threshold_clamped(6, 95)
            .with_max_enabled(true);
        assert_eq!(reenabled.max_threshold(), Some(96));
    }
}
