use crate::types::fan::{Celsius, FanLevel};

const THRESHOLDS: [i16; 8] = [0, 45, 50, 55, 60, 68, 75, 83];
const HYSTERESIS: i16 = 3;

pub fn level_for(temperature: Celsius, current: FanLevel) -> FanLevel {
    let raw = raw_level(temperature.value());
    let held = if raw >= current.value()
        || temperature.value() <= THRESHOLDS[usize::from(current.value())] - HYSTERESIS
    {
        raw
    } else {
        current.value()
    };
    FanLevel::new(held).unwrap_or(current)
}

fn raw_level(temperature: i16) -> u8 {
    THRESHOLDS
        .iter()
        .rposition(|threshold| *threshold <= temperature)
        .and_then(|index| u8::try_from(index).ok())
        .unwrap_or(0)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn level(value: u8) -> FanLevel {
        FanLevel::new(value).unwrap_or_else(|| panic!("invalid test level"))
    }

    #[test]
    fn maps_temperature_to_level() {
        assert_eq!(level_for(Celsius::new(30), level(0)), level(0));
        assert_eq!(level_for(Celsius::new(52), level(0)), level(2));
        assert_eq!(level_for(Celsius::new(70), level(0)), level(5));
        assert_eq!(level_for(Celsius::new(95), level(0)), level(7));
    }

    #[test]
    fn holds_level_inside_hysteresis_band() {
        assert_eq!(level_for(Celsius::new(68), level(5)), level(5));
        assert_eq!(level_for(Celsius::new(66), level(5)), level(5));
        assert_eq!(level_for(Celsius::new(64), level(5)), level(4));
    }
}
