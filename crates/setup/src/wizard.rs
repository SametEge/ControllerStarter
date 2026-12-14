//! Modern obsidian-and-emerald `eframe`/`egui` Setup & Uninstall wizard UI.

use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::Duration;

use controller_starter_core::i18n::{
    LanguageSetting, ResolvedLanguage, detect_windows_language, resolve_language, strings_for,
};
use controller_starter_core::icons::IconTheme;
use controller_starter_core::paths::default_install_dir;
use controller_starter_ui::artwork::{
    load_ambient_glow_texture, load_gamepad_texture, paint_ambient_glow,
};
use controller_starter_ui::capture::ScreenshotHelper;
use controller_starter_ui::theme::{
    Palette, apply_dwm_from_cc, configure_theme, mono, regular, semibold,
};
use controller_starter_ui::widgets::{
    card_divider, card_frame, emerald_progress_bar, primary_emerald_button, secondary_ghost_button,
    show_gl_fallback_error, toggle_switch_row, window_chrome_bar,
};
use egui::{
    Align, CornerRadius, Frame, Layout, Margin, RichText, Stroke, TextEdit, TextureHandle, Vec2,
    ViewportBuilder, ViewportCommand,
};

use crate::install::{InstallOptions, InstallStep, perform_install, perform_uninstall};

/// Options configuring the setup/uninstall window.
pub struct WizardOptions {
    pub uninstall: bool,
    pub lang_override: Option<String>,
    pub screenshot_out: Option<PathBuf>,
}

/// Launches the native `eframe` Setup or Uninstall wizard.
pub fn run_wizard(opts: WizardOptions) {
    let initial_lang = opts
        .lang_override
        .as_deref()
        .map(resolve_language)
        .unwrap_or_else(detect_windows_language);
    let strings = strings_for(initial_lang);

    let icon_rgba = controller_starter_core::icons::render_gamepad_rgba(64, IconTheme::Active);
    let icon_data = egui::IconData {
        rgba: icon_rgba,
        width: 64,
        height: 64,
    };

    let height = if opts.uninstall { 290.0 } else { 470.0 };
    let viewport = ViewportBuilder::default()
        .with_inner_size([496.0, height])
        .with_min_inner_size([496.0, height])
        .with_max_inner_size([496.0, height])
        .with_resizable(false)
        .with_decorations(false)
        .with_icon(Arc::new(icon_data));

    let native_opts = eframe::NativeOptions {
        viewport,
        centered: true,
        ..Default::default()
    };

    let title = if opts.uninstall {
        strings.uninstall_title
    } else {
        strings.setup_title
    };

    let result = eframe::run_native(
        title,
        native_opts,
        Box::new(move |cc| {
            configure_theme(&cc.egui_ctx);
            apply_dwm_from_cc(cc);
            Ok(Box::new(SetupWizardApp::new(cc, opts)))
        }),
    );

    if let Err(err) = result {
        show_gl_fallback_error(
            strings.gl_error_title,
            &format!("{}\n\n({err})", strings.gl_error_body),
        );
    }
}

#[derive(Clone)]
enum WizardPhase {
    Ready,
    Installing { step: InstallStep },
    Finished,
    Failed(String),
}

struct SetupWizardApp {
    uninstall_mode: bool,
    lang_setting: LanguageSetting,
    install_dir: String,
    auto_start: bool,
    desktop_shortcut: bool,
    launch_after: bool,
    phase: Arc<Mutex<WizardPhase>>,
    tex_active: TextureHandle,
    tex_glow: TextureHandle,
    screenshot: Option<ScreenshotHelper>,
}

impl SetupWizardApp {
    fn new(cc: &eframe::CreationContext<'_>, opts: WizardOptions) -> Self {
        let tex_active = load_gamepad_texture(&cc.egui_ctx, "setup_pad", 64, IconTheme::Active);
        let tex_glow = load_ambient_glow_texture(&cc.egui_ctx);
        let lang_setting = opts
            .lang_override
            .as_deref()
            .map(LanguageSetting::from_code)
            .unwrap_or(LanguageSetting::Auto);

        // Use a clean generic username path only in automated public README screenshot mode.
        let install_dir = if opts.screenshot_out.is_some() {
            r"C:\Users\Player\AppData\Local\Programs\Controller Starter".to_owned()
        } else {
            default_install_dir().display().to_string()
        };

        Self {
            uninstall_mode: opts.uninstall,
            lang_setting,
            install_dir,
            auto_start: true,
            desktop_shortcut: true,
            launch_after: true,
            phase: Arc::new(Mutex::new(WizardPhase::Ready)),
            tex_active,
            tex_glow,
            screenshot: opts.screenshot_out.map(ScreenshotHelper::new),
        }
    }

    fn resolved_lang(&self) -> ResolvedLanguage {
        match self.lang_setting {
            LanguageSetting::Auto => detect_windows_language(),
            LanguageSetting::Tr => ResolvedLanguage::Tr,
            LanguageSetting::En => ResolvedLanguage::En,
        }
    }

    fn start_install(&self, ctx: egui::Context) {
        let dir = self.install_dir.trim();
        if dir.is_empty() {
            return;
        }
        let opts = InstallOptions {
            install_dir: PathBuf::from(dir),
            auto_start: self.auto_start,
            desktop_shortcut: self.desktop_shortcut,
            launch_after: self.launch_after,
        };

        let phase = Arc::clone(&self.phase);
        if let Ok(mut g) = phase.lock() {
            *g = WizardPhase::Installing {
                step: InstallStep::StopExisting,
            };
        }

        thread::spawn(move || {
            let phase_cb = Arc::clone(&phase);
            let ctx_cb = ctx.clone();
            let res = perform_install(&opts, move |step| {
                if let Ok(mut g) = phase_cb.lock() {
                    *g = WizardPhase::Installing { step };
                }
                ctx_cb.request_repaint();
            });

            if let Ok(mut g) = phase.lock() {
                *g = match res {
                    Ok(()) => WizardPhase::Finished,
                    Err(msg) => WizardPhase::Failed(msg),
                };
            }
            ctx.request_repaint();
        });
    }

    fn start_uninstall(&self, ctx: egui::Context) {
        let phase = Arc::clone(&self.phase);
        thread::spawn(move || {
            let res = perform_uninstall();
            if let Ok(mut g) = phase.lock() {
                *g = match res {
                    Ok(()) => WizardPhase::Finished,
                    Err(msg) => WizardPhase::Failed(msg),
                };
            }
            ctx.request_repaint();
        });
    }
}

impl eframe::App for SetupWizardApp {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        let strings = strings_for(self.resolved_lang());
        let current_phase = self
            .phase
            .lock()
            .map(|g| g.clone())
            .unwrap_or(WizardPhase::Ready);

        let accent = match current_phase {
            WizardPhase::Failed(_) => Palette::CORAL,
            _ if self.uninstall_mode => Palette::AMBER,
            _ => Palette::EMERALD,
        };

        let panel_frame = Frame::new()
            .fill(Palette::BG_BASE)
            .inner_margin(Margin::same(0));

        egui::CentralPanel::default()
            .frame(panel_frame)
            .show(ui, |ui| {
                paint_ambient_glow(ui.painter(), ui.max_rect(), &self.tex_glow, accent);

                let title = if self.uninstall_mode {
                    strings.uninstall_title
                } else {
                    strings.app_name
                };
                let chrome = window_chrome_bar(
                    ui,
                    title,
                    "v2.0",
                    &self.tex_active,
                    accent,
                    Some((self.lang_setting, strings)),
                );
                if let Some(lang) = chrome.language_changed {
                    self.lang_setting = lang;
                }
                if chrome.close_clicked {
                    ui.send_viewport_cmd(ViewportCommand::Close);
                }

                // Pinned bottom footer bar so action buttons never clip at any DPI.
                let footer_frame = Frame::new()
                    .fill(Palette::alpha(Palette::BG_CARD, 220))
                    .stroke(Stroke::new(1.0, Palette::BORDER))
                    .inner_margin(Margin::symmetric(18, 10));

                egui::Panel::bottom("setup_footer")
                    .frame(footer_frame)
                    .show_separator_line(false)
                    .show(ui, |ui| {
                        self.render_footer(ui, strings, &current_phase);
                    });

                Frame::new()
                    .inner_margin(Margin::symmetric(18, 4))
                    .show(ui, |ui| {
                        if self.uninstall_mode {
                            self.render_uninstall(ui, strings, &current_phase);
                        } else {
                            self.render_install(ui, strings, &current_phase);
                        }
                    });
            });

        if matches!(current_phase, WizardPhase::Installing { .. }) {
            ui.ctx().request_repaint_after(Duration::from_millis(50));
        }

        if let Some(ref mut helper) = self.screenshot {
            helper.tick(ui.ctx());
        }
    }
}

impl SetupWizardApp {
    fn render_footer(
        &mut self,
        ui: &mut egui::Ui,
        strings: &controller_starter_core::i18n::Strings,
        phase: &WizardPhase,
    ) {
        let busy = matches!(phase, WizardPhase::Installing { .. });
        ui.horizontal(|ui| {
            ui.label(
                RichText::new(strings.setup_license_footer)
                    .font(regular(11.0))
                    .color(Palette::TEXT_MUTED),
            );

            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if matches!(phase, WizardPhase::Finished) {
                    if primary_emerald_button(ui, strings.setup_btn_done, true, 112.0).clicked() {
                        ui.send_viewport_cmd(ViewportCommand::Close);
                    }
                } else if self.uninstall_mode {
                    if primary_emerald_button(ui, strings.uninstall_btn_confirm, !busy, 108.0)
                        .clicked()
                    {
                        self.start_uninstall(ui.ctx().clone());
                    }
                    ui.add_space(6.0);
                    if secondary_ghost_button(ui, strings.btn_cancel, !busy, 82.0).clicked() {
                        ui.send_viewport_cmd(ViewportCommand::Close);
                    }
                } else {
                    if primary_emerald_button(ui, strings.setup_btn_install, !busy, 112.0).clicked()
                    {
                        self.start_install(ui.ctx().clone());
                    }
                    ui.add_space(6.0);
                    if secondary_ghost_button(ui, strings.btn_cancel, !busy, 82.0).clicked() {
                        ui.send_viewport_cmd(ViewportCommand::Close);
                    }
                }
            });
        });
    }

    fn render_install(
        &mut self,
        ui: &mut egui::Ui,
        strings: &controller_starter_core::i18n::Strings,
        phase: &WizardPhase,
    ) {
        ui.label(
            RichText::new(strings.tagline_setup)
                .font(regular(12.2))
                .color(Palette::TEXT_SECONDARY),
        );
        ui.add_space(10.0);

        match phase {
            WizardPhase::Finished => {
                let done_frame = Frame::new()
                    .fill(Palette::BG_CARD)
                    .stroke(Stroke::new(1.0, Palette::alpha(Palette::EMERALD, 110)))
                    .corner_radius(CornerRadius::same(14))
                    .inner_margin(Margin::symmetric(18, 18));

                done_frame.show(ui, |ui| {
                    ui.horizontal(|ui| {
                        let (badge_rect, _) =
                            ui.allocate_exact_size(Vec2::splat(30.0), egui::Sense::hover());
                        ui.painter().circle_filled(
                            badge_rect.center(),
                            15.0,
                            Palette::alpha(Palette::EMERALD, 36),
                        );
                        ui.painter().text(
                            badge_rect.center(),
                            egui::Align2::CENTER_CENTER,
                            "✓",
                            semibold(16.0),
                            Palette::EMERALD_BRIGHT,
                        );
                        ui.add_space(6.0);
                        ui.label(
                            RichText::new(strings.setup_done_heading)
                                .font(semibold(16.0))
                                .color(Palette::TEXT_PRIMARY),
                        );
                    });

                    ui.add_space(12.0);
                    ui.label(
                        RichText::new(strings.setup_done_body)
                            .font(regular(12.5))
                            .color(Palette::TEXT_SECONDARY),
                    );
                });
            }

            _ => {
                let busy = matches!(phase, WizardPhase::Installing { .. });

                // Single calm unified matte-graphite configuration surface.
                card_frame().show(ui, |ui| {
                    ui.label(
                        RichText::new(strings.setup_location_header)
                            .font(semibold(12.0))
                            .color(Palette::SECTION_LABEL),
                    );
                    ui.add_space(6.0);
                    ui.horizontal(|ui| {
                        let browse_w = 88.0;
                        let edit_w = (ui.available_width() - browse_w - 8.0).max(160.0);
                        ui.add_enabled(
                            !busy,
                            TextEdit::singleline(&mut self.install_dir)
                                .font(mono(11.0))
                                .desired_width(edit_w)
                                .margin(Margin::symmetric(10, 7)),
                        );
                        if secondary_ghost_button(ui, strings.btn_browse, !busy, browse_w).clicked()
                            && let Some(folder) = rfd::FileDialog::new().pick_folder()
                        {
                            self.install_dir =
                                folder.join("Controller Starter").display().to_string();
                        }
                    });

                    ui.add_space(6.0);
                    card_divider(ui);
                    ui.add_space(4.0);

                    ui.label(
                        RichText::new(strings.setup_options_header)
                            .font(semibold(12.0))
                            .color(Palette::SECTION_LABEL),
                    );
                    ui.add_space(4.0);

                    ui.add_enabled_ui(!busy, |ui| {
                        toggle_switch_row(
                            ui,
                            "setup_autostart",
                            strings.setup_opt_autostart,
                            Some(strings.opt_autostart_hint),
                            &mut self.auto_start,
                        );
                        card_divider(ui);
                        toggle_switch_row(
                            ui,
                            "setup_desktop",
                            strings.setup_opt_desktop,
                            None,
                            &mut self.desktop_shortcut,
                        );
                        card_divider(ui);
                        toggle_switch_row(
                            ui,
                            "setup_launch",
                            strings.setup_opt_launch,
                            None,
                            &mut self.launch_after,
                        );
                    });
                });

                ui.add_space(10.0);

                if let WizardPhase::Installing { step } = phase {
                    emerald_progress_bar(ui, step.progress_01());
                    ui.add_space(5.0);
                    let step_text = match step {
                        InstallStep::StopExisting => strings.setup_step_stop,
                        InstallStep::ExtractFiles => strings.setup_step_extract,
                        InstallStep::CreateShortcuts => strings.setup_step_shortcuts,
                        InstallStep::RegisterUninstall => strings.setup_step_register,
                        InstallStep::ConfigureAutostart => strings.setup_step_autostart,
                        InstallStep::Done => strings.setup_step_done,
                    };
                    ui.label(
                        RichText::new(step_text)
                            .font(regular(11.5))
                            .color(Palette::EMERALD_BRIGHT),
                    );
                } else if let WizardPhase::Failed(err) = phase {
                    ui.label(
                        RichText::new(format!("{}: {err}", strings.setup_failed_title))
                            .font(regular(11.5))
                            .color(Palette::CORAL),
                    );
                }
            }
        }
    }

    fn render_uninstall(
        &mut self,
        ui: &mut egui::Ui,
        strings: &controller_starter_core::i18n::Strings,
        phase: &WizardPhase,
    ) {
        ui.add_space(6.0);
        match phase {
            WizardPhase::Finished => {
                card_frame().show(ui, |ui| {
                    ui.label(
                        RichText::new(strings.uninstall_done_heading)
                            .font(semibold(15.0))
                            .color(Palette::EMERALD_BRIGHT),
                    );
                    ui.add_space(8.0);
                    ui.label(
                        RichText::new(strings.uninstall_done_body)
                            .font(regular(12.5))
                            .color(Palette::TEXT_SECONDARY),
                    );
                });
            }
            _ => {
                card_frame().show(ui, |ui| {
                    ui.label(
                        RichText::new(strings.uninstall_confirm_body)
                            .font(regular(12.5))
                            .color(Palette::TEXT_PRIMARY),
                    );
                });

                if let WizardPhase::Failed(err) = phase {
                    ui.add_space(8.0);
                    ui.label(RichText::new(err).font(regular(11.5)).color(Palette::CORAL));
                }
            }
        }
    }
}
