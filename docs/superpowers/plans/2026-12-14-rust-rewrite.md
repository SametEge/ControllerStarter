# Controller Starter v2 (Pure Rust Rewrite) Implementation Plan

> **For agentic workers:** Executing inline directly per user instruction ("kontrol sorma güzelce yap readme yi güncel github bağlımı bana bir şey sorma direk yap"). Follow TDD and verification-before-completion on every task.

**Goal:** Rewrite Controller Starter from PowerShell/C# WinForms into a 100% pure Rust Windows application and single-file installer with a bespoke obsidian-and-emerald `egui` UI, refresh TR/EN READMEs with real captured screenshots, update CI & code-signing policy, and push cleanly to GitHub.

**Architecture:** Four-crate Cargo workspace (`crates/core`, `crates/ui`, `crates/app`, `crates/setup`) targeting `x86_64-pc-windows-msvc`. `ControllerStarter.exe` uses a process-split model: a lightweight pure Win32 tray daemon (~4–8 MB RAM, zero GPU context) communicating over local Named Pipe `\\.\pipe\ControllerStarter_SametEge` with an on-demand `eframe`/`egui` (`glow`) Dashboard & Settings window. `ControllerStarterSetup.exe` embeds deflate-compressed `ControllerStarter.exe` + `LICENSE` (with `CONTROLLER_STARTER_APP_EXE` override for two-stage SignPath signing) and provides a matching dark-emerald installer/uninstaller wizard.

**Tech Stack:** Rust stable (`1.100.1`, `edition = "2024"` or `"2021"` — use `edition = "2024"` supported by Rust 1.85+), `eframe 0.38` (`default-features = false`, `glow`, `default_fonts`, `clipboard`, `links`), `egui 0.38`, `windows-sys 0.101`, `windows 0.101` (COM `IShellLinkW` / `IPersistFile` only), `serde 1`, `serde_json 1`, `thiserror 2`, `rfd 0.18`, `flate2 1`, `png 0.18`, `winresource 0.1`.

**Spec:** `docs/superpowers/specs/2026-12-14-rust-rewrite-design.md`

## Global Constraints
- Target platform: Windows 10/11 (`x86_64-pc-windows-msvc`), zero external runtime dependencies (no PowerShell, .NET, WebView2, Node.js).
- MIT-compatible crate licenses only.
- Zero network connections, zero telemetry, `asInvoker` manifest (no admin privileges), AppUserModelID `SametEge.ControllerStarter`.
- Preserve all 17 `config.json` keys and backwards compatibility (including `steamLaunchArgs` as either string or array).
- `config.json` and `logs/controller-starter.log` live next to `ControllerStarter.exe` (read-only fallback: `%LOCALAPPDATA%\Controller Starter\`).
- `cargo test --workspace` and `cargo clippy --workspace --all-targets -- -D warnings` must pass with 0 warnings/failures.
- Real screenshots captured from compiled binaries (`docs/app-en.png`, `docs/app-tr.png`, `docs/setup-en.png`, `docs/setup-tr.png`) and visually inspected before finishing.

## Review Focus
1. **Legacy `config.json` format quirks:** Existing v1 `app/config.json` stores `"steamLaunchArgs": "-bigpicture"` as a bare string, while README documents `["-bigpicture"]`; plus corrupted/partial JSON or out-of-range numeric values (e.g. `pollIntervalSeconds: 0`) must fall back safely without panicking or spinning in a 0ms loop. (Tested in Task 2)
2. **Steam `libraryfolders.vdf` edge cases:** Escaped backslashes (`D:\\SteamLibrary`), mixed casing duplicates between registry Steam root and VDF entries, missing/malformed VDF files, and path prefix collisions (`steamapps\common_other\` must NOT match `steamapps\common\`). (Tested in Task 2)
3. **Process termination safety:** Never match PID ≤ 4, own PID, `ignoreProcessNames` (with or without `.exe` suffix, case-insensitive), or non-Steam paths; ensure `WM_CLOSE` is tried first and `TerminateProcess` only runs after timeout. (Tested in Task 2)
4. **State machine edge cases:** Startup with pad already connected (`launchIfControllerAlreadyConnectedAtStartup: false` -> `Suspended`), brief controller blip shorter than `disconnectGraceSeconds` (cancels countdown, stays `Active`), user manually quitting Steam after 45s startup window + 10s missing check (`Active` -> `Suspended`), manual `LaunchSteam` transitioning to `Active` ONLY when pad is connected and not `Paused`, and `closeSteamOnlyIfLaunchedByThisTool`. (Tested in Task 2)
5. **Upgrade & Uninstall cleanliness:** Upgrading over v1 preserves existing `config.json`, stops running v1 PowerShell/exe processes, removes legacy scheduled task + obsolete `.ps1`/`.bat` files; `/uninstall` cleans Startup shortcut, Start Menu/Desktop shortcuts, HKCU Uninstall key, and schedules detached folder cleanup. (Tested in Task 5)

---

### Task 1: Workspace Scaffold & Git Cleanup Preparation
**Files:**
- Modify: `.gitignore`
- Create: `Cargo.toml` (workspace root with `[workspace]`, `[workspace.package]`, `[workspace.dependencies]`, `[profile.release]`)
- Create: `crates/core/Cargo.toml`, `crates/ui/Cargo.toml`, `crates/app/Cargo.toml`, `crates/setup/Cargo.toml`
- Create minimal `lib.rs` / `main.rs` stubs to verify dependency resolution & compilation baseline.

**Verification:** `cargo metadata --format-version 1` succeeds and `cargo check --workspace` resolves all crates cleanly.

---

### Task 2: `controller-starter-core` Engine & Comprehensive Unit Tests (TDD)
**Files:**
- Create: `crates/core/src/lib.rs`
- Create: `crates/core/src/config.rs` (`Config`, tolerant `StringOrVec` for `steamLaunchArgs`, `load_config`, `save_config`, clamped safe getters)
- Create: `crates/core/src/i18n.rs` (`Language`, `Strings`, `resolve_language`, `strings_for`, complete TR & EN copy)
- Create: `crates/core/src/logging.rs` (`Logger`, rotating UTF-8 log with `.1` rotation)
- Create: `crates/core/src/paths.rs` (`AppPaths`, exe-dir-first with `%LOCALAPPDATA%\Controller Starter` read-only fallback, `SingleInstanceGuard` via Win32 `CreateMutexW`)
- Create: `crates/core/src/xinput.rs` (`PadBattery`, `PadSlot`, `XInputSnapshot`, `XInputReader` dynamic `LoadLibraryW` `xinput1_4.dll` -> `xinput1_3.dll` -> `xinput9_1_0.dll`, `XInputGetState` + `XInputGetBatteryInformation`)
- Create: `crates/core/src/steam.rs` (`resolve_steam_exe`, `parse_library_folders_vdf`, `steam_library_game_dirs`, `launch_steam`, `request_steam_shutdown`)
- Create: `crates/core/src/process.rs` (`RunningProcess`, `GameProcess`, `find_game_processes_in`, `list_game_processes`, `is_steam_running`, `stop_game_processes`, `stop_steam_process`, `terminate_v1_and_app_instances`)
- Create: `crates/core/src/watcher.rs` (`Phase`, `WatcherEvent`, `WatcherState`, `SystemOps` trait, `Watcher` deterministic state machine including `tick` and `manual_launch_steam`)
- Create: `crates/core/src/autostart.rs` (`is_autostart_enabled`, `enable_autostart`, `disable_autostart`, `create_shortcut` via COM `IShellLinkW`, `StartupApproved` read/clear, legacy `ControllerStarter` scheduled task cleanup)
- Create: `crates/core/src/icons.rs` (`IconPalette`, `render_gamepad_rgba(size, color)`, `encode_ico_bytes(color)` with DIB 16..128 + PNG 256, `write_ico_file`)
- Create: `crates/core/src/ipc.rs` (`IpcRequest`, `IpcResponse`, `LiveSnapshot`, `PIPE_NAME`, named pipe server listener & synchronous client call)

**Interfaces Produced:**
- `Config`, `Strings`, `Logger`, `AppPaths`, `SingleInstanceGuard`, `XInputReader`, `Watcher`, `Phase`, `WatcherEvent`, `LiveSnapshot`, `IpcRequest`, `IpcResponse`, `autostart::*`, `icons::*`, `steam::*`, `process::*`.

**Verification:** `cargo test -p controller-starter-core` passes all unit tests covering config compatibility, VDF parsing, process matching safety, all watcher state-machine transitions, icon ICO/RGBA generation, i18n resolution, and log rotation.

---

### Task 3: `controller-starter-ui` Bespoke Obsidian-Emerald `egui` Design System
**Files:**
- Create: `crates/ui/src/lib.rs`
- Create: `crates/ui/src/theme.rs` (Exact palette tokens `#090D0B` / `#111814` / `#1ED760`, `configure_theme`, Windows `Segoe UI` + `Consolas` font loading with TR glyphs, `apply_dwm_styling` for Win11 rounded corners, dark mode & emerald border)
- Create: `crates/ui/src/artwork.rs` (`load_gamepad_texture`, `paint_ambient_glow`, `paint_status_dot`, `paint_battery_icon`, `paint_gamepad_badge`)
- Create: `crates/ui/src/widgets.rs` (`window_chrome_bar` with drag + minimize/close, `section_label`, `card_frame`, `toggle_switch_row`, `segmented_control`, `primary_button`, `secondary_button`, `pill_button`, `grace_stepper_row`, `pad_slot_card`, `progress_bar`, `show_gl_fallback_error`)

**Interfaces Produced:**
- `theme::Palette`, `theme::configure_theme`, `theme::apply_dwm_from_cc`, `artwork::*`, `widgets::*`, `capture::ScreenshotHelper` (wraps `ctx.request_screenshot` + `png` encoding for crisp automated captures).

**Verification:** `cargo check -p controller-starter-ui` and `cargo test -p controller-starter-ui` pass with 0 warnings.

---

### Task 4: `controller-starter-app` (`ControllerStarter.exe`) — Daemon, Tray, Dashboard/Settings & CLI
**Files:**
- Create: `crates/app/build.rs` (generates `app.ico` using shared vector artwork spec, embeds Windows icon + VERSIONINFO + DPI-aware `asInvoker` manifest via `winresource`)
- Create: `crates/app/src/main.rs` (CLI argument parser: default, `--minimized`, `--window`/`--settings`, `--setup`, `--once`, `--config`, `--screenshot`, `--lang`, `--mock-state`; `AttachConsole` for `--once`)
- Create: `crates/app/src/daemon.rs` (Single-instance mutex, watcher background thread, Named Pipe server thread, Win32 hidden message window + `Shell_NotifyIconW` 3-state tray icon + `TaskbarCreated` recovery + localized Win32 popup menu + `NIF_INFO` notifications + single UI window tracking)
- Create: `crates/app/src/window.rs` (`eframe` `glow` Dashboard & Settings / Setup app: custom frameless chrome, emerald ambient glow, live Hero Status card with `P1`–`P4` slots & battery + Steam/game status + quick actions, Settings card with live language switch, animated toggle switches, grace stepper + presets, Steam path input + `rfd` Browse dialog, Save/Setup CTA with live daemon reload)

**Verification:**
- `cargo build --release -p controller-starter-app` succeeds cleanly.
- `.\target\release\ControllerStarter.exe --once` prints clean diagnostic report.
- Capture real `docs/app-en.png` and `docs/app-tr.png` via `--screenshot` and visually inspect both via `read_file`.

---

### Task 5: `controller-starter-setup` (`ControllerStarterSetup.exe`) — Single-File Rust Installer & Uninstaller
**Files:**
- Create: `crates/setup/build.rs` (locates `CONTROLLER_STARTER_APP_EXE` env or `target/release/ControllerStarter.exe`, deflate-compresses app exe + `LICENSE` into `OUT_DIR` payload blobs, embeds `app.ico` + VERSIONINFO + `asInvoker` manifest)
- Create: `crates/setup/src/main.rs` (parses `/uninstall`, `/quiet`, `--screenshot`, `--lang`)
- Create: `crates/setup/src/install.rs` (per-user default `%LOCALAPPDATA%\Programs\Controller Starter`, stops existing running daemon/v1 PowerShell processes, preserves existing `config.json`, removes legacy `.ps1`/`.bat` files + scheduled task, writes `ControllerStarter.exe` + `LICENSE` + `Uninstall.exe`, creates Start Menu & optional Desktop shortcuts, writes HKCU Uninstall registry key, configures autostart, uninstalls cleanly with detached `cmd.exe` folder removal)
- Create: `crates/setup/src/wizard.rs` (matching obsidian-emerald `eframe`/`egui` Install & Uninstall wizard UI with folder picker, toggle switches, animated emerald progress bar, inline completion state)

**Verification:**
- `cargo build --release -p controller-starter-setup` succeeds and embeds compressed `ControllerStarter.exe` + `LICENSE`.
- Unit tests for installer payload roundtrip decompression, v1 cleanup list, and CLI arg parsing pass.
- Capture real `docs/setup-en.png` and `docs/setup-tr.png` via `--screenshot` and visually inspect both via `read_file`.

---

### Task 6: Repository Cleanup, Documentation, CI, Full Verification & GitHub Push
**Files:**
- Delete legacy files: `app/`, `src/Launcher.cs`, `src/Setup.cs`, `build/Build-Exe.ps1`, `build/Build-Setup.ps1`, `build/app.ico`, untracked root `ControllerStarterSetup.exe` (keep built output in `target/release/`).
- Modify: `.github/workflows/build.yml` (Rust stable, `cargo test`, `cargo clippy`, two-stage SignPath-compatible build of `ControllerStarter.exe` & `ControllerStarterSetup.exe`, metadata + payload verification, artifact uploads, tag release uploads).
- Modify: `docs/code-signing-policy.md` (updated for Rust/Cargo workspace & two Rust binaries).
- Modify: `README.md` & `README.tr.md` (complete v2 Rust refresh with new screenshots `docs/app-en.png` / `docs/app-tr.png` & `docs/setup-en.png` / `docs/setup-tr.png`, accurate architecture, `--once`, `cargo build`, Smart App Control & SignPath notes, full config table).

**Verification:**
- `cargo fmt --all -- --check` (0 diffs)
- `cargo clippy --workspace --all-targets -- -D warnings` (0 warnings)
- `cargo test --workspace` (all pass)
- Release build of both binaries + `--once` smoke test + inspect all 4 real PNG screenshots.
- Clean git commit & `git push origin main` (verifying remote status).
