#![allow(unsafe_code)]

use std::collections::VecDeque;
use std::sync::{Mutex, OnceLock};

const CAPACITY: usize = 200;

static QUEUE: OnceLock<Mutex<VecDeque<String>>> = OnceLock::new();

fn queue() -> &'static Mutex<VecDeque<String>> {
    QUEUE.get_or_init(|| Mutex::new(VecDeque::new()))
}

pub fn log(message: &str) {
    write_console(message);
    if let Ok(mut queue) = queue().lock() {
        queue.push_back(message.to_owned());
        while queue.len() > CAPACITY {
            queue.pop_front();
        }
    }
}

pub fn drain() -> Vec<String> {
    match queue().lock() {
        Ok(mut queue) => queue.drain(..).collect(),
        Err(_) => Vec::new(),
    }
}

#[cfg(all(windows, debug_assertions))]
pub fn init() {
    write_console("thinkpad-fan debug console");
}

#[cfg(not(all(windows, debug_assertions)))]
pub fn init() {}

#[cfg(all(windows, debug_assertions))]
fn write_console(message: &str) {
    use std::ptr::null_mut;

    use windows_sys::Win32::Foundation::INVALID_HANDLE_VALUE;
    use windows_sys::Win32::Storage::FileSystem::WriteFile;
    use windows_sys::Win32::System::Console::{AllocConsole, GetStdHandle, STD_ERROR_HANDLE};

    unsafe {
        let mut handle = GetStdHandle(STD_ERROR_HANDLE);
        if handle.is_null() || handle == INVALID_HANDLE_VALUE {
            AllocConsole();
            handle = GetStdHandle(STD_ERROR_HANDLE);
        }
        let mut written = 0_u32;
        WriteFile(
            handle,
            message.as_ptr().cast(),
            u32::try_from(message.len()).unwrap_or(u32::MAX),
            &raw mut written,
            null_mut(),
        );
        WriteFile(
            handle,
            b"\n".as_ptr().cast(),
            1,
            &raw mut written,
            null_mut(),
        );
    }
}

#[cfg(not(all(windows, debug_assertions)))]
fn write_console(_message: &str) {}

#[macro_export]
macro_rules! debug_log {
    ($($arg:tt)*) => {
        $crate::debug::log(&format!($($arg)*))
    };
}
