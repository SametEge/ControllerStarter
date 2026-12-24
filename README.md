# Controller Starter

**Turn your Xbox controller on — Steam opens. Turn it off — the game and Steam close.**

A console-like experience on Windows, written in pure Rust: pick up the controller, play, put it down. No keyboard, no mouse, no PowerShell, no external runtimes. Lives quietly in the notification area.

🇬🇧 English · [🇹🇷 Türkçe](README.tr.md)

![Build](https://github.com/SametEge/ControllerStarter/actions/workflows/build.yml/badge.svg)
![Platform](https://img.shields.io/badge/platform-Windows%2010%20%7C%2011-0078D6)
![Rust](https://img.shields.io/badge/Rust-100%25-1ED760?logo=rust&logoColor=white)
![License](https://img.shields.io/badge/license-MIT-green)
![Dependencies](https://img.shields.io/badge/runtime%20dependencies-none-brightgreen)

<p align="center">
  <img src="docs/app-en.png" alt="Controller Starter dashboard and settings window" width="460">
</p>

---

## Contents

- [What it does](#what-it-does)
- [Quick start](#quick-start)
- [The tray icon](#the-tray-icon)
- [How it works](#how-it-works)
- [Requirements](#requirements)
- [Project layout](#project-layout)
- [Configuration](#configuration)
- [Troubleshooting](#troubleshooting)
- [Safety & privacy](#safety--privacy)
- [About the binaries](#about-the-binaries)
- [Uninstalling](#uninstalling)
- [License](#license)

---

## What it does

| Event | Result |
|---|---|
| Controller connects (Bluetooth, USB or Xbox Wireless Adapter) | Steam launches — in **Big Picture** mode by default |
| Controller turns off or drops out | The running Steam game is closed gracefully (`WM_CLOSE`), then Steam shuts down cleanly |
| Controller blips out for a moment | Nothing happens — if it comes back within the grace period, your game keeps running |
| You quit Steam yourself while the controller is still on | Steam is not relaunched; the app waits for you to cycle the controller |

### Highlights in v2 (Rust)

- **100% pure Rust native binaries** — zero PowerShell scripts, zero .NET, zero WebView2, zero Node.js.
- **Ultra-lightweight tray daemon** — while sitting in the notification area, no GPU/OpenGL context is kept open (~4–8 MB RAM, ~0% CPU). The dashboard window spawns on demand and releases 100% of GPU memory the moment you close it.
- **Live dashboard** — view connected player slots (`P1`–`P4`), wireless battery level or wired status, Steam state, and currently detected Steam games in real time.
- **Transparent Windows autostart** — uses a standard Startup-folder shortcut (`Controller Starter.lnk`) that shows up in Task Manager and *Settings → Apps → Startup*, honors Windows' `StartupApproved` toggle, and cleans up any legacy v1 Scheduled Task automatically.
- **Bilingual UI** — live `Auto / TR / EN` language switching right from the window header.

---

## Quick start

### Option 1 — Single-file installer (recommended)

1. Download **`ControllerStarterSetup.exe`** from the [latest release](https://github.com/SametEge/ControllerStarter/releases/latest).
2. Run it, choose your options, and click **Install**.
3. Turn your controller on.

<p align="center">
  <img src="docs/setup-en.png" alt="Controller Starter installer" width="440">
</p>

The installer is a single self-contained Rust executable with `ControllerStarter.exe` embedded inside it. It installs per-user under `%LOCALAPPDATA%\Programs\Controller Starter` (no administrator rights), creates Start Menu and optional desktop shortcuts, and registers a standard entry under *Settings → Apps → Installed apps*. Upgrading over v1 preserves your existing `config.json` and removes obsolete PowerShell files automatically.

### Option 2 — Portable executable

Download **`ControllerStarter.exe`** directly from the [latest release](https://github.com/SametEge/ControllerStarter/releases/latest), place it in any writable folder, and run it. `config.json` and `logs/` are created right next to the executable.

### Option 3 — Build from source

Requires the [Rust toolchain](https://rustup.rs/) (`stable-x86_64-pc-windows-msvc`):

```powershell
git clone https://github.com/SametEge/ControllerStarter.git
cd ControllerStarter

# 1. Build the main application
cargo build --release --locked -p controller-starter-app

# 2. (Optional) Build the single-file installer embedding ControllerStarter.exe
cargo build --release --locked -p controller-starter-setup
```

For a one-shot CLI diagnostic report in your terminal:

```powershell
.\target\release\ControllerStarter.exe --once
```

---

## The tray icon

Controller Starter sits quietly in the notification area next to the clock. The icon color tells you its current state:

| Icon | Meaning |
|---|---|
| 🟢 Emerald Green | A game session is active — Steam was launched for your controller |
| ⚪ Slate | Armed and waiting for a controller |
| 🟠 Amber | On hold (you quit Steam yourself, or automation is paused) — cycle the controller to re-arm |

- **Double-click** opens or focuses the Dashboard & Settings window.
- **Right-click** gives quick access to *Status & Settings*, *Open Steam*, *Pause / Resume*, *Open log file*, and *Exit*.
- **Explorer restart resilient** — handles Windows' `TaskbarCreated` message so the tray icon reappears automatically if Explorer restarts.

> Windows hides new tray icons by default. Click the **˄** arrow next to the clock, then drag the gamepad icon down onto the taskbar to pin it permanently.

---

## How it works

Controller detection queries **XInput** directly (`xinput1_4.dll` → `xinput1_3.dll` → `xinput9_1_0.dll`) via `XInputGetState` and `XInputGetBatteryInformation`. Windows is asked directly whether a gamepad is live right now, so a controller going to sleep or running out of battery registers immediately.

The watcher is a small, deterministic state machine:

```text
Waiting   ── controller present 2s ───────────►  launch Steam  ──►  Active
Active    ── controller absent 20s ───────────►  close game + Steam  ──►  Waiting
Active    ── user quit Steam ─────────────────►  Suspended
Suspended ── controller off 20s ──────────────►  Waiting  (armed again)
```

The `Suspended` state prevents a relaunch loop when you close Steam manually while your controller is still switched on.

**Process-split design.** `ControllerStarter.exe --minimized` (used by Windows autostart) runs purely as a Win32 tray host and watcher daemon with no GPU context. Opening the Dashboard spawns `ControllerStarter.exe --window`, which talks to the daemon over a local-only Windows Named Pipe (`\\.\pipe\ControllerStarter_SametEge`, remote clients rejected) and exits cleanly when closed.

**Game detection.** A process is treated as a game only when its executable path lives under a Steam library's `steamapps\common\` directory. All Steam library paths are parsed from `steamapps\libraryfolders.vdf`, so games on secondary drives are found too.

**Shutdown order.** Games receive a polite `WM_CLOSE` message on their top-level windows so they can save progress, followed by up to `gracefulCloseTimeoutSeconds` (default `15s`) before a fallback `TerminateProcess`. Steam is closed via Valve's clean `steam.exe -shutdown` path.

---

## Requirements

- Windows 10 or Windows 11 (64-bit)
- Steam
- An XInput-compatible controller: Xbox Series X|S, Xbox One, Xbox 360, or third-party pads exposing XInput
- Any GPU driver supporting OpenGL 2.0+ for the Settings and Installer UI windows *(the background tray daemon and `--once` CLI require no GPU)*

> DualShock and DualSense controllers are not native XInput devices and will not be seen directly. They work if routed through a translation layer such as DS4Windows or Steam Input.

---

## Project layout

```text
ControllerStarter/
├── Cargo.toml                     # Workspace manifest & release profile
├── Cargo.lock                     # Pinned MIT/Apache-2.0 dependency graph
├── crates/
│   ├── core/                      # Pure Rust engine: XInput, Steam/VDF, process, state machine, autostart, IPC, vector icons
│   ├── ui/                        # Shared matte-graphite & jade egui theme, DWM styling & custom widgets
│   ├── app/                       # ControllerStarter.exe (tray daemon, dashboard/settings UI, --once CLI)
│   └── setup/                     # ControllerStarterSetup.exe (single-file installer & uninstaller)
├── docs/                          # Real UI screenshots & code signing policy
├── .github/workflows/build.yml    # Reproducible CI test, lint & release build
├── README.md                      # This file
├── README.tr.md                   # Turkish version
└── LICENSE                        # MIT
```

---

## Configuration

Most everyday options are right inside the Dashboard window. `config.json` (stored next to `ControllerStarter.exe`) holds the full set and stays 100% compatible with v1 configs:

| Key | Default | Meaning |
|---|---|---|
| `language` | `"auto"` | UI language: `auto`, `tr`, or `en`. `auto` follows your Windows UI language. |
| `steamExePath` | `""` | Empty means auto-detect from the Windows registry. |
| `steamLaunchArgs` | `["-bigpicture"]` | Arguments passed to Steam. `[]` opens a normal Steam window. |
| `pollIntervalSeconds` | `2` | How often controller state is polled. |
| `connectDebounceSeconds` | `2` | How long the controller must stay connected before Steam launches. |
| `disconnectGraceSeconds` | `20` | **Important.** How long to wait after a dropout before closing anything. |
| `launchIfControllerAlreadyConnectedAtStartup` | `false` | Launch Steam if a controller is already on when Windows starts? |
| `closeGamesOnDisconnect` | `true` | Close running Steam games on disconnect? |
| `closeSteamOnDisconnect` | `true` | Shut down Steam on disconnect? |
| `closeSteamOnlyIfLaunchedByThisTool` | `false` | When `true`, a Steam session you started manually is left alone. |
| `gracefulCloseTimeoutSeconds` | `15` | Grace given to a game after `WM_CLOSE` before force-termination. |
| `steamShutdownTimeoutSeconds` | `30` | Grace given to Steam after `-shutdown` before force-termination. |
| `showNotifications` | `true` | Show Windows notification area alerts. |
| `extraGameProcessNames` | `[]` | Extra executables to close on disconnect, e.g. `["RiotClientServices.exe"]`. |
| `ignoreProcessNames` | Steam helpers | Processes that must never be touched. |
| `logEnabled` | `true` | Write events to `logs\controller-starter.log`. |
| `logMaxSizeKB` | `1024` | Rotate the log to `.1` once it exceeds this size. |

### Tip: Xbox 15-minute idle sleep

**Xbox wireless controllers power off automatically after 15 minutes of inactivity.** If you step away mid-game, bump the wait timer using the quick preset chips (`60s` or `90s`) in the app, or set it directly in `config.json`:

```json
"disconnectGraceSeconds": 90
```

---

## Troubleshooting

**Steam opens when I plug the controller in just to charge it.**  
A USB-connected Xbox pad reports itself as active in XInput; Windows exposes no distinction between charging and playing. `launchIfControllerAlreadyConnectedAtStartup` defaults to `false` so boot plug-ins won't trigger Steam, and raising `connectDebounceSeconds` filters out brief plug-ins.

**My controller slept mid-game and the game closed.**  
Raise `disconnectGraceSeconds` in the Dashboard (try `60s` or `90s`).

**Steam does not launch.**  
Open the Dashboard and check the *Steam* status row. If it says *Not found*, pick `steam.exe` with the **Browse...** button.

**The controller is not detected.**  
Verify Windows lists the pad in `joy.cpl`, or run `ControllerStarter.exe --once` in a terminal to see the active XInput DLL and detected slots.

**I cannot find the tray icon.**  
Click the **˄** arrow next to the clock and drag the green/slate gamepad icon onto the taskbar to pin it.

**Steam hangs on "Steam is shutting down".**  
Expected if downloads or cloud saves are finishing; it is force-closed after `steamShutdownTimeoutSeconds` (default `30s`). Increase that value in `config.json` if you often have slow cloud syncs.

---

## Safety & privacy

Because Controller Starter closes running applications, its scope is intentionally strict:

- Only processes whose executable path sits under a Steam library's `steamapps\common\` folder are closed (plus any names you explicitly add to `extraGameProcessNames`).
- Closing always starts politely (`WM_CLOSE` for games, `steam.exe -shutdown` for Steam); force-termination only triggers after the configured timeout.
- **No administrator rights** (`asInvoker`), no drivers, no Windows services.
- **No network access of any kind** — zero telemetry, zero update pings, zero analytics. Everything stays strictly local on your machine.

Unsaved progress can still be lost in games without autosave; tune `disconnectGraceSeconds` to fit how you play.

---

## About the binaries

Both `ControllerStarter.exe` and `ControllerStarterSetup.exe` are native Rust executables. The current release files were uploaded manually by the maintainer; automated builds on [GitHub Actions](.github/workflows/build.yml) are planned. Details on provenance, build verification, and SignPath code-signing enrollment live in the [code signing policy](docs/code-signing-policy.md).

> **Windows 11 Smart App Control:** Until code signing via SignPath is active, published release binaries are unsigned and Windows 11 with Smart App Control set to *On (enforcing)* may block downloaded `.exe` files. You can build cleanly from source with `cargo build --release` (see [Build from source](#option-3--build-from-source)). Do **not** disable Smart App Control lightly — Windows cannot re-enable it without a reinstall.

---

## Uninstalling

- **Installed via `ControllerStarterSetup.exe`:** Open **Settings → Apps → Installed apps**, find **Controller Starter**, and click **Uninstall** (or run `Uninstall.exe /uninstall` inside the install folder).
- **Portable `ControllerStarter.exe`:** Switch off *Start with Windows* in the Dashboard, pick **Exit** from the tray menu, and delete the folder.

---

## License

[MIT](LICENSE) — Samet Ege
