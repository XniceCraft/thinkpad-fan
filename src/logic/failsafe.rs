use crate::types::fan::Celsius;

const DEFAULT_LIMIT: i16 = 90;
const DEFAULT_RELEASE_GAP: i16 = 5;
const DEFAULT_MAX_FAILURES: u8 = 3;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Guard {
    Hold,
    ForceFullSpeed,
    RevertToBios,
}

#[derive(Debug, Clone, Copy)]
pub struct Failsafe {
    limit: Celsius,
    release_gap: i16,
    max_failures: u8,
}

impl Failsafe {
    pub const fn new(limit: Celsius, release_gap: i16, max_failures: u8) -> Self {
        Self {
            limit,
            release_gap,
            max_failures,
        }
    }

    pub const fn default_limits() -> Self {
        Self::new(
            Celsius::new(DEFAULT_LIMIT),
            DEFAULT_RELEASE_GAP,
            DEFAULT_MAX_FAILURES,
        )
    }

    pub const fn limit(self) -> Celsius {
        self.limit
    }

    pub fn evaluate(self, temperature: Option<Celsius>, failures: u8, engaged: bool) -> Guard {
        if failures >= self.max_failures {
            return Guard::RevertToBios;
        }
        match temperature {
            Some(temperature) if temperature.value() >= self.limit.value() => Guard::ForceFullSpeed,
            Some(temperature)
                if engaged && temperature.value() > self.limit.value() - self.release_gap =>
            {
                Guard::ForceFullSpeed
            }
            None if engaged => Guard::ForceFullSpeed,
            Some(_) | None => Guard::Hold,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn forces_full_speed_above_limit() {
        let guard = Failsafe::default_limits();
        assert_eq!(
            guard.evaluate(Some(Celsius::new(95)), 0, false),
            Guard::ForceFullSpeed
        );
        assert_eq!(
            guard.evaluate(Some(Celsius::new(70)), 0, false),
            Guard::Hold
        );
    }

    #[test]
    fn reverts_to_auto_after_repeated_read_failures() {
        let guard = Failsafe::default_limits();
        assert_eq!(guard.evaluate(None, 1, false), Guard::Hold);
        assert_eq!(guard.evaluate(None, 3, false), Guard::RevertToBios);
    }
}
