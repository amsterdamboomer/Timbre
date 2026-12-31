//! Cue timing utilities: offsets, ordering, active-cue lookup.

use crate::model::Cue;

/// Thresholds for `normalize_cues`.
///
/// Why this exists: ASR output (and some web players) splits a sentence into
/// many micro-cues; when such a file is burned in, cues overlap on screen and
/// fragments flash by. The defaults are conservative — they only touch cues
/// that are clearly too short and overlaps that are technically impossible for
/// a renderer.
#[derive(Debug, Clone, Copy)]
pub struct Hygiene {
    /// Cues shorter than this many seconds are candidates for merging.
    pub merge_shorter_than: f64,
    /// ...but only when the pause to the next cue is at most this (s).
    pub merge_max_gap: f64,
    /// Minimum gap left between two cues when overlaps are resolved (s).
    pub overlap_min_gap: f64,
}

impl Default for Hygiene {
    fn default() -> Self {
        Hygiene {
            merge_shorter_than: 0.8,
            merge_max_gap: 0.35,
            overlap_min_gap: 0.04,
        }
    }
}

/// Sort cues by start time (stable — keeps input order for equal starts).
pub fn sort_cues(cues: &mut [Cue]) {
    cues.sort_by(|a, b| {
        a.start
            .partial_cmp(&b.start)
            .unwrap_or(std::cmp::Ordering::Equal)
    });
}

/// Apply a subtitle offset in milliseconds. Positive = cues appear LATER
/// (shift right on the timeline); negative = earlier (ASSUMPTIONS #12).
pub fn apply_offset(cues: &mut [Cue], offset_ms: i64) {
    let d = offset_ms as f64 / 1000.0;
    for cue in cues.iter_mut() {
        cue.start = (cue.start + d).max(0.0);
        cue.end = (cue.end + d).max(0.0);
        if cue.end < cue.start {
            cue.end = cue.start;
        }
    }
}

/// Cues active at media time `t` (empty slice = none). Scans backwards from
/// the last cue starting before `t`; typical overlaps are tiny.
pub fn active_at(cues: &[Cue], t: f64) -> Vec<&Cue> {
    let mut out = Vec::new();
    for cue in cues.iter().rev() {
        if cue.start > t {
            continue;
        }
        if cue.end >= t {
            out.push(cue);
        }
        // Cues are sorted; once we're more than 10 s before t with no
        // overlap we can stop (long cues are rare but allowed).
        if t - cue.end > 10.0 && cue.end < t {
            break;
        }
    }
    out.reverse();
    out
}

/// Merge a very short cue into the next one when both belong to the same
/// speaker and the pause between them is small. Returns the number of merges.
pub fn merge_short_cues(cues: &mut Vec<Cue>, shorter_than: f64, max_gap: f64) -> usize {
    if cues.len() < 2 {
        return 0;
    }
    let mut merged = 0;
    let mut out: Vec<Cue> = Vec::with_capacity(cues.len());
    for cue in cues.drain(..) {
        match out.last_mut() {
            Some(prev)
                if (prev.end - prev.start) < shorter_than
                    && prev.speaker_id == cue.speaker_id
                    && cue.start - prev.end <= max_gap
                    && cue.start >= prev.start =>
            {
                prev.text = format!("{} {}", prev.text.trim_end(), cue.text.trim_start());
                prev.end = cue.end.max(prev.end);
                prev.confidence = match (prev.confidence, cue.confidence) {
                    (Some(a), Some(b)) => Some(a.min(b)),
                    (a, b) => a.or(b),
                };
                merged += 1;
            }
            _ => out.push(cue),
        }
    }
    *cues = out;
    merged
}

/// Remove overlaps: a cue ends at the latest `min_gap` before the next cue
/// starts. One exception keeps at least 0.2 s of screen time: when the next
/// cue starts less than 0.2 s after this one begins, this cue keeps those
/// 0.2 s and a short overlap remains (it takes a nested cue to get there).
/// Expects cues sorted by start. Returns the number of adjusted cues.
pub fn resolve_overlaps(cues: &mut [Cue], min_gap: f64) -> usize {
    let mut fixed = 0;
    for i in 0..cues.len().saturating_sub(1) {
        let next_start = cues[i + 1].start;
        let limit = (next_start - min_gap).max(cues[i].start + 0.2);
        if cues[i].end > limit {
            cues[i].end = limit;
            fixed += 1;
        }
    }
    fixed
}

/// Housekeeping applied to freshly generated cues before they are written:
/// order, merge micro-fragments, then remove overlaps. Returns
/// `(aantal_merges, aantal_aangepaste_einden)`.
pub fn normalize_cues(cues: &mut Vec<Cue>, hygiene: &Hygiene) -> (usize, usize) {
    sort_cues(cues);
    let merged = merge_short_cues(cues, hygiene.merge_shorter_than, hygiene.merge_max_gap);
    let fixed = resolve_overlaps(cues, hygiene.overlap_min_gap);
    (merged, fixed)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn cues() -> Vec<Cue> {
        vec![
            Cue::new(1.0, 2.0, "one"),
            Cue::new(2.5, 3.5, "two"),
            Cue::new(4.0, 5.0, "three"),
        ]
    }

    #[test]
    fn active_lookup() {
        let c = cues();
        assert!(active_at(&c, 0.5).is_empty());
        assert_eq!(active_at(&c, 1.5).len(), 1);
        assert_eq!(active_at(&c, 1.5)[0].text, "one");
        assert_eq!(active_at(&c, 2.2).len(), 0);
        assert_eq!(active_at(&c, 4.5)[0].text, "three");
    }

    #[test]
    fn offset_shifts_and_clamps() {
        let mut c = cues();
        apply_offset(&mut c, -1500); // -1.5 s
        assert!((c[0].start - 0.0).abs() < 1e-9, "clamped at 0");
        assert!((c[2].start - 2.5).abs() < 1e-9);
        apply_offset(&mut c, 500);
        assert!((c[2].start - 3.0).abs() < 1e-9);
    }

    #[test]
    fn resolve_overlaps_clamps_ends() {
        let mut c = vec![
            Cue::new(0.0, 5.0, "een"),
            Cue::new(4.7, 9.0, "twee"),
            Cue::new(8.5, 12.0, "drie"),
        ];
        let fixed = resolve_overlaps(&mut c, 0.04);
        assert_eq!(fixed, 2);
        assert!((c[0].end - 4.66).abs() < 1e-9);
        assert!((c[1].end - 8.46).abs() < 1e-9);
        for w in c.windows(2) {
            assert!(w[0].end <= w[1].start);
        }
    }

    #[test]
    fn merge_short_fragments_same_speaker() {
        let mut a = Cue::new(1.0, 1.4, "to, for the first time,");
        a.speaker_id = Some("spk_7".into());
        let mut b = Cue::new(1.6, 6.0, "introduce that tool to some people");
        b.speaker_id = Some("spk_7".into());
        let mut c = vec![a, b];
        assert_eq!(merge_short_cues(&mut c, 0.8, 0.35), 1);
        assert_eq!(c.len(), 1);
        assert_eq!(
            c[0].text,
            "to, for the first time, introduce that tool to some people"
        );
        assert!((c[0].end - 6.0).abs() < 1e-9);
    }

    #[test]
    fn merge_skips_other_speaker_and_long_pauses() {
        let mut a = Cue::new(1.0, 1.4, "ja");
        a.speaker_id = Some("spk_1".into());
        let mut b = Cue::new(1.5, 6.0, "nee");
        b.speaker_id = Some("spk_2".into());
        let mut c = vec![a.clone(), b];
        assert_eq!(merge_short_cues(&mut c, 0.8, 0.35), 0);

        let mut d = Cue::new(4.0, 6.0, "later");
        d.speaker_id = Some("spk_1".into());
        let mut e = vec![a, d];
        assert_eq!(
            merge_short_cues(&mut e, 0.8, 0.35),
            0,
            "2 s stilte blijft gescheiden"
        );
    }

    #[test]
    fn normalize_is_order_then_merge_then_overlap() {
        let mut a = Cue::new(0.6, 5.0, "tweede");
        a.speaker_id = Some("spk_1".into());
        let mut b = Cue::new(0.0, 0.4, "kort");
        b.speaker_id = Some("spk_1".into());
        // Omgekeerd invoeren: sorteren moet eerst gebeuren, daarna samenvoegen.
        let mut c = vec![a, b];
        let (merged, fixed) = normalize_cues(&mut c, &Hygiene::default());
        assert_eq!((merged, fixed), (1, 0));
        assert_eq!(c.len(), 1);
        assert_eq!(c[0].text, "kort tweede");
    }

    #[test]
    fn long_pause_is_not_merged() {
        let mut a = Cue::new(0.0, 0.4, "kort");
        a.speaker_id = Some("spk_1".into());
        let mut b = Cue::new(4.0, 9.0, "later");
        b.speaker_id = Some("spk_1".into());
        let mut c = vec![a, b];
        assert_eq!(normalize_cues(&mut c, &Hygiene::default()), (0, 0));
    }

    #[test]
    fn nested_cue_keeps_min_screen_time_over_no_overlap() {
        // The next cue starts 0.1 s after this one begins. Screen time wins
        // over the no-overlap rule: the first cue keeps its 0.2 s, so a short
        // overlap of 0.1 s remains by design (only a nested cue gets here).
        let mut c = vec![
            Cue::new(10.0, 12.0, "lange zin"),
            Cue::new(10.1, 11.0, "tussendoor"),
        ];
        assert_eq!(resolve_overlaps(&mut c, 0.04), 1);
        assert!((c[0].end - 10.2).abs() < 1e-9);
        assert!((c[0].end - c[1].start - 0.1).abs() < 1e-9);
    }

    #[test]
    fn overlap_after_merge_keeps_speakers_apart() {
        // A short interjection overlaps the main speaker's cue: the overlap
        // is removed, but the two cues stay separate because the speakers
        // differ (the colour of the interjection must survive).
        let mut a = Cue::new(10.0, 13.0, "ik ga nu iets uitleggen");
        a.speaker_id = Some("spk_1".into());
        let mut b = Cue::new(12.8, 13.4, "juist");
        b.speaker_id = Some("spk_2".into());
        let mut c = vec![a, b];
        assert_eq!(normalize_cues(&mut c, &Hygiene::default()), (0, 1));
        assert_eq!(c.len(), 2);
        assert!((c[0].end - 12.76).abs() < 1e-9);
        assert_eq!(c[1].speaker_id.as_deref(), Some("spk_2"));
    }

    #[test]
    fn offset_roundtrip_stays_ordered() {
        let mut c = cues();
        apply_offset(&mut c, 10_000);
        for w in c.windows(2) {
            assert!(w[0].start <= w[1].start);
        }
    }
}
