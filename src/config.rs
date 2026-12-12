use std::fmt::Write as _;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use gpui_kit::component::ThemeMode;
use gpui_kit::{App, Global};

use crate::logic::smart_curve::SmartCurve;
use crate::types::Layout;

const DEFAULT_MODE: ThemeMode = ThemeMode::Dark;
const DEFAULT_LAYOUT: Layout = Layout::Compact;
const FILE_NAME: &str = "thinkpad-fan.ini";
const THEME_KEY: &str = "theme";
const UI_KEY: &str = "ui";
const LEVEL_KEY_PREFIX: &str = "level-";
const LEVEL_MAX_KEY: &str = "level-max";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Settings {
    pub theme: ThemeMode,
    pub layout: Layout,
    pub smart: SmartCurve,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            theme: DEFAULT_MODE,
            layout: DEFAULT_LAYOUT,
            smart: SmartCurve::default(),
        }
    }
}

impl Global for Settings {}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LoadOutcome {
    Ready(Settings),
    Invalid,
}

#[derive(Debug, thiserror::Error)]
pub enum ConfigError {
    #[error("failed to read config file: {source}")]
    Read { source: io::Error },
    #[error("failed to write config file: {source}")]
    Write { source: io::Error },
}

pub fn load() -> Result<LoadOutcome, ConfigError> {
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

pub fn reset() -> Result<(), ConfigError> {
    save(Settings::default())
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

fn load_from(path: &Path) -> Result<LoadOutcome, ConfigError> {
    match fs::read_to_string(path) {
        Ok(content) => {
            let (settings, invalid, complete) = resolved(&content);
            if invalid {
                Ok(LoadOutcome::Invalid)
            } else if complete {
                Ok(LoadOutcome::Ready(settings))
            } else {
                save_to(path, settings)?;
                Ok(LoadOutcome::Ready(settings))
            }
        }
        Err(error) if error.kind() == io::ErrorKind::NotFound => {
            save_to(path, Settings::default())?;
            Ok(LoadOutcome::Ready(Settings::default()))
        }
        Err(source) => Err(ConfigError::Read { source }),
    }
}

fn save_to(path: &Path, settings: Settings) -> Result<(), ConfigError> {
    let thresholds = settings.smart.thresholds();
    let mut content = format!(
        "{THEME_KEY}={}\n{UI_KEY}={}\n",
        mode_label(settings.theme),
        layout_label(settings.layout)
    );
    for (index, threshold) in thresholds.iter().enumerate() {
        let _ = writeln!(content, "{LEVEL_KEY_PREFIX}{}={threshold}", index + 1);
    }
    if let Some(max) = settings.smart.max_threshold() {
        let _ = writeln!(content, "{LEVEL_MAX_KEY}={max}");
    } else {
        let _ = writeln!(content, "{LEVEL_MAX_KEY}=off");
    }
    fs::write(path, content).map_err(|source| ConfigError::Write { source })
}

fn resolved_field<T: Copy>(
    value: Option<&str>,
    parse: fn(&str) -> Option<T>,
    fallback: T,
    invalid: &mut bool,
    complete: &mut bool,
) -> T {
    if let Some(value) = value {
        parse(value).unwrap_or_else(|| {
            *invalid = true;
            fallback
        })
    } else {
        *complete = false;
        fallback
    }
}

fn resolved(content: &str) -> (Settings, bool, bool) {
    let mut invalid = false;
    let mut complete = true;
    let theme = resolved_field(
        value_of(content, THEME_KEY),
        mode_of,
        DEFAULT_MODE,
        &mut invalid,
        &mut complete,
    );
    let layout = resolved_field(
        value_of(content, UI_KEY),
        layout_of,
        DEFAULT_LAYOUT,
        &mut invalid,
        &mut complete,
    );
    let smart = resolved_curve(content, &mut invalid, &mut complete);
    (
        Settings {
            theme,
            layout,
            smart,
        },
        invalid,
        complete,
    )
}

fn resolved_curve(content: &str, invalid: &mut bool, complete: &mut bool) -> SmartCurve {
    let mut thresholds = SmartCurve::default().thresholds();
    for (index, slot) in thresholds.iter_mut().enumerate() {
        let key = format!("{LEVEL_KEY_PREFIX}{}", index + 1);
        match value_of(content, &key) {
            Some(value) => match value.parse() {
                Ok(threshold) => *slot = threshold,
                Err(_) => *invalid = true,
            },
            None => *complete = false,
        }
    }
    let max = match value_of(content, LEVEL_MAX_KEY) {
        Some(value) if value.eq_ignore_ascii_case("off") => None,
        Some(value) => {
            if let Ok(threshold) = value.parse::<i16>() {
                Some(threshold)
            } else {
                *invalid = true;
                None
            }
        }
        None => {
            *complete = false;
            SmartCurve::default().max_threshold()
        }
    };
    SmartCurve::new(thresholds, max).unwrap_or_else(|| {
        *invalid = true;
        SmartCurve::default()
    })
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

    const DEFAULT_LEVELS: &str = "level-1=45\nlevel-2=50\nlevel-3=55\nlevel-4=60\nlevel-5=68\nlevel-6=75\nlevel-7=83\nlevel-max=90\n";

    fn default_file() -> String {
        format!("theme=dark\nui=compact\n{DEFAULT_LEVELS}")
    }

    fn settings(theme: ThemeMode, layout: Layout) -> Settings {
        Settings {
            theme,
            layout,
            smart: SmartCurve::default(),
        }
    }

    fn settings_with_curve(
        theme: ThemeMode,
        layout: Layout,
        thresholds: [i16; 7],
        max: Option<i16>,
    ) -> Settings {
        Settings {
            theme,
            layout,
            smart: SmartCurve::new(thresholds, max).unwrap_or_else(|| panic!("invalid test curve")),
        }
    }

    #[test]
    fn resolved_parses_complete_file() {
        assert_eq!(
            resolved(&default_file()),
            (settings(ThemeMode::Dark, Layout::Compact), false, true)
        );
        assert_eq!(
            resolved(&format!("theme=light\nui=default\n{DEFAULT_LEVELS}")),
            (settings(ThemeMode::Light, Layout::Default), false, true)
        );
    }

    #[test]
    fn resolved_parses_case_insensitive_with_whitespace() {
        let content = " Theme = Dark \n Ui = Compact \n Level-1 = 45 \n level-2=50\nlevel-3=55\nlevel-4=60\nlevel-5=68\nLEVEL-6=75\nLEVEL-7=83\nlevel-max=90\nother=1\n";
        assert_eq!(
            resolved(content),
            (settings(ThemeMode::Dark, Layout::Compact), false, true)
        );
    }

    #[test]
    fn resolved_parses_level_7_and_level_max() {
        let content = "theme=dark\nui=compact\nlevel-1=40\nlevel-2=45\nlevel-3=50\nlevel-4=55\nlevel-5=60\nlevel-6=65\nlevel-7=70\nlevel-max=95\n";
        assert_eq!(
            resolved(content),
            (
                settings_with_curve(
                    ThemeMode::Dark,
                    Layout::Compact,
                    [40, 45, 50, 55, 60, 65, 70],
                    Some(95),
                ),
                false,
                true,
            )
        );
    }

    #[test]
    fn resolved_accepts_level_max_off() {
        let content = "theme=dark\nui=compact\nlevel-1=45\nlevel-2=50\nlevel-3=55\nlevel-4=60\nlevel-5=68\nlevel-6=75\nlevel-7=83\nlevel-max=OFF\n";
        assert_eq!(
            resolved(content),
            (
                settings_with_curve(
                    ThemeMode::Dark,
                    Layout::Compact,
                    [45, 50, 55, 60, 68, 75, 83],
                    None,
                ),
                false,
                true,
            )
        );
    }

    #[test]
    fn resolved_missing_keys_are_incomplete_not_invalid() {
        assert!(!resolved("").1);
        assert!(!resolved("").2);
        assert!(!resolved("theme=dark\n").2);
        assert!(!resolved("ui=compact\n").2);
        assert!(!resolved(
            "theme=dark\nui=compact\nlevel-1=45\nlevel-2=50\nlevel-3=55\nlevel-4=60\nlevel-5=68\nlevel-6=75\nlevel-max=90\n"
        )
        .2);
        assert!(!resolved(
            "theme=dark\nui=compact\nlevel-1=45\nlevel-2=50\nlevel-3=55\nlevel-4=60\nlevel-5=68\nlevel-6=75\nlevel-7=83\n"
        )
        .2);
    }

    #[test]
    fn resolved_invalid_values_are_flagged() {
        assert!(resolved("theme=system\nui=compact\n").1);
        assert!(resolved("theme=dark\nui=wide\n").1);
        assert!(resolved("theme=dark\nui=compact\nlevel-3=loud\n").1);
        assert!(resolved(
            "theme=dark\nui=compact\nlevel-1=45\nlevel-2=44\nlevel-3=55\nlevel-4=60\nlevel-5=68\nlevel-6=75\nlevel-7=83\nlevel-max=90\n"
        )
        .1);
        assert!(resolved(
            "theme=dark\nui=compact\nlevel-1=45\nlevel-2=50\nlevel-3=55\nlevel-4=60\nlevel-5=68\nlevel-6=75\nlevel-7=90\nlevel-max=83\n"
        )
        .1);
        assert!(resolved(
            "theme=dark\nui=compact\nlevel-1=45\nlevel-2=50\nlevel-3=55\nlevel-4=60\nlevel-5=68\nlevel-6=75\nlevel-7=83\nlevel-max=hot\n"
        )
        .1);
    }

    #[test]
    fn missing_file_creates_default_config() {
        let path = temp_path("missing");

        let loaded = load_from(&path).ok();

        assert_eq!(loaded, Some(LoadOutcome::Ready(Settings::default())));
        assert_eq!(fs::read_to_string(&path).ok(), Some(default_file()));
        let _ = fs::remove_file(&path);
    }

    #[test]
    fn missing_keys_gain_defaults_and_keep_valid_values() {
        let path = temp_path("missing-ui");
        fs::write(&path, "theme=light\n").ok();

        let loaded = load_from(&path).ok();

        assert_eq!(
            loaded,
            Some(LoadOutcome::Ready(settings(
                ThemeMode::Light,
                Layout::Compact
            )))
        );
        assert_eq!(
            fs::read_to_string(&path).ok(),
            Some(format!("theme=light\nui=compact\n{DEFAULT_LEVELS}"))
        );
        let _ = fs::remove_file(&path);
    }

    #[test]
    fn invalid_theme_is_invalid_and_keeps_file() {
        let path = temp_path("invalid-theme");
        let content = "theme=system\nui=default\n";
        fs::write(&path, content).ok();

        let loaded = load_from(&path).ok();

        assert_eq!(loaded, Some(LoadOutcome::Invalid));
        assert_eq!(fs::read_to_string(&path).ok(), Some(content.to_owned()));
        let _ = fs::remove_file(&path);
    }

    #[test]
    fn invalid_ui_is_invalid_and_keeps_file() {
        let path = temp_path("invalid-ui");
        let content = "theme=light\nui=wide\n";
        fs::write(&path, content).ok();

        let loaded = load_from(&path).ok();

        assert_eq!(loaded, Some(LoadOutcome::Invalid));
        assert_eq!(fs::read_to_string(&path).ok(), Some(content.to_owned()));
        let _ = fs::remove_file(&path);
    }

    #[test]
    fn invalid_smart_value_is_invalid_and_keeps_file() {
        let path = temp_path("invalid-smart");
        let content = "theme=dark\nui=compact\nlevel-1=45\nlevel-2=50\nlevel-3=loud\nlevel-4=60\nlevel-5=68\nlevel-6=75\nlevel-7=83\nlevel-max=90\n";
        fs::write(&path, content).ok();

        let loaded = load_from(&path).ok();

        assert_eq!(loaded, Some(LoadOutcome::Invalid));
        assert_eq!(fs::read_to_string(&path).ok(), Some(content.to_owned()));
        let _ = fs::remove_file(&path);
    }

    #[test]
    fn non_increasing_smart_value_is_invalid_and_keeps_file() {
        let path = temp_path("non-increasing-smart");
        let content = "theme=dark\nui=compact\nlevel-1=45\nlevel-2=44\nlevel-3=55\nlevel-4=60\nlevel-5=68\nlevel-6=75\nlevel-7=83\nlevel-max=90\n";
        fs::write(&path, content).ok();

        let loaded = load_from(&path).ok();

        assert_eq!(loaded, Some(LoadOutcome::Invalid));
        assert_eq!(fs::read_to_string(&path).ok(), Some(content.to_owned()));
        let _ = fs::remove_file(&path);
    }

    #[test]
    fn valid_file_is_read_without_rewrite() {
        let path = temp_path("valid");
        let content = "ui = default\ntheme = light\nlevel-6 = 75\nlevel-max = 90\nlevel-1 = 45\nlevel-2 = 50\nlevel-3 = 55\nlevel-4 = 60\nlevel-5 = 68\nlevel-7 = 83\n";
        fs::write(&path, content).ok();

        let loaded = load_from(&path).ok();

        assert_eq!(
            loaded,
            Some(LoadOutcome::Ready(settings(
                ThemeMode::Light,
                Layout::Default
            )))
        );
        assert_eq!(fs::read_to_string(&path).ok(), Some(content.to_owned()));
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
        let saved = settings_with_curve(
            ThemeMode::Light,
            Layout::Default,
            [40, 48, 55, 62, 70, 80, 90],
            Some(95),
        );

        save_to(&path, saved).ok();
        let loaded = load_from(&path).ok();

        assert_eq!(loaded, Some(LoadOutcome::Ready(saved)));
        assert_eq!(
            fs::read_to_string(&path).ok(),
            Some(
                "theme=light\nui=default\nlevel-1=40\nlevel-2=48\nlevel-3=55\nlevel-4=62\nlevel-5=70\nlevel-6=80\nlevel-7=90\nlevel-max=95\n"
                    .to_owned()
            )
        );
        let _ = fs::remove_file(&path);
    }

    #[test]
    fn save_then_load_round_trips_with_max_off() {
        let path = temp_path("roundtrip-off");
        let saved = settings_with_curve(
            ThemeMode::Light,
            Layout::Default,
            [40, 48, 55, 62, 70, 80, 90],
            None,
        );

        save_to(&path, saved).ok();
        let loaded = load_from(&path).ok();

        assert_eq!(loaded, Some(LoadOutcome::Ready(saved)));
        assert_eq!(
            fs::read_to_string(&path).ok(),
            Some(
                "theme=light\nui=default\nlevel-1=40\nlevel-2=48\nlevel-3=55\nlevel-4=62\nlevel-5=70\nlevel-6=80\nlevel-7=90\nlevel-max=off\n"
                    .to_owned()
            )
        );
        let _ = fs::remove_file(&path);
    }
}
