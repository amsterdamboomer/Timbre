//! Subtitle parsers. Each returns a document with speaker prefixes already
//! split into the cue metadata; `lib::parse` then sorts + rebuilds the
//! registry.

pub mod ass;
pub mod srt;
pub mod vtt;

use crate::model::SubtitleDocument;
use crate::speaker;

/// Normalize input: strip UTF-8 BOM, CRLF/CR → LF (QDN read_sub rules,
/// MIGRATION §5).
pub(crate) fn normalize(raw: &str) -> String {
    let raw = raw.strip_prefix('\u{feff}').unwrap_or(raw);
    raw.replace("\r\n", "\n").replace('\r', "\n")
}

/// Strip `<…>` inline tags (SRT/VTT).
pub(crate) fn strip_tags(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut in_tag = false;
    for c in text.chars() {
        match c {
            '<' => in_tag = true,
            '>' => in_tag = false,
            _ if !in_tag => out.push(c),
            _ => {}
        }
    }
    out
}

/// Split a cue text block into (speaker_name, clean_text) when it starts
/// with a recognized prefix.
pub(crate) fn split_speaker(text: &str) -> (Option<String>, String) {
    match speaker::split_prefix(text) {
        Some(s) => (Some(s.name), s.rest),
        None => (None, text.to_string()),
    }
}

/// True when `text` starts with the bracketed prefix style (`[Name]: …`)
/// — used to record the loaded file's house prefix style.
pub(crate) fn is_bracketed_prefix(text: &str) -> bool {
    let t = text.trim_start();
    t.starts_with('[') && speaker::split_prefix(t).is_some()
}

/// Generic document constructor.
pub(crate) fn new_doc() -> SubtitleDocument {
    SubtitleDocument::new()
}

/// Slugify a speaker name into a stable id fragment ("Jan de Vries" →
/// "jan_de_vries").
pub(crate) fn slug(name: &str) -> String {
    let mut out = String::new();
    let mut prev_us = false;
    for c in name.chars() {
        if c.is_alphanumeric() {
            out.push(c.to_ascii_lowercase());
            prev_us = false;
        } else if !prev_us && !out.is_empty() {
            out.push('_');
            prev_us = true;
        }
    }
    let s = out.trim_matches('_').to_string();
    if s.is_empty() {
        "x".into()
    } else {
        s
    }
}
