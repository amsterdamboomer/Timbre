//! WebVTT serializer (QDN convention: header + dot-millisecond stamps,
//! MIGRATION §6).

use super::cue_text;
use crate::model::SubtitleDocument;
use anyhow::Result;

/// `HH:MM:SS.mmm` — same total-ms math as the SRT serializer.
pub fn format_timestamp(t: f64) -> String {
    let total_ms = (t.max(0.0) * 1000.0).round() as u64;
    let (h, m, s, ms) = super::srt::split_ms(total_ms);
    format!("{h:02}:{m:02}:{s:02}.{ms:03}")
}

/// Serialize to WebVTT.
pub fn serialize(doc: &SubtitleDocument, prefix_pattern: &str) -> Result<String> {
    let mut out = String::from("WEBVTT\n\n");
    for cue in &doc.cues {
        let text = cue_text(doc, cue, prefix_pattern);
        out.push_str(&format!(
            "{} --> {}\n{}\n\n",
            format_timestamp(cue.start),
            format_timestamp(cue.end),
            text
        ));
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::Cue;

    #[test]
    fn round_trip() {
        let mut doc = SubtitleDocument::new();
        let mut cue = Cue::new(62.5, 64.0, "hallo");
        cue.speaker_id = Some("spk_rob".into());
        cue.speaker_name = Some("Rob".into());
        doc.cues.push(cue);
        let vtt = serialize(&doc, "[{name}]: ").unwrap();
        assert!(vtt.starts_with("WEBVTT\n\n"));
        assert!(vtt.contains("00:01:02.500 --> 00:01:04.000"));
        assert!(vtt.contains("[Rob]: hallo"));
        let back = crate::parsers::vtt::parse(&vtt).unwrap();
        assert_eq!(back.cues[0].text, "hallo");
        assert_eq!(back.cues[0].speaker_name.as_deref(), Some("Rob"));
    }
}
