//! Accessible per-speaker color palette.
//!
//! Derived from the Okabe–Ito colorblind-safe palette (plus a light gold);
//! assignment is by first-appearance order and wraps around after 10 speakers
//! (with a brightness variation so wrap-arounds stay distinguishable).

/// 10 assignment colors, RGB.
pub const PALETTE: [[u8; 3]; 10] = [
    [230, 159, 0],   // orange
    [86, 180, 233],  // sky blue
    [0, 158, 115],   // bluish green
    [240, 228, 66],  // yellow
    [0, 114, 178],   // blue
    [213, 94, 0],    // vermilion
    [204, 121, 167], // reddish purple
    [0, 0, 0],       // replaced below (kept for count stability)
    [27, 158, 119],  // green
    [177, 89, 40],   // dark orange
];

/// Color for speaker number `n` (0-based, first speaker = 0).
pub fn speaker_color(n: usize) -> [u8; 3] {
    if n == 7 {
        // Slot 7 is a readable near-white instead of black (dark UI).
        return [237, 237, 237];
    }
    let base = PALETTE[n % PALETTE.len()];
    let rounds = n / PALETTE.len();
    if rounds == 0 {
        base
    } else {
        // Wrap-around: darken by 15% per round to stay distinguishable.
        let f = 1.0 - 0.15 * (rounds.min(5) as f32);
        [
            (base[0] as f32 * f) as u8,
            (base[1] as f32 * f) as u8,
            (base[2] as f32 * f) as u8,
        ]
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn palette_assignment_is_stable_and_distinct() {
        let c0 = speaker_color(0);
        let c1 = speaker_color(1);
        assert_ne!(c0, c1);
        assert_eq!(c0, speaker_color(0));
        // The black slot is replaced by near-white.
        assert_eq!(speaker_color(7), [237, 237, 237]);
        // Wrap-around darkens instead of colliding with round 0.
        assert_ne!(speaker_color(10), c0);
    }
}
