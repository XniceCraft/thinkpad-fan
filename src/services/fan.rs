use std::io;
use std::sync::{Arc, OnceLock};

use crate::types::fan::{FanLevel, Mode, Snapshot};

#[cfg(any(target_os = "linux", test))]
mod linux;
#[cfg(windows)]
mod windows;

#[derive(Debug, thiserror::Error)]
pub enum FanError {
    #[error("fan backend unavailable")]
    Unavailable,
    #[error("operation not supported by the device")]
    Unsupported,
    #[error("device reported an unexpected value")]
    Parse,
    #[error("device access failed")]
    Io(#[from] io::Error),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FanControl {
    Auto,
    FullSpeed,
    Manual(FanLevel),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Capabilities {
    pub fans: u8,
    pub sensors: u8,
    pub manual: bool,
    pub auto: bool,
    pub full_speed: bool,
}

impl Capabilities {
    pub const fn unavailable() -> Self {
        Self {
            fans: 0,
            sensors: 0,
            manual: false,
            auto: false,
            full_speed: false,
        }
    }

    pub fn supports(self, mode: Mode) -> bool {
        match mode {
            Mode::Bios => self.auto,
            Mode::Smart | Mode::Manual => self.manual,
            Mode::Max => self.full_speed,
        }
    }
}

pub trait FanBackend: Send + Sync {
    fn capabilities(&self) -> Result<Capabilities, FanError>;
    fn read(&self) -> Result<Snapshot, FanError>;
    fn control(&self) -> Result<Option<FanControl>, FanError> {
        Ok(None)
    }
    fn set_auto(&self) -> Result<(), FanError>;
    fn set_level(&self, level: FanLevel) -> Result<(), FanError>;
    fn set_full_speed(&self) -> Result<(), FanError>;
    fn restore_safe(&self);
}

pub struct UnavailableBackend;

impl FanBackend for UnavailableBackend {
    fn capabilities(&self) -> Result<Capabilities, FanError> {
        Err(FanError::Unavailable)
    }

    fn read(&self) -> Result<Snapshot, FanError> {
        Err(FanError::Unavailable)
    }

    fn set_auto(&self) -> Result<(), FanError> {
        Err(FanError::Unavailable)
    }

    fn set_level(&self, _level: FanLevel) -> Result<(), FanError> {
        Err(FanError::Unavailable)
    }

    fn set_full_speed(&self) -> Result<(), FanError> {
        Err(FanError::Unavailable)
    }

    fn restore_safe(&self) {}
}

#[cfg(target_os = "linux")]
pub fn probe() -> Result<Box<dyn FanBackend>, FanError> {
    match linux::remote::RemoteBackend::connect() {
        Ok(backend) => {
            backend.capabilities()?;
            Ok(Box::new(backend))
        }
        Err(_) => Ok(Box::new(linux::LinuxBackend::new("/sys")?)),
    }
}

#[cfg(target_os = "linux")]
pub fn serve() -> Result<(), FanError> {
    linux::serve()
}

#[cfg(windows)]
pub fn probe() -> Result<Box<dyn FanBackend>, FanError> {
    crate::debug_log!("probe: opening PawnIO backend");
    let port = match windows::pawnio::PawnIo::open() {
        Ok(port) => port,
        Err(error) => {
            crate::debug_log!("probe: PawnIO open failed: {error}");
            return Err(error);
        }
    };
    let backend = windows::WindowsBackend::new(port);
    if let Err(error) = backend.read() {
        crate::debug_log!("probe: initial EC read failed: {error}");
        return Err(error);
    }
    crate::debug_log!("probe: Windows backend ready");
    Ok(Box::new(backend))
}

#[cfg(windows)]
pub fn is_thinkpad() -> bool {
    windows::is_thinkpad()
}

#[cfg(target_os = "linux")]
pub fn is_thinkpad() -> bool {
    linux::is_thinkpad(std::path::Path::new("/sys"))
}

#[cfg(not(any(target_os = "linux", windows)))]
pub fn is_thinkpad() -> bool {
    false
}

#[cfg(not(any(target_os = "linux", windows)))]
pub fn probe() -> Result<Box<dyn FanBackend>, FanError> {
    Err(FanError::Unavailable)
}

static ACTIVE: OnceLock<Arc<dyn FanBackend>> = OnceLock::new();

pub fn install(backend: Arc<dyn FanBackend>) {
    let _ = ACTIVE.set(backend);
}

pub fn restore_safe() {
    if let Some(backend) = ACTIVE.get() {
        backend.restore_safe();
    }
}
