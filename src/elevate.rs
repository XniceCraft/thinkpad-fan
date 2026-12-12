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
type MessageBoxW = unsafe extern "system" fn(*mut c_void, *const u16, *const u16, u32) -> i32;

const SHELL: &str = "shell32.dll";
const USER: &str = "user32.dll";
const MB_OK: u32 = 0x0000_0000;
const MB_ICONWARNING: u32 = 0x0000_0030;

pub fn ensure_elevated() {
    if is_elevated() {
        return;
    }
    if relaunch() {
        std::process::exit(0);
    }
    show_warning("Run this app as an administrator.");
    std::process::exit(1);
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

pub fn show_pawnio_warning() {
    show_warning("PawnIO driver was not detected, or fan sensor information could not be read.");
}

fn show_warning(message: &str) {
    let Ok(user) = (unsafe { Library::new(USER) }) else {
        thinkpad_fan::debug_log!("elevate: user32.dll unavailable");
        return;
    };
    let Ok(dialog) = (unsafe { user.get::<MessageBoxW>(b"MessageBoxW\0") }) else {
        thinkpad_fan::debug_log!("elevate: MessageBoxW unavailable");
        return;
    };
    let message = wide(message);
    let title = wide("Thinkpad Fan");
    unsafe {
        dialog(
            null_mut(),
            message.as_ptr(),
            title.as_ptr(),
            MB_OK | MB_ICONWARNING,
        );
    }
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
