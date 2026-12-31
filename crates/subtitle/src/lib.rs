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
pub use timing::{
    active_at, apply_offset, merge_short_cues, normalize_cues, resolve_overlaps, sort_cues, Hygiene,
};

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
    // A document parsed from a file remembers the house prefix style; the
    // round-trip (persist_loaded_subtitle, Save as) honours it so a cue
    // edit does not rewrite the file's own spelling ([Name]: vs Name:).
    // An explicit non-prefix pattern (no {name}) is never overridden.
    let pattern = match doc.loaded_bracketed {
        Some(true) if prefix_pattern.contains("{name}") => "[{name}]: ",
        _ => prefix_pattern,
    };
    match format {
        SubtitleFormat::Srt => serializers::srt::serialize(doc, pattern),
        SubtitleFormat::Vtt => serializers::vtt::serialize(doc, pattern),
        SubtitleFormat::Ass => serializers::ass::serialize(doc, pattern, None, false),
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

#[cfg(test)]
mod tests {
    use super::*;

    /// The loaded file's house prefix style survives the round-trip: even
    /// with the default plain pattern, a saved-back document keeps the
    /// `[Name]:` spelling it was loaded with.
    #[test]
    fn save_back_reapplies_the_loaded_bracket_style() {
        let raw = "1\n00:00:10,000 --> 00:00:12,000\n[Rob]: homo-automation\n";
        let doc = parse(SubtitleFormat::Srt, raw).expect("parse");
        assert_eq!(doc.loaded_bracketed, Some(true));
        let saved = save(&doc, SubtitleFormat::Srt, "{name}: ").expect("save");
        assert!(saved.contains("[Rob]: homo-automation"), "got: {saved}");
    }

    /// A plain-style file is no surprise either: the configured pattern
    /// (`{name}: `) applies, and round-trips to plain.
    #[test]
    fn save_back_keeps_the_plain_style_for_plain_files() {
        let raw = "1\n00:00:10,000 --> 00:00:12,000\nRob: homo-automation\n";
        let doc = parse(SubtitleFormat::Srt, raw).expect("parse");
        assert_eq!(doc.loaded_bracketed, Some(false));
        let saved = save(&doc, SubtitleFormat::Srt, "{name}: ").expect("save");
        assert!(saved.contains("Rob: homo-automation"), "got: {saved}");
        assert!(!saved.contains("[Rob]:"), "got: {saved}");
    }
}
