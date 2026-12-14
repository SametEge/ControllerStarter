//! Core pure-Rust engine for Controller Starter.
//!
//! Contains XInput controller polling, Steam & `libraryfolders.vdf` discovery,
//! narrow safe game/Steam closing, deterministic watcher state machine,
//! Windows Startup autostart management, local Named Pipe IPC, rotating
//! logging, bilingual i18n, and shared procedural vector gamepad artwork.

pub mod autostart;
pub mod config;
pub mod i18n;
pub mod icons;
pub mod ipc;
pub mod logging;
pub mod paths;
pub mod process;
pub mod steam;
pub mod watcher;
pub mod xinput;
