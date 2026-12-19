use std::collections::VecDeque;
use std::time::{SystemTime, UNIX_EPOCH};

use gpui_kit::SharedString;

use crate::logic::failsafe::{Failsafe, Guard};
use crate::logic::smart_curve::{SmartCurve, Target};
use crate::types::fan::{Celsius, FanLevel, LogEntry, LogSource, Mode, Snapshot};

const LOG_CAPACITY: usize = 10;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Action {
    SetAuto,
    SetLevel(FanLevel),
    SetFullSpeed,
    RestoreSafe,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Command {
    SetMode(Mode),
    SetManualLevel(FanLevel),
    SetSmartCurve(SmartCurve),
    ClearLog,
    Stop,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Reading {
    Fresh(Snapshot),
    Failed,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Intent {
    Mode(Mode),
    Manual,
    Smart(Target),
    FailsafeEngage,
    Reassert,
    MaxReassert,
    RevertToBios,
    RestorePrevious,
    Restore,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Write {
    pub action: Action,
    intent: Intent,
}

impl Write {
    const fn new(action: Action, intent: Intent) -> Self {
        Self { action, intent }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Status {
    pub snapshot: Snapshot,
    pub mode: Mode,
    pub smart_target: Option<Target>,
    pub manual_level: FanLevel,
    pub session_max: Celsius,
    pub log: VecDeque<LogEntry>,
}

pub struct FanCore {
    mode: Mode,
    smart_curve: SmartCurve,
    smart_target: Option<Target>,
    manual_level: FanLevel,
    session_max: Celsius,
    failures: u8,
    failsafe: Failsafe,
    failsafe_engaged: bool,
    control_held: bool,
    rollback: Option<Mode>,
    snapshot: Snapshot,
    log: VecDeque<LogEntry>,
}

impl FanCore {
    pub fn new(smart_curve: SmartCurve) -> Self {
        Self {
            mode: Mode::Smart,
            smart_curve,
            smart_target: None,
            manual_level: FanLevel::new(4).unwrap_or_default(),
            session_max: Celsius::new(0),
            failures: 0,
            failsafe: Failsafe::default_limits(),
            failsafe_engaged: false,
            control_held: false,
            rollback: None,
            snapshot: Snapshot::default(),
            log: VecDeque::new(),
        }
    }

    pub fn status(&self) -> Status {
        Status {
            snapshot: self.snapshot.clone(),
            mode: self.mode,
            smart_target: self.smart_target,
            manual_level: self.manual_level,
            session_max: self.session_max,
            log: self.log.clone(),
        }
    }

    pub fn apply_command(&mut self, command: Command) -> Vec<Write> {
        match command {
            Command::SetMode(mode) => self.set_mode(mode),
            Command::SetManualLevel(level) => self.set_manual_level(level),
            Command::SetSmartCurve(curve) => self.set_smart_curve(curve),
            Command::ClearLog => {
                self.log.clear();
                Vec::new()
            }
            Command::Stop => Vec::new(),
        }
    }

    pub fn apply_reading(&mut self, reading: Reading) -> Vec<Write> {
        let fresh = match reading {
            Reading::Fresh(snapshot) => {
                if snapshot.fan_valid {
                    self.failures = 0;
                }
                self.ingest(snapshot);
                true
            }
            Reading::Failed => {
                self.failures = self.failures.saturating_add(1);
                false
            }
        };
        let temperature = if fresh { self.hottest() } else { None };
        let guard = self
            .failsafe
            .evaluate(temperature, self.failures, self.failsafe_engaged);
        match guard {
            Guard::ForceFullSpeed => return self.engage_failsafe(),
            Guard::RevertToBios => return self.revert_to_bios(),
            Guard::Hold => self.release_failsafe(),
        }
        if !fresh {
            return Vec::new();
        }

        let mut writes = Vec::new();
        if self.mode == Mode::Smart && !self.failsafe_engaged {
            writes.extend(self.apply_smart());
        }
        if writes.is_empty()
            && self.control_held
            && self.mode != Mode::Bios
            && !self.failsafe_engaged
            && let Some(action) = self.control_action(self.mode)
        {
            writes.push(Write::new(action, Intent::Reassert));
        }
        writes
    }

    pub fn write_succeeded(&mut self, write: Write) {
        match write.intent {
            Intent::Mode(mode) => {
                self.rollback = None;
                self.failsafe_engaged = false;
                self.control_held = mode != Mode::Bios;
                if mode == Mode::Smart {
                    self.smart_target = target_of(write.action);
                }
                self.push_log(LogSource::Smart, format!("Set mode to {}", mode.label()));
            }
            Intent::Manual | Intent::Reassert | Intent::MaxReassert => self.control_held = true,
            Intent::Smart(target) => {
                self.smart_target = Some(target);
                self.control_held = true;
                if let Some(temperature) = self.hottest() {
                    self.push_log(LogSource::Fan, target_log(target, temperature));
                }
            }
            Intent::FailsafeEngage => {
                self.failsafe_engaged = true;
                self.control_held = true;
                if let Some(temperature) = self.hottest() {
                    self.push_log(
                        LogSource::Fan,
                        format!("Failsafe · {} °C · full speed", temperature.value()),
                    );
                }
            }
            Intent::RevertToBios => {
                self.mode = Mode::Bios;
                self.control_held = false;
                self.failsafe_engaged = false;
                self.push_log(
                    LogSource::Fan,
                    "Read failures · restored BIOS control".to_owned(),
                );
            }
            Intent::RestorePrevious => {
                self.control_held = self.mode != Mode::Bios;
                if self.mode == Mode::Smart {
                    self.smart_target = target_of(write.action);
                }
                self.push_log(
                    LogSource::Fan,
                    "Fan write failed · kept previous mode".to_owned(),
                );
            }
            Intent::Restore => self.control_held = false,
        }
    }

    pub fn write_failed(&mut self, write: Write) -> Vec<Write> {
        match write.intent {
            Intent::Mode(_) => {
                self.failsafe_engaged = false;
                self.restore_previous_mode()
            }
            Intent::Manual => {
                self.push_log(LogSource::Fan, "Fan write failed".to_owned());
                Vec::new()
            }
            Intent::Smart(_) => {
                self.push_log(LogSource::Fan, "Smart write failed".to_owned());
                Vec::new()
            }
            Intent::FailsafeEngage => {
                self.push_log(LogSource::Fan, "Failsafe write failed".to_owned());
                Vec::new()
            }
            Intent::Reassert => {
                self.push_log(LogSource::Fan, "Fan re-assert failed".to_owned());
                Vec::new()
            }
            Intent::MaxReassert => {
                self.push_log(LogSource::Fan, "Max re-assert failed".to_owned());
                Vec::new()
            }
            Intent::RevertToBios => {
                self.mode = Mode::Bios;
                self.control_held = false;
                self.failsafe_engaged = false;
                self.push_log(LogSource::Fan, "BIOS restore failed".to_owned());
                Vec::new()
            }
            Intent::RestorePrevious => {
                self.mode = Mode::Bios;
                self.control_held = false;
                self.failsafe_engaged = false;
                self.push_log(
                    LogSource::Fan,
                    "Fan write failed · restored BIOS control".to_owned(),
                );
                vec![Write::new(Action::RestoreSafe, Intent::Restore)]
            }
            Intent::Restore => Vec::new(),
        }
    }

    pub fn push_debug(&mut self, message: String) {
        self.push_log(LogSource::Debug, message);
    }

    fn set_mode(&mut self, mode: Mode) -> Vec<Write> {
        let previous = self.mode;
        self.mode = mode;
        self.rollback = Some(previous);
        let writes = self.mode_writes(mode);
        if writes.is_empty() {
            self.rollback = None;
            self.push_log(LogSource::Smart, format!("Set mode to {}", mode.label()));
        }
        writes
    }

    fn set_manual_level(&mut self, level: FanLevel) -> Vec<Write> {
        self.manual_level = level;
        if self.mode == Mode::Manual && !self.failsafe_engaged {
            vec![Write::new(Action::SetLevel(level), Intent::Manual)]
        } else {
            Vec::new()
        }
    }

    fn set_smart_curve(&mut self, curve: SmartCurve) -> Vec<Write> {
        self.smart_curve = curve;
        self.push_log(LogSource::Smart, "Updated fan curve".to_owned());
        if self.mode == Mode::Smart && !self.failsafe_engaged {
            self.apply_smart()
        } else {
            Vec::new()
        }
    }

    fn mode_writes(&self, mode: Mode) -> Vec<Write> {
        match mode {
            Mode::Bios => vec![Write::new(Action::SetAuto, Intent::Mode(mode))],
            Mode::Max => vec![Write::new(Action::SetFullSpeed, Intent::Mode(mode))],
            Mode::Manual => vec![Write::new(
                Action::SetLevel(self.manual_level),
                Intent::Mode(mode),
            )],
            Mode::Smart => self
                .smart_target_for_current_temperature()
                .map_or_else(Vec::new, |target| {
                    vec![Write::new(action_for_target(target), Intent::Mode(mode))]
                }),
        }
    }

    fn smart_target_for_current_temperature(&self) -> Option<Target> {
        let temperature = self.hottest()?;
        let current = self.smart_target.unwrap_or_else(zero_target);
        Some(self.smart_curve.target_for(temperature, current))
    }

    fn apply_smart(&mut self) -> Vec<Write> {
        let Some(temperature) = self.hottest() else {
            return Vec::new();
        };
        let current = self.smart_target.unwrap_or_else(zero_target);
        let target = self.smart_curve.target_for(temperature, current);
        if self.smart_target == Some(target) {
            return Vec::new();
        }
        vec![Write::new(action_for_target(target), Intent::Smart(target))]
    }

    fn engage_failsafe(&mut self) -> Vec<Write> {
        if self.failsafe_engaged || self.mode == Mode::Bios {
            return Vec::new();
        }
        vec![Write::new(Action::SetFullSpeed, Intent::FailsafeEngage)]
    }

    fn release_failsafe(&mut self) {
        if !self.failsafe_engaged {
            return;
        }
        self.failsafe_engaged = false;
        self.push_log(LogSource::Smart, "Failsafe released".to_owned());
    }

    fn revert_to_bios(&mut self) -> Vec<Write> {
        if self.mode == Mode::Bios {
            return Vec::new();
        }
        if self.mode == Mode::Max {
            return vec![Write::new(Action::SetFullSpeed, Intent::MaxReassert)];
        }
        vec![Write::new(Action::SetAuto, Intent::RevertToBios)]
    }

    fn restore_previous_mode(&mut self) -> Vec<Write> {
        let Some(previous) = self.rollback.take() else {
            self.mode = Mode::Bios;
            self.push_log(
                LogSource::Fan,
                "Fan write failed · restored BIOS control".to_owned(),
            );
            return vec![Write::new(Action::RestoreSafe, Intent::Restore)];
        };
        self.mode = previous;
        let mut writes = self.mode_writes(previous);
        if writes.is_empty() {
            self.push_log(
                LogSource::Fan,
                "Fan write failed · kept previous mode".to_owned(),
            );
            return writes;
        }
        for write in &mut writes {
            write.intent = Intent::RestorePrevious;
        }
        writes
    }

    fn control_action(&self, mode: Mode) -> Option<Action> {
        match mode {
            Mode::Bios => None,
            Mode::Max => Some(Action::SetFullSpeed),
            Mode::Manual => Some(Action::SetLevel(self.manual_level)),
            Mode::Smart => self.smart_target.map(action_for_target),
        }
    }

    fn ingest(&mut self, snapshot: Snapshot) {
        if let Some(temperature) = hottest_of(&snapshot) {
            self.session_max = self.session_max.max(temperature);
        }
        self.snapshot = snapshot;
    }

    fn hottest(&self) -> Option<Celsius> {
        hottest_of(&self.snapshot)
    }

    fn push_log(&mut self, source: LogSource, message: String) {
        self.log.push_front(LogEntry {
            time: timestamp(),
            source,
            message: message.into(),
        });
        self.log.truncate(LOG_CAPACITY);
    }
}

fn hottest_of(snapshot: &Snapshot) -> Option<Celsius> {
    snapshot
        .sensors
        .iter()
        .map(|sensor| sensor.temperature)
        .max()
}

fn zero_target() -> Target {
    Target::Level(FanLevel::new(FanLevel::MIN).unwrap_or_default())
}

fn action_for_target(target: Target) -> Action {
    match target {
        Target::Level(level) => Action::SetLevel(level),
        Target::FullSpeed => Action::SetFullSpeed,
    }
}

fn target_of(action: Action) -> Option<Target> {
    match action {
        Action::SetLevel(level) => Some(Target::Level(level)),
        Action::SetFullSpeed => Some(Target::FullSpeed),
        Action::SetAuto | Action::RestoreSafe => None,
    }
}

fn target_log(target: Target, temperature: Celsius) -> String {
    match target {
        Target::Level(level) => {
            format!("{} / Switch: {} °C", level.hex(), temperature.value())
        }
        Target::FullSpeed => format!("Max / Switch: {} °C", temperature.value()),
    }
}

fn timestamp() -> SharedString {
    let seconds = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |elapsed| elapsed.as_secs());
    let hours = (seconds / 3600) % 24;
    let minutes = (seconds / 60) % 60;
    let secs = seconds % 60;
    format!("{hours:02}:{minutes:02}:{secs:02}").into()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::types::fan::{Rpm, Sensor};

    fn core() -> FanCore {
        FanCore::new(SmartCurve::default())
    }

    fn level(value: u8) -> FanLevel {
        FanLevel::new(value).unwrap_or_else(|| panic!("invalid test level"))
    }

    fn snapshot(temperature: i16) -> Snapshot {
        Snapshot::new(
            vec![Sensor {
                index: 1,
                name: "cpu".into(),
                temperature: Celsius::new(temperature),
            }],
            Rpm::new(4800),
        )
    }

    fn stale_fan_snapshot(temperature: i16) -> Snapshot {
        let mut snapshot = snapshot(temperature);
        snapshot.fan_valid = false;
        snapshot
    }

    fn apply(core: &mut FanCore, reading: Reading) -> Vec<Write> {
        let writes = core.apply_reading(reading);
        for write in &writes {
            core.write_succeeded(*write);
        }
        writes
    }

    fn actions(writes: &[Write]) -> Vec<Action> {
        writes.iter().map(|write| write.action).collect()
    }

    #[test]
    fn initial_smart_target_writes_even_at_level_four() {
        let mut core = core();

        let writes = apply(&mut core, Reading::Fresh(snapshot(60)));

        assert_eq!(actions(&writes), [Action::SetLevel(level(4))]);
        assert_eq!(core.status().smart_target, Some(Target::Level(level(4))));
    }

    #[test]
    fn successful_smart_write_holds_control() {
        let mut core = core();
        assert_eq!(core.status().smart_target, None);

        apply(&mut core, Reading::Fresh(snapshot(60)));
        let writes = apply(&mut core, Reading::Fresh(snapshot(60)));

        assert_eq!(actions(&writes), [Action::SetLevel(level(4))]);
    }

    #[test]
    fn reasserts_control_every_fresh_tick_without_target_change() {
        let mut core = core();
        apply(&mut core, Reading::Fresh(snapshot(60)));

        for _ in 0..7 {
            let writes = apply(&mut core, Reading::Fresh(snapshot(60)));
            assert_eq!(actions(&writes), [Action::SetLevel(level(4))]);
        }
    }

    #[test]
    fn smart_target_follows_curve_and_hysteresis() {
        let mut core = core();
        apply(&mut core, Reading::Fresh(snapshot(60)));
        apply(&mut core, Reading::Fresh(snapshot(70)));
        assert_eq!(core.status().smart_target, Some(Target::Level(level(5))));

        let holds = apply(&mut core, Reading::Fresh(snapshot(68)));
        assert_eq!(actions(&holds), [Action::SetLevel(level(5))]);
        assert_eq!(core.status().smart_target, Some(Target::Level(level(5))));

        let drops = apply(&mut core, Reading::Fresh(snapshot(64)));
        assert_eq!(actions(&drops), [Action::SetLevel(level(4))]);
        assert_eq!(core.status().smart_target, Some(Target::Level(level(4))));
    }

    #[test]
    fn read_failure_does_not_change_smart_target() {
        let mut core = core();
        apply(&mut core, Reading::Fresh(snapshot(70)));
        let target = core.status().smart_target;

        let writes = apply(&mut core, Reading::Failed);

        assert_eq!(writes.len(), 0);
        assert_eq!(core.status().smart_target, target);
        assert_eq!(core.status().mode, Mode::Smart);
    }

    #[test]
    fn repeated_read_failures_restore_bios() {
        let mut core = core();
        apply(&mut core, Reading::Fresh(snapshot(60)));

        apply(&mut core, Reading::Failed);
        apply(&mut core, Reading::Failed);
        let writes = apply(&mut core, Reading::Failed);

        assert_eq!(actions(&writes), [Action::SetAuto]);
        assert_eq!(core.status().mode, Mode::Bios);
    }

    #[test]
    fn invalid_fan_reading_does_not_reset_failure_count() {
        let mut core = core();
        apply(&mut core, Reading::Failed);
        apply(&mut core, Reading::Failed);
        apply(&mut core, Reading::Fresh(stale_fan_snapshot(60)));
        assert_eq!(core.status().mode, Mode::Smart);

        let writes = apply(&mut core, Reading::Failed);

        assert_eq!(actions(&writes), [Action::SetAuto]);
        assert_eq!(core.status().mode, Mode::Bios);
    }

    #[test]
    fn fresh_fan_reading_resets_failure_count() {
        let mut core = core();
        apply(&mut core, Reading::Failed);
        apply(&mut core, Reading::Failed);
        apply(&mut core, Reading::Fresh(snapshot(60)));
        apply(&mut core, Reading::Failed);
        let writes = apply(&mut core, Reading::Failed);

        assert_eq!(writes.len(), 0);
        assert_eq!(core.status().mode, Mode::Smart);
    }

    #[test]
    fn failsafe_forces_full_speed_and_releases() {
        let mut core = core();
        let forced = apply(&mut core, Reading::Fresh(snapshot(95)));
        assert_eq!(actions(&forced), [Action::SetFullSpeed]);

        let released = apply(&mut core, Reading::Fresh(snapshot(70)));
        assert!(!actions(&released).contains(&Action::SetFullSpeed));
        assert_eq!(core.status().mode, Mode::Smart);
    }

    #[test]
    fn bios_mode_never_writes_smart_target() {
        let mut core = core();
        let writes = core.apply_command(Command::SetMode(Mode::Bios));
        for write in &writes {
            core.write_succeeded(*write);
        }

        let reads = apply(&mut core, Reading::Fresh(snapshot(95)));

        assert_eq!(reads.len(), 0);
        assert_eq!(core.status().mode, Mode::Bios);
    }

    #[test]
    fn failed_mode_write_restores_previous_mode() {
        let mut core = core();
        apply(&mut core, Reading::Fresh(snapshot(60)));
        let writes = core.apply_command(Command::SetMode(Mode::Manual));
        let restore = core.write_failed(writes[0]);

        assert_eq!(core.status().mode, Mode::Smart);
        assert_eq!(actions(&restore), [Action::SetLevel(level(4))]);
    }

    #[test]
    fn failed_previous_mode_write_restores_bios() {
        let mut core = core();
        apply(&mut core, Reading::Fresh(snapshot(60)));
        let writes = core.apply_command(Command::SetMode(Mode::Manual));
        let restore = core.write_failed(writes[0]);
        let fallback = core.write_failed(restore[0]);

        assert_eq!(core.status().mode, Mode::Bios);
        assert_eq!(actions(&fallback), [Action::RestoreSafe]);
    }

    #[test]
    fn max_mode_reasserts_full_speed_every_fresh_tick() {
        let mut core = core();
        let writes = core.apply_command(Command::SetMode(Mode::Max));
        for write in &writes {
            core.write_succeeded(*write);
        }

        let reads = apply(&mut core, Reading::Fresh(snapshot(60)));

        assert_eq!(actions(&reads), [Action::SetFullSpeed]);
    }

    #[test]
    fn manual_level_change_writes_while_manual() {
        let mut core = core();
        let writes = core.apply_command(Command::SetMode(Mode::Manual));
        for write in &writes {
            core.write_succeeded(*write);
        }

        let writes = core.apply_command(Command::SetManualLevel(level(3)));

        assert_eq!(actions(&writes), [Action::SetLevel(level(3))]);
        assert_eq!(core.status().manual_level, level(3));
    }

    #[test]
    fn smart_curve_update_recomputes_target_in_smart_mode() {
        let mut core = core();
        apply(&mut core, Reading::Fresh(snapshot(60)));
        assert_eq!(core.status().smart_target, Some(Target::Level(level(4))));

        let updated = SmartCurve::new([35, 40, 45, 50, 55, 60, 70], Some(90))
            .unwrap_or_else(|| panic!("invalid test curve"));
        let writes = core.apply_command(Command::SetSmartCurve(updated));

        assert_eq!(actions(&writes), [Action::SetLevel(level(6))]);
    }
}
