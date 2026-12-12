use std::fs;
use std::io;
use std::path::Path;

use gpui_kit::component::ThemeMode;

pub const DEFAULT_MODE: ThemeMode = ThemeMode::Dark;

const FILE_NAME: &str = "thinkpad-fan.ini";
const KEY: &str = "theme";

#[derive(Debug, thiserror::Error)]
pub enum ConfigError {
    #[error("failed to read config file: {source}")]
    Read { source: io::Error },
    #[error("failed to write config file: {source}")]
    Write { source: io::Error },
}

pub fn load() -> Result<ThemeMode, ConfigError> {
    load_from(Path::new(FILE_NAME))
}

pub fn save(mode: ThemeMode) -> Result<(), ConfigError> {
    save_to(Path::new(FILE_NAME), mode)
}

fn load_from(path: &Path) -> Result<ThemeMode, ConfigError> {
    match fs::read_to_string(path) {
        Ok(content) => {
            if let Some(mode) = parse(&content) {
                Ok(mode)
            } else {
                save_to(path, DEFAULT_MODE)?;
                Ok(DEFAULT_MODE)
            }
        }
        Err(error) if error.kind() == io::ErrorKind::NotFound => {
            save_to(path, DEFAULT_MODE)?;
            Ok(DEFAULT_MODE)
        }
        Err(source) => Err(ConfigError::Read { source }),
    }
}

fn save_to(path: &Path, mode: ThemeMode) -> Result<(), ConfigError> {
    fs::write(path, format!("{KEY}={}\n", label(mode)))
        .map_err(|source| ConfigError::Write { source })
}

fn parse(content: &str) -> Option<ThemeMode> {
    content.lines().find_map(|line| {
        let (key, value) = line.split_once('=')?;
        if key.trim().eq_ignore_ascii_case(KEY) {
            mode_of(value.trim())
        } else {
            None
        }
    })
}

fn mode_of(value: &str) -> Option<ThemeMode> {
    if value.eq_ignore_ascii_case("dark") {
        Some(ThemeMode::Dark)
    } else if value.eq_ignore_ascii_case("light") {
        Some(ThemeMode::Light)
    } else {
        None
    }
}

fn label(mode: ThemeMode) -> &'static str {
    match mode {
        ThemeMode::Dark => "dark",
        ThemeMode::Light => "light",
    }
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;

    use super::*;

    fn temp_path(name: &str) -> PathBuf {
        let path = std::env::temp_dir().join(format!(
            "thinkpad-fan-config-test-{}-{name}.ini",
            std::process::id()
        ));
        let _ = fs::remove_file(&path);
        path
    }

    #[test]
    fn parses_dark_and_light() {
        assert_eq!(parse("theme=dark\n"), Some(ThemeMode::Dark));
        assert_eq!(parse("theme=light\n"), Some(ThemeMode::Light));
    }

    #[test]
    fn parses_case_insensitive_with_whitespace() {
        assert_eq!(parse(" Theme = Dark \n"), Some(ThemeMode::Dark));
        assert_eq!(parse("theme=LIGHT"), Some(ThemeMode::Light));
        assert_eq!(parse("other=1\ntheme=dark"), Some(ThemeMode::Dark));
    }

    #[test]
    fn rejects_missing_or_invalid_theme() {
        assert_eq!(parse(""), None);
        assert_eq!(parse("other=dark\n"), None);
        assert_eq!(parse("theme=system\n"), None);
        assert_eq!(parse("theme=\n"), None);
        assert_eq!(parse("theme dark\n"), None);
    }

    #[test]
    fn missing_file_creates_default_config() {
        let path = temp_path("missing");

        let mode = load_from(&path).ok();

        assert_eq!(mode, Some(ThemeMode::Dark));
        assert_eq!(
            fs::read_to_string(&path).ok(),
            Some("theme=dark\n".to_owned())
        );
        let _ = fs::remove_file(&path);
    }

    #[test]
    fn invalid_file_is_rewritten_to_default_config() {
        let path = temp_path("invalid");
        fs::write(&path, "theme=system\n").ok();

        let mode = load_from(&path).ok();

        assert_eq!(mode, Some(ThemeMode::Dark));
        assert_eq!(
            fs::read_to_string(&path).ok(),
            Some("theme=dark\n".to_owned())
        );
        let _ = fs::remove_file(&path);
    }

    #[test]
    fn valid_file_is_read_without_rewrite() {
        let path = temp_path("valid");
        fs::write(&path, "theme=light\n").ok();

        let mode = load_from(&path).ok();

        assert_eq!(mode, Some(ThemeMode::Light));
        assert_eq!(
            fs::read_to_string(&path).ok(),
            Some("theme=light\n".to_owned())
        );
        let _ = fs::remove_file(&path);
    }

    #[test]
    fn save_then_load_round_trips() {
        let path = temp_path("roundtrip");

        save_to(&path, ThemeMode::Light).ok();
        let mode = load_from(&path).ok();

        assert_eq!(mode, Some(ThemeMode::Light));
        assert_eq!(
            fs::read_to_string(&path).ok(),
            Some("theme=light\n".to_owned())
        );
        let _ = fs::remove_file(&path);
    }
}
