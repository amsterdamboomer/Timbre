//! MyVideo application state: player + subtitles + project persistence +
//! generation worker wiring. UI layout lives in [`crate::ui`].

use crate::gen::{GenEvent, GenSettings, GenWorker};
use crate::project::Project;
use crate::settings::Settings;
use eframe::egui;
use player_core::{PlayState, Player};
use std::path::PathBuf;
use std::time::Instant;
use subtitle::SubtitleDocument;

pub const MEDIA_EXTS: &[&str] = &["mp4", "mov", "mkv", "webm", "avi", "mp3", "wav", "m4a"];
pub const SUBTITLE_EXTS: &[&str] = &["srt", "vtt", "ass", "ssa"];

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
            project: None,
            settings,
            show_settings: false,
            gen: GenWorker::start(project_root),
            gen_progress: None,
            gen_queue: Vec::new(),
            gen_note: None,
            gen_error: None,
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
            project: None,
            settings,
            show_settings: false,
            gen: GenWorker::start(project_root),
            gen_progress: None,
            gen_queue: Vec::new(),
            gen_note: None,
            gen_error: None,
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
                // Re-apply project speaker names (AC-5 persistence).
                if let Some(project) = &self.project {
                    let renames: Vec<(String, String)> = project
                        .speaker_names
                        .iter()
                        .map(|(id, name)| (id.clone(), name.clone()))
                        .collect();
                    for (id, name) in renames {
                        doc.rename_speaker(&id, &name);
                    }
                }
                if let Some(project) = &mut self.project {
                    project.subtitle_path = Some(path.to_path_buf());
                }
                self.sub_path = Some(path.to_path_buf());
                self.subs = Some(doc);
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
                        self.subs = Some(doc);
                        self.sub_path = None; // unsaved document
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

    // ── Shortcuts (FR-6) ─────────────────────────────────────────────────

    pub fn handle_shortcuts(&mut self, ctx: &egui::Context) {
        if ctx.egui_wants_keyboard_input() {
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
                egui::Key::E => self.show_cue_editor = !self.show_cue_editor,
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
        self.autosave_tick();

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
}
