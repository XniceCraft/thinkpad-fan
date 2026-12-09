#![allow(unsafe_code)]

use std::ptr::{null, null_mut};

use windows_sys::Win32::Foundation::{
    CloseHandle, GENERIC_READ, GENERIC_WRITE, GetLastError, HANDLE, INVALID_HANDLE_VALUE,
};
use windows_sys::Win32::Storage::FileSystem::{
    CreateFileW, FILE_SHARE_READ, FILE_SHARE_WRITE, OPEN_EXISTING,
};
use windows_sys::Win32::System::IO::DeviceIoControl;
use windows_sys::Win32::System::Registry::{
    HKEY, HKEY_LOCAL_MACHINE, KEY_READ, KEY_SET_VALUE, REG_SZ, RegCloseKey, RegOpenKeyExW,
    RegQueryValueExW, RegSetValueExW,
};
use windows_sys::Win32::System::Services::{
    CloseServiceHandle, OpenSCManagerW, OpenServiceW, SC_MANAGER_CONNECT, SERVICE_START,
    StartServiceW,
};

use super::PortIo;
use crate::services::fan::FanError;

const DEVICE_TYPE: u32 = 41_394;
const METHOD_BUFFERED: u32 = 0;
const FILE_ANY_ACCESS: u32 = 0;
const FN_NAME_LENGTH: usize = 32;

const fn ctl_code(function: u32) -> u32 {
    (DEVICE_TYPE << 16) | (FILE_ANY_ACCESS << 14) | (function << 2) | METHOD_BUFFERED
}

const IOCTL_LOAD_BINARY: u32 = ctl_code(0x821);
const IOCTL_EXECUTE: u32 = ctl_code(0x841);
const IOCTL_VERSION: u32 = ctl_code(0x861);

const READ_FN: &str = "ioctl_pio_read";
const WRITE_FN: &str = "ioctl_pio_write";
const DEVICE_PATHS: [&str; 2] = ["\\\\.\\GLOBALROOT\\Device\\PawnIO", "\\\\.\\PawnIO"];
const SERVICENAME: &str = "PawnIO";

const BIOS_KEY: &str = "HARDWARE\\DESCRIPTION\\System\\BIOS";
const MANUFACTURER_VALUE: &str = "SystemManufacturer";
const FAMILY_VALUE: &str = "SystemFamily";
const VERSION_VALUE: &str = "SystemVersion";
const PRODUCT_VALUE: &str = "SystemProductName";
const MANUFACTURER: &str = "LENOVO";
const THINKPAD_PREFIX: &str = "ThinkPad";

type PortPredicate = fn(u16) -> bool;

struct ModuleSpec {
    name: &'static str,
    bytes: &'static [u8],
    status_port: u16,
    covers: PortPredicate,
    thinkpad_gate: bool,
}

const fn thinkpad_covers(port: u16) -> bool {
    port >= 0x1600 && port <= 0x161F
}

const fn acpi_covers(port: u16) -> bool {
    port == 0x62 || port == 0x66
}

const THINKPAD_EC: ModuleSpec = ModuleSpec {
    name: "LpcThinkpadEC",
    bytes: include_bytes!("../../../../assets/LpcThinkpadEC.bin"),
    status_port: 0x1604,
    covers: thinkpad_covers,
    thinkpad_gate: true,
};

const ACPI_EC: ModuleSpec = ModuleSpec {
    name: "LpcACPIEC",
    bytes: include_bytes!("../../../../assets/LpcACPIEC.bin"),
    status_port: 0x66,
    covers: acpi_covers,
    thinkpad_gate: false,
};

const MODULES: [&ModuleSpec; 2] = [&THINKPAD_EC, &ACPI_EC];

pub struct PawnIo {
    modules: Vec<LoadedModule>,
}

impl PawnIo {
    pub fn open() -> Result<Self, FanError> {
        if !is_thinkpad() {
            crate::debug_log!("pawnio: not a Lenovo ThinkPad, refusing to open EC");
            return Err(FanError::Unavailable);
        }
        log_version();

        let mut modules = Self::load_available();
        if modules.is_empty() {
            crate::debug_log!("pawnio: no module loaded, starting driver service");
            unsafe { start_driver() };
            modules = Self::load_available();
        }
        if modules.is_empty() {
            crate::debug_log!("pawnio: no PawnIO module could be loaded");
            return Err(FanError::Unavailable);
        }
        Ok(Self { modules })
    }

    fn load_available() -> Vec<LoadedModule> {
        MODULES
            .iter()
            .filter_map(|spec| match LoadedModule::load(spec) {
                Ok(module) => {
                    crate::debug_log!("pawnio: loaded {}", spec.name);
                    Some(module)
                }
                Err(error) => {
                    crate::debug_log!("pawnio: {} refused: {error}", spec.name);
                    None
                }
            })
            .collect()
    }

    fn module_for(&self, port: u16) -> Option<&LoadedModule> {
        self.modules
            .iter()
            .find(|module| (module.spec.covers)(port))
    }
}

impl PortIo for PawnIo {
    fn read(&self, port: u16) -> Result<u8, FanError> {
        self.module_for(port)
            .ok_or(FanError::Unavailable)?
            .read_port(port)
    }

    fn write(&self, port: u16, value: u8) -> Result<(), FanError> {
        self.module_for(port)
            .ok_or(FanError::Unavailable)?
            .write_port(port, value)
    }

    fn allows(&self, port: u16) -> bool {
        self.module_for(port).is_some()
    }
}

struct LoadedModule {
    device: HANDLE,
    spec: &'static ModuleSpec,
}

impl LoadedModule {
    fn load(spec: &'static ModuleSpec) -> Result<Self, FanError> {
        let device = unsafe { open_device_handle() }?;
        let module = Self { device, spec };
        let _bios_override = if spec.thinkpad_gate {
            BiosOverride::apply()
        } else {
            None
        };
        module.load_blob()?;
        module.read_port(spec.status_port)?;
        Ok(module)
    }

    fn load_blob(&self) -> Result<(), FanError> {
        let mut written = 0_u32;
        let ok = unsafe {
            DeviceIoControl(
                self.device,
                IOCTL_LOAD_BINARY,
                self.spec.bytes.as_ptr().cast(),
                u32::try_from(self.spec.bytes.len()).unwrap_or(u32::MAX),
                null_mut(),
                0,
                &raw mut written,
                null_mut(),
            )
        };
        if ok == 0 {
            let code = unsafe { GetLastError() };
            crate::debug_log!(
                "pawnio: {} LOAD_BINARY failed, GetLastError=0x{code:08X}",
                self.spec.name
            );
            return Err(FanError::Unavailable);
        }
        Ok(())
    }

    fn execute(&self, name: &str, input: &[u64], output: &mut [u64]) -> Result<usize, FanError> {
        if name.len() >= FN_NAME_LENGTH {
            return Err(FanError::Unsupported);
        }
        let mut buffer = vec![0_u8; FN_NAME_LENGTH + size_of_val(input)];
        buffer[..name.len()].copy_from_slice(name.as_bytes());
        for (index, value) in input.iter().enumerate() {
            let offset = FN_NAME_LENGTH + index * size_of::<u64>();
            buffer[offset..offset + size_of::<u64>()].copy_from_slice(&value.to_le_bytes());
        }
        let mut written = 0_u32;
        let ok = unsafe {
            DeviceIoControl(
                self.device,
                IOCTL_EXECUTE,
                buffer.as_ptr().cast(),
                u32::try_from(buffer.len()).unwrap_or(u32::MAX),
                output.as_mut_ptr().cast(),
                u32::try_from(size_of_val(output)).unwrap_or(u32::MAX),
                &raw mut written,
                null_mut(),
            )
        };
        if ok == 0 {
            let code = unsafe { GetLastError() };
            crate::debug_log!(
                "pawnio: {} EXECUTE {name} failed, GetLastError=0x{code:08X}",
                self.spec.name
            );
            return Err(FanError::Unavailable);
        }
        Ok(usize::try_from(written).unwrap_or(0) / size_of::<u64>())
    }

    fn read_port(&self, port: u16) -> Result<u8, FanError> {
        let mut output = [0_u64];
        let written = self.execute(READ_FN, &[u64::from(port)], &mut output)?;
        if written != 1 {
            return Err(FanError::Parse);
        }
        Ok(output[0].to_le_bytes()[0])
    }

    fn write_port(&self, port: u16, value: u8) -> Result<(), FanError> {
        self.execute(WRITE_FN, &[u64::from(port), u64::from(value)], &mut [])?;
        Ok(())
    }
}

impl Drop for LoadedModule {
    fn drop(&mut self) {
        unsafe { CloseHandle(self.device) };
    }
}

unsafe impl Send for LoadedModule {}
unsafe impl Sync for LoadedModule {}

fn log_version() {
    let Ok(device) = (unsafe { open_device_handle() }) else {
        crate::debug_log!("pawnio: device not reachable");
        return;
    };
    let mut version = 0_u32;
    let mut written = 0_u32;
    let ok = unsafe {
        DeviceIoControl(
            device,
            IOCTL_VERSION,
            null(),
            0,
            (&raw mut version).cast(),
            u32::try_from(size_of::<u32>()).unwrap_or(4),
            &raw mut written,
            null_mut(),
        )
    };
    unsafe { CloseHandle(device) };
    if ok == 0 {
        let code = unsafe { GetLastError() };
        crate::debug_log!("pawnio: version query failed, GetLastError=0x{code:08X}");
        return;
    }
    crate::debug_log!(
        "pawnio: driver version {}.{}.{}",
        (version >> 16) & 0xFFFF,
        (version >> 8) & 0xFF,
        version & 0xFF
    );
}

unsafe fn open_device_handle() -> Result<HANDLE, FanError> {
    for path in DEVICE_PATHS {
        let wide = to_wide(path);
        let handle = unsafe {
            CreateFileW(
                wide.as_ptr(),
                GENERIC_READ | GENERIC_WRITE,
                FILE_SHARE_READ | FILE_SHARE_WRITE,
                null(),
                OPEN_EXISTING,
                0,
                null_mut(),
            )
        };
        if handle != INVALID_HANDLE_VALUE {
            crate::debug_log!("pawnio: CreateFileW ok for {path}");
            return Ok(handle);
        }
        let code = unsafe { GetLastError() };
        crate::debug_log!("pawnio: CreateFileW {path} failed, GetLastError=0x{code:08X}");
    }
    Err(FanError::Unavailable)
}

unsafe fn start_driver() {
    let manager = unsafe { OpenSCManagerW(null(), null(), SC_MANAGER_CONNECT) };
    if manager.is_null() {
        return;
    }
    let name = to_wide(SERVICENAME);
    let service = unsafe { OpenServiceW(manager, name.as_ptr(), SERVICE_START) };
    if !service.is_null() {
        unsafe { StartServiceW(service, 0, null()) };
        unsafe { CloseServiceHandle(service) };
    }
    unsafe { CloseServiceHandle(manager) };
}

fn to_wide(text: &str) -> Vec<u16> {
    text.encode_utf16().chain(std::iter::once(0)).collect()
}

struct BiosOverride {
    key: HKEY,
    name: &'static str,
    original: Vec<u16>,
}

impl BiosOverride {
    fn apply() -> Option<Self> {
        let key = open_bios_key(KEY_READ | KEY_SET_VALUE)?;
        let is_lenovo = read_sz(key, MANUFACTURER_VALUE)
            .is_some_and(|units| starts_with_ignore_case(&units, MANUFACTURER));
        if !is_lenovo {
            unsafe { RegCloseKey(key) };
            return None;
        }
        for name in [FAMILY_VALUE, VERSION_VALUE] {
            let Some(original) = read_sz(key, name) else {
                continue;
            };
            if starts_with(&original, THINKPAD_PREFIX)
                || !starts_with_ignore_case(&original, THINKPAD_PREFIX)
            {
                continue;
            }
            let mut corrected = original.clone();
            let prefix: Vec<u16> = THINKPAD_PREFIX.encode_utf16().collect();
            corrected[..prefix.len()].copy_from_slice(&prefix);
            if write_sz(key, name, &corrected) {
                crate::debug_log!("pawnio: normalized BIOS {name} for ThinkPad module gate");
                return Some(Self {
                    key,
                    name,
                    original,
                });
            }
        }
        unsafe { RegCloseKey(key) };
        None
    }
}

impl Drop for BiosOverride {
    fn drop(&mut self) {
        write_sz(self.key, self.name, &self.original);
        unsafe { RegCloseKey(self.key) };
    }
}

fn is_thinkpad() -> bool {
    let Some(key) = open_bios_key(KEY_READ) else {
        return false;
    };
    let manufacturer = read_sz(key, MANUFACTURER_VALUE);
    let family = read_sz(key, FAMILY_VALUE);
    let version = read_sz(key, VERSION_VALUE);
    let product = read_sz(key, PRODUCT_VALUE);
    unsafe { RegCloseKey(key) };
    crate::debug_log!(
        "pawnio: BIOS manufacturer={} family={} version={} product={}",
        lossy(manufacturer.as_deref()),
        lossy(family.as_deref()),
        lossy(version.as_deref()),
        lossy(product.as_deref())
    );
    identity_is_thinkpad(
        manufacturer.as_deref(),
        &[family.as_deref(), version.as_deref()],
    )
}

fn lossy(units: Option<&[u16]>) -> String {
    units.map_or_else(
        || "?".to_owned(),
        |units| String::from_utf16_lossy(units).trim_end_matches('\0').to_owned(),
    )
}

fn identity_is_thinkpad(manufacturer: Option<&[u16]>, names: &[Option<&[u16]>]) -> bool {
    manufacturer.is_some_and(|units| starts_with_ignore_case(units, MANUFACTURER))
        && names
            .iter()
            .flatten()
            .any(|units| starts_with_ignore_case(units, THINKPAD_PREFIX))
}

fn open_bios_key(access: u32) -> Option<HKEY> {
    let subkey = to_wide(BIOS_KEY);
    let mut key: HKEY = null_mut();
    let status = unsafe {
        RegOpenKeyExW(
            HKEY_LOCAL_MACHINE,
            subkey.as_ptr(),
            0,
            access,
            &raw mut key,
        )
    };
    if status == 0 { Some(key) } else { None }
}

fn read_sz(key: HKEY, name: &str) -> Option<Vec<u16>> {
    let name_wide = to_wide(name);
    let mut value_type = 0_u32;
    let mut byte_len = 0_u32;
    let status = unsafe {
        RegQueryValueExW(
            key,
            name_wide.as_ptr(),
            null_mut(),
            &raw mut value_type,
            null_mut(),
            &raw mut byte_len,
        )
    };
    if status != 0 || value_type != REG_SZ || byte_len < 2 {
        return None;
    }
    let mut buffer = vec![0_u8; byte_len as usize];
    let status = unsafe {
        RegQueryValueExW(
            key,
            name_wide.as_ptr(),
            null_mut(),
            &raw mut value_type,
            buffer.as_mut_ptr(),
            &raw mut byte_len,
        )
    };
    if status != 0 {
        return None;
    }
    buffer.truncate(byte_len as usize);
    Some(
        buffer
            .as_chunks::<2>()
            .0
            .iter()
            .map(|pair| u16::from_le_bytes(*pair))
            .collect(),
    )
}

fn write_sz(key: HKEY, name: &str, units: &[u16]) -> bool {
    let name_wide = to_wide(name);
    let bytes: Vec<u8> = units.iter().flat_map(|unit| unit.to_le_bytes()).collect();
    let status = unsafe {
        RegSetValueExW(
            key,
            name_wide.as_ptr(),
            0,
            REG_SZ,
            bytes.as_ptr(),
            u32::try_from(bytes.len()).unwrap_or(u32::MAX),
        )
    };
    status == 0
}

fn starts_with(units: &[u16], prefix: &str) -> bool {
    let prefix: Vec<u16> = prefix.encode_utf16().collect();
    units.len() >= prefix.len() && units[..prefix.len()] == prefix[..]
}

fn starts_with_ignore_case(units: &[u16], prefix: &str) -> bool {
    let prefix: Vec<u16> = prefix.encode_utf16().collect();
    units.len() >= prefix.len()
        && units[..prefix.len()]
            .iter()
            .zip(&prefix)
            .all(|(unit, expected)| ascii_upper(*unit) == ascii_upper(*expected))
}

fn ascii_upper(unit: u16) -> u16 {
    if (u16::from(b'a')..=u16::from(b'z')).contains(&unit) {
        unit - 32
    } else {
        unit
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn wide(text: &str) -> Vec<u16> {
        text.encode_utf16().collect()
    }

    #[test]
    fn accepts_lenovo_thinkpad() {
        let family = wide("ThinkPad T14 Gen 2");
        assert!(identity_is_thinkpad(
            Some(&wide("LENOVO")),
            &[Some(&family), None]
        ));
    }

    #[test]
    fn accepts_thinkpad_in_version_only() {
        let version = wide("ThinkPad X230");
        assert!(identity_is_thinkpad(
            Some(&wide("LENOVO")),
            &[None, Some(&version)]
        ));
    }

    #[test]
    fn rejects_other_lenovo_and_other_vendors() {
        let legion = wide("Legion 5 15ARH05");
        assert!(!identity_is_thinkpad(
            Some(&wide("LENOVO")),
            &[Some(&legion), None]
        ));
        let thinkpad = wide("ThinkPad T14");
        assert!(!identity_is_thinkpad(
            Some(&wide("Dell Inc.")),
            &[Some(&thinkpad), None]
        ));
        assert!(!identity_is_thinkpad(None, &[Some(&thinkpad)]));
    }
}
