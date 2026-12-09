#![allow(unsafe_code)]

use std::ffi::c_void;
use std::os::windows::ffi::OsStrExt;
use std::path::Path;
use std::ptr::{null, null_mut};

use libloading::Library;

type ShellExecuteW = unsafe extern "system" fn(
    *mut c_void,
    *const u16,
    *const u16,
    *const u16,
    *const u16,
    i32,
) -> *mut c_void;
type IsUserAnAdmin = unsafe extern "system" fn() -> i32;

const SHELL: &str = "shell32.dll";

pub fn ensure_elevated() {
    if is_elevated() {
        return;
    }
    if relaunch() {
        std::process::exit(0);
    }
}

fn is_elevated() -> bool {
    let Ok(shell) = (unsafe { Library::new(SHELL) }) else {
        return false;
    };
    let Ok(check) = (unsafe { shell.get::<IsUserAnAdmin>(b"IsUserAnAdmin\0") }) else {
        return false;
    };
    unsafe { check() != 0 }
}

fn relaunch() -> bool {
    let Ok(shell) = (unsafe { Library::new(SHELL) }) else {
        return false;
    };
    let Ok(execute) = (unsafe { shell.get::<ShellExecuteW>(b"ShellExecuteW\0") }) else {
        return false;
    };
    let Ok(exe) = std::env::current_exe() else {
        return false;
    };
    let operation = wide("runas");
    let file = wide_path(&exe);
    let result = unsafe {
        execute(
            null_mut(),
            operation.as_ptr(),
            file.as_ptr(),
            null(),
            null(),
            1,
        )
    };
    result.addr() > 32
}

fn wide(value: &str) -> Vec<u16> {
    value.encode_utf16().chain(std::iter::once(0)).collect()
}

fn wide_path(path: &Path) -> Vec<u16> {
    path.as_os_str()
        .encode_wide()
        .chain(std::iter::once(0))
        .collect()
}
