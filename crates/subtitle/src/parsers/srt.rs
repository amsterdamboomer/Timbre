//! SRT parser (rules ported from QDN `speakers-vtt.py` read_sub, MIGRATION §5).

use super::{is_bracketed_prefix, new_doc, normalize, slug, split_speaker, strip_tags};
use crate::model::{Cue, SubtitleDocument};
use anyhow::{bail, Result};

/// Parse `HH:MM:SS,mmm` (comma or dot, hours required by spec but tolerated
/// without). Returns seconds.
pub fn parse_timestamp(s: &str) -> Option<f64> {
    let s = s.trim().replace(',', ".");
    let parts: Vec<&str> = s.split(':').collect();
    let (h, m, sec) = match parts.len() {
        3 => (parts[0], parts[1], parts[2]),
        2 => ("0", parts[0], parts[1]),
        1 => ("0", "0", parts[0]),
        _ => return None,
    };
    let h: f64 = h.parse().ok()?;
    let m: f64 = m.parse().ok()?;
    let sec: f64 = sec.parse().ok()?;
    if !(0.0..60.0).contains(&sec) {
        return None;
    }
    Some(h * 3600.0 + m * 60.0 + sec)
}

/// Parse SRT text into a document.
pub fn parse(raw: &str) -> Result<SubtitleDocument> {
    let text = normalize(raw);
    let mut doc = new_doc();
    let mut bracketed = false;
    for block in text.split("\n\n") {
        let lines: Vec<&str> = block
            .lines()
            .map(str::trim)
            .filter(|l| !l.is_empty())
            .collect();
        if lines.is_empty() {
            continue;
        }
        // Skip SRT index line (pure number) when followed by a timing line.
        let start_idx = if lines.len() > 1 && lines[0].chars().all(|c| c.is_ascii_digit()) {
            1
        } else {
            0
        };
        let timing = lines.get(start_idx).copied().unwrap_or_default();
        let Some((a, b)) = timing.split_once("-->") else {
            continue; // not a cue block ( stray text ) — skip like the QDN parser
        };
        let (Some(start), Some(end)) = (parse_timestamp(a), parse_timestamp(b)) else {
            bail!("invalid SRT timestamps: {timing:?}");
        };
        let body = lines[start_idx + 1..].join("\n");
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

    const SAMPLE: &str = "1\n00:00:01,000 --> 00:00:02,500\n[Jan]: Hallo wereld\n\n2\n00:00:03,000 --> 00:00:04,000\nWelcome back\nsecond line\n\n";

    #[test]
    fn parses_sample_with_speaker() {
        let doc = parse(SAMPLE).unwrap();
        assert_eq!(doc.cues.len(), 2);
        assert_eq!(doc.cues[0].text, "Hallo wereld");
        assert_eq!(doc.cues[0].speaker_name.as_deref(), Some("Jan"));
        assert_eq!(doc.cues[1].text, "Welcome back\nsecond line");
        assert!((doc.cues[0].start - 1.0).abs() < 1e-9);
        assert!((doc.cues[0].end - 2.5).abs() < 1e-9);
    }

    #[test]
    fn tolerates_bom_crlf_dot_ms_and_missing_index() {
        let raw = "\u{feff}00:00:01.000 --> 00:00:02.000\r\nJust text\r\n\r\n";
        let doc = parse(raw).unwrap();
        assert_eq!(doc.cues.len(), 1);
        assert_eq!(doc.cues[0].text, "Just text");
    }

    #[test]
    fn strips_inline_tags() {
        let raw = "1\n00:00:01,000 --> 00:00:02,000\n<i>Styled</i> text\n\n";
        let doc = parse(raw).unwrap();
        assert_eq!(doc.cues[0].text, "Styled text");
    }

    #[test]
    fn timestamp_edges() {
        assert_eq!(parse_timestamp("01:02:03,500"), Some(3723.5));
        assert_eq!(parse_timestamp("02:03.500"), Some(123.5));
        assert_eq!(parse_timestamp("99:99:99,999"), None);
    }
}
