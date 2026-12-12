use std::fmt::Write as _;
use std::io;
use std::sync::atomic::{AtomicBool, AtomicU16, Ordering};
use std::sync::{Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant};

use crate::types::fan::{Celsius, FanLevel, Rpm, Sensor, Snapshot};

use super::{Capabilities, FanBackend, FanControl, FanError};

pub mod pawnio;

const CTRL_PORT: u16 = 0x1604;
const DATA_PORT: u16 = 0x1600;
const LAYOUTS: [(u16, u16); 2] = [(CTRL_PORT, DATA_PORT), (0x66, 0x62)];

const FLAG_OBF: u8 = 0x01;
const FLAG_IBF: u8 = 0x02;

const CMD_READ: u8 = 0x80;
const CMD_WRITE: u8 = 0x81;

const FAN: u8 = 0x2F;
const FAN_SWITCH: u8 = 0x31;
const FAN_SPEED: u8 = 0x84;

const FAN_SELECT_BIT: u8 = 0x01;

const FAN_AUTO: u8 = 0x80;
const FAN_FULL: u8 = 0x40;
const FAN_MANUAL_MASK: u8 = 0x07;

const MAX_RPM: u16 = 0x1FFF;
const INVALID_TEMP: u8 = 128;

const TIMEOUT: Duration = Duration::from_millis(1000);
const POLL: Duration = Duration::from_millis(1);
const DRAIN_LIMIT: usize = 4;
const FAN_READ_ATTEMPTS: usize = 6;
const FAN_RETRY_DELAY: Duration = Duration::from_millis(20);
const CPU_TEMP: u8 = 0x78;

const SENSOR_REGISTERS: [(u8, &str); 12] = [
    (0x78, "cpu"),
    (0x79, "aps"),
    (0x7A, "crd"),
    (0x7B, "gpu"),
    (0x7C, "bat"),
    (0x7D, "x7d"),
    (0x7E, "bat"),
    (0x7F, "x7f"),
    (0xC0, "bus"),
    (0xC1, "pci"),
    (0xC2, "pwr"),
    (0xC3, "xc3"),
];

pub trait PortIo: Send + Sync {
    fn read(&self, port: u16) -> Result<u8, FanError>;
    fn write(&self, port: u16, value: u8) -> Result<(), FanError>;

    fn allows(&self, _port: u16) -> bool {
        true
    }
}

pub struct EcController<P: PortIo> {
    io: P,
    ctrl_port: u16,
    data_port: u16,
    lock: Mutex<()>,
}

impl<P: PortIo> EcController<P> {
    pub fn new(io: P) -> Self {
        let candidates: Vec<(u16, u16)> = LAYOUTS
            .iter()
            .copied()
            .filter(|(ctrl, data)| io.allows(*ctrl) && io.allows(*data))
            .collect();
        let (ctrl_port, data_port) = candidates
            .first()
            .copied()
            .unwrap_or((CTRL_PORT, DATA_PORT));
        let mut ec = Self {
            io,
            ctrl_port,
            data_port,
            lock: Mutex::new(()),
        };
        if candidates.len() > 1 {
            ec.select_layout(&candidates);
        }
        ec
    }

    fn select_layout(&mut self, candidates: &[(u16, u16)]) {
        for (index, &(ctrl, data)) in candidates.iter().enumerate() {
            self.ctrl_port = ctrl;
            self.data_port = data;
            match self.layout_looks_valid() {
                Ok(()) => {
                    crate::debug_log!("ec: using ports ctrl 0x{ctrl:04X} data 0x{data:04X}");
                    return;
                }
                Err(error) => {
                    crate::debug_log!(
                        "ec: ports ctrl 0x{ctrl:04X} data 0x{data:04X} rejected: {error}"
                    );
                    if index == 0 {
                        self.log_diagnostics();
                    }
                }
            }
        }
        let (ctrl, data) = candidates[0];
        self.ctrl_port = ctrl;
        self.data_port = data;
        crate::debug_log!("ec: no layout looked valid, defaulting to ctrl 0x{ctrl:04X}");
    }

    fn log_diagnostics(&self) {
        let status = self.io.read(self.ctrl_port).map_or_else(
            |error| format!("error: {error}"),
            |value| format!("0x{value:02X}"),
        );
        crate::debug_log!("ec: status port 0x{:04X} = {status}", self.ctrl_port);
        for base in (0_u16..256).step_by(16) {
            let mut line = format!("ec: {base:02X}:");
            let mut failed = false;
            for offset in base..base + 16 {
                if let Ok(Ok(value)) = u8::try_from(offset).map(|register| self.read(register)) {
                    write!(line, " {value:02X}").ok();
                } else {
                    line.push_str(" ??");
                    failed = true;
                }
            }
            crate::debug_log!("{line}");
            if failed {
                break;
            }
        }
    }

    fn layout_looks_valid(&self) -> Result<(), FanError> {
        let raw = self.read(CPU_TEMP)?;
        if raw == 0 || raw >= INVALID_TEMP {
            crate::debug_log!("ec: probe read cpu temperature 0x{raw:02X}");
            return Err(FanError::Parse);
        }
        Ok(())
    }

    fn guard(&self) -> MutexGuard<'_, ()> {
        self.lock.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn wait_for(&self, mask: u8, set: bool) -> Result<(), FanError> {
        let deadline = Instant::now() + TIMEOUT;
        loop {
            let value = self.io.read(self.ctrl_port)?;
            if ((value & mask) != 0) == set {
                return Ok(());
            }
            if Instant::now() >= deadline {
                crate::debug_log!(
                    "ec: timeout port 0x{:04X} mask 0x{mask:02X} set={set}",
                    self.ctrl_port
                );
                return Err(FanError::Io(io::Error::new(
                    io::ErrorKind::TimedOut,
                    "embedded controller timeout",
                )));
            }
            std::thread::sleep(POLL);
        }
    }

    fn drain(&self) {
        for _ in 0..DRAIN_LIMIT {
            match self.io.read(self.ctrl_port) {
                Ok(status) if status & FLAG_OBF != 0 => {
                    let _ = self.io.read(self.data_port);
                }
                _ => return,
            }
        }
    }

    fn transaction<T>(&self, run: impl FnOnce() -> Result<T, FanError>) -> Result<T, FanError> {
        let _guard = self.guard();
        self.drain();
        let result = run();
        if result.is_err() {
            self.drain();
        }
        result
    }

    pub fn read(&self, offset: u8) -> Result<u8, FanError> {
        self.transaction(|| {
            self.wait_for(FLAG_IBF, false)?;
            self.io.write(self.ctrl_port, CMD_READ)?;
            self.wait_for(FLAG_IBF, false)?;
            self.io.write(self.data_port, offset)?;
            self.wait_for(FLAG_IBF, false)?;
            self.wait_for(FLAG_OBF, true)?;
            self.io.read(self.data_port)
        })
    }

    pub fn write(&self, offset: u8, value: u8) -> Result<(), FanError> {
        self.transaction(|| {
            self.wait_for(FLAG_IBF, false)?;
            self.io.write(self.ctrl_port, CMD_WRITE)?;
            self.wait_for(FLAG_IBF, false)?;
            self.io.write(self.data_port, offset)?;
            self.wait_for(FLAG_IBF, false)?;
            self.io.write(self.data_port, value)?;
            self.wait_for(FLAG_IBF, false)
        })
    }
}

fn decode_control(raw: u8) -> FanControl {
    if raw & FAN_AUTO != 0 {
        FanControl::Auto
    } else if raw & FAN_FULL != 0 {
        FanControl::FullSpeed
    } else {
        FanControl::Manual(FanLevel::new(raw & FAN_MANUAL_MASK).unwrap_or_default())
    }
}

pub struct WindowsBackend<P: PortIo> {
    ec: EcController<P>,
    last_fan: AtomicU16,
    fan_invalid: AtomicBool,
}

pub fn is_thinkpad() -> bool {
    pawnio::is_thinkpad()
}

impl<P: PortIo> WindowsBackend<P> {
    pub fn new(io: P) -> Self {
        Self {
            ec: EcController::new(io),
            last_fan: AtomicU16::new(0),
            fan_invalid: AtomicBool::new(false),
        }
    }

    fn select_first_fan(&self) -> Result<(), FanError> {
        let current = self.ec.read(FAN_SWITCH)?;
        let wanted = current & !FAN_SELECT_BIT;
        if wanted == current {
            return Ok(());
        }
        self.ec.write(FAN_SWITCH, wanted)
    }

    fn sample_fan(&self, high_first: bool) -> Result<Option<u16>, FanError> {
        let (low, high) = if high_first {
            let high = self.ec.read(FAN_SPEED + 1)?;
            let low = self.ec.read(FAN_SPEED)?;
            let confirm = self.ec.read(FAN_SPEED + 1)?;
            if high != confirm {
                return Ok(None);
            }
            (low, high)
        } else {
            let low = self.ec.read(FAN_SPEED)?;
            let high = self.ec.read(FAN_SPEED + 1)?;
            let confirm = self.ec.read(FAN_SPEED)?;
            if low != confirm {
                return Ok(None);
            }
            (low, high)
        };
        let raw = (u16::from(high) << 8) | u16::from(low);
        Ok((raw <= MAX_RPM).then_some(raw))
    }

    fn read_fan(&self) -> Result<(Rpm, bool), FanError> {
        self.select_first_fan()?;
        for attempt in 0..FAN_READ_ATTEMPTS {
            if let Some(raw) = self.sample_fan(attempt % 2 == 0)? {
                self.last_fan.store(raw, Ordering::Relaxed);
                self.fan_invalid.store(false, Ordering::Relaxed);
                return Ok((Rpm::new(raw), true));
            }
            if attempt + 1 < FAN_READ_ATTEMPTS {
                std::thread::sleep(FAN_RETRY_DELAY);
            }
        }
        if !self.fan_invalid.swap(true, Ordering::Relaxed) {
            crate::debug_log!("ec: fan speed not valid, keeping last value");
        }
        Ok((Rpm::new(self.last_fan.load(Ordering::Relaxed)), false))
    }

    fn read_sensors(&self) -> Result<Vec<Sensor>, FanError> {
        let mut sensors = Vec::with_capacity(SENSOR_REGISTERS.len());
        for (position, (address, name)) in SENSOR_REGISTERS.iter().enumerate() {
            let raw = match self.ec.read(*address) {
                Ok(raw) => raw,
                Err(error) if *address == CPU_TEMP => return Err(error),
                Err(_) => continue,
            };
            if raw == 0 || raw >= INVALID_TEMP {
                continue;
            }
            sensors.push(Sensor {
                index: u8::try_from(position + 1).unwrap_or(u8::MAX),
                name: (*name).into(),
                temperature: Celsius::new(i16::from(raw)),
            });
        }
        Ok(sensors)
    }
}

impl<P: PortIo> FanBackend for WindowsBackend<P> {
    fn capabilities(&self) -> Result<Capabilities, FanError> {
        Ok(Capabilities {
            fans: 1,
            sensors: u8::try_from(SENSOR_REGISTERS.len()).unwrap_or(u8::MAX),
            manual: true,
            auto: true,
            full_speed: true,
        })
    }

    fn read(&self) -> Result<Snapshot, FanError> {
        let sensors = self.read_sensors()?;
        let (fan, fan_valid) = self.read_fan()?;
        Ok(Snapshot {
            sensors,
            fan,
            fan_valid,
        })
    }

    fn control(&self) -> Result<Option<FanControl>, FanError> {
        Ok(Some(decode_control(self.ec.read(FAN)?)))
    }

    fn set_auto(&self) -> Result<(), FanError> {
        self.ec.write(FAN, FAN_AUTO)
    }

    fn set_level(&self, level: FanLevel) -> Result<(), FanError> {
        self.ec.write(FAN, level.value())
    }

    fn set_full_speed(&self) -> Result<(), FanError> {
        self.ec.write(FAN, FAN_FULL)
    }

    fn restore_safe(&self) {
        let _ = self.ec.write(FAN, FAN_AUTO);
    }
}

#[cfg(test)]
mod tests {
    use std::collections::VecDeque;
    use std::sync::Arc;

    use super::*;

    #[derive(Clone, Copy, PartialEq, Eq)]
    enum Stage {
        Idle,
        ReadAddress,
        WriteAddress,
        WriteData,
    }

    struct EcState {
        registers: [u8; 256],
        broken: [bool; 256],
        stage: Stage,
        address: u8,
        output: u8,
        output_ready: bool,
        fan_high_script: VecDeque<u8>,
    }

    #[derive(Clone)]
    struct FakeEc {
        state: Arc<Mutex<EcState>>,
        stuck: bool,
        failing: bool,
        live: (u16, u16),
    }

    impl FakeEc {
        fn new() -> Self {
            Self {
                state: Arc::new(Mutex::new(EcState {
                    registers: [0; 256],
                    broken: [false; 256],
                    stage: Stage::Idle,
                    address: 0,
                    output: 0,
                    output_ready: false,
                    fan_high_script: VecDeque::new(),
                })),
                stuck: false,
                failing: false,
                live: (CTRL_PORT, DATA_PORT),
            }
        }

        fn on_ports(ctrl: u16, data: u16) -> Self {
            Self {
                live: (ctrl, data),
                ..Self::new()
            }
        }

        fn stuck() -> Self {
            Self {
                stuck: true,
                ..Self::new()
            }
        }

        fn failing() -> Self {
            Self {
                failing: true,
                ..Self::new()
            }
        }

        fn leave_stale_output(&self, value: u8) {
            let mut state = self.inner();
            state.output = value;
            state.output_ready = true;
        }

        fn script_fan_high(&self, values: &[u8]) {
            self.inner().fan_high_script = values.iter().copied().collect();
        }

        fn inner(&self) -> MutexGuard<'_, EcState> {
            self.state.lock().unwrap_or_else(PoisonError::into_inner)
        }

        fn set(&self, address: u8, value: u8) {
            self.inner().registers[usize::from(address)] = value;
        }

        fn break_register(&self, address: u8) {
            self.inner().broken[usize::from(address)] = true;
        }

        fn get(&self, address: u8) -> u8 {
            self.inner().registers[usize::from(address)]
        }
    }

    fn fake_failure() -> FanError {
        FanError::Io(io::Error::other("fake port failure"))
    }

    impl PortIo for FakeEc {
        fn read(&self, port: u16) -> Result<u8, FanError> {
            if self.failing {
                return Err(fake_failure());
            }
            let mut state = self.inner();
            if port == self.live.0 {
                if self.stuck {
                    return Ok(FLAG_IBF);
                }
                return Ok(if state.output_ready { FLAG_OBF } else { 0 });
            }
            if port == self.live.1 {
                state.output_ready = false;
                return Ok(state.output);
            }
            if LAYOUTS.iter().any(|(ctrl, _)| *ctrl == port) {
                return Ok(FLAG_OBF);
            }
            Ok(u8::MAX)
        }

        fn write(&self, port: u16, value: u8) -> Result<(), FanError> {
            if self.failing {
                return Err(fake_failure());
            }
            let mut state = self.inner();
            if port != self.live.0 && port != self.live.1 {
                return Ok(());
            }
            if port == self.live.0 {
                state.stage = match value {
                    CMD_READ => Stage::ReadAddress,
                    CMD_WRITE => Stage::WriteAddress,
                    _ => state.stage,
                };
                return Ok(());
            }
            match state.stage {
                Stage::ReadAddress => {
                    state.address = value;
                    if state.broken[usize::from(value)] {
                        state.stage = Stage::Idle;
                        return Err(fake_failure());
                    }
                    state.output = if value == FAN_SPEED + 1 {
                        state
                            .fan_high_script
                            .pop_front()
                            .unwrap_or(state.registers[usize::from(value)])
                    } else {
                        state.registers[usize::from(value)]
                    };
                    state.output_ready = true;
                    state.stage = Stage::Idle;
                }
                Stage::WriteAddress => {
                    state.address = value;
                    state.stage = Stage::WriteData;
                }
                Stage::WriteData => {
                    let address = usize::from(state.address);
                    state.registers[address] = value;
                    state.stage = Stage::Idle;
                }
                Stage::Idle => {}
            }
            Ok(())
        }
    }

    fn backend(ec: &FakeEc) -> WindowsBackend<FakeEc> {
        WindowsBackend::new(ec.clone())
    }

    fn level(value: u8) -> FanLevel {
        FanLevel::new(value).unwrap_or_else(|| panic!("invalid test level"))
    }

    #[test]
    fn reads_fan_and_sensors() {
        let ec = FakeEc::new();
        ec.set(FAN_SPEED, 0x00);
        ec.set(FAN_SPEED + 1, 0x12);
        ec.set(0x78, 55);
        ec.set(0x79, INVALID_TEMP);

        let snapshot = backend(&ec).read().unwrap_or_else(|_| panic!("snapshot"));
        assert_eq!(snapshot.fan.value(), 0x1200);
        assert!(snapshot.fan_valid);
        assert_eq!(snapshot.sensors.len(), 1);
        assert_eq!(snapshot.sensors[0].name.as_ref(), "cpu");
        assert_eq!(snapshot.sensors[0].temperature.value(), 55);
    }

    #[test]
    fn failing_sensor_register_returns_partial_snapshot() {
        let ec = FakeEc::new();
        ec.set(CPU_TEMP, 55);
        ec.set(0x79, 48);
        ec.break_register(0x79);

        let snapshot = backend(&ec).read().unwrap_or_else(|_| panic!("snapshot"));
        assert_eq!(snapshot.sensors.len(), 1);
        assert_eq!(snapshot.sensors[0].name.as_ref(), "cpu");
        assert!(snapshot.fan_valid);
    }

    #[test]
    fn cpu_sensor_failure_aborts_snapshot() {
        let ec = FakeEc::new();
        ec.set(FAN_SPEED, 0x34);
        ec.set(FAN_SPEED + 1, 0x12);
        ec.break_register(CPU_TEMP);

        assert!(matches!(backend(&ec).read(), Err(FanError::Io(_))));
    }

    #[test]
    fn torn_fan_read_is_retried() {
        let ec = FakeEc::new();
        ec.set(FAN_SPEED, 0x00);
        ec.script_fan_high(&[0x00, 0x01, 0x01, 0x01]);

        let snapshot = backend(&ec).read().unwrap_or_else(|_| panic!("snapshot"));
        assert_eq!(snapshot.fan.value(), 0x0100);
    }

    #[test]
    fn invalid_fan_bytes_keep_last_value() {
        let ec = FakeEc::new();
        ec.set(CPU_TEMP, 55);
        ec.set(FAN_SPEED, 0x34);
        ec.set(FAN_SPEED + 1, 0x12);
        let backend = backend(&ec);
        assert_eq!(backend.read().map(|s| s.fan.value()).ok(), Some(0x1234));

        ec.script_fan_high(&[0xFF; 12]);
        let snapshot = backend.read().unwrap_or_else(|_| panic!("snapshot"));
        assert_eq!(snapshot.fan.value(), 0x1234);
        assert!(!snapshot.fan_valid);
    }

    #[test]
    fn transient_ff_fan_bytes_are_retried() {
        let ec = FakeEc::new();
        ec.set(CPU_TEMP, 55);
        ec.set(FAN_SPEED, 0x3E);
        ec.script_fan_high(&[0xFF, 0xFF, 0x13]);

        let snapshot = backend(&ec).read().unwrap_or_else(|_| panic!("snapshot"));
        assert_eq!(snapshot.fan.value(), 0x133E);
    }

    #[test]
    fn stale_output_byte_is_drained() {
        let ec = FakeEc::new();
        ec.set(0x78, 55);
        ec.leave_stale_output(0xAA);

        let snapshot = backend(&ec).read().unwrap_or_else(|_| panic!("snapshot"));
        assert_eq!(snapshot.sensors[0].temperature.value(), 55);
    }

    #[test]
    fn failed_port_io_is_an_error() {
        let ec = FakeEc::failing();
        let backend = backend(&ec);

        assert!(matches!(backend.read(), Err(FanError::Io(_))));
        assert!(backend.set_full_speed().is_err());
    }

    #[test]
    fn falls_back_to_acpi_ports_when_thinkpad_ports_read_ff() {
        let ec = FakeEc::on_ports(0x66, 0x62);
        ec.set(FAN_SPEED, 0x00);
        ec.set(FAN_SPEED + 1, 0x12);
        ec.set(0x78, 55);

        let snapshot = backend(&ec).read().unwrap_or_else(|_| panic!("snapshot"));
        assert_eq!(snapshot.fan.value(), 0x1200);
        assert_eq!(snapshot.sensors[0].temperature.value(), 55);
    }

    #[test]
    fn prefers_thinkpad_ports_when_they_work() {
        let ec = FakeEc::new();
        ec.set(CPU_TEMP, 55);
        ec.set(FAN_SPEED + 1, 0x0A);

        let snapshot = backend(&ec).read().unwrap_or_else(|_| panic!("snapshot"));
        assert_eq!(snapshot.fan.value(), 0x0A00);
    }

    #[test]
    fn invalid_fan_speed_is_not_fatal() {
        let ec = FakeEc::new();
        ec.set(FAN_SPEED, 0xFF);
        ec.set(FAN_SPEED + 1, 0xFF);
        ec.set(CPU_TEMP, 55);

        let snapshot = backend(&ec).read().unwrap_or_else(|_| panic!("snapshot"));
        assert_eq!(snapshot.fan.value(), 0);
        assert!(!snapshot.fan_valid);
        assert_eq!(snapshot.sensors.len(), 1);
    }

    #[test]
    fn selects_first_fan_before_reading_speed() {
        let ec = FakeEc::new();
        ec.set(FAN_SWITCH, 0x81);
        ec.set(CPU_TEMP, 55);
        ec.set(FAN_SPEED, 0x34);
        ec.set(FAN_SPEED + 1, 0x12);

        let snapshot = backend(&ec).read().unwrap_or_else(|_| panic!("snapshot"));
        assert_eq!(ec.get(FAN_SWITCH), 0x80);
        assert_eq!(snapshot.fan.value(), 0x1234);
    }

    #[test]
    fn keeps_fan_switch_bits_when_first_fan_already_selected() {
        let ec = FakeEc::new();
        ec.set(FAN_SWITCH, 0x80);
        ec.set(CPU_TEMP, 55);
        ec.set(FAN_SPEED, 0x34);
        ec.set(FAN_SPEED + 1, 0x12);

        let snapshot = backend(&ec).read().unwrap_or_else(|_| panic!("snapshot"));
        assert_eq!(ec.get(FAN_SWITCH), 0x80);
        assert_eq!(snapshot.fan.value(), 0x1234);
    }

    #[test]
    fn writes_fan_control_values() {
        let ec = FakeEc::new();
        let backend = backend(&ec);

        backend
            .set_level(level(5))
            .unwrap_or_else(|_| panic!("level"));
        assert_eq!(ec.get(FAN), 5);

        backend.set_full_speed().unwrap_or_else(|_| panic!("full"));
        assert_eq!(ec.get(FAN), FAN_FULL);

        backend.set_auto().unwrap_or_else(|_| panic!("auto"));
        assert_eq!(ec.get(FAN), FAN_AUTO);
    }

    #[test]
    fn control_decodes_register_value() {
        let ec = FakeEc::new();
        let backend = backend(&ec);

        ec.set(FAN, FAN_AUTO);
        assert_eq!(backend.control().ok().flatten(), Some(FanControl::Auto));

        ec.set(FAN, FAN_FULL);
        assert_eq!(
            backend.control().ok().flatten(),
            Some(FanControl::FullSpeed)
        );

        ec.set(FAN, 0x84);
        assert_eq!(backend.control().ok().flatten(), Some(FanControl::Auto));

        ec.set(FAN, 0x47);
        assert_eq!(
            backend.control().ok().flatten(),
            Some(FanControl::FullSpeed)
        );

        ec.set(FAN, 3);
        assert_eq!(
            backend.control().ok().flatten(),
            Some(FanControl::Manual(level(3)))
        );
    }

    #[test]
    fn restore_safe_writes_auto() {
        let ec = FakeEc::new();
        backend(&ec).restore_safe();
        assert_eq!(ec.get(FAN), FAN_AUTO);
    }

    #[test]
    fn stuck_buffer_flag_times_out() {
        let ec = FakeEc::stuck();
        assert!(matches!(backend(&ec).read(), Err(FanError::Io(_))));
    }
}
