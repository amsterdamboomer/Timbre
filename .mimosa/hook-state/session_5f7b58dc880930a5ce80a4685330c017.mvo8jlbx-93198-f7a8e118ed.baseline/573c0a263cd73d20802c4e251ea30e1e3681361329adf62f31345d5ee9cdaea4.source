//! Cue timing utilities: offsets, ordering, active-cue lookup.

use crate::model::Cue;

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
    fn offset_roundtrip_stays_ordered() {
        let mut c = cues();
        apply_offset(&mut c, 10_000);
        for w in c.windows(2) {
            assert!(w[0].start <= w[1].start);
        }
    }
}
