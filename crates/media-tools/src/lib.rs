//! ffmpeg/ffprobe wrappers for MyVideo.
//!
//! The flag sets are ported from the QDN publishing pipeline
//! (`~/QDN-Auto/QDN-Publishing-Tools/media-pipeline-ipfs.sh`) — see
//! `docs/MIGRATION.md` for provenance of each parameter choice.
//!
//! All processes are started with a **literal** program name plus
//! [`locate::augmented_path`] — no shell, no dynamically-built executable.

pub mod burn;
pub mod locate;
pub mod probe;
pub mod render;
pub mod textstrip;

pub use locate::{
    augmented_path, ffmpeg, ffprobe, filter_complex_script_option, require_ffmpeg, require_ffprobe,
    set_ffmpeg, set_ffprobe, which, LocateError,
};
pub use probe::{MediaInfo, StreamInfo};

use anyhow::{Context, Result};
use std::path::Path;
use std::process::Command;

/// Extract the audio track as a 16 kHz mono PCM WAV — the canonical ASR
/// input format (QDN pipeline, MIGRATION §1):
/// `ffmpeg -i IN -vn -ar 16000 -ac 1 -f wav -c:a pcm_s16le`.
pub fn extract_audio_16k_mono(input: &Path, output: &Path) -> Result<()> {
    locate::require_ffmpeg()?;
    let status = Command::new("ffmpeg")
        .env("PATH", locate::augmented_path())
        .arg("-i")
        .arg(input)
        .arg("-vn")
        .arg("-ar")
        .arg("16000")
        .arg("-ac")
        .arg("1")
        .arg("-f")
        .arg("wav")
        .arg("-c:a")
        .arg("pcm_s16le")
        .arg(output)
        .arg("-y")
        .arg("-loglevel")
        .arg("error")
        .status()
        .with_context(|| format!("could not start ffmpeg for {}", input.display()))?;
    if !status.success() {
        anyhow::bail!(
            "ffmpeg audio extraction failed (exit {:?}) for {}",
            status.code(),
            input.display()
        );
    }
    // QDN validation pattern (MIGRATION §2): reject empty/unreadable output.
    validate_media_file(output, "audio extraction")?;
    Ok(())
}

/// Sanity-check a produced media file: exists, non-empty, and probe-able.
pub fn validate_media_file(path: &Path, what: &str) -> Result<()> {
    let meta = std::fs::metadata(path)
        .with_context(|| format!("{what}: output missing: {}", path.display()))?;
    if meta.len() == 0 {
        anyhow::bail!("{what}: ffmpeg produced a 0-byte file: {}", path.display());
    }
    // A successful probe of any stream proves the file is valid media.
    let info = probe::probe(path)?;
    if info.streams.is_empty() {
        anyhow::bail!("{what}: no streams found in {}", path.display());
    }
    Ok(())
}

/// Grab a single frame at `at` seconds as PNG.
pub fn thumbnail(input: &Path, at: f64, output: &Path) -> Result<()> {
    locate::require_ffmpeg()?;
    let status = Command::new("ffmpeg")
        .env("PATH", locate::augmented_path())
        .arg("-ss")
        .arg(format!("{:.3}", at.max(0.0)))
        .arg("-i")
        .arg(input)
        .arg("-frames:v")
        .arg("1")
        .arg("-update")
        .arg("1")
        .arg(output)
        .arg("-y")
        .arg("-loglevel")
        .arg("error")
        .status()
        .with_context(|| format!("could not start ffmpeg for {}", input.display()))?;
    if !status.success() {
        anyhow::bail!("thumbnail extraction failed for {}", input.display());
    }
    validate_media_file(output, "thumbnail")?;
    Ok(())
}

/// Peak-amplitude waveform: `buckets` values (0.0–1.0) sampled across the
/// audio track, computed by ffmpeg's `showwavespic` → raw data. Cheap and
/// good enough for a scrub-bar preview (FR-6 polish).
pub fn waveform_peaks(input: &Path, buckets: usize) -> Result<Vec<f32>> {
    if buckets == 0 {
        return Ok(Vec::new());
    }
    locate::require_ffmpeg()?;
    // 16-bit mono s16le stream → we downsample in Rust; 8 kHz keeps it small.
    let out = Command::new("ffmpeg")
        .env("PATH", locate::augmented_path())
        .arg("-i")
        .arg(input)
        .arg("-vn")
        .arg("-ac")
        .arg("1")
        .arg("-ar")
        .arg("8000")
        .arg("-f")
        .arg("s16le")
        .arg("-")
        .output()
        .with_context(|| format!("could not run ffmpeg for waveform of {}", input.display()))?;
    if !out.status.success() {
        anyhow::bail!("waveform extraction failed for {}", input.display());
    }
    let bytes = out.stdout;
    let samples: Vec<i16> = (0..bytes.len() / 2)
        .map(|i| i16::from_le_bytes([bytes[2 * i], bytes[2 * i + 1]]))
        .collect();
    if samples.is_empty() {
        return Ok(vec![0.0; buckets]);
    }
    let per = (samples.len() as f64 / buckets as f64).ceil() as usize;
    let mut peaks = Vec::with_capacity(buckets);
    for b in 0..buckets {
        let lo = b * per;
        let hi = ((b + 1) * per).min(samples.len());
        let peak = if lo >= hi {
            0.0
        } else {
            samples[lo..hi]
                .iter()
                .map(|s| s.unsigned_abs() as f64 / 32_768.0)
                .fold(0.0_f64, f64::max)
        };
        peaks.push(peak as f32);
    }
    Ok(peaks)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tiny_media(dir: &std::path::Path) -> std::path::PathBuf {
        let out = dir.join("tiny.mp4");
        let status = Command::new("ffmpeg")
            .env("PATH", locate::augmented_path())
            .arg("-hide_banner")
            .arg("-loglevel")
            .arg("error")
            .arg("-f")
            .arg("lavfi")
            .arg("-i")
            .arg("testsrc2=duration=1:size=320x180:rate=25")
            .arg("-f")
            .arg("lavfi")
            .arg("-i")
            .arg("sine=frequency=600:duration=1")
            .arg("-c:v")
            .arg("libx264")
            .arg("-pix_fmt")
            .arg("yuv420p")
            .arg("-c:a")
            .arg("aac")
            .arg("-shortest")
            .arg(&out)
            .arg("-y")
            .status()
            .expect("ffmpeg should start");
        assert!(status.success());
        out
    }

    #[test]
    fn ffmpeg_is_locatable_on_this_machine() {
        // Dev machines have ffmpeg via Homebrew; skip when absent (CI).
        if locate::which("ffmpeg").is_none() {
            eprintln!("skipping: ffmpeg not installed");
            return;
        }
        assert!(ffmpeg().is_ok());
        assert!(ffprobe().is_ok());
    }

    #[test]
    fn extract_audio_produces_16k_mono_wav() {
        if locate::which("ffmpeg").is_none() {
            eprintln!("skipping: ffmpeg not installed");
            return;
        }
        let dir = tempfile::tempdir().expect("tempdir");
        let media = tiny_media(dir.path());
        let wav = dir.path().join("out.wav");
        extract_audio_16k_mono(&media, &wav).expect("extraction");
        let info = probe::probe(&wav).expect("probe wav");
        let audio = info
            .streams
            .iter()
            .find(|s| s.codec_type == "audio")
            .expect("audio stream");
        assert_eq!(audio.sample_rate.as_deref(), Some("16000"));
        assert_eq!(audio.channels, Some(1));
        assert_eq!(audio.codec_name.as_deref(), Some("pcm_s16le"));
    }

    #[test]
    fn waveform_peaks_shape() {
        if locate::which("ffmpeg").is_none() {
            eprintln!("skipping: ffmpeg not installed");
            return;
        }
        let dir = tempfile::tempdir().expect("tempdir");
        let media = tiny_media(dir.path());
        let peaks = waveform_peaks(&media, 50).expect("waveform");
        assert_eq!(peaks.len(), 50);
        assert!(peaks.iter().all(|p| (0.0..=1.0).contains(p)));
        assert!(peaks.iter().any(|p| *p > 0.1), "sine tone must show peaks");
    }

    #[test]
    fn thumbnail_writes_png() {
        if locate::which("ffmpeg").is_none() {
            eprintln!("skipping: ffmpeg not installed");
            return;
        }
        let dir = tempfile::tempdir().expect("tempdir");
        let media = tiny_media(dir.path());
        let png = dir.path().join("thumb.png");
        thumbnail(&media, 0.5, &png).expect("thumbnail");
        assert!(png.exists() && png.metadata().map(|m| m.len() > 0).unwrap_or(false));
    }
}
