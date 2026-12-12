use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use gpui_kit::component::ThemeMode;
use gpui_kit::{App, Global};

use crate::types::Layout;

const DEFAULT_MODE: ThemeMode = ThemeMode::Dark;
const DEFAULT_LAYOUT: Layout = Layout::Compact;
const FILE_NAME: &str = "thinkpad-fan.ini";
const THEME_KEY: &str = "theme";
const UI_KEY: &str = "ui";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Settings {
    pub theme: ThemeMode,
    pub layout: Layout,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            theme: DEFAULT_MODE,
            layout: DEFAULT_LAYOUT,
        }
    }
}

impl Global for Settings {}

#[derive(Debug, thiserror::Error)]
pub enum ConfigError {
    #[error("failed to read config file: {source}")]
    Read { source: io::Error },
    #[error("failed to write config file: {source}")]
    Write { source: io::Error },
}

pub fn load() -> Result<Settings, ConfigError> {
    let path = config_path().map_err(|source| ConfigError::Read { source })?;
    load_from(&path)
}

pub fn update_theme(mode: ThemeMode, cx: &mut App) -> Result<(), ConfigError> {
    let mut settings = *cx.global::<Settings>();
    settings.theme = mode;
    cx.set_global(settings);
    save(settings)
}

pub fn update_layout(layout: Layout, cx: &mut App) -> Result<(), ConfigError> {
    let mut settings = *cx.global::<Settings>();
    settings.layout = layout;
    cx.set_global(settings);
    save(settings)
}

fn save(settings: Settings) -> Result<(), ConfigError> {
    let path = config_path().map_err(|source| ConfigError::Write { source })?;
    save_to(&path, settings)
}

fn config_path() -> io::Result<PathBuf> {
    let exe = std::env::current_exe()?;
    exe.parent()
        .map(|dir| dir.join(FILE_NAME))
        .ok_or_else(|| io::Error::other("executable path has no parent directory"))
}

fn load_from(path: &Path) -> Result<Settings, ConfigError> {
    match fs::read_to_string(path) {
        Ok(content) => {
            if let Some(settings) = parse(&content) {
                Ok(settings)
            } else {
                let settings = resolved(&content);
                save_to(path, settings)?;
                Ok(settings)
            }
        }
        Err(error) if error.kind() == io::ErrorKind::NotFound => {
            save_to(path, Settings::default())?;
            Ok(Settings::default())
        }
        Err(source) => Err(ConfigError::Read { source }),
    }
}

fn save_to(path: &Path, settings: Settings) -> Result<(), ConfigError> {
    fs::write(
        path,
        format!(
            "{THEME_KEY}={}\n{UI_KEY}={}\n",
            mode_label(settings.theme),
            layout_label(settings.layout)
        ),
    )
    .map_err(|source| ConfigError::Write { source })
}

fn parse(content: &str) -> Option<Settings> {
    Some(Settings {
        theme: mode_of(value_of(content, THEME_KEY)?)?,
        layout: layout_of(value_of(content, UI_KEY)?)?,
    })
}

fn resolved(content: &str) -> Settings {
    Settings {
        theme: value_of(content, THEME_KEY)
            .and_then(mode_of)
            .unwrap_or(DEFAULT_MODE),
        layout: value_of(content, UI_KEY)
            .and_then(layout_of)
            .unwrap_or(DEFAULT_LAYOUT),
    }
}

fn value_of<'a>(content: &'a str, key: &str) -> Option<&'a str> {
    content.lines().find_map(|line| {
        let (name, value) = line.split_once('=')?;
        name.trim()
            .eq_ignore_ascii_case(key)
            .then_some(value.trim())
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

fn layout_of(value: &str) -> Option<Layout> {
    if value.eq_ignore_ascii_case("default") {
        Some(Layout::Default)
    } else if value.eq_ignore_ascii_case("compact") {
        Some(Layout::Compact)
    } else {
        None
    }
}

fn mode_label(mode: ThemeMode) -> &'static str {
    match mode {
        ThemeMode::Dark => "dark",
        ThemeMode::Light => "light",
    }
}

fn layout_label(layout: Layout) -> &'static str {
    match layout {
        Layout::Default => "default",
        Layout::Compact => "compact",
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

    fn settings(theme: ThemeMode, layout: Layout) -> Settings {
        Settings { theme, layout }
    }

    #[test]
    fn parses_theme_and_ui() {
        assert_eq!(
            parse("theme=dark\nui=compact\n"),
            Some(settings(ThemeMode::Dark, Layout::Compact))
        );
        assert_eq!(
            parse("theme=light\nui=default\n"),
            Some(settings(ThemeMode::Light, Layout::Default))
        );
    }

    #[test]
    fn parses_case_insensitive_with_whitespace() {
        assert_eq!(
            parse(" Theme = Dark \n Ui = Compact \n"),
            Some(settings(ThemeMode::Dark, Layout::Compact))
        );
        assert_eq!(
            parse("other=1\nui=DEFAULT\ntheme=LIGHT"),
            Some(settings(ThemeMode::Light, Layout::Default))
        );
    }

    #[test]
    fn rejects_missing_or_invalid_values() {
        assert_eq!(parse(""), None);
        assert_eq!(parse("theme=dark\n"), None);
        assert_eq!(parse("ui=compact\n"), None);
        assert_eq!(parse("theme=system\nui=compact\n"), None);
        assert_eq!(parse("theme=dark\nui=wide\n"), None);
    }

    #[test]
    fn missing_file_creates_default_config() {
        let path = temp_path("missing");

        let loaded = load_from(&path).ok();

        assert_eq!(loaded, Some(Settings::default()));
        assert_eq!(
            fs::read_to_string(&path).ok(),
            Some("theme=dark\nui=compact\n".to_owned())
        );
        let _ = fs::remove_file(&path);
    }

    #[test]
    fn missing_ui_defaults_to_compact_and_keeps_theme() {
        let path = temp_path("missing-ui");
        fs::write(&path, "theme=light\n").ok();

        let loaded = load_from(&path).ok();

        assert_eq!(loaded, Some(settings(ThemeMode::Light, Layout::Compact)));
        assert_eq!(
            fs::read_to_string(&path).ok(),
            Some("theme=light\nui=compact\n".to_owned())
        );
        let _ = fs::remove_file(&path);
    }

    #[test]
    fn invalid_theme_defaults_to_dark_and_keeps_ui() {
        let path = temp_path("invalid-theme");
        fs::write(&path, "theme=system\nui=default\n").ok();

        let loaded = load_from(&path).ok();

        assert_eq!(loaded, Some(settings(ThemeMode::Dark, Layout::Default)));
        assert_eq!(
            fs::read_to_string(&path).ok(),
            Some("theme=dark\nui=default\n".to_owned())
        );
        let _ = fs::remove_file(&path);
    }

    #[test]
    fn invalid_ui_defaults_to_compact_and_keeps_theme() {
        let path = temp_path("invalid-ui");
        fs::write(&path, "theme=light\nui=wide\n").ok();

        let loaded = load_from(&path).ok();

        assert_eq!(loaded, Some(settings(ThemeMode::Light, Layout::Compact)));
        assert_eq!(
            fs::read_to_string(&path).ok(),
            Some("theme=light\nui=compact\n".to_owned())
        );
        let _ = fs::remove_file(&path);
    }

    #[test]
    fn valid_file_is_read_without_rewrite() {
        let path = temp_path("valid");
        fs::write(&path, "ui = default\ntheme = light\n").ok();

        let loaded = load_from(&path).ok();

        assert_eq!(loaded, Some(settings(ThemeMode::Light, Layout::Default)));
        assert_eq!(
            fs::read_to_string(&path).ok(),
            Some("ui = default\ntheme = light\n".to_owned())
        );
        let _ = fs::remove_file(&path);
    }

    #[test]
    fn config_path_is_beside_executable() {
        if let Ok(path) = config_path() {
            assert!(path.ends_with(FILE_NAME));
            assert!(path.parent().is_some());
        }
    }

    #[test]
    fn save_then_load_round_trips() {
        let path = temp_path("roundtrip");
        let saved = settings(ThemeMode::Light, Layout::Default);

        save_to(&path, saved).ok();
        let loaded = load_from(&path).ok();

        assert_eq!(loaded, Some(saved));
        assert_eq!(
            fs::read_to_string(&path).ok(),
            Some("theme=light\nui=default\n".to_owned())
        );
        let _ = fs::remove_file(&path);
    }
}
