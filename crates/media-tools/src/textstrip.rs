//! Rasterize subtitle cue texts into transparent RGBA PNG strips for the
//! video maker (session 4, phase B).
//!
//! Why not ffmpeg's `ass`/`drawtext` filters? Homebrew's current ffmpeg
//! (8.x) ships without libass and without freetype, and Linux builds vary —
//! but `scale`/`overlay`/`drawbox` exist everywhere. So the text is
//! rasterized here (ab_glyph, already in the dependency tree via egui) and
//! burned in as per-cue overlay strips; the black readability backing is
//! baked into the strip when the "plate" style is chosen.

use ab_glyph::{point, Font, FontRef, ScaleFont};
use anyhow::{Context, Result};
use std::io::BufWriter;
use std::path::{Path, PathBuf};

/// One rendered cue: straight-alpha RGBA pixels plus its pixel size.
pub struct Strip {
    pub rgba: Vec<u8>,
    pub width: u32,
    pub height: u32,
}

/// Find a usable TTF for subtitle text: `MYVIDEO_FONT` override, then the
/// usual system fonts (macOS Arial, Linux DejaVu).
pub fn find_font() -> Result<PathBuf> {
    let mut tried = Vec::new();
    if let Ok(p) = std::env::var("MYVIDEO_FONT") {
        let p = PathBuf::from(p);
        if p.is_file() {
            return Ok(p);
        }
        tried.push(p.display().to_string());
    }
    let candidates = [
        "/System/Library/Fonts/Supplemental/Arial.ttf", // macOS
        "/Library/Fonts/Arial.ttf",                     // macOS (user-installed)
        "/usr/share/fonts/truetype/dejavu/DejaVuSans.ttf", // Debian/Ubuntu
        "/usr/share/fonts/dejavu/DejaVuSans.ttf",       // Arch
        "/usr/share/fonts/TTF/DejaVuSans.ttf",          // generic
    ];
    for c in candidates {
        let p = PathBuf::from(c);
        if p.is_file() {
            return Ok(p);
        }
        tried.push(c.to_string());
    }
    anyhow::bail!(
        "no usable font found (set MYVIDEO_FONT to a .ttf) — tried: {}",
        tried.join(", ")
    )
}

/// Greedy word-wrap measurements: lines, line height, block size.
struct Layout {
    lines: Vec<(String, f32)>, // text + measured width
    line_h: f32,
    ascent: f32,
    block_w: f32,
}

fn layout(font: &FontRef<'_>, px: f32, text: &str, max_w: f32) -> Layout {
    use ab_glyph::ScaleFont;
    let scaled = font.as_scaled(px);
    let line_h = scaled.ascent() - scaled.descent() + scaled.line_gap();
    let measure = |s: &str| -> f32 {
        let mut w = 0.0f32;
        let mut prev: Option<ab_glyph::GlyphId> = None;
        for c in s.chars() {
            let gid = scaled.glyph_id(c);
            if let Some(p) = prev {
                w += scaled.kern(p, gid);
            }
            w += scaled.h_advance(gid);
            prev = Some(gid);
        }
        w
    };
    let mut lines = Vec::new();
    for paragraph in text.split('\n') {
        let mut current = String::new();
        for word in paragraph.split(' ') {
            let candidate = if current.is_empty() {
                word.to_string()
            } else {
                format!("{current} {word}")
            };
            if current.is_empty() || measure(&candidate) <= max_w {
                current = candidate;
            } else {
                let w = measure(&current);
                lines.push((std::mem::take(&mut current), w));
                current = word.to_string();
            }
        }
        let w = measure(&current);
        lines.push((current, w));
    }
    let block_w = lines.iter().map(|(_, w)| *w).fold(0.0f32, f32::max);
    Layout {
        lines,
        line_h,
        ascent: scaled.ascent(),
        block_w,
    }
}

/// Glyph painter: canvas-agnostic blending context (straight alpha).
struct TextPainter<'a> {
    width: u32,
    font: &'a FontRef<'a>,
    px: f32,
}

impl TextPainter<'_> {
    /// Blend one glyph into the canvas at (x, baseline).
    fn draw(&self, canvas: &mut [u8], c: char, x: f32, baseline: f32, color: [u8; 3]) {
        let glyph = self
            .font
            .glyph_id(c)
            .with_scale_and_position(self.px, point(x, baseline));
        let Some(outlined) = self.font.outline_glyph(glyph) else {
            return; // space / no outline
        };
        let w = self.width;
        let (min_x, min_y) = (
            outlined.px_bounds().min.x as i64,
            outlined.px_bounds().min.y as i64,
        );
        let height = canvas.len() as u32 / (w * 4);
        outlined.draw(|gx: u32, gy: u32, coverage: f32| {
            let (px_x, px_y) = (min_x + gx as i64, min_y + gy as i64);
            if px_x < 0 || px_y < 0 {
                return;
            }
            let (ux, uy) = (px_x as u32, px_y as u32);
            if ux >= w || uy >= height {
                return;
            }
            let idx = ((uy * w + ux) * 4) as usize;
            let a = coverage.clamp(0.0, 1.0);
            for (ch, src) in canvas[idx..idx + 3].iter_mut().zip(color) {
                *ch = (f32::from(src) * a + f32::from(*ch) * (1.0 - a)).round() as u8;
            }
            // Accumulate coverage: max of what landed here is good enough
            // for solid text drawn over itself.
            canvas[idx + 3] = canvas[idx + 3].max((a * 255.0).round() as u8);
        });
    }
}

/// Render one cue to a strip. `plate` bakes an opaque black box behind the
/// text; otherwise the text gets a thin black outline for readability.
/// `max_w` is the wrap width in pixels.
pub fn render_strip(
    font_bytes: &[u8],
    text: &str,
    color: [u8; 3],
    plate: bool,
    font_px: f32,
    max_w: f32,
) -> Result<Strip> {
    let font =
        FontRef::try_from_slice(font_bytes).with_context(|| "could not load the subtitle font")?;
    let layout = layout(&font, font_px, text, max_w);
    if layout.lines.is_empty() {
        return Ok(Strip {
            rgba: Vec::new(),
            width: 0,
            height: 0,
        });
    }
    let pad = if plate {
        (font_px * 0.35).round() as u32
    } else {
        0
    };
    let border = if plate {
        0
    } else {
        font_px.max(12.0) as u32 / 6
    };
    let margin = (pad + border) as usize;
    let width = (layout.block_w.ceil() as u32) + 2 * (pad + border);
    let height = ((layout.line_h * layout.lines.len() as f32).ceil() as u32) + 2 * (pad + border);

    let mut rgba = vec![0u8; (width * height * 4) as usize];
    if plate {
        // Opaque black box behind the whole text block (the "plaatje").
        for y in margin..(height as usize - margin) {
            for x in margin..(width as usize - margin) {
                let idx = (y * width as usize + x) * 4;
                rgba[idx] = 0;
                rgba[idx + 1] = 0;
                rgba[idx + 2] = 0;
                rgba[idx + 3] = 255;
            }
        }
    }

    let block_x = margin as f32;
    let painter = TextPainter {
        width,
        font: &font,
        px: font_px,
    };
    for (i, (line, line_w)) in layout.lines.iter().enumerate() {
        let baseline = margin as f32 + layout.ascent + layout.line_h * i as f32;
        let line_x = block_x + (layout.block_w - line_w) / 2.0;
        let draw_pass = |canvas: &mut [u8], color: [u8; 3], dx: f32, dy: f32| {
            let mut caret = 0.0f32;
            let mut prev: Option<ab_glyph::GlyphId> = None;
            for c in line.chars() {
                let gid = font.glyph_id(c);
                if let Some(p) = prev {
                    caret += font.as_scaled(font_px).kern(p, gid);
                }
                painter.draw(canvas, c, line_x + caret + dx, baseline + dy, color);
                caret += font.as_scaled(font_px).h_advance(gid);
                prev = Some(gid);
            }
        };
        if border > 0 {
            // Cheap outline: the same glyphs in black at 4 offsets.
            for (dx, dy) in [
                (0.0, -(border as f32)),
                (0.0, border as f32),
                (-(border as f32), 0.0),
                (border as f32, 0.0),
            ] {
                draw_pass(&mut rgba, [0, 0, 0], dx, dy);
            }
        }
        draw_pass(&mut rgba, color, 0.0, 0.0);
    }

    Ok(Strip {
        rgba,
        width,
        height,
    })
}

/// Encode a strip as PNG (straight RGBA).
pub fn write_png(path: &Path, strip: &Strip) -> Result<()> {
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir)
            .with_context(|| format!("could not create {}", dir.display()))?;
    }
    let file = std::fs::File::create(path)
        .with_context(|| format!("could not create {}", path.display()))?;
    let mut encoder = png::Encoder::new(BufWriter::new(file), strip.width, strip.height);
    encoder.set_color(png::ColorType::Rgba);
    encoder.set_depth(png::BitDepth::Eight);
    let mut writer = encoder
        .write_header()
        .with_context(|| format!("could not write PNG header to {}", path.display()))?;
    writer
        .write_image_data(&strip.rgba)
        .with_context(|| format!("could not write PNG data to {}", path.display()))?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn font_bytes() -> Vec<u8> {
        let path = find_font().expect("system font present on dev machines");
        std::fs::read(path).expect("read font")
    }

    #[test]
    fn wraps_long_text_into_multiple_lines() {
        let bytes = font_bytes();
        let short = render_strip(&bytes, "hallo", [255, 255, 255], true, 24.0, 400.0).unwrap();
        let long = render_strip(
            &bytes,
            "dit is een veel langere regel die omgebroken moet worden",
            [255, 255, 255],
            true,
            24.0,
            200.0,
        )
        .unwrap();
        assert!(short.height < long.height, "wrap grows the strip height");
        assert!(short.width > 0 && long.width > 0);
    }

    #[test]
    fn plate_strip_is_opaque_black_behind_text() {
        let bytes = font_bytes();
        let strip = render_strip(&bytes, "hallo", [255, 255, 0], true, 24.0, 400.0).unwrap();
        // Middle pixel of the (padded) box must be opaque black.
        let idx = ((strip.height / 2) * strip.width + strip.width / 2) as usize * 4;
        assert_eq!(strip.rgba[idx + 3], 255, "opaque");
        assert_eq!(&strip.rgba[idx..idx + 3], &[0, 0, 0], "black box");
    }

    #[test]
    fn png_round_trip_has_the_right_dimensions() {
        let bytes = font_bytes();
        let dir = tempfile::tempdir().unwrap();
        let strip = render_strip(&bytes, "test", [255, 255, 255], false, 24.0, 400.0).unwrap();
        let path = dir.path().join("s.png");
        write_png(&path, &strip).unwrap();
        let file = std::fs::File::open(&path).unwrap();
        let decoder = png::Decoder::new(file);
        let reader = decoder.read_info().unwrap();
        assert_eq!(reader.info().width, strip.width);
        assert_eq!(reader.info().height, strip.height);
    }
}
