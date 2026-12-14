//! Runtime path resolution, single-instance guard, and Windows shell AppUserModelID.

use std::env;
use std::fs::{self, OpenOptions};
use std::path::{Path, PathBuf};

/// Explicit Windows AppUserModelID used for tray notifications and taskbar grouping.
pub const APP_USER_MODEL_ID: &str = "SametEge.ControllerStarter";

/// Named Windows mutex ensuring only one daemon runs per session/machine.
pub const SINGLE_INSTANCE_MUTEX: &str = r"Global\ControllerStarter_SametEge";

/// Resolved filesystem layout for `ControllerStarter.exe`.
#[derive(Debug, Clone)]
pub struct AppPaths {
    /// Path to the currently running executable.
    pub exe_path: PathBuf,
    /// Directory where `config.json` and `logs/` live.
    pub data_root: PathBuf,
    /// Path to `config.json`.
    pub config_path: PathBuf,
    /// Directory containing log files.
    pub log_dir: PathBuf,
    /// Primary log file (`logs/controller-starter.log`).
    pub log_file: PathBuf,
}

impl AppPaths {
    /// Resolves `config.json` and `logs/` next to the running executable,
    /// falling back to `%LOCALAPPDATA%\Controller Starter` only when the
    /// executable's directory is not writable.
    #[must_use]
    pub fn resolve(config_override: Option<&Path>) -> Self {
        let exe_path =
            env::current_exe().unwrap_or_else(|_| PathBuf::from("ControllerStarter.exe"));
        let exe_dir = exe_path
            .parent()
            .map(Path::to_path_buf)
            .unwrap_or_else(|| env::current_dir().unwrap_or_else(|_| PathBuf::from(".")));

        let data_root = if is_dir_writable(&exe_dir) {
            exe_dir
        } else {
            fallback_local_data_dir()
        };

        let config_path = config_override
            .map(Path::to_path_buf)
            .unwrap_or_else(|| data_root.join("config.json"));
        let log_dir = data_root.join("logs");
        let log_file = log_dir.join("controller-starter.log");

        Self {
            exe_path,
            data_root,
            config_path,
            log_dir,
            log_file,
        }
    }
}

/// Default per-user installation directory: `%LOCALAPPDATA%\Programs\Controller Starter`.
#[must_use]
pub fn default_install_dir() -> PathBuf {
    let base = env::var_os("LOCALAPPDATA")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from(r"C:\Users\Public"));
    base.join("Programs").join("Controller Starter")
}

fn fallback_local_data_dir() -> PathBuf {
    let base = env::var_os("LOCALAPPDATA")
        .map(PathBuf::from)
        .unwrap_or_else(env::temp_dir);
    let dir = base.join("Controller Starter");
    let _ = fs::create_dir_all(&dir);
    dir
}

fn is_dir_writable(dir: &Path) -> bool {
    let probe = dir.join(format!(".cs-write-probe-{}.tmp", std::process::id()));
    match OpenOptions::new()
        .create(true)
        .write(true)
        .truncate(true)
        .open(&probe)
    {
        Ok(_) => {
            let _ = fs::remove_file(&probe);
            true
        }
        Err(_) => false,
    }
}

/// Encodes a Rust `&str` as a null-terminated UTF-16 vector for Win32 wide APIs.
#[must_use]
pub fn to_wide_null(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

/// Sets the Windows shell AppUserModelID for the current process.
pub fn set_app_user_model_id() {
    #[cfg(windows)]
    {
        let wide = to_wide_null(APP_USER_MODEL_ID);
        // SAFETY: `wide` is null-terminated UTF-16 valid for the duration of the call.
        unsafe {
            let _ = windows_sys::Win32::UI::Shell::SetCurrentProcessExplicitAppUserModelID(
                wide.as_ptr(),
            );
        }
    }
}

/// RAII handle to the single-instance Windows named mutex.
pub struct SingleInstanceGuard {
    #[cfg(windows)]
    handle: windows_sys::Win32::Foundation::HANDLE,
}

#[cfg(windows)]
// SAFETY: A Win32 mutex handle can be closed on the thread that drops the guard.
unsafe impl Send for SingleInstanceGuard {}

impl SingleInstanceGuard {
    /// Attempts to acquire the named single-instance mutex.
    /// Returns `Some(guard)` if this process owns the instance, or `None` if
    /// another daemon instance is already running.
    #[must_use]
    pub fn try_acquire() -> Option<Self> {
        #[cfg(windows)]
        {
            use windows_sys::Win32::Foundation::{CloseHandle, ERROR_ALREADY_EXISTS, GetLastError};
            use windows_sys::Win32::System::Threading::CreateMutexW;

            let name = to_wide_null(SINGLE_INSTANCE_MUTEX);
            // SAFETY: `name` is null-terminated UTF-16; default security attributes (`null`).
            let handle = unsafe { CreateMutexW(std::ptr::null(), 1, name.as_ptr()) };
            if handle.is_null() {
                return None;
            }
            // SAFETY: `GetLastError` reads thread-local Win32 error immediately after `CreateMutexW`.
            let err = unsafe { GetLastError() };
            if err == ERROR_ALREADY_EXISTS {
                // SAFETY: `handle` is non-null and valid.
                unsafe {
                    CloseHandle(handle);
                }
                return None;
            }
            Some(Self { handle })
        }

        #[cfg(not(windows))]
        {
            Some(Self {})
        }
    }
}

impl Drop for SingleInstanceGuard {
    fn drop(&mut self) {
        #[cfg(windows)]
        {
            use windows_sys::Win32::Foundation::CloseHandle;
            use windows_sys::Win32::System::Threading::ReleaseMutex;
            if !self.handle.is_null() {
                // SAFETY: `self.handle` was returned by `CreateMutexW` and owned by this guard.
                unsafe {
                    ReleaseMutex(self.handle);
                    CloseHandle(self.handle);
                }
            }
        }
    }
}
