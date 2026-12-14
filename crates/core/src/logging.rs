//! Lightweight rotating UTF-8 file logger.

use std::fs::{self, OpenOptions};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::Mutex;

/// Severity level written into log lines.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LogLevel {
    Info,
    Warn,
    Error,
}

impl LogLevel {
    const fn as_str(self) -> &'static str {
        match self {
            Self::Info => "INFO",
            Self::Warn => "WARN",
            Self::Error => "ERROR",
        }
    }
}

struct LogState {
    enabled: bool,
    max_bytes: u64,
}

/// Thread-safe rotating logger writing to `logs/controller-starter.log`.
pub struct Logger {
    log_file: PathBuf,
    state: Mutex<LogState>,
}

impl Logger {
    /// Creates a new logger targeting `log_file`.
    #[must_use]
    pub fn new(log_file: PathBuf, enabled: bool, max_size_kb: u64) -> Self {
        Self {
            log_file,
            state: Mutex::new(LogState {
                enabled,
                max_bytes: max_size_kb.clamp(64, 102_400) * 1024,
            }),
        }
    }

    /// Updates runtime logging configuration.
    pub fn configure(&self, enabled: bool, max_size_kb: u64) {
        if let Ok(mut guard) = self.state.lock() {
            guard.enabled = enabled;
            guard.max_bytes = max_size_kb.clamp(64, 102_400) * 1024;
        }
    }

    /// Returns the path of the active log file.
    #[must_use]
    pub fn log_file(&self) -> &Path {
        &self.log_file
    }

    /// Logs an `INFO` message.
    pub fn info(&self, message: &str) {
        self.write(LogLevel::Info, message);
    }

    /// Logs a `WARN` message.
    pub fn warn(&self, message: &str) {
        self.write(LogLevel::Warn, message);
    }

    /// Logs an `ERROR` message.
    pub fn error(&self, message: &str) {
        self.write(LogLevel::Error, message);
    }

    /// Appends a formatted line, rotating to `.1` if the file exceeds `max_bytes`.
    /// Never panics or propagates I/O errors so logging cannot crash the watcher.
    pub fn write(&self, level: LogLevel, message: &str) {
        let (enabled, max_bytes) = match self.state.lock() {
            Ok(guard) => (guard.enabled, guard.max_bytes),
            Err(_) => return,
        };
        if !enabled {
            return;
        }

        if let Some(parent) = self.log_file.parent() {
            let _ = fs::create_dir_all(parent);
        }

        if let Ok(meta) = fs::metadata(&self.log_file)
            && meta.len() >= max_bytes
        {
            let rotated = PathBuf::from(format!("{}.1", self.log_file.display()));
            let _ = fs::remove_file(&rotated);
            let _ = fs::rename(&self.log_file, &rotated);
        }

        let timestamp = local_timestamp();
        if let Ok(mut file) = OpenOptions::new()
            .create(true)
            .append(true)
            .open(&self.log_file)
        {
            let _ = writeln!(file, "{timestamp} [{}] {message}", level.as_str());
        }
    }
}

fn local_timestamp() -> String {
    #[cfg(windows)]
    {
        use windows_sys::Win32::Foundation::SYSTEMTIME;
        use windows_sys::Win32::System::SystemInformation::GetLocalTime;
        let mut st = SYSTEMTIME {
            wYear: 0,
            wMonth: 0,
            wDayOfWeek: 0,
            wDay: 0,
            wHour: 0,
            wMinute: 0,
            wSecond: 0,
            wMilliseconds: 0,
        };
        // SAFETY: `GetLocalTime` writes into the valid mutable `SYSTEMTIME` struct.
        unsafe { GetLocalTime(&mut st) };
        format!(
            "{:04}-{:02}-{:02} {:02}:{:02}:{:02}",
            st.wYear, st.wMonth, st.wDay, st.wHour, st.wMinute, st.wSecond
        )
    }

    #[cfg(not(windows))]
    {
        "1970-01-01 00:00:00".to_owned()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rotates_log_file_once_threshold_exceeded() {
        let dir = std::env::temp_dir().join(format!("cs_log_test_{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        let log_file = dir.join("logs").join("controller-starter.log");
        let logger = Logger::new(log_file.clone(), true, 64);

        // Pre-seed a file slightly above 64 KiB so the next write rotates it.
        fs::create_dir_all(log_file.parent().unwrap()).unwrap();
        fs::write(&log_file, vec![b'a'; 65 * 1024]).unwrap();

        logger.info("fresh line after rotation");

        let rotated = PathBuf::from(format!("{}.1", log_file.display()));
        assert!(rotated.exists());
        let content = fs::read_to_string(&log_file).unwrap();
        assert!(content.contains("[INFO] fresh line after rotation"));

        let _ = fs::remove_dir_all(&dir);
    }
}
