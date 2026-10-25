//! ffprobe wrapper — typed media metadata.

use crate::locate;
use anyhow::{Context, Result};
use serde::Deserialize;
use std::path::Path;
use std::process::Command;

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "snake_case")]
pub struct StreamInfo {
    pub index: u32,
    #[serde(default)]
    pub codec_name: Option<String>,
    #[serde(rename = "codec_type")]
    pub codec_type: String,
    #[serde(default)]
    pub width: Option<u32>,
    #[serde(default)]
    pub height: Option<u32>,
    #[serde(default)]
    pub sample_rate: Option<String>,
    #[serde(default)]
    pub channels: Option<u32>,
    #[serde(default)]
    pub avg_frame_rate: Option<String>,
    #[serde(default)]
    pub r_frame_rate: Option<String>,
    #[serde(default)]
    pub duration: Option<String>,
    #[serde(default)]
    pub tags: std::collections::HashMap<String, String>,
}

#[derive(Debug, Clone, Default, Deserialize)]
pub struct FormatInfo {
    #[serde(default)]
    pub duration: Option<String>,
    #[serde(default)]
    pub format_name: Option<String>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct ProbeOutput {
    #[serde(default)]
    pub streams: Vec<StreamInfo>,
    #[serde(default)]
    pub format: FormatInfo,
}

/// Normalized view of a media file used by the player and the UI.
#[derive(Debug, Clone)]
pub struct MediaInfo {
    pub duration: f64,
    pub has_video: bool,
    pub has_audio: bool,
    pub width: u32,
    pub height: u32,
    /// Frames per second (0.0 when unknown / no video).
    pub fps: f64,
    pub video_codec: Option<String>,
    pub audio_codec: Option<String>,
    pub format_name: Option<String>,
    pub streams: Vec<StreamInfo>,
}

/// Parse an ffmpeg rational like "30000/1001" or "25".
fn parse_rational(s: &str) -> Option<f64> {
    let mut parts = s.splitn(2, '/');
    let num: f64 = parts.next()?.trim().parse().ok()?;
    let den: f64 = match parts.next() {
        Some(d) => d.trim().parse().ok()?,
        None => 1.0,
    };
    if den == 0.0 {
        return None;
    }
    Some(num / den)
}

/// Probe a media file with ffprobe (JSON output).
pub fn probe(path: &Path) -> Result<MediaInfo> {
    locate::require_ffprobe()?;
    let out = Command::new("ffprobe")
        .env("PATH", locate::augmented_path())
        .arg("-v")
        .arg("error")
        .arg("-print_format")
        .arg("json")
        .arg("-show_format")
        .arg("-show_streams")
        .arg(path)
        .output()
        .with_context(|| format!("failed to run ffprobe on {}", path.display()))?;
    if !out.status.success() {
        let stderr = String::from_utf8_lossy(&out.stderr);
        anyhow::bail!("ffprobe failed for {}: {}", path.display(), stderr.trim());
    }
    let parsed: ProbeOutput =
        serde_json::from_slice(&out.stdout).context("could not parse ffprobe JSON output")?;
    Ok(MediaInfo::from_probe(parsed))
}

impl MediaInfo {
    fn from_probe(p: ProbeOutput) -> Self {
        let video = p.streams.iter().find(|s| s.codec_type == "video");
        let audio = p.streams.iter().find(|s| s.codec_type == "audio");
        let fps = video
            .and_then(|v| {
                let r = v
                    .avg_frame_rate
                    .as_deref()
                    .and_then(parse_rational)
                    .or_else(|| v.r_frame_rate.as_deref().and_then(parse_rational))
                    .unwrap_or(0.0);
                (r > 0.0 && r < 1000.0).then_some(r)
            })
            .unwrap_or(0.0);
        let duration = p
            .format
            .duration
            .as_deref()
            .and_then(|d| d.parse::<f64>().ok())
            .or_else(|| {
                p.streams
                    .iter()
                    .filter_map(|s| s.duration.as_deref().and_then(|d| d.parse::<f64>().ok()))
                    .fold(None::<f64>, |acc, d| Some(acc.map_or(d, |a: f64| a.max(d))))
            })
            .unwrap_or(0.0);
        MediaInfo {
            duration,
            has_video: video.is_some(),
            has_audio: audio.is_some(),
            width: video.and_then(|v| v.width).unwrap_or(0),
            height: video.and_then(|v| v.height).unwrap_or(0),
            fps,
            video_codec: video.and_then(|v| v.codec_name.clone()),
            audio_codec: audio.and_then(|a| a.codec_name.clone()),
            format_name: p.format.format_name,
            streams: p.streams,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rational_parsing() {
        assert_eq!(parse_rational("30000/1001"), Some(30000.0 / 1001.0));
        assert_eq!(parse_rational("25"), Some(25.0));
        assert_eq!(parse_rational("0/0"), None);
        assert_eq!(parse_rational("bogus"), None);
    }

    #[test]
    fn probe_json_parses() {
        let json = r#"{
          "streams": [
            {"index":0,"codec_name":"h264","codec_type":"video","width":1280,"height":720,
             "avg_frame_rate":"25/1","duration":"120.0"},
            {"index":1,"codec_name":"aac","codec_type":"audio","sample_rate":"48000","channels":2}
          ],
          "format":{"duration":"120.023","format_name":"mov,mp4,m4a,3gp,3g2,mj2"}
        }"#;
        let p: ProbeOutput = serde_json::from_str(json).unwrap();
        let info = MediaInfo::from_probe(p);
        assert!(info.has_video && info.has_audio);
        assert_eq!((info.width, info.height), (1280, 720));
        assert_eq!(info.fps, 25.0);
        assert!((info.duration - 120.023).abs() < 1e-9);
        assert_eq!(info.video_codec.as_deref(), Some("h264"));
    }
}
