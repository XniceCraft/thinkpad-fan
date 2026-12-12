#[cfg(target_os = "linux")]
mod linux;
#[cfg(windows)]
mod windows;

#[cfg(target_os = "linux")]
pub use linux::acquire;
#[cfg(windows)]
pub use windows::acquire;

#[cfg(not(any(target_os = "linux", windows)))]
pub struct Instance;

#[cfg(not(any(target_os = "linux", windows)))]
pub fn acquire() -> Option<Instance> {
    Some(Instance)
}
