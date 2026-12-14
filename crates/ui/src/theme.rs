//! Obsidian & Xbox-Emerald visual design tokens, native Windows typography,
//! and Windows 11 DWM rounded-corner dark-mode integration.

use std::fs;
use std::sync::Arc;

use egui::{
    Color32, CornerRadius, FontData, FontDefinitions, FontFamily, FontId, Margin, Stroke, TextStyle,
};

/// Color palette for the forest-obsidian + emerald green design system.
pub struct Palette;

impl Palette {
    /// Deep forest-obsidian window canvas (`#090D0B`).
    pub const BG_BASE: Color32 = Color32::from_rgb(9, 13, 11);
    /// Elevated card background (`#101713`).
    pub const BG_CARD: Color32 = Color32::from_rgb(16, 23, 19);
    /// Recessed interactive surface / text field / pill track (`#141E18`).
    pub const BG_INPUT: Color32 = Color32::from_rgb(20, 30, 24);
    /// Hover surface (`#1A2820`).
    pub const BG_HOVER: Color32 = Color32::from_rgb(26, 40, 32);
    /// Deep recessed capsule well (`#0C120F`).
    pub const BG_WELL: Color32 = Color32::from_rgb(12, 18, 15);

    /// Subtle dark-emerald card border (`#1E2E25`).
    pub const BORDER: Color32 = Color32::from_rgb(30, 46, 37);
    /// Hover / elevated border (`#2D4D3B`).
    pub const BORDER_HOVER: Color32 = Color32::from_rgb(45, 77, 59);
    /// Soft hairline divider inside cards.
    pub const DIVIDER: Color32 = Color32::from_rgba_premultiplied(34, 52, 42, 180);

    /// Primary Xbox-inspired emerald accent (`#1ED760`).
    pub const EMERALD: Color32 = Color32::from_rgb(30, 215, 96);
    /// Bright hover emerald (`#3AE577`).
    pub const EMERALD_BRIGHT: Color32 = Color32::from_rgb(58, 229, 119);
    /// Pressed deep emerald (`#16A34A`).
    pub const EMERALD_PRESSED: Color32 = Color32::from_rgb(22, 163, 74);
    /// Muted emerald for section labels (`#6FC992`).
    pub const EMERALD_MUTED: Color32 = Color32::from_rgb(111, 201, 146);

    /// Warm amber for Suspended / Paused states (`#F59E0B`).
    pub const AMBER: Color32 = Color32::from_rgb(245, 158, 11);
    /// Cool sage-slate for Waiting state (`#7E9689`).
    pub const SLATE: Color32 = Color32::from_rgb(126, 150, 137);
    /// Soft coral for errors / missing Steam / close button hover (`#F87171`).
    pub const CORAL: Color32 = Color32::from_rgb(248, 113, 113);

    /// Primary crisp mint-white text (`#EFF8F2`).
    pub const TEXT_PRIMARY: Color32 = Color32::from_rgb(239, 248, 242);
    /// Secondary readable sage text (`#97B0A2`).
    pub const TEXT_SECONDARY: Color32 = Color32::from_rgb(151, 176, 162);
    /// Muted hint / metadata text (`#5F776A`).
    pub const TEXT_MUTED: Color32 = Color32::from_rgb(95, 119, 106);
    /// High-contrast dark ink on solid emerald primary buttons (`#05160B`).
    pub const TEXT_ON_EMERALD: Color32 = Color32::from_rgb(5, 22, 11);

    /// Helper creating an unmultiplied translucent tint from any opaque color.
    #[must_use]
    pub fn alpha(color: Color32, a: u8) -> Color32 {
        Color32::from_rgba_unmultiplied(color.r(), color.g(), color.b(), a)
    }
}

/// Custom semibold font family name registered by [`configure_theme`].
pub const FONT_SEMIBOLD: &str = "semibold";

/// Returns a [`FontId`] using the semibold font family.
#[must_use]
pub fn semibold(size: f32) -> FontId {
    FontId::new(size, FontFamily::Name(Arc::from(FONT_SEMIBOLD)))
}

/// Returns a regular proportional [`FontId`].
#[must_use]
pub fn regular(size: f32) -> FontId {
    FontId::new(size, FontFamily::Proportional)
}

/// Returns a monospace [`FontId`].
#[must_use]
pub fn mono(size: f32) -> FontId {
    FontId::new(size, FontFamily::Monospace)
}

/// Configures native Windows typography (Segoe UI + Semibold + Consolas for
/// full Turkish glyph coverage) and the dark obsidian-emerald `egui` visuals.
pub fn configure_theme(ctx: &egui::Context) {
    install_windows_fonts(ctx);

    let mut style = (*ctx.global_style()).clone();
    style.visuals = egui::Visuals::dark();

    let v = &mut style.visuals;
    v.panel_fill = Palette::BG_BASE;
    v.window_fill = Palette::BG_BASE;
    v.faint_bg_color = Palette::BG_CARD;
    v.extreme_bg_color = Palette::BG_INPUT;
    v.override_text_color = Some(Palette::TEXT_PRIMARY);
    v.hyperlink_color = Palette::EMERALD;
    v.warn_fg_color = Palette::AMBER;
    v.error_fg_color = Palette::CORAL;
    v.selection.bg_fill = Palette::alpha(Palette::EMERALD, 64);
    v.selection.stroke = Stroke::new(1.0, Palette::EMERALD);

    v.widgets.noninteractive.bg_fill = Palette::BG_CARD;
    v.widgets.noninteractive.weak_bg_fill = Palette::BG_CARD;
    v.widgets.noninteractive.bg_stroke = Stroke::new(1.0, Palette::BORDER);
    v.widgets.noninteractive.fg_stroke = Stroke::new(1.0, Palette::TEXT_PRIMARY);
    v.widgets.noninteractive.corner_radius = CornerRadius::same(8);

    v.widgets.inactive.bg_fill = Palette::BG_INPUT;
    v.widgets.inactive.weak_bg_fill = Palette::BG_INPUT;
    v.widgets.inactive.bg_stroke = Stroke::new(1.0, Palette::BORDER);
    v.widgets.inactive.fg_stroke = Stroke::new(1.0, Palette::TEXT_PRIMARY);
    v.widgets.inactive.corner_radius = CornerRadius::same(8);

    v.widgets.hovered.bg_fill = Palette::BG_HOVER;
    v.widgets.hovered.weak_bg_fill = Palette::BG_HOVER;
    v.widgets.hovered.bg_stroke = Stroke::new(1.0, Palette::BORDER_HOVER);
    v.widgets.hovered.fg_stroke = Stroke::new(1.0, Palette::TEXT_PRIMARY);
    v.widgets.hovered.corner_radius = CornerRadius::same(8);

    v.widgets.active.bg_fill = Palette::alpha(Palette::EMERALD, 40);
    v.widgets.active.weak_bg_fill = Palette::alpha(Palette::EMERALD, 40);
    v.widgets.active.bg_stroke = Stroke::new(1.0, Palette::EMERALD);
    v.widgets.active.fg_stroke = Stroke::new(1.0, Palette::TEXT_PRIMARY);
    v.widgets.active.corner_radius = CornerRadius::same(8);

    style.spacing.item_spacing = egui::vec2(8.0, 8.0);
    style.spacing.button_padding = egui::vec2(12.0, 6.0);
    style.spacing.window_margin = Margin::same(0);

    style.text_styles = [
        (TextStyle::Heading, semibold(18.0)),
        (TextStyle::Body, regular(13.0)),
        (TextStyle::Button, semibold(12.5)),
        (TextStyle::Small, regular(11.0)),
        (TextStyle::Monospace, mono(11.5)),
    ]
    .into();

    ctx.set_global_style(style);
}

fn install_windows_fonts(ctx: &egui::Context) {
    let mut fonts = FontDefinitions::default();

    let reg_bytes = load_first_font(&[
        r"C:\Windows\Fonts\segoeui.ttf",
        r"C:\Windows\Fonts\SegUIVar.ttf",
    ]);
    let semi_bytes = load_first_font(&[
        r"C:\Windows\Fonts\seguisb.ttf",
        r"C:\Windows\Fonts\segoeuib.ttf",
        r"C:\Windows\Fonts\segoeui.ttf",
    ]);
    let mono_bytes = load_first_font(&[
        r"C:\Windows\Fonts\consola.ttf",
        r"C:\Windows\Fonts\CascadiaMono.ttf",
    ]);

    if let Some(bytes) = reg_bytes {
        fonts.font_data.insert(
            "segoe_regular".to_owned(),
            Arc::new(FontData::from_owned(bytes)),
        );
        fonts
            .families
            .entry(FontFamily::Proportional)
            .or_default()
            .insert(0, "segoe_regular".to_owned());
    }

    let semibold_family = FontFamily::Name(Arc::from(FONT_SEMIBOLD));
    let mut semibold_chain = fonts
        .families
        .get(&FontFamily::Proportional)
        .cloned()
        .unwrap_or_default();
    if let Some(bytes) = semi_bytes {
        fonts.font_data.insert(
            "segoe_semibold".to_owned(),
            Arc::new(FontData::from_owned(bytes)),
        );
        semibold_chain.insert(0, "segoe_semibold".to_owned());
    }
    fonts.families.insert(semibold_family, semibold_chain);

    if let Some(bytes) = mono_bytes {
        fonts
            .font_data
            .insert("consolas".to_owned(), Arc::new(FontData::from_owned(bytes)));
        fonts
            .families
            .entry(FontFamily::Monospace)
            .or_default()
            .insert(0, "consolas".to_owned());
    }

    ctx.set_fonts(fonts);
}

fn load_first_font(candidates: &[&str]) -> Option<Vec<u8>> {
    for path in candidates {
        if let Ok(bytes) = fs::read(path) {
            return Some(bytes);
        }
    }
    None
}

/// Applies Windows 11 native rounded corners, dark-mode DWM chrome, and subtle
/// emerald-tinted window border to an `eframe` window handle. Safe no-op on
/// older Windows 10 builds where a given attribute is unsupported.
pub fn apply_dwm_from_cc(cc: &eframe::CreationContext<'_>) {
    #[cfg(windows)]
    {
        use raw_window_handle::{HasWindowHandle, RawWindowHandle};
        use windows_sys::Win32::Foundation::HWND;
        use windows_sys::Win32::Graphics::Dwm::{
            DWMWA_BORDER_COLOR, DWMWA_USE_IMMERSIVE_DARK_MODE, DWMWA_WINDOW_CORNER_PREFERENCE,
            DWMWCP_ROUND, DwmSetWindowAttribute,
        };

        let Ok(handle) = cc.window_handle() else {
            return;
        };
        let RawWindowHandle::Win32(win32) = handle.as_raw() else {
            return;
        };
        let hwnd = win32.hwnd.get() as HWND;

        let dark_mode: u32 = 1;
        let corner_pref: u32 = DWMWCP_ROUND as u32;
        // COLORREF is 0x00BBGGRR -> subtle dark emerald `#223D2E`.
        let border_color: u32 = 0x002E_3D22;

        // SAFETY: `hwnd` is the live Win32 window handle; attribute pointers and sizes match Win32 docs.
        unsafe {
            let _ = DwmSetWindowAttribute(
                hwnd,
                DWMWA_USE_IMMERSIVE_DARK_MODE as u32,
                (&dark_mode as *const u32).cast(),
                std::mem::size_of::<u32>() as u32,
            );
            let _ = DwmSetWindowAttribute(
                hwnd,
                DWMWA_WINDOW_CORNER_PREFERENCE as u32,
                (&corner_pref as *const u32).cast(),
                std::mem::size_of::<u32>() as u32,
            );
            let _ = DwmSetWindowAttribute(
                hwnd,
                DWMWA_BORDER_COLOR as u32,
                (&border_color as *const u32).cast(),
                std::mem::size_of::<u32>() as u32,
            );
        }
    }

    #[cfg(not(windows))]
    {
        let _ = cc;
    }
}
