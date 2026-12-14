//! Shared procedural vector gamepad artwork (4x supersampled SDF).
//!
//! Used by `controller-starter-core` (tray icons), `controller-starter-ui`
//! (window emblems), and `build.rs` scripts (`app.ico` generation) so every
//! surface renders the exact same sleek emerald-accented gamepad mark.

use std::fs;
use std::io;
use std::path::Path;

/// Visual color theme for the gamepad mark.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum IconTheme {
    /// Active session / primary app icon: vibrant Xbox emerald green.
    Active,
    /// Armed and waiting: cool sage-slate.
    Waiting,
    /// Suspended or paused: warm amber.
    Suspended,
}

#[derive(Clone, Copy)]
struct Rgba {
    r: f32,
    g: f32,
    b: f32,
    a: f32,
}

impl Rgba {
    const TRANSPARENT: Self = Self {
        r: 0.0,
        g: 0.0,
        b: 0.0,
        a: 0.0,
    };

    const fn from_rgb(r: u8, g: u8, b: u8) -> Self {
        Self {
            r: r as f32 / 255.0,
            g: g as f32 / 255.0,
            b: b as f32 / 255.0,
            a: 1.0,
        }
    }

    fn lerp(self, other: Self, t: f32) -> Self {
        let t = t.clamp(0.0, 1.0);
        Self {
            r: self.r + (other.r - self.r) * t,
            g: self.g + (other.g - self.g) * t,
            b: self.b + (other.b - self.b) * t,
            a: self.a + (other.a - self.a) * t,
        }
    }

    fn over(src: Self, dst: Self) -> Self {
        let out_a = src.a + dst.a * (1.0 - src.a);
        if out_a <= 1e-6 {
            return Self::TRANSPARENT;
        }
        Self {
            r: (src.r * src.a + dst.r * dst.a * (1.0 - src.a)) / out_a,
            g: (src.g * src.a + dst.g * dst.a * (1.0 - src.a)) / out_a,
            b: (src.b * src.a + dst.b * dst.a * (1.0 - src.a)) / out_a,
            a: out_a,
        }
    }
}

fn smin(a: f32, b: f32, k: f32) -> f32 {
    let h = (k - (a - b).abs()).max(0.0) / k;
    a.min(b) - h * h * k * 0.25
}

fn sd_circle(px: f32, py: f32, cx: f32, cy: f32, r: f32) -> f32 {
    ((px - cx).powi(2) + (py - cy).powi(2)).sqrt() - r
}

fn sd_rounded_box(px: f32, py: f32, cx: f32, cy: f32, hx: f32, hy: f32, r: f32) -> f32 {
    let qx = (px - cx).abs() - hx + r;
    let qy = (py - cy).abs() - hy + r;
    let outside = (qx.max(0.0).powi(2) + qy.max(0.0).powi(2)).sqrt();
    let inside = qx.max(qy).min(0.0);
    outside + inside - r
}

fn sd_capsule(px: f32, py: f32, ax: f32, ay: f32, bx: f32, by: f32, r: f32) -> f32 {
    let pax = px - ax;
    let pay = py - ay;
    let bax = bx - ax;
    let bay = by - ay;
    let denom = (bax * bax + bay * bay).max(1e-6);
    let h = ((pax * bax + pay * bay) / denom).clamp(0.0, 1.0);
    ((pax - bax * h).powi(2) + (pay - bay * h).powi(2)).sqrt() - r
}

fn smoothstep(edge0: f32, edge1: f32, x: f32) -> f32 {
    let t = ((x - edge0) / (edge1 - edge0)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// Evaluates the ergonomic modern gamepad silhouette in normalized `[-1, 1]` coordinates.
fn sd_gamepad_body(x: f32, y: f32) -> f32 {
    // Symmetric around x = 0 for a crisp, balanced emblem.
    let sx = x.abs();

    // Central horizontal bridge.
    let bridge = sd_rounded_box(sx, y, 0.0, -0.08, 0.56, 0.31, 0.22);
    // Upper shoulder curve.
    let shoulder = sd_circle(sx, y, 0.44, -0.10, 0.34);
    // Angled ergonomic grip handle.
    let grip = sd_capsule(sx, y, 0.48, -0.02, 0.67, 0.46, 0.215);

    let body = smin(smin(bridge, shoulder, 0.14), grip, 0.14);

    // Subtle bottom arch cutout between the two grips so the silhouette reads instantly.
    let arch = sd_circle(sx, y, 0.0, 0.68, 0.46);
    body.max(-arch)
}

fn sample_pixel(x: f32, y: f32, theme: IconTheme, pixel_size: f32) -> Rgba {
    let (body_top, body_bottom, rim, accent, cutout) = match theme {
        IconTheme::Active => (
            Rgba::from_rgb(56, 206, 128), // refined hardware jade highlight
            Rgba::from_rgb(24, 146, 82),  // deep matte emerald
            Rgba::from_rgb(176, 240, 206),
            Rgba::from_rgb(240, 252, 246),
            Rgba::from_rgb(16, 20, 22),
        ),
        IconTheme::Waiting => (
            Rgba::from_rgb(154, 174, 164),
            Rgba::from_rgb(98, 118, 108),
            Rgba::from_rgb(212, 226, 218),
            Rgba::from_rgb(228, 240, 234),
            Rgba::from_rgb(18, 24, 21),
        ),
        IconTheme::Suspended => (
            Rgba::from_rgb(251, 191, 36),
            Rgba::from_rgb(217, 119, 6),
            Rgba::from_rgb(254, 243, 199),
            Rgba::from_rgb(255, 251, 235),
            Rgba::from_rgb(28, 20, 10),
        ),
    };

    let aa = (pixel_size * 1.15).max(0.008);
    let d_body = sd_gamepad_body(x, y);
    let body_alpha = 1.0 - smoothstep(-aa, aa, d_body);
    if body_alpha <= 0.001 {
        return Rgba::TRANSPARENT;
    }

    // Soft vertical gradient + subtle top specular highlight.
    let grad_t = ((y + 0.45) / 1.05).clamp(0.0, 1.0);
    let mut color = body_top.lerp(body_bottom, grad_t);
    let rim_mask = smoothstep(-0.08, -0.015, d_body) * smoothstep(0.15, -0.40, y);
    color = color.lerp(rim, rim_mask * 0.28);
    color.a = body_alpha;

    // Left D-pad (crisp carved cross).
    let dpad_h = sd_rounded_box(x, y, -0.43, -0.04, 0.16, 0.055, 0.025);
    let dpad_v = sd_rounded_box(x, y, -0.43, -0.04, 0.055, 0.16, 0.025);
    let d_dpad = dpad_h.min(dpad_v);
    let dpad_cov = 1.0 - smoothstep(-aa, aa, d_dpad);

    // Right ABXY cluster (two crisp diagonal buttons for 16px legibility + subtle pair).
    let b_top = sd_circle(x, y, 0.43, -0.15, 0.068);
    let b_bottom = sd_circle(x, y, 0.43, 0.07, 0.068);
    let b_left = sd_circle(x, y, 0.32, -0.04, 0.068);
    let b_right = sd_circle(x, y, 0.54, -0.04, 0.068);
    let d_buttons = b_top.min(b_bottom).min(b_left).min(b_right);
    let btn_cov = 1.0 - smoothstep(-aa, aa, d_buttons);

    let detail_cov = dpad_cov.max(btn_cov) * body_alpha;
    if detail_cov > 0.001 {
        let overlay = Rgba {
            a: detail_cov * 0.92,
            ..cutout
        };
        color = Rgba::over(overlay, color);
    }

    // Central glowing guide emblem ring (Xbox-inspired jewel).
    let d_ring_outer = sd_circle(x, y, 0.0, -0.15, 0.105);
    let d_ring_inner = sd_circle(x, y, 0.0, -0.15, 0.052);
    let d_ring = d_ring_outer.max(-d_ring_inner);
    let ring_cov = (1.0 - smoothstep(-aa, aa, d_ring)) * body_alpha;
    if ring_cov > 0.001 {
        let ring = Rgba {
            a: ring_cov * 0.94,
            ..accent
        };
        color = Rgba::over(ring, color);
    }

    color
}

/// Renders the vector gamepad mark into a `size × size` straight RGBA byte buffer.
#[must_use]
pub fn render_gamepad_rgba(size: u32, theme: IconTheme) -> Vec<u8> {
    let size = size.max(1);
    let mut out = vec![0u8; (size * size * 4) as usize];
    let inv_size = 2.0 / size as f32;

    // 4x4 supersampling for razor-sharp edges at every icon resolution.
    const SS: usize = 4;
    const OFFSETS: [f32; SS] = [0.125, 0.375, 0.625, 0.875];
    const INV_SAMPLES: f32 = 1.0 / (SS * SS) as f32;

    for py in 0..size {
        for px in 0..size {
            let mut acc_r = 0.0f32;
            let mut acc_g = 0.0f32;
            let mut acc_b = 0.0f32;
            let mut acc_a = 0.0f32;

            for &oy in &OFFSETS {
                let ny = ((py as f32 + oy) * inv_size - 1.0) * 1.08;
                for &ox in &OFFSETS {
                    let nx = ((px as f32 + ox) * inv_size - 1.0) * 1.08;
                    let c = sample_pixel(nx, ny, theme, inv_size);
                    // Accumulate premultiplied RGB to avoid dark edge fringing.
                    acc_r += c.r * c.a;
                    acc_g += c.g * c.a;
                    acc_b += c.b * c.a;
                    acc_a += c.a;
                }
            }

            let a = (acc_a * INV_SAMPLES).clamp(0.0, 1.0);
            let idx = ((py * size + px) * 4) as usize;
            if a > 1e-5 {
                let r = ((acc_r * INV_SAMPLES) / a).clamp(0.0, 1.0);
                let g = ((acc_g * INV_SAMPLES) / a).clamp(0.0, 1.0);
                let b = ((acc_b * INV_SAMPLES) / a).clamp(0.0, 1.0);
                out[idx] = (r * 255.0).round() as u8;
                out[idx + 1] = (g * 255.0).round() as u8;
                out[idx + 2] = (b * 255.0).round() as u8;
                out[idx + 3] = (a * 255.0).round() as u8;
            }
        }
    }

    out
}

fn encode_dib_entry(rgba: &[u8], size: u32) -> Vec<u8> {
    let width = size as i32;
    let height = size as i32;
    let pixel_bytes = (size * size * 4) as usize;
    let mask_row_bytes = (size.div_ceil(32) * 4) as usize;
    let mask_bytes = mask_row_bytes * size as usize;

    let mut buf = Vec::with_capacity(40 + pixel_bytes + mask_bytes);
    buf.extend_from_slice(&40u32.to_le_bytes()); // biSize
    buf.extend_from_slice(&width.to_le_bytes()); // biWidth
    buf.extend_from_slice(&(height * 2).to_le_bytes()); // biHeight (color + AND mask)
    buf.extend_from_slice(&1u16.to_le_bytes()); // biPlanes
    buf.extend_from_slice(&32u16.to_le_bytes()); // biBitCount
    buf.extend_from_slice(&0u32.to_le_bytes()); // BI_RGB
    buf.extend_from_slice(&(pixel_bytes as u32).to_le_bytes()); // biSizeImage
    buf.extend_from_slice(&0i32.to_le_bytes());
    buf.extend_from_slice(&0i32.to_le_bytes());
    buf.extend_from_slice(&0u32.to_le_bytes());
    buf.extend_from_slice(&0u32.to_le_bytes());

    // Bottom-up 32bpp BGRA rows.
    for y in (0..size).rev() {
        for x in 0..size {
            let idx = ((y * size + x) * 4) as usize;
            buf.push(rgba[idx + 2]); // B
            buf.push(rgba[idx + 1]); // G
            buf.push(rgba[idx]); // R
            buf.push(rgba[idx + 3]); // A
        }
    }

    // All-zero AND mask (alpha channel carries full transparency).
    buf.resize(buf.len() + mask_bytes, 0);
    buf
}

fn encode_png_entry(rgba: &[u8], size: u32) -> Vec<u8> {
    let mut buf = Vec::new();
    let mut encoder = png::Encoder::new(&mut buf, size, size);
    encoder.set_color(png::ColorType::Rgba);
    encoder.set_depth(png::BitDepth::Eight);
    if let Ok(mut writer) = encoder.write_header() {
        let _ = writer.write_image_data(rgba);
    }
    buf
}

/// Encodes a Windows multi-resolution `.ico` file (`16..128` as DIB, `256` as PNG).
#[must_use]
pub fn encode_ico_bytes(theme: IconTheme) -> Vec<u8> {
    const SIZES: [u32; 7] = [16, 24, 32, 48, 64, 128, 256];
    let mut entries: Vec<(u32, Vec<u8>)> = Vec::with_capacity(SIZES.len());

    for size in SIZES {
        let rgba = render_gamepad_rgba(size, theme);
        let data = if size >= 256 {
            encode_png_entry(&rgba, size)
        } else {
            encode_dib_entry(&rgba, size)
        };
        entries.push((size, data));
    }

    let header_len = 6 + 16 * entries.len();
    let total_payload: usize = entries.iter().map(|(_, d)| d.len()).sum();
    let mut out = Vec::with_capacity(header_len + total_payload);

    // ICONDIR
    out.extend_from_slice(&0u16.to_le_bytes()); // reserved
    out.extend_from_slice(&1u16.to_le_bytes()); // type = icon
    out.extend_from_slice(&(entries.len() as u16).to_le_bytes());

    let mut offset = header_len as u32;
    for (size, data) in &entries {
        let dim = if *size >= 256 { 0u8 } else { *size as u8 };
        out.push(dim); // width
        out.push(dim); // height
        out.push(0); // palette
        out.push(0); // reserved
        out.extend_from_slice(&1u16.to_le_bytes()); // planes
        out.extend_from_slice(&32u16.to_le_bytes()); // bpp
        out.extend_from_slice(&(data.len() as u32).to_le_bytes());
        out.extend_from_slice(&offset.to_le_bytes());
        offset += data.len() as u32;
    }

    for (_, data) in &entries {
        out.extend_from_slice(data);
    }

    out
}

/// Writes the multi-resolution `.ico` file to `path`.
pub fn write_ico_file(path: &Path, theme: IconTheme) -> io::Result<()> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)?;
    }
    fs::write(path, encode_ico_bytes(theme))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn encodes_valid_multi_resolution_ico() {
        let bytes = encode_ico_bytes(IconTheme::Active);
        assert!(bytes.len() > 10_000);
        // ICONDIR header: reserved=0, type=1, count=7
        assert_eq!(&bytes[0..6], &[0, 0, 1, 0, 7, 0]);
        // Center pixel of 64x64 render must be opaque green-ish.
        let rgba = render_gamepad_rgba(64, IconTheme::Active);
        let center_idx = ((30 * 64 + 32) * 4) as usize;
        assert!(rgba[center_idx + 3] > 200);
        assert!(rgba[center_idx + 1] > rgba[center_idx]);
    }
}
