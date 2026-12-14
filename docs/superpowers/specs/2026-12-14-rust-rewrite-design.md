# Controller Starter v2 — Pure Rust Rewrite & Emerald Dark Redesign

**Date:** 2026-12-14  
**Author:** Samet Ege (designed with Antigravity)  
**Repository:** `https://github.com/SametEge/ControllerStarter`  
**License:** MIT

---

## 1. Intent & Why

Controller Starter gives Windows PC gamers a console-like loop: turn on an Xbox/XInput controller and Steam opens (Big Picture by default); turn it off and the running Steam game plus Steam shut down cleanly.

The v1 implementation (PowerShell 5.1 + WinForms + small C# launcher/setup stubs) suffers from two core problems:

1. **Dated, unpolished visual appearance:** The WinForms setup/settings windows look like legacy Windows 7 light-mode dialogs with a blocky programmatic GDI+ icon, plain checkboxes, and cramped monochrome status text.
2. **PowerShell/antivirus friction:** Persisting a hidden `powershell.exe` startup script triggered behavioral antivirus quarantines (e.g., Bitdefender `Atc4.Detection`) and split the project awkwardly across PowerShell scripts, C# stubs, and batch wrappers.

**Goal of v2:** Reorganize the repository and rewrite Controller Starter from scratch in **100% pure Rust** (`x86_64-pc-windows-msvc`) with a bespoke **greenish, modern dark-mode UI** (deep forest-obsidian surfaces + vibrant Xbox-inspired emerald green accents), zero external runtime dependencies, ultra-low background tray footprint, refreshed English & Turkish documentation with real screenshots, updated CI & code-signing policy, and clean synchronization back to GitHub.

---

## 2. Goals, Non-Goals, and Anti-Goals

### Goals
- **Complete feature parity with v1:**
  - XInput controller polling across slots `0..=3` with dynamic DLL fallback (`xinput1_4.dll` → `xinput1_3.dll` → `xinput9_1_0.dll`).
  - Deterministic watcher state machine: `Waiting` → `Active` (after `connectDebounceSeconds`) → `Waiting` (after `disconnectGraceSeconds`), `Active` → `Suspended` (user closed Steam manually after startup grace window) → `Waiting` (after controller stays disconnected for `disconnectGraceSeconds`), plus `Paused` mode and `launchIfControllerAlreadyConnectedAtStartup`.
  - Steam auto-discovery (Registry `HKCU\Software\Valve\Steam`, `HKLM\...\WOW6432Node\Valve\Steam`, `HKLM\...\Valve\Steam`, standard Program Files fallbacks, plus manual `steamExePath` override).
  - Multi-drive Steam game detection by parsing `steamapps\libraryfolders.vdf` and matching running process executable paths under `<library>\steamapps\common\`.
  - Narrow, safe shutdown sequence: send `WM_CLOSE` to top-level windows of detected game processes, wait up to `gracefulCloseTimeoutSeconds`, force-terminate only remaining game PIDs; then invoke `steam.exe -shutdown`, wait up to `steamShutdownTimeoutSeconds`, force-terminate `steam.exe` / `steamwebhelper.exe` only on timeout.
  - Full `config.json` backwards compatibility for all 17 existing configuration keys (including tolerant deserialization of `steamLaunchArgs` as either a single string like `"-bigpicture"` or a string array `["-bigpicture"]`).
  - Rotating local UTF-8 log (`logs/controller-starter.log`, rotates to `.1` past `logMaxSizeKB`).
  - Bilingual UI & tray menus (`auto`, `tr`, `en`; `auto` follows Windows UI language).
  - Transparent Windows autostart via Startup-folder shortcut (`%APPDATA%\Microsoft\Windows\Start Menu\Programs\Startup\Controller Starter.lnk`), reading & clearing `HKCU\...\Explorer\StartupApproved\StartupFolder` so the toggle reflects Task Manager / Windows Settings state accurately, and automatically removing any legacy `ControllerStarter` Scheduled Task.
  - Single-instance enforcement via named Windows Mutex (`Global\ControllerStarter_SametEge`).
  - CLI diagnostic mode (`--once`) printing controller/XInput/Steam/autostart/library/game status to the parent console.
  - Single-file self-contained per-user installer (`ControllerStarterSetup.exe`) with no admin rights required, Start Menu & optional Desktop shortcuts, *Apps & features* registration, and `/uninstall` + `/quiet` support.
- **Enhanced live visibility (using pure XInput data already present):**
  - Per-slot controller indicator (`P1`–`P4`) showing active pads and wireless battery level (`XInputGetBatteryInformation`: Wired / Full / Medium / Low / Empty).
  - Live Steam state (`Running` / `Ready` / `Not found`) and detected running Steam game title(s).
  - Quick actions directly in the dashboard (Pause/Resume, Launch/Focus Steam, Open Log).
- **Bespoke modern greenish dark UI (no stock ImGui look):**
  - Custom-painted obsidian + Xbox-emerald `egui` design system shared by both the main Dashboard/Settings window and the Installer wizard.
  - Custom supersampled vector gamepad artwork shared across UI headers, multi-size `.ico` resources, and 3-state tray icons (Active emerald, Waiting cool slate-sage, Suspended/Paused warm amber).
- **Ultra-low idle memory in tray:**
  - Process-split UI model: the persistent background daemon holds **no GPU/OpenGL context** (~4–8 MB RAM, ~0% CPU) and launches `ControllerStarter.exe --window` on demand over a local Windows Named Pipe (`\\.\pipe\ControllerStarter_SametEge`), releasing 100% of GPU memory immediately when the window closes.
- **Repository, CI, Docs & GitHub hygiene:**
  - Sync with `origin/main` (`a470a99`) before committing so no remote history is lost.
  - Replace legacy `app/`, `src/*.cs`, `build/Build-*.ps1` with a clean Cargo workspace.
  - Update `.github/workflows/build.yml` and `docs/code-signing-policy.md` for the pure Rust build.
  - Capture **real screenshots** of the compiled Rust app and installer in both English and Turkish (`docs/app-en.png`, `docs/app-tr.png`, `docs/setup-en.png`, `docs/setup-tr.png`) and rewrite `README.md` and `README.tr.md`.
  - Push cleanly to `https://github.com/SametEge/ControllerStarter.git`.

### Non-Goals
- Cross-platform (Linux / macOS) support — strictly Windows 10 & 11 (`x86_64-pc-windows-msvc`).
- DirectInput / DualSense / Switch Pro native HID translation (XInput only; README continues noting DS4Windows / Steam Input).
- Managing non-Steam stores/launchers beyond the existing `extraGameProcessNames` config list.
- Any network calls, telemetry, crash reporting, or auto-updater (100% offline, preserving the privacy guarantee in `docs/code-signing-policy.md`).
- Purchasing or provisioning a paid code-signing certificate (CI retains the SignPath enrollment hook cleanly).

### Anti-Goals
- Shipping a UI that looks like default grey/blue `egui` dev widgets.
- Keeping an OpenGL/GPU window alive in RAM while minimized to tray.
- Breaking compatibility with existing v1 `config.json` files or widening process termination beyond `steamapps\common\` + `extraGameProcessNames`.
- Requiring external runtimes (.NET, PowerShell, Edge WebView2, Node.js) or administrator privileges.
- Publishing mockups or stale PowerShell screenshots/instructions in the README or code signing policy.

---

## 3. Constraints

- **Platform & Toolchain:** Windows 10 / 11 (`x86_64-pc-windows-msvc`), Rust stable (`1.100.1` available locally; GitHub Actions `windows-latest` with `dtolnay/rust-toolchain@stable`).
- **Licensing:** Strictly MIT-compatible dependencies only (no GPL/LGPL or attribution-mandating UI licenses).
- **Privacy & Security:** Zero outbound network connections; no elevation/UAC manifest (`asInvoker`); `SetCurrentProcessExplicitAppUserModelID("SametEge.ControllerStarter")`; transparent Startup-folder autostart pointing directly to `ControllerStarter.exe --minimized`.
- **Installer Footprint:** Single self-contained `ControllerStarterSetup.exe` embedding the release `ControllerStarter.exe` + `LICENSE` (compressed via `flate2` + `include_bytes!`). `crates/setup/build.rs` reads `CONTROLLER_STARTER_APP_EXE` if set (otherwise defaults to `target/release/ControllerStarter.exe`) so CI/SignPath can perform **two-stage signing** (sign `ControllerStarter.exe` first, embed the signed binary into `ControllerStarterSetup.exe`, then sign the installer) so both installed and installer binaries pass Windows 11 Smart App Control once enrolled.
- **Data Root Resolution (Answered by v1 & policy):** `config.json` and `logs/controller-starter.log` always live next to `ControllerStarter.exe` (`<exe_dir>\config.json`, `<exe_dir>\logs\`), matching v1 and `docs/code-signing-policy.md`. Only if `<exe_dir>` is read-only (e.g. a portable user places the exe inside `C:\Program Files\`) does `paths.rs` fall back to `%LOCALAPPDATA%\Controller Starter\`.
- **Graphics Context (`glow`):** Both GUI windows use `eframe` with the lightweight `glow` (OpenGL 2.0+) renderer for fast compiles and small binaries (targeted at Steam gaming PCs). The tray daemon, `--once`, and `/uninstall /quiet` require **no GPU/OpenGL**. If OpenGL context creation ever fails (e.g., RDP / Windows Sandbox without a GPU), the UI catches the `eframe` error and displays a clean localized native Win32 `MessageBoxW` rather than failing silently. *(Design call: chosen over `wgpu` to avoid doubling binary/installer size by ~15–20 MB.)*
- **Backward Upgrade Path:** Running the new installer over an existing v1 install (`%LOCALAPPDATA%\Programs\Controller Starter`) must cleanly stop any running v1 PowerShell/exe instance, remove legacy scheduled task if present, preserve any existing user `config.json` (do not blindly overwrite user settings), and remove obsolete `.ps1`/`.bat` files from the install folder.

---

## 4. Approaches Considered

| Approach | Summary | Trade-offs | Verdict |
|---|---|---|---|
| **1. Pure Rust + Embedded WebView2 (`wry` + `tao`)** | Rust engine + HTML/CSS/SVG UI embedded via `include_str!`, rendered in OS Edge WebView2 (no Node/npm), WebView destroyed on close. | Maximum CSS visual finesse, tiny binary, but depends on Windows Edge WebView2 runtime being installed. | Not chosen |
| **2. 100% Pure Rust Native GPU UI (`egui` / `eframe` + `tray-icon`)** | Pure Rust engine + custom-painted dark-emerald `egui` UI (`glow` renderer) + process-split Win32 tray daemon + pure Rust `egui` installer. | **Zero external OS runtime dependencies** (works even without WebView2/.NET/PowerShell), 100% MIT-clean Rust crates, single native exe; requires bespoke `egui` widget painting & process-split window model for low idle RAM and premium visual polish. | **Chosen by user** |
| **3. Tauri v2 + NSIS** | Rust backend + Tauri v2 framework + NSIS installer bundler. | Heavy framework/bundler overhead; disrupts the simple self-contained `ControllerStarterSetup.exe` + transparent SignPath CI build. | Not chosen |

*(Slint was eliminated prior to presentation due to MIT license friction — GPLv3 vs. attribution-requiring Royalty-Free license.)*

---

## 5. Architecture & Technical Design

### 5.1 Cargo Workspace Layout

```text
ControllerStarter/
├── Cargo.toml                         # Workspace root + optimized release profile (lto, codegen-units=1, strip)
├── Cargo.lock
├── crates/
│   ├── core/                          # controller-starter-core (zero GUI dependencies)
│   │   └── src/
│   │       ├── lib.rs
│   │       ├── config.rs              # Config struct (17 keys), tolerant deserialization, load/save
│   │       ├── i18n.rs                # TR / EN / auto language resolution & full string tables
│   │       ├── xinput.rs              # Dynamic xinput1_4 -> xinput1_3 -> xinput9_1_0 + battery info
│   │       ├── steam.rs               # Registry + fallback steam.exe lookup, libraryfolders.vdf parser, launch/shutdown
│   │       ├── process.rs             # Win32 process snapshot, exe path matching, WM_CLOSE -> timeout -> TerminateProcess
│   │       ├── watcher.rs             # Pure deterministic state machine (injectable clock & system traits for unit tests)
│   │       ├── autostart.rs           # Startup folder .lnk (IShellLinkW), StartupApproved read/clear, legacy task cleanup
│   │       ├── icons.rs               # 4x supersampled vector gamepad renderer -> RGBA & multi-size .ico (DIB 16..128 + PNG 256)
│   │       ├── logging.rs             # Rotating local file logger
│   │       ├── ipc.rs                 # Local Windows Named Pipe JSON-line protocol (daemon <-> UI window)
│   │       └── paths.rs               # Portable/installed data root resolution & single-instance mutex
│   ├── ui/                            # controller-starter-ui (shared dark-emerald egui theme & custom widgets)
│   │   └── src/
│   │       ├── lib.rs
│   │       ├── theme.rs               # Obsidian-Emerald palette, Segoe UI font setup (full TR glyphs), DWM Win11 dark chrome
│   │       ├── widgets.rs             # Custom frameless titlebar, radial emerald glow, cards, animated toggles, segmented picker, grace stepper, slot/battery pills, buttons, progress bar
│   │       └── artwork.rs             # High-DPI vector gamepad mark & icon texture loader
│   ├── app/                           # Binary: ControllerStarter.exe (windows subsystem)
│   │   ├── build.rs                   # Generates multi-size app.ico + embeds Windows VERSIONINFO & DPI-aware manifest
│   │   └── src/
│   │       ├── main.rs                # CLI mode dispatcher
│   │       ├── daemon.rs              # Lightweight Win32 tray host + watcher thread + Named Pipe IPC server
│   │       └── window.rs              # On-demand eframe/egui Dashboard & Settings (and Setup) window
│   └── setup/                         # Binary: ControllerStarterSetup.exe (windows subsystem)
│       ├── build.rs                   # Embeds app.ico + VERSIONINFO + manifest; embeds release ControllerStarter.exe payload
│       └── src/
│           ├── main.rs                # CLI flags (/uninstall, /quiet) & mode dispatcher
│           ├── install.rs             # Install / upgrade / uninstall engine (shortcuts, registry, autostart, detached self-delete)
│           └── wizard.rs              # Matching dark-emerald eframe/egui setup & uninstall wizard
├── docs/
│   ├── code-signing-policy.md
│   ├── app-en.png
│   ├── app-tr.png
│   ├── setup-en.png
│   └── setup-tr.png
├── .github/workflows/build.yml
├── README.md
├── README.tr.md
└── LICENSE
```

### 5.2 Operating Modes & Process-Split Architecture (`ControllerStarter.exe`)

`ControllerStarter.exe` uses `#![windows_subsystem = "windows"]` (never flashes a console window). Its CLI modes:

| Invocation | Behavior |
|---|---|
| `ControllerStarter.exe` *(no args — e.g. Start Menu / Desktop click)* | If daemon already running → sends `ShowWindow` over Named Pipe so the Dashboard opens immediately (no error popup). If daemon not running → spawns daemon in background and opens the Dashboard window. |
| `ControllerStarter.exe --minimized` *(used by Windows Startup shortcut)* | Starts the Win32 tray daemon silently with **zero GPU/OpenGL context** (~4–8 MB RAM). If already running, exits silently with code 0. |
| `ControllerStarter.exe --window` *(or `--settings` / `--setup`)* | Opens the on-demand `eframe`/`egui` Dashboard & Settings window (or first-run Setup mode with `--setup`). Connects to the running daemon via Named Pipe `\\.\pipe\ControllerStarter_SametEge` (or runs standalone snapshot polling if daemon isn't active). When closed, the UI process exits completely, releasing 100% of GPU/VRAM/egui memory. |
| `ControllerStarter.exe --once [--config <path>]` | Calls `AttachConsole(ATTACH_PARENT_PROCESS)` so output prints cleanly to the calling terminal, outputs the diagnostic report (Controller connected, Pad slots + battery, XInput backend, Steam path, Steam running, Autostart enabled, Game folders, Detected games), and exits. |
| `ControllerStarter.exe --screenshot <out.png> [--lang tr\|en] [--mock-state active\|waiting\|suspended]` *(internal/dev flag, also supported in setup exe)* | Renders a deterministic real frame of the compiled `egui` window (or captures it) to generate authentic, crisp README screenshots during build/verification without hand-cropping. *(Builder's call on exact capture mechanism — e.g., `egui::ViewportCommand::Screenshot` saved to PNG!)* |

### 5.3 Named Pipe IPC Protocol (`daemon` ↔ `window`)

Local Windows Named Pipe `\\.\pipe\ControllerStarter_SametEge` using newline-delimited JSON messages (single-user DACL / local-only, zero network sockets):
- **UI → Daemon requests:**
  - `GetSnapshot` → returns `LiveSnapshot { phase, paused, pads: [SlotInfo; 4], xinput_backend, steam_exe, steam_running, detected_games, disconnect_countdown_secs, autostart_enabled, log_path }`
  - `SetPaused(bool)` → toggles pause immediately and updates tray icon/tooltip
  - `ReloadConfig` → reloads `config.json` from disk, refreshes Steam paths & tray UI language
  - `LaunchSteam` → triggers Steam launch (Big Picture if configured). **State-machine semantics (design call):** if a controller is currently connected and the watcher is not `Paused` (`Waiting` or `Suspended`), a successful manual launch transitions the watcher into `Active` (`SteamLaunchedByUs = true`, `SessionStartedAt = now`, `SteamMissingSince = None`) so turning the controller off later closes the game and Steam as expected; if no controller is connected or the watcher is `Paused`, Steam launches without entering `Active` (avoiding immediate unintended auto-shutdown).
  - `ShowWindow` → daemon ensures a single `--window` child is open and focused
  - `Shutdown` → cleanly stops the daemon (used by tray Exit or installer upgrade/uninstall)
- **Single UI window guard:** Daemon tracks the child UI process handle (and uses a secondary named event/mutex or brings existing window to foreground via `SetForegroundWindow` if `--window` is already open) so double-clicking the tray icon twice focuses the existing window rather than opening duplicates.

### 5.4 Visual Design System ("Yeşilimsi Güzel Modern")

Both `ControllerStarter.exe --window` and `ControllerStarterSetup.exe` share `crates/ui` so the entire product feels like one cohesive, handcrafted Windows 11 native-class app.

#### Palette (Forest-Obsidian + Xbox Emerald)
- **Window Canvas:** `#090D0B` (deep obsidian with subtle dark-pine tint)
- **Elevated Card Surface:** `#111814` with `1px` border `#1E2E25` and subtle top hairline highlight
- **Interactive / Input Surface:** `#16201B` (hover border `#2E5640`, focus ring `#1ED760`)
- **Primary Accent (Xbox Emerald):** `#1ED760` (hover `#34E273`, pressed `#16A34A`, soft fill `rgba(30, 215, 96, 0.13)`)
- **State Semantic Colors:**
  - `Active`: Emerald `#1ED760`
  - `Waiting`: Cool Sage-Slate `#7E9489`
  - `Suspended` / `Paused`: Warm Amber `#F59E0B`
  - `Warning / Missing Steam`: Soft Coral `#F87171`
- **Typography Colors:** Primary `#F0F7F3`, Secondary `#94ABA0`, Muted `#5C7266`

#### Typography & Window Chrome
- **Font:** Load Windows native **Segoe UI** (`segoeui.ttf` + `segoeuib.ttf` / `SegUIVar.ttf`) + `consola.ttf` for paths/monospace, falling back cleanly to `egui`'s default if absent, ensuring crisp native rendering and 100% Turkish glyph coverage (`ç, ğ, ı, İ, ö, ş, ü`).
- **Chrome:** Custom frameless window (`decorations: false`, draggable top bar, sleek custom minimize & close buttons) enhanced via Windows DWM APIs (`DWMWA_WINDOW_CORNER_PREFERENCE = DWMWCP_ROUND`, `DWMWA_USE_IMMERSIVE_DARK_MODE = 1`, `DWMWA_BORDER_COLOR` subtly emerald-tinted `#223B2D` on Windows 11; clean crisp `1px` custom painted border fallback on Windows 10).
- **Ambient Greenish Glow:** Soft multi-layer radial glow painted behind the top header (`painter.circle_filled` concentric alpha stops) that responds dynamically to watcher state (subtle deep-emerald glow when Waiting, rich vibrant Xbox-green aura when Active, warm amber tint when Suspended/Paused).
- **Custom Vector Gamepad Mark:** Smooth, modern ergonomic gamepad silhouette with rounded dual grips, sculpted D-pad, angled ABXY cluster, and an illuminated central circular emerald ring — rendered cleanly via supersampled rasterization (for `.ico` and tray icons) and vector paths/high-DPI texture in the UI header.

#### Main Window Layout (`480 × 680` logical px)
```text
┌──────────────────────────────────────────────────────────┐
│ [◉] Controller Starter          [Oto|TR|EN]   [—]  [×]  │  ← Custom frameless bar + emerald ambient glow
│     v2.0                                                 │
├──────────────────────────────────────────────────────────┤
│ ┌──────────────────────────────────────────────────────┐ │
│ │ ● HAZIR — KONTROLCÜ BEKLENİYOR       [Duraklat] [Log]│ │  ← Live Hero Status Card (state pill + quick actions)
│ │                                                      │ │
│ │ [ P1 ● %85 ]  [ P2 ○ ]  [ P3 ○ ]  [ P4 ○ ]          │ │  ← 4-slot XInput bar with live wireless battery
│ │                                                      │ │
│ │ Steam   ● Hazır · C:\Program Files (x86)\Steam\...   │ │  ← Live Steam status + active Steam game badge
│ │ Oyun    —                                            │ │
│ └──────────────────────────────────────────────────────┘ │
│                                                          │
│ DAVRANIŞ & AYARLAR                                       │
│ ┌──────────────────────────────────────────────────────┐ │
│ │ Windows başlangıcında çalıştır                ( ●)  │ │  ← Smooth animated emerald toggle switches
│ │ Başlangıç uygulamaları listesinde görünür            │ │
│ │ ──────────────────────────────────────────────────── │ │
│ │ Steam'i Big Picture modunda aç                ( ●)  │ │
│ │ Bağlantı kesilince oyunu kapat                ( ●)  │ │
│ │ Bağlantı kesilince Steam'i kapat              ( ●)  │ │
│ │ Bildirimleri göster                           ( ●)  │ │
│ └──────────────────────────────────────────────────────┘ │
│                                                          │
│ BAĞLANTI KOPMA BEKLEME SÜRESİ                            │
│ ┌──────────────────────────────────────────────────────┐ │
│ │ Süre  [ − ]  20 sn  [ + ]      [10s][20s][60s][90s]  │ │  ← Stepper + one-click preset pills
│ │ Xbox kontrolcüsü 15 dk hareketsizlikte kapanır.      │ │
│ └──────────────────────────────────────────────────────┘ │
│                                                          │
│ STEAM KONUMU                                             │
│ ┌──────────────────────────────────────────────────────┐ │
│ │ [ Otomatik algılandı (boş bırakılabilir) ]  [Gözat]  │ │  ← Dark input + native Windows file picker
│ └──────────────────────────────────────────────────────┘ │
│                                                          │
│  Kaydedildi ✓                       [Kapat]  [ Kaydet ]  │  ← Primary glowing emerald CTA
└──────────────────────────────────────────────────────────┘
```
*(When launched with `--setup`, the primary CTA reads `Kur ve Başlat` / `Install and Start` and enables autostart by default.)*

#### Installer Wizard Layout (`480 × 450` logical px — `ControllerStarterSetup.exe`)
- Identical obsidian-emerald aesthetic, custom frameless header, emerald ambient glow, vector gamepad emblem, short tagline.
- Install location input (`%LOCALAPPDATA%\Programs\Controller Starter` default) + native folder picker (`Gözat...`).
- Toggle switches: **Windows başlangıcında çalıştır**, **Masaüstü kısayolu oluştur**, **Kurulumdan sonra başlat**.
- Smooth emerald animated progress bar + step text during extraction/shortcut/registration.
- Clean inline success screen (with note on pinning the tray icon and a single `Tamam` / `Done` button — no jarring Win32 `MessageBox` popup!).
- `/uninstall` shows a matching dark-emerald confirmation card (or runs silently with `/quiet`), stops the running daemon via IPC (plus process fallback), removes Startup shortcut + legacy scheduled task + Start Menu/Desktop shortcuts + HKCU Uninstall key, and schedules detached self-removal of the install folder.

### 5.5 System Tray & Notifications
- Native Windows notification area icon (`Shell_NotifyIconW` / `tray-icon` + `muda` or direct Win32 popup menu) with 3 crisp status icons:
  - **Emerald Green** (`#1ED760`): Active game session
  - **Cool Slate-Sage** (`#8B9E94`): Armed & waiting for controller
  - **Warm Amber** (`#F59E0B`): Suspended (user manually quit Steam) or Paused
- **Double-click** (or left-click) opens/focuses the Dashboard & Settings window.
- **Right-click menu:** Status header (disabled info item), `Durum ve Ayarlar...`, `Steam'i Aç`, `Duraklat` / `Devam et`, `Log dosyasını aç`, separator, `Çıkış`.
- **Notifications:** Native Windows tray balloon/toast notifications (`NIF_INFO` with app icon + AppUserModelID) for session started, controller lost countdown, session closed, and Steam launch failure (respecting `showNotifications`).

### 5.6 CI, Code Signing Policy, README & GitHub
- **`.github/workflows/build.yml`:**
  - Runs on `windows-latest` (`push` to `main` & `v*` tags, `pull_request`, `workflow_dispatch`).
  - Installs Rust stable (`dtolnay/rust-toolchain@stable`) + `Swatinem/rust-cache@v2`.
  - Runs `cargo test --workspace` and `cargo clippy --workspace -- -D warnings`.
  - Builds `ControllerStarter.exe` (`cargo build --release -p controller-starter-app`), then builds `ControllerStarterSetup.exe` (`cargo build --release -p controller-starter-setup`) embedding the release app binary (honoring `CONTROLLER_STARTER_APP_EXE` so a SignPath signing step can slot cleanly between the two builds and again after the installer build).
  - Verifies version metadata, non-zero sizes, and embedded payload presence.
  - Uploads `ControllerStarterSetup.exe` (artifact name `ControllerStarterSetup`, preserving existing CI/SignPath convention) and standalone portable `ControllerStarter.exe` (`ControllerStarterPortable`), and attaches both to GitHub Releases on `v*` tags. Preserves clear SignPath two-stage signing hook comments.
- **`docs/code-signing-policy.md`:** Updated accurately to reflect the pure Rust/Cargo build, the two Rust executables (`ControllerStarterSetup.exe` and `ControllerStarter.exe`), zero network/telemetry privacy, and narrow Steam-only process termination.
- **`README.md` & `README.tr.md`:** Completely refreshed for v2 Rust edition — Rust & MIT badges, zero-dependency highlight, crisp new real screenshots (`docs/app-en.png` / `docs/app-tr.png` + collapsible or secondary `setup` preview), updated Quick Start, updated Architecture/Files tree, `--once` CLI usage, Building from Source (`cargo build --release`), updated Smart App Control note (honest about unsigned binaries while highlighting that PowerShell is completely gone and `cargo build` lets anyone compile from source), Configuration table (all 17 keys), Troubleshooting, Safety, Uninstalling.
- **Git & GitHub Sync:**
  - Fast-forward/rebase onto `origin/main` (`a470a99`) cleanly before committing.
  - Keep `.gitignore` updated (`target/`, `*.exe`, `logs/`, `*.log*`).
  - Push cleanly to `origin/main` (prompting user to sign in if Git Credential Manager / `gh` needs interactive GitHub auth).

---

## 6. Decisions Made vs. Left to the Builder

### Decided (User + Design Calls)
- **User decided:** Rewrite in Rust, reorganize repository, choose **Approach 2 (`egui` / `eframe` + pure Rust tray)**, modern greenish dark visual direction ("yeşilimsi güzel modern bir detay yap çok iyi olsun"), update README, and push back to GitHub.
- **Design calls (for user review):**
  1. **Process-split tray daemon + on-demand `egui` window** over a local Named Pipe so idle tray memory stays ~4–8 MB with zero background GPU context.
  2. **Pure Rust `ControllerStarterSetup.exe`** matching the same dark-emerald `egui` UI, keeping the exact v1 single-file installer + per-user install + *Apps & features* UX.
  3. **Custom frameless dark window** with Windows 11 DWM rounded corners & emerald-tinted border (and crisp `1px` border on Windows 10) + native Windows `Segoe UI` typography.
  4. **Extra live status details** in the hero card: XInput slots `P1`–`P4` with wireless battery level (`XInputGetBatteryInformation`) and detected running Steam game name, plus quick Pause/Log buttons — zero extra config complexity.
  5. **Remove legacy PowerShell / C# files** (`app/`, `src/*.cs`, `build/*.ps1`) cleanly once Rust replacement is verified, keeping git history intact.
  6. **Backwards-compatible `config.json`** (all 17 keys preserved, tolerant string-or-array `steamLaunchArgs`, always stored next to the executable with read-only fallback to `%LOCALAPPDATA%\Controller Starter\`, preserved on v1→v2 upgrade).
  7. **`LaunchSteam` state-machine semantics:** if a pad is connected and not paused, manual `LaunchSteam` enters `Active` (managed session); if no pad is connected or paused, launches Steam without entering `Active`.
  8. **Renderer & CI artifacts:** `eframe` with `glow` (OpenGL 2.0+) + clean native Win32 error fallback on non-GPU/RDP systems (tray daemon & CLI stay 100% GPU-free); CI supports two-stage SignPath signing via `CONTROLLER_STARTER_APP_EXE` and publishes both `ControllerStarterSetup.exe` and standalone portable `ControllerStarter.exe`.

### Left to the Builder
- Exact Rust crate versions (`windows` / `windows-sys`, `eframe`/`egui`, `tray-icon`, `serde`, `serde_json`, `rfd`, `flate2`, `winresource`/`embed-resource`, etc.) verified against `crates.io` / Context7 during planning.
- Exact `egui` custom widget geometry (padding, rounding radii, animation durations) within the specified palette and layout.
- Exact screenshot capture hook (`egui::ViewportCommand::Screenshot` or offscreen capture) used to produce `docs/app-en.png`, `docs/app-tr.png`, `docs/setup-en.png`, `docs/setup-tr.png`.
- Exact internal structure of unit tests (mock clock + mock XInput/Steam/Process traits for deterministic state machine coverage, `libraryfolders.vdf` parser tests, config migration tests).
