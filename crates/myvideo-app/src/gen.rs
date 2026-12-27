//! Subtitle generation worker (FR-4): extract audio (media-tools, QDN
//! flags) → run the sidecar → build the subtitle document, with live
//! progress, cancellation and a sequential job queue. Runs on a dedicated
//! thread; the UI talks to it through channels and never blocks.

use std::collections::VecDeque;
use std::path::PathBuf;
use std::sync::mpsc::{Receiver, Sender};
use std::time::Duration;
use subtitle::{assign_speakers_by_gaps, Cue, SubtitleDocument};
use transcribe_bridge::protocol::{
    FromSidecar, JobOptions, RunMode, Segment, Stage, PROTOCOL_VERSION,
};
use transcribe_bridge::{Sidecar, SidecarLauncher};

#[derive(Debug, Clone)]
pub struct GenSettings {
    pub model: String,
    pub language: Option<String>,
    pub hf_token: Option<String>,
    pub diarize: bool,
}

#[derive(Debug, Clone)]
pub struct JobInfo {
    pub id: String,
    pub media_path: PathBuf,
    /// File-stem of the media, for display.
    pub name: String,
}

/// Worker → UI events.
#[derive(Debug, Clone)]
pub enum GenEvent {
    Queued(JobInfo),
    Started(JobInfo),
    Progress {
        job: String,
        stage: Stage,
        percent: u8,
        message: String,
    },
    Finished {
        job: String,
        media_path: PathBuf,
        doc: SubtitleDocument,
        /// How speakers were labeled (AC-4 reports this in the run output).
        speaker_mode: String,
        language: Option<String>,
    },
    Failed {
        job: String,
        message: String,
    },
    Cancelled(JobInfo),
}

/// UI → worker commands.
pub enum GenCmd {
    Queue {
        media: PathBuf,
        settings: GenSettings,
    },
    Cancel(String),
    Shutdown,
}

struct QueueItem {
    info: JobInfo,
    settings: GenSettings,
}

pub struct GenWorker {
    pub events: Receiver<GenEvent>,
    cmd_tx: Sender<GenCmd>,
    join: Option<std::thread::JoinHandle<()>>,
}

impl GenWorker {
    pub fn start(project_root: PathBuf) -> GenWorker {
        let (cmd_tx, cmd_rx) = std::sync::mpsc::channel::<GenCmd>();
        let (ev_tx, ev_rx) = std::sync::mpsc::channel::<GenEvent>();
        let join = std::thread::Builder::new()
            .name("myvideo-gen-worker".into())
            .spawn(move || {
                let launcher = SidecarLauncher::new(&project_root);
                worker_loop(launcher, cmd_rx, ev_tx);
            })
            .expect("generation worker thread");
        GenWorker {
            events: ev_rx,
            cmd_tx,
            join: Some(join),
        }
    }

    pub fn queue(&self, media: PathBuf, settings: GenSettings) {
        let _ = self.cmd_tx.send(GenCmd::Queue { media, settings });
    }

    pub fn cancel(&self, job_id: &str) {
        let _ = self.cmd_tx.send(GenCmd::Cancel(job_id.to_string()));
    }

    /// Drain pending events (call once per UI frame).
    pub fn poll(&self) -> Vec<GenEvent> {
        let mut out = Vec::new();
        while let Ok(ev) = self.events.try_recv() {
            out.push(ev);
        }
        out
    }
}

impl Drop for GenWorker {
    fn drop(&mut self) {
        let _ = self.cmd_tx.send(GenCmd::Shutdown);
        if let Some(handle) = self.join.take() {
            let _ = handle.join();
        }
    }
}

fn worker_loop(launcher: SidecarLauncher, cmd_rx: Receiver<GenCmd>, ev_tx: Sender<GenEvent>) {
    let mut queue: VecDeque<QueueItem> = VecDeque::new();
    let mut job_counter: u64 = 0;

    loop {
        // Idle: wait for a command.
        let first = match cmd_rx.recv() {
            Ok(GenCmd::Shutdown) | Err(_) => break,
            Ok(cmd) => cmd,
        };
        let mut pending: Vec<GenCmd> = vec![first];
        // Coalesce everything already queued.
        while let Ok(cmd) = cmd_rx.try_recv() {
            pending.push(cmd);
        }
        for cmd in pending.drain(..) {
            match cmd {
                GenCmd::Shutdown => return,
                GenCmd::Queue { media, settings } => {
                    job_counter += 1;
                    let info = JobInfo {
                        id: format!("job-{job_counter}"),
                        name: media
                            .file_stem()
                            .and_then(|s| s.to_str())
                            .unwrap_or("media")
                            .to_string(),
                        media_path: media,
                    };
                    let _ = ev_tx.send(GenEvent::Queued(info.clone()));
                    queue.push_back(QueueItem { info, settings });
                }
                GenCmd::Cancel(id) => {
                    // Cancel either the running job (handled in run_one) or a
                    // queued one.
                    if let Some(pos) = queue.iter().position(|q| q.info.id == id) {
                        let item = queue.remove(pos).expect("position checked");
                        let _ = ev_tx.send(GenEvent::Cancelled(item.info));
                    }
                }
            }
        }

        // Run queued jobs sequentially (ASSUMPTIONS #15).
        while let Some(item) = queue.pop_front() {
            // Peek: cancel command for this job?
            let mut cancelled = false;
            while let Ok(cmd) = cmd_rx.try_recv() {
                match cmd {
                    GenCmd::Cancel(id) if id == item.info.id => cancelled = true,
                    GenCmd::Cancel(_) => {}
                    GenCmd::Queue { media, settings } => {
                        job_counter += 1;
                        let info = JobInfo {
                            id: format!("job-{job_counter}"),
                            name: media
                                .file_stem()
                                .and_then(|s| s.to_str())
                                .unwrap_or("media")
                                .to_string(),
                            media_path: media,
                        };
                        let _ = ev_tx.send(GenEvent::Queued(info.clone()));
                        queue.push_back(QueueItem { info, settings });
                    }
                    GenCmd::Shutdown => return,
                }
            }
            if cancelled {
                let _ = ev_tx.send(GenEvent::Cancelled(item.info));
                continue;
            }
            let _ = ev_tx.send(GenEvent::Started(item.info.clone()));
            run_one(
                &launcher,
                &item,
                &cmd_rx,
                &ev_tx,
                &mut queue,
                &mut job_counter,
            );
        }
    }
}

#[allow(clippy::too_many_arguments)]
// Linux clippy scores this function 31/25 cognitive complexity; macOS scores
// it ≤25 for the same source (platform MIR divergence, verified 27 dec 2026
// on nightly-2026-11-13 both ways). #[expect] would fire "unfulfilled" on
// macOS, so this stays an allow. Follow-up: split the event pump into helpers.
#[allow(clippy::cognitive_complexity)]
#[expect(
    clippy::too_many_lines,
    reason = "the generation stages run in a fixed order and share one failure path"
)]
fn run_one(
    launcher: &SidecarLauncher,
    item: &QueueItem,
    cmd_rx: &Receiver<GenCmd>,
    ev_tx: &Sender<GenEvent>,
    queue: &mut VecDeque<QueueItem>,
    job_counter: &mut u64,
) {
    let progress = |stage: Stage, percent: u8, message: &str| {
        let _ = ev_tx.send(GenEvent::Progress {
            job: item.info.id.clone(),
            stage,
            percent,
            message: message.to_string(),
        });
    };

    // 1) Extract 16 kHz mono WAV (QDN flags, MIGRATION §1).
    progress(Stage::Extract, 2, "extracting audio");
    let cache_dir = std::env::temp_dir().join("myvideo-gen");
    if let Err(e) = std::fs::create_dir_all(&cache_dir) {
        let _ = ev_tx.send(GenEvent::Failed {
            job: item.info.id.clone(),
            message: format!("could not create the temp dir: {e}"),
        });
        return;
    }
    let wav = cache_dir.join(format!("{}.wav", item.info.id));
    if let Err(e) = media_tools::extract_audio_16k_mono(&item.info.media_path, &wav) {
        let _ = ev_tx.send(GenEvent::Failed {
            job: item.info.id.clone(),
            message: format!("audio extraction failed: {e:#}"),
        });
        return;
    }

    // 2) Start (or reuse) the sidecar.
    progress(Stage::Asr, 5, "starting the transcription sidecar");
    let sidecar = match Sidecar::start(launcher, Duration::from_secs(60)) {
        Ok(s) => s,
        Err(e) => {
            let _ = ev_tx.send(GenEvent::Failed {
                job: item.info.id.clone(),
                message: format!("{e:#} — run sidecar/setup.sh, then retry"),
            });
            return;
        }
    };
    if sidecar.modes().whisperx || sidecar.modes().asr_only {
        tracing::info!(
            "sidecar ready (protocol v{PROTOCOL_VERSION}, whisperx={}, asr_only={})",
            sidecar.modes().whisperx,
            sidecar.modes().asr_only
        );
    }

    let options = JobOptions {
        model: Some(item.settings.model.clone()),
        language: item.settings.language.clone(),
        hf_token: item.settings.hf_token.clone(),
        diarize: item.settings.diarize,
        min_speakers: None,
        max_speakers: None,
    };
    if let Err(e) = sidecar.submit_job(&item.info.id, &wav, options) {
        let _ = ev_tx.send(GenEvent::Failed {
            job: item.info.id.clone(),
            message: format!("could not submit the job: {e:#}"),
        });
        return;
    }

    // 3) Pump events until this job settles. Progress + cancel-watching.
    let mut segments: Option<Vec<Segment>> = None;
    let mut settled = false;
    while !settled {
        // Cancellation arrives via the command channel.
        while let Ok(cmd) = cmd_rx.try_recv() {
            match cmd {
                GenCmd::Cancel(id) if id == item.info.id => {
                    sidecar.kill(); // authoritative cancel (AC-7)
                    let _ = ev_tx.send(GenEvent::Cancelled(item.info.clone()));
                    return;
                }
                GenCmd::Cancel(_) => {}
                GenCmd::Queue { media, settings } => {
                    *job_counter += 1;
                    let info = JobInfo {
                        id: format!("job-{}", job_counter),
                        name: media
                            .file_stem()
                            .and_then(|s| s.to_str())
                            .unwrap_or("media")
                            .to_string(),
                        media_path: media,
                    };
                    let _ = ev_tx.send(GenEvent::Queued(info.clone()));
                    queue.push_back(QueueItem { info, settings });
                }
                GenCmd::Shutdown => {
                    sidecar.kill();
                    return;
                }
            }
        }
        match sidecar.recv_timeout(Duration::from_millis(100)) {
            Some(FromSidecar::Progress {
                stage,
                percent,
                message,
                ..
            }) => progress(stage, percent, &message),
            Some(FromSidecar::Segments { segments: s, .. }) => segments = Some(s),
            Some(FromSidecar::Done {
                mode,
                language,
                num_speakers,
                ..
            }) => {
                let segs = segments.take().unwrap_or_default();
                let (doc, speaker_mode) = build_document(segs, mode, num_speakers);
                let _ = ev_tx.send(GenEvent::Finished {
                    job: item.info.id.clone(),
                    media_path: item.info.media_path.clone(),
                    doc,
                    speaker_mode,
                    language,
                });
                settled = true;
            }
            Some(FromSidecar::Error { message, fatal, .. }) => {
                if fatal {
                    let _ = ev_tx.send(GenEvent::Failed {
                        job: item.info.id.clone(),
                        message,
                    });
                    settled = true;
                } else {
                    tracing::warn!("sidecar warning: {message}");
                }
            }
            Some(other) => {
                tracing::debug!("ignoring sidecar event: {other:?}");
            }
            None => {
                if !sidecar.is_alive() {
                    // Died without settling (AC-7): readable error, retryable.
                    let _ = ev_tx.send(GenEvent::Failed {
                        job: item.info.id.clone(),
                        message: "the transcription sidecar exited unexpectedly — you can retry"
                            .into(),
                    });
                    settled = true;
                }
            }
        }
    }
}

/// Convert sidecar segments into a subtitle document, applying the fallback
/// ladder (ASSUMPTIONS #11; AC-4 requires the mode be reported).
fn build_document(
    segments: Vec<Segment>,
    mode: RunMode,
    num_speakers: Option<u32>,
) -> (SubtitleDocument, String) {
    let mut doc = SubtitleDocument::new();

    let speaker_mode = match mode {
        RunMode::Whisperx => {
            for seg in &segments {
                let mut cue = Cue::new(seg.start, seg.end, seg.text.clone());
                cue.confidence = seg.confidence;
                if let Some(speaker) = &seg.speaker {
                    let display = pretty_speaker(speaker);
                    cue.speaker_id = Some(speaker.clone());
                    cue.speaker_name = Some(display);
                }
                doc.cues.push(cue);
            }
            doc.rebuild_registry_from_cues();
            format!(
                "WhisperX diarization ({})",
                num_speakers
                    .map(|n| n.to_string())
                    .unwrap_or_else(|| "?".into())
            )
        }
        RunMode::AsrOnly => {
            for seg in &segments {
                let mut cue = Cue::new(seg.start, seg.end, seg.text.clone());
                cue.confidence = seg.confidence;
                doc.cues.push(cue);
            }
            // Gap-heuristic fallback (QDN speakers-vtt.py port, MIGRATION §4).
            assign_speakers_by_gaps(&mut doc, subtitle::diarize_fallback::DEFAULT_GAP_S);
            "no diarization model available — speakers estimated from speech gaps (fallback)".into()
        }
    };
    (doc, speaker_mode)
}

/// `SPEAKER_00` → `Speaker 1` (friendlier generic labels).
fn pretty_speaker(raw: &str) -> String {
    if let Some(num) = raw.strip_prefix("SPEAKER_") {
        if let Ok(n) = num.parse::<u32>() {
            return format!("Speaker {}", n + 1);
        }
    }
    raw.to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pretty_names() {
        assert_eq!(pretty_speaker("SPEAKER_00"), "Speaker 1");
        assert_eq!(pretty_speaker("SPEAKER_07"), "Speaker 8");
        assert_eq!(pretty_speaker("Jan"), "Jan");
    }

    #[test]
    fn asr_only_mode_applies_gap_fallback() {
        let segs = vec![
            Segment {
                start: 0.0,
                end: 1.0,
                text: "a".into(),
                speaker: None,
                confidence: None,
            },
            Segment {
                start: 3.0,
                end: 4.0,
                text: "b".into(),
                speaker: None,
                confidence: None,
            },
        ];
        let (doc, mode) = build_document(segs, RunMode::AsrOnly, None);
        assert!(mode.contains("fallback"), "{mode}");
        assert!(doc.cues.iter().all(|c| c.speaker_name.is_some()));
        assert_eq!(doc.speakers.len(), 2);
        // Gap 3.0-1.0 = 2s >= 0.6s → different speakers.
        assert_ne!(doc.cues[0].speaker_id, doc.cues[1].speaker_id);
    }

    #[test]
    fn whisperx_mode_keeps_real_speakers() {
        let segs = vec![Segment {
            start: 0.0,
            end: 1.0,
            text: "hallo".into(),
            speaker: Some("SPEAKER_00".into()),
            confidence: Some(0.9),
        }];
        let (doc, mode) = build_document(segs, RunMode::Whisperx, Some(1));
        assert!(mode.contains("WhisperX"));
        assert_eq!(doc.cues[0].speaker_name.as_deref(), Some("Speaker 1"));
        assert_eq!(doc.speakers.len(), 1);
    }
}
