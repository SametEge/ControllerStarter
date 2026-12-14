//! Restrained procedural UI graphics: whisper-subtle top sheen, vector gamepad
//! textures, precision status LED, and clean battery/USB glyphs.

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

/// Generates a whisper-subtle top rim illumination texture (`256 × 96`) with
/// dithered smooth falloff — adds quiet architectural depth without washing
/// the dark graphite canvas in green.
pub fn load_ambient_glow_texture(ctx: &egui::Context) -> TextureHandle {
    const W: usize = 256;
    const H: usize = 96;
    let mut rgba = vec![0u8; W * H * 4];

    for y in 0..H {
        let ny = y as f32 / (H - 1) as f32;
        for x in 0..W {
            let nx = x as f32 / (W - 1) as f32;

            // Very delicate, tight radial spotlight right behind the top-left gamepad mark.
            let dx = (nx - 0.12) * 2.2;
            let dy = (ny + 0.18) * 1.45;
            let dist = (dx * dx + dy * dy).sqrt();
            let bloom = (1.0 - dist).clamp(0.0, 1.0).powf(2.8) * 0.085;

            let bottom_fade = (1.0 - ((ny - 0.65) / 0.35).clamp(0.0, 1.0)).powf(1.6);
            let raw_alpha = bloom * bottom_fade;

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
    ctx.load_texture("ambient_rim_sheen", image, TextureOptions::LINEAR)
}

/// Paints the restrained top-left icon sheen, delicate jade top-edge filament,
/// and crisp neutral outer window border.
pub fn paint_ambient_glow(
    painter: &Painter,
    window_rect: Rect,
    glow_tex: &TextureHandle,
    accent: Color32,
) {
    let glow_rect = Rect::from_min_size(
        window_rect.min,
        Vec2::new(window_rect.width(), 140.0f32.min(window_rect.height())),
    );
    painter.image(
        glow_tex.id(),
        glow_rect,
        Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)),
        accent,
    );

    // Subtle 1px hardware-bevel accent filament concentrated near the upper edge.
    let segments = 32usize;
    let y = window_rect.top() + 0.5;
    let seg_w = window_rect.width() / segments as f32;
    for i in 0..segments {
        let mid = (i as f32 + 0.5) / segments as f32;
        let edge_fade = (1.0 - ((mid - 0.25).abs() * 2.2).clamp(0.0, 1.0)).powf(2.0);
        let a = (edge_fade * 110.0).round() as u8;
        if a > 2 {
            let x0 = window_rect.left() + i as f32 * seg_w;
            let x1 = x0 + seg_w + 0.5;
            painter.line_segment(
                [Pos2::new(x0, y), Pos2::new(x1, y)],
                Stroke::new(1.2, Palette::alpha(accent, a)),
            );
        }
    }

    // Crisp neutral graphite outer border.
    painter.rect_stroke(
        window_rect.shrink(0.5),
        CornerRadius::same(10),
        Stroke::new(1.0, Palette::BORDER),
        StrokeKind::Inside,
    );
}

/// Paints a small, refined hardware status LED dot.
pub fn paint_status_dot(painter: &Painter, center: Pos2, color: Color32, pulse_01: f32) {
    let halo_r = 5.4 + pulse_01 * 1.6;
    let halo_a = (36.0 - pulse_01 * 14.0).max(10.0) as u8;
    painter.circle_filled(center, halo_r, Palette::alpha(color, halo_a));
    painter.circle_filled(center, 3.2, color);
}

/// Paints a crisp minimalist battery or wired-USB icon at `origin`.
pub fn paint_battery_glyph(painter: &Painter, origin: Pos2, battery: PadBattery, accent: Color32) {
    let shell_col = Palette::TEXT_SECONDARY;

    if battery == PadBattery::Wired {
        let body = Rect::from_min_size(origin + Vec2::new(1.0, 2.0), Vec2::new(12.5, 8.0));
        painter.rect_stroke(
            body,
            CornerRadius::same(2),
            Stroke::new(1.1, shell_col),
            StrokeKind::Inside,
        );
        let tip = Rect::from_min_size(origin + Vec2::new(13.5, 4.0), Vec2::new(2.3, 4.0));
        painter.rect_filled(tip, CornerRadius::same(1), shell_col);
        let core = Rect::from_min_size(origin + Vec2::new(3.5, 4.5), Vec2::new(7.5, 3.0));
        painter.rect_filled(core, CornerRadius::same(1), accent);
        return;
    }

    let outline = Rect::from_min_size(origin + Vec2::new(0.0, 1.5), Vec2::new(14.5, 9.0));
    painter.rect_stroke(
        outline,
        CornerRadius::same(2),
        Stroke::new(1.1, shell_col),
        StrokeKind::Inside,
    );
    let nub = Rect::from_min_size(origin + Vec2::new(15.0, 4.0), Vec2::new(2.0, 4.0));
    painter.rect_filled(nub, CornerRadius::same(1), shell_col);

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
        _ => accent,
    };

    let inner_max_w: f32 = 10.1;
    let fill_w = (inner_max_w * fill_ratio).max(2.0);
    let fill_rect = Rect::from_min_size(origin + Vec2::new(2.2, 3.7), Vec2::new(fill_w, 4.6));
    painter.rect_filled(fill_rect, CornerRadius::same(1), fill_color);
}
