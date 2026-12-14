//! On-demand obsidian-and-emerald `eframe`/`egui` Dashboard & Settings window.
//!
//! Runs in its own short-lived UI process (`ControllerStarter.exe --window`)
//! talking to the lightweight tray daemon over local Named Pipe IPC, so closing
//! this window releases 100% of GPU/OpenGL memory immediately.

use std::path::PathBuf;
use std::process::Command;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{Duration, Instant};

use controller_starter_core::autostart::{
    disable_autostart, enable_autostart, is_autostart_enabled,
};
use controller_starter_core::config::{Config, load_config, save_config};
use controller_starter_core::i18n::{LanguageSetting, format_secs, resolve_language, strings_for};
use controller_starter_core::icons::IconTheme;
use controller_starter_core::ipc::{IpcRequest, IpcResponse, LiveSnapshot, send_request};
use controller_starter_core::paths::AppPaths;
use controller_starter_core::process::{GameProcess, is_steam_running, list_game_processes};
use controller_starter_core::steam::{launch_steam, open_shell_uri, resolve_steam_exe};
use controller_starter_core::watcher::Phase;
use controller_starter_core::xinput::{PadBattery, PadSlot, XInputReader};
use controller_starter_ui::artwork::{
    load_ambient_glow_texture, load_gamepad_texture, paint_ambient_glow, paint_status_dot,
};
use controller_starter_ui::capture::ScreenshotHelper;
use controller_starter_ui::theme::{
    Palette, apply_dwm_from_cc, configure_theme, mono, regular, semibold,
};
use controller_starter_ui::widgets::{
    card_divider, card_frame, grace_stepper_row, hero_card_frame, mini_action_chip, pad_slot_tile,
    primary_emerald_button, secondary_ghost_button, section_label, show_gl_fallback_error,
    toggle_switch_row, window_chrome_bar,
};
use egui::{
    Align, CornerRadius, Frame, Layout, Margin, RichText, ScrollArea, Stroke, TextEdit,
    TextureHandle, Vec2, ViewportBuilder, ViewportCommand,
};

/// Options configuring how the Dashboard/Settings window starts.
pub struct WindowOptions {
    /// Resolved application paths.
    pub paths: AppPaths,
    /// First-run setup mode (`Save & Start`, enables autostart by default).
    pub is_setup: bool,
    /// Optional language override (used by `--screenshot`).
    pub lang_override: Option<String>,
    /// Optional screenshot capture output path.
    pub screenshot_out: Option<PathBuf>,
    /// Optional deterministic showcase state (`active`, `waiting`, `suspended`) for screenshots.
    pub mock_state: Option<String>,
}

struct SharedLive {
    snapshot: LiveSnapshot,
    daemon_online: bool,
}

/// Launches the native `eframe` (`glow`) window and blocks until it closes.
pub fn run_window(opts: WindowOptions) {
    let (mut config, _) = load_config(&opts.paths.config_path);
    if let Some(ref lang) = opts.lang_override {
        config.language = lang.clone();
    }

    let resolved_lang = resolve_language(&config.language);
    let strings = strings_for(resolved_lang);

    let icon_rgba = controller_starter_core::icons::render_gamepad_rgba(64, IconTheme::Active);
    let icon_data = egui::IconData {
        rgba: icon_rgba,
        width: 64,
        height: 64,
    };

    let viewport = ViewportBuilder::default()
        .with_inner_size([512.0, 774.0])
        .with_min_inner_size([512.0, 774.0])
        .with_max_inner_size([512.0, 774.0])
        .with_resizable(false)
        .with_decorations(false)
        .with_icon(Arc::new(icon_data));

    let native_opts = eframe::NativeOptions {
        viewport,
        centered: true,
        ..Default::default()
    };

    let title = if opts.is_setup {
        strings.window_title_setup
    } else {
        strings.window_title_settings
    };

    let result = eframe::run_native(
        title,
        native_opts,
        Box::new(move |cc| {
            configure_theme(&cc.egui_ctx);
            apply_dwm_from_cc(cc);
            Ok(Box::new(DashboardApp::new(cc, opts, config)))
        }),
    );

    if let Err(err) = result {
        show_gl_fallback_error(
            strings.gl_error_title,
            &format!("{}\n\n({err})", strings.gl_error_body),
        );
    }
}

struct DashboardApp {
    paths: AppPaths,
    is_setup: bool,
    config: Config,
    autostart_checked: bool,
    big_picture_checked: bool,
    detected_steam_hint: Option<String>,
    live: Arc<Mutex<SharedLive>>,
    stop_poller: Arc<AtomicBool>,
    tex_active: TextureHandle,
    tex_suspended: TextureHandle,
    tex_glow: TextureHandle,
    saved_toast_until: Option<Instant>,
    error_banner: Option<String>,
    screenshot: Option<ScreenshotHelper>,
    start_instant: Instant,
}

impl DashboardApp {
    fn new(cc: &eframe::CreationContext<'_>, opts: WindowOptions, config: Config) -> Self {
        let tex_active = load_gamepad_texture(&cc.egui_ctx, "pad_active", 64, IconTheme::Active);
        let tex_suspended =
            load_gamepad_texture(&cc.egui_ctx, "pad_suspended", 64, IconTheme::Suspended);
        let tex_glow = load_ambient_glow_texture(&cc.egui_ctx);

        let autostart_checked = if opts.is_setup || opts.mock_state.is_some() {
            true
        } else {
            is_autostart_enabled()
        };
        let big_picture_checked = config.is_big_picture_enabled();
        let detected_steam_hint =
            resolve_steam_exe(&config.steam_exe_path).map(|p| p.display().to_string());

        let (initial_snapshot, daemon_online) = if let Some(ref mock) = opts.mock_state {
            (build_mock_snapshot(mock), true)
        } else if let Some(IpcResponse::Snapshot { data }) = send_request(&IpcRequest::GetSnapshot)
        {
            (*data, true)
        } else {
            (poll_local_snapshot(&opts.paths, &config), false)
        };

        let live = Arc::new(Mutex::new(SharedLive {
            snapshot: initial_snapshot,
            daemon_online,
        }));
        let stop_poller = Arc::new(AtomicBool::new(false));

        // Background poller keeps live status fresh every second without blocking UI rendering.
        if opts.mock_state.is_none() {
            let live_bg = Arc::clone(&live);
            let stop_bg = Arc::clone(&stop_poller);
            let paths_bg = opts.paths.clone();
            let cfg_bg = config.clone();
            let ctx_bg = cc.egui_ctx.clone();

            thread::spawn(move || {
                let xinput = XInputReader::new();
                while !stop_bg.load(Ordering::Acquire) {
                    for _ in 0..5 {
                        if stop_bg.load(Ordering::Acquire) {
                            return;
                        }
                        thread::sleep(Duration::from_millis(200));
                    }

                    let (snap, online) = match send_request(&IpcRequest::GetSnapshot) {
                        Some(IpcResponse::Snapshot { data }) => (*data, true),
                        _ => (poll_local_snapshot_with(&paths_bg, &cfg_bg, &xinput), false),
                    };

                    if let Ok(mut guard) = live_bg.lock() {
                        guard.snapshot = snap;
                        guard.daemon_online = online;
                    }
                    ctx_bg.request_repaint();
                }
            });
        }

        let screenshot = opts.screenshot_out.map(ScreenshotHelper::new);

        Self {
            paths: opts.paths,
            is_setup: opts.is_setup,
            config,
            autostart_checked,
            big_picture_checked,
            detected_steam_hint,
            live,
            stop_poller,
            tex_active,
            tex_suspended,
            tex_glow,
            saved_toast_until: None,
            error_banner: None,
            screenshot,
            start_instant: Instant::now(),
        }
    }

    fn save_changes(&mut self, start_daemon_if_needed: bool) {
        self.config.set_big_picture(self.big_picture_checked);
        self.config.steam_exe_path = self.config.steam_exe_path.trim().to_owned();

        if let Err(err) = save_config(&self.paths.config_path, &self.config) {
            self.error_banner = Some(err.to_string());
            return;
        }

        let auto_res = if self.autostart_checked {
            enable_autostart(&self.paths.exe_path, None)
        } else {
            disable_autostart(None)
        };
        if let Err(err) = auto_res {
            self.error_banner = Some(err.to_string());
            return;
        }

        self.error_banner = None;
        self.detected_steam_hint =
            resolve_steam_exe(&self.config.steam_exe_path).map(|p| p.display().to_string());

        let reloaded = send_request(&IpcRequest::ReloadConfig).is_some();
        if !reloaded && start_daemon_if_needed {
            let _ = Command::new(&self.paths.exe_path)
                .arg("--minimized")
                .arg("--config")
                .arg(&self.paths.config_path)
                .spawn();
        }

        self.saved_toast_until = Some(Instant::now() + Duration::from_secs(3));
    }
}

impl Drop for DashboardApp {
    fn drop(&mut self) {
        self.stop_poller.store(true, Ordering::Release);
    }
}

impl eframe::App for DashboardApp {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        let (snap, daemon_online) = match self.live.lock() {
            Ok(g) => (g.snapshot.clone(), g.daemon_online),
            Err(_) => (LiveSnapshot::default(), false),
        };

        let lang_setting = LanguageSetting::from_code(&self.config.language);
        let strings = strings_for(resolve_language(&self.config.language));

        let (state_accent, header_tex, status_label) = if snap.paused {
            (
                Palette::AMBER,
                self.tex_suspended.clone(),
                strings.phase_paused.to_owned(),
            )
        } else if let Some(secs) = snap.disconnect_countdown_secs {
            (
                Palette::AMBER,
                self.tex_suspended.clone(),
                format_secs(strings.phase_closing_fmt, secs),
            )
        } else {
            match snap.phase {
                Phase::Active => (
                    Palette::EMERALD,
                    self.tex_active.clone(),
                    strings.phase_active.to_owned(),
                ),
                Phase::Waiting => (
                    Palette::EMERALD,
                    self.tex_active.clone(),
                    strings.phase_waiting.to_owned(),
                ),
                Phase::Suspended => (
                    Palette::AMBER,
                    self.tex_suspended.clone(),
                    strings.phase_suspended.to_owned(),
                ),
            }
        };

        let status_dot_color = if snap.paused || snap.disconnect_countdown_secs.is_some() {
            Palette::AMBER
        } else {
            match snap.phase {
                Phase::Active => Palette::EMERALD,
                Phase::Waiting => Palette::SLATE,
                Phase::Suspended => Palette::AMBER,
            }
        };

        let pulse = ((self.start_instant.elapsed().as_secs_f32() * 2.2).sin() * 0.5 + 0.5)
            * if snap.phase == Phase::Active && !snap.paused {
                1.0
            } else {
                0.25
            };

        let panel_frame = Frame::new()
            .fill(Palette::BG_BASE)
            .inner_margin(Margin::same(0));

        egui::CentralPanel::default()
            .frame(panel_frame)
            .show(ui, |ui| {
                let full_rect = ui.max_rect();
                paint_ambient_glow(ui.painter(), full_rect, &self.tex_glow, state_accent);

                // 1. Custom Frameless Chrome Bar
                let chrome = window_chrome_bar(
                    ui,
                    strings.app_name,
                    "v2.0",
                    &header_tex,
                    state_accent,
                    Some((lang_setting, strings)),
                );
                if let Some(new_lang) = chrome.language_changed {
                    self.config.language = new_lang.as_code().to_owned();
                }
                if chrome.close_clicked {
                    ui.send_viewport_cmd(ViewportCommand::Close);
                }

                // 2. Pinned Bottom Footer Bar (never clipped!)
                let footer_frame = Frame::new()
                    .fill(Palette::alpha(Palette::BG_CARD, 220))
                    .stroke(Stroke::new(1.0, Palette::BORDER))
                    .inner_margin(Margin::symmetric(16, 10));

                egui::Panel::bottom("app_footer")
                    .frame(footer_frame)
                    .show_separator_line(false)
                    .show(ui, |ui| {
                        ui.horizontal(|ui| {
                            if let Some(ref err) = self.error_banner {
                                ui.label(
                                    RichText::new(truncate_middle(err, 36))
                                        .font(regular(11.0))
                                        .color(Palette::CORAL),
                                );
                            } else if let Some(until) = self.saved_toast_until
                                && Instant::now() < until
                            {
                                ui.label(
                                    RichText::new(format!("✓ {}", strings.status_saved))
                                        .font(semibold(11.5))
                                        .color(Palette::EMERALD_BRIGHT),
                                );
                            } else if !daemon_online && !self.is_setup {
                                ui.label(
                                    RichText::new(strings.status_daemon_offline)
                                        .font(regular(10.5))
                                        .color(Palette::TEXT_MUTED),
                                );
                            }

                            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                let primary_lbl = if self.is_setup {
                                    strings.btn_install_start
                                } else {
                                    strings.btn_save
                                };
                                if primary_emerald_button(ui, primary_lbl, true, 112.0).clicked() {
                                    self.save_changes(true);
                                    if self.is_setup && self.error_banner.is_none() {
                                        ui.send_viewport_cmd(ViewportCommand::Close);
                                    }
                                }

                                ui.add_space(6.0);
                                let close_lbl = if self.is_setup {
                                    strings.btn_cancel
                                } else {
                                    strings.btn_close
                                };
                                if secondary_ghost_button(ui, close_lbl, true, 82.0).clicked() {
                                    ui.send_viewport_cmd(ViewportCommand::Close);
                                }
                            });
                        });
                    });

                // 3. Main Content Container
                let content_margin = Frame::new().inner_margin(Margin::symmetric(16, 0));
                content_margin.show(ui, |ui| {
                    ui.spacing_mut().item_spacing.y = 5.0;
                    ui.label(
                        RichText::new(strings.tagline_short)
                            .font(regular(11.3))
                            .color(Palette::TEXT_SECONDARY),
                    );
                    ui.add_space(4.0);

                    // --- HERO LIVE STATUS CARD ---
                    let hero_accent = if snap.phase == Phase::Active && !snap.paused {
                        Palette::EMERALD
                    } else if snap.paused || snap.phase == Phase::Suspended {
                        Palette::AMBER
                    } else {
                        Palette::EMERALD_MUTED
                    };

                    hero_card_frame(hero_accent).show(ui, |ui| {
                        // Top status pill + quick actions row
                        ui.horizontal(|ui| {
                            let (dot_rect, _) =
                                ui.allocate_exact_size(Vec2::new(14.0, 22.0), egui::Sense::hover());
                            paint_status_dot(
                                ui.painter(),
                                dot_rect.center(),
                                status_dot_color,
                                pulse,
                            );

                            ui.label(RichText::new(&status_label).font(semibold(11.5)).color(
                                if snap.phase == Phase::Active && !snap.paused {
                                    Palette::EMERALD_BRIGHT
                                } else if snap.paused || snap.phase == Phase::Suspended {
                                    Palette::AMBER
                                } else {
                                    Palette::TEXT_PRIMARY
                                },
                            ));

                            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                if mini_action_chip(ui, strings.action_open_log, None).clicked() {
                                    let p = PathBuf::from(&snap.log_path);
                                    if !p.exists()
                                        && let Some(parent) = p.parent()
                                    {
                                        let _ = std::fs::create_dir_all(parent);
                                        let _ = std::fs::write(&p, "");
                                    }
                                    let _ = open_shell_uri(&snap.log_path);
                                }

                                let pause_lbl = if snap.paused {
                                    strings.action_resume
                                } else {
                                    strings.action_pause
                                };
                                let pause_accent = if snap.paused {
                                    Some(Palette::EMERALD)
                                } else {
                                    None
                                };
                                if mini_action_chip(ui, pause_lbl, pause_accent).clicked() {
                                    let _ = send_request(&IpcRequest::SetPaused {
                                        paused: !snap.paused,
                                    });
                                    if let Ok(mut g) = self.live.lock() {
                                        g.snapshot.paused = !snap.paused;
                                    }
                                }
                            });
                        });

                        ui.add_space(5.0);

                        // 4-slot XInput Controller Grid (`P1` `P2` `P3` `P4`)
                        let gap = 8.0;
                        let slot_w = (ui.available_width() - gap * 3.0) / 4.0;
                        ui.horizontal(|ui| {
                            ui.spacing_mut().item_spacing.x = gap;
                            for slot in &snap.pads {
                                pad_slot_tile(ui, slot_w, slot, strings);
                            }
                        });

                        ui.add_space(5.0);

                        // Steam & Active Game live strip
                        let strip_frame = Frame::new()
                            .fill(Palette::BG_WELL)
                            .stroke(Stroke::new(1.0, Palette::BORDER))
                            .corner_radius(CornerRadius::same(9))
                            .inner_margin(Margin::symmetric(10, 6));

                        strip_frame.show(ui, |ui| {
                            ui.horizontal(|ui| {
                                ui.vertical(|ui| {
                                    // Steam line
                                    ui.horizontal(|ui| {
                                        let (steam_col, steam_status) = if snap.steam_running {
                                            (Palette::EMERALD_BRIGHT, strings.steam_running)
                                        } else if snap.steam_exe.is_some() {
                                            (Palette::TEXT_SECONDARY, strings.steam_ready)
                                        } else {
                                            (Palette::CORAL, strings.steam_not_found)
                                        };
                                        ui.label(
                                            RichText::new(strings.status_steam)
                                                .font(semibold(11.0))
                                                .color(Palette::TEXT_MUTED),
                                        );
                                        ui.label(
                                            RichText::new(format!("● {steam_status}"))
                                                .font(semibold(11.5))
                                                .color(steam_col),
                                        );
                                    });

                                    // Active Game line
                                    ui.horizontal(|ui| {
                                        ui.label(
                                            RichText::new(strings.status_game)
                                                .font(semibold(11.0))
                                                .color(Palette::TEXT_MUTED),
                                        );
                                        if snap.detected_games.is_empty() {
                                            ui.label(
                                                RichText::new(strings.game_none)
                                                    .font(regular(11.5))
                                                    .color(Palette::TEXT_MUTED),
                                            );
                                        } else {
                                            let names: Vec<&str> = snap
                                                .detected_games
                                                .iter()
                                                .map(|g| g.display_name.as_str())
                                                .collect();
                                            ui.label(
                                                RichText::new(names.join(", "))
                                                    .font(semibold(11.5))
                                                    .color(Palette::EMERALD_BRIGHT),
                                            );
                                        }
                                    });
                                });

                                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                    if mini_action_chip(
                                        ui,
                                        strings.action_launch_steam,
                                        Some(Palette::EMERALD),
                                    )
                                    .clicked()
                                        && send_request(&IpcRequest::LaunchSteam).is_none()
                                    {
                                        let exe = resolve_steam_exe(&self.config.steam_exe_path);
                                        let logger = controller_starter_core::logging::Logger::new(
                                            self.paths.log_file.clone(),
                                            self.config.log_enabled,
                                            self.config.safe_log_max_size_kb(),
                                        );
                                        let _ = launch_steam(
                                            exe.as_deref(),
                                            &self.config.steam_launch_args,
                                            is_steam_running(),
                                            &logger,
                                        );
                                    }
                                });
                            });
                        });
                    });

                    ui.add_space(2.0);

                    // --- SETTINGS SCROLL REGION ---
                    ScrollArea::vertical()
                        .auto_shrink([false, false])
                        .show(ui, |ui| {
                            ui.spacing_mut().item_spacing.y = 4.0;
                            section_label(ui, strings.section_behavior);
                            card_frame().show(ui, |ui| {
                                toggle_switch_row(
                                    ui,
                                    "opt_autostart",
                                    strings.opt_autostart,
                                    Some(strings.opt_autostart_hint),
                                    &mut self.autostart_checked,
                                );
                                card_divider(ui);
                                toggle_switch_row(
                                    ui,
                                    "opt_big_picture",
                                    strings.opt_big_picture,
                                    Some(strings.opt_big_picture_hint),
                                    &mut self.big_picture_checked,
                                );
                                card_divider(ui);
                                toggle_switch_row(
                                    ui,
                                    "opt_close_games",
                                    strings.opt_close_games,
                                    None,
                                    &mut self.config.close_games_on_disconnect,
                                );
                                card_divider(ui);
                                toggle_switch_row(
                                    ui,
                                    "opt_close_steam",
                                    strings.opt_close_steam,
                                    None,
                                    &mut self.config.close_steam_on_disconnect,
                                );
                                card_divider(ui);
                                toggle_switch_row(
                                    ui,
                                    "opt_notifications",
                                    strings.opt_notifications,
                                    None,
                                    &mut self.config.show_notifications,
                                );
                            });

                            ui.add_space(2.0);
                            section_label(ui, strings.section_grace);
                            card_frame().show(ui, |ui| {
                                let mut grace = self.config.safe_disconnect_grace_secs();
                                if grace_stepper_row(
                                    ui,
                                    strings.grace_label,
                                    strings.grace_hint,
                                    strings.grace_unit_short,
                                    &mut grace,
                                ) {
                                    self.config.disconnect_grace_seconds = grace;
                                }
                            });

                            ui.add_space(2.0);
                            section_label(ui, strings.section_steam);
                            card_frame().show(ui, |ui| {
                                let hint_text = match &self.detected_steam_hint {
                                    Some(path) => format!(
                                        "{}{}",
                                        strings.steam_path_detected_prefix,
                                        truncate_middle(path, 38)
                                    ),
                                    None => strings.steam_path_placeholder.to_owned(),
                                };

                                ui.horizontal(|ui| {
                                    let browse_w = 88.0;
                                    let edit_w = (ui.available_width() - browse_w - 8.0).max(160.0);
                                    let edit =
                                        TextEdit::singleline(&mut self.config.steam_exe_path)
                                            .font(mono(11.5))
                                            .hint_text(hint_text)
                                            .desired_width(edit_w)
                                            .margin(Margin::symmetric(10, 7));
                                    ui.add(edit);

                                    if secondary_ghost_button(
                                        ui,
                                        strings.btn_browse,
                                        true,
                                        browse_w,
                                    )
                                    .clicked()
                                        && let Some(picked) = rfd::FileDialog::new()
                                            .add_filter("Steam", &["exe"])
                                            .pick_file()
                                    {
                                        self.config.steam_exe_path = picked.display().to_string();
                                    }
                                });
                            });
                        });
                });
            });

        // Subtle periodic repaint for breathing glow animation when active.
        if snap.phase == Phase::Active && !snap.paused {
            ui.ctx().request_repaint_after(Duration::from_millis(60));
        }

        if let Some(ref mut helper) = self.screenshot {
            helper.tick(ui.ctx());
        }
    }
}

fn poll_local_snapshot(paths: &AppPaths, config: &Config) -> LiveSnapshot {
    let xinput = XInputReader::new();
    poll_local_snapshot_with(paths, config, &xinput)
}

fn poll_local_snapshot_with(
    paths: &AppPaths,
    config: &Config,
    xinput: &XInputReader,
) -> LiveSnapshot {
    let xi = xinput.poll();
    let steam_exe = resolve_steam_exe(&config.steam_exe_path);
    let steam_running = is_steam_running();
    let detected_games = if steam_running {
        list_game_processes(config, steam_exe.as_deref())
    } else {
        Vec::new()
    };

    LiveSnapshot {
        phase: if steam_running && xi.any_connected() {
            Phase::Active
        } else {
            Phase::Waiting
        },
        paused: false,
        xinput_backend: xi.backend,
        pads: xi.slots,
        steam_exe: steam_exe.map(|p| p.display().to_string()),
        steam_running,
        detected_games,
        disconnect_countdown_secs: None,
        autostart_enabled: is_autostart_enabled(),
        log_path: paths.log_file.display().to_string(),
    }
}

fn build_mock_snapshot(mode: &str) -> LiveSnapshot {
    match mode.to_ascii_lowercase().as_str() {
        "active" => LiveSnapshot {
            phase: Phase::Active,
            paused: false,
            xinput_backend: "xinput1_4.dll".to_owned(),
            pads: [
                PadSlot {
                    index: 0,
                    connected: true,
                    battery: Some(PadBattery::Full),
                },
                PadSlot {
                    index: 1,
                    connected: true,
                    battery: Some(PadBattery::Wired),
                },
                PadSlot::disconnected(2),
                PadSlot::disconnected(3),
            ],
            steam_exe: Some(r"C:\Program Files (x86)\Steam\steam.exe".to_owned()),
            steam_running: true,
            detected_games: vec![GameProcess {
                pid: 4242,
                name: "eldenring.exe".to_owned(),
                display_name: "ELDEN RING".to_owned(),
                path: Some(r"D:\SteamLibrary\steamapps\common\ELDEN RING\Game\eldenring.exe".to_owned()),
            }],
            disconnect_countdown_secs: None,
            autostart_enabled: true,
            log_path: r"C:\Users\Player\AppData\Local\Programs\Controller Starter\logs\controller-starter.log".to_owned(),
        },
        "suspended" => LiveSnapshot {
            phase: Phase::Suspended,
            paused: false,
            xinput_backend: "xinput1_4.dll".to_owned(),
            pads: [
                PadSlot {
                    index: 0,
                    connected: true,
                    battery: Some(PadBattery::Medium),
                },
                PadSlot::disconnected(1),
                PadSlot::disconnected(2),
                PadSlot::disconnected(3),
            ],
            steam_exe: Some(r"C:\Program Files (x86)\Steam\steam.exe".to_owned()),
            steam_running: false,
            detected_games: Vec::new(),
            disconnect_countdown_secs: None,
            autostart_enabled: true,
            log_path: String::new(),
        },
        _ => LiveSnapshot {
            phase: Phase::Waiting,
            paused: false,
            xinput_backend: "xinput1_4.dll".to_owned(),
            pads: [
                PadSlot::disconnected(0),
                PadSlot::disconnected(1),
                PadSlot::disconnected(2),
                PadSlot::disconnected(3),
            ],
            steam_exe: Some(r"C:\Program Files (x86)\Steam\steam.exe".to_owned()),
            steam_running: false,
            detected_games: Vec::new(),
            disconnect_countdown_secs: None,
            autostart_enabled: true,
            log_path: String::new(),
        },
    }
}

fn truncate_middle(text: &str, max_chars: usize) -> String {
    let chars: Vec<char> = text.chars().collect();
    if chars.len() <= max_chars || max_chars < 6 {
        return text.to_owned();
    }
    let keep_left = (max_chars - 1) / 2;
    let keep_right = max_chars - 1 - keep_left;
    let left: String = chars[..keep_left].iter().collect();
    let right: String = chars[chars.len() - keep_right..].iter().collect();
    format!("{left}…{right}")
}
