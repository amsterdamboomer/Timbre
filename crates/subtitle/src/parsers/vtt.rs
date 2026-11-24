//! WebVTT parser.

use super::{is_bracketed_prefix, new_doc, normalize, slug, split_speaker, strip_tags};
use crate::model::{Cue, SubtitleDocument};
use anyhow::{bail, Result};

/// Parse a VTT timestamp: `HH:MM:SS.mmm` or `MM:SS.mmm`.
pub fn parse_timestamp(s: &str) -> Option<f64> {
    let s = s.trim();
    // Reject cue settings that ride along on the timestamp token.
    let s = s.split_whitespace().next()?;
    let normalized = s.trim_end_matches('s').replace(',', ".");
    let parts: Vec<&str> = normalized.split(':').collect();
    let (h, m, sec) = match parts.len() {
        3 => (parts[0], parts[1], parts[2]),
        2 => ("0", parts[0], parts[1]),
        _ => return None,
    };
    let h: f64 = h.parse().ok()?;
    let m: f64 = m.parse().ok()?;
    let sec: f64 = sec.parse().ok()?;
    if !(0.0..60.0).contains(&sec) || !(0.0..60.0).contains(&m) {
        return None;
    }
    Some(h * 3600.0 + m * 60.0 + sec)
}

/// Parse WebVTT text into a document. `WEBVTT` header, `NOTE` and `STYLE`
/// blocks are skipped.
pub fn parse(raw: &str) -> Result<SubtitleDocument> {
    let text = normalize(raw);
    let mut doc = new_doc();
    let mut bracketed = false;
    for block in text.split("\n\n") {
        let lines: Vec<&str> = block.lines().collect();
        let first = lines.first().copied().unwrap_or_default().trim();
        if first.is_empty()
            || first.starts_with("WEBVTT")
            || first.starts_with("NOTE")
            || first.starts_with("STYLE")
            || first.starts_with("REGION")
        {
            continue;
        }
        // Optional cue id line before the timing line.
        let timing_idx = lines
            .iter()
            .position(|l| l.contains("-->"))
            .unwrap_or(usize::MAX);
        if timing_idx == usize::MAX {
            continue;
        }
        let timing = lines[timing_idx];
        let Some((a, b)) = timing.split_once("-->") else {
            continue;
        };
        let (Some(start), Some(end)) = (parse_timestamp(a), parse_timestamp(b)) else {
            bail!("invalid WebVTT timestamps: {timing:?}");
        };
        let body = lines[timing_idx + 1..].join("\n");
        let body = strip_tags(&body).trim().to_string();
        if body.is_empty() {
            continue;
        }
        let (speaker_name, text) = split_speaker(&body);
        if speaker_name.is_some() && is_bracketed_prefix(&body) {
            bracketed = true;
        }
        let mut cue = Cue::new(start, end, text);
        if let Some(name) = speaker_name {
            cue.speaker_id = Some(format!("spk_{}", slug(&name)));
            cue.speaker_name = Some(name);
        }
        doc.cues.push(cue);
    }
    doc.loaded_bracketed = Some(bracketed);
    Ok(doc)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_basic_vtt() {
        let raw = "WEBVTT\n\n00:01.000 --> 00:02.500\nRob: hallo\n\n00:00:04.000 --> 00:00:05.000 position:50%\n[line 2]\n";
        let doc = parse(raw).unwrap();
        assert_eq!(doc.cues.len(), 2);
        assert_eq!(doc.cues[0].speaker_name.as_deref(), Some("Rob"));
        assert_eq!(doc.cues[0].text, "hallo");
        assert_eq!(doc.cues[1].text, "[line 2]");
    }

    #[test]
    fn skips_note_and_style_blocks() {
        let raw = "WEBVTT\n\nSTYLE\n::cue { color: red }\n\nNOTE this is a comment\n\n00:00:01.000 --> 00:00:02.000\ntext\n";
        let doc = parse(raw).unwrap();
        assert_eq!(doc.cues.len(), 1);
    }

    #[test]
    fn timestamps() {
        assert_eq!(parse_timestamp("00:01:02.500"), Some(62.5));
        assert_eq!(parse_timestamp("01:02.500"), Some(62.5));
        assert_eq!(parse_timestamp("01:02.500 position:50%"), Some(62.5));
        assert_eq!(parse_timestamp("00:61:00.000"), None);
    }
}
