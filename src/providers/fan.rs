use std::collections::VecDeque;
use std::sync::Arc;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use gpui_kit::{App, AppContext as _, Context, Entity, Global, SharedString, Task};

use crate::logic::failsafe::{Failsafe, Guard};
use crate::logic::smart_curve::{SmartCurve, Target};
use crate::services::fan::{
    Capabilities, FanBackend, FanControl, FanError, UnavailableBackend, install, probe,
};
use crate::types::fan::{Celsius, FanLevel, LogEntry, LogSource, Mode, Rpm, Snapshot};

const POLL_INTERVAL: Duration = Duration::from_secs(1);
const LOG_CAPACITY: usize = 10;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FanNotice {
    Unavailable,
    ReadFailed,
    WriteFailed,
    Unsupported,
}

impl FanNotice {
    pub fn message(self) -> SharedString {
        match self {
            FanNotice::Unavailable => "Fan hardware is not available on this system.",
            FanNotice::ReadFailed => "Could not read the fan hardware.",
            FanNotice::WriteFailed => "Could not change the fan setting.",
            FanNotice::Unsupported => "This fan mode is not supported on this system.",
        }
        .into()
    }

    pub fn from_error(error: &FanError) -> Self {
        match error {
            FanError::Unavailable => FanNotice::Unavailable,
            FanError::Unsupported => FanNotice::Unsupported,
            FanError::Parse => FanNotice::ReadFailed,
            FanError::Io(_) => FanNotice::WriteFailed,
        }
    }
}

#[derive(Clone)]
struct GlobalFan(Entity<FanProvider>);

impl Global for GlobalFan {}

pub struct FanProvider {
    backend: Arc<dyn FanBackend>,
    capabilities: Capabilities,
    snapshot: Snapshot,
    mode: Mode,
    smart_curve: SmartCurve,
    smart_target: Target,
    manual_level: FanLevel,
    session_max: Celsius,
    failures: u8,
    failsafe: Failsafe,
    failsafe_engaged: bool,
    control_held: bool,
    log: VecDeque<LogEntry>,
    _poll: Option<Task<()>>,
}

impl FanProvider {
    pub fn init(cx: &mut App, smart_curve: SmartCurve) -> bool {
        let (backend, available): (Arc<dyn FanBackend>, bool) = match probe() {
            Ok(backend) => (Arc::from(backend), true),
            Err(_) => (Arc::new(UnavailableBackend), false),
        };
        install(backend.clone());
        let entity = cx.new(|cx| FanProvider::new(backend, smart_curve, cx));
        cx.set_global(GlobalFan(entity));
        available
    }

    pub fn global(cx: &App) -> Entity<Self> {
        cx.global::<GlobalFan>().0.clone()
    }

    fn new(backend: Arc<dyn FanBackend>, smart_curve: SmartCurve, cx: &mut Context<Self>) -> Self {
        let poll = start_polling(backend.clone(), cx);
        let mut this = Self::base(backend, smart_curve, Some(poll));
        this.read_once();
        this
    }

    #[cfg(test)]
    fn detached(backend: Arc<dyn FanBackend>) -> Self {
        let mut this = Self::base(backend, SmartCurve::default(), None);
        this.read_once();
        this
    }

    fn base(backend: Arc<dyn FanBackend>, smart_curve: SmartCurve, poll: Option<Task<()>>) -> Self {
        let capabilities = backend
            .capabilities()
            .unwrap_or_else(|_| Capabilities::unavailable());
        Self {
            backend,
            capabilities,
            snapshot: Snapshot {
                sensors: Vec::new(),
                fan: Rpm::default(),
            },
            mode: Mode::Smart,
            smart_curve,
            smart_target: Target::Level(FanLevel::new(4).unwrap_or_default()),
            manual_level: FanLevel::new(4).unwrap_or_default(),
            session_max: Celsius::new(0),
            failures: 0,
            failsafe: Failsafe::default_limits(),
            failsafe_engaged: false,
            control_held: false,
            log: VecDeque::new(),
            _poll: poll,
        }
    }

    pub fn snapshot(&self) -> &Snapshot {
        &self.snapshot
    }

    pub fn capabilities(&self) -> Capabilities {
        self.capabilities
    }

    pub fn mode(&self) -> Mode {
        self.mode
    }

    pub fn smart_level(&self) -> FanLevel {
        self.smart_target.level()
    }

    pub fn manual_level(&self) -> FanLevel {
        self.manual_level
    }

    pub fn session_max(&self) -> Celsius {
        self.session_max
    }

    pub fn log(&self) -> &VecDeque<LogEntry> {
        &self.log
    }

    pub fn clear_log(&mut self, cx: &mut Context<Self>) {
        self.log.clear();
        cx.notify();
    }

    pub fn current_level(&self) -> FanLevel {
        match self.mode {
            Mode::Manual => self.manual_level,
            Mode::Max => FanLevel::max(),
            Mode::Bios | Mode::Smart => self.smart_target.level(),
        }
    }

    pub fn hottest(&self) -> Option<Celsius> {
        self.snapshot
            .sensors
            .iter()
            .map(|sensor| sensor.temperature)
            .max()
    }

    pub fn set_mode(&mut self, mode: Mode, cx: &mut Context<Self>) -> Result<(), FanError> {
        let result = self.apply_mode(mode);
        cx.notify();
        result
    }

    fn apply_mode(&mut self, mode: Mode) -> Result<(), FanError> {
        match self.write_mode(mode) {
            Ok(()) => {
                self.mode = mode;
                self.control_held = mode != Mode::Bios;
                self.failsafe_engaged = false;
                self.push_log(LogSource::Smart, format!("Set mode to {}", mode.label()));
                Ok(())
            }
            Err(error) => {
                self.restore_previous();
                Err(error)
            }
        }
    }

    fn restore_previous(&mut self) {
        if self.write_mode(self.mode).is_ok() {
            self.push_log(
                LogSource::Fan,
                "Fan write failed · kept previous mode".to_owned(),
            );
            return;
        }
        self.backend.restore_safe();
        self.mode = Mode::Bios;
        self.control_held = false;
        self.push_log(
            LogSource::Fan,
            "Fan write failed · restored BIOS control".to_owned(),
        );
    }

    pub fn set_manual_level(
        &mut self,
        level: FanLevel,
        cx: &mut Context<Self>,
    ) -> Result<(), FanError> {
        let result = self.apply_manual_level(level);
        cx.notify();
        result
    }

    fn apply_manual_level(&mut self, level: FanLevel) -> Result<(), FanError> {
        self.manual_level = level;
        if self.mode == Mode::Manual && !self.failsafe_engaged {
            self.write_level(level)
        } else {
            Ok(())
        }
    }

    pub fn shutdown(&mut self) {
        self.backend.restore_safe();
    }

    fn read_once(&mut self) {
        self.drain_debug();
        match self.backend.read() {
            Ok(snapshot) => self.ingest(snapshot),
            Err(_) => self.push_log(
                LogSource::Fan,
                "Could not read the fan hardware.".to_owned(),
            ),
        }
    }

    fn handle_read(&mut self, result: Result<Snapshot, FanError>, cx: &mut Context<Self>) {
        self.drain_debug();
        self.apply_read(result);
        cx.notify();
    }

    fn apply_read(&mut self, result: Result<Snapshot, FanError>) {
        match result {
            Ok(snapshot) => {
                self.failures = 0;
                self.ingest(snapshot);
            }
            Err(_) => {
                self.failures = self.failures.saturating_add(1);
            }
        }
        self.evaluate_failsafe();
        self.apply_smart();
        self.resync();
    }

    fn desired_control(&self) -> FanControl {
        match self.mode {
            Mode::Bios => FanControl::Auto,
            Mode::Max => FanControl::FullSpeed,
            Mode::Manual => FanControl::Manual(self.manual_level),
            Mode::Smart => match self.smart_target {
                Target::Level(level) => FanControl::Manual(level),
                Target::FullSpeed => FanControl::FullSpeed,
            },
        }
    }

    fn resync(&mut self) {
        if !self.control_held || self.mode == Mode::Bios || self.failsafe_engaged {
            return;
        }
        match self.backend.control() {
            Ok(Some(actual)) if actual == self.desired_control() => {}
            Ok(Some(_)) => {
                if self.write_mode(self.mode).is_err() {
                    self.push_log(LogSource::Fan, "Fan re-assert failed".to_owned());
                }
            }
            Ok(None) | Err(_) => {}
        }
    }

    fn ingest(&mut self, snapshot: Snapshot) {
        self.snapshot = snapshot;
        if let Some(temperature) = self.hottest() {
            self.session_max = self.session_max.max(temperature);
        }
    }

    fn evaluate_failsafe(&mut self) {
        match self
            .failsafe
            .evaluate(self.hottest(), self.failures, self.failsafe_engaged)
        {
            Guard::ForceFullSpeed => self.engage_failsafe(),
            Guard::RevertToBios => self.revert_to_bios(),
            Guard::Hold => self.release_failsafe(),
        }
    }

    fn engage_failsafe(&mut self) {
        if self.failsafe_engaged || self.mode == Mode::Bios {
            return;
        }
        if self.backend.set_full_speed().is_ok() {
            self.failsafe_engaged = true;
            if let Some(temperature) = self.hottest() {
                self.push_log(
                    LogSource::Fan,
                    format!("Failsafe · {} °C · full speed", temperature.value()),
                );
            }
        } else {
            self.push_log(LogSource::Fan, "Failsafe write failed".to_owned());
        }
    }

    fn release_failsafe(&mut self) {
        if !self.failsafe_engaged {
            return;
        }
        self.failsafe_engaged = false;
        let mode = self.mode;
        if self.write_mode(mode).is_err() {
            self.push_log(LogSource::Fan, "Failsafe release failed".to_owned());
        }
        self.push_log(LogSource::Smart, "Failsafe released".to_owned());
    }

    fn revert_to_bios(&mut self) {
        if self.mode == Mode::Bios {
            return;
        }
        if self.mode == Mode::Max {
            if self.backend.set_full_speed().is_err() {
                self.push_log(LogSource::Fan, "Max re-assert failed".to_owned());
            }
            return;
        }
        let restored = self.backend.set_auto().is_ok();
        self.mode = Mode::Bios;
        self.control_held = false;
        self.failsafe_engaged = false;
        if restored {
            self.push_log(
                LogSource::Fan,
                "Read failures · restored BIOS control".to_owned(),
            );
        } else {
            self.push_log(LogSource::Fan, "BIOS restore failed".to_owned());
        }
    }

    fn apply_smart(&mut self) {
        if self.mode != Mode::Smart || self.failsafe_engaged {
            return;
        }
        let Some(temperature) = self.hottest() else {
            return;
        };
        let target = self.smart_curve.target_for(temperature, self.smart_target);
        if target == self.smart_target {
            return;
        }
        if self.write_target(target).is_ok() {
            self.smart_target = target;
            self.push_log(LogSource::Fan, target_log(target, temperature));
        } else {
            self.push_log(LogSource::Fan, "Smart write failed".to_owned());
        }
    }

    fn write_mode(&mut self, mode: Mode) -> Result<(), FanError> {
        match mode {
            Mode::Bios => self.backend.set_auto(),
            Mode::Smart => {
                let target = self.hottest().map_or(self.smart_target, |temperature| {
                    self.smart_curve.target_for(temperature, self.smart_target)
                });
                self.write_target(target)?;
                self.smart_target = target;
                Ok(())
            }
            Mode::Max => self.backend.set_full_speed(),
            Mode::Manual => self.write_level(self.manual_level),
        }
    }

    fn write_target(&self, target: Target) -> Result<(), FanError> {
        match target {
            Target::Level(level) => self.write_level(level),
            Target::FullSpeed => self.backend.set_full_speed(),
        }
    }

    fn write_level(&self, level: FanLevel) -> Result<(), FanError> {
        self.backend.set_level(level)
    }

    fn drain_debug(&mut self) {
        for message in crate::debug::drain() {
            self.push_log(LogSource::Debug, message);
        }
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

fn target_log(target: Target, temperature: Celsius) -> String {
    match target {
        Target::Level(level) => {
            format!("{} / Switch: {} °C", level.hex(), temperature.value())
        }
        Target::FullSpeed => format!("Max / Switch: {} °C", temperature.value()),
    }
}

fn start_polling(backend: Arc<dyn FanBackend>, cx: &mut Context<FanProvider>) -> Task<()> {
    cx.spawn(async move |this, cx| {
        loop {
            cx.background_executor().timer(POLL_INTERVAL).await;
            let backend = backend.clone();
            let result = cx
                .background_executor()
                .spawn(async move { backend.read() })
                .await;
            if this
                .update(cx, |provider, cx| provider.handle_read(result, cx))
                .is_err()
            {
                break;
            }
        }
    })
}

impl Drop for FanProvider {
    fn drop(&mut self) {
        self.backend.restore_safe();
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
    use std::sync::{Mutex, MutexGuard};

    use super::*;
    use crate::types::fan::{Rpm, Sensor};

    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    enum Call {
        Auto,
        Level(u8),
        FullSpeed,
        Restore,
    }

    #[derive(Default)]
    struct FakeBackend {
        calls: Mutex<Vec<Call>>,
        control: Mutex<Option<FanControl>>,
        fail_reads: bool,
        fail_levels: bool,
    }

    impl FakeBackend {
        fn failing_reads() -> Self {
            Self {
                fail_reads: true,
                ..Self::default()
            }
        }

        fn failing_levels() -> Self {
            Self {
                fail_levels: true,
                ..Self::default()
            }
        }

        fn inner(&self) -> MutexGuard<'_, Vec<Call>> {
            self.calls
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner)
        }

        fn last_call(&self) -> Option<Call> {
            self.inner().last().copied()
        }

        fn set_control(&self, control: FanControl) {
            *self
                .control
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner) = Some(control);
        }

        fn current_control(&self) -> Option<FanControl> {
            *self
                .control
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner)
        }
    }

    impl FanBackend for FakeBackend {
        fn capabilities(&self) -> Result<crate::services::fan::Capabilities, FanError> {
            Err(FanError::Unsupported)
        }

        fn read(&self) -> Result<Snapshot, FanError> {
            if self.fail_reads {
                return Err(FanError::Io(std::io::Error::other("fake read failure")));
            }
            Ok(Snapshot {
                sensors: Vec::new(),
                fan: Rpm::new(4800),
            })
        }

        fn control(&self) -> Result<Option<FanControl>, FanError> {
            Ok(self.current_control())
        }

        fn set_auto(&self) -> Result<(), FanError> {
            self.inner().push(Call::Auto);
            self.set_control(FanControl::Auto);
            Ok(())
        }

        fn set_level(&self, level: FanLevel) -> Result<(), FanError> {
            if self.fail_levels {
                return Err(FanError::Io(std::io::Error::other("fake level failure")));
            }
            self.inner().push(Call::Level(level.value()));
            self.set_control(FanControl::Manual(level));
            Ok(())
        }

        fn set_full_speed(&self) -> Result<(), FanError> {
            self.inner().push(Call::FullSpeed);
            self.set_control(FanControl::FullSpeed);
            Ok(())
        }

        fn restore_safe(&self) {
            self.inner().push(Call::Restore);
            self.set_control(FanControl::Auto);
        }
    }

    fn provider(backend: &Arc<FakeBackend>) -> FanProvider {
        FanProvider::detached(backend.clone())
    }

    fn snapshot(temperature: i16) -> Snapshot {
        Snapshot {
            sensors: vec![Sensor {
                index: 1,
                name: "cpu".into(),
                temperature: Celsius::new(temperature),
            }],
            fan: Rpm::new(4800),
        }
    }

    #[test]
    fn mode_switch_writes_matching_call() {
        let backend = Arc::new(FakeBackend::default());
        let mut fan = provider(&backend);

        fan.apply_mode(Mode::Manual).ok();
        assert_eq!(backend.last_call(), Some(Call::Level(4)));

        fan.apply_mode(Mode::Max).ok();
        assert_eq!(backend.last_call(), Some(Call::FullSpeed));

        fan.apply_mode(Mode::Bios).ok();
        assert_eq!(backend.last_call(), Some(Call::Auto));
    }

    #[test]
    fn session_max_only_grows() {
        let backend = Arc::new(FakeBackend::default());
        let mut fan = provider(&backend);

        fan.apply_read(Ok(snapshot(70)));
        fan.apply_read(Ok(snapshot(60)));
        assert_eq!(fan.session_max().value(), 70);

        fan.apply_read(Ok(snapshot(84)));
        assert_eq!(fan.session_max().value(), 84);
    }

    #[test]
    fn smart_uses_configured_curve() {
        let backend = Arc::new(FakeBackend::default());
        let curve = SmartCurve::new([40, 50, 60, 70, 80, 85, 90], Some(95))
            .unwrap_or_else(|| panic!("invalid test curve"));
        let mut fan = FanProvider::base(backend.clone(), curve, None);

        fan.apply_read(Ok(snapshot(86)));

        assert_eq!(backend.last_call(), Some(Call::Level(6)));
        assert_eq!(fan.smart_level().value(), 6);
    }

    #[test]
    fn smart_switches_to_full_speed_at_max_threshold() {
        let backend = Arc::new(FakeBackend::default());
        let curve = SmartCurve::new([40, 50, 60, 65, 70, 75, 78], Some(80))
            .unwrap_or_else(|| panic!("invalid test curve"));
        let mut fan = FanProvider::base(backend.clone(), curve, None);

        fan.apply_read(Ok(snapshot(82)));

        assert_eq!(backend.last_call(), Some(Call::FullSpeed));
        assert_eq!(fan.smart_level().value(), FanLevel::MAX);
    }

    #[test]
    fn smart_caps_at_level_7_when_max_is_off() {
        let backend = Arc::new(FakeBackend::default());
        let curve = SmartCurve::new([40, 50, 60, 65, 70, 75, 78], None)
            .unwrap_or_else(|| panic!("invalid test curve"));
        let mut fan = FanProvider::base(backend.clone(), curve, None);

        fan.apply_read(Ok(snapshot(82)));

        assert_eq!(backend.last_call(), Some(Call::Level(7)));
        assert_eq!(fan.smart_level().value(), FanLevel::MAX);
    }

    #[test]
    fn failsafe_overrides_smart() {
        let backend = Arc::new(FakeBackend::default());
        let mut fan = provider(&backend);

        fan.apply_read(Ok(snapshot(95)));
        assert_eq!(backend.last_call(), Some(Call::FullSpeed));
        assert_eq!(fan.mode(), Mode::Smart);
    }

    #[test]
    fn repeated_read_failures_restore_bios() {
        let backend = Arc::new(FakeBackend::failing_reads());
        let mut fan = provider(&backend);

        for _ in 0..3 {
            fan.apply_read(backend.read());
        }
        assert_eq!(fan.mode(), Mode::Bios);
        assert_eq!(backend.last_call(), Some(Call::Auto));
    }

    #[test]
    fn successful_read_resets_failure_count() {
        let backend = Arc::new(FakeBackend::default());
        let mut fan = provider(&backend);

        fan.apply_read(Err(FanError::Parse));
        fan.apply_read(Err(FanError::Parse));
        fan.apply_read(Ok(snapshot(60)));
        fan.apply_read(Err(FanError::Parse));
        fan.apply_read(Err(FanError::Parse));
        assert_eq!(fan.mode(), Mode::Smart);
    }

    #[test]
    fn quit_calls_restore_safe() {
        let backend = Arc::new(FakeBackend::default());
        let mut fan = provider(&backend);

        fan.shutdown();
        assert_eq!(backend.last_call(), Some(Call::Restore));
    }

    #[test]
    fn max_keeps_full_speed_after_read_failures() {
        let backend = Arc::new(FakeBackend::default());
        let mut fan = provider(&backend);

        fan.apply_mode(Mode::Max).ok();
        for _ in 0..3 {
            fan.apply_read(Err(FanError::Parse));
        }
        assert_eq!(fan.mode(), Mode::Max);
        assert_eq!(backend.last_call(), Some(Call::FullSpeed));
    }

    #[test]
    fn resync_reapplies_after_drift() {
        let backend = Arc::new(FakeBackend::default());
        let mut fan = provider(&backend);

        fan.apply_mode(Mode::Manual).ok();
        backend.set_control(FanControl::Auto);
        fan.apply_read(Ok(snapshot(40)));
        assert_eq!(backend.last_call(), Some(Call::Level(4)));
    }

    #[test]
    fn resync_skips_until_control_is_held() {
        let backend = Arc::new(FakeBackend::default());
        let mut fan = provider(&backend);

        backend.set_control(FanControl::Auto);
        fan.apply_read(Ok(snapshot(60)));
        assert_eq!(backend.last_call(), None);
    }

    #[test]
    fn failed_mode_keeps_previous() {
        let backend = Arc::new(FakeBackend::failing_levels());
        let mut fan = provider(&backend);

        fan.apply_mode(Mode::Max).ok();
        assert!(fan.apply_mode(Mode::Manual).is_err());
        assert_eq!(fan.mode(), Mode::Max);
        assert_eq!(backend.last_call(), Some(Call::FullSpeed));
    }

    #[test]
    fn log_keeps_last_ten_entries() {
        let backend = Arc::new(FakeBackend::default());
        let mut fan = provider(&backend);

        for index in 0..(LOG_CAPACITY + 3) {
            fan.push_log(LogSource::Fan, index.to_string());
        }

        let messages: Vec<String> = fan
            .log()
            .iter()
            .map(|entry| entry.message.to_string())
            .collect();
        assert_eq!(messages.len(), LOG_CAPACITY);
        assert_eq!(messages.first().map(String::as_str), Some("12"));
        assert_eq!(messages.last().map(String::as_str), Some("3"));
    }
}
