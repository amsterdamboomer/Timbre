//! App settings (FR-7), persisted under the platform data dir (macOS:
//! `~/Library/Application Support/MyVideo/settings.json`, Linux: XDG data
//! dir) with 0600 permissions — the HF token lives here (ASSUMPTIONS #4).

use anyhow::{Context, Result};
use serde::{Deserialize, Serialize};
use std::path::PathBuf;

pub const DEFAULT_PREFIX_PATTERN: &str = "{name}: ";
pub const ALT_PREFIX_PATTERN: &str = "[{name}]: ";

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Settings {
    /// Sidecar ASR model tag (tiny/small/medium/large-v3).
    pub model: String,
    /// ISO 639-1 or "" for auto-detect.
    pub language: String,
    /// Hugging Face token (gated pyannote diarization models). Never logged.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub hf_token: String,
    /// Cue prefix pattern, `{name}` placeholder.
    pub prefix_pattern: String,
    /// Subtitle font size in points for the overlay.
    pub subtitle_font_size: f32,
    /// Run diarization when generating.
    pub diarize: bool,
    /// Folder that contains `sidecar/transcribe.py` — lets an installed app
    /// (AppImage/.app) find the generation sidecar without the dev checkout.
    /// Unset = the compile-time workspace walk-up is used.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sidecar_root: Option<PathBuf>,
    /// Recently opened media paths (FR-6), most recent first.
    #[serde(default)]
    pub recent: Vec<PathBuf>,
}

impl Default for Settings {
    fn default() -> Self {
        Settings {
            model: "large-v3".into(),
            language: String::new(),
            hf_token: String::new(),
            prefix_pattern: DEFAULT_PREFIX_PATTERN.into(),
            subtitle_font_size: 22.0,
            diarize: true,
            sidecar_root: None,
            recent: Vec::new(),
        }
    }
}

impl Settings {
    pub fn path() -> Result<PathBuf> {
        let dir = dirs::data_local_dir()
            .map(|d| d.join("MyVideo"))
            .context("could not determine the local data directory")?;
        Ok(dir.join("settings.json"))
    }

    pub fn load() -> Settings {
        match Self::path().and_then(|p| Ok(std::fs::read_to_string(p)?)) {
            Ok(raw) => serde_json::from_str(&raw).unwrap_or_else(|e| {
                tracing::warn!("settings unreadable ({e}); using defaults");
                Settings::default()
            }),
            Err(e) => {
                tracing::info!("no settings yet ({e}); using defaults");
                Settings::default()
            }
        }
    }

    pub fn save(&self) -> Result<()> {
        let path = Self::path()?;
        if let Some(dir) = path.parent() {
            std::fs::create_dir_all(dir)
                .with_context(|| format!("could not create {}", dir.display()))?;
        }
        std::fs::write(&path, serde_json::to_string_pretty(self)?)
            .with_context(|| format!("could not write {}", path.display()))?;
        // 0600: contains the HF token.
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let _ = std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o600));
        }
        Ok(())
    }

    pub fn push_recent(&mut self, path: &std::path::Path) {
        self.recent.retain(|p| p != path);
        self.recent.insert(0, path.to_path_buf());
        self.recent.truncate(10);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn defaults_are_sane() {
        let s = Settings::default();
        assert_eq!(s.prefix_pattern, "{name}: ");
        assert!(s.diarize);
        assert_eq!(s.model, "large-v3");
    }

    #[test]
    fn round_trip_json() {
        let mut s = Settings {
            hf_token: "hf_secret".into(),
            ..Default::default()
        };
        s.push_recent(std::path::Path::new("/tmp/a.mp4"));
        s.push_recent(std::path::Path::new("/tmp/b.mp4"));
        s.push_recent(std::path::Path::new("/tmp/a.mp4")); // dedup to front
        let json = serde_json::to_string(&s).unwrap();
        let back: Settings = serde_json::from_str(&json).unwrap();
        assert_eq!(back.hf_token, "hf_secret");
        assert_eq!(back.recent.len(), 2);
        assert_eq!(back.recent[0], std::path::Path::new("/tmp/a.mp4"));
    }

    #[test]
    fn secret_not_serialized_when_empty() {
        let s = Settings::default();
        let json = serde_json::to_string(&s).unwrap();
        assert!(!json.contains("hf_token"));
    }

    #[test]
    fn sidecar_root_optional_in_json() {
        let s = Settings::default();
        assert!(!serde_json::to_string(&s).unwrap().contains("sidecar_root"));
        let s = Settings {
            sidecar_root: Some(std::path::PathBuf::from("/opt/myvideo")),
            ..Default::default()
        };
        let back: Settings = serde_json::from_str(&serde_json::to_string(&s).unwrap()).unwrap();
        assert_eq!(
            back.sidecar_root.as_deref(),
            Some(std::path::Path::new("/opt/myvideo"))
        );
    }
}
