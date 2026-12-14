//! Automated real framebuffer PNG capture helper (`--screenshot <path>`).
//!
//! Uses `egui 0.38`'s `Context::request_screenshot` callback to save a genuine
//! rendered frame of the compiled application for README documentation and
//! visual inspection.

use std::fs::{self, File};
use std::io::BufWriter;
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use egui::{ColorImage, Context, ViewportCommand};

/// Drives deterministic screenshot capture after a short warmup so fonts and
/// initial layout have settled.
pub struct ScreenshotHelper {
    target: PathBuf,
    frames_seen: u32,
    requested: bool,
    done: Arc<AtomicBool>,
}

impl ScreenshotHelper {
    /// Creates a helper that will write the captured PNG to `target`.
    #[must_use]
    pub fn new(target: PathBuf) -> Self {
        Self {
            target,
            frames_seen: 0,
            requested: false,
            done: Arc::new(AtomicBool::new(false)),
        }
    }

    /// Call once per frame at the end of `App::ui`. Closes the viewport cleanly
    /// once the PNG has been written to disk.
    pub fn tick(&mut self, ctx: &Context) {
        if self.done.load(Ordering::Acquire) {
            ctx.send_viewport_cmd(ViewportCommand::Close);
            return;
        }

        self.frames_seen += 1;
        if self.frames_seen >= 6 && !self.requested {
            self.requested = true;
            let target = self.target.clone();
            let done = Arc::clone(&self.done);
            let ctx_clone = ctx.clone();

            ctx.request_screenshot(move |image: Arc<ColorImage>| {
                let _ = save_color_image_png(&target, &image);
                done.store(true, Ordering::Release);
                ctx_clone.request_repaint();
            });
        }

        ctx.request_repaint();
    }
}

fn save_color_image_png(path: &PathBuf, image: &ColorImage) -> std::io::Result<()> {
    if let Some(parent) = path.parent()
        && !parent.as_os_str().is_empty()
    {
        fs::create_dir_all(parent)?;
    }

    let [w, h] = image.resolution();
    let file = File::create(path)?;
    let writer = BufWriter::new(file);
    let mut encoder = png::Encoder::new(writer, w as u32, h as u32);
    encoder.set_color(png::ColorType::Rgba);
    encoder.set_depth(png::BitDepth::Eight);

    let mut png_writer = encoder
        .write_header()
        .map_err(|e| std::io::Error::other(e.to_string()))?;

    let mut rgba = Vec::with_capacity(w * h * 4);
    for px in image.pixels() {
        let [r, g, b, a] = px.to_srgba_unmultiplied();
        rgba.extend_from_slice(&[r, g, b, a]);
    }
    png_writer
        .write_image_data(&rgba)
        .map_err(|e| std::io::Error::other(e.to_string()))?;
    Ok(())
}
