#![allow(unsafe_code)]

use thinkpad_fan::services::fan::restore_safe;

#[cfg(windows)]
use windows_sys::Win32::Foundation::{FALSE, TRUE};
#[cfg(windows)]
use windows_sys::Win32::System::Console::{
    CTRL_CLOSE_EVENT, CTRL_LOGOFF_EVENT, CTRL_SHUTDOWN_EVENT, SetConsoleCtrlHandler,
};
#[cfg(windows)]
use windows_sys::core::BOOL;

pub fn init() {
    let previous = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        previous(info);
        restore_safe();
    }));
    #[cfg(windows)]
    unsafe {
        SetConsoleCtrlHandler(Some(on_ctrl), TRUE);
    }
}

#[cfg(windows)]
unsafe extern "system" fn on_ctrl(ctrl_type: u32) -> BOOL {
    if matches!(
        ctrl_type,
        CTRL_CLOSE_EVENT | CTRL_LOGOFF_EVENT | CTRL_SHUTDOWN_EVENT
    ) {
        restore_safe();
    }
    FALSE
}
