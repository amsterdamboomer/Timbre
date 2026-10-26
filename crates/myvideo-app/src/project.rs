//! Per-video project file `<videoname>.myvideo.json` (mission §5):
//! speaker id→name mapping, subtitle offset, last playback position.

use anyhow::{Context, Result};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

pub const PROJECT_EXT: &str = "myvideo.json";

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Project {
    pub version: u32,
    pub media_path: PathBuf,
    /// Subtitle offset in milliseconds (positive = later; ASSUMPTIONS #12).
    pub subtitle_offset_ms: i64,
    /// Last playback position in seconds (resume, FR-1).
    pub last_position: f64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub subtitle_path: Option<PathBuf>,
    /// Speaker id → display name (colors live in the subtitle document;
    /// they're palette-stable by first appearance).
    #[serde(default)]
    pub speaker_names: BTreeMap<String, String>,
    /// Speaker id → speaker id (W2): one real person detected as two
    /// speakers (mic change, distance). Applied after `speaker_names` when
    /// a subtitle file is reloaded, so a manual merge survives restarts.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub speaker_merges: BTreeMap<String, String>,
    #[serde(default)]
    pub subtitles_visible: bool,
}

impl Project {
    pub fn for_media(media: &Path) -> Project {
        Project {
            version: 1,
            media_path: media.to_path_buf(),
            subtitle_offset_ms: 0,
            last_position: 0.0,
            subtitle_path: None,
            speaker_names: BTreeMap::new(),
            speaker_merges: BTreeMap::new(),
            subtitles_visible: true,
        }
    }

    /// `<video>.myvideo.json` next to the media file.
    pub fn sidecar_path(media: &Path) -> PathBuf {
        let base = media.with_extension("");
        PathBuf::from(format!("{}.{}", base.display(), PROJECT_EXT))
    }

    pub fn load(media: &Path) -> Option<Project> {
        let path = Self::sidecar_path(media);
        let raw = std::fs::read_to_string(path).ok()?;
        match serde_json::from_str(&raw) {
            Ok(p) => Some(p),
            Err(e) => {
                tracing::warn!("project file unreadable ({e}) — starting fresh");
                None
            }
        }
    }

    pub fn save(&self) -> Result<()> {
        let path = Self::sidecar_path(&self.media_path);
        std::fs::write(&path, serde_json::to_string_pretty(self)?)
            .with_context(|| format!("could not write {}", path.display()))?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sidecar_path_shape() {
        let p = Project::sidecar_path(Path::new("/m/fixture.mp4"));
        assert_eq!(p, PathBuf::from("/m/fixture.myvideo.json"));
    }

    #[test]
    fn round_trip() {
        let dir = tempfile::tempdir().expect("tempdir");
        let media = dir.path().join("v.mp4");
        std::fs::write(&media, b"x").expect("media");
        let mut p = Project::for_media(&media);
        p.subtitle_offset_ms = -500;
        p.last_position = 12.5;
        p.speaker_names.insert("spk_1".into(), "Patrick".into());
        p.speaker_merges.insert("spk_2".into(), "spk_1".into());
        p.subtitle_path = Some(dir.path().join("v.srt"));
        p.save().expect("save");
        let back = Project::load(&media).expect("load");
        assert_eq!(back.subtitle_offset_ms, -500);
        assert_eq!(
            back.speaker_names.get("spk_1").map(String::as_str),
            Some("Patrick")
        );
        assert_eq!(
            back.speaker_merges.get("spk_2").map(String::as_str),
            Some("spk_1")
        );
        assert_eq!(back.last_position, 12.5);
        assert!(back.subtitle_path.is_some());
    }
}
