//! Pure Win32 lightweight background tray daemon (zero GPU / OpenGL context).
//!
//! Runs the watcher loop and local Named Pipe IPC server on background threads,
//! while owning the Windows notification-area icon (`Shell_NotifyIconW`),
//! localized right-click context menu, `TaskbarCreated` recovery, desktop
//! notifications, and single on-demand UI window management.

use std::collections::VecDeque;
use std::path::{Path, PathBuf};
use std::process::{Child, Command};
use std::sync::atomic::{AtomicBool, AtomicIsize, Ordering};
use std::sync::{Arc, Mutex, OnceLock};
use std::thread;
use std::time::{Duration, Instant};

use controller_starter_core::autostart::is_autostart_enabled;
use controller_starter_core::config::{Config, load_config};
use controller_starter_core::i18n::{format_secs, resolve_language, strings_for};
use controller_starter_core::icons::{IconTheme, render_gamepad_rgba};
use controller_starter_core::ipc::{
    IpcRequest, IpcResponse, LiveSnapshot, run_pipe_server, send_request,
};
use controller_starter_core::logging::Logger;
use controller_starter_core::paths::{AppPaths, SingleInstanceGuard, to_wide_null};
use controller_starter_core::process::{
    is_steam_running, list_game_processes, stop_game_processes, stop_steam_process,
};
use controller_starter_core::steam::{launch_steam, open_shell_uri, resolve_steam_exe};
use controller_starter_core::watcher::{Phase, SystemOps, Watcher, WatcherEvent};
use controller_starter_core::xinput::XInputReader;
use windows_sys::Win32::Foundation::{HWND, LPARAM, LRESULT, POINT, WPARAM};
use windows_sys::Win32::Graphics::Gdi::{
    BI_RGB, BITMAPINFO, BITMAPINFOHEADER, CreateBitmap, CreateDIBSection, DIB_RGB_COLORS,
    DeleteObject,
};
use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
use windows_sys::Win32::UI::Shell::{
    NIF_ICON, NIF_INFO, NIF_MESSAGE, NIF_TIP, NIIF_NOSOUND, NIIF_USER, NIM_ADD, NIM_DELETE,
    NIM_MODIFY, NOTIFYICONDATAW, Shell_NotifyIconW,
};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    CreateIconIndirect, CreatePopupMenu, CreateWindowExW, DefWindowProcW, DestroyIcon, DestroyMenu,
    DestroyWindow, DispatchMessageW, FindWindowW, GetCursorPos, GetMessageW, HICON, ICONINFO,
    InsertMenuW, MF_DISABLED, MF_GRAYED, MF_SEPARATOR, MF_STRING, MSG, PostMessageW,
    PostQuitMessage, RegisterClassW, RegisterWindowMessageW, SW_RESTORE, SetForegroundWindow,
    ShowWindow, TPM_BOTTOMALIGN, TPM_LEFTALIGN, TPM_RETURNCMD, TPM_RIGHTBUTTON, TrackPopupMenuEx,
    TranslateMessage, WM_APP, WM_CONTEXTMENU, WM_DESTROY, WM_LBUTTONDBLCLK, WM_RBUTTONUP,
    WNDCLASSW,
};

const WM_TRAY_CALLBACK: u32 = WM_APP + 1;
const WM_TRAY_UPDATE: u32 = WM_APP + 2;
const WM_TRAY_NOTIFY: u32 = WM_APP + 3;
const WM_OPEN_WINDOW: u32 = WM_APP + 4;
const WM_SHUTDOWN_APP: u32 = WM_APP + 5;

const TRAY_UID: u32 = 1;

const CMD_OPEN: u32 = 1001;
const CMD_LAUNCH_STEAM: u32 = 1002;
const CMD_TOGGLE_PAUSE: u32 = 1003;
const CMD_OPEN_LOG: u32 = 1004;
const CMD_EXIT: u32 = 1005;

struct SharedState {
    paths: AppPaths,
    config: Config,
    steam_exe: Option<PathBuf>,
    watcher: Watcher,
    snapshot: LiveSnapshot,
    notifications: VecDeque<(String, String)>,
    ui_child: Option<Child>,
    logger: Arc<Logger>,
}

struct DaemonContext {
    shared: Mutex<SharedState>,
    shutdown: AtomicBool,
    hwnd: AtomicIsize,
    taskbar_created_msg: u32,
    icon_active: HICON,
    icon_waiting: HICON,
    icon_suspended: HICON,
}

// SAFETY: `HICON` handles created on the UI thread are only used on the Win32
// message-loop thread; shared mutable state is protected by `Mutex` and atomics.
unsafe impl Send for DaemonContext {}
unsafe impl Sync for DaemonContext {}

static DAEMON_CTX: OnceLock<Arc<DaemonContext>> = OnceLock::new();

struct RealSystemOps<'a> {
    config: &'a Config,
    steam_exe: Option<&'a Path>,
    logger: &'a Logger,
}

impl SystemOps for RealSystemOps<'_> {
    fn is_steam_running(&self) -> bool {
        is_steam_running()
    }

    fn launch_steam(&mut self) -> bool {
        let already = is_steam_running();
        launch_steam(
            self.steam_exe,
            &self.config.steam_launch_args,
            already,
            self.logger,
        )
    }

    fn stop_games(&mut self) {
        stop_game_processes(self.config, self.steam_exe, self.logger);
    }

    fn stop_steam(&mut self) {
        stop_steam_process(self.config, self.steam_exe, self.logger);
    }

    fn log_info(&self, message: &str) {
        self.logger.info(message);
    }
}

/// Runs the persistent Win32 tray daemon until Exit or IPC `Shutdown`.
pub fn run_daemon(paths: AppPaths, open_ui_on_start: bool) {
    let Some(_guard) = SingleInstanceGuard::try_acquire() else {
        // Another daemon already owns the mutex.
        if open_ui_on_start {
            let _ = send_request(&IpcRequest::ShowWindow);
        }
        return;
    };

    let (config, cfg_warn) = load_config(&paths.config_path);
    let logger = Arc::new(Logger::new(
        paths.log_file.clone(),
        config.log_enabled,
        config.safe_log_max_size_kb(),
    ));

    logger.info("===========================================");
    logger.info("Controller Starter v2 (Rust daemon) started.");
    if let Some(warn) = cfg_warn {
        logger.warn(&warn);
    }

    let steam_exe = resolve_steam_exe(&config.steam_exe_path);
    logger.info(&format!(
        "Steam executable: {}",
        steam_exe
            .as_ref()
            .map(|p| p.display().to_string())
            .unwrap_or_else(|| "NOT FOUND".to_owned())
    ));
    logger.info(&format!(
        "Grace period: {}s, poll interval: {}s",
        config.safe_disconnect_grace_secs(),
        config.safe_poll_interval_secs()
    ));

    let xinput = XInputReader::new();
    let initial_xi = xinput.poll();
    let mut watcher = Watcher::new();
    {
        let ops = RealSystemOps {
            config: &config,
            steam_exe: steam_exe.as_deref(),
            logger: &logger,
        };
        watcher.init_startup(&initial_xi, &config, &ops);
    }

    let initial_snapshot = build_snapshot(
        &watcher,
        &initial_xi,
        &config,
        steam_exe.as_deref(),
        &paths.log_file,
        Instant::now(),
    );

    let icon_active = create_hicon_from_theme(IconTheme::Active);
    let icon_waiting = create_hicon_from_theme(IconTheme::Waiting);
    let icon_suspended = create_hicon_from_theme(IconTheme::Suspended);

    let taskbar_msg_w = to_wide_null("TaskbarCreated");
    // SAFETY: Null-terminated UTF-16 message name.
    let taskbar_created_msg = unsafe { RegisterWindowMessageW(taskbar_msg_w.as_ptr()) };

    let ctx = Arc::new(DaemonContext {
        shared: Mutex::new(SharedState {
            paths,
            config,
            steam_exe,
            watcher,
            snapshot: initial_snapshot,
            notifications: VecDeque::new(),
            ui_child: None,
            logger: Arc::clone(&logger),
        }),
        shutdown: AtomicBool::new(false),
        hwnd: AtomicIsize::new(0),
        taskbar_created_msg,
        icon_active,
        icon_waiting,
        icon_suspended,
    });

    let _ = DAEMON_CTX.set(Arc::clone(&ctx));

    let Some(hwnd) = create_tray_window() else {
        logger.error("Failed to create Win32 tray message window.");
        return;
    };
    ctx.hwnd.store(hwnd as isize, Ordering::Release);
    add_or_update_tray_icon(&ctx, hwnd, true);

    if open_ui_on_start {
        // SAFETY: `hwnd` is our newly created Win32 window.
        unsafe {
            PostMessageW(hwnd, WM_OPEN_WINDOW, 0, 0);
        }
    }

    // Spawn watcher polling thread.
    let watcher_ctx = Arc::clone(&ctx);
    let watcher_handle = thread::spawn(move || watcher_loop(watcher_ctx, xinput));

    // Spawn local Named Pipe IPC server thread.
    let ipc_ctx = Arc::clone(&ctx);
    let ipc_handle = thread::spawn(move || {
        let stop_ctx = Arc::clone(&ipc_ctx);
        run_pipe_server(
            move |req| handle_ipc_request(&ipc_ctx, req),
            move || stop_ctx.shutdown.load(Ordering::Acquire),
        );
    });

    // Standard Win32 message loop — idles at 0% CPU until tray events or posted wakeups arrive.
    let mut msg: MSG = unsafe { std::mem::zeroed() };
    // SAFETY: Standard Win32 message pump for the current thread's tray window.
    unsafe {
        while GetMessageW(&mut msg, std::ptr::null_mut(), 0, 0) > 0 {
            TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
    }

    ctx.shutdown.store(true, Ordering::Release);
    // Wake the blocking Named Pipe accept call so the IPC thread exits promptly.
    let _ = send_request(&IpcRequest::GetSnapshot);

    remove_tray_icon(hwnd);
    // SAFETY: Destroying window and owned icon handles on shutdown.
    unsafe {
        DestroyWindow(hwnd);
        if !icon_active.is_null() {
            DestroyIcon(icon_active);
        }
        if !icon_waiting.is_null() {
            DestroyIcon(icon_waiting);
        }
        if !icon_suspended.is_null() {
            DestroyIcon(icon_suspended);
        }
    }

    let _ = watcher_handle.join();
    let _ = ipc_handle.join();
    logger.info("Controller Starter daemon stopped.");
}

fn watcher_loop(ctx: Arc<DaemonContext>, xinput: XInputReader) {
    while !ctx.shutdown.load(Ordering::Acquire) {
        let poll_secs = {
            let mut guard = match ctx.shared.lock() {
                Ok(g) => g,
                Err(_) => break,
            };

            let xi = xinput.poll();
            let now = Instant::now();
            let prev_phase = guard.watcher.phase();
            let prev_paused = guard.watcher.is_paused();
            let cfg_clone = guard.config.clone();
            let steam_clone = guard.steam_exe.clone();
            let logger_clone = Arc::clone(&guard.logger);

            let mut ops = RealSystemOps {
                config: &cfg_clone,
                steam_exe: steam_clone.as_deref(),
                logger: &logger_clone,
            };

            let event = guard.watcher.tick(now, &xi, &cfg_clone, &mut ops);
            let new_phase = guard.watcher.phase();
            let new_paused = guard.watcher.is_paused();

            guard.snapshot = build_snapshot(
                &guard.watcher,
                &xi,
                &cfg_clone,
                steam_clone.as_deref(),
                &guard.paths.log_file,
                now,
            );

            let strings = strings_for(resolve_language(&cfg_clone.language));
            let mut notify_msg: Option<String> = None;
            if cfg_clone.show_notifications
                && let Some(ev) = event
            {
                notify_msg = match ev {
                    WatcherEvent::Started => Some(strings.notify_started.to_owned()),
                    WatcherEvent::Closed => Some(strings.notify_closed.to_owned()),
                    WatcherEvent::Lost => Some(format_secs(
                        strings.notify_lost_fmt,
                        cfg_clone.safe_disconnect_grace_secs(),
                    )),
                    WatcherEvent::LaunchFailed => Some(strings.notify_launch_failed.to_owned()),
                    WatcherEvent::Connected | WatcherEvent::SteamQuit => None,
                };
            }

            if let Some(body) = notify_msg {
                guard
                    .notifications
                    .push_back((strings.app_name.to_owned(), body));
                post_hwnd(&ctx, WM_TRAY_NOTIFY);
            }

            if new_phase != prev_phase || new_paused != prev_paused {
                post_hwnd(&ctx, WM_TRAY_UPDATE);
            }

            cfg_clone.safe_poll_interval_secs()
        };

        // Sleep in small increments so shutdown responds within 200ms.
        let total_ms = poll_secs * 1000;
        let mut elapsed = 0u64;
        while elapsed < total_ms && !ctx.shutdown.load(Ordering::Acquire) {
            thread::sleep(Duration::from_millis(200));
            elapsed += 200;
        }
    }
}

fn handle_ipc_request(ctx: &Arc<DaemonContext>, req: IpcRequest) -> IpcResponse {
    match req {
        IpcRequest::GetSnapshot => match ctx.shared.lock() {
            Ok(mut guard) => {
                guard.snapshot.autostart_enabled = is_autostart_enabled();
                IpcResponse::Snapshot {
                    data: Box::new(guard.snapshot.clone()),
                }
            }
            Err(_) => IpcResponse::Error {
                message: "state lock poisoned".to_owned(),
            },
        },

        IpcRequest::SetPaused { paused } => {
            if let Ok(mut guard) = ctx.shared.lock() {
                guard.watcher.set_paused(paused);
                guard.snapshot.paused = paused;
                guard.logger.info(if paused {
                    "Watcher paused by user."
                } else {
                    "Watcher resumed by user."
                });
            }
            post_hwnd(ctx, WM_TRAY_UPDATE);
            IpcResponse::Ok
        }

        IpcRequest::ReloadConfig => {
            if let Ok(mut guard) = ctx.shared.lock() {
                let (cfg, warn) = load_config(&guard.paths.config_path);
                if let Some(w) = warn {
                    guard.logger.warn(&w);
                }
                guard
                    .logger
                    .configure(cfg.log_enabled, cfg.safe_log_max_size_kb());
                guard.steam_exe = resolve_steam_exe(&cfg.steam_exe_path);
                guard.snapshot.steam_exe =
                    guard.steam_exe.as_ref().map(|p| p.display().to_string());
                guard.snapshot.autostart_enabled = is_autostart_enabled();
                guard.config = cfg;
                guard.logger.info("Configuration reloaded.");
            }
            post_hwnd(ctx, WM_TRAY_UPDATE);
            IpcResponse::Ok
        }

        IpcRequest::LaunchSteam => {
            if let Ok(mut guard) = ctx.shared.lock() {
                let cfg_clone = guard.config.clone();
                let steam_clone = guard.steam_exe.clone();
                let logger_clone = Arc::clone(&guard.logger);
                let mut ops = RealSystemOps {
                    config: &cfg_clone,
                    steam_exe: steam_clone.as_deref(),
                    logger: &logger_clone,
                };
                let ev = guard.watcher.manual_launch_steam(Instant::now(), &mut ops);
                guard.snapshot.phase = guard.watcher.phase();
                guard.snapshot.steam_running = is_steam_running();
                if ev == Some(WatcherEvent::LaunchFailed) && cfg_clone.show_notifications {
                    let strings = strings_for(resolve_language(&cfg_clone.language));
                    guard.notifications.push_back((
                        strings.app_name.to_owned(),
                        strings.notify_launch_failed.to_owned(),
                    ));
                    post_hwnd(ctx, WM_TRAY_NOTIFY);
                }
            }
            post_hwnd(ctx, WM_TRAY_UPDATE);
            IpcResponse::Ok
        }

        IpcRequest::ShowWindow => {
            post_hwnd(ctx, WM_OPEN_WINDOW);
            IpcResponse::Ok
        }

        IpcRequest::Shutdown => {
            ctx.shutdown.store(true, Ordering::Release);
            post_hwnd(ctx, WM_SHUTDOWN_APP);
            IpcResponse::Ok
        }
    }
}

fn build_snapshot(
    watcher: &Watcher,
    xinput: &controller_starter_core::xinput::XInputSnapshot,
    config: &Config,
    steam_exe: Option<&Path>,
    log_file: &Path,
    now: Instant,
) -> LiveSnapshot {
    let steam_running = is_steam_running();
    let detected_games = if steam_running {
        list_game_processes(config, steam_exe)
    } else {
        Vec::new()
    };

    LiveSnapshot {
        phase: watcher.phase(),
        paused: watcher.is_paused(),
        xinput_backend: xinput.backend.clone(),
        pads: xinput.slots,
        steam_exe: steam_exe.map(|p| p.display().to_string()),
        steam_running,
        detected_games,
        disconnect_countdown_secs: watcher.disconnect_countdown_secs(now, config),
        autostart_enabled: is_autostart_enabled(),
        log_path: log_file.display().to_string(),
    }
}

fn post_hwnd(ctx: &DaemonContext, msg: u32) {
    let raw = ctx.hwnd.load(Ordering::Acquire);
    if raw != 0 {
        // SAFETY: `raw` is the live tray window HWND.
        unsafe {
            PostMessageW(raw as HWND, msg, 0, 0);
        }
    }
}

fn spawn_or_focus_ui_window(ctx: &DaemonContext) {
    let Ok(mut guard) = ctx.shared.lock() else {
        return;
    };

    // If our child UI process is still running, focus its existing window.
    if let Some(child) = guard.ui_child.as_mut()
        && matches!(child.try_wait(), Ok(None))
    {
        focus_existing_dashboard_window();
        return;
    }

    let exe = guard.paths.exe_path.clone();
    let cfg_path = guard.paths.config_path.clone();
    if let Ok(child) = Command::new(exe)
        .arg("--window")
        .arg("--config")
        .arg(cfg_path)
        .spawn()
    {
        guard.ui_child = Some(child);
    }
}

fn focus_existing_dashboard_window() {
    let title = to_wide_null("Controller Starter");
    // SAFETY: Null-terminated UTF-16 window title lookup.
    let hwnd = unsafe { FindWindowW(std::ptr::null(), title.as_ptr()) };
    if !hwnd.is_null() {
        // SAFETY: Restoring and focusing the existing dashboard window.
        unsafe {
            ShowWindow(hwnd, SW_RESTORE);
            SetForegroundWindow(hwnd);
        }
    }
}

fn create_tray_window() -> Option<HWND> {
    let class_name = to_wide_null("ControllerStarterTrayHost");
    // SAFETY: Querying current module instance handle.
    let hinstance = unsafe { GetModuleHandleW(std::ptr::null()) };

    let wc = WNDCLASSW {
        style: 0,
        lpfnWndProc: Some(tray_wnd_proc),
        cbClsExtra: 0,
        cbWndExtra: 0,
        hInstance: hinstance,
        hIcon: std::ptr::null_mut(),
        hCursor: std::ptr::null_mut(),
        hbrBackground: std::ptr::null_mut(),
        lpszMenuName: std::ptr::null(),
        lpszClassName: class_name.as_ptr(),
    };

    // SAFETY: Registering our window class with valid `WNDCLASSW`.
    unsafe {
        RegisterClassW(&wc);
    }

    // Top-level invisible window (not HWND_MESSAGE) so it receives `TaskbarCreated` broadcasts.
    // SAFETY: Standard hidden Win32 window creation.
    let hwnd = unsafe {
        CreateWindowExW(
            0,
            class_name.as_ptr(),
            class_name.as_ptr(),
            0,
            0,
            0,
            0,
            0,
            std::ptr::null_mut(),
            std::ptr::null_mut(),
            hinstance,
            std::ptr::null(),
        )
    };

    if hwnd.is_null() { None } else { Some(hwnd) }
}

unsafe extern "system" fn tray_wnd_proc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    if let Some(ctx) = DAEMON_CTX.get() {
        if msg == ctx.taskbar_created_msg && ctx.taskbar_created_msg != 0 {
            add_or_update_tray_icon(ctx, hwnd, true);
            return 0;
        }

        match msg {
            WM_TRAY_CALLBACK => {
                let mouse_msg = (lparam & 0xFFFF) as u32;
                if mouse_msg == WM_LBUTTONDBLCLK {
                    spawn_or_focus_ui_window(ctx);
                } else if mouse_msg == WM_RBUTTONUP || mouse_msg == WM_CONTEXTMENU {
                    show_context_menu(ctx, hwnd);
                }
                return 0;
            }
            WM_TRAY_UPDATE => {
                add_or_update_tray_icon(ctx, hwnd, false);
                return 0;
            }
            WM_TRAY_NOTIFY => {
                drain_notifications(ctx, hwnd);
                return 0;
            }
            WM_OPEN_WINDOW => {
                spawn_or_focus_ui_window(ctx);
                return 0;
            }
            WM_SHUTDOWN_APP => {
                // SAFETY: Signaling thread message loop to exit cleanly.
                unsafe {
                    PostQuitMessage(0);
                }
                return 0;
            }
            WM_DESTROY => {
                // SAFETY: Standard destruction exit.
                unsafe {
                    PostQuitMessage(0);
                }
                return 0;
            }
            _ => {}
        }
    }

    // SAFETY: Forwarding unhandled messages to `DefWindowProcW`.
    unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) }
}

fn add_or_update_tray_icon(ctx: &DaemonContext, hwnd: HWND, add: bool) {
    let (phase, paused, lang_code) = match ctx.shared.lock() {
        Ok(guard) => (
            guard.watcher.phase(),
            guard.watcher.is_paused(),
            guard.config.language.clone(),
        ),
        Err(_) => return,
    };

    let strings = strings_for(resolve_language(&lang_code));
    let (icon, tip) = if paused {
        (ctx.icon_suspended, strings.tip_paused)
    } else {
        match phase {
            Phase::Active => (ctx.icon_active, strings.tip_active),
            Phase::Waiting => (ctx.icon_waiting, strings.tip_waiting),
            Phase::Suspended => (ctx.icon_suspended, strings.tip_suspended),
        }
    };

    let mut nid: NOTIFYICONDATAW = unsafe { std::mem::zeroed() };
    nid.cbSize = std::mem::size_of::<NOTIFYICONDATAW>() as u32;
    nid.hWnd = hwnd;
    nid.uID = TRAY_UID;
    nid.uFlags = NIF_MESSAGE | NIF_ICON | NIF_TIP;
    nid.uCallbackMessage = WM_TRAY_CALLBACK;
    nid.hIcon = icon;
    copy_wide_fixed(&mut nid.szTip, tip);

    // SAFETY: `nid` is fully initialized with valid `cbSize` and `hWnd`.
    unsafe {
        Shell_NotifyIconW(if add { NIM_ADD } else { NIM_MODIFY }, &nid);
    }
}

fn drain_notifications(ctx: &DaemonContext, hwnd: HWND) {
    let items: Vec<(String, String)> = match ctx.shared.lock() {
        Ok(mut guard) => guard.notifications.drain(..).collect(),
        Err(_) => return,
    };

    for (title, body) in items {
        let mut nid: NOTIFYICONDATAW = unsafe { std::mem::zeroed() };
        nid.cbSize = std::mem::size_of::<NOTIFYICONDATAW>() as u32;
        nid.hWnd = hwnd;
        nid.uID = TRAY_UID;
        nid.uFlags = NIF_INFO;
        nid.dwInfoFlags = NIIF_USER | NIIF_NOSOUND;
        copy_wide_fixed(&mut nid.szInfoTitle, &title);
        copy_wide_fixed(&mut nid.szInfo, &body);

        // SAFETY: `nid` is initialized for balloon/toast display.
        unsafe {
            Shell_NotifyIconW(NIM_MODIFY, &nid);
        }
    }
}

fn remove_tray_icon(hwnd: HWND) {
    let mut nid: NOTIFYICONDATAW = unsafe { std::mem::zeroed() };
    nid.cbSize = std::mem::size_of::<NOTIFYICONDATAW>() as u32;
    nid.hWnd = hwnd;
    nid.uID = TRAY_UID;
    // SAFETY: Removing our notification icon before exiting.
    unsafe {
        Shell_NotifyIconW(NIM_DELETE, &nid);
    }
}

fn show_context_menu(ctx: &Arc<DaemonContext>, hwnd: HWND) {
    let (paused, phase, lang_code, log_path) = match ctx.shared.lock() {
        Ok(guard) => (
            guard.watcher.is_paused(),
            guard.watcher.phase(),
            guard.config.language.clone(),
            guard.paths.log_file.clone(),
        ),
        Err(_) => return,
    };

    let strings = strings_for(resolve_language(&lang_code));
    let status_line = if paused {
        strings.phase_paused
    } else {
        match phase {
            Phase::Active => strings.phase_active,
            Phase::Waiting => strings.phase_waiting,
            Phase::Suspended => strings.phase_suspended,
        }
    };

    // SAFETY: Standard Win32 popup menu lifecycle.
    let cmd = unsafe {
        let menu = CreatePopupMenu();
        if menu.is_null() {
            return;
        }

        let header_w = to_wide_null(status_line);
        let open_w = to_wide_null(strings.menu_open);
        let steam_w = to_wide_null(strings.menu_launch_steam);
        let pause_w = to_wide_null(if paused {
            strings.menu_resume
        } else {
            strings.menu_pause
        });
        let log_w = to_wide_null(strings.menu_open_log);
        let exit_w = to_wide_null(strings.menu_exit);

        InsertMenuW(
            menu,
            0,
            MF_STRING | MF_DISABLED | MF_GRAYED,
            0,
            header_w.as_ptr(),
        );
        InsertMenuW(menu, 1, MF_SEPARATOR, 0, std::ptr::null());
        InsertMenuW(menu, 2, MF_STRING, CMD_OPEN as usize, open_w.as_ptr());
        InsertMenuW(
            menu,
            3,
            MF_STRING,
            CMD_LAUNCH_STEAM as usize,
            steam_w.as_ptr(),
        );
        InsertMenuW(
            menu,
            4,
            MF_STRING,
            CMD_TOGGLE_PAUSE as usize,
            pause_w.as_ptr(),
        );
        InsertMenuW(menu, 5, MF_STRING, CMD_OPEN_LOG as usize, log_w.as_ptr());
        InsertMenuW(menu, 6, MF_SEPARATOR, 0, std::ptr::null());
        InsertMenuW(menu, 7, MF_STRING, CMD_EXIT as usize, exit_w.as_ptr());

        let mut pt = POINT { x: 0, y: 0 };
        GetCursorPos(&mut pt);
        SetForegroundWindow(hwnd);
        let selected = TrackPopupMenuEx(
            menu,
            TPM_LEFTALIGN | TPM_BOTTOMALIGN | TPM_RIGHTBUTTON | TPM_RETURNCMD,
            pt.x,
            pt.y,
            hwnd,
            std::ptr::null(),
        ) as u32;
        DestroyMenu(menu);
        selected
    };

    match cmd {
        CMD_OPEN => spawn_or_focus_ui_window(ctx),
        CMD_LAUNCH_STEAM => {
            let _ = handle_ipc_request(ctx, IpcRequest::LaunchSteam);
        }
        CMD_TOGGLE_PAUSE => {
            let _ = handle_ipc_request(ctx, IpcRequest::SetPaused { paused: !paused });
        }
        CMD_OPEN_LOG => {
            if log_path.exists() {
                let _ = open_shell_uri(&log_path.to_string_lossy());
            } else if let Some(parent) = log_path.parent() {
                let _ = std::fs::create_dir_all(parent);
                let _ = std::fs::write(&log_path, "");
                let _ = open_shell_uri(&log_path.to_string_lossy());
            }
        }
        CMD_EXIT => {
            ctx.shutdown.store(true, Ordering::Release);
            post_hwnd(ctx, WM_SHUTDOWN_APP);
        }
        _ => {}
    }
}

fn copy_wide_fixed(dst: &mut [u16], text: &str) {
    dst.fill(0);
    let max_len = dst.len().saturating_sub(1);
    for (slot, ch) in dst.iter_mut().take(max_len).zip(text.encode_utf16()) {
        *slot = ch;
    }
}

/// Converts our 32×32 procedural RGBA gamepad into a crisp Win32 `HICON`.
fn create_hicon_from_theme(theme: IconTheme) -> HICON {
    const SIZE: u32 = 32;
    let rgba = render_gamepad_rgba(SIZE, theme);

    let bmi = BITMAPINFO {
        bmiHeader: BITMAPINFOHEADER {
            biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32,
            biWidth: SIZE as i32,
            biHeight: -(SIZE as i32), // top-down DIB
            biPlanes: 1,
            biBitCount: 32,
            biCompression: BI_RGB,
            biSizeImage: 0,
            biXPelsPerMeter: 0,
            biYPelsPerMeter: 0,
            biClrUsed: 0,
            biClrImportant: 0,
        },
        bmiColors: [unsafe { std::mem::zeroed() }],
    };

    // SAFETY: Creating a 32bpp DIB section, writing BGRA pixels, creating an icon, and freeing temporary GDI bitmaps.
    unsafe {
        let mut bits: *mut std::ffi::c_void = std::ptr::null_mut();
        let hbm_color = CreateDIBSection(
            std::ptr::null_mut(),
            &bmi,
            DIB_RGB_COLORS,
            &mut bits,
            std::ptr::null_mut(),
            0,
        );
        if hbm_color.is_null() || bits.is_null() {
            return std::ptr::null_mut();
        }

        let dst = std::slice::from_raw_parts_mut(bits.cast::<u8>(), (SIZE * SIZE * 4) as usize);
        for px in 0..(SIZE * SIZE) as usize {
            let i = px * 4;
            dst[i] = rgba[i + 2]; // B
            dst[i + 1] = rgba[i + 1]; // G
            dst[i + 2] = rgba[i]; // R
            dst[i + 3] = rgba[i + 3]; // A
        }

        let hbm_mask = CreateBitmap(SIZE as i32, SIZE as i32, 1, 1, std::ptr::null());
        let ii = ICONINFO {
            fIcon: 1,
            xHotspot: 0,
            yHotspot: 0,
            hbmMask: hbm_mask,
            hbmColor: hbm_color,
        };
        let hicon = CreateIconIndirect(&ii);
        DeleteObject(hbm_color);
        if !hbm_mask.is_null() {
            DeleteObject(hbm_mask);
        }
        hicon
    }
}
