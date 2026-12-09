use std::io;
use std::sync::{Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant};

use crate::types::fan::{Celsius, FanLevel, Rpm, Sensor, Snapshot};

use super::{Capabilities, FanBackend, FanError};

pub mod pawnio;

const CTRL_PORT: u16 = 0x1604;
const DATA_PORT: u16 = 0x1600;
const LAYOUTS: [(u16, u16); 2] = [(CTRL_PORT, DATA_PORT), (0x66, 0x62)];

const FLAG_OBF: u8 = 0x01;
const FLAG_IBF: u8 = 0x02;

const CMD_READ: u8 = 0x80;
const CMD_WRITE: u8 = 0x81;

const FAN: u8 = 0x2F;
const FAN_SPEED: u8 = 0x84;

const FAN_AUTO: u8 = 0x80;
const FAN_FULL: u8 = 0x40;

const MAX_RPM: u16 = 0x1FFF;
const INVALID_TEMP: u8 = 128;

const TIMEOUT: Duration = Duration::from_millis(1000);
const POLL: Duration = Duration::from_millis(1);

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
    fn read(&self, port: u16) -> u8;
    fn write(&self, port: u16, value: u8);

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
        let (ctrl_port, data_port) = LAYOUTS
            .iter()
            .copied()
            .find(|(ctrl, _)| io.allows(*ctrl))
            .unwrap_or((CTRL_PORT, DATA_PORT));
        Self {
            io,
            ctrl_port,
            data_port,
            lock: Mutex::new(()),
        }
    }

    fn guard(&self) -> MutexGuard<'_, ()> {
        self.lock.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn wait_for(&self, mask: u8, set: bool) -> Result<(), FanError> {
        let deadline = Instant::now() + TIMEOUT;
        loop {
            let value = self.io.read(self.ctrl_port);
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

    pub fn read(&self, offset: u8) -> Result<u8, FanError> {
        let _guard = self.guard();
        self.wait_for(FLAG_IBF | FLAG_OBF, false)?;
        self.io.write(self.ctrl_port, CMD_READ);
        self.wait_for(FLAG_IBF, false)?;
        self.io.write(self.data_port, offset);
        self.wait_for(FLAG_IBF, false)?;
        self.wait_for(FLAG_OBF, true)?;
        Ok(self.io.read(self.data_port))
    }

    pub fn write(&self, offset: u8, value: u8) -> Result<(), FanError> {
        let _guard = self.guard();
        self.wait_for(FLAG_IBF | FLAG_OBF, false)?;
        self.io.write(self.ctrl_port, CMD_WRITE);
        self.wait_for(FLAG_IBF, false)?;
        self.io.write(self.data_port, offset);
        self.wait_for(FLAG_IBF, false)?;
        self.io.write(self.data_port, value);
        self.wait_for(FLAG_IBF, false)?;
        Ok(())
    }
}

pub struct WindowsBackend<P: PortIo> {
    ec: EcController<P>,
}

impl<P: PortIo> WindowsBackend<P> {
    pub fn new(io: P) -> Self {
        Self {
            ec: EcController::new(io),
        }
    }

    fn read_fan(&self) -> Result<Rpm, FanError> {
        let low = self.ec.read(FAN_SPEED)?;
        let high = self.ec.read(FAN_SPEED + 1)?;
        let raw = u16::from(high) << 8 | u16::from(low);
        if raw > MAX_RPM {
            crate::debug_log!("ec: invalid fan speed 0x{raw:04X}");
            return Err(FanError::Parse);
        }
        Ok(Rpm::new(raw))
    }

    fn read_sensors(&self) -> Result<Vec<Sensor>, FanError> {
        let mut sensors = Vec::with_capacity(SENSOR_REGISTERS.len());
        for (position, (address, name)) in SENSOR_REGISTERS.iter().enumerate() {
            let raw = self.ec.read(*address)?;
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
        Ok(Snapshot {
            sensors: self.read_sensors()?,
            fan: self.read_fan()?,
        })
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
        stage: Stage,
        address: u8,
        output: u8,
        output_ready: bool,
    }

    #[derive(Clone)]
    struct FakeEc {
        state: Arc<Mutex<EcState>>,
        stuck: bool,
    }

    impl FakeEc {
        fn new() -> Self {
            Self {
                state: Arc::new(Mutex::new(EcState {
                    registers: [0; 256],
                    stage: Stage::Idle,
                    address: 0,
                    output: 0,
                    output_ready: false,
                })),
                stuck: false,
            }
        }

        fn stuck() -> Self {
            Self {
                stuck: true,
                ..Self::new()
            }
        }

        fn inner(&self) -> MutexGuard<'_, EcState> {
            self.state.lock().unwrap_or_else(PoisonError::into_inner)
        }

        fn set(&self, address: u8, value: u8) {
            self.inner().registers[usize::from(address)] = value;
        }

        fn get(&self, address: u8) -> u8 {
            self.inner().registers[usize::from(address)]
        }
    }

    impl PortIo for FakeEc {
        fn read(&self, port: u16) -> u8 {
            let mut state = self.inner();
            if port == CTRL_PORT {
                if self.stuck {
                    return FLAG_IBF;
                }
                return if state.output_ready { FLAG_OBF } else { 0 };
            }
            state.output_ready = false;
            state.output
        }

        fn write(&self, port: u16, value: u8) {
            let mut state = self.inner();
            if port == CTRL_PORT {
                state.stage = match value {
                    CMD_READ => Stage::ReadAddress,
                    CMD_WRITE => Stage::WriteAddress,
                    _ => state.stage,
                };
                return;
            }
            match state.stage {
                Stage::ReadAddress => {
                    state.address = value;
                    state.output = state.registers[usize::from(value)];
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
        assert_eq!(snapshot.sensors.len(), 1);
        assert_eq!(snapshot.sensors[0].name.as_ref(), "cpu");
        assert_eq!(snapshot.sensors[0].temperature.value(), 55);
    }

    #[test]
    fn invalid_fan_speed_is_rejected() {
        let ec = FakeEc::new();
        ec.set(FAN_SPEED, 0xFF);
        ec.set(FAN_SPEED + 1, 0xFF);

        assert!(matches!(backend(&ec).read(), Err(FanError::Parse)));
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
