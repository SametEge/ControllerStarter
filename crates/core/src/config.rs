//! Configuration loading, validation, and atomic persistence.
//!
//! Preserves 100% compatibility with v1 `config.json` files, including the
//! legacy quirk where `steamLaunchArgs` could be serialized as a single JSON
//! string (`"-bigpicture"`) instead of a string array (`["-bigpicture"]`).

use std::fs;
use std::path::Path;

use serde::{Deserialize, Deserializer, Serialize};
use thiserror::Error;

/// Errors returned while saving `config.json`.
#[derive(Debug, Error)]
pub enum ConfigError {
    /// Failed to serialize configuration to JSON.
    #[error("failed to serialize config: {0}")]
    Serialize(#[from] serde_json::Error),

    /// Failed to write configuration to disk.
    #[error("failed to write config to {path}: {source}")]
    Io {
        /// Target file path.
        path: String,
        /// Underlying OS I/O error.
        #[source]
        source: std::io::Error,
    },
}

/// Complete user configuration stored in `config.json`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Config {
    /// UI language: `"auto"`, `"tr"`, or `"en"`.
    pub language: String,
    /// Optional explicit path to `steam.exe`. Empty string means auto-detect.
    pub steam_exe_path: String,
    /// Launch arguments passed to `steam.exe` (default `["-bigpicture"]`).
    #[serde(deserialize_with = "deserialize_string_or_vec")]
    pub steam_launch_args: Vec<String>,
    /// Controller polling interval in seconds.
    pub poll_interval_seconds: u64,
    /// Continuous connection duration before launching Steam.
    pub connect_debounce_seconds: u64,
    /// Disconnect grace period before closing games and Steam.
    pub disconnect_grace_seconds: u64,
    /// Whether to launch Steam if a controller is already connected at startup.
    pub launch_if_controller_already_connected_at_startup: bool,
    /// Close running Steam games when the controller disconnects.
    pub close_games_on_disconnect: bool,
    /// Shut down Steam when the controller disconnects.
    pub close_steam_on_disconnect: bool,
    /// Leave manually started Steam running on disconnect.
    pub close_steam_only_if_launched_by_this_tool: bool,
    /// Seconds to wait after `WM_CLOSE` before force-terminating a game.
    pub graceful_close_timeout_seconds: u64,
    /// Seconds to wait after `steam.exe -shutdown` before force-terminating Steam.
    pub steam_shutdown_timeout_seconds: u64,
    /// Show Windows notification balloons/toasts on session events.
    pub show_notifications: bool,
    /// Additional user-configured process names to close on disconnect.
    #[serde(deserialize_with = "deserialize_string_or_vec")]
    pub extra_game_process_names: Vec<String>,
    /// Process names that must never be closed.
    #[serde(deserialize_with = "deserialize_string_or_vec")]
    pub ignore_process_names: Vec<String>,
    /// Whether to write events to `logs/controller-starter.log`.
    pub log_enabled: bool,
    /// Log rotation threshold in KiB.
    pub log_max_size_kb: u64,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            language: "auto".to_owned(),
            steam_exe_path: String::new(),
            steam_launch_args: vec!["-bigpicture".to_owned()],
            poll_interval_seconds: 2,
            connect_debounce_seconds: 2,
            disconnect_grace_seconds: 20,
            launch_if_controller_already_connected_at_startup: false,
            close_games_on_disconnect: true,
            close_steam_on_disconnect: true,
            close_steam_only_if_launched_by_this_tool: false,
            graceful_close_timeout_seconds: 15,
            steam_shutdown_timeout_seconds: 30,
            show_notifications: true,
            extra_game_process_names: Vec::new(),
            ignore_process_names: vec![
                "steam".to_owned(),
                "steamwebhelper".to_owned(),
                "steamerrorreporter".to_owned(),
                "gameoverlayui".to_owned(),
            ],
            log_enabled: true,
            log_max_size_kb: 1024,
        }
    }
}

impl Config {
    /// Poll interval clamped to a safe range so `0` never creates a busy loop.
    #[must_use]
    pub fn safe_poll_interval_secs(&self) -> u64 {
        self.poll_interval_seconds.clamp(1, 60)
    }

    /// Disconnect grace period clamped to a safe range (`1..=3600` seconds).
    #[must_use]
    pub fn safe_disconnect_grace_secs(&self) -> u64 {
        self.disconnect_grace_seconds.clamp(1, 3600)
    }

    /// Connect debounce clamped to `0..=60` seconds.
    #[must_use]
    pub fn safe_connect_debounce_secs(&self) -> u64 {
        self.connect_debounce_seconds.min(60)
    }

    /// Graceful game close timeout clamped to `1..=300` seconds.
    #[must_use]
    pub fn safe_graceful_close_timeout_secs(&self) -> u64 {
        self.graceful_close_timeout_seconds.clamp(1, 300)
    }

    /// Steam shutdown timeout clamped to `1..=300` seconds.
    #[must_use]
    pub fn safe_steam_shutdown_timeout_secs(&self) -> u64 {
        self.steam_shutdown_timeout_seconds.clamp(1, 300)
    }

    /// Log rotation threshold clamped to `64..=102400` KiB.
    #[must_use]
    pub fn safe_log_max_size_kb(&self) -> u64 {
        self.log_max_size_kb.clamp(64, 102_400)
    }

    /// Returns `true` if `-bigpicture` is present in `steam_launch_args`.
    #[must_use]
    pub fn is_big_picture_enabled(&self) -> bool {
        self.steam_launch_args
            .iter()
            .any(|arg| arg.eq_ignore_ascii_case("-bigpicture"))
    }

    /// Adds or removes `-bigpicture` while preserving any other custom Steam flags.
    pub fn set_big_picture(&mut self, enabled: bool) {
        self.steam_launch_args
            .retain(|arg| !arg.eq_ignore_ascii_case("-bigpicture"));
        if enabled {
            self.steam_launch_args.insert(0, "-bigpicture".to_owned());
        }
    }
}

#[derive(Deserialize)]
#[serde(untagged)]
enum StringOrVec {
    One(String),
    Many(Vec<String>),
}

fn deserialize_string_or_vec<'de, D>(deserializer: D) -> Result<Vec<String>, D::Error>
where
    D: Deserializer<'de>,
{
    let opt = Option::<StringOrVec>::deserialize(deserializer)?;
    Ok(match opt {
        None => Vec::new(),
        Some(StringOrVec::One(s)) => s
            .split_whitespace()
            .filter(|part| !part.is_empty())
            .map(str::to_owned)
            .collect(),
        Some(StringOrVec::Many(items)) => items
            .into_iter()
            .map(|s| s.trim().to_owned())
            .filter(|s| !s.is_empty())
            .collect(),
    })
}

/// Loads `config.json` from `path`, returning `(config, optional_warning)`.
///
/// Missing files cleanly return `(Config::default(), None)`. Unreadable or
/// malformed files fall back to defaults and include a warning string for the
/// log.
#[must_use]
pub fn load_config(path: &Path) -> (Config, Option<String>) {
    if !path.exists() {
        return (Config::default(), None);
    }

    let raw = match fs::read_to_string(path) {
        Ok(text) => text,
        Err(err) => {
            return (
                Config::default(),
                Some(format!(
                    "config.json could not be read, using defaults: {err}"
                )),
            );
        }
    };

    // Strip UTF-8 BOM written by PowerShell 5.1's `Set-Content -Encoding UTF8`.
    let clean = raw.trim_start_matches('\u{feff}');
    match serde_json::from_str::<Config>(clean) {
        Ok(cfg) => (cfg, None),
        Err(err) => (
            Config::default(),
            Some(format!(
                "config.json could not be parsed, using defaults: {err}"
            )),
        ),
    }
}

/// Atomically writes `config` to `path` as pretty-printed UTF-8 JSON.
pub fn save_config(path: &Path, config: &Config) -> Result<(), ConfigError> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).map_err(|source| ConfigError::Io {
            path: parent.display().to_string(),
            source,
        })?;
    }

    let json = serde_json::to_string_pretty(config)?;
    let tmp_path = path.with_extension("json.tmp");
    fs::write(&tmp_path, format!("{json}\n")).map_err(|source| ConfigError::Io {
        path: tmp_path.display().to_string(),
        source,
    })?;

    if let Err(rename_err) = fs::rename(&tmp_path, path) {
        // Fallback if target is locked or rename across devices fails on Windows.
        let _ = fs::remove_file(&tmp_path);
        fs::write(path, format!("{json}\n")).map_err(|_| ConfigError::Io {
            path: path.display().to_string(),
            source: rename_err,
        })?;
    }

    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_legacy_v1_config_with_string_steam_args_and_bom() {
        let v1_json = "\u{feff}{\n\
            \"language\": \"tr\",\n\
            \"steamExePath\": \"C:\\\\Steam\\\\steam.exe\",\n\
            \"steamLaunchArgs\": \"-bigpicture\",\n\
            \"pollIntervalSeconds\": 0,\n\
            \"disconnectGraceSeconds\": 45,\n\
            \"extraGameProcessNames\": [],\n\
            \"ignoreProcessNames\": [\"steam\", \"gameoverlayui\"]\n\
        }";

        let dir = std::env::temp_dir().join(format!("cs_cfg_test_{}", std::process::id()));
        let _ = fs::create_dir_all(&dir);
        let file = dir.join("config.json");
        fs::write(&file, v1_json).unwrap();

        let (cfg, warn) = load_config(&file);
        assert!(warn.is_none(), "unexpected warning: {warn:?}");
        assert_eq!(cfg.language, "tr");
        assert_eq!(cfg.steam_exe_path, r"C:\Steam\steam.exe");
        assert_eq!(cfg.steam_launch_args, vec!["-bigpicture"]);
        assert!(cfg.is_big_picture_enabled());
        assert_eq!(cfg.safe_poll_interval_secs(), 1);
        assert_eq!(cfg.disconnect_grace_seconds, 45);
        assert!(cfg.close_games_on_disconnect);

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn corrupt_config_falls_back_to_defaults_with_warning() {
        let dir = std::env::temp_dir().join(format!("cs_cfg_bad_{}", std::process::id()));
        let _ = fs::create_dir_all(&dir);
        let file = dir.join("config.json");
        fs::write(&file, "{ not valid json").unwrap();

        let (cfg, warn) = load_config(&file);
        assert!(warn.is_some());
        assert_eq!(cfg, Config::default());

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn set_big_picture_preserves_other_args_and_roundtrips() {
        let mut cfg = Config::default();
        cfg.steam_launch_args.push("-silent".to_owned());
        cfg.set_big_picture(false);
        assert!(!cfg.is_big_picture_enabled());
        assert_eq!(cfg.steam_launch_args, vec!["-silent"]);

        cfg.set_big_picture(true);
        assert!(cfg.is_big_picture_enabled());
        assert_eq!(cfg.steam_launch_args, vec!["-bigpicture", "-silent"]);

        let dir = std::env::temp_dir().join(format!("cs_cfg_save_{}", std::process::id()));
        let _ = fs::create_dir_all(&dir);
        let file = dir.join("config.json");
        save_config(&file, &cfg).unwrap();

        let (loaded, warn) = load_config(&file);
        assert!(warn.is_none());
        assert_eq!(loaded, cfg);

        let _ = fs::remove_dir_all(&dir);
    }
}
