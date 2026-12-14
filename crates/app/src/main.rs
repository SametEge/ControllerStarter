//! Entrypoint and CLI mode dispatcher for `ControllerStarter.exe`.
//!
//! Modes:
//! - *(no args)*: ensures the lightweight tray daemon is running and opens/focuses the Dashboard window.
//! - `--minimized` / `--daemon`: runs the pure Win32 tray daemon silently (used by Windows Startup).
//! - `--window` / `--settings`: opens the on-demand `egui` Dashboard & Settings window.
//! - `--setup`: opens the first-run Setup & Settings window.
//! - `--once`: attaches to the parent console, prints a one-shot diagnostic report, and exits.

#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod daemon;
mod window;

use std::env;
use std::path::PathBuf;
use std::process::Command;

use controller_starter_core::autostart::is_autostart_enabled;
use controller_starter_core::config::load_config;
use controller_starter_core::ipc::{IpcRequest, send_request};
use controller_starter_core::paths::{AppPaths, set_app_user_model_id};
use controller_starter_core::process::{is_steam_running, list_game_processes};
use controller_starter_core::steam::{resolve_steam_exe, steam_library_game_dirs};
use controller_starter_core::xinput::{PadBattery, XInputReader};

#[derive(Debug, Default)]
struct CliArgs {
    minimized: bool,
    window: bool,
    setup: bool,
    once: bool,
    config_override: Option<PathBuf>,
    screenshot_out: Option<PathBuf>,
    lang_override: Option<String>,
    mock_state: Option<String>,
}

fn parse_args<I: IntoIterator<Item = String>>(args: I) -> CliArgs {
    let mut cli = CliArgs::default();
    let mut iter = args.into_iter().skip(1);

    while let Some(arg) = iter.next() {
        let lower = arg.to_ascii_lowercase();
        match lower.as_str() {
            "--minimized" | "--daemon" | "--tray" | "-minimized" => cli.minimized = true,
            "--window" | "--settings" | "-settings" => cli.window = true,
            "--setup" | "-setup" => {
                cli.window = true;
                cli.setup = true;
            }
            "--once" | "-once" => cli.once = true,
            "--config" | "-config" | "-configpath" => {
                if let Some(val) = iter.next() {
                    cli.config_override = Some(PathBuf::from(val));
                }
            }
            "--screenshot" => {
                if let Some(val) = iter.next() {
                    cli.screenshot_out = Some(PathBuf::from(val));
                    cli.window = true;
                }
            }
            "--lang" => {
                if let Some(val) = iter.next() {
                    cli.lang_override = Some(val);
                }
            }
            "--mock-state" => {
                if let Some(val) = iter.next() {
                    cli.mock_state = Some(val);
                }
            }
            _ => {}
        }
    }

    cli
}

fn main() {
    set_app_user_model_id();
    let cli = parse_args(env::args());
    let paths = AppPaths::resolve(cli.config_override.as_deref());

    if cli.once {
        run_once_diagnostics(&paths);
        return;
    }

    if cli.window {
        window::run_window(window::WindowOptions {
            paths,
            is_setup: cli.setup,
            lang_override: cli.lang_override,
            screenshot_out: cli.screenshot_out,
            mock_state: cli.mock_state,
        });
        return;
    }

    if cli.minimized {
        daemon::run_daemon(paths, false);
        return;
    }

    // Default interactive launch (Start Menu / Desktop / double-clicking exe):
    // If daemon is already active, tell it to show/focus the Dashboard window.
    if send_request(&IpcRequest::ShowWindow).is_some() {
        return;
    }

    // Otherwise spawn the lightweight tray daemon silently and open the Dashboard right away.
    let _ = Command::new(&paths.exe_path)
        .arg("--minimized")
        .arg("--config")
        .arg(&paths.config_path)
        .spawn();

    window::run_window(window::WindowOptions {
        paths,
        is_setup: false,
        lang_override: cli.lang_override,
        screenshot_out: None,
        mock_state: None,
    });
}

fn attach_parent_console() {
    #[cfg(windows)]
    {
        use windows_sys::Win32::Foundation::INVALID_HANDLE_VALUE;
        use windows_sys::Win32::System::Console::{
            ATTACH_PARENT_PROCESS, AttachConsole, GetStdHandle, STD_OUTPUT_HANDLE,
        };
        // Only attach to a parent console if stdout is not already wired to a redirected pipe.
        // SAFETY: Querying standard handle and attaching to parent console when absent.
        unsafe {
            let stdout_handle = GetStdHandle(STD_OUTPUT_HANDLE);
            if stdout_handle.is_null() || stdout_handle == INVALID_HANDLE_VALUE {
                let _ = AttachConsole(ATTACH_PARENT_PROCESS);
            }
        }
    }
}

fn run_once_diagnostics(paths: &AppPaths) {
    attach_parent_console();

    let (config, cfg_warn) = load_config(&paths.config_path);
    let xinput = XInputReader::new();
    let xi = xinput.poll();
    let steam_exe = resolve_steam_exe(&config.steam_exe_path);
    let steam_running = is_steam_running();
    let game_dirs = steam_library_game_dirs(steam_exe.as_deref());
    let games = list_game_processes(&config, steam_exe.as_deref());

    let slot_summary: Vec<String> = xi
        .slots
        .iter()
        .filter(|s| s.connected)
        .map(|s| {
            let bat = match s.battery.unwrap_or(PadBattery::Unknown) {
                PadBattery::Wired => "wired",
                PadBattery::Full => "full",
                PadBattery::Medium => "medium",
                PadBattery::Low => "low",
                PadBattery::Empty => "empty",
                PadBattery::Unknown => "unknown",
            };
            format!("P{} ({bat})", s.index + 1)
        })
        .collect();

    println!();
    println!("Controller Starter v2 - status");
    println!("------------------------------");
    if let Some(w) = cfg_warn {
        println!("Config warning       : {w}");
    }
    println!("Config path          : {}", paths.config_path.display());
    println!("Controller connected : {}", xi.any_connected());
    println!(
        "Pads detected        : {} {}",
        xi.connected_count(),
        if slot_summary.is_empty() {
            String::new()
        } else {
            format!("[{}]", slot_summary.join(", "))
        }
    );
    println!("XInput backend       : {}", xi.backend);
    println!(
        "Steam executable     : {}",
        steam_exe
            .as_ref()
            .map(|p| p.display().to_string())
            .unwrap_or_else(|| "NOT FOUND".to_owned())
    );
    println!("Steam running        : {steam_running}");
    println!("Autostart enabled    : {}", is_autostart_enabled());
    println!(
        "Game folders         : {}",
        if game_dirs.is_empty() {
            "(none)".to_owned()
        } else {
            game_dirs.join(" | ")
        }
    );
    println!(
        "Detected games       : {}",
        if games.is_empty() {
            "(none)".to_owned()
        } else {
            games
                .iter()
                .map(|g| format!("{} (PID {})", g.display_name, g.pid))
                .collect::<Vec<_>>()
                .join(", ")
        }
    );
    println!();
    let _ = std::io::Write::flush(&mut std::io::stdout());
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_all_cli_modes() {
        let a = parse_args([
            "exe".into(),
            "--once".into(),
            "--config".into(),
            "foo.json".into(),
        ]);
        assert!(a.once);
        assert_eq!(a.config_override, Some(PathBuf::from("foo.json")));

        let b = parse_args(["exe".into(), "--minimized".into()]);
        assert!(b.minimized);
        assert!(!b.window);

        let c = parse_args(["exe".into(), "-Setup".into()]);
        assert!(c.setup);
        assert!(c.window);
    }
}
