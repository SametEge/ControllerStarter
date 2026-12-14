//! Windows Startup-folder autostart registration, `StartupApproved` inspection,
//! COM `.lnk` shortcut creation, and legacy v1 scheduled task cleanup.

use std::env;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use thiserror::Error;

use crate::logging::Logger;

/// Shortcut filename inside the Windows Startup folder.
pub const STARTUP_SHORTCUT_NAME: &str = "Controller Starter.lnk";

/// Legacy v1 Task Scheduler entry name removed automatically on enable/disable.
pub const LEGACY_TASK_NAME: &str = "ControllerStarter";

/// Errors returned during shortcut or autostart registration.
#[derive(Debug, Error)]
pub enum AutostartError {
    /// Windows COM/shortcut creation failed.
    #[error("failed to create shortcut at {path}: {detail}")]
    Shortcut {
        /// Destination `.lnk` path.
        path: String,
        /// Underlying error description.
        detail: String,
    },

    /// Filesystem error.
    #[error("filesystem error: {0}")]
    Io(#[from] std::io::Error),
}

/// Returns `%APPDATA%\Microsoft\Windows\Start Menu\Programs\Startup\Controller Starter.lnk`.
#[must_use]
pub fn startup_shortcut_path() -> PathBuf {
    let appdata = env::var_os("APPDATA")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from(r"C:\Users\Public\AppData\Roaming"));
    appdata
        .join("Microsoft")
        .join("Windows")
        .join("Start Menu")
        .join("Programs")
        .join("Startup")
        .join(STARTUP_SHORTCUT_NAME)
}

/// Returns `%APPDATA%\Microsoft\Windows\Start Menu\Programs\Controller Starter.lnk`.
#[must_use]
pub fn start_menu_shortcut_path() -> PathBuf {
    let appdata = env::var_os("APPDATA")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from(r"C:\Users\Public\AppData\Roaming"));
    appdata
        .join("Microsoft")
        .join("Windows")
        .join("Start Menu")
        .join("Programs")
        .join(STARTUP_SHORTCUT_NAME)
}

/// Returns `%USERPROFILE%\Desktop\Controller Starter.lnk`.
#[must_use]
pub fn desktop_shortcut_path() -> PathBuf {
    let profile = env::var_os("USERPROFILE")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from(r"C:\Users\Public"));
    profile.join("Desktop").join(STARTUP_SHORTCUT_NAME)
}

/// Checks Windows' `StartupApproved\StartupFolder` registry entry to see whether
/// the user disabled the Startup shortcut in Task Manager or Settings.
#[must_use]
pub fn is_startup_shortcut_approved() -> bool {
    #[cfg(windows)]
    {
        use windows_sys::Win32::System::Registry::{
            HKEY, HKEY_CURRENT_USER, KEY_READ, REG_BINARY, RegCloseKey, RegOpenKeyExW,
            RegQueryValueExW,
        };

        use crate::paths::to_wide_null;

        let subkey = to_wide_null(
            r"Software\Microsoft\Windows\CurrentVersion\Explorer\StartupApproved\StartupFolder",
        );
        let value_name = to_wide_null(STARTUP_SHORTCUT_NAME);
        let mut hkey: HKEY = std::ptr::null_mut();

        // SAFETY: Null-terminated UTF-16 key name.
        if unsafe { RegOpenKeyExW(HKEY_CURRENT_USER, subkey.as_ptr(), 0, KEY_READ, &mut hkey) } != 0
            || hkey.is_null()
        {
            return true;
        }

        let mut reg_type = 0u32;
        let mut buf = [0u8; 32];
        let mut len = buf.len() as u32;
        // SAFETY: `hkey` is open and `buf` has size `len`.
        let status = unsafe {
            RegQueryValueExW(
                hkey,
                value_name.as_ptr(),
                std::ptr::null_mut(),
                &mut reg_type,
                buf.as_mut_ptr(),
                &mut len,
            )
        };
        // SAFETY: Closing registry key handle.
        unsafe {
            RegCloseKey(hkey);
        }

        if status == 0 && reg_type == REG_BINARY && len > 0 {
            // Low bit set in the first byte means disabled in Task Manager / Settings.
            return (buf[0] & 1) == 0;
        }
        true
    }

    #[cfg(not(windows))]
    {
        true
    }
}

/// Clears any disabled mark in `StartupApproved\StartupFolder` so re-enabling
/// autostart from inside Controller Starter takes effect cleanly.
pub fn clear_startup_disabled_mark() {
    #[cfg(windows)]
    {
        use windows_sys::Win32::System::Registry::{
            HKEY, HKEY_CURRENT_USER, KEY_SET_VALUE, RegCloseKey, RegDeleteValueW, RegOpenKeyExW,
        };

        use crate::paths::to_wide_null;

        let subkey = to_wide_null(
            r"Software\Microsoft\Windows\CurrentVersion\Explorer\StartupApproved\StartupFolder",
        );
        let value_name = to_wide_null(STARTUP_SHORTCUT_NAME);
        let mut hkey: HKEY = std::ptr::null_mut();

        // SAFETY: Null-terminated UTF-16 subkey.
        if unsafe {
            RegOpenKeyExW(
                HKEY_CURRENT_USER,
                subkey.as_ptr(),
                0,
                KEY_SET_VALUE,
                &mut hkey,
            )
        } == 0
            && !hkey.is_null()
        {
            // SAFETY: `hkey` is valid.
            unsafe {
                let _ = RegDeleteValueW(hkey, value_name.as_ptr());
                RegCloseKey(hkey);
            }
        }
    }
}

/// Returns `true` if Controller Starter is configured to start with Windows.
#[must_use]
pub fn is_autostart_enabled() -> bool {
    let shortcut = startup_shortcut_path();
    if shortcut.is_file() {
        return is_startup_shortcut_approved();
    }
    has_legacy_scheduled_task()
}

/// Checks if the legacy v1 `ControllerStarter` Scheduled Task exists.
#[must_use]
pub fn has_legacy_scheduled_task() -> bool {
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;

        Command::new("schtasks.exe")
            .args(["/Query", "/TN", LEGACY_TASK_NAME])
            .creation_flags(CREATE_NO_WINDOW)
            .output()
            .map(|o| o.status.success())
            .unwrap_or(false)
    }

    #[cfg(not(windows))]
    {
        false
    }
}

/// Removes the legacy v1 Scheduled Task if present so autostart never fires twice.
pub fn remove_legacy_scheduled_task(logger: Option<&Logger>) {
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;

        if !has_legacy_scheduled_task() {
            return;
        }
        if let Ok(out) = Command::new("schtasks.exe")
            .args(["/Delete", "/TN", LEGACY_TASK_NAME, "/F"])
            .creation_flags(CREATE_NO_WINDOW)
            .output()
            && out.status.success()
            && let Some(log) = logger
        {
            log.info("Removed legacy scheduled task 'ControllerStarter'.");
        }
    }

    #[cfg(not(windows))]
    {
        let _ = logger;
    }
}

/// Creates a Windows `.lnk` shell shortcut using COM (`IShellLinkW` + `IPersistFile`).
pub fn create_shortcut(
    shortcut_path: &Path,
    target_exe: &Path,
    arguments: &str,
    working_dir: &Path,
    icon_path: &Path,
    description: &str,
) -> Result<(), AutostartError> {
    if let Some(parent) = shortcut_path.parent() {
        fs::create_dir_all(parent)?;
    }

    #[cfg(windows)]
    {
        use windows::Win32::System::Com::{
            CLSCTX_INPROC_SERVER, COINIT_APARTMENTTHREADED, CoCreateInstance, CoInitializeEx,
            CoUninitialize, IPersistFile,
        };
        use windows::Win32::UI::Shell::{IShellLinkW, ShellLink};
        use windows::core::{HSTRING, Interface};

        // SAFETY: COM apartment initialization paired with `CoUninitialize` only when we initialized it.
        let init_hr = unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED) };
        let should_uninit = init_hr.is_ok();

        let res = (|| -> Result<(), String> {
            // SAFETY: Creating standard Windows `ShellLink` COM object.
            let link: IShellLinkW = unsafe {
                CoCreateInstance(&ShellLink, None, CLSCTX_INPROC_SERVER)
                    .map_err(|e| format!("CoCreateInstance(ShellLink): {e}"))?
            };

            let target_h = HSTRING::from(target_exe.as_os_str());
            let args_h = HSTRING::from(arguments);
            let dir_h = HSTRING::from(working_dir.as_os_str());
            let icon_h = HSTRING::from(icon_path.as_os_str());
            let desc_h = HSTRING::from(description);

            // SAFETY: Calling standard `IShellLinkW` setters with valid wide strings.
            unsafe {
                link.SetPath(&target_h).map_err(|e| e.to_string())?;
                link.SetArguments(&args_h).map_err(|e| e.to_string())?;
                link.SetWorkingDirectory(&dir_h)
                    .map_err(|e| e.to_string())?;
                link.SetIconLocation(&icon_h, 0)
                    .map_err(|e| e.to_string())?;
                link.SetDescription(&desc_h).map_err(|e| e.to_string())?;
            }

            let persist: IPersistFile = link.cast().map_err(|e| e.to_string())?;
            let out_h = HSTRING::from(shortcut_path.as_os_str());
            // SAFETY: Saving `.lnk` file via `IPersistFile::Save`.
            unsafe {
                persist.Save(&out_h, true).map_err(|e| e.to_string())?;
            }
            Ok(())
        })();

        if should_uninit {
            // SAFETY: Paired with successful `CoInitializeEx` above.
            unsafe {
                CoUninitialize();
            }
        }

        res.map_err(|detail| AutostartError::Shortcut {
            path: shortcut_path.display().to_string(),
            detail,
        })
    }

    #[cfg(not(windows))]
    {
        let _ = (target_exe, arguments, working_dir, icon_path, description);
        Ok(())
    }
}

/// Enables Windows autostart by creating a Startup-folder shortcut pointing
/// directly to `exe_path --minimized`, clearing any disabled flag, and removing
/// any legacy v1 Scheduled Task.
pub fn enable_autostart(exe_path: &Path, logger: Option<&Logger>) -> Result<(), AutostartError> {
    remove_legacy_scheduled_task(logger);

    let working_dir = exe_path.parent().unwrap_or_else(|| Path::new("."));
    let shortcut = startup_shortcut_path();
    create_shortcut(
        &shortcut,
        exe_path,
        "--minimized",
        working_dir,
        exe_path,
        "Launches Steam when an Xbox controller connects, and closes the game and Steam when it disconnects.",
    )?;
    clear_startup_disabled_mark();

    if let Some(log) = logger {
        log.info("Autostart enabled (Startup folder shortcut).");
    }
    Ok(())
}

/// Disables Windows autostart by removing both the Startup-folder shortcut and
/// any legacy v1 Scheduled Task.
pub fn disable_autostart(logger: Option<&Logger>) -> Result<(), AutostartError> {
    remove_legacy_scheduled_task(logger);

    let shortcut = startup_shortcut_path();
    if shortcut.is_file() {
        fs::remove_file(&shortcut)?;
        if let Some(log) = logger {
            log.info("Autostart disabled (Startup shortcut removed).");
        }
    }
    Ok(())
}
