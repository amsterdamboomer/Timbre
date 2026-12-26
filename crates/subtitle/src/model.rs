//! Core subtitle data model (mission §5: versioned, serde).

use crate::palette;
use serde::{Deserialize, Serialize};

/// One subtitle cue. `speaker_name` is denormalized from the registry so the
/// mission-specified JSON shape `{start, end, text, speaker_id, speaker_name,
/// confidence}` is emitted directly; renames resync it.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Cue {
    /// Start time in seconds.
    pub start: f64,
    /// End time in seconds.
    pub end: f64,
    /// Cue text without speaker prefix, plain (no markup).
    pub text: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub speaker_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub speaker_name: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub confidence: Option<f64>,
}

impl Cue {
    pub fn new(start: f64, end: f64, text: impl Into<String>) -> Self {
        Cue {
            start,
            end,
            text: text.into(),
            speaker_id: None,
            speaker_name: None,
            confidence: None,
        }
    }
}

/// A named speaker with a stable color.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Speaker {
    /// Stable identifier (e.g. `spk_0`, pyannote `SPEAKER_00`, or a slug of
    /// the imported name).
    pub id: String,
    /// Display name (default `Speaker N`); renamed by the user (AC-5).
    pub name: String,
    /// RGB color; palette-assigned, overridable from ASS styles (FR-3).
    pub color: [u8; 3],
}

/// A full subtitle document: cues + speaker registry + optional
/// ASS-imported style colors (speaker name → color).
#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct SubtitleDocument {
    /// Schema version of this document (starts at 1).
    pub version: u32,
    pub cues: Vec<Cue>,
    #[serde(default)]
    pub speakers: Vec<Speaker>,
    /// Colors imported from ASS styles (win over the palette).
    #[serde(default, skip_serializing_if = "std::collections::HashMap::is_empty")]
    pub ass_style_colors: std::collections::HashMap<String, [u8; 3]>,
    /// Whether the file this document was parsed from uses the bracketed
    /// prefix style (`[Name]: `) — `None` = generated, not loaded. `save`
    /// honours the loaded house style so a cue edit does not rewrite the
    /// file's own prefix spelling (`[Name]:` vs `Name:`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub loaded_bracketed: Option<bool>,
}

impl SubtitleDocument {
    pub fn new() -> Self {
        Self {
            version: 1,
            ..Default::default()
        }
    }

    /// Ensure a speaker exists (by id) with a palette color; returns its id.
    pub fn ensure_speaker(&mut self, id: &str, fallback_name: &str) -> String {
        if let Some(existing) = self.speakers.iter().find(|s| s.id == id) {
            return existing.id.clone();
        }
        let color = palette::speaker_color(self.speakers.len());
        self.speakers.push(Speaker {
            id: id.to_string(),
            name: fallback_name.to_string(),
            color,
        });
        id.to_string()
    }

    /// Next generic speaker ("Speaker N", N = 1-based).
    pub fn add_generic_speaker(&mut self) -> String {
        let n = self.speakers.len() + 1;
        let id = format!("spk_{n}");
        let color = palette::speaker_color(self.speakers.len());
        self.speakers.push(Speaker {
            id: id.clone(),
            name: format!("Speaker {n}"),
            color,
        });
        id
    }

    /// Rename a speaker and resync every cue's denormalized name (AC-5).
    pub fn rename_speaker(&mut self, id: &str, new_name: &str) {
        let trimmed = new_name.trim();
        if trimmed.is_empty() {
            return;
        }
        if let Some(sp) = self.speakers.iter_mut().find(|s| s.id == id) {
            sp.name = trimmed.to_string();
        }
        let name = trimmed.to_string();
        for cue in &mut self.cues {
            if cue.speaker_id.as_deref() == Some(id) {
                cue.speaker_name = Some(name.clone());
            }
        }
    }

    /// Reassign one cue to a speaker (manual correction — overlapping speech
    /// sometimes lands in the wrong voice's cue). Resyncs the denormalized
    /// cue name so colors and prefixes follow immediately.
    pub fn set_cue_speaker(&mut self, cue_index: usize, speaker_id: &str) -> anyhow::Result<()> {
        let speaker = self
            .speakers
            .iter()
            .find(|s| s.id == speaker_id)
            .ok_or_else(|| anyhow::anyhow!("unknown speaker {speaker_id}"))?
            .clone();
        let cue = self
            .cues
            .get_mut(cue_index)
            .ok_or_else(|| anyhow::anyhow!("cue index {cue_index} out of range"))?;
        cue.speaker_id = Some(speaker.id.clone());
        cue.speaker_name = Some(speaker.name.clone());
        Ok(())
    }

    /// Rebuild the registry from cue speaker metadata (used after parsing).
    /// Speakers are registered in first-appearance order so palette colors
    /// stay stable; unknown names get generic labels.
    pub fn rebuild_registry_from_cues(&mut self) {
        let mut seen: Vec<(String, String)> = Vec::new();
        for cue in &self.cues {
            if let (Some(id), Some(name)) = (&cue.speaker_id, &cue.speaker_name) {
                if !seen.iter().any(|(sid, _)| sid == id) {
                    seen.push((id.clone(), name.clone()));
                }
            }
        }
        let mut speakers = Vec::new();
        for (i, (id, name)) in seen.iter().enumerate() {
            let color = self
                .ass_style_colors
                .get(name)
                .copied()
                .unwrap_or_else(|| palette::speaker_color(i));
            speakers.push(Speaker {
                id: id.clone(),
                name: name.clone(),
                color,
            });
        }
        self.speakers = speakers;
    }

    /// Merge `source_id` into `target_id` (W2): one real person detected as
    /// two speakers. Every cue of the source becomes the target's; the
    /// source disappears from the registry so the target's color wins
    /// everywhere. Returns an error for unknown ids or source == target.
    pub fn merge_speakers(&mut self, source_id: &str, target_id: &str) -> anyhow::Result<()> {
        if source_id == target_id {
            anyhow::bail!("cannot merge a speaker into itself");
        }
        let target = self
            .speakers
            .iter()
            .find(|s| s.id == target_id)
            .ok_or_else(|| anyhow::anyhow!("unknown speaker {target_id}"))?
            .clone();
        if !self.speakers.iter().any(|s| s.id == source_id) {
            anyhow::bail!("unknown speaker {source_id}");
        }
        for cue in &mut self.cues {
            if cue.speaker_id.as_deref() == Some(source_id) {
                cue.speaker_id = Some(target_id.to_string());
                cue.speaker_name = Some(target.name.clone());
            }
        }
        self.speakers.retain(|s| s.id != source_id);
        Ok(())
    }

    /// Effective color for a cue's speaker (ASS style wins, FR-3).
    pub fn cue_color(&self, cue: &Cue) -> [u8; 3] {
        if let Some(id) = &cue.speaker_id {
            if let Some(sp) = self.speakers.iter().find(|s| s.id == *id) {
                if let Some(name) = &cue.speaker_name {
                    if let Some(ass) = self.ass_style_colors.get(name) {
                        return *ass;
                    }
                }
                return sp.color;
            }
        }
        palette::speaker_color(0)
    }

    /// Speaker display name for a cue (from the cue itself or the registry).
    pub fn cue_speaker_name<'a>(&'a self, cue: &'a Cue) -> Option<&'a str> {
        if let Some(name) = cue.speaker_name.as_deref() {
            return Some(name);
        }
        let id = cue.speaker_id.as_deref()?;
        let speaker = self.speakers.iter().find(|s| s.id == id)?;
        Some(speaker.name.as_str())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rename_updates_all_cues() {
        let mut doc = SubtitleDocument::new();
        let id = doc.add_generic_speaker();
        for i in 0..3 {
            let mut cue = Cue::new(i as f64, i as f64 + 1.0, "hi");
            cue.speaker_id = Some(id.clone());
            cue.speaker_name = Some("Speaker 1".into());
            doc.cues.push(cue);
        }
        doc.rename_speaker(&id, "Patrick");
        assert!(doc
            .cues
            .iter()
            .all(|c| c.speaker_name.as_deref() == Some("Patrick")));
        assert_eq!(doc.speakers[0].name, "Patrick");
    }

    #[test]
    fn json_shape_matches_mission_spec() {
        let cue = Cue {
            start: 1.0,
            end: 2.5,
            text: "Hello".into(),
            speaker_id: Some("spk_1".into()),
            speaker_name: Some("Jan".into()),
            confidence: Some(0.9),
        };
        let json = serde_json::to_value(&cue).unwrap();
        assert_eq!(json["speaker_id"], "spk_1");
        assert_eq!(json["speaker_name"], "Jan");
        assert_eq!(json["confidence"], 0.9);
    }

    #[test]
    fn merge_moves_cues_and_unifies_color() {
        let mut doc = SubtitleDocument::new();
        let rob = doc.ensure_speaker("SPEAKER_00", "Rob");
        let extra = doc.ensure_speaker("SPEAKER_01", "Speaker 2");
        for (sid, n) in [(rob.clone(), 2), (extra.clone(), 1)] {
            for i in 0..n {
                let mut cue = Cue::new(i as f64, i as f64 + 1.0, "hi");
                cue.speaker_id = Some(sid.clone());
                cue.speaker_name = Some(if sid == rob { "Rob" } else { "Speaker 2" }.into());
                doc.cues.push(cue);
            }
        }
        let rob_color = doc.cue_color(&doc.cues[0]);

        doc.merge_speakers(&extra, &rob).expect("merge");

        // All cues now belong to the target with its name…
        assert!(doc
            .cues
            .iter()
            .all(|c| c.speaker_id.as_deref() == Some(rob.as_str())
                && c.speaker_name.as_deref() == Some("Rob")));
        // …the source vanished from the registry…
        assert!(doc.speakers.iter().all(|s| s.id != extra));
        assert_eq!(doc.speakers.len(), 1);
        // …and the color is the target's everywhere.
        assert!(doc.cues.iter().all(|c| doc.cue_color(c) == rob_color));

        // Bad merges are rejected without changing anything.
        assert!(doc.merge_speakers(&rob, &rob).is_err());
        assert!(doc.merge_speakers("nope", &rob).is_err());
        assert_eq!(doc.speakers.len(), 1);
    }

    #[test]
    fn set_cue_speaker_reassigns_one_cue() {
        let mut doc = SubtitleDocument::new();
        let a = doc.ensure_speaker("SPEAKER_00", "Josh");
        let b = doc.ensure_speaker("SPEAKER_01", "Teun");
        let mut cue = Cue::new(1.0, 2.0, "you forgot Patrick");
        cue.speaker_id = Some(a.clone());
        cue.speaker_name = Some("Josh".into());
        doc.cues.push(cue);

        doc.set_cue_speaker(0, &b).expect("reassign");
        assert_eq!(doc.cues[0].speaker_id.as_deref(), Some("SPEAKER_01"));
        assert_eq!(doc.cues[0].speaker_name.as_deref(), Some("Teun"));
        // The color now follows Teun, not Josh.
        assert_eq!(doc.cue_color(&doc.cues[0]), doc.speakers[1].color);

        // Unknown speaker or cue index is an error, nothing changed.
        assert!(doc.set_cue_speaker(0, "nope").is_err());
        assert!(doc.set_cue_speaker(99, &a).is_err());
        assert_eq!(doc.cues[0].speaker_id.as_deref(), Some("SPEAKER_01"));
    }
}
