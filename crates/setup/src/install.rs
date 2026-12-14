//! Per-user installation, v1 -> v2 upgrade migration, and clean uninstallation.

use std::env;
use std::fs;
use std::io::{self, Read};
use std::path::{Path, PathBuf};
use std::process::Command;
use std::thread;
use std::time::Duration;

use controller_starter_core::autostart::{
    create_shortcut, desktop_shortcut_path, disable_autostart, enable_autostart,
    remove_legacy_scheduled_task, start_menu_shortcut_path,
};
use controller_starter_core::ipc::{IpcRequest, send_request};
use controller_starter_core::paths::to_wide_null;
use controller_starter_core::process::terminate_other_controller_starter_processes;
use flate2::read::DeflateDecoder;

include!(concat!(env!("OUT_DIR"), "/payload_meta.rs"));

const APP_PAYLOAD_DEFLATE: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/app_payload.deflate"));
const LICENSE_PAYLOAD_DEFLATE: &[u8] =
    include_bytes!(concat!(env!("OUT_DIR"), "/license_payload.deflate"));

/// Product display name in Windows *Apps & features*.
pub const PRODUCT_NAME: &str = "Controller Starter";
/// Product version recorded in HKCU Uninstall registry.
pub const PRODUCT_VERSION: &str = env!("CARGO_PKG_VERSION");
/// Per-user uninstall registry key.
pub const UNINSTALL_REG_KEY: &str =
    r"Software\Microsoft\Windows\CurrentVersion\Uninstall\ControllerStarter";
/// Installed application binary filename.
pub const APP_EXE_NAME: &str = "ControllerStarter.exe";
/// Installed copy of the uninstaller.
pub const UNINSTALLER_EXE_NAME: &str = "Uninstall.exe";

/// Legacy v1 files cleaned up automatically when upgrading over an earlier install.
/// Note: `config.json` is intentionally NEVER in this list so user settings persist.
pub const LEGACY_V1_FILES: &[&str] = &[
    "ControllerStarterApp.ps1",
    "ControllerStarter.ps1",
    "Core.ps1",
    "Install.ps1",
    "Uninstall.ps1",
    "Setup.bat",
    "Uninstall.bat",
    "app.ico",
];

/// Installation parameters chosen in the wizard.
#[derive(Debug, Clone)]
pub struct InstallOptions {
    pub install_dir: PathBuf,
    pub auto_start: bool,
    pub desktop_shortcut: bool,
    pub launch_after: bool,
}

/// Progress stages emitted during installation.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum InstallStep {
    StopExisting,
    ExtractFiles,
    CreateShortcuts,
    RegisterUninstall,
    ConfigureAutostart,
    Done,
}

impl InstallStep {
    #[must_use]
    pub const fn progress_01(self) -> f32 {
        match self {
            Self::StopExisting => 0.14,
            Self::ExtractFiles => 0.38,
            Self::CreateShortcuts => 0.62,
            Self::RegisterUninstall => 0.80,
            Self::ConfigureAutostart => 0.92,
            Self::Done => 1.0,
        }
    }
}

/// Keeps the payload marker referenced in release binaries so CI verification can confirm embedding.
#[must_use]
pub fn payload_marker() -> &'static str {
    PAYLOAD_MARKER
}

/// Decompresses a deflate-encoded embedded payload.
pub fn decompress_payload(compressed: &[u8]) -> io::Result<Vec<u8>> {
    let mut decoder = DeflateDecoder::new(compressed);
    let mut out = Vec::new();
    decoder.read_to_end(&mut out)?;
    Ok(out)
}

/// Stops any running Controller Starter daemon cleanly via IPC, falling back to termination.
pub fn stop_running_instances() {
    if send_request(&IpcRequest::Shutdown).is_some() {
        thread::sleep(Duration::from_millis(600));
    }
    terminate_other_controller_starter_processes();
    thread::sleep(Duration::from_millis(200));
}

/// Removes obsolete v1 PowerShell/batch files from `install_dir` while preserving `config.json`.
pub fn clean_legacy_v1_files(install_dir: &Path) {
    for name in LEGACY_V1_FILES {
        let candidate = install_dir.join(name);
        if candidate.is_file() {
            let _ = fs::remove_file(candidate);
        }
    }
}

/// Performs the full per-user installation (or in-place v1 -> v2 upgrade).
pub fn perform_install<F>(opts: &InstallOptions, mut on_step: F) -> Result<(), String>
where
    F: FnMut(InstallStep),
{
    if PAYLOAD_IS_PLACEHOLDER {
        return Err(
            "Installer was built in debug mode without an embedded release binary.".to_owned(),
        );
    }

    on_step(InstallStep::StopExisting);
    stop_running_instances();

    on_step(InstallStep::ExtractFiles);
    fs::create_dir_all(&opts.install_dir)
        .map_err(|e| format!("Could not create install folder: {e}"))?;
    clean_legacy_v1_files(&opts.install_dir);

    let app_bytes = decompress_payload(APP_PAYLOAD_DEFLATE)
        .map_err(|e| format!("Embedded application payload is corrupted: {e}"))?;
    if app_bytes.len() != APP_RAW_BYTES {
        return Err("Embedded application payload size mismatch.".to_owned());
    }
    let license_bytes = decompress_payload(LICENSE_PAYLOAD_DEFLATE)
        .map_err(|e| format!("Embedded LICENSE payload is corrupted: {e}"))?;

    let installed_exe = opts.install_dir.join(APP_EXE_NAME);
    fs::write(&installed_exe, &app_bytes)
        .map_err(|e| format!("Could not write {}: {e}", installed_exe.display()))?;
    fs::write(opts.install_dir.join("LICENSE"), &license_bytes)
        .map_err(|e| format!("Could not write LICENSE: {e}"))?;

    on_step(InstallStep::CreateShortcuts);
    let desc = "Launches Steam when an Xbox controller connects and closes the game plus Steam when it disconnects.";
    create_shortcut(
        &start_menu_shortcut_path(),
        &installed_exe,
        "",
        &opts.install_dir,
        &installed_exe,
        desc,
    )
    .map_err(|e| e.to_string())?;

    if opts.desktop_shortcut {
        create_shortcut(
            &desktop_shortcut_path(),
            &installed_exe,
            "",
            &opts.install_dir,
            &installed_exe,
            desc,
        )
        .map_err(|e| e.to_string())?;
    }

    on_step(InstallStep::RegisterUninstall);
    let uninstaller_dest = opts.install_dir.join(UNINSTALLER_EXE_NAME);
    if let Ok(current_exe) = env::current_exe()
        && !paths_same(&current_exe, &uninstaller_dest)
    {
        fs::copy(&current_exe, &uninstaller_dest)
            .map_err(|e| format!("Could not copy uninstaller: {e}"))?;
    }
    register_uninstall_entry(&opts.install_dir, &installed_exe, &uninstaller_dest)?;

    on_step(InstallStep::ConfigureAutostart);
    if opts.auto_start {
        enable_autostart(&installed_exe, None).map_err(|e| e.to_string())?;
    } else {
        remove_legacy_scheduled_task(None);
    }

    if opts.launch_after {
        let _ = Command::new(&installed_exe).arg("--minimized").spawn();
    }

    on_step(InstallStep::Done);
    Ok(())
}

/// Removes autostart, shortcuts, uninstall registry key, stops running app,
/// and schedules detached deletion of the installation folder.
pub fn perform_uninstall() -> Result<(), String> {
    stop_running_instances();
    let _ = disable_autostart(None);

    let start_lnk = start_menu_shortcut_path();
    if start_lnk.is_file() {
        let _ = fs::remove_file(start_lnk);
    }
    let desk_lnk = desktop_shortcut_path();
    if desk_lnk.is_file() {
        let _ = fs::remove_file(desk_lnk);
    }

    delete_uninstall_entry();

    if let Ok(exe) = env::current_exe()
        && let Some(install_dir) = exe.parent()
    {
        schedule_folder_cleanup(install_dir);
    }

    Ok(())
}

fn paths_same(a: &Path, b: &Path) -> bool {
    a.to_string_lossy()
        .eq_ignore_ascii_case(&b.to_string_lossy())
}

fn directory_size_kb(dir: &Path) -> u32 {
    let mut total: u64 = 0;
    if let Ok(entries) = fs::read_dir(dir) {
        for entry in entries.flatten() {
            if let Ok(meta) = entry.metadata()
                && meta.is_file()
            {
                total += meta.len();
            }
        }
    }
    (total / 1024) as u32
}

fn register_uninstall_entry(
    install_dir: &Path,
    launcher_exe: &Path,
    uninstaller_exe: &Path,
) -> Result<(), String> {
    #[cfg(windows)]
    {
        use windows_sys::Win32::System::Registry::{
            HKEY, HKEY_CURRENT_USER, KEY_WRITE, REG_DWORD, REG_SZ, RegCloseKey, RegCreateKeyExW,
            RegSetValueExW,
        };

        let subkey = to_wide_null(UNINSTALL_REG_KEY);
        let mut hkey: HKEY = std::ptr::null_mut();
        // SAFETY: Creating/opening per-user HKCU Uninstall subkey.
        let status = unsafe {
            RegCreateKeyExW(
                HKEY_CURRENT_USER,
                subkey.as_ptr(),
                0,
                std::ptr::null(),
                0,
                KEY_WRITE,
                std::ptr::null(),
                &mut hkey,
                std::ptr::null_mut(),
            )
        };
        if status != 0 || hkey.is_null() {
            return Err(format!(
                "Could not create Uninstall registry key (error {status})."
            ));
        }

        let set_sz = |name: &str, val: &str| {
            let n = to_wide_null(name);
            let v = to_wide_null(val);
            // SAFETY: `hkey` is open; `v` is null-terminated UTF-16.
            unsafe {
                RegSetValueExW(
                    hkey,
                    n.as_ptr(),
                    0,
                    REG_SZ,
                    v.as_ptr().cast::<u8>(),
                    (v.len() * 2) as u32,
                );
            }
        };

        let set_dword = |name: &str, val: u32| {
            let n = to_wide_null(name);
            // SAFETY: `hkey` is open; `val` is a 4-byte DWORD.
            unsafe {
                RegSetValueExW(
                    hkey,
                    n.as_ptr(),
                    0,
                    REG_DWORD,
                    (&val as *const u32).cast::<u8>(),
                    std::mem::size_of::<u32>() as u32,
                );
            }
        };

        let install_str = install_dir.display().to_string();
        let launcher_str = launcher_exe.display().to_string();
        let uninst_str = uninstaller_exe.display().to_string();

        set_sz("DisplayName", PRODUCT_NAME);
        set_sz("DisplayVersion", PRODUCT_VERSION);
        set_sz("Publisher", "Samet Ege");
        set_sz("DisplayIcon", &launcher_str);
        set_sz("InstallLocation", &install_str);
        set_sz("UninstallString", &format!("\"{uninst_str}\" /uninstall"));
        set_sz(
            "QuietUninstallString",
            &format!("\"{uninst_str}\" /uninstall /quiet"),
        );
        set_sz(
            "URLInfoAbout",
            "https://github.com/SametEge/ControllerStarter",
        );
        set_dword("NoModify", 1);
        set_dword("NoRepair", 1);
        set_dword("EstimatedSize", directory_size_kb(install_dir));

        // SAFETY: Closing opened registry key.
        unsafe {
            RegCloseKey(hkey);
        }
        Ok(())
    }

    #[cfg(not(windows))]
    {
        let _ = (install_dir, launcher_exe, uninstaller_exe);
        Ok(())
    }
}

fn delete_uninstall_entry() {
    #[cfg(windows)]
    {
        use windows_sys::Win32::System::Registry::{HKEY_CURRENT_USER, RegDeleteTreeW};
        let subkey = to_wide_null(UNINSTALL_REG_KEY);
        // SAFETY: Deleting per-user uninstall subkey if present.
        unsafe {
            let _ = RegDeleteTreeW(HKEY_CURRENT_USER, subkey.as_ptr());
        }
    }
}

fn schedule_folder_cleanup(install_dir: &Path) {
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;

        // Safety guard: never run rmdir on a root drive or unexpected short path.
        let path_str = install_dir.display().to_string();
        if path_str.len() < 12 || !path_str.to_ascii_lowercase().contains("controller") {
            return;
        }

        let cmd = format!(
            "timeout /t 2 /nobreak >nul & rmdir /s /q \"{}\"",
            path_str.replace('"', "")
        );
        let _ = Command::new("cmd.exe")
            .args(["/c", &cmd])
            .creation_flags(CREATE_NO_WINDOW)
            .spawn();
    }

    #[cfg(not(windows))]
    {
        let _ = install_dir;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn embedded_payloads_decompress_cleanly() {
        let app = decompress_payload(APP_PAYLOAD_DEFLATE).unwrap();
        assert_eq!(app.len(), APP_RAW_BYTES);
        let license = decompress_payload(LICENSE_PAYLOAD_DEFLATE).unwrap();
        let license_text = String::from_utf8_lossy(&license);
        assert!(license_text.contains("MIT"));
    }

    #[test]
    fn v1_cleanup_preserves_config_json_and_removes_obsolete_scripts() {
        let dir = env::temp_dir().join(format!("cs_v1_clean_{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();

        fs::write(dir.join("config.json"), r#"{"disconnectGraceSeconds": 90}"#).unwrap();
        fs::write(dir.join("Core.ps1"), "# old").unwrap();
        fs::write(dir.join("Setup.bat"), "@echo off").unwrap();

        clean_legacy_v1_files(&dir);

        assert!(dir.join("config.json").is_file());
        assert!(!dir.join("Core.ps1").exists());
        assert!(!dir.join("Setup.bat").exists());

        let _ = fs::remove_dir_all(&dir);
    }
}
