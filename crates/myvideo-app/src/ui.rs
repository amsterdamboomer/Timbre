//! UI layout: player screen with subtitle overlay, cue editor panel,
//! generation progress + queue, settings screen, drag-and-drop handling.

use crate::app::{fmt_time, MyVideoApp, MEDIA_EXTS, SUBTITLE_EXTS};
use eframe::egui;
use player_core::PlayState;
use std::path::PathBuf;

/// Test-only: rect + enabled-state of the 📝 Cues button in the last frame.
#[cfg(test)]
pub(crate) static DIAG_CUES_BUTTON: std::sync::Mutex<Option<(egui::Rect, bool)>> =
    std::sync::Mutex::new(None);

pub fn layout(app: &mut MyVideoApp, ui: &mut egui::Ui, ctx: &egui::Context) {
    egui::Panel::bottom("controls").show(ui, |ui| {
        controls(app, ui, ctx);
    });
    if app.show_cue_editor {
        egui::Panel::right("cues")
            .default_size(380.0)
            .min_size(280.0)
            .show(ui, |ui| {
                cue_editor(app, ui);
            });
    }
    egui::CentralPanel::no_frame()
        .frame(egui::Frame::NONE.fill(egui::Color32::BLACK))
        .show(ui, |ui| {
            video_area(app, ui);
        });
    if app.show_settings {
        settings_window(app, ctx);
    }
}

// ── Drag & drop (FR-2/FR-6) ───────────────────────────────────────────────

pub fn handle_dropped_files(app: &mut MyVideoApp, ctx: &egui::Context) {
    let dropped: Vec<PathBuf> = ctx.input(|i| {
        i.raw
            .dropped_files
            .iter()
            .map(|f| f.path().to_path_buf())
            .collect()
    });
    if dropped.is_empty() {
        return;
    }
    let media: Vec<PathBuf> = dropped
        .iter()
        .filter(|p| has_ext(p, MEDIA_EXTS))
        .cloned()
        .collect();
    let subs: Vec<PathBuf> = dropped
        .iter()
        .filter(|p| has_ext(p, SUBTITLE_EXTS))
        .cloned()
        .collect();

    if !media.is_empty() {
        app.playlist = media;
        app.playlist_index = 0;
        let first = app.playlist[0].clone();
        app.open_file(first);
    }
    // Dropped subtitle files attach to the open media.
    for sub in subs {
        app.load_subtitles(&sub);
    }
}

fn has_ext(p: &std::path::Path, exts: &[&str]) -> bool {
    p.extension()
        .and_then(|e| e.to_str())
        .map(|e| exts.contains(&e.to_ascii_lowercase().as_str()))
        .unwrap_or(false)
}

// ── Bottom control bar ────────────────────────────────────────────────────

fn controls(app: &mut MyVideoApp, ui: &mut egui::Ui, ctx: &egui::Context) {
    ui.add_space(4.0);
    ui.horizontal_wrapped(|ui| {
        open_menu(app, ui);

        let has_next = app.playlist_index + 1 < app.playlist.len();
        if ui
            .add_enabled(
                app.playlist.len() > 1 && has_next,
                egui::Button::new("Next ▶▶"),
            )
            .clicked()
        {
            app.play_next();
        }

        let (label, enabled) = match app.player.as_ref().map(|p| p.state()) {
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
            if let Some(p) = &app.player {
                p.toggle_play();
            }
        }

        // Seek bar: scrub locally, seek on release only.
        let pos = app.player.as_ref().map(|p| p.position()).unwrap_or(0.0);
        let dur = app.player.as_ref().map(|p| p.duration()).unwrap_or(0.0);
        let mut pos_display = pos;
        let response = ui.add_enabled(
            dur > 0.0,
            egui::Slider::new(&mut pos_display, 0.0..=dur.max(0.001)).show_value(false),
        );
        let pointer_down = ui.input(|i| i.pointer.primary_down());
        if response.drag_stopped() || (response.changed() && !pointer_down) {
            if let Some(p) = &mut app.player {
                p.seek(pos_display);
            }
        }
        ui.label(format!("{} / {}", fmt_time(pos), fmt_time(dur)));

        // Speed (FR-1: 0.25–4×).
        let speeds = [0.25, 0.5, 0.75, 1.0, 1.25, 1.5, 2.0, 3.0, 4.0];
        egui::ComboBox::from_id_salt("speed")
            .selected_text(format!("{:.2}×", app.speed))
            .width(74.0)
            .show_ui(ui, |ui| {
                for s in speeds {
                    if ui
                        .selectable_label((s - app.speed).abs() < 1e-9, format!("{s:.2}×"))
                        .clicked()
                    {
                        app.speed = s;
                        if let Some(p) = &mut app.player {
                            p.set_speed(s);
                        }
                    }
                }
            });

        // Volume + mute.
        let muted = app.player.as_ref().is_some_and(|p| p.is_muted());
        if ui.button(if muted { "🔇" } else { "🔊" }).clicked() {
            if let Some(p) = &app.player {
                p.toggle_mute();
            }
        }
        let mut vol = app.volume;
        let vol_response = ui.add_enabled(
            app.player.is_some(),
            egui::Slider::new(&mut vol, 0.0..=1.0).show_value(false),
        );
        if vol_response.changed() {
            if let Some(p) = &app.player {
                p.set_volume(vol);
            }
            app.volume = vol;
        }

        // Subtitles (FR-2/FR-3): toggle, load, offset.
        let has_subs = app.subs.is_some();
        if ui
            .add_enabled(
                has_subs,
                egui::Button::new(if app.subs_visible { "CC ✓" } else { "CC" }),
            )
            .clicked()
        {
            app.subs_visible = !app.subs_visible;
        }
        if ui.button("Load subs…").clicked() {
            if let Some(path) = rfd::FileDialog::new()
                .add_filter("Subtitles", SUBTITLE_EXTS)
                .pick_file()
            {
                app.load_subtitles(&path);
            }
        }
        ui.separator();
        ui.label("Offset");
        if ui.button("−50ms (S)").clicked() {
            app.nudge_offset(-50);
        }
        ui.label(format!("{} ms", app.offset_ms));
        if ui.button("+50ms (D)").clicked() {
            app.nudge_offset(50);
        }
        if ui.button("Reset").clicked() {
            app.offset_ms = 0;
        }

        // Generation (FR-4).
        if ui.button("✨ Generate subtitles…").clicked() {
            if let Some(media) = app.media_path.clone() {
                app.start_generation(media);
            } else {
                app.gen_error = Some("open a video or audio file first".into());
            }
        }
        if ui.button("⚙ Settings").clicked() {
            app.show_settings = true;
        }
        // Always visible (discoverability): grayed out until subtitles are
        // loaded — the E shortcut still opens the (empty) editor.
        let cues_resp = ui.add_enabled(has_subs, egui::Button::new("📝 Cues (E)"));
        #[cfg(test)]
        {
            *DIAG_CUES_BUTTON.lock().unwrap() = Some((cues_resp.rect, has_subs));
        }
        if cues_resp.clicked() {
            app.show_cue_editor = !app.show_cue_editor;
        }
        if ui.button("⛶").clicked() {
            app.toggle_fullscreen(ctx);
        }
    });

    // Generation progress row.
    generation_row(app, ui);
    ui.add_space(4.0);
}

fn open_menu(app: &mut MyVideoApp, ui: &mut egui::Ui) {
    ui.menu_button("Open…", |ui| {
        if ui.button("File…").clicked() {
            if let Some(path) = rfd::FileDialog::new()
                .add_filter("Media", MEDIA_EXTS)
                .pick_file()
            {
                app.playlist = vec![path.clone()];
                app.playlist_index = 0;
                app.open_file(path);
            }
        }
        let recents: Vec<PathBuf> = app.settings.recent.clone();
        if recents.is_empty() {
            ui.add_enabled(false, egui::Button::new("No recent files"));
        } else {
            ui.label("Recent:");
            for path in recents {
                let name = path.file_name().and_then(|n| n.to_str()).unwrap_or("?");
                if ui.button(name).clicked() {
                    app.playlist = vec![path.clone()];
                    app.playlist_index = 0;
                    app.open_file(path);
                }
            }
        }
    });
}

fn generation_row(app: &mut MyVideoApp, ui: &mut egui::Ui) {
    let Some(prog) = &app.gen_progress else {
        let mut note = app.gen_note.clone();
        if note.is_none() {
            if let Some(err) = &app.gen_error {
                note = Some(err.clone());
            }
        }
        if let Some(note) = note {
            ui.horizontal(|ui| {
                ui.small(icon_ok(&app.gen_error));
                ui.small(note);
            });
        } else if !app.gen_queue.is_empty() {
            ui.small(format!("queued: {} file(s)", app.gen_queue.len()));
        }
        return;
    };
    ui.horizontal(|ui| {
        ui.label(format!("✨ {} — {}", prog.name, prog.stage));
        let progress = egui::ProgressBar::new(f32::from(prog.percent) / 100.0)
            .show_percentage()
            .text(prog.message.clone());
        ui.add(progress);
        if ui.button("Cancel").clicked() {
            app.gen.cancel(&prog.job);
        }
        if !app.gen_queue.is_empty() {
            ui.small(format!("+{} queued", app.gen_queue.len()));
        }
    });
}

// ── Central video area + subtitle overlay ─────────────────────────────────

fn video_area(app: &mut MyVideoApp, ui: &mut egui::Ui) {
    // Take the newest frame and upload it to the texture.
    if let Some(player) = &mut app.player {
        if let Some(frame) = player.next_frame() {
            let image = egui::ColorImage::from_rgba_unmultiplied(
                [frame.w as usize, frame.h as usize],
                &frame.rgba,
            );
            let frame_size = egui::vec2(frame.w as f32, frame.h as f32);
            let fits = app
                .texture
                .as_ref()
                .is_some_and(|t| t.size_vec2() == frame_size);
            if fits {
                let mut tex = app.texture.clone().expect("fits checked above");
                tex.set(image, egui::TextureOptions::LINEAR);
            } else {
                app.texture = Some(ui.ctx().load_texture(
                    "video",
                    image,
                    egui::TextureOptions::LINEAR,
                ));
            }
        }
    }

    match (&app.texture, &app.error) {
        (Some(tex), _) => {
            let avail = ui.available_size();
            let tex_size = tex.size_vec2();
            let scale = (avail.x / tex_size.x).min(avail.y / tex_size.y);
            let size = egui::vec2(tex_size.x * scale, tex_size.y * scale);
            let response = ui.centered_and_justified(|ui| {
                ui.add(egui::Image::from_texture(tex).fit_to_exact_size(size))
            });
            let video_rect = response.response.rect;
            subtitle_overlay(app, ui, video_rect);
            legend(app, ui, video_rect);
            if app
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
}

/// Frame-accurate overlay (AC-2): active cues, prefixed per the pattern and
/// colored per speaker, painted directly over the video rect.
fn subtitle_overlay(app: &mut MyVideoApp, ui: &mut egui::Ui, video_rect: egui::Rect) {
    if !app.subs_visible {
        return;
    }
    let cues = app.active_cues();
    if cues.is_empty() {
        return;
    }
    let doc = app.subs.clone().expect("cues came from the doc");
    let pattern = app.settings.prefix_pattern.clone();
    let font = egui::FontId::proportional(app.settings.subtitle_font_size);

    let wrap_width = video_rect.width() * 0.84;
    let galleys: Vec<(std::sync::Arc<egui::Galley>, egui::Color32, String)> = cues
        .iter()
        .map(|cue| {
            let text = subtitle::render_cue_text(cue, &pattern);
            let rgb = doc.cue_color(cue);
            let color = egui::Color32::from_rgb(rgb[0], rgb[1], rgb[2]);
            let galley = ui.ctx().fonts_mut(|f| {
                f.layout_job(cue_layout(text.clone(), font.clone(), color, wrap_width))
            });
            (galley, color, text)
        })
        .collect();
    let total_height: f32 = galleys
        .iter()
        .map(|(g, _, _)| g.size().y + 4.0)
        .sum::<f32>()
        - 4.0;
    let mut y = video_rect.bottom() - 24.0 - total_height;
    for (galley, color, text) in galleys {
        let height = galley.size().y;
        let pos = egui::pos2(video_rect.center().x - galley.size().x / 2.0, y);
        // Drop shadow for readability on bright footage.
        let shadow = ui.ctx().fonts_mut(|f| {
            f.layout_job(cue_layout(
                text,
                font.clone(),
                egui::Color32::BLACK,
                wrap_width,
            ))
        });
        ui.painter()
            .galley(pos + egui::vec2(1.5, 1.5), shadow, egui::Color32::BLACK);
        ui.painter().galley(pos, galley, color);
        y += height + 4.0;
    }
}

fn cue_layout(
    text: String,
    font: egui::FontId,
    color: egui::Color32,
    wrap_width: f32,
) -> egui::text::LayoutJob {
    let mut job = egui::text::LayoutJob::default();
    job.append(
        &text,
        0.0,
        egui::TextFormat {
            font_id: font,
            color,
            ..Default::default()
        },
    );
    job.wrap.max_width = wrap_width;
    job
}

/// Small legend of speakers and their colors (FR-3), painted top-left.
fn legend(app: &mut MyVideoApp, ui: &mut egui::Ui, video_rect: egui::Rect) {
    if !app.subs_visible {
        return;
    }
    let Some(doc) = &app.subs else { return };
    if doc.speakers.is_empty() {
        return;
    }
    let painter = ui.painter().clone();
    let font = egui::FontId::proportional(13.0);
    let mut y = video_rect.top() + 14.0;
    for sp in &doc.speakers {
        let swatch = egui::Rect::from_min_size(
            egui::pos2(video_rect.left() + 12.0, y + 2.0),
            egui::vec2(10.0, 10.0),
        );
        painter.rect_filled(
            swatch,
            2.0,
            egui::Color32::from_rgb(sp.color[0], sp.color[1], sp.color[2]),
        );
        painter.text(
            egui::pos2(video_rect.left() + 28.0, y),
            egui::Align2::LEFT_TOP,
            &sp.name,
            font.clone(),
            egui::Color32::from_gray(220),
        );
        y += 18.0;
    }
}

// ── Cue editor panel (FR-4/FR-5, AC-5) ────────────────────────────────────

fn cue_editor(app: &mut MyVideoApp, ui: &mut egui::Ui) {
    ui.heading("Cues");
    if ui.button("Close (E)").clicked() {
        app.show_cue_editor = false;
        return;
    }
    ui.separator();

    // Speaker rename fields (AC-5: live update + persistence).
    let mut rename_finished = false;
    if let Some(doc) = &mut app.subs {
        let speakers = doc.speakers.clone();
        ui.label("Speakers — type to rename (applies to all cues):");
        for sp in &speakers {
            ui.horizontal(|ui| {
                let (rect, _) =
                    ui.allocate_exact_size(egui::vec2(12.0, 12.0), egui::Sense::hover());
                ui.painter().rect_filled(
                    rect,
                    2.0,
                    egui::Color32::from_rgb(sp.color[0], sp.color[1], sp.color[2]),
                );
                let mut name = sp.name.clone();
                let resp = ui.text_edit_singleline(&mut name);
                if resp.changed() && !name.trim().is_empty() {
                    doc.rename_speaker(&sp.id, &name);
                }
                if resp.lost_focus() {
                    rename_finished = true;
                }
            });
        }
        ui.separator();
    }
    if rename_finished {
        app.save_project_now();
    }

    // Export buttons (FR-5).
    ui.horizontal(|ui| {
        export_button(app, ui, subtitle::SubtitleFormat::Srt, "Export SRT");
        export_button(app, ui, subtitle::SubtitleFormat::Vtt, "Export VTT");
        export_button(app, ui, subtitle::SubtitleFormat::Ass, "Export ASS");
    });
    ui.separator();

    // Cue list.
    let Some(doc) = &app.subs else {
        ui.label("No subtitles loaded yet.");
        ui.small(
            "Drop a subtitle file (srt/vtt/ass), use “Load subs…”, or \
             ✨ Generate subtitles — speakers can be renamed here afterwards.",
        );
        return;
    };
    let pattern = app.settings.prefix_pattern.clone();
    egui::ScrollArea::vertical().show(ui, |ui| {
        for cue in &doc.cues {
            let name = doc.cue_speaker_name(cue).unwrap_or("");
            let rgb = doc.cue_color(cue);
            let color = egui::Color32::from_rgb(rgb[0], rgb[1], rgb[2]);
            ui.horizontal(|ui| {
                ui.monospace(fmt_time(cue.start));
                let text = subtitle::speaker::apply_prefix(&pattern, Some(name), &cue.text);
                ui.label(egui::RichText::new(text).color(color));
            });
        }
    });
}

fn export_button(
    app: &mut MyVideoApp,
    ui: &mut egui::Ui,
    format: subtitle::SubtitleFormat,
    label: &str,
) {
    if ui.button(label).clicked() {
        let Some(doc) = &app.subs else { return };
        let media = app
            .media_path
            .clone()
            .unwrap_or_else(|| PathBuf::from("subtitles"));
        let base = media.with_extension("");
        let ext = match format {
            subtitle::SubtitleFormat::Srt => "srt",
            subtitle::SubtitleFormat::Vtt => "vtt",
            subtitle::SubtitleFormat::Ass => "ass",
        };
        let default = PathBuf::from(format!("{}.{}", base.display(), ext));
        if let Some(out) = rfd::FileDialog::new()
            .set_file_name(
                default
                    .file_name()
                    .and_then(|n| n.to_str())
                    .unwrap_or("subtitles"),
            )
            .save_file()
        {
            // Apply the current offset to exported timings.
            let mut export_doc = doc.clone();
            subtitle::apply_offset(&mut export_doc.cues, app.offset_ms);
            match subtitle::save_to_file(&export_doc, format, &app.settings.prefix_pattern, &out) {
                Ok(()) => {
                    app.gen_note = Some(format!("exported {}", out.display()));
                    if format == subtitle::SubtitleFormat::Srt {
                        // Same-named SRT next to the video enables auto-load.
                        app.sub_path = Some(out.clone());
                    }
                }
                Err(e) => app.gen_error = Some(format!("{e:#}")),
            }
        }
    }
}

// ── Settings window (FR-7) ────────────────────────────────────────────────

fn settings_window(app: &mut MyVideoApp, ctx: &egui::Context) {
    let mut open = app.show_settings;
    let mut save_clicked = false;
    egui::Window::new("Settings")
        .open(&mut open)
        .default_width(420.0)
        .show(ctx, |ui| {
            ui.label("Transcription model");
            let models = ["tiny", "small", "medium", "large-v3"];
            egui::ComboBox::from_id_salt("model")
                .selected_text(&app.settings.model)
                .show_ui(ui, |ui| {
                    for m in models {
                        if ui.selectable_label(app.settings.model == m, m).clicked() {
                            app.settings.model = m.into();
                        }
                    }
                });

            ui.label("Language (empty = auto-detect)");
            ui.text_edit_singleline(&mut app.settings.language);

            ui.label("Hugging Face token (needed for speaker diarization)");
            ui.text_edit_singleline(&mut app.settings.hf_token);
            ui.small(
                "The token is stored locally (0600) and used only for the gated \
                 pyannote models. Create one at huggingface.co/settings/tokens.",
            );

            ui.checkbox(&mut app.settings.diarize, "Run speaker diarization");

            ui.separator();
            ui.label("Speaker prefix pattern ({name} placeholder)");
            ui.horizontal(|ui| {
                ui.text_edit_singleline(&mut app.settings.prefix_pattern);
                if ui.button(crate::settings::DEFAULT_PREFIX_PATTERN).clicked() {
                    app.settings.prefix_pattern = crate::settings::DEFAULT_PREFIX_PATTERN.into();
                }
                if ui.button(crate::settings::ALT_PREFIX_PATTERN).clicked() {
                    app.settings.prefix_pattern = crate::settings::ALT_PREFIX_PATTERN.into();
                }
            });

            ui.label("Subtitle font size");
            ui.add(
                egui::Slider::new(&mut app.settings.subtitle_font_size, 12.0..=64.0)
                    .show_value(true),
            );

            ui.separator();
            if ui.button("Save").clicked() {
                if let Err(e) = app.settings.save() {
                    app.gen_error = Some(format!("could not save settings: {e:#}"));
                }
                save_clicked = true;
            }
        });
    app.show_settings = open && !save_clicked;
}

fn icon_ok(is_error: &Option<String>) -> &'static str {
    if is_error.is_some() {
        "⚠"
    } else {
        "ℹ"
    }
}

// ── Headless UI diagnostics (temporary) ───────────────────────────────────
// ── Headless UI regression tests (egui Context driven directly) ───────────

#[cfg(test)]
mod ui_tests {
    use super::*;
    use crate::app::MyVideoApp;

    fn frame(app: &mut MyVideoApp, ctx: &egui::Context, events: Vec<egui::Event>) {
        let raw = egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(
                egui::pos2(0.0, 0.0),
                egui::vec2(1024.0, 640.0),
            )),
            events,
            ..Default::default()
        };
        let ctx2 = ctx.clone();
        let out = ctx.run_ui(raw, |ui| {
            app.handle_shortcuts(&ctx2);
            layout(app, ui, &ctx2);
        });
        out.drop_without_applying_deltas();
    }

    fn key(k: egui::Key) -> egui::Event {
        egui::Event::Key {
            key: k,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers: Default::default(),
        }
    }

    fn click(pos: egui::Pos2) -> Vec<egui::Event> {
        vec![
            egui::Event::PointerMoved(pos),
            egui::Event::PointerButton {
                pos,
                button: egui::PointerButton::Primary,
                pressed: true,
                modifiers: Default::default(),
            },
        ]
    }

    fn release(pos: egui::Pos2) -> Vec<egui::Event> {
        vec![egui::Event::PointerButton {
            pos,
            button: egui::PointerButton::Primary,
            pressed: false,
            modifiers: Default::default(),
        }]
    }

    fn app_with_subs() -> MyVideoApp {
        let ctx = egui::Context::default();
        let mut app = MyVideoApp::for_tests(&ctx);
        let mut doc = subtitle::SubtitleDocument::new();
        let sid = doc.ensure_speaker("spk_1", "Jan");
        let mut cue = subtitle::Cue::new(0.0, 5.0, "hallo wereld");
        cue.speaker_id = Some(sid);
        cue.speaker_name = Some("Jan".into());
        doc.cues.push(cue);
        app.subs = Some(doc);
        app
    }

    fn cues_button() -> Option<(egui::Rect, bool)> {
        *DIAG_CUES_BUTTON.lock().unwrap()
    }

    /// The 📝 Cues button is always visible, grayed out without subtitles,
    /// and a real click opens the editor (regression: the button used to be
    /// hidden entirely when no subtitles were loaded).
    #[test]
    fn cues_button_gray_without_subs_click_opens_editor() {
        let ctx = egui::Context::default();

        // With subs: enabled, click opens the editor.
        let mut app = app_with_subs();
        for _ in 0..3 {
            frame(&mut app, &ctx, vec![]);
        }
        let (rect, enabled) = cues_button().expect("button rendered with subs");
        assert!(enabled, "button enabled with subs");
        let pos = rect.center();
        frame(&mut app, &ctx, click(pos));
        frame(&mut app, &ctx, release(pos));
        assert!(app.show_cue_editor, "click opens the cue editor");

        // Without subs: still visible, but disabled — a click does nothing.
        DIAG_CUES_BUTTON.lock().unwrap().take();
        let mut bare = MyVideoApp::for_tests(&ctx);
        for _ in 0..3 {
            frame(&mut bare, &ctx, vec![]);
        }
        let (rect, enabled) = cues_button().expect("button rendered without subs");
        assert!(!enabled, "button grayed out without subs");
        let pos = rect.center();
        frame(&mut bare, &ctx, click(pos));
        frame(&mut bare, &ctx, release(pos));
        assert!(!bare.show_cue_editor, "disabled button ignores clicks");
    }

    /// The E shortcut opens the (empty) editor even without subtitles.
    #[test]
    fn e_opens_editor_with_and_without_subs() {
        let ctx = egui::Context::default();

        let mut bare = MyVideoApp::for_tests(&ctx);
        frame(&mut bare, &ctx, vec![key(egui::Key::E)]);
        assert!(bare.show_cue_editor, "E opens empty editor without subs");
        frame(&mut bare, &ctx, vec![key(egui::Key::E)]);
        assert!(!bare.show_cue_editor, "E closes it again");

        let mut app = app_with_subs();
        frame(&mut app, &ctx, vec![key(egui::Key::E)]);
        assert!(app.show_cue_editor, "E opens editor with subs");
    }
}
