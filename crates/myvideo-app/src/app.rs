//! MyVideo application state: player + subtitles + project persistence +
//! generation worker wiring. UI layout lives in [`crate::ui`].

use crate::gen::{GenEvent, GenSettings, GenWorker};
use crate::project::Project;
use crate::render_worker::{RenderEvent, RenderWorker};
use crate::settings::Settings;
use eframe::egui;
use media_tools::burn::{self, BurnSpec};
use media_tools::render::{BackingStyle, FitMode, RenderSpec, StripInput};
use player_core::{PlayState, Player};
use std::future::Future;
use std::path::PathBuf;
use std::pin::Pin;
use std::time::Instant;
use subtitle::SubtitleDocument;

pub const MEDIA_EXTS: &[&str] = &["mp4", "mov", "mkv", "webm", "avi", "mp3", "wav", "m4a"];
pub const SUBTITLE_EXTS: &[&str] = &["srt", "vtt", "ass", "ssa"];
pub const AUDIO_EXTS: &[&str] = &["mp3", "wav", "m4a", "aac", "flac", "ogg", "opus"];
pub const IMAGE_EXTS: &[&str] = &["png", "jpg", "jpeg", "webp", "bmp"];

/// Which native file dialog the user asked for. The dialog itself runs as
/// an async sheet (rfd `AsyncFileDialog`) — the old synchronous dialogs ran
/// a nested AppKit modal loop *inside* the egui frame, and any event macOS
/// delivered during it (e.g. a mouse gesture) panicked winit re-entrantly
/// and aborted the app (session-3 crash, SIGABRT).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DialogKind {
    OpenMedia,
    LoadSubs,
    /// Export with the suggested (pre-filled) file name.
    Export {
        format: subtitle::SubtitleFormat,
        file_name: String,
    },
    /// Pick the folder that contains `sidecar/transcribe.py` (Settings →
    /// Sidecar folder; lets an installed AppImage/.app use Generate).
    PickSidecarRoot,
    /// Audio track for the video maker (phase B).
    PickAudio,
    /// Background image for the video maker.
    PickImage,
    /// Output mp4 for the video maker, with the suggested file name.
    PickRenderOutput {
        file_name: String,
    },
    /// Output mp4 for burn-in (subtitles into the open video).
    PickBurnOutput {
        file_name: String,
    },
}

type DialogFuture = Pin<Box<dyn Future<Output = Option<rfd::FileHandle>> + 'static>>;

/// Progress/status line for the running generation job.
#[derive(Debug, Clone)]
pub struct GenProgress {
    pub job: String,
    pub name: String,
    pub stage: String,
    pub percent: u8,
    pub message: String,
}

pub struct MyVideoApp {
    pub player: Option<Player>,
    pub texture: Option<egui::TextureHandle>,
    pub error: Option<String>,
    pub media_path: Option<PathBuf>,
    /// Playlist of files opened together (consecutive playback, FR-6).
    pub playlist: Vec<PathBuf>,
    pub playlist_index: usize,
    pub speed: f64,
    pub volume: f32,
    pub fullscreen: bool,

    // Subtitles (FR-2/FR-3)
    pub subs: Option<SubtitleDocument>,
    pub sub_path: Option<PathBuf>,
    pub subs_visible: bool,
    /// Positive = subtitles appear later (ms; ASSUMPTIONS #12).
    pub offset_ms: i64,
    pub show_cue_editor: bool,
    /// Index of the cue being text-edited in the cue editor (W-text).
    pub editing_cue: Option<usize>,
    /// Text edits not yet written back to the loaded subtitle file.
    pub(crate) sub_dirty: bool,

    // Project + settings
    pub project: Option<Project>,
    pub settings: Settings,
    pub show_settings: bool,

    // Generation (FR-4)
    pub gen: GenWorker,
    pub gen_progress: Option<GenProgress>,
    pub gen_queue: Vec<(String, String)>, // (job id, name)
    pub gen_note: Option<String>,         // last run result / fallback mode
    pub gen_error: Option<String>,

    // Video maker (phase B): audio + image + subtitles → mp4
    pub show_render_dialog: bool,
    pub render_audio: Option<PathBuf>,
    pub render_audio_duration: f64,
    pub render_image: Option<PathBuf>,
    pub render_backing: BackingStyle,
    pub render_fit: FitMode,
    /// false = 1280×720, true = 1920×1080.
    pub render_hd: bool,
    /// Trim window (start, end) on the audio; end 0 = until the end.
    pub render_trim: (f64, f64),
    pub render: Option<RenderWorker>,
    pub render_progress: Option<u8>,
    pub render_note: Option<String>,

    // Burn-in (session 8): the loaded cues → into the OPEN video itself.
    pub show_burn_dialog: bool,
    pub burn_backing: BackingStyle,
    pub burn: Option<RenderWorker>,
    pub burn_progress: Option<u8>,
    pub burn_note: Option<String>,

    // Native file dialogs (async sheets — see DialogKind)
    pub dialog_request: Option<DialogKind>,
    dialog_future: Option<(DialogKind, DialogFuture)>,

    // Housekeeping
    last_autosave: Instant,
}

impl MyVideoApp {
    pub fn new(cc: &eframe::CreationContext<'_>) -> Self {
        cc.egui_ctx.set_theme(egui::Theme::Dark);
        let settings = Settings::load();
        let project_root = workspace_root(settings.sidecar_root.as_deref());
        MyVideoApp {
            player: None,
            texture: None,
            error: None,
            media_path: None,
            playlist: Vec::new(),
            playlist_index: 0,
            speed: 1.0,
            volume: 0.9,
            fullscreen: false,
            subs: None,
            sub_path: None,
            subs_visible: true,
            offset_ms: 0,
            show_cue_editor: false,
            editing_cue: None,
            sub_dirty: false,
            project: None,
            settings,
            show_settings: false,
            gen: GenWorker::start(project_root.clone()),
            gen_progress: None,
            gen_queue: Vec::new(),
            gen_note: None,
            gen_error: None,
            show_render_dialog: false,
            render_audio: None,
            render_audio_duration: 0.0,
            render_image: None,
            render_backing: BackingStyle::Plate,
            render_fit: FitMode::Cover,
            render_hd: true,
            render_trim: (0.0, 0.0),
            render: None,
            render_progress: None,
            render_note: None,
            show_burn_dialog: false,
            burn_backing: BackingStyle::Banner,
            burn: None,
            burn_progress: None,
            burn_note: None,
            dialog_request: None,
            dialog_future: None,
            last_autosave: Instant::now(),
        }
    }

    /// Headless construction for in-crate UI tests (no eframe CreationContext).
    #[cfg(test)]
    pub(crate) fn for_tests(ctx: &egui::Context) -> Self {
        ctx.set_theme(egui::Theme::Dark);
        let settings = Settings::load();
        let project_root = workspace_root(settings.sidecar_root.as_deref());
        MyVideoApp {
            player: None,
            texture: None,
            error: None,
            media_path: None,
            playlist: Vec::new(),
            playlist_index: 0,
            speed: 1.0,
            volume: 0.9,
            fullscreen: false,
            subs: None,
            sub_path: None,
            subs_visible: true,
            offset_ms: 0,
            show_cue_editor: false,
            editing_cue: None,
            sub_dirty: false,
            project: None,
            settings,
            show_settings: false,
            gen: GenWorker::start(project_root.clone()),
            gen_progress: None,
            gen_queue: Vec::new(),
            gen_note: None,
            gen_error: None,
            show_render_dialog: false,
            render_audio: None,
            render_audio_duration: 0.0,
            render_image: None,
            render_backing: BackingStyle::Plate,
            render_fit: FitMode::Cover,
            render_hd: true,
            render_trim: (0.0, 0.0),
            render: None,
            render_progress: None,
            render_note: None,
            show_burn_dialog: false,
            burn_backing: BackingStyle::Banner,
            burn: None,
            burn_progress: None,
            burn_note: None,
            dialog_request: None,
            dialog_future: None,
            last_autosave: Instant::now(),
        }
    }

    // ── Opening media ─────────────────────────────────────────────────────

    pub fn open_file(&mut self, path: PathBuf) {
        tracing::info!("opening {}", path.display());
        // Persist the previous media's state before switching.
        self.save_project_now();

        match open_player(path.clone()) {
            Ok(player) => {
                player.set_volume(self.volume);
                self.error = None;
                self.texture = None;
                self.player = Some(player);
                self.media_path = Some(path.clone());
                self.settings.push_recent(&path);
                let _ = self.settings.save();

                // Project file: offset, position, speaker names, subtitle path.
                let project = Project::load(&path).unwrap_or_else(|| Project::for_media(&path));
                self.offset_ms = project.subtitle_offset_ms;
                self.subs_visible = project.subtitles_visible;

                // Subtitle source: project-referenced file first, else a
                // same-named file next to the video (FR-2).
                let mut candidates: Vec<PathBuf> = project
                    .subtitle_path
                    .iter()
                    .filter(|p| p.is_file())
                    .cloned()
                    .collect();
                if candidates.is_empty() {
                    candidates = same_named_subtitle(&path);
                }

                self.subs = None;
                self.sub_path = None;
                if let Some(sub_path) = candidates.into_iter().next() {
                    self.load_subtitles(&sub_path);
                }
                self.project = Some(project);

                // Resume last position (FR-1).
                let resume_at = self
                    .project
                    .as_ref()
                    .map(|p| p.last_position)
                    .unwrap_or(0.0);
                if resume_at > 1.0 {
                    if let Some(p) = &mut self.player {
                        p.seek(resume_at);
                        p.pause();
                    }
                }
            }
            Err(e) => {
                tracing::error!("open failed: {e:#}");
                self.error = Some(format!("Could not open {}\n\n{e:#}", path.display()));
            }
        }
    }

    pub fn load_subtitles(&mut self, path: &std::path::Path) {
        match subtitle::load(path) {
            Ok(mut doc) => {
                // Re-apply project speaker names (AC-5 persistence), then
                // the recorded merges (W2): "Speaker 3 is also Rob".
                if let Some(project) = &self.project {
                    let renames: Vec<(String, String)> = project
                        .speaker_names
                        .iter()
                        .map(|(id, name)| (id.clone(), name.clone()))
                        .collect();
                    for (id, name) in renames {
                        doc.rename_speaker(&id, &name);
                    }
                    for (source, target) in resolved_merges(&project.speaker_merges) {
                        if let Err(e) = doc.merge_speakers(&source, &target) {
                            // Ids drift between subtitle files (e.g. a
                            // re-exported SRT slugs names into new ids);
                            // stale merges are expected to no-op here.
                            tracing::debug!("skipping stale merge {source}→{target}: {e}");
                        }
                    }
                }
                if let Some(project) = &mut self.project {
                    project.subtitle_path = Some(path.to_path_buf());
                }
                self.sub_path = Some(path.to_path_buf());
                self.subs = Some(doc);
                self.editing_cue = None;
                self.sub_dirty = false;
                self.error = None;
                tracing::info!("loaded subtitles from {}", path.display());
            }
            Err(e) => {
                self.error = Some(format!(
                    "Could not load subtitles {}\n\n{e:#}",
                    path.display()
                ));
            }
        }
    }

    // ── Project persistence ──────────────────────────────────────────────

    pub fn save_project_now(&mut self) {
        let Some(project) = &mut self.project else {
            return;
        };
        project.subtitle_offset_ms = self.offset_ms;
        project.subtitles_visible = self.subs_visible;
        if let Some(player) = &self.player {
            project.last_position = player.position();
        }
        // Sync speaker names from the current document.
        if let Some(doc) = &self.subs {
            project.speaker_names.clear();
            for sp in &doc.speakers {
                project.speaker_names.insert(sp.id.clone(), sp.name.clone());
            }
        }
        if let Err(e) = project.save() {
            tracing::warn!("project save failed: {e:#}");
        }
        self.persist_loaded_subtitle();
    }

    /// Write cue text edits back to the loaded subtitle file (raw: no
    /// offset — that's display-only — but with speaker prefixes re-applied,
    /// matching what parsing stripped). Keeps the file the single source of
    /// truth, so edits survive crashes like the transcript does.
    pub fn persist_loaded_subtitle(&mut self) {
        if !self.sub_dirty {
            return;
        }
        let Some(path) = self.sub_path.clone() else {
            return;
        };
        let Some(doc) = self.subs.clone() else {
            return;
        };
        let format = match path
            .extension()
            .and_then(|e| e.to_str())
            .map(|e| e.to_ascii_lowercase())
            .as_deref()
        {
            Some("vtt") => subtitle::SubtitleFormat::Vtt,
            Some("ass" | "ssa") => subtitle::SubtitleFormat::Ass,
            _ => subtitle::SubtitleFormat::Srt,
        };
        match subtitle::save_to_file(&doc, format, &self.settings.prefix_pattern, &path) {
            Ok(()) => {
                self.sub_dirty = false;
                tracing::info!("subtitle edits saved to {}", path.display());
            }
            Err(e) => tracing::warn!("subtitle write-back failed: {e:#}"),
        }
    }

    fn autosave_tick(&mut self) {
        if self.last_autosave.elapsed().as_secs() >= 5 {
            self.save_project_now();
            self.last_autosave = Instant::now();
        }
    }

    // ── Subtitle helpers ─────────────────────────────────────────────────

    /// Cues active at the current playback position with the offset applied.
    pub fn active_cues(&self) -> Vec<subtitle::Cue> {
        let Some(doc) = &self.subs else {
            return Vec::new();
        };
        let Some(player) = &self.player else {
            return Vec::new();
        };
        let t = player.position() - self.offset_ms as f64 / 1000.0;
        subtitle::active_at(&doc.cues, t)
            .into_iter()
            .cloned()
            .collect()
    }

    pub fn nudge_offset(&mut self, delta_ms: i64) {
        self.offset_ms += delta_ms;
        tracing::debug!("subtitle offset now {} ms", self.offset_ms);
    }

    // ── Generation (FR-4) ────────────────────────────────────────────────

    pub fn start_generation(&mut self, media: PathBuf) {
        let settings = GenSettings {
            model: self.settings.model.clone(),
            language: if self.settings.language.is_empty() {
                None
            } else {
                Some(self.settings.language.clone())
            },
            hf_token: if self.settings.hf_token.is_empty() {
                None
            } else {
                Some(self.settings.hf_token.clone())
            },
            diarize: self.settings.diarize,
        };
        self.gen_error = None;
        self.gen_note = None;
        self.gen.queue(media, settings);
    }

    /// Compose audio + image + subtitles into a video (phase B). Every cue
    /// is rasterized to a transparent PNG strip (plate-styled when the
    /// backing style asks for it — see media_tools::textstrip) and the
    /// render runs on its own worker thread.
    fn start_render(&mut self, output: PathBuf) {
        let (Some(audio), Some(image)) = (self.render_audio.clone(), self.render_image.clone())
        else {
            return;
        };
        let Some(doc) = self.subs.clone() else {
            return;
        };
        let (w, h) = if self.render_hd {
            (1920u32, 1080u32)
        } else {
            (1280u32, 720u32)
        };

        let plate = self.render_backing == BackingStyle::Plate;
        let cues = match rasterize_cues(
            &doc,
            self.offset_ms,
            &self.settings.prefix_pattern,
            plate,
            w,
            h,
        ) {
            Ok(c) => c,
            Err(e) => {
                self.render_note = Some(e);
                return;
            }
        };
        if cues.is_empty() {
            self.render_note = Some("the loaded subtitles have no visible cues".into());
            return;
        }

        let spec = RenderSpec {
            audio,
            image,
            output,
            width: w,
            height: h,
            fit: self.render_fit,
            backing: self.render_backing,
            fps: 25,
            trim: self.render_trim,
            cues,
        };
        let total = spec.duration(self.render_audio_duration);
        self.render_progress = Some(0);
        self.render_note = None;
        self.render = Some(RenderWorker::start(spec, total));
    }

    /// Burn the loaded cues into the OPEN video (session 8): rasterize the
    /// speaker-coloured strips for the source resolution, then run ffmpeg
    /// on a worker thread — frames pass through, audio is stream-copied.
    /// The user approves the cues in the 📝 Cues editor first; exactly what
    /// is loaded (names, merges, edits, offset) is what gets burned.
    fn start_burn(&mut self, output: PathBuf) {
        let Some(video) = self.media_path.clone() else {
            return;
        };
        let Some(doc) = self.subs.clone() else {
            return;
        };
        let info = match media_tools::probe::probe(&video) {
            Ok(info) => info,
            Err(e) => {
                self.burn_note = Some(format!("could not probe the video: {e:#}"));
                return;
            }
        };
        let (w, h) = (info.width, info.height);
        if w == 0 || h == 0 {
            self.burn_note = Some("the open file has no video track to burn into".into());
            return;
        }

        let plate = self.burn_backing == BackingStyle::Plate;
        let ass_program = media_tools::locate::ffmpeg_with_ass();
        // approved in the editor; the ASS carries names, merges, edits,
        // offset and per-speaker colours at source resolution.
        let mut doc_burn = doc.clone();
        subtitle::apply_offset(&mut doc_burn.cues, self.offset_ms);
        let ass_text = match subtitle::serialize_ass_sized(
            &doc_burn,
            &self.settings.prefix_pattern,
            (w, h),
            plate,
        ) {
            Ok(text) => Some(text),
            Err(e) => {
                self.burn_note = Some(format!("could not serialize subtitles: {e:#}"));
                return;
            }
        };

        let cues = if ass_program.is_some() {
            Vec::new() // libass handles any cue count; no strips needed.
        } else {
            match rasterize_cues(
                &doc,
                self.offset_ms,
                &self.settings.prefix_pattern,
                plate,
                w,
                h,
            ) {
                Ok(c) => c,
                Err(e) => {
                    self.burn_note = Some(e);
                    return;
                }
            }
        };
        if cues.is_empty() && ass_program.is_none() {
            self.burn_note = Some("the loaded subtitles have no visible cues".into());
            return;
        }

        let spec = BurnSpec {
            video,
            output,
            width: w,
            height: h,
            backing: self.burn_backing,
            ass: if ass_program.is_some() {
                ass_text
            } else {
                None
            },
            cues,
        };
        let total = info.duration;
        self.burn_progress = Some(0);
        self.burn_note = None;
        let output = spec.output.clone();
        self.burn = Some(RenderWorker::start_job(
            Box::new(move |cancel, progress| burn::burn(&spec, total, cancel, progress)),
            output,
        ));
    }

    /// Drain render-worker events (call once per UI frame).
    pub fn pump_render(&mut self) {
        let events = self.render.as_ref().map(|w| w.poll()).unwrap_or_default();
        for ev in events {
            match ev {
                RenderEvent::Progress { percent } => self.render_progress = Some(percent),
                RenderEvent::Done { output } => {
                    self.render_note = Some(format!("video written: {}", output.display()));
                    self.render_progress = None;
                }
                RenderEvent::Failed { message } => {
                    self.render_note = Some(if message.contains("cancelled") {
                        "render cancelled".to_string()
                    } else {
                        format!("render failed: {message}")
                    });
                    self.render_progress = None;
                }
            }
        }
        // Finished worker (Done/Failed delivered) is dropped, joining its
        // thread; a cancelled worker is kept until the user closes/reuses.
        if self.render.as_ref().is_some_and(|w| !w.is_running()) && self.render_progress.is_none() {
            self.render = None;
        }
    }

    /// Drain burn-worker events (call once per UI frame).
    pub fn pump_burn(&mut self) {
        let events = self.burn.as_ref().map(|w| w.poll()).unwrap_or_default();
        for ev in events {
            match ev {
                RenderEvent::Progress { percent } => self.burn_progress = Some(percent),
                RenderEvent::Done { output } => {
                    self.burn_note = Some(format!("video written: {}", output.display()));
                    self.burn_progress = None;
                }
                RenderEvent::Failed { message } => {
                    self.burn_note = Some(if message.contains("cancelled") {
                        "burn cancelled".to_string()
                    } else {
                        format!("burn failed: {message}")
                    });
                    self.burn_progress = None;
                }
            }
        }
        // Finished worker (Done/Failed delivered) is dropped, joining its
        // thread; a cancelled worker is kept until the user closes/reuses.
        if self.burn.as_ref().is_some_and(|w| !w.is_running()) && self.burn_progress.is_none() {
            self.burn = None;
        }
    }

    /// Drain generation-worker events (call once per UI frame).
    #[expect(
        clippy::too_many_lines,
        reason = "one polling pass drains every worker event in a single match"
    )]
    pub fn pump_generation(&mut self) {
        for ev in self.gen.poll() {
            match ev {
                GenEvent::Queued(info) => {
                    self.gen_queue.push((info.id, info.name));
                }
                GenEvent::Started(info) => {
                    self.gen_progress = Some(GenProgress {
                        job: info.id,
                        name: info.name,
                        stage: "starting".into(),
                        percent: 0,
                        message: String::new(),
                    });
                }
                GenEvent::Progress {
                    job,
                    stage,
                    percent,
                    message,
                } => {
                    let name = self
                        .gen_progress
                        .as_ref()
                        .map(|p| p.name.clone())
                        .unwrap_or_default();
                    self.gen_progress = Some(GenProgress {
                        job,
                        name,
                        stage: format!("{stage:?}").to_lowercase(),
                        percent,
                        message,
                    });
                }
                GenEvent::Finished {
                    job,
                    media_path,
                    doc,
                    speaker_mode,
                    language,
                } => {
                    self.gen_progress = None;
                    self.gen_queue.retain(|(id, _)| id != &job);
                    let mut doc = doc;
                    tidy_generated_cues(&mut doc);
                    self.gen_note = Some(match language {
                        Some(lang) => format!("Done ({lang}) — {speaker_mode}"),
                        None => format!("Done — {speaker_mode}"),
                    });
                    // Attach to the media if it is the open one.
                    if self.media_path.as_deref() == Some(media_path.as_path()) {
                        // Persist immediately: the transcript only existed in
                        // memory, so the session-3 dialog crash threw away a
                        // finished overnight run. The file is also the
                        // auto-load source when the video is reopened.
                        let base = media_path.with_extension("");
                        let out = PathBuf::from(format!("{}.srt", base.display()));
                        match subtitle::save_to_file(
                            &doc,
                            subtitle::SubtitleFormat::Srt,
                            &self.settings.prefix_pattern,
                            &out,
                        ) {
                            Ok(()) => {
                                self.gen_note = Some(format!(
                                    "{} — saved {}",
                                    self.gen_note.clone().unwrap_or_else(|| "Done".into()),
                                    out.display()
                                ));
                                self.sub_path = Some(out.clone());
                                // CRITICAL: the project file must point at the
                                // new transcript, or the next app start reloads
                                // whatever stale subtitle_path it holds (the
                                // beyond_limits incident: days-old QDN subs
                                // came back and the speaker work looked gone —
                                // it wasn't; the SRT/ASS prefixes kept it).
                                if let Some(project) = &mut self.project {
                                    project.subtitle_path = Some(out.clone());
                                }
                            }
                            Err(e) => {
                                tracing::warn!("transcript save failed: {e:#}");
                                self.gen_error = Some(format!("could not save transcript: {e:#}"));
                                self.sub_path = None; // unsaved document
                            }
                        }
                        self.subs = Some(doc);
                        self.editing_cue = None;
                        self.sub_dirty = false;
                        self.show_cue_editor = true;
                        self.save_project_now();
                    } else {
                        // Generated for a queued file: auto-export SRT next to it.
                        let base = media_path.with_extension("");
                        let out = PathBuf::from(format!("{}.srt", base.display()));
                        if let Err(e) = subtitle::save_to_file(
                            &doc,
                            subtitle::SubtitleFormat::Srt,
                            &self.settings.prefix_pattern,
                            &out,
                        ) {
                            tracing::warn!("auto-export failed for {}: {e:#}", out.display());
                        }
                    }
                }
                GenEvent::Failed { job, message } => {
                    self.gen_progress = None;
                    self.gen_queue.retain(|(id, _)| id != &job);
                    self.gen_error = Some(message);
                }
                GenEvent::Cancelled(info) => {
                    self.gen_progress = None;
                    self.gen_queue.retain(|(id, _)| id != &info.id);
                    self.gen_note = Some("Cancelled".into());
                }
            }
        }
    }

    // ── Native file dialogs (async sheets, F-crash) ───────────────────────

    /// Start the requested dialog once, poll the running future each frame,
    /// and apply the result. Never blocks the UI thread with a nested
    /// AppKit modal loop (which panicked winit re-entrantly — session-3
    /// crash). While a dialog is open the UI keeps painting normally.
    pub fn poll_dialogs(&mut self, ctx: &egui::Context) {
        if let Some(kind) = self.dialog_request.take() {
            let mut dialog = rfd::AsyncFileDialog::new();
            let suggested = match &kind {
                DialogKind::Export { file_name, .. }
                | DialogKind::PickRenderOutput { file_name }
                | DialogKind::PickBurnOutput { file_name } => Some(file_name),
                _ => None,
            };
            if let Some(name) = suggested {
                dialog = dialog.set_file_name(name);
            }
            let dialog = match kind {
                DialogKind::OpenMedia => dialog.add_filter("Media", MEDIA_EXTS),
                DialogKind::LoadSubs => dialog.add_filter("Subtitles", SUBTITLE_EXTS),
                DialogKind::PickAudio => dialog.add_filter("Audio", AUDIO_EXTS),
                DialogKind::PickImage => dialog.add_filter("Image", IMAGE_EXTS),
                DialogKind::Export { .. }
                | DialogKind::PickSidecarRoot
                | DialogKind::PickRenderOutput { .. }
                | DialogKind::PickBurnOutput { .. } => dialog,
            };
            // Unify all three opaque future types behind one box.
            enum Pick {
                Save,
                File,
                Folder,
            }
            async fn run(dialog: rfd::AsyncFileDialog, pick: Pick) -> Option<rfd::FileHandle> {
                match pick {
                    Pick::Save => dialog.save_file().await,
                    Pick::File => dialog.pick_file().await,
                    Pick::Folder => dialog.pick_folder().await,
                }
            }
            let pick = match kind {
                DialogKind::Export { .. }
                | DialogKind::PickRenderOutput { .. }
                | DialogKind::PickBurnOutput { .. } => Pick::Save,
                DialogKind::PickSidecarRoot => Pick::Folder,
                _ => Pick::File,
            };
            self.dialog_future = Some((kind, Box::pin(run(dialog, pick))));
        }
        let Some((kind, future)) = &mut self.dialog_future else {
            return;
        };
        let mut cx = std::task::Context::from_waker(std::task::Waker::noop());
        match future.as_mut().poll(&mut cx) {
            std::task::Poll::Ready(handle) => {
                let (kind, handle) = (kind.clone(), handle);
                self.dialog_future = None;
                self.apply_dialog_result(kind, handle, ctx);
            }
            std::task::Poll::Pending => {
                // Keep repainting so the future's callback can wake us.
                ctx.request_repaint_after(std::time::Duration::from_millis(200));
            }
        }
    }

    fn apply_dialog_result(
        &mut self,
        kind: DialogKind,
        handle: Option<rfd::FileHandle>,
        ctx: &egui::Context,
    ) {
        let Some(path) = handle.map(|h| h.path().to_path_buf()) else {
            return; // user cancelled
        };
        match kind {
            DialogKind::OpenMedia => {
                self.playlist = vec![path.clone()];
                self.playlist_index = 0;
                self.open_file(path);
            }
            DialogKind::LoadSubs => self.load_subtitles(&path),
            DialogKind::PickAudio => match media_tools::probe::probe(&path) {
                Ok(info) if info.duration > 0.0 => {
                    self.render_audio = Some(path.clone());
                    self.render_audio_duration = info.duration;
                    self.render_trim = (0.0, info.duration);
                    self.render_note = None;
                }
                Ok(_) => {
                    self.render_note = Some("that file has no measurable audio length".into());
                }
                Err(e) => self.render_note = Some(format!("could not probe audio: {e:#}")),
            },
            DialogKind::PickImage => self.render_image = Some(path),
            DialogKind::PickRenderOutput { .. } => self.start_render(path),
            DialogKind::PickBurnOutput { .. } => self.start_burn(path),
            DialogKind::PickSidecarRoot => {
                self.settings.sidecar_root = Some(path.clone());
                if let Err(e) = self.settings.save() {
                    self.gen_error = Some(format!("could not save settings: {e:#}"));
                }
                // Restart the generation worker so the new root takes effect
                // immediately; dropping the old worker shuts its thread down
                // (a running job is cancelled — same path as app exit).
                self.gen = GenWorker::start(workspace_root(self.settings.sidecar_root.as_deref()));
                let valid = path.join("sidecar").join("transcribe.py").is_file();
                self.gen_note = Some(if valid {
                    format!("sidecar folder set: {}", path.display())
                } else {
                    format!(
                        "sidecar folder set to {} — but there is no \
                         sidecar/transcribe.py in it; run sidecar/setup.sh there first",
                        path.display()
                    )
                });
            }
            DialogKind::Export { format, .. } => {
                let Some(doc) = &self.subs else {
                    return;
                };
                let mut export_doc = doc.clone();
                subtitle::apply_offset(&mut export_doc.cues, self.offset_ms);
                match subtitle::save_to_file(
                    &export_doc,
                    format,
                    &self.settings.prefix_pattern,
                    &path,
                ) {
                    Ok(()) => {
                        self.gen_note = Some(format!("exported {}", path.display()));
                        if format == subtitle::SubtitleFormat::Srt {
                            self.sub_path = Some(path.clone());
                        }
                    }
                    Err(e) => self.gen_error = Some(format!("{e:#}")),
                }
            }
        }
        // The sheet takes and returns focus cleanly, but make sure the
        // window is key again before the user touches the keyboard (F3).
        ctx.send_viewport_cmd(egui::ViewportCommand::Focus);
    }

    // ── Shortcuts (FR-6) ─────────────────────────────────────────────────

    pub fn handle_shortcuts(&mut self, ctx: &egui::Context) {
        if ctx.egui_wants_keyboard_input() {
            // Diagnostics (session-3: "cue editor doesn't open"): log every
            // suppressed E press so a stuck-focus case shows in the log.
            if ctx.input(|i| {
                i.events.iter().any(|e| {
                    matches!(
                        e,
                        egui::Event::Key {
                            key: egui::Key::E,
                            pressed: true,
                            ..
                        }
                    )
                })
            }) {
                tracing::info!(
                    "shortcut E suppressed — a widget holds keyboard focus \
                     (text_edit_focused={})",
                    ctx.text_edit_focused()
                );
            }
            return;
        }
        let keys: Vec<egui::Key> = ctx.input(|i| {
            i.events
                .iter()
                .filter_map(|e| match e {
                    egui::Event::Key {
                        key, pressed: true, ..
                    } => Some(*key),
                    _ => None,
                })
                .collect()
        });

        for key in keys {
            match key {
                egui::Key::Space => {
                    if let Some(p) = &self.player {
                        p.toggle_play();
                    }
                }
                egui::Key::ArrowLeft => self.nudge(-5.0),
                egui::Key::ArrowRight => self.nudge(5.0),
                egui::Key::J => self.nudge(-10.0),
                egui::Key::L => self.nudge(10.0),
                egui::Key::K => {
                    if let Some(p) = &self.player {
                        p.toggle_play();
                    }
                }
                egui::Key::ArrowDown => {
                    if let Some(p) = &self.player {
                        p.set_volume((p.volume() - 0.05).max(0.0));
                        self.volume = p.volume();
                    }
                }
                egui::Key::ArrowUp => {
                    if let Some(p) = &self.player {
                        p.set_volume((p.volume() + 0.05).min(1.0));
                        self.volume = p.volume();
                    }
                }
                egui::Key::F => self.toggle_fullscreen(ctx),
                egui::Key::Escape if self.fullscreen => self.toggle_fullscreen(ctx),
                egui::Key::S => self.nudge_offset(-50),
                egui::Key::D => self.nudge_offset(50),
                egui::Key::C => self.subs_visible = !self.subs_visible,
                egui::Key::E => {
                    tracing::info!(
                        "shortcut E — toggling editor (was_open={})",
                        self.show_cue_editor
                    );
                    self.show_cue_editor = !self.show_cue_editor;
                }
                _ => {}
            }
        }
    }

    pub fn toggle_fullscreen(&mut self, ctx: &egui::Context) {
        self.fullscreen = !self.fullscreen;
        ctx.send_viewport_cmd(egui::ViewportCommand::Fullscreen(self.fullscreen));
    }

    fn nudge(&mut self, delta: f64) {
        if let Some(p) = &mut self.player {
            p.seek((p.position() + delta).max(0.0));
        }
    }

    /// Advance to the next playlist entry (auto-advance at EOF or manual).
    pub fn play_next(&mut self) {
        if self.playlist_index + 1 < self.playlist.len() {
            self.playlist_index += 1;
            let next = self.playlist[self.playlist_index].clone();
            self.open_file(next);
        }
    }

    pub fn eof(&self) -> bool {
        self.player
            .as_ref()
            .is_some_and(|p| p.state() == PlayState::Eof)
    }
}

/// Cue hygiene for a freshly generated transcript, before it is saved or
/// shown: micro-fragments of one speaker merge and overlaps are trimmed
/// (`subtitle::normalize_cues`), so a burn-in never shows two cues at
/// once. Loaded subtitle files are deliberately not touched.
fn tidy_generated_cues(doc: &mut subtitle::SubtitleDocument) {
    let (merged, fixed) = subtitle::normalize_cues(&mut doc.cues, &subtitle::Hygiene::default());
    if merged > 0 || fixed > 0 {
        tracing::info!("transcript tidied: {merged} fragments merged, {fixed} cue ends trimmed");
    }
}

/// Rasterize the document's cues (offset applied) into transparent PNG
/// strips positioned for a `w×h` frame: centred horizontally, bottom
/// margin 5%, wrap width 92%. Shared by the video maker and burn-in so
/// both render identical text. Errors are user-presentable strings.
fn rasterize_cues(
    doc: &subtitle::SubtitleDocument,
    offset_ms: i64,
    prefix_pattern: &str,
    plate: bool,
    w: u32,
    h: u32,
) -> Result<Vec<StripInput>, String> {
    let Ok(font_path) = media_tools::textstrip::find_font() else {
        return Err("no usable font found — set MYVIDEO_FONT to a .ttf file".into());
    };
    let font_bytes =
        std::fs::read(&font_path).map_err(|e| format!("could not read the font: {e}"))?;
    let font_px = ((h as f64 * 0.055).round() as f32).max(12.0); // QDN SUB_FONT_PCT
    let margin_v = ((h as f64 * 0.05).round() as u32).max(10);
    let max_w = (w as f32) * 0.92;

    let strip_dir = std::env::temp_dir().join("myvideo-render");
    let stamp = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_millis())
        .unwrap_or(0);
    let mut doc = doc.clone();
    subtitle::apply_offset(&mut doc.cues, offset_ms);
    let mut cues = Vec::new();
    for (i, cue) in doc.cues.iter().enumerate() {
        let text = subtitle::render_cue_text(cue, prefix_pattern);
        if text.trim().is_empty() {
            continue;
        }
        let color = doc.cue_color(cue);
        let strip =
            media_tools::textstrip::render_strip(&font_bytes, &text, color, plate, font_px, max_w)
                .map_err(|e| format!("could not rasterize subtitles: {e:#}"))?;
        if strip.width == 0 || strip.height == 0 {
            continue;
        }
        let png = strip_dir.join(format!("{stamp}-{i}.png"));
        media_tools::textstrip::write_png(&png, &strip)
            .map_err(|e| format!("could not write strip: {e:#}"))?;
        cues.push(StripInput {
            png,
            start: cue.start,
            end: cue.end,
            x: (w.saturating_sub(strip.width)) / 2,
            y: h.saturating_sub(strip.height + margin_v),
        });
    }
    Ok(cues)
}

/// Resolve recorded speaker merges to their final targets: `3→1, 4→3`
/// becomes `3→1, 4→1`. Cycles (corrupt data) drop the offending entries
/// rather than looping forever.
fn resolved_merges(merges: &std::collections::BTreeMap<String, String>) -> Vec<(String, String)> {
    merges
        .keys()
        .map(|source| {
            let mut target = source.clone();
            for _ in 0..merges.len() {
                match merges.get(&target) {
                    Some(next) => target = next.clone(),
                    None => break,
                }
            }
            (source.clone(), target)
        })
        .filter(|(source, target)| source != target)
        .collect()
}

fn open_player(path: PathBuf) -> anyhow::Result<Player> {
    let info = media_tools::probe::probe(&path)?;
    if !info.has_video && !info.has_audio {
        anyhow::bail!("no playable streams found");
    }
    Player::open(path, info)
}

/// Find a same-named subtitle file next to the media (FR-2).
fn same_named_subtitle(media: &std::path::Path) -> Vec<PathBuf> {
    let base = media.with_extension("");
    SUBTITLE_EXTS
        .iter()
        .filter_map(|ext| {
            let p = PathBuf::from(format!("{}.{}", base.display(), ext));
            p.is_file().then_some(p)
        })
        .collect()
}

/// Locate the workspace root (where `sidecar/` lives).
/// 1. `MYVIDEO_PROJECT_ROOT` env override (for the .app bundle);
/// 2. the Settings `sidecar_root` folder, when it actually contains
///    `sidecar/transcribe.py` (for installed AppImage/.app without the
///    dev checkout — session 4);
/// 3. walk up from the compile-time crate manifest dir until a directory
///    containing `sidecar/transcribe.py` is found (correct for any
///    workspace layout — `crates/<crate>` needs two levels up);
/// 4. the executable's directory (last resort).
fn workspace_root(sidecar_root: Option<&std::path::Path>) -> PathBuf {
    if let Some(dir) = std::env::var_os("MYVIDEO_PROJECT_ROOT") {
        return PathBuf::from(dir);
    }
    if let Some(root) = sidecar_root {
        if root.join("sidecar").join("transcribe.py").is_file() {
            return root.to_path_buf();
        }
    }
    let manifest = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let mut dir: Option<&std::path::Path> = Some(manifest.as_path());
    while let Some(d) = dir {
        if d.join("sidecar").join("transcribe.py").is_file() {
            return d.to_path_buf();
        }
        dir = d.parent();
    }
    std::env::current_exe()
        .ok()
        .and_then(|p| p.parent().map(PathBuf::from))
        .unwrap_or_else(|| PathBuf::from("."))
}

pub fn fmt_time(secs: f64) -> String {
    let secs = secs.max(0.0);
    let h = (secs / 3600.0) as u64;
    let m = ((secs % 3600.0) / 60.0) as u64;
    let s = (secs % 60.0) as u64;
    if h > 0 {
        format!("{h}:{m:02}:{s:02}")
    } else {
        format!("{m}:{s:02}")
    }
}

impl eframe::App for MyVideoApp {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();
        crate::ui::handle_dropped_files(self, &ctx);
        self.handle_shortcuts(&ctx);
        self.pump_generation();
        self.pump_render();
        self.pump_burn();
        self.poll_dialogs(&ctx);
        self.autosave_tick();

        // Keep the progress bar live even when the video is paused and the
        // mouse is idle — worker events only surface on a repaint.
        if self.gen_progress.is_some()
            || !self.gen_queue.is_empty()
            || self.render_progress.is_some()
            || self.burn_progress.is_some()
        {
            ctx.request_repaint_after(std::time::Duration::from_millis(500));
        }

        if self.eof() && self.playlist_index + 1 < self.playlist.len() {
            self.play_next();
        }

        crate::ui::layout(self, ui, &ctx);
    }
}

impl Drop for MyVideoApp {
    fn drop(&mut self) {
        self.save_project_now();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn workspace_root_finds_the_sidecar() {
        // On this dev machine the walk-up must land on the real workspace
        // root (regression for the `crates/sidecar/` bug). CI without the
        // repo layout only gets the fallback — skip there.
        let root = workspace_root(None);
        if root.join("sidecar").join("transcribe.py").is_file() {
            assert_eq!(
                root,
                PathBuf::from(env!("CARGO_MANIFEST_DIR"))
                    .parent()
                    .and_then(|p| p.parent())
                    .expect("manifest parents")
                    .to_path_buf()
            );
        } else {
            eprintln!("skipping: sidecar not present relative to {root:?}");
        }
    }

    #[test]
    fn workspace_root_honors_the_settings_override() {
        // Session 4: installed apps point Settings at any folder holding
        // sidecar/transcribe.py; invalid folders fall through to the walk-up.
        let dir = tempfile::tempdir().expect("tempdir");
        std::fs::create_dir_all(dir.path().join("sidecar")).expect("mkdir");
        std::fs::write(dir.path().join("sidecar").join("transcribe.py"), b"").expect("write");

        let root = workspace_root(Some(dir.path()));
        assert_eq!(root, dir.path());

        // Missing the sidecar layout → ignored, dev walk-up wins.
        let empty = tempfile::tempdir().expect("tempdir");
        let root = workspace_root(Some(empty.path()));
        assert_ne!(root, empty.path());
    }

    #[test]
    fn resolved_merges_follow_chains_and_break_cycles() {
        let mut merges = std::collections::BTreeMap::new();
        merges.insert("3".to_string(), "1".to_string());
        merges.insert("4".to_string(), "3".to_string());
        let out = resolved_merges(&merges);
        assert!(out.contains(&("3".to_string(), "1".to_string())));
        assert!(
            out.contains(&("4".to_string(), "1".to_string())),
            "chain 4→3→1 resolves to 4→1"
        );

        // A cycle is cut instead of looping: a→b→a yields no usable merges.
        let mut cycle = std::collections::BTreeMap::new();
        cycle.insert("a".to_string(), "b".to_string());
        cycle.insert("b".to_string(), "a".to_string());
        assert!(resolved_merges(&cycle).is_empty());
    }

    #[test]
    fn load_subtitles_applies_recorded_merges() {
        let ctx = egui::Context::default();
        let mut app = MyVideoApp::for_tests(&ctx);

        // An SRT like the auto-saved one: two speakers, prefixes baked in.
        let dir = tempfile::tempdir().expect("tempdir");
        let srt = dir.path().join("v.srt");
        std::fs::write(
            &srt,
            "1\n00:00:00,000 --> 00:00:01,000\n[Rob]: hallo\n\n\
             2\n00:00:01,000 --> 00:00:02,000\n[Speaker 3]: hoi\n",
        )
        .expect("write srt");

        // The project records that Speaker 3 is also Rob.
        let mut project = Project::for_media(&dir.path().join("v.mp4"));
        project
            .speaker_merges
            .insert("spk_speaker_3".into(), "spk_rob".into());
        app.project = Some(project);

        app.load_subtitles(&srt);
        let doc = app.subs.clone().expect("doc loaded");
        assert!(
            doc.speakers.iter().all(|s| s.name != "Speaker 3"),
            "merged speaker gone from registry: {:?}",
            doc.speakers
        );
        assert!(doc
            .cues
            .iter()
            .all(|c| c.speaker_name.as_deref() == Some("Rob")));
        let colors: Vec<_> = doc.cues.iter().map(|c| doc.cue_color(c)).collect();
        assert_eq!(colors[0], colors[1], "both cues share Rob's color");
    }

    /// Burn-in rasterization: per-speaker colours, bottom-centre position
    /// math and the display offset applied to the strip windows.
    #[test]
    fn rasterize_cues_colors_positions_and_offset() {
        let mut doc = subtitle::SubtitleDocument::new();
        let a = doc.ensure_speaker("spk_a", "Rob");
        let b = doc.ensure_speaker("spk_b", "Nan");
        let mut cue_a = subtitle::Cue::new(10.0, 12.0, "hallo");
        cue_a.speaker_id = Some(a.clone());
        cue_a.speaker_name = Some("Rob".into());
        let mut cue_b = subtitle::Cue::new(12.0, 14.0, "hoi");
        cue_b.speaker_id = Some(b.clone());
        cue_b.speaker_name = Some("Nan".into());
        doc.cues.push(cue_a);
        doc.cues.push(cue_b);

        let (w, h) = (640u32, 360u32);
        let cues = rasterize_cues(&doc, 500, "{name}: {text}", false, w, h).expect("rasterize");
        assert_eq!(cues.len(), 2, "both cues rasterized");
        // Offset 500 ms shifts both windows later.
        assert!(
            (cues[0].start - 10.5).abs() < 0.01,
            "offset applied to start"
        );
        assert!((cues[0].end - 12.5).abs() < 0.01, "offset applied to end");
        // Bottom-centred: x centred, y = h − strip − 5% margin (18 px).
        assert!(
            cues[0].x > 0 && cues[0].x < w / 2,
            "roughly centred: {}",
            cues[0].x
        );
        assert!(
            cues[1].y <= h - 18,
            "sits above the bottom margin: {}",
            cues[1].y
        );

        // Strips exist on disk and are non-empty PNGs.
        for c in &cues {
            let meta = std::fs::metadata(&c.png).expect("strip png exists");
            assert!(meta.len() > 0, "non-empty strip: {}", c.png.display());
        }
    }

    /// Cue text edits are written back to the loaded subtitle file raw:
    /// prefixes re-applied, but NO display offset baked into the timings.
    #[test]
    fn text_edits_write_back_without_offset() {
        let ctx = egui::Context::default();
        let mut app = MyVideoApp::for_tests(&ctx);

        let dir = tempfile::tempdir().expect("tempdir");
        let srt = dir.path().join("v.srt");
        std::fs::write(
            &srt,
            "1\n00:00:10,000 --> 00:00:12,000\n[Rob]: homo-automation\n",
        )
        .expect("write srt");

        let mut project = Project::for_media(&dir.path().join("v.mp4"));
        project.subtitle_offset_ms = 500; // display-only; must NOT hit the file
        app.project = Some(project);
        app.load_subtitles(&srt);
        app.offset_ms = 500;

        // Simulate the editor's text change + dirty flag.
        if let Some(doc) = &mut app.subs {
            doc.cues[0].text = "home-automation".into();
        }
        app.sub_dirty = true;
        app.save_project_now();

        let written = std::fs::read_to_string(&srt).expect("read back");
        assert!(
            written.contains("[Rob]: home-automation"),
            "edited text with prefix written: {written}"
        );
        assert!(
            written.contains("00:00:10,000"),
            "timings stay raw (no offset baked): {written}"
        );
        assert!(!app.sub_dirty, "dirty flag cleared after write-back");
    }

    #[test]
    fn tidy_generated_cues_merges_fragments_and_removes_overlaps() {
        let mut doc = subtitle::SubtitleDocument::new();
        let mut a = subtitle::Cue::new(10.0, 10.4, "to, for the first time,");
        a.speaker_id = Some("SPEAKER_00".into());
        let mut b = subtitle::Cue::new(10.6, 13.0, "introduce that tool to some people");
        b.speaker_id = Some("SPEAKER_00".into());
        let mut c = subtitle::Cue::new(12.8, 13.6, "right.");
        c.speaker_id = Some("SPEAKER_01".into());
        doc.cues = vec![a, b, c];

        tidy_generated_cues(&mut doc);

        // The two fragments of SPEAKER_00 became one cue that now ends just
        // before the other speaker's interjection; that one keeps its colour.
        assert_eq!(doc.cues.len(), 2);
        assert_eq!(
            doc.cues[0].text,
            "to, for the first time, introduce that tool to some people"
        );
        assert!((doc.cues[0].end - 12.76).abs() < 1e-9);
        assert_eq!(doc.cues[1].speaker_id.as_deref(), Some("SPEAKER_01"));
        assert!((doc.cues[1].start - 12.8).abs() < 1e-9);
    }
}
