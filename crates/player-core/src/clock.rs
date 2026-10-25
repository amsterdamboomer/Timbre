//! Master clock resolution.

use crate::Shared;
use std::sync::atomic::Ordering;

/// Compose an `atempo` filter chain covering 0.25×–4× (each atempo instance
/// supports 0.5–2.0; wider ranges chain multiplicatively).
pub fn atempo_chain(speed: f64) -> String {
    let mut speed = speed.clamp(0.25, 4.0);
    let mut parts: Vec<String> = Vec::new();
    while speed < 0.5 - f64::EPSILON {
        parts.push("atempo=0.5000".into());
        speed *= 2.0;
    }
    while speed > 2.0 + f64::EPSILON {
        parts.push("atempo=2.0000".into());
        speed /= 2.0;
    }
    parts.push(format!("atempo={speed:.4}"));
    parts.join(",")
}

/// Current media position in seconds.
pub fn position(shared: &Shared) -> f64 {
    if !shared.info.has_audio {
        // Video-only: clock advanced as frames are displayed.
        return *shared.video_pos.lock().expect("video pos lock");
    }
    if shared.audio_ok.load(Ordering::Relaxed) {
        return shared.position_audio();
    }
    // Wall-clock fallback (no audio device): anchor-based.
    let base = *shared.base_pos.lock().expect("base lock");
    let anchor = *shared.wall_anchor.lock().expect("anchor lock");
    let speed = shared.speed();
    let pos = match anchor {
        Some(t0) if shared.playing.load(Ordering::Relaxed) => {
            base + t0.elapsed().as_secs_f64() * speed
        }
        _ => base,
    };
    pos.min(shared.info.duration)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn atempo_covers_the_full_range() {
        for s in [0.25, 0.3, 0.5, 0.75, 1.0, 1.5, 2.0, 3.0, 4.0] {
            let chain = atempo_chain(s);
            let product: f64 = chain
                .split(',')
                .map(|p| {
                    p.trim_start_matches("atempo=")
                        .parse::<f64>()
                        .expect("valid factor")
                })
                .product();
            assert!(
                (product - s).abs() < 1e-3,
                "chain {chain} for {s} multiplies to {product}"
            );
        }
    }
}
