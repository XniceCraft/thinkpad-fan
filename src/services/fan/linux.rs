use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use crate::types::fan::{Celsius, FanLevel, Rpm, Sensor, Snapshot};

use super::{Capabilities, FanBackend, FanControl, FanError};

#[cfg(target_os = "linux")]
mod daemon;
mod protocol;
#[cfg(target_os = "linux")]
pub(super) mod remote;

const THINKPAD: &str = "thinkpad";
const WATCHDOG_SECS: u32 = 6;
const PWM_MAX: u16 = 255;

#[cfg(target_os = "linux")]
pub fn serve() -> Result<(), FanError> {
    daemon::serve()
}

#[cfg(target_os = "linux")]
pub(super) fn socket_path() -> PathBuf {
    PathBuf::from("/run/thinkpad-fan/service.sock")
}

pub fn is_thinkpad(root: &Path) -> bool {
    let dmi = root.join("devices").join("virtual").join("dmi").join("id");
    let vendor = read_trimmed(&dmi.join("sys_vendor")).unwrap_or_default();
    if !mentions(&vendor, "lenovo") {
        return false;
    }
    ["product_family", "product_version", "product_name"]
        .iter()
        .filter_map(|name| read_trimmed(&dmi.join(name)).ok())
        .any(|value| mentions(&value, "thinkpad"))
}

fn mentions(value: &str, needle: &str) -> bool {
    value.to_ascii_lowercase().contains(needle)
}

pub struct LinuxBackend {
    fan_dir: PathBuf,
    sensor_dirs: Vec<PathBuf>,
    watchdog: Option<PathBuf>,
}

impl LinuxBackend {
    pub fn new(root: impl AsRef<Path>) -> Result<Self, FanError> {
        let hwmon = root.as_ref().join("class").join("hwmon");
        let mut fan_dir = None;
        let mut sensor_dirs = Vec::new();

        for entry in fs::read_dir(&hwmon)? {
            let dir = entry?.path();
            if dir.join("temp1_input").exists() {
                sensor_dirs.push(dir.clone());
            }
            if read_trimmed(&dir.join("name")).is_ok_and(|name| name == THINKPAD) {
                fan_dir = Some(dir);
            }
        }

        let fan_dir = fan_dir.ok_or(FanError::Unavailable)?;
        if !fan_dir.join("pwm1_enable").exists() {
            return Err(FanError::Unsupported);
        }

        let watchdog = ["fan_watchdog", "device/fan_watchdog"]
            .iter()
            .map(|name| fan_dir.join(name))
            .find(|path| path.exists());

        Ok(Self {
            fan_dir,
            sensor_dirs,
            watchdog,
        })
    }

    fn read_fan(&self) -> Result<Rpm, FanError> {
        Ok(Rpm::new(read_u16(&self.fan_dir.join("fan1_input"))?))
    }

    fn read_level(&self) -> Result<FanLevel, FanError> {
        let pwm = read_u16(&self.fan_dir.join("pwm1"))?;
        let level = u32::from(pwm) * u32::from(FanLevel::MAX) + u32::from(PWM_MAX) / 2;
        let level = level / u32::from(PWM_MAX);
        u8::try_from(level)
            .ok()
            .and_then(FanLevel::new)
            .ok_or(FanError::Parse)
    }

    fn read_sensors(&self) -> Result<Vec<Sensor>, FanError> {
        let mut sensors = Vec::new();
        let mut index = 0u8;

        for dir in &self.sensor_dirs {
            let device = read_trimmed(&dir.join("name")).unwrap_or_default();
            for channel in 1..=u8::MAX {
                let input = dir.join(format!("temp{channel}_input"));
                if !input.exists() {
                    break;
                }
                let temperature = read_millidegrees(&input)?;
                let label = read_trimmed(&dir.join(format!("temp{channel}_label")))
                    .unwrap_or_else(|_| device.clone());
                index = index.saturating_add(1);
                sensors.push(Sensor {
                    index,
                    name: label.into(),
                    temperature,
                });
            }
        }

        Ok(sensors)
    }

    fn write_enable(&self, value: &str) -> Result<(), FanError> {
        write_attr(&self.fan_dir.join("pwm1_enable"), value.as_bytes())
    }

    fn arm_watchdog(&self) {
        if let Some(path) = &self.watchdog {
            let _ = write_attr(path, WATCHDOG_SECS.to_string().as_bytes());
        }
    }
}

impl FanBackend for LinuxBackend {
    fn capabilities(&self) -> Result<Capabilities, FanError> {
        let sensors = u8::try_from(self.sensor_dirs.len()).unwrap_or(u8::MAX);
        Ok(Capabilities {
            fans: 1,
            sensors,
            manual: true,
            auto: true,
            full_speed: true,
        })
    }

    fn read(&self) -> Result<Snapshot, FanError> {
        Ok(Snapshot::new(self.read_sensors()?, self.read_fan()?))
    }

    fn control(&self) -> Result<Option<FanControl>, FanError> {
        match read_trimmed(&self.fan_dir.join("pwm1_enable"))?.parse::<u8>() {
            Ok(0) => Ok(Some(FanControl::FullSpeed)),
            Ok(1) => Ok(Some(FanControl::Manual(self.read_level()?))),
            Ok(2) => Ok(Some(FanControl::Auto)),
            _ => Err(FanError::Parse),
        }
    }

    fn set_auto(&self) -> Result<(), FanError> {
        self.write_enable("2")
    }

    fn set_level(&self, level: FanLevel) -> Result<(), FanError> {
        self.arm_watchdog();
        self.write_enable("1")?;
        write_attr(
            &self.fan_dir.join("pwm1"),
            level_to_pwm(level).to_string().as_bytes(),
        )
    }

    fn set_full_speed(&self) -> Result<(), FanError> {
        self.write_enable("0")
    }

    fn restore_safe(&self) {
        let _ = self.write_enable("2");
    }
}

fn level_to_pwm(level: FanLevel) -> u16 {
    u16::from(level.value()) * PWM_MAX / u16::from(FanLevel::MAX)
}

fn read_trimmed(path: &Path) -> Result<String, FanError> {
    Ok(fs::read_to_string(path)?.trim().to_owned())
}

fn read_u16(path: &Path) -> Result<u16, FanError> {
    fs::read_to_string(path)?
        .trim()
        .parse::<u16>()
        .map_err(|_| FanError::Parse)
}

fn read_millidegrees(path: &Path) -> Result<Celsius, FanError> {
    let millis = fs::read_to_string(path)?
        .trim()
        .parse::<i64>()
        .map_err(|_| FanError::Parse)?;
    i16::try_from(millis / 1000)
        .map(Celsius::new)
        .map_err(|_| FanError::Parse)
}

fn write_attr(path: &Path, value: &[u8]) -> Result<(), FanError> {
    fs::write(path, value).map_err(map_write_error)
}

fn map_write_error(error: io::Error) -> FanError {
    match error.kind() {
        io::ErrorKind::InvalidInput => FanError::Unsupported,
        _ => FanError::Io(error),
    }
}

#[cfg(test)]
mod tests {
    use std::sync::atomic::{AtomicU32, Ordering};
    use std::time::{SystemTime, UNIX_EPOCH};

    use super::*;

    struct Tree(PathBuf);

    impl Tree {
        fn new() -> Self {
            static COUNTER: AtomicU32 = AtomicU32::new(0);
            let nanos = SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .map_or(0, |elapsed| elapsed.as_nanos());
            let name = format!(
                "thinkpad-fan-{}-{nanos}-{}",
                std::process::id(),
                COUNTER.fetch_add(1, Ordering::Relaxed)
            );
            let root = std::env::temp_dir().join(name);
            fs::create_dir_all(&root).ok();
            Self(root)
        }

        fn write(&self, relative: &str, value: &str) {
            let path = self.0.join(relative);
            if let Some(parent) = path.parent() {
                fs::create_dir_all(parent).ok();
            }
            fs::write(path, value).ok();
        }

        fn read(&self, relative: &str) -> String {
            fs::read_to_string(self.0.join(relative)).unwrap_or_default()
        }

        fn path(&self) -> &Path {
            &self.0
        }
    }

    impl Drop for Tree {
        fn drop(&mut self) {
            fs::remove_dir_all(&self.0).ok();
        }
    }

    fn hwmon(tree: &Tree, index: u8, name: &str) -> String {
        let base = format!("class/hwmon/hwmon{index}");
        tree.write(&format!("{base}/name"), name);
        base
    }

    fn fan_tree() -> Tree {
        let tree = Tree::new();
        let fan = hwmon(&tree, 0, THINKPAD);
        tree.write(&format!("{fan}/fan1_input"), "4200\n");
        tree.write(&format!("{fan}/pwm1"), "0\n");
        tree.write(&format!("{fan}/pwm1_enable"), "2\n");
        tree.write(&format!("{fan}/fan_watchdog"), "0\n");

        let cpu = hwmon(&tree, 1, "coretemp");
        tree.write(&format!("{cpu}/temp1_input"), "56000\n");
        tree.write(&format!("{cpu}/temp1_label"), "Package id 0\n");
        tree.write(&format!("{cpu}/temp2_input"), "48000\n");
        tree.write(&format!("{cpu}/temp2_label"), "Core 0\n");
        tree
    }

    fn dmi_tree(vendor: &str, family: &str) -> Tree {
        let tree = Tree::new();
        tree.write("devices/virtual/dmi/id/sys_vendor", vendor);
        tree.write("devices/virtual/dmi/id/product_family", family);
        tree
    }

    #[test]
    fn detects_thinkpad_from_dmi() {
        assert!(is_thinkpad(
            dmi_tree("LENOVO", "ThinkPad T14 Gen 2i").path()
        ));
        assert!(is_thinkpad(dmi_tree("LENOVO", "Thinkpad X230").path()));
    }

    #[test]
    fn rejects_non_thinkpad_dmi() {
        assert!(!is_thinkpad(dmi_tree("LENOVO", "Legion 5 15ARH05").path()));
        assert!(!is_thinkpad(dmi_tree("Dell Inc.", "ThinkPad T14").path()));
        assert!(!is_thinkpad(Tree::new().path()));
    }

    fn level(value: u8) -> FanLevel {
        FanLevel::new(value).unwrap_or_else(|| panic!("invalid test level"))
    }

    fn backend(tree: &Tree) -> LinuxBackend {
        LinuxBackend::new(tree.path()).unwrap_or_else(|_| panic!("expected backend"))
    }

    #[test]
    fn parses_fake_hwmon_tree() {
        let tree = fan_tree();
        let snapshot = backend(&tree).read().unwrap_or_else(|_| panic!("snapshot"));

        assert_eq!(snapshot.fan.value(), 4200);
        assert_eq!(snapshot.sensors.len(), 2);
        assert_eq!(snapshot.sensors[0].name.as_ref(), "Package id 0");
        assert_eq!(snapshot.sensors[0].temperature.value(), 56);
        assert_eq!(snapshot.sensors[1].temperature.value(), 48);
    }

    #[test]
    fn level_round_trip_writes_pwm() {
        let tree = fan_tree();
        backend(&tree)
            .set_level(level(4))
            .unwrap_or_else(|_| panic!("set level"));

        let fan = "class/hwmon/hwmon0";
        assert_eq!(tree.read(&format!("{fan}/pwm1_enable")), "1");
        assert_eq!(
            tree.read(&format!("{fan}/pwm1")),
            level_to_pwm(level(4)).to_string()
        );
        assert_eq!(
            tree.read(&format!("{fan}/fan_watchdog")),
            WATCHDOG_SECS.to_string()
        );
    }

    #[test]
    fn control_decodes_pwm1_enable() {
        let tree = fan_tree();
        let backend = backend(&tree);
        let fan = "class/hwmon/hwmon0";

        tree.write(&format!("{fan}/pwm1_enable"), "2\n");
        assert_eq!(backend.control().ok().flatten(), Some(FanControl::Auto));

        tree.write(&format!("{fan}/pwm1_enable"), "0\n");
        assert_eq!(
            backend.control().ok().flatten(),
            Some(FanControl::FullSpeed)
        );

        tree.write(&format!("{fan}/pwm1_enable"), "1\n");
        tree.write(&format!("{fan}/pwm1"), &level_to_pwm(level(3)).to_string());
        assert_eq!(
            backend.control().ok().flatten(),
            Some(FanControl::Manual(level(3)))
        );
    }

    #[test]
    fn control_rejects_unknown_pwm1_enable() {
        let tree = fan_tree();
        tree.write("class/hwmon/hwmon0/pwm1_enable", "7\n");
        assert!(matches!(backend(&tree).control(), Err(FanError::Parse)));
    }

    #[test]
    fn rejected_mode_maps_to_unsupported() {
        let unsupported = map_write_error(io::Error::from(io::ErrorKind::InvalidInput));
        assert!(matches!(unsupported, FanError::Unsupported));

        let io_error = map_write_error(io::Error::from(io::ErrorKind::PermissionDenied));
        assert!(matches!(io_error, FanError::Io(_)));
    }

    #[test]
    fn absent_thinkpad_is_unavailable() {
        let tree = Tree::new();
        hwmon(&tree, 0, "coretemp");
        assert!(matches!(
            LinuxBackend::new(tree.path()),
            Err(FanError::Unavailable)
        ));
    }
}
