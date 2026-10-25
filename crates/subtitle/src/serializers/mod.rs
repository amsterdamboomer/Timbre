//! Subtitle serializers. Every cue with a speaker gets the configured
//! prefix pattern baked into its text (FR-5); ASS additionally emits
//! per-speaker styles with distinct colors.

pub mod ass;
pub mod srt;
pub mod vtt;

use crate::model::SubtitleDocument;
use crate::speaker;

/// Render a cue's export text (prefix + text).
pub(crate) fn cue_text(doc: &SubtitleDocument, cue: &crate::model::Cue, pattern: &str) -> String {
    let name = doc.cue_speaker_name(cue);
    speaker::apply_prefix(pattern, name, &cue.text)
}
