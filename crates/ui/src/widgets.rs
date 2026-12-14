//! Refined Matte Graphite + Tactile Jade `egui` widgets shared by the Dashboard and Installer.

use controller_starter_core::i18n::{LanguageSetting, Strings};
use controller_starter_core::xinput::{PadBattery, PadSlot};
use egui::{
    Align, Align2, Color32, CornerRadius, Frame, Layout, Margin, Pos2, Rect, Response, RichText,
    Sense, Stroke, StrokeKind, TextureHandle, Ui, Vec2, ViewportCommand,
};

use crate::artwork::{paint_battery_glyph, paint_status_dot};
use crate::theme::{Palette, regular, semibold};

/// Outcome of interacting with the custom frameless titlebar.
pub struct ChromeResponse {
    /// New language selected via the compact `[Oto|TR|EN]` header switcher, if changed.
    pub language_changed: Option<LanguageSetting>,
    /// Whether the close button was clicked.
    pub close_clicked: bool,
}

/// Renders the clean matte-graphite frameless window header with gamepad mark,
/// title, subtle muted version label, neutral language segmented control, and
/// minimize/close buttons.
pub fn window_chrome_bar(
    ui: &mut Ui,
    title: &str,
    version_tag: &str,
    gamepad_tex: &TextureHandle,
    _accent: Color32,
    language_switcher: Option<(LanguageSetting, &Strings)>,
) -> ChromeResponse {
    let mut language_changed = None;
    let mut close_clicked = false;

    let bar_height = 50.0;
    let (bar_rect, bar_resp) = ui.allocate_exact_size(
        Vec2::new(ui.available_width(), bar_height),
        Sense::click_and_drag(),
    );

    if bar_resp.drag_started() {
        ui.send_viewport_cmd(ViewportCommand::StartDrag);
    }

    let close_size = Vec2::new(28.0, 26.0);
    let close_rect = Rect::from_min_size(
        Pos2::new(
            bar_rect.right() - 12.0 - close_size.x,
            bar_rect.center().y - close_size.y * 0.5,
        ),
        close_size,
    );
    let min_rect = Rect::from_min_size(
        Pos2::new(close_rect.left() - 4.0 - close_size.x, close_rect.top()),
        close_size,
    );

    // Crisp vector gamepad mark on a subtle neutral dark medallion.
    let icon_size = 24.0;
    let icon_rect = Rect::from_min_size(
        Pos2::new(
            bar_rect.left() + 18.0,
            bar_rect.center().y - icon_size * 0.5,
        ),
        Vec2::splat(icon_size),
    );
    ui.painter().image(
        gamepad_tex.id(),
        icon_rect,
        Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)),
        Color32::WHITE,
    );

    let title_pos = Pos2::new(icon_rect.right() + 10.0, bar_rect.center().y);
    let title_galley =
        ui.painter()
            .layout_no_wrap(title.to_owned(), semibold(14.5), Palette::TEXT_PRIMARY);
    let title_w = title_galley.size().x;
    ui.painter().galley(
        Pos2::new(title_pos.x, title_pos.y - title_galley.size().y * 0.5),
        title_galley,
        Palette::TEXT_PRIMARY,
    );

    // Quiet muted version tag — neutral graphite typography, no extra green pill.
    ui.painter().text(
        Pos2::new(title_pos.x + title_w + 8.0, bar_rect.center().y + 0.5),
        Align2::LEFT_CENTER,
        version_tag,
        regular(11.0),
        Palette::TEXT_MUTED,
    );

    // Compact neutral `[Oto|TR|EN]` segmented switcher left of minimize.
    if let Some((current_lang, strings)) = language_switcher {
        let switcher_w = 104.0;
        let switcher_h = 24.0;
        let switcher_rect = Rect::from_min_size(
            Pos2::new(
                min_rect.left() - 10.0 - switcher_w,
                bar_rect.center().y - switcher_h * 0.5,
            ),
            Vec2::new(switcher_w, switcher_h),
        );
        let options = [
            (LanguageSetting::Auto, strings.lang_auto_short),
            (LanguageSetting::Tr, strings.lang_tr_short),
            (LanguageSetting::En, strings.lang_en_short),
        ];
        language_changed =
            paint_segmented_control(ui, "chrome_lang", switcher_rect, current_lang, &options);
    }

    // Minimize button.
    let min_resp = ui.interact(min_rect, ui.scope_id().with("chrome_min"), Sense::click());
    if min_resp.hovered() {
        ui.painter()
            .rect_filled(min_rect, CornerRadius::same(6), Palette::BG_HOVER);
    }
    let min_color = if min_resp.hovered() {
        Palette::TEXT_PRIMARY
    } else {
        Palette::TEXT_SECONDARY
    };
    ui.painter().line_segment(
        [
            Pos2::new(min_rect.center().x - 5.0, min_rect.center().y + 1.0),
            Pos2::new(min_rect.center().x + 5.0, min_rect.center().y + 1.0),
        ],
        Stroke::new(1.4, min_color),
    );
    if min_resp.clicked() {
        ui.send_viewport_cmd(ViewportCommand::Minimized(true));
    }

    // Close button.
    let close_resp = ui.interact(
        close_rect,
        ui.scope_id().with("chrome_close"),
        Sense::click(),
    );
    if close_resp.hovered() {
        ui.painter().rect_filled(
            close_rect,
            CornerRadius::same(6),
            Palette::alpha(Palette::CORAL, 40),
        );
    }
    let close_color = if close_resp.hovered() {
        Palette::CORAL
    } else {
        Palette::TEXT_SECONDARY
    };
    let c = close_rect.center();
    let d = 4.2;
    ui.painter().line_segment(
        [Pos2::new(c.x - d, c.y - d), Pos2::new(c.x + d, c.y + d)],
        Stroke::new(1.4, close_color),
    );
    ui.painter().line_segment(
        [Pos2::new(c.x + d, c.y - d), Pos2::new(c.x - d, c.y + d)],
        Stroke::new(1.4, close_color),
    );
    if close_resp.clicked() {
        close_clicked = true;
    }

    ChromeResponse {
        language_changed,
        close_clicked,
    }
}

/// Paints a sleek neutral graphite segmented control inside `rect`.
pub fn paint_segmented_control<T: Copy + PartialEq>(
    ui: &mut Ui,
    id_salt: &str,
    rect: Rect,
    current: T,
    options: &[(T, &str)],
) -> Option<T> {
    if options.is_empty() {
        return None;
    }

    ui.painter().rect(
        rect,
        CornerRadius::same(7),
        Palette::BG_WELL,
        Stroke::new(1.0, Palette::BORDER),
        StrokeKind::Inside,
    );

    let mut picked = None;
    let inner = rect.shrink(2.0);
    let seg_w = inner.width() / options.len() as f32;

    for (idx, &(value, label)) in options.iter().enumerate() {
        let seg_rect = Rect::from_min_size(
            Pos2::new(inner.left() + idx as f32 * seg_w, inner.top()),
            Vec2::new(seg_w, inner.height()),
        );
        let resp = ui.interact(seg_rect, ui.scope_id().with((id_salt, idx)), Sense::click());
        let selected = value == current;

        if selected {
            ui.painter().rect(
                seg_rect,
                CornerRadius::same(5),
                Palette::BG_HOVER,
                Stroke::new(1.0, Palette::BORDER_HOVER),
                StrokeKind::Inside,
            );
        } else if resp.hovered() {
            ui.painter()
                .rect_filled(seg_rect, CornerRadius::same(5), Palette::BG_INPUT);
        }

        let text_color = if selected {
            Palette::TEXT_PRIMARY
        } else if resp.hovered() {
            Palette::TEXT_SECONDARY
        } else {
            Palette::TEXT_MUTED
        };
        ui.painter().text(
            seg_rect.center(),
            Align2::CENTER_CENTER,
            label,
            semibold(10.5),
            text_color,
        );

        if resp.clicked() && !selected {
            picked = Some(value);
        }
    }

    picked
}

/// Elevated matte graphite card container.
pub fn card_frame() -> Frame {
    Frame::new()
        .fill(Palette::BG_CARD)
        .stroke(Stroke::new(1.0, Palette::BORDER))
        .corner_radius(CornerRadius::same(12))
        .inner_margin(Margin::symmetric(15, 10))
}

/// Hero console telemetry deck — subtle elevated graphite with crisp neutral
/// border (no loud green outline).
pub fn hero_card_frame(_accent: Color32) -> Frame {
    Frame::new()
        .fill(Palette::BG_CARD)
        .stroke(Stroke::new(1.0, Palette::BORDER_HOVER))
        .corner_radius(CornerRadius::same(13))
        .inner_margin(Margin::symmetric(15, 12))
}

/// Quiet sentence-case section heading in cool silver-slate.
pub fn section_label(ui: &mut Ui, text: &str) {
    ui.add_space(4.0);
    ui.label(
        RichText::new(text)
            .font(semibold(11.8))
            .color(Palette::SECTION_LABEL),
    );
    ui.add_space(1.0);
}

/// Subtle horizontal hairline divider inside a card.
pub fn card_divider(ui: &mut Ui) {
    let rect = ui.allocate_space(Vec2::new(ui.available_width(), 7.0)).1;
    let y = rect.center().y;
    ui.painter().line_segment(
        [Pos2::new(rect.left(), y), Pos2::new(rect.right(), y)],
        Stroke::new(1.0, Palette::DIVIDER),
    );
}

/// Full-width modern toggle switch row with refined matte-jade switch (zero neon halo).
/// Returns `true` when toggled.
pub fn toggle_switch_row(
    ui: &mut Ui,
    id_salt: &str,
    label: &str,
    hint: Option<&str>,
    value: &mut bool,
) -> bool {
    let row_h = if hint.is_some() { 34.0 } else { 24.0 };
    let (row_rect, mut resp) =
        ui.allocate_exact_size(Vec2::new(ui.available_width(), row_h), Sense::click());

    if resp.hovered() {
        ui.painter().rect_filled(
            row_rect.expand2(Vec2::new(7.0, 2.0)),
            CornerRadius::same(8),
            Palette::alpha(Palette::BG_HOVER, 120),
        );
    }

    if resp.clicked() {
        *value = !*value;
        resp.mark_changed();
    }

    if let Some(hint_text) = hint {
        ui.painter().text(
            Pos2::new(row_rect.left(), row_rect.top() + 1.0),
            Align2::LEFT_TOP,
            label,
            regular(13.0),
            Palette::TEXT_PRIMARY,
        );
        ui.painter().text(
            Pos2::new(row_rect.left(), row_rect.top() + 18.0),
            Align2::LEFT_TOP,
            hint_text,
            regular(10.8),
            Palette::TEXT_MUTED,
        );
    } else {
        ui.painter().text(
            Pos2::new(row_rect.left(), row_rect.center().y),
            Align2::LEFT_CENTER,
            label,
            regular(13.0),
            Palette::TEXT_PRIMARY,
        );
    }

    // Precision compact pill switch (`36 × 20`) — matte jade when on, clean slate when off.
    let sw_size = Vec2::new(36.0, 20.0);
    let sw_rect = Rect::from_min_size(
        Pos2::new(
            row_rect.right() - sw_size.x,
            row_rect.center().y - sw_size.y * 0.5,
        ),
        sw_size,
    );

    let how_on = ui
        .ctx()
        .animate_bool_responsive(ui.scope_id().with(id_salt), *value);
    let radius = sw_rect.height() * 0.5;

    let track_fill = lerp_color(Palette::BG_INPUT, Palette::EMERALD, how_on);
    let track_stroke = lerp_color(Palette::BORDER_HOVER, Palette::EMERALD_BRIGHT, how_on);

    ui.painter().rect(
        sw_rect,
        CornerRadius::same(radius as u8),
        track_fill,
        Stroke::new(1.0, track_stroke),
        StrokeKind::Inside,
    );

    let knob_x = egui::lerp(
        (sw_rect.left() + radius)..=(sw_rect.right() - radius),
        how_on,
    );
    let knob_center = Pos2::new(knob_x, sw_rect.center().y);
    let knob_color = lerp_color(Palette::TEXT_SECONDARY, Color32::WHITE, how_on);
    ui.painter()
        .circle_filled(knob_center, radius - 3.2, knob_color);

    resp.changed()
}

/// Renders one of the four XInput controller slot bays (`P1..P4`).
/// Connected bays are lifted matte graphite with a single crisp jade LED dot
/// and battery bar — zero green box wash.
pub fn pad_slot_tile(ui: &mut Ui, width: f32, slot: &PadSlot, strings: &Strings) {
    let height = 46.0;
    let (rect, _) = ui.allocate_exact_size(Vec2::new(width, height), Sense::hover());

    let (fill, border, title_col) = if slot.connected {
        (
            Palette::BG_INPUT,
            Palette::BORDER_HOVER,
            Palette::TEXT_PRIMARY,
        )
    } else {
        (Palette::BG_WELL, Palette::BORDER, Palette::TEXT_MUTED)
    };

    ui.painter().rect(
        rect,
        CornerRadius::same(9),
        fill,
        Stroke::new(1.0, border),
        StrokeKind::Inside,
    );

    let slot_label = format!("P{}", slot.index + 1);
    ui.painter().text(
        Pos2::new(rect.left() + 10.0, rect.top() + 8.0),
        Align2::LEFT_TOP,
        slot_label,
        semibold(11.5),
        title_col,
    );

    if slot.connected {
        paint_status_dot(
            ui.painter(),
            Pos2::new(rect.right() - 12.0, rect.top() + 13.5),
            Palette::EMERALD_BRIGHT,
            0.25,
        );

        let battery = slot.battery.unwrap_or(PadBattery::Unknown);
        paint_battery_glyph(
            ui.painter(),
            Pos2::new(rect.left() + 10.0, rect.bottom() - 17.5),
            battery,
            Palette::EMERALD_BRIGHT,
        );
        let bat_label = match battery {
            PadBattery::Wired => strings.battery_wired,
            PadBattery::Full => strings.battery_full,
            PadBattery::Medium => strings.battery_medium,
            PadBattery::Low => strings.battery_low,
            PadBattery::Empty => strings.battery_empty,
            PadBattery::Unknown => strings.battery_unknown,
        };
        ui.painter().text(
            Pos2::new(rect.left() + 31.0, rect.bottom() - 12.0),
            Align2::LEFT_CENTER,
            bat_label,
            regular(10.8),
            Palette::TEXT_SECONDARY,
        );
    } else {
        ui.painter().circle_filled(
            Pos2::new(rect.right() - 12.0, rect.top() + 13.5),
            2.6,
            Palette::BORDER_HOVER,
        );
        ui.painter().text(
            Pos2::new(rect.left() + 10.0, rect.bottom() - 12.0),
            Align2::LEFT_CENTER,
            strings.pad_disconnected,
            regular(10.5),
            Palette::TEXT_MUTED,
        );
    }
}

/// Disconnect grace period stepper (`- 20 sn +`) with quiet neutral preset chips
/// and a refined delicate jade underline on the active preset.
pub fn grace_stepper_row(ui: &mut Ui, label: &str, hint: &str, unit: &str, secs: &mut u64) -> bool {
    let mut changed = false;

    ui.horizontal(|ui| {
        ui.label(
            RichText::new(label)
                .font(regular(13.0))
                .color(Palette::TEXT_PRIMARY),
        );

        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            if stepper_btn(ui, "+").clicked() {
                *secs = (*secs + 5).min(600);
                changed = true;
            }

            let (val_rect, _) = ui.allocate_exact_size(Vec2::new(62.0, 26.0), Sense::hover());
            ui.painter().rect(
                val_rect,
                CornerRadius::same(7),
                Palette::BG_WELL,
                Stroke::new(1.0, Palette::BORDER),
                StrokeKind::Inside,
            );
            ui.painter().text(
                val_rect.center(),
                Align2::CENTER_CENTER,
                format!("{secs} {unit}"),
                semibold(12.2),
                Palette::TEXT_PRIMARY,
            );

            if stepper_btn(ui, "−").clicked() {
                *secs = secs.saturating_sub(5).max(5);
                changed = true;
            }
        });
    });

    ui.add_space(6.0);

    ui.horizontal(|ui| {
        for &preset in &[10u64, 20, 60, 90] {
            let active = *secs == preset;
            let text = format!("{preset}{unit}");
            if preset_chip(ui, &text, active).clicked() && !active {
                *secs = preset;
                changed = true;
            }
        }
        ui.add_space(4.0);
        ui.label(
            RichText::new(hint)
                .font(regular(10.6))
                .color(Palette::TEXT_MUTED),
        );
    });

    changed
}

fn stepper_btn(ui: &mut Ui, symbol: &str) -> Response {
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(26.0, 26.0), Sense::click());
    let (fill, stroke, text_col) = if resp.is_pointer_button_down_on() {
        (
            Palette::BG_CARD,
            Palette::BORDER_HOVER,
            Palette::TEXT_PRIMARY,
        )
    } else if resp.hovered() {
        (
            Palette::BG_HOVER,
            Palette::BORDER_HOVER,
            Palette::TEXT_PRIMARY,
        )
    } else {
        (Palette::BG_INPUT, Palette::BORDER, Palette::TEXT_SECONDARY)
    };
    ui.painter().rect(
        rect,
        CornerRadius::same(7),
        fill,
        Stroke::new(1.0, stroke),
        StrokeKind::Inside,
    );
    ui.painter().text(
        rect.center(),
        Align2::CENTER_CENTER,
        symbol,
        semibold(13.5),
        text_col,
    );
    resp
}

fn preset_chip(ui: &mut Ui, label: &str, active: bool) -> Response {
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(42.0, 23.0), Sense::click());
    let (fill, stroke, text_col) = if active {
        (
            Palette::BG_HOVER,
            Palette::BORDER_HOVER,
            Palette::TEXT_PRIMARY,
        )
    } else if resp.hovered() {
        (
            Palette::BG_INPUT,
            Palette::BORDER_HOVER,
            Palette::TEXT_PRIMARY,
        )
    } else {
        (Palette::BG_WELL, Palette::BORDER, Palette::TEXT_MUTED)
    };
    ui.painter().rect(
        rect,
        CornerRadius::same(6),
        fill,
        Stroke::new(1.0, stroke),
        StrokeKind::Inside,
    );
    if active {
        // Subtle 2px jade indicator bar at bottom center — crisp hardware detail.
        let bar_w = 16.0;
        let y = rect.bottom() - 2.0;
        ui.painter().line_segment(
            [
                Pos2::new(rect.center().x - bar_w * 0.5, y),
                Pos2::new(rect.center().x + bar_w * 0.5, y),
            ],
            Stroke::new(2.0, Palette::EMERALD_BRIGHT),
        );
    }
    ui.painter().text(
        Pos2::new(
            rect.center().x,
            rect.center().y - if active { 0.5 } else { 0.0 },
        ),
        Align2::CENTER_CENTER,
        label,
        semibold(10.5),
        text_col,
    );
    resp
}

/// Compact pill chip for Hero quick actions (`Duraklat`, `Steam'i Aç`, `Log`).
/// Neutral sleek graphite by default; optional accent only when explicitly highlighted.
pub fn mini_action_chip(ui: &mut Ui, label: &str, accent: Option<Color32>) -> Response {
    let galley =
        ui.painter()
            .layout_no_wrap(label.to_owned(), semibold(11.2), Palette::TEXT_PRIMARY);
    let size = Vec2::new((galley.size().x + 22.0).max(52.0), 26.0);
    let (rect, resp) = ui.allocate_exact_size(size, Sense::click());

    let (fill, stroke, text_col) = if let Some(ac) = accent {
        let boost = if resp.hovered() { 44 } else { 26 };
        (
            Palette::alpha(ac, boost),
            Palette::alpha(ac, 110),
            Palette::TEXT_PRIMARY,
        )
    } else if resp.hovered() {
        (
            Palette::BG_HOVER,
            Palette::BORDER_HOVER,
            Palette::TEXT_PRIMARY,
        )
    } else {
        (Palette::BG_INPUT, Palette::BORDER, Palette::TEXT_PRIMARY)
    };

    ui.painter().rect(
        rect,
        CornerRadius::same(7),
        fill,
        Stroke::new(1.0, stroke),
        StrokeKind::Inside,
    );
    ui.painter().text(
        rect.center(),
        Align2::CENTER_CENTER,
        label,
        semibold(11.2),
        text_col,
    );
    resp
}

/// Tactile matte-jade primary CTA button with crisp pure-white label (zero neon glow).
pub fn primary_emerald_button(ui: &mut Ui, label: &str, enabled: bool, min_width: f32) -> Response {
    let galley =
        ui.painter()
            .layout_no_wrap(label.to_owned(), semibold(12.8), Palette::TEXT_ON_EMERALD);
    let size = Vec2::new((galley.size().x + 32.0).max(min_width), 34.0);
    let sense = if enabled {
        Sense::click()
    } else {
        Sense::hover()
    };
    let (rect, resp) = ui.allocate_exact_size(size, sense);

    let (fill, stroke, text_col) = if !enabled {
        (
            Palette::alpha(Palette::EMERALD, 60),
            Palette::BORDER,
            Palette::alpha(Palette::TEXT_ON_EMERALD, 150),
        )
    } else if resp.is_pointer_button_down_on() {
        (
            Palette::EMERALD_PRESSED,
            Palette::EMERALD,
            Palette::TEXT_ON_EMERALD,
        )
    } else if resp.hovered() {
        (
            Palette::EMERALD_BRIGHT,
            Palette::EMERALD_BRIGHT,
            Palette::TEXT_ON_EMERALD,
        )
    } else {
        (
            Palette::EMERALD,
            Palette::alpha(Palette::EMERALD_BRIGHT, 160),
            Palette::TEXT_ON_EMERALD,
        )
    };

    ui.painter().rect(
        rect,
        CornerRadius::same(8),
        fill,
        Stroke::new(1.0, stroke),
        StrokeKind::Inside,
    );

    if enabled {
        ui.painter().line_segment(
            [
                Pos2::new(rect.left() + 8.0, rect.top() + 1.0),
                Pos2::new(rect.right() - 8.0, rect.top() + 1.0),
            ],
            Stroke::new(1.0, Color32::from_rgba_unmultiplied(255, 255, 255, 45)),
        );
    }

    ui.painter().text(
        rect.center(),
        Align2::CENTER_CENTER,
        label,
        semibold(12.8),
        text_col,
    );
    resp
}

/// Secondary neutral matte-graphite button.
pub fn secondary_ghost_button(ui: &mut Ui, label: &str, enabled: bool, min_width: f32) -> Response {
    let galley =
        ui.painter()
            .layout_no_wrap(label.to_owned(), semibold(12.5), Palette::TEXT_PRIMARY);
    let size = Vec2::new((galley.size().x + 26.0).max(min_width), 34.0);
    let sense = if enabled {
        Sense::click()
    } else {
        Sense::hover()
    };
    let (rect, resp) = ui.allocate_exact_size(size, sense);

    let (fill, stroke, text_col) = if !enabled {
        (Palette::BG_WELL, Palette::BORDER, Palette::TEXT_MUTED)
    } else if resp.is_pointer_button_down_on() {
        (
            Palette::BG_CARD,
            Palette::BORDER_HOVER,
            Palette::TEXT_PRIMARY,
        )
    } else if resp.hovered() {
        (
            Palette::BG_HOVER,
            Palette::BORDER_HOVER,
            Palette::TEXT_PRIMARY,
        )
    } else {
        (Palette::BG_INPUT, Palette::BORDER, Palette::TEXT_PRIMARY)
    };

    ui.painter().rect(
        rect,
        CornerRadius::same(8),
        fill,
        Stroke::new(1.0, stroke),
        StrokeKind::Inside,
    );
    ui.painter().text(
        rect.center(),
        Align2::CENTER_CENTER,
        label,
        semibold(12.5),
        text_col,
    );
    resp
}

/// Sleek matte-jade progress bar used during installation.
pub fn emerald_progress_bar(ui: &mut Ui, progress_01: f32) {
    let frac = progress_01.clamp(0.0, 1.0);
    let (rect, _) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 7.0), Sense::hover());

    ui.painter().rect(
        rect,
        CornerRadius::same(4),
        Palette::BG_WELL,
        Stroke::new(1.0, Palette::BORDER),
        StrokeKind::Inside,
    );

    if frac > 0.005 {
        let fill_w = (rect.width() * frac).max(8.0);
        let fill_rect = Rect::from_min_size(rect.min, Vec2::new(fill_w, rect.height()));
        ui.painter()
            .rect_filled(fill_rect, CornerRadius::same(4), Palette::EMERALD_BRIGHT);
    }
}

/// Shows a native Win32 error dialog if OpenGL 2.0+ initialization fails (e.g., RDP / VM).
pub fn show_gl_fallback_error(title: &str, body: &str) {
    #[cfg(windows)]
    {
        use controller_starter_core::paths::to_wide_null;
        use windows_sys::Win32::UI::WindowsAndMessaging::{MB_ICONERROR, MB_OK, MessageBoxW};

        let title_w = to_wide_null(title);
        let body_w = to_wide_null(body);
        // SAFETY: Both strings are valid null-terminated UTF-16.
        unsafe {
            MessageBoxW(
                std::ptr::null_mut(),
                body_w.as_ptr(),
                title_w.as_ptr(),
                MB_OK | MB_ICONERROR,
            );
        }
    }

    #[cfg(not(windows))]
    {
        let _ = (title, body);
    }
}

fn lerp_color(a: Color32, b: Color32, t: f32) -> Color32 {
    let t = t.clamp(0.0, 1.0);
    let mix = |x: u8, y: u8| -> u8 { (x as f32 + (y as f32 - x as f32) * t).round() as u8 };
    Color32::from_rgba_unmultiplied(
        mix(a.r(), b.r()),
        mix(a.g(), b.g()),
        mix(a.b(), b.b()),
        mix(a.a(), b.a()),
    )
}
