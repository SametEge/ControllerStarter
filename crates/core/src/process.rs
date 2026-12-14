//! Narrow, safe Windows process enumeration and graceful shutdown.
//!
//! Only processes whose executable lives inside a Steam library's
//! `steamapps\common\` directory (or explicitly listed in
//! `extraGameProcessNames`) are ever touched.

use std::collections::HashSet;
use std::path::Path;
use std::thread;
use std::time::{Duration, Instant};

use serde::{Deserialize, Serialize};

use crate::config::Config;
use crate::logging::Logger;
use crate::steam::{request_steam_shutdown, steam_library_game_dirs};

/// Lightweight snapshot of a running Windows process.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RunningProcess {
    /// OS process ID.
    pub pid: u32,
    /// Image file name (e.g. `eldenring.exe`).
    pub name: String,
    /// Full executable path if readable.
    pub exe_path: Option<String>,
}

/// Detected Steam (or user-listed extra) game process.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GameProcess {
    /// OS process ID.
    pub pid: u32,
    /// Executable name (e.g. `Hades.exe`).
    pub name: String,
    /// Human-friendly display name (folder name under `steamapps\common\` if available).
    pub display_name: String,
    /// Full path if known.
    pub path: Option<String>,
}

fn normalize_proc_name(name: &str) -> String {
    let lower = name.trim().to_ascii_lowercase();
    lower.strip_suffix(".exe").unwrap_or(&lower).to_owned()
}

fn extract_game_display_name(
    exe_path: Option<&str>,
    game_dirs: &[String],
    fallback_name: &str,
) -> String {
    if let Some(full) = exe_path {
        let lower = full.to_ascii_lowercase();
        for dir in game_dirs {
            if lower.starts_with(dir) {
                // Grab the first path component right after `...\steamapps\common\`,
                // preserving original capitalization from `full`.
                let rest = &full[dir.len()..];
                if let Some(folder) = rest.split(['\\', '/']).find(|seg| !seg.is_empty()) {
                    return folder.to_owned();
                }
            }
        }
    }

    fallback_name
        .strip_suffix(".exe")
        .or_else(|| fallback_name.strip_suffix(".EXE"))
        .unwrap_or(fallback_name)
        .to_owned()
}

/// Pure, unit-testable filter deciding which processes count as closeable games.
#[must_use]
pub fn find_game_processes_in(
    processes: &[RunningProcess],
    game_dirs: &[String],
    extra_names: &[String],
    ignore_names: &[String],
    self_pid: u32,
) -> Vec<GameProcess> {
    let ignore: HashSet<String> = ignore_names
        .iter()
        .map(|s| normalize_proc_name(s))
        .filter(|s| !s.is_empty())
        .collect();

    let extra: HashSet<String> = extra_names
        .iter()
        .map(|s| normalize_proc_name(s))
        .filter(|s| !s.is_empty())
        .collect();

    // Ensure every library dir is normalized lowercase with trailing backslash so
    // `steamapps\common_other\` can never match `steamapps\common\`.
    let norm_dirs: Vec<String> = game_dirs
        .iter()
        .filter(|d| !d.trim().is_empty())
        .map(|d| {
            let mut s = d.trim().replace('/', r"\").to_ascii_lowercase();
            if !s.ends_with('\\') {
                s.push('\\');
            }
            s
        })
        .collect();

    let mut result = Vec::new();
    for proc in processes {
        if proc.pid <= 4 || proc.pid == self_pid {
            continue;
        }

        let norm_name = normalize_proc_name(&proc.name);
        if norm_name.is_empty() || ignore.contains(&norm_name) {
            continue;
        }

        let mut is_game = extra.contains(&norm_name);
        if !is_game && let Some(exe) = proc.exe_path.as_deref() {
            let lower_exe = exe.replace('/', r"\").to_ascii_lowercase();
            is_game = norm_dirs.iter().any(|dir| lower_exe.starts_with(dir));
        }

        if is_game {
            let display_name =
                extract_game_display_name(proc.exe_path.as_deref(), &norm_dirs, &proc.name);
            result.push(GameProcess {
                pid: proc.pid,
                name: proc.name.clone(),
                display_name,
                path: proc.exe_path.clone(),
            });
        }
    }

    result
}

/// Enumerates all running Windows processes using ToolHelp32 + `QueryFullProcessImageNameW`.
#[must_use]
pub fn enumerate_processes() -> Vec<RunningProcess> {
    #[cfg(windows)]
    {
        use windows_sys::Win32::Foundation::{CloseHandle, INVALID_HANDLE_VALUE};
        use windows_sys::Win32::System::Diagnostics::ToolHelp::{
            CreateToolhelp32Snapshot, PROCESSENTRY32W, Process32FirstW, Process32NextW,
            TH32CS_SNAPPROCESS,
        };

        // SAFETY: Creating a read-only process snapshot.
        let snapshot = unsafe { CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0) };
        if snapshot == INVALID_HANDLE_VALUE || snapshot.is_null() {
            return Vec::new();
        }

        let mut entry: PROCESSENTRY32W = unsafe { std::mem::zeroed() };
        entry.dwSize = std::mem::size_of::<PROCESSENTRY32W>() as u32;

        let mut list = Vec::new();
        // SAFETY: `entry.dwSize` is initialized and `snapshot` is valid.
        if unsafe { Process32FirstW(snapshot, &mut entry) } != 0 {
            loop {
                let len = entry
                    .szExeFile
                    .iter()
                    .position(|&c| c == 0)
                    .unwrap_or(entry.szExeFile.len());
                let name = String::from_utf16_lossy(&entry.szExeFile[..len]);
                let pid = entry.th32ProcessID;
                let exe_path = if pid > 4 {
                    query_process_image_path(pid)
                } else {
                    None
                };

                list.push(RunningProcess {
                    pid,
                    name,
                    exe_path,
                });

                // SAFETY: `snapshot` and `entry` remain valid.
                if unsafe { Process32NextW(snapshot, &mut entry) } == 0 {
                    break;
                }
            }
        }

        // SAFETY: Closing snapshot handle.
        unsafe {
            CloseHandle(snapshot);
        }
        list
    }

    #[cfg(not(windows))]
    {
        Vec::new()
    }
}

#[cfg(windows)]
fn query_process_image_path(pid: u32) -> Option<String> {
    use windows_sys::Win32::Foundation::CloseHandle;
    use windows_sys::Win32::System::Threading::{
        OpenProcess, PROCESS_QUERY_LIMITED_INFORMATION, QueryFullProcessImageNameW,
    };

    // SAFETY: Requesting limited query permission on `pid`.
    let handle = unsafe { OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid) };
    if handle.is_null() {
        return None;
    }

    let mut buf = vec![0u16; 1024];
    let mut size = buf.len() as u32;
    // SAFETY: `handle` is valid and `buf` has length `size`.
    let ok = unsafe { QueryFullProcessImageNameW(handle, 0, buf.as_mut_ptr(), &mut size) };
    // SAFETY: Closing process handle.
    unsafe {
        CloseHandle(handle);
    }

    if ok == 0 || size == 0 {
        return None;
    }

    Some(String::from_utf16_lossy(&buf[..size as usize]))
}

/// Lists currently running Steam games (plus configured extra game processes).
#[must_use]
pub fn list_game_processes(config: &Config, steam_exe: Option<&Path>) -> Vec<GameProcess> {
    let procs = enumerate_processes();
    let dirs = steam_library_game_dirs(steam_exe);
    find_game_processes_in(
        &procs,
        &dirs,
        &config.extra_game_process_names,
        &config.ignore_process_names,
        std::process::id(),
    )
}

/// Returns `true` if `steam.exe` is currently running.
#[must_use]
pub fn is_steam_running() -> bool {
    enumerate_processes()
        .iter()
        .any(|p| p.name.eq_ignore_ascii_case("steam.exe"))
}

/// Returns `true` if the given process ID is still alive.
#[must_use]
pub fn is_process_alive(pid: u32) -> bool {
    #[cfg(windows)]
    {
        use windows_sys::Win32::Foundation::{CloseHandle, STILL_ACTIVE};
        use windows_sys::Win32::System::Threading::{
            GetExitCodeProcess, OpenProcess, PROCESS_QUERY_LIMITED_INFORMATION,
        };

        // SAFETY: Query-only open on `pid`.
        let handle = unsafe { OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid) };
        if handle.is_null() {
            return false;
        }
        let mut exit_code: u32 = 0;
        // SAFETY: `handle` is valid.
        let ok = unsafe { GetExitCodeProcess(handle, &mut exit_code) };
        // SAFETY: Closing handle.
        unsafe {
            CloseHandle(handle);
        }
        ok != 0 && exit_code == STILL_ACTIVE as u32
    }

    #[cfg(not(windows))]
    {
        let _ = pid;
        false
    }
}

/// Posts `WM_CLOSE` to all visible top-level windows belonging to `pid`.
pub fn request_close_main_windows(pid: u32) -> bool {
    #[cfg(windows)]
    {
        use windows_sys::Win32::Foundation::{HWND, LPARAM};
        use windows_sys::Win32::UI::WindowsAndMessaging::{
            EnumWindows, GetWindowThreadProcessId, IsWindowVisible, PostMessageW, WM_CLOSE,
        };

        struct Target {
            pid: u32,
            sent: bool,
        }

        unsafe extern "system" fn enum_proc(hwnd: HWND, lparam: LPARAM) -> i32 {
            // SAFETY: `lparam` points to our stack-allocated `Target`.
            let target = unsafe { &mut *(lparam as *mut Target) };
            let mut win_pid: u32 = 0;
            // SAFETY: Valid HWND passed by `EnumWindows`.
            unsafe {
                GetWindowThreadProcessId(hwnd, &mut win_pid);
            }
            if win_pid == target.pid && unsafe { IsWindowVisible(hwnd) } != 0 {
                // SAFETY: Posting `WM_CLOSE` asynchronously cannot deadlock.
                unsafe {
                    PostMessageW(hwnd, WM_CLOSE, 0, 0);
                }
                target.sent = true;
            }
            1
        }

        let mut target = Target { pid, sent: false };
        // SAFETY: `target` lives for the entire synchronous `EnumWindows` call.
        unsafe {
            EnumWindows(Some(enum_proc), (&mut target as *mut Target) as LPARAM);
        }
        target.sent
    }

    #[cfg(not(windows))]
    {
        let _ = pid;
        false
    }
}

/// Force-terminates `pid` using `TerminateProcess`.
pub fn force_terminate_pid(pid: u32) -> bool {
    #[cfg(windows)]
    {
        use windows_sys::Win32::Foundation::CloseHandle;
        use windows_sys::Win32::System::Threading::{
            OpenProcess, PROCESS_TERMINATE, TerminateProcess,
        };

        // SAFETY: Opening process strictly for termination.
        let handle = unsafe { OpenProcess(PROCESS_TERMINATE, 0, pid) };
        if handle.is_null() {
            return false;
        }
        // SAFETY: `handle` is valid.
        let ok = unsafe { TerminateProcess(handle, 1) };
        // SAFETY: Closing handle.
        unsafe {
            CloseHandle(handle);
        }
        ok != 0
    }

    #[cfg(not(windows))]
    {
        let _ = pid;
        false
    }
}

/// Closes all detected Steam games politely (`WM_CLOSE`), waits up to
/// `gracefulCloseTimeoutSeconds`, then force-terminates any still running.
pub fn stop_game_processes(config: &Config, steam_exe: Option<&Path>, logger: &Logger) {
    let games = list_game_processes(config, steam_exe);
    if games.is_empty() {
        logger.info("No running Steam game found.");
        return;
    }

    for game in &games {
        logger.info(&format!(
            "Closing game: {} (PID {})",
            game.display_name, game.pid
        ));
        let _ = request_close_main_windows(game.pid);
    }

    let deadline = Instant::now() + Duration::from_secs(config.safe_graceful_close_timeout_secs());
    while Instant::now() < deadline {
        if games.iter().all(|g| !is_process_alive(g.pid)) {
            logger.info("All games closed gracefully.");
            return;
        }
        thread::sleep(Duration::from_millis(250));
    }

    for game in &games {
        if is_process_alive(game.pid) {
            logger.warn(&format!(
                "Game did not exit in time, terminating: {} (PID {})",
                game.name, game.pid
            ));
            if !force_terminate_pid(game.pid) {
                logger.error(&format!("Could not terminate PID {}", game.pid));
            }
        }
    }
}

/// Shuts down Steam cleanly (`steam.exe -shutdown`), waiting up to
/// `steamShutdownTimeoutSeconds` before force-terminating `steam.exe` and
/// `steamwebhelper.exe`.
pub fn stop_steam_process(config: &Config, steam_exe: Option<&Path>, logger: &Logger) {
    if !is_steam_running() {
        logger.info("Steam is not running.");
        return;
    }

    request_steam_shutdown(steam_exe, logger);

    let deadline = Instant::now() + Duration::from_secs(config.safe_steam_shutdown_timeout_secs());
    while Instant::now() < deadline {
        if !is_steam_running() {
            logger.info("Steam closed cleanly.");
            return;
        }
        thread::sleep(Duration::from_millis(300));
    }

    logger.warn("Steam did not exit in time, terminating.");
    for proc in enumerate_processes() {
        if proc.name.eq_ignore_ascii_case("steam.exe")
            || proc.name.eq_ignore_ascii_case("steamwebhelper.exe")
        {
            let _ = force_terminate_pid(proc.pid);
        }
    }
}

/// Force-stops any running `ControllerStarter.exe` instances (excluding `self_pid`).
/// Used by the installer/uninstaller as a fallback after polite IPC `Shutdown`.
pub fn terminate_other_controller_starter_processes() {
    let self_pid = std::process::id();
    for proc in enumerate_processes() {
        if proc.pid != self_pid && proc.name.eq_ignore_ascii_case("ControllerStarter.exe") {
            let _ = force_terminate_pid(proc.pid);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn matches_only_steam_common_games_and_extra_while_respecting_ignores_and_boundaries() {
        let procs = vec![
            RunningProcess {
                pid: 4,
                name: "System".into(),
                exe_path: None,
            },
            RunningProcess {
                pid: 999,
                name: "ControllerStarter.exe".into(),
                exe_path: Some(
                    r"D:\SteamLibrary\steamapps\common\FakeSelf\ControllerStarter.exe".into(),
                ),
            },
            RunningProcess {
                pid: 1001,
                name: "steam.exe".into(),
                exe_path: Some(r"C:\Program Files (x86)\Steam\steam.exe".into()),
            },
            RunningProcess {
                pid: 1002,
                name: "GameOverlayUI.exe".into(),
                exe_path: Some(
                    r"C:\Program Files (x86)\Steam\steamapps\common\SomeGame\GameOverlayUI.exe"
                        .into(),
                ),
            },
            RunningProcess {
                pid: 1003,
                name: "eldenring.exe".into(),
                exe_path: Some(
                    r"D:\SteamLibrary\steamapps\common\ELDEN RING\Game\eldenring.exe".into(),
                ),
            },
            RunningProcess {
                pid: 1004,
                name: "not_a_game.exe".into(),
                exe_path: Some(
                    r"D:\SteamLibrary\steamapps\common_other\tool\not_a_game.exe".into(),
                ),
            },
            RunningProcess {
                pid: 1005,
                name: "RiotClientServices.exe".into(),
                exe_path: Some(r"C:\Riot Games\Riot Client\RiotClientServices.exe".into()),
            },
            RunningProcess {
                pid: 1006,
                name: "notepad.exe".into(),
                exe_path: Some(r"C:\Windows\System32\notepad.exe".into()),
            },
        ];

        let dirs = vec![
            r"c:\program files (x86)\steam\steamapps\common\".into(),
            r"d:\steamlibrary\steamapps\common".into(), // missing trailing backslash handled safely
        ];
        let extra = vec!["RiotClientServices.exe".into()];
        let ignore = vec!["steam".into(), "gameoverlayui".into()];

        let found = find_game_processes_in(&procs, &dirs, &extra, &ignore, 999);
        assert_eq!(found.len(), 2);
        assert_eq!(found[0].pid, 1003);
        assert_eq!(found[0].display_name, "ELDEN RING");
        assert_eq!(found[1].pid, 1005);
        assert_eq!(found[1].display_name, "RiotClientServices");
    }
}
