//! Subtitle crate for MyVideo.
//!
//! - Parsers/serializers for SRT, WebVTT and ASS/SSA (round-trip safe).
//! - Speaker metadata model (mission §5): cue = start/end/text/speaker_id/
//!   speaker_name/confidence, plus a speaker registry with per-speaker colors.
//! - Prefix-pattern injection for rendering and export.
//! - Cue timing utilities (offset, active-cue lookup).
//! - Gap-heuristic diarization fallback ported from the QDN pipeline
//!   (`speakers-vtt.py`, MIGRATION §4).

pub mod diarize_fallback;
pub mod model;
pub mod palette;
pub mod parsers;
pub mod serializers;
pub mod speaker;
pub mod timing;

pub use diarize_fallback::assign_speakers_by_gaps;
pub use model::{Cue, Speaker, SubtitleDocument};
pub use palette::{speaker_color, PALETTE};
pub use timing::{active_at, apply_offset, sort_cues};

use anyhow::Result;
use std::path::Path;

/// Detected subtitle format.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SubtitleFormat {
    Srt,
    Vtt,
    Ass,
}

impl SubtitleFormat {
    /// Guess from the file extension (case-insensitive).
    pub fn from_extension(ext: &str) -> Option<Self> {
        match ext.to_ascii_lowercase().as_str() {
            "srt" => Some(Self::Srt),
            "vtt" => Some(Self::Vtt),
            "ass" | "ssa" => Some(Self::Ass),
            _ => None,
        }
    }
}

/// Parse a subtitle file into a document: cues (with speaker prefixes
/// detected into the registry) + any ASS-derived speaker colors.
pub fn load(path: &Path) -> Result<SubtitleDocument> {
    let ext = path
        .extension()
        .and_then(|e| e.to_str())
        .ok_or_else(|| anyhow::anyhow!("subtitle file has no extension: {}", path.display()))?;
    let format = SubtitleFormat::from_extension(ext)
        .ok_or_else(|| anyhow::anyhow!("unsupported subtitle format: .{ext}"))?;
    let raw = std::fs::read_to_string(path)
        .map_err(|e| anyhow::anyhow!("could not read {}: {e}", path.display()))?;
    parse(format, &raw)
}

/// Parse subtitle text of a known format.
pub fn parse(format: SubtitleFormat, raw: &str) -> Result<SubtitleDocument> {
    let mut doc = match format {
        SubtitleFormat::Srt => parsers::srt::parse(raw)?,
        SubtitleFormat::Vtt => parsers::vtt::parse(raw)?,
        SubtitleFormat::Ass => parsers::ass::parse(raw)?,
    };
    sort_cues(&mut doc.cues);
    doc.rebuild_registry_from_cues();
    Ok(doc)
}

/// Serialize a document to a format, applying the prefix pattern
/// (e.g. `{name}: ` or `[{name}]: `) to every cue that has a speaker.
pub fn save(
    doc: &SubtitleDocument,
    format: SubtitleFormat,
    prefix_pattern: &str,
) -> Result<String> {
    match format {
        SubtitleFormat::Srt => serializers::srt::serialize(doc, prefix_pattern),
        SubtitleFormat::Vtt => serializers::vtt::serialize(doc, prefix_pattern),
        SubtitleFormat::Ass => serializers::ass::serialize(doc, prefix_pattern, None, false),
    }
}

/// ASS for the video maker: subtitles burned onto a composed background,
/// with an opaque black box behind every line (`plate`) so the text stays
/// readable on busy backgrounds.
pub fn serialize_ass_plate(
    doc: &SubtitleDocument,
    prefix_pattern: &str,
    resolution: (u32, u32),
) -> Result<String> {
    serializers::ass::serialize(doc, prefix_pattern, Some(resolution), true)
}

/// ASS for burn-in at a given resolution with a chosen backing: `plate`
/// draws an opaque black box per line (BorderStyle=3); otherwise the text
/// gets the classic outline (a banner band, if wanted, is drawn by ffmpeg).
pub fn serialize_ass_sized(
    doc: &SubtitleDocument,
    prefix_pattern: &str,
    resolution: (u32, u32),
    plate: bool,
) -> Result<String> {
    serializers::ass::serialize(doc, prefix_pattern, Some(resolution), plate)
}

/// Write a serialized document to a path.
pub fn save_to_file(
    doc: &SubtitleDocument,
    format: SubtitleFormat,
    prefix_pattern: &str,
    path: &Path,
) -> Result<()> {
    let text = save(doc, format, prefix_pattern)?;
    std::fs::write(path, text)
        .map_err(|e| anyhow::anyhow!("could not write {}: {e}", path.display()))?;
    Ok(())
}

/// Render a cue's display text with the configured prefix pattern.
pub fn render_cue_text(cue: &Cue, pattern: &str) -> String {
    speaker::apply_prefix(pattern, cue.speaker_name.as_deref(), &cue.text)
}
