//! MyVideo application state: player + subtitles + project persistence +
//! generation worker wiring. UI layout lives in [`crate::ui`].

use crate::gen::{GenEvent, GenSettings, GenWorker};
use crate::project::Project;
use crate::settings::Settings;
use eframe::egui;
use player_core::{PlayState, Player};
use std::future::Future;
use std::path::PathBuf;
use std::pin::Pin;
use std::time::Instant;
use subtitle::SubtitleDocument;

pub const MEDIA_EXTS: &[&str] = &["mp4", "mov", "mkv", "webm", "avi", "mp3", "wav", "m4a"];
pub const SUBTITLE_EXTS: &[&str] = &["srt", "vtt", "ass", "ssa"];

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

    // Native file dialogs (async sheets — see DialogKind)
    pub dialog_request: Option<DialogKind>,
    dialog_future: Option<(DialogKind, DialogFuture)>,

    // Housekeeping
    last_autosave: Instant,
}

impl MyVideoApp {
    pub fn new(cc: &eframe::CreationContext<'_>) -> Self {
        cc.egui_ctx.set_theme(egui::Theme::Dark);
        let project_root = workspace_root();
        let settings = Settings::load();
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
            dialog_request: None,
            dialog_future: None,
            last_autosave: Instant::now(),
        }
    }

    /// Headless construction for in-crate UI tests (no eframe CreationContext).
    #[cfg(test)]
    pub(crate) fn for_tests(ctx: &egui::Context) -> Self {
        ctx.set_theme(egui::Theme::Dark);
        let project_root = workspace_root();
        let settings = Settings::load();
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

    /// Drain worker events once per frame.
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
                                self.sub_path = Some(out);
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
            if let DialogKind::Export { file_name, .. } = &kind {
                dialog = dialog.set_file_name(file_name);
            }
            let dialog = match kind {
                DialogKind::OpenMedia => dialog.add_filter("Media", MEDIA_EXTS),
                DialogKind::LoadSubs => dialog.add_filter("Subtitles", SUBTITLE_EXTS),
                DialogKind::Export { .. } => dialog,
            };
            // Unify both opaque future types behind one box.
            async fn run(dialog: rfd::AsyncFileDialog, save: bool) -> Option<rfd::FileHandle> {
                if save {
                    dialog.save_file().await
                } else {
                    dialog.pick_file().await
                }
            }
            let save = matches!(kind, DialogKind::Export { .. });
            self.dialog_future = Some((kind, Box::pin(run(dialog, save))));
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
/// 2. walk up from the compile-time crate manifest dir until a directory
///    containing `sidecar/transcribe.py` is found (correct for any
///    workspace layout — `crates/<crate>` needs two levels up);
/// 3. the executable's directory (last resort).
fn workspace_root() -> PathBuf {
    if let Some(dir) = std::env::var_os("MYVIDEO_PROJECT_ROOT") {
        return PathBuf::from(dir);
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
        self.poll_dialogs(&ctx);
        self.autosave_tick();

        // Keep the progress bar live even when the video is paused and the
        // mouse is idle — worker events only surface on a repaint.
        if self.gen_progress.is_some() || !self.gen_queue.is_empty() {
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
        let root = workspace_root();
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
}
