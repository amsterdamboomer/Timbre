//! SRT serializer.

use super::cue_text;
use crate::model::SubtitleDocument;
use anyhow::Result;

/// `HH:MM:SS,mmm` — computed from total milliseconds so rounding cannot
/// overflow the ms field (9.9996 → 10,000 ms → 00:00:10,000).
pub fn format_timestamp(t: f64) -> String {
    let total_ms = (t.max(0.0) * 1000.0).round() as u64;
    let (h, m, s, ms) = split_ms(total_ms);
    format!("{h:02}:{m:02}:{s:02},{ms:03}")
}

pub(crate) fn split_ms(total_ms: u64) -> (u64, u64, u64, u64) {
    (
        total_ms / 3_600_000,
        (total_ms / 60_000) % 60,
        (total_ms / 1000) % 60,
        total_ms % 1000,
    )
}

/// Serialize to SRT with the prefix pattern applied to every cued speaker.
pub fn serialize(doc: &SubtitleDocument, prefix_pattern: &str) -> Result<String> {
    let mut out = String::new();
    for (i, cue) in doc.cues.iter().enumerate() {
        let idx = i + 1;
        let text = cue_text(doc, cue, prefix_pattern);
        out.push_str(&format!(
            "{idx}\n{} --> {}\n{}\n\n",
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
    fn numbers_survive_round_trip() {
        // Regressie: een nabewerking buiten Timbre om liet eerder alle getallen weg
        // ("Dialogue 2.0" → "Dialogue", "2007" verdween, "96%" verdween). Getallen zijn
        // deel van de tekst en mogen nooit als cue-index of als "ruis" worden gezien.
        let mut doc = SubtitleDocument::new();
        doc.cues
            .push(Cue::new(1.0, 2.0, "a tool that we call Dialogue 2.0"));
        doc.cues.push(Cue::new(
            3.0,
            4.0,
            "And then in 2007, I became aware of this guy",
        ));
        doc.cues.push(Cue::new(
            5.0,
            6.0,
            "lived from 1862 to 1930, over 100 years",
        ));
        doc.cues.push(Cue::new(
            7.0,
            8.0,
            "Paul has listened to 96% of 10 000 words",
        ));
        let srt = serialize(&doc, "{name}: ").unwrap();
        let back = crate::parsers::srt::parse(&srt).unwrap();
        let texts: Vec<&str> = back.cues.iter().map(|c| c.text.as_str()).collect();
        assert_eq!(texts[0], "a tool that we call Dialogue 2.0");
        assert_eq!(texts[1], "And then in 2007, I became aware of this guy");
        assert_eq!(texts[2], "lived from 1862 to 1930, over 100 years");
        assert_eq!(texts[3], "Paul has listened to 96% of 10 000 words");
    }

    #[test]
    fn timestamp_format() {
        assert_eq!(format_timestamp(3723.5), "01:02:03,500");
        assert_eq!(format_timestamp(0.0), "00:00:00,000");
        assert_eq!(format_timestamp(9.9996), "00:00:10,000");
    }

    #[test]
    fn round_trip() {
        let mut doc = SubtitleDocument::new();
        let mut cue = Cue::new(1.0, 2.5, "Hallo");
        cue.speaker_id = Some("spk_jan".into());
        cue.speaker_name = Some("Jan".into());
        doc.cues.push(cue);
        doc.cues.push(Cue::new(3.0, 4.0, "Plain"));
        let srt = serialize(&doc, "{name}: ").unwrap();
        assert!(srt.contains("Jan: Hallo"));
        assert!(srt.contains("1\n00:00:01,000 --> 00:00:02,500"));
        let back = crate::parsers::srt::parse(&srt).unwrap();
        assert_eq!(back.cues.len(), 2);
        assert_eq!(back.cues[0].text, "Hallo");
        assert_eq!(back.cues[0].speaker_name.as_deref(), Some("Jan"));
    }
}
