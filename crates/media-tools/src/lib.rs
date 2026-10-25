//! ffmpeg/ffprobe wrappers for MyVideo.
//!
//! The flag sets are ported from the QDN publishing pipeline
//! (`~/QDN-Auto/QDN-Publishing-Tools/media-pipeline-ipfs.sh`) — see
//! `docs/MIGRATION.md` for provenance of each parameter choice.
//!
//! All processes are started with a **literal** program name plus
//! [`locate::augmented_path`] — no shell, no dynamically-built executable.

pub mod locate;
pub mod probe;

pub use locate::{
    augmented_path, ffmpeg, ffprobe, require_ffmpeg, require_ffprobe, set_ffmpeg, set_ffprobe,
    which, LocateError,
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

#[cfg(test)]
mod tests {
    use super::*;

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
}
