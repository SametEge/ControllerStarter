//! Procedural UI graphics: silky-smooth dithered radial emerald aura, vector
//! gamepad textures, breathing status indicator, and custom battery/USB glyphs.

use controller_starter_core::icons::{IconTheme, render_gamepad_rgba};
use controller_starter_core::xinput::PadBattery;
use egui::{
    Color32, ColorImage, CornerRadius, Painter, Pos2, Rect, Stroke, StrokeKind, TextureHandle,
    TextureOptions, Vec2,
};

use crate::theme::Palette;

/// Loads the shared supersampled vector gamepad icon into an `egui` texture.
pub fn load_gamepad_texture(
    ctx: &egui::Context,
    name: &str,
    size: u32,
    theme: IconTheme,
) -> TextureHandle {
    let rgba = render_gamepad_rgba(size, theme);
    let image = ColorImage::from_rgba_unmultiplied([size as usize, size as usize], &rgba);
    ctx.load_texture(name, image, TextureOptions::LINEAR)
}

/// Generates a smooth, band-free white radial glow texture (`256 × 128`) with
/// subtle spatial dithering, tinted dynamically by state accent at draw time.
pub fn load_ambient_glow_texture(ctx: &egui::Context) -> TextureHandle {
    const W: usize = 256;
    const H: usize = 128;
    let mut rgba = vec![0u8; W * H * 4];

    for y in 0..H {
        let ny = y as f32 / (H - 1) as f32;
        for x in 0..W {
            let nx = x as f32 / (W - 1) as f32;

            // Primary soft emerald bloom near top-left header & secondary gentle fill top-right.
            let dx1 = (nx - 0.22) * 1.35;
            let dy1 = (ny + 0.14) * 1.15;
            let d1 = (dx1 * dx1 + dy1 * dy1).sqrt();
            let g1 = (1.0 - d1).clamp(0.0, 1.0).powf(2.4) * 0.24;

            let dx2 = (nx - 0.78) * 1.55;
            let dy2 = (ny + 0.22) * 1.25;
            let d2 = (dx2 * dx2 + dy2 * dy2).sqrt();
            let g2 = (1.0 - d2).clamp(0.0, 1.0).powf(2.6) * 0.10;

            // Fade smoothly to zero before bottom edge so no seam is ever visible.
            let bottom_fade = (1.0 - ((ny - 0.72) / 0.28).clamp(0.0, 1.0)).powf(1.5);
            let raw_alpha = (g1 + g2) * bottom_fade;

            // Tiny deterministic interleaved gradient noise dithering prevents 8-bit dark banding.
            let ign = ((52.982_918
                * ((0.067_110_56 * x as f32 + 0.005_837_15 * y as f32).fract()))
            .fract()
                - 0.5)
                / 255.0;
            let a = ((raw_alpha + ign).clamp(0.0, 1.0) * 255.0).round() as u8;

            let idx = (y * W + x) * 4;
            rgba[idx] = 255;
            rgba[idx + 1] = 255;
            rgba[idx + 2] = 255;
            rgba[idx + 3] = a;
        }
    }

    let image = ColorImage::from_rgba_unmultiplied([W, H], &rgba);
    ctx.load_texture("ambient_glow_radial", image, TextureOptions::LINEAR)
}

/// Paints the silky-smooth top emerald ambient glow and top-edge specular accent line.
pub fn paint_ambient_glow(
    painter: &Painter,
    window_rect: Rect,
    glow_tex: &TextureHandle,
    accent: Color32,
) {
    let glow_rect = Rect::from_min_size(
        window_rect.min,
        Vec2::new(window_rect.width(), 240.0f32.min(window_rect.height())),
    );
    painter.image(
        glow_tex.id(),
        glow_rect,
        Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)),
        accent,
    );

    // Subtle emerald hairline highlight across the top window edge.
    let segments = 32usize;
    let y = window_rect.top() + 0.5;
    let seg_w = window_rect.width() / segments as f32;
    for i in 0..segments {
        let mid = (i as f32 + 0.5) / segments as f32;
        let edge_fade = (1.0 - ((mid - 0.5) * 2.0).abs()).powf(1.6);
        let a = (edge_fade * 165.0).round() as u8;
        let x0 = window_rect.left() + i as f32 * seg_w;
        let x1 = x0 + seg_w + 0.5;
        painter.line_segment(
            [Pos2::new(x0, y), Pos2::new(x1, y)],
            Stroke::new(1.5, Palette::alpha(accent, a)),
        );
    }

    // Crisp outer border so frameless window edges stay razor sharp on Win10 & Win11.
    painter.rect_stroke(
        window_rect.shrink(0.5),
        CornerRadius::same(10),
        Stroke::new(1.0, Palette::BORDER),
        StrokeKind::Inside,
    );
}

/// Paints a glowing status indicator dot (breathing gently when active).
pub fn paint_status_dot(painter: &Painter, center: Pos2, color: Color32, pulse_01: f32) {
    let halo_r = 6.5 + pulse_01 * 2.0;
    let halo_a = (46.0 - pulse_01 * 20.0).max(12.0) as u8;
    painter.circle_filled(center, halo_r, Palette::alpha(color, halo_a));
    painter.circle_filled(center, 3.8, color);
}

/// Paints a crisp vector battery or wired-cable icon at `origin`.
pub fn paint_battery_glyph(painter: &Painter, origin: Pos2, battery: PadBattery, color: Color32) {
    if battery == PadBattery::Wired {
        let body = Rect::from_min_size(origin + Vec2::new(1.0, 2.0), Vec2::new(13.0, 8.0));
        painter.rect_stroke(
            body,
            CornerRadius::same(2),
            Stroke::new(1.2, color),
            StrokeKind::Inside,
        );
        let tip = Rect::from_min_size(origin + Vec2::new(14.0, 4.0), Vec2::new(2.5, 4.0));
        painter.rect_filled(tip, CornerRadius::same(1), color);
        let core = Rect::from_min_size(origin + Vec2::new(3.5, 4.5), Vec2::new(8.0, 3.0));
        painter.rect_filled(core, CornerRadius::same(1), color);
        return;
    }

    let outline = Rect::from_min_size(origin + Vec2::new(0.0, 1.5), Vec2::new(15.0, 9.0));
    painter.rect_stroke(
        outline,
        CornerRadius::same(2),
        Stroke::new(1.2, Palette::alpha(color, 210)),
        StrokeKind::Inside,
    );
    let nub = Rect::from_min_size(origin + Vec2::new(15.5, 4.0), Vec2::new(2.0, 4.0));
    painter.rect_filled(nub, CornerRadius::same(1), Palette::alpha(color, 190));

    let fill_ratio = match battery {
        PadBattery::Full => 1.0,
        PadBattery::Medium => 0.62,
        PadBattery::Low => 0.30,
        PadBattery::Empty => 0.14,
        PadBattery::Unknown => 0.80,
        PadBattery::Wired => 1.0,
    };
    let fill_color = match battery {
        PadBattery::Low => Palette::AMBER,
        PadBattery::Empty => Palette::CORAL,
        _ => color,
    };

    let inner_max_w: f32 = 10.6;
    let fill_w = (inner_max_w * fill_ratio).max(2.0);
    let fill_rect = Rect::from_min_size(origin + Vec2::new(2.2, 3.7), Vec2::new(fill_w, 4.6));
    painter.rect_filled(fill_rect, CornerRadius::same(1), fill_color);
}
