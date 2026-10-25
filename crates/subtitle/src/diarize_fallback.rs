//! Gap-heuristic speaker assignment — faithful port of the QDN pipeline's
//! `speakers-vtt.py` `turn` mode (MIGRATION §4).
//!
//! Every inter-cue gap ≥ `gap_s` (default **0.6 s**) starts a new turn;
//! turn parity maps to two alternating speakers. Generic labels
//! `Speaker 1` / `Speaker 2` — the caller reports this fallback mode in the
//! run output (AC-4). No cue merging: every cue keeps its own timing.

use crate::model::{Cue, SubtitleDocument};

pub const DEFAULT_GAP_S: f64 = 0.6;

/// Assign two alternating speakers by gap parity, in place.
/// Returns the two speaker ids created (id[0] = speaks first).
pub fn assign_speakers_by_gaps(doc: &mut SubtitleDocument, gap_s: f64) -> (String, String) {
    assign_speakers_in_cues(&mut doc.cues, gap_s, &mut doc.speakers)
}

/// Core routine (also used directly on cue lists by tests).
fn assign_speakers_in_cues(
    cues: &mut [Cue],
    gap_s: f64,
    speakers: &mut Vec<crate::model::Speaker>,
) -> (String, String) {
    use crate::palette::speaker_color;
    let id0 = format!("spk_{}", speakers.len() + 1);
    let id1 = format!("spk_{}", speakers.len() + 2);
    speakers.push(crate::model::Speaker {
        id: id0.clone(),
        name: format!("Speaker {}", speakers.len() + 1),
        color: speaker_color(speakers.len()),
    });
    speakers.push(crate::model::Speaker {
        id: id1.clone(),
        name: format!("Speaker {}", speakers.len() + 1),
        color: speaker_color(speakers.len()),
    });

    let n = speakers.len();
    let name0 = speakers[n - 2].name.clone();
    let name1 = speakers[n - 1].name.clone();

    let mut turn: u64 = 0;
    let mut prev_end: Option<f64> = None;
    for cue in cues.iter_mut() {
        if let Some(pe) = prev_end {
            if cue.start - pe >= gap_s {
                turn += 1;
            }
        }
        prev_end = Some(cue.end);
        let (id, name) = if turn.is_multiple_of(2) {
            (&id0, &name0)
        } else {
            (&id1, &name1)
        };
        cue.speaker_id = Some(id.clone());
        cue.speaker_name = Some(name.clone());
    }
    (id0, id1)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parity_follows_gaps() {
        // Alternating blocks separated by ≥ 0.6 s gaps.
        let mut doc = SubtitleDocument::new();
        for (s, e) in [(0.0, 1.0), (1.1, 1.9), (3.0, 3.5), (3.6, 4.4), (6.0, 7.0)] {
            doc.cues.push(Cue::new(s, e, "x"));
        }
        let (id0, id1) = assign_speakers_by_gaps(&mut doc, DEFAULT_GAP_S);
        let ids: Vec<&str> = doc
            .cues
            .iter()
            .map(|c| c.speaker_id.as_deref().unwrap())
            .collect();
        // gap after cue2 (1.9→3.0) and cue4 (4.4→6.0): A A B B A
        assert_eq!(
            ids,
            vec![
                id0.as_str(),
                id0.as_str(),
                id1.as_str(),
                id1.as_str(),
                id0.as_str()
            ]
        );
        assert!(doc.cues.iter().all(|c| c.speaker_name.is_some()));
    }

    #[test]
    fn tiny_gaps_keep_one_speaker() {
        let mut doc = SubtitleDocument::new();
        for (s, e) in [(0.0, 1.0), (1.05, 1.9), (1.95, 2.5)] {
            doc.cues.push(Cue::new(s, e, "x"));
        }
        let (id0, _) = assign_speakers_by_gaps(&mut doc, DEFAULT_GAP_S);
        assert!(doc
            .cues
            .iter()
            .all(|c| c.speaker_id.as_deref() == Some(id0.as_str())));
    }
}
