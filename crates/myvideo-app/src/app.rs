//! The egui app shell: open/play/scrub UI around [`player_core::Player`].
//!
//! M1 scope: open a media file (picker or drag-and-drop), display video,
//! play/pause, seek bar, ±5 s, volume/mute, speed, fullscreen, playlist.

use eframe::egui;
use player_core::{PlayState, Player};
use std::path::PathBuf;

const MEDIA_EXTS: &[&str] = &["mp4", "mov", "mkv", "webm", "avi", "mp3", "wav", "m4a"];

pub struct MyVideoApp {
    player: Option<Player>,
    texture: Option<egui::TextureHandle>,
    error: Option<String>,
    /// Playlist of files opened together (consecutive playback, FR-6).
    playlist: Vec<PathBuf>,
    playlist_index: usize,
    speed: f64,
    volume: f32,
    fullscreen: bool,
}

impl MyVideoApp {
    pub fn new(cc: &eframe::CreationContext<'_>) -> Self {
        // Dark UI for long editing sessions (FR-6).
        cc.egui_ctx.set_theme(egui::Theme::Dark);
        Self {
            player: None,
            texture: None,
            error: None,
            playlist: Vec::new(),
            playlist_index: 0,
            speed: 1.0,
            volume: 0.9,
            fullscreen: false,
        }
    }

    fn open_file(&mut self, path: PathBuf) {
        tracing::info!("opening {}", path.display());
        match open_player(path.clone()) {
            Ok(player) => {
                player.set_volume(self.volume);
                self.error = None;
                self.texture = None;
                self.player = Some(player);
            }
            Err(e) => {
                tracing::error!("open failed: {e:#}");
                self.error = Some(format!("Could not open {}\n\n{e:#}", path.display()));
            }
        }
    }

    fn handle_dropped_files(&mut self, ctx: &egui::Context) {
        let dropped: Vec<PathBuf> = ctx.input(|i| {
            i.raw
                .dropped_files
                .iter()
                .map(|f| f.path().to_path_buf())
                .filter(|p| {
                    p.extension()
                        .and_then(|e| e.to_str())
                        .map(|e| MEDIA_EXTS.contains(&e.to_ascii_lowercase().as_str()))
                        .unwrap_or(false)
                })
                .collect()
        });
        if let Some(first) = dropped.first().cloned() {
            self.playlist = dropped;
            self.playlist_index = 0;
            self.open_file(first);
        }
    }

    fn handle_shortcuts(&mut self, ctx: &egui::Context) {
        // Skip global shortcuts while a text field has focus.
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
                _ => {}
            }
        }
    }

    fn toggle_fullscreen(&mut self, ctx: &egui::Context) {
        self.fullscreen = !self.fullscreen;
        ctx.send_viewport_cmd(egui::ViewportCommand::Fullscreen(self.fullscreen));
    }

    fn nudge(&mut self, delta: f64) {
        if let Some(p) = &mut self.player {
            p.seek((p.position() + delta).max(0.0));
        }
    }

    /// Advance to the next playlist entry (auto-advance at EOF or manual).
    fn play_next(&mut self) {
        if self.playlist_index + 1 < self.playlist.len() {
            self.playlist_index += 1;
            let next = self.playlist[self.playlist_index].clone();
            self.open_file(next);
        }
    }

    fn show_controls(&mut self, ui: &mut egui::Ui, ctx: &egui::Context) {
        egui::Panel::bottom("controls").show(ui, |ui| {
            ui.add_space(4.0);
            let pos = self.player.as_ref().map(|p| p.position()).unwrap_or(0.0);
            let dur = self.player.as_ref().map(|p| p.duration()).unwrap_or(0.0);

            ui.horizontal(|ui| {
                if ui.button("Open…").clicked() {
                    if let Some(path) = rfd::FileDialog::new()
                        .add_filter("Media", MEDIA_EXTS)
                        .pick_file()
                    {
                        self.playlist = vec![path.clone()];
                        self.playlist_index = 0;
                        self.open_file(path);
                    }
                }
                let has_next = self.playlist_index + 1 < self.playlist.len();
                if ui
                    .add_enabled(
                        self.playlist.len() > 1 && has_next,
                        egui::Button::new("Next ▶▶"),
                    )
                    .clicked()
                {
                    self.play_next();
                }

                let (label, enabled) = match self.player.as_ref().map(|p| p.state()) {
                    Some(PlayState::Playing) => ("⏸", true),
                    Some(PlayState::Paused) | Some(PlayState::Eof) => ("▶", true),
                    None => ("▶", false),
                };
                if ui
                    .add_enabled(
                        enabled,
                        egui::Button::new(label).min_size(egui::vec2(34.0, 0.0)),
                    )
                    .clicked()
                {
                    if let Some(p) = &self.player {
                        p.toggle_play();
                    }
                }

                // Seek bar: scrub locally, seek the player only on release
                // (a live seek would respawn ffmpeg on every drag tick).
                let mut pos_display = pos;
                let response = ui.add_enabled(
                    dur > 0.0,
                    egui::Slider::new(&mut pos_display, 0.0..=dur.max(0.001)).show_value(false),
                );
                let pointer_down = ui.input(|i| i.pointer.primary_down());
                if response.drag_stopped() || (response.changed() && !pointer_down) {
                    if let Some(p) = &mut self.player {
                        p.seek(pos_display);
                    }
                }
                ui.label(format!("{} / {}", fmt_time(pos), fmt_time(dur)));

                // Speed selector (FR-1: 0.25–4×).
                let speeds = [0.25, 0.5, 0.75, 1.0, 1.25, 1.5, 2.0, 3.0, 4.0];
                egui::ComboBox::from_id_salt("speed")
                    .selected_text(format!("{:.2}×", self.speed))
                    .width(74.0)
                    .show_ui(ui, |ui| {
                        for s in speeds {
                            if ui
                                .selectable_label((s - self.speed).abs() < 1e-9, format!("{s:.2}×"))
                                .clicked()
                            {
                                self.speed = s;
                                if let Some(p) = &mut self.player {
                                    p.set_speed(s);
                                }
                            }
                        }
                    });

                // Volume + mute.
                let muted = self.player.as_ref().is_some_and(|p| p.is_muted());
                if ui.button(if muted { "🔇" } else { "🔊" }).clicked() {
                    if let Some(p) = &self.player {
                        p.toggle_mute();
                    }
                }
                let mut vol = self.volume;
                if ui
                    .add_enabled(
                        self.player.is_some(),
                        egui::Slider::new(&mut vol, 0.0..=1.0).show_value(false),
                    )
                    .changed()
                {
                    if let Some(p) = &self.player {
                        p.set_volume(vol);
                    }
                    self.volume = vol;
                }

                if ui.button("⛶").clicked() {
                    self.toggle_fullscreen(ctx);
                }
            });
            ui.add_space(4.0);
        });
    }

    fn show_video(&mut self, ui: &mut egui::Ui) {
        egui::CentralPanel::no_frame()
            .frame(egui::Frame::NONE.fill(egui::Color32::BLACK))
            .show(ui, |ui| {
                // Take the newest frame and upload it to the texture.
                if let Some(player) = &mut self.player {
                    if let Some(frame) = player.next_frame() {
                        let image = egui::ColorImage::from_rgba_unmultiplied(
                            [frame.w as usize, frame.h as usize],
                            &frame.rgba,
                        );
                        let frame_size = egui::vec2(frame.w as f32, frame.h as f32);
                        let fits = self
                            .texture
                            .as_ref()
                            .is_some_and(|t| t.size_vec2() == frame_size);
                        if fits {
                            let mut tex = self.texture.clone().expect("fits checked above");
                            tex.set(image, egui::TextureOptions::LINEAR);
                        } else {
                            self.texture = Some(ui.ctx().load_texture(
                                "video",
                                image,
                                egui::TextureOptions::LINEAR,
                            ));
                        }
                    }
                }

                match (&self.texture, &self.error) {
                    (Some(tex), _) => {
                        let avail = ui.available_size();
                        let tex_size = tex.size_vec2();
                        let scale = (avail.x / tex_size.x).min(avail.y / tex_size.y);
                        let size = egui::vec2(tex_size.x * scale, tex_size.y * scale);
                        ui.centered_and_justified(|ui| {
                            ui.add(egui::Image::from_texture(tex).fit_to_exact_size(size));
                        });
                        // Keep the render loop running during playback.
                        if self
                            .player
                            .as_ref()
                            .is_some_and(|p| p.state() == PlayState::Playing)
                        {
                            ui.ctx().request_repaint();
                        }
                    }
                    (None, Some(err)) => {
                        ui.centered_and_justified(|ui| {
                            ui.colored_label(egui::Color32::from_rgb(255, 120, 120), err.clone());
                        });
                    }
                    (None, None) => {
                        ui.centered_and_justified(|ui| {
                            ui.heading("Drop a video or audio file here\nor click Open…");
                        });
                        ui.ctx()
                            .request_repaint_after(std::time::Duration::from_millis(250));
                    }
                }
            });
    }
}

fn open_player(path: PathBuf) -> anyhow::Result<Player> {
    let info = media_tools::probe::probe(&path)?;
    if !info.has_video && !info.has_audio {
        anyhow::bail!("no playable streams found");
    }
    Player::open(path, info)
}

fn fmt_time(secs: f64) -> String {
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
        self.handle_dropped_files(&ctx);
        self.handle_shortcuts(&ctx);

        // Auto-advance the playlist at EOF.
        if self
            .player
            .as_ref()
            .is_some_and(|p| p.state() == PlayState::Eof)
            && self.playlist_index + 1 < self.playlist.len()
        {
            self.play_next();
        }

        self.show_controls(ui, &ctx);
        self.show_video(ui);
    }
}
