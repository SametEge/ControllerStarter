//! Matte Graphite & Refined Jade visual design tokens, native Windows
//! typography, and Windows 11 DWM dark chrome integration.
//!
//! 90% of the interface stays neutral matte graphite / zinc slate with crisp
//! white typography; matte emerald-jade is spent sparingly on meaningful
//! indicators (live status LED, connected pad indicators, active toggles, and
//! primary actions).

use std::fs;
use std::sync::Arc;

use egui::{
    Color32, CornerRadius, FontData, FontDefinitions, FontFamily, FontId, Margin, Stroke, TextStyle,
};

/// Color tokens for the matte graphite + refined jade design system.
pub struct Palette;

impl Palette {
    /// Matte dark graphite window canvas (`#101215`).
    pub const BG_BASE: Color32 = Color32::from_rgb(16, 18, 21);
    /// Clean elevated zinc-slate card surface (`#171A1F`).
    pub const BG_CARD: Color32 = Color32::from_rgb(23, 26, 31);
    /// Lifted interactive surface / active bay (`#1F232A`).
    pub const BG_INPUT: Color32 = Color32::from_rgb(31, 35, 42);
    /// Hover surface (`#262B34`).
    pub const BG_HOVER: Color32 = Color32::from_rgb(38, 43, 52);
    /// Recessed hardware inlay well (`#121418`).
    pub const BG_WELL: Color32 = Color32::from_rgb(18, 20, 24);

    /// Crisp neutral slate hairline border (`#262A32`).
    pub const BORDER: Color32 = Color32::from_rgb(38, 42, 50);
    /// Subtle top specular bevel on elevated surfaces (`#333944`).
    pub const BORDER_HOVER: Color32 = Color32::from_rgb(55, 62, 74);
    /// Quiet internal divider inside grouped cards.
    pub const DIVIDER: Color32 = Color32::from_rgba_premultiplied(38, 43, 52, 180);

    /// Tasteful matte jade-emerald accent (`#25A664`) — calm, crisp, non-neon.
    pub const EMERALD: Color32 = Color32::from_rgb(37, 166, 100);
    /// Hover / bright jade highlight (`#33C278`).
    pub const EMERALD_BRIGHT: Color32 = Color32::from_rgb(51, 194, 120);
    /// Pressed deep jade (`#1C854F`).
    pub const EMERALD_PRESSED: Color32 = Color32::from_rgb(28, 133, 79);
    /// Neutral silver-slate for section labels (intentionally NOT green).
    pub const SECTION_LABEL: Color32 = Color32::from_rgb(142, 150, 163);

    /// Warm amber for Suspended / Paused states (`#E5A024`).
    pub const AMBER: Color32 = Color32::from_rgb(229, 160, 36);
    /// Cool neutral slate for Waiting state (`#7E8794`).
    pub const SLATE: Color32 = Color32::from_rgb(126, 135, 148);
    /// Soft coral for errors / missing Steam / close hover (`#EB6B6B`).
    pub const CORAL: Color32 = Color32::from_rgb(235, 107, 107);

    /// Primary crisp alabaster text (`#F3F5F8`).
    pub const TEXT_PRIMARY: Color32 = Color32::from_rgb(243, 245, 248);
    /// Secondary neutral zinc text (`#9BA3B0`).
    pub const TEXT_SECONDARY: Color32 = Color32::from_rgb(155, 163, 176);
    /// Muted hint / metadata text (`#666E7B`).
    pub const TEXT_MUTED: Color32 = Color32::from_rgb(102, 110, 123);
    /// Crisp pure white ink on matte jade primary buttons (`#FFFFFF`).
    pub const TEXT_ON_EMERALD: Color32 = Color32::from_rgb(255, 255, 255);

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

/// Configures native Windows typography (Segoe UI + Semibold + Consolas)
/// and the matte graphite dark `egui` visual theme.
pub fn configure_theme(ctx: &egui::Context) {
    install_windows_fonts(ctx);

    let mut style = (*ctx.global_style()).clone();
    style.visuals = egui::Visuals::dark();

    let v = &mut style.visuals;
    v.panel_fill = Palette::BG_BASE;
    v.window_fill = Palette::BG_BASE;
    v.faint_bg_color = Palette::BG_CARD;
    v.extreme_bg_color = Palette::BG_WELL;
    v.override_text_color = Some(Palette::TEXT_PRIMARY);
    v.hyperlink_color = Palette::EMERALD_BRIGHT;
    v.warn_fg_color = Palette::AMBER;
    v.error_fg_color = Palette::CORAL;
    v.selection.bg_fill = Palette::alpha(Palette::EMERALD, 64);
    v.selection.stroke = Stroke::new(1.0, Palette::EMERALD);

    v.widgets.noninteractive.bg_fill = Palette::BG_CARD;
    v.widgets.noninteractive.weak_bg_fill = Palette::BG_CARD;
    v.widgets.noninteractive.bg_stroke = Stroke::new(1.0, Palette::BORDER);
    v.widgets.noninteractive.fg_stroke = Stroke::new(1.0, Palette::TEXT_PRIMARY);
    v.widgets.noninteractive.corner_radius = CornerRadius::same(8);

    v.widgets.inactive.bg_fill = Palette::BG_WELL;
    v.widgets.inactive.weak_bg_fill = Palette::BG_WELL;
    v.widgets.inactive.bg_stroke = Stroke::new(1.0, Palette::BORDER);
    v.widgets.inactive.fg_stroke = Stroke::new(1.0, Palette::TEXT_PRIMARY);
    v.widgets.inactive.corner_radius = CornerRadius::same(8);

    v.widgets.hovered.bg_fill = Palette::BG_HOVER;
    v.widgets.hovered.weak_bg_fill = Palette::BG_HOVER;
    v.widgets.hovered.bg_stroke = Stroke::new(1.0, Palette::BORDER_HOVER);
    v.widgets.hovered.fg_stroke = Stroke::new(1.0, Palette::TEXT_PRIMARY);
    v.widgets.hovered.corner_radius = CornerRadius::same(8);

    v.widgets.active.bg_fill = Palette::BG_INPUT;
    v.widgets.active.weak_bg_fill = Palette::BG_INPUT;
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

/// Applies Windows 11 native rounded corners, dark-mode DWM chrome, and a crisp
/// neutral dark border (`#2B2F38`). Safe no-op on older Windows 10 builds.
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
        // COLORREF is 0x00BBGGRR -> crisp matte graphite border `#2E333D`.
        let border_color: u32 = 0x003D_332E;

        // SAFETY: `hwnd` is the live Win32 window handle; attribute sizes match Win32 docs.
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
