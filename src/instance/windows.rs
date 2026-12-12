#![allow(unsafe_code)]

use std::ptr::null;

use windows_sys::Win32::Foundation::{
    CloseHandle, ERROR_ALREADY_EXISTS, GetLastError, HANDLE, SetLastError,
};
use windows_sys::Win32::System::Threading::CreateMutexW;

const NAME: &str = "Local\\ThinkpadFanSingleton";

pub struct Instance {
    handle: HANDLE,
}

impl Drop for Instance {
    fn drop(&mut self) {
        unsafe { CloseHandle(self.handle) };
    }
}

pub fn acquire() -> Option<Instance> {
    acquire_named(NAME)
}

fn acquire_named(name: &str) -> Option<Instance> {
    let name: Vec<u16> = name.encode_utf16().chain(std::iter::once(0)).collect();
    unsafe { SetLastError(0) };
    let handle = unsafe { CreateMutexW(null(), 0, name.as_ptr()) };
    if handle.is_null() {
        return None;
    }
    if unsafe { GetLastError() } == ERROR_ALREADY_EXISTS {
        unsafe { CloseHandle(handle) };
        return None;
    }
    Some(Instance { handle })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rejects_second_instance() {
        let name = "Local\\ThinkpadFanSingletonTest";
        let first = acquire_named(name).unwrap_or_else(|| panic!("first instance"));
        assert!(acquire_named(name).is_none());
        drop(first);
        assert!(acquire_named(name).is_some());
    }
}
