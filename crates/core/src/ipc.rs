//! Local Windows Named Pipe JSON-line IPC between the background tray daemon
//! and the on-demand `egui` Dashboard/Settings window.
//!
//! Strictly local (`\\.\pipe\ControllerStarter_SametEge`), zero network sockets.

use std::io::{BufRead, BufReader, Write};
use std::time::Duration;

use serde::{Deserialize, Serialize};

use crate::process::GameProcess;
use crate::watcher::Phase;
use crate::xinput::PadSlot;

/// Windows Named Pipe path for daemon <-> UI communication.
pub const PIPE_NAME: &str = r"\\.\pipe\ControllerStarter_SametEge";

/// Live runtime telemetry sent from daemon to UI window.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LiveSnapshot {
    /// Current watcher state machine phase.
    pub phase: Phase,
    /// Whether watcher automation is paused.
    pub paused: bool,
    /// Active XInput DLL name.
    pub xinput_backend: String,
    /// Four XInput player slots with connection & wireless battery status.
    pub pads: [PadSlot; 4],
    /// Resolved `steam.exe` path if found.
    pub steam_exe: Option<String>,
    /// Whether `steam.exe` is currently running.
    pub steam_running: bool,
    /// Currently detected Steam game processes.
    pub detected_games: Vec<GameProcess>,
    /// Remaining disconnect grace countdown in seconds while pad is lost in `Active`.
    pub disconnect_countdown_secs: Option<u64>,
    /// Whether Windows Startup autostart is currently enabled.
    pub autostart_enabled: bool,
    /// Path to `logs/controller-starter.log`.
    pub log_path: String,
}

impl Default for LiveSnapshot {
    fn default() -> Self {
        Self {
            phase: Phase::Waiting,
            paused: false,
            xinput_backend: "undetermined".to_owned(),
            pads: [
                PadSlot::disconnected(0),
                PadSlot::disconnected(1),
                PadSlot::disconnected(2),
                PadSlot::disconnected(3),
            ],
            steam_exe: None,
            steam_running: false,
            detected_games: Vec::new(),
            disconnect_countdown_secs: None,
            autostart_enabled: false,
            log_path: String::new(),
        }
    }
}

/// Request sent by the UI window, secondary launch, or installer to the daemon.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "cmd", rename_all = "camelCase")]
pub enum IpcRequest {
    /// Request the current live watcher snapshot.
    GetSnapshot,
    /// Toggle paused state.
    SetPaused { paused: bool },
    /// Reload `config.json` from disk and refresh Steam paths / tray language.
    ReloadConfig,
    /// Trigger manual Steam launch.
    LaunchSteam,
    /// Ask the daemon to open or focus the Dashboard window.
    ShowWindow,
    /// Ask the daemon to exit cleanly (used by tray Exit and installer).
    Shutdown,
}

/// Response returned by the daemon over the named pipe.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "status", rename_all = "camelCase")]
pub enum IpcResponse {
    /// Simple acknowledgement.
    Ok,
    /// Live telemetry snapshot.
    Snapshot { data: Box<LiveSnapshot> },
    /// Error response.
    Error { message: String },
}

/// Sends a single synchronous JSON-line request to the running daemon.
/// Returns `None` if no daemon is listening or the request times out.
#[must_use]
pub fn send_request(request: &IpcRequest) -> Option<IpcResponse> {
    #[cfg(windows)]
    {
        use std::fs::OpenOptions;

        use windows_sys::Win32::System::Pipes::WaitNamedPipeW;

        use crate::paths::to_wide_null;

        let wide = to_wide_null(PIPE_NAME);
        // Wait briefly for a pipe instance if the daemon is busy serving a request.
        // SAFETY: `wide` is null-terminated UTF-16.
        let _ = unsafe { WaitNamedPipeW(wide.as_ptr(), 300) };

        let mut file = OpenOptions::new()
            .read(true)
            .write(true)
            .open(PIPE_NAME)
            .ok()?;
        let line = serde_json::to_string(request).ok()?;
        writeln!(file, "{line}").ok()?;
        file.flush().ok()?;

        let mut reader = BufReader::new(file);
        let mut resp_line = String::new();
        reader.read_line(&mut resp_line).ok()?;
        serde_json::from_str::<IpcResponse>(resp_line.trim()).ok()
    }

    #[cfg(not(windows))]
    {
        let _ = request;
        None
    }
}

/// Runs the blocking Named Pipe server loop on a dedicated background thread.
///
/// Stops once `should_stop()` returns `true` (checked after each client
/// connection or short accept cycle).
#[cfg(windows)]
pub fn run_pipe_server<F, S>(mut handler: F, should_stop: S)
where
    F: FnMut(IpcRequest) -> IpcResponse,
    S: Fn() -> bool,
{
    use std::fs::File;
    use std::os::windows::io::FromRawHandle;

    use windows_sys::Win32::Foundation::{
        CloseHandle, ERROR_PIPE_CONNECTED, GetLastError, INVALID_HANDLE_VALUE,
    };
    use windows_sys::Win32::Storage::FileSystem::PIPE_ACCESS_DUPLEX;
    use windows_sys::Win32::System::Pipes::{
        ConnectNamedPipe, CreateNamedPipeW, DisconnectNamedPipe, PIPE_READMODE_BYTE,
        PIPE_REJECT_REMOTE_CLIENTS, PIPE_TYPE_BYTE, PIPE_UNLIMITED_INSTANCES, PIPE_WAIT,
    };

    use crate::paths::to_wide_null;

    let pipe_name = to_wide_null(PIPE_NAME);

    while !should_stop() {
        // SAFETY: Creating a local-only (`PIPE_REJECT_REMOTE_CLIENTS`) duplex named pipe.
        let handle = unsafe {
            CreateNamedPipeW(
                pipe_name.as_ptr(),
                PIPE_ACCESS_DUPLEX,
                PIPE_TYPE_BYTE | PIPE_READMODE_BYTE | PIPE_WAIT | PIPE_REJECT_REMOTE_CLIENTS,
                PIPE_UNLIMITED_INSTANCES,
                16 * 1024,
                16 * 1024,
                0,
                std::ptr::null(),
            )
        };

        if handle == INVALID_HANDLE_VALUE || handle.is_null() {
            std::thread::sleep(Duration::from_millis(250));
            continue;
        }

        // SAFETY: Waiting for a client to connect to this pipe instance.
        let connected = unsafe { ConnectNamedPipe(handle, std::ptr::null_mut()) };
        let ok = connected != 0 || unsafe { GetLastError() } == ERROR_PIPE_CONNECTED;

        if !ok {
            // SAFETY: Closing unconnected pipe handle.
            unsafe {
                CloseHandle(handle);
            }
            continue;
        }

        if should_stop() {
            // SAFETY: Disconnecting and closing pipe handle on shutdown.
            unsafe {
                DisconnectNamedPipe(handle);
                CloseHandle(handle);
            }
            break;
        }

        // Wrap handle in `File` for clean buffered I/O (closed automatically on drop).
        // SAFETY: `handle` is an owned valid Win32 pipe handle.
        let mut pipe_file = unsafe { File::from_raw_handle(handle.cast()) };
        let response = {
            let mut reader = BufReader::new(&pipe_file);
            let mut req_line = String::new();
            match reader.read_line(&mut req_line) {
                Ok(n) if n > 0 => match serde_json::from_str::<IpcRequest>(req_line.trim()) {
                    Ok(req) => handler(req),
                    Err(err) => IpcResponse::Error {
                        message: format!("invalid request: {err}"),
                    },
                },
                _ => IpcResponse::Error {
                    message: "empty request".to_owned(),
                },
            }
        };

        if let Ok(resp_json) = serde_json::to_string(&response) {
            let _ = writeln!(pipe_file, "{resp_json}");
            let _ = pipe_file.flush();
        }
        // `pipe_file` drops and closes the pipe handle cleanly.
    }
}
