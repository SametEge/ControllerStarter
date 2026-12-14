# Code signing policy

This document describes who is responsible for the binaries published by this
project, how those binaries are produced, and what they do on a user's machine.
It exists because signed software should come with a statement of who stands
behind it.

## Project

| | |
|---|---|
| Project | Controller Starter |
| Repository | <https://github.com/SametEge/ControllerStarter> |
| License | [MIT](../LICENSE) — OSI-approved, no dual licensing |
| Downloads | <https://github.com/SametEge/ControllerStarter/releases> |

## Team and roles

Controller Starter is maintained by one person.

| Name | GitHub | Role |
|---|---|---|
| Samet Ege | [@SametEge](https://github.com/SametEge) | Author, reviewer and approver |

The same person owns the source repository, develops the software and approves
every signing request. Two-factor authentication is enabled on the GitHub
account that owns the repository.

If the project gains additional maintainers, this table is updated before they
are given any role in the signing process.

## How binaries are produced

Every published binary is built by
[the Build workflow](../.github/workflows/build.yml) on a clean GitHub-hosted
Windows runner (`windows-latest`), from the commit the release tag points at.
Nothing is built or uploaded from a developer machine.

The entire application and installer are written in pure Rust and built with
the official stable Rust toolchain from the pinned `Cargo.lock` dependency graph
(all dependencies use MIT/Apache-2.0 compatible licenses):

1. `cargo build --release --locked -p controller-starter-app` compiles
   `ControllerStarter.exe` with the procedurally generated vector gamepad icon
   and standard `asInvoker` manifest embedded.
2. `cargo build --release --locked -p controller-starter-setup` deflate-compresses
   and embeds `ControllerStarter.exe` (honoring `CONTROLLER_STARTER_APP_EXE` so
   CI can embed the Stage-1 signed application binary) together with `LICENSE`
   into `ControllerStarterSetup.exe`.

The workflow runs formatting checks, unit tests, and Clippy (`-D warnings`),
then verifies product metadata, embedded payload integrity, and `--once` CLI
execution before publishing artifacts.

Two executables are produced, and both are self-developed:

| Binary | Source | Purpose |
|---|---|---|
| `ControllerStarterSetup.exe` | `crates/setup` | Self-contained per-user installer and uninstaller containing `ControllerStarter.exe` and `LICENSE` |
| `ControllerStarter.exe` | `crates/app` (+ `crates/core`, `crates/ui`) | Native tray daemon, on-demand dashboard/settings window, and `--once` CLI diagnostics |

No upstream or third-party binaries are signed by this project.

## What the software does

Controller Starter watches for an XInput gamepad. When one connects it launches
Steam; when one disconnects it closes the running Steam game and then Steam.

Because it closes programs, its scope is deliberately narrow:

- Only processes whose executable path is inside a Steam library's
  `steamapps\common\` folder are closed. Library paths are read from Steam's own
  `libraryfolders.vdf`.
- The only exception is `extraGameProcessNames`, a list that is empty by default
  and populated by the user in `config.json`.
- Closing is always attempted politely first by posting `WM_CLOSE` to the game's
  top-level windows so it can save. A process is force-terminated only after a
  configurable timeout.
- Steam is closed with `steam.exe -shutdown`, Valve's own clean-exit path.

The application requests no administrator rights (`asInvoker`), changes no
system policies, and installs no drivers or Windows services.

## Privacy

Controller Starter collects nothing and sends nothing.

- **No network access.** The application makes no outbound connections of any
  kind. There is no telemetry, no update check, and no analytics. Internal
  communication between the tray daemon and settings window uses a local-only
  Windows Named Pipe (`PIPE_REJECT_REMOTE_CLIENTS`).
- **No personal data.** Nothing about the user, their machine or their games is
  collected, stored off-machine or transmitted.
- **Local log only.** A plain-text log is written to `logs\controller-starter.log`
  inside the installation folder, recording controller connects and disconnects
  and which processes were closed. It never leaves the machine, is rotated at a
  configurable size, and can be switched off with `logEnabled` in `config.json`.
- **Settings stay local.** `config.json` sits next to the executable and is read
  and written only by it.

## Uninstallation

The installer registers a standard per-user entry under **Settings → Apps →
Installed apps**, so the application is removed the same way as any other
program. Uninstalling stops the running instance, removes the Startup-folder
entry (and any legacy v1 Scheduled Task), deletes the Start Menu and desktop
shortcuts, and deletes the installation folder.

## Code signing

Free code signing is provided by the [SignPath Foundation](https://signpath.org/),
with a certificate and signing infrastructure from [SignPath.io](https://signpath.io/).

Signing happens in two stages inside the build workflow: `ControllerStarter.exe`
is signed first and embedded into `ControllerStarterSetup.exe`, and then
`ControllerStarterSetup.exe` is signed before publishing. SignPath verifies that
submitted artifacts were produced by this repository's own workflow from its
public source, and each release is approved manually by the maintainer listed
above.
