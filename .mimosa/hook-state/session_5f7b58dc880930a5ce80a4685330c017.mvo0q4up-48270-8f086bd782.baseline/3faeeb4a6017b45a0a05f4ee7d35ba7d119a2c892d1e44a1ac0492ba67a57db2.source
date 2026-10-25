//! Versioned JSON-lines protocol between the app and the Python sidecar.
//! Mirrors `sidecar/PROTOCOL.md` (v1). One JSON object per line.

use serde::{Deserialize, Serialize};

pub const PROTOCOL_VERSION: u32 = 1;

/// Stages reported by progress events (in order for a full run).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Stage {
    Extract,
    Asr,
    Align,
    Diarize,
    Merge,
}

/// Which engine produced the result (degradation ladder, ASSUMPTIONS #11).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RunMode {
    /// WhisperX: ASR + alignment + pyannote diarization (real speaker ids).
    Whisperx,
    /// faster-whisper only — no diarization; the app applies its
    /// gap-heuristic fallback and reports it (AC-4).
    AsrOnly,
}

#[derive(Debug, Clone, Serialize)]
pub struct JobOptions {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub model: Option<String>,
    /// ISO 639-1; None = auto-detect.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub language: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub hf_token: Option<String>,
    #[serde(default)]
    pub diarize: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub min_speakers: Option<u32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub max_speakers: Option<u32>,
}

impl Default for JobOptions {
    fn default() -> Self {
        JobOptions {
            model: None,
            language: None,
            hf_token: None,
            diarize: true,
            min_speakers: None,
            max_speakers: None,
        }
    }
}

/// App → sidecar messages (stdin).
#[derive(Debug, Clone, Serialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum ToSidecar {
    Job {
        id: String,
        audio_path: String,
        #[serde(flatten)]
        options: JobOptions,
    },
    Cancel {
        id: String,
    },
    Ping,
}

/// One recognized segment from the sidecar.
#[derive(Debug, Clone, Deserialize, PartialEq)]
pub struct Segment {
    pub start: f64,
    pub end: f64,
    pub text: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub speaker: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub confidence: Option<f64>,
}

/// Sidecar → app messages (stdout).
#[derive(Debug, Clone, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum FromSidecar {
    Ready {
        protocol_version: u32,
        #[serde(default)]
        modes: Modes,
    },
    Progress {
        id: String,
        stage: Stage,
        percent: u8,
        #[serde(default)]
        message: String,
    },
    Segments {
        id: String,
        segments: Vec<Segment>,
    },
    Done {
        id: String,
        mode: RunMode,
        #[serde(default)]
        language: Option<String>,
        #[serde(default)]
        num_speakers: Option<u32>,
    },
    Error {
        id: String,
        message: String,
        #[serde(default)]
        fatal: bool,
    },
}

/// Which engines this sidecar build supports (reported at ready).
#[derive(Debug, Clone, Copy, Default, Deserialize)]
pub struct Modes {
    #[serde(default)]
    pub whisperx: bool,
    #[serde(default)]
    pub asr_only: bool,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn to_sidecar_serializes_flat_options() {
        let msg = ToSidecar::Job {
            id: "j1".into(),
            audio_path: "/tmp/a.wav".into(),
            options: JobOptions {
                model: Some("large-v3".into()),
                language: Some("nl".into()),
                hf_token: None,
                diarize: true,
                min_speakers: Some(2),
                max_speakers: None,
            },
        };
        let json = serde_json::to_string(&msg).unwrap();
        assert!(json.contains(r#""type":"job""#), "{json}");
        assert!(json.contains(r#""model":"large-v3""#));
        assert!(
            !json.contains("hf_token"),
            "skipped fields must not leak: {json}"
        );
    }

    #[test]
    fn from_sidecar_parses_all_variants() {
        let cases = [
            (
                r#"{"type":"ready","protocol_version":1,"modes":{"whisperx":true,"asr_only":true}}"#,
                "ready",
            ),
            (
                r#"{"type":"progress","id":"j1","stage":"asr","percent":42,"message":"transcribing"}"#,
                "progress",
            ),
            (
                r#"{"type":"segments","id":"j1","segments":[{"start":0.0,"end":1.5,"text":"hi","speaker":"SPEAKER_00","confidence":0.9}]}"#,
                "segments",
            ),
            (
                r#"{"type":"done","id":"j1","mode":"asr_only","language":"en","num_speakers":2}"#,
                "done",
            ),
            (
                r#"{"type":"error","id":"j1","message":"boom","fatal":true}"#,
                "error",
            ),
        ];
        for (raw, kind) in cases {
            let v: serde_json::Value = serde_json::from_str(raw).unwrap();
            let msg: FromSidecar = serde_json::from_str(raw).unwrap();
            let tag = v["type"].as_str().unwrap();
            assert_eq!(tag, kind, "tag mismatch for {raw}");
            let _ = &msg; // parsed without error
        }
    }

    #[test]
    fn protocol_version_matches_sidecar_doc() {
        assert_eq!(PROTOCOL_VERSION, 1);
    }
}
