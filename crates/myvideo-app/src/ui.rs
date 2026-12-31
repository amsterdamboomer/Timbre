//! UI layout: player screen with subtitle overlay, cue editor panel,
//! generation progress + queue, settings screen, drag-and-drop handling.

use crate::app::{fmt_time, MyVideoApp, MEDIA_EXTS, SUBTITLE_EXTS};
use eframe::egui;
use player_core::PlayState;
use std::path::PathBuf;

// Test-only: rect + enabled-state of the 📝 Cues button in the last frame.
// Thread-local: parallel test threads each drive their own egui Context.
#[cfg(test)]
thread_local! {
    // Rect + enabled-state of the 📝 Cues button in the last frame.
    pub(crate) static DIAG_CUES_BUTTON: std::cell::Cell<Option<(egui::Rect, bool)>> =
        const { std::cell::Cell::new(None) };

    // Rect of the first speaker-rename field while the editor shows.
    pub(crate) static DIAG_RENAME_RECT: std::cell::Cell<Option<egui::Rect>> =
        const { std::cell::Cell::new(None) };

    // Rect of the LAST speaker-rename field while the editor shows.
    pub(crate) static DIAG_LAST_RENAME_RECT: std::cell::Cell<Option<egui::Rect>> =
        const { std::cell::Cell::new(None) };

    // Rect of the first clickable cue row (None while the first cue edits).
    pub(crate) static DIAG_CUE_ROW_RECT: std::cell::Cell<Option<egui::Rect>> =
        const { std::cell::Cell::new(None) };
}

pub fn layout(app: &mut MyVideoApp, ui: &mut egui::Ui, ctx: &egui::Context) {
    egui::Panel::bottom("controls").show(ui, |ui| {
        controls(app, ui, ctx);
    });
    egui::CentralPanel::no_frame()
        .frame(egui::Frame::NONE.fill(egui::Color32::BLACK))
        .show(ui, |ui| {
            video_area(app, ui);
        });
    if app.show_cue_editor {
        // A floating window, not a side panel: side-panel state interacting
        // with the central panel produced invisible/broken layouts in live
        // sessions (session-3 screenshot). A window has its own layer and
        // rect, is draggable/resizable by the user, and always on top.
        // vscroll(false): egui windows don't scroll by default anyway — the
        // cue list below scrolls in its own area so the speakers section
        // stays visible (Patrick lost speakers 3/4/5 without it).
        let mut open = app.show_cue_editor;
        egui::Window::new("📝 Cues — speakers, rename here")
            .default_width(460.0)
            .vscroll(false)
            .open(&mut open)
            .show(ctx, |ui| {
                cue_editor(app, ui);
            });
        app.show_cue_editor = open;
    }
    if app.show_settings {
        settings_window(app, ctx);
    }
    if app.show_render_dialog {
        render_window(app, ctx);
    }
    if app.show_burn_dialog {
        burn_window(app, ctx);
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

#[expect(
    clippy::too_many_lines,
    clippy::cognitive_complexity,
    reason = "one egui builder lays out the transport bar; its branches mirror the playback states"
)]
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
            // Async sheet — synchronous rfd dialogs run a nested AppKit
            // modal loop that panics winit re-entrantly (session-3 crash).
            app.dialog_request = Some(crate::app::DialogKind::LoadSubs);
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
        // Rough runtime estimate (F5): CPU/int8 work-seconds per audio-second,
        // so long videos with big models don't surprise (session-2 incident).
        if let Some(p) = &app.player {
            let dur = p.duration();
            if dur > 0.0 {
                let est = dur * est_work_per_audio_sec(&app.settings.model, app.settings.diarize);
                let mut hint = format!(
                    "{}{} ⇒ ≈{}",
                    app.settings.model,
                    if app.settings.diarize {
                        " + diarize"
                    } else {
                        ""
                    },
                    fmt_time(est)
                );
                if est > 1800.0 && app.settings.model != "small" {
                    hint.push_str(" — tip: small is ~5× faster");
                }
                ui.small(hint).on_hover_text(
                    "Rough estimate for this machine (CPU int8); actual time \
                     varies with load. Change the model in ⚙ Settings.",
                );
            }
        }
        if ui.button("⚙ Settings").clicked() {
            app.show_settings = true;
        }
        if ui.button("🎬 Video…").clicked() {
            app.show_render_dialog = true;
        }
        // Burn-in (session 8): the loaded cues → into the open video.
        // Grayed out until a video AND subtitles are loaded — approval of
        // the cues (📝 Cues editor) is the gate before burning.
        let burn_ready = app.media_path.is_some() && app.subs.is_some();
        let burn_resp = ui.add_enabled(burn_ready, egui::Button::new("🔥 Burn-in…"));
        if burn_resp.clicked() {
            app.show_burn_dialog = true;
        }
        // Always visible (discoverability): grayed out until subtitles are
        // loaded — the E shortcut still opens the (empty) editor. The ✓
        // mirrors the CC button: the editor is a toggle, show its state.
        let cues_label = if app.show_cue_editor {
            "📝 Cues ✓ (E)"
        } else {
            "📝 Cues (E)"
        };
        let cues_resp = ui.add_enabled(has_subs, egui::Button::new(cues_label));
        #[cfg(test)]
        {
            DIAG_CUES_BUTTON.set(Some((cues_resp.rect, has_subs)));
        }
        if cues_resp.clicked() {
            tracing::info!(
                "Cues button clicked — toggling editor (has_subs={has_subs}, \
                 was_open={})",
                app.show_cue_editor
            );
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
            // Async sheet — synchronous rfd dialogs run a nested AppKit
            // modal loop that panics winit re-entrantly (session-3 crash).
            app.dialog_request = Some(crate::app::DialogKind::OpenMedia);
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

#[expect(
    clippy::too_many_lines,
    reason = "one egui builder lays out the whole cue-editor panel"
)]
fn cue_editor(app: &mut MyVideoApp, ui: &mut egui::Ui) {
    ui.heading("Cues");
    ui.separator();

    // Speaker rename fields (AC-5: live update + persistence). Fixed field
    // width so no widget can ever stretch beyond the window (session-3).
    let mut rename_finished = false;
    let mut merge_request: Option<(String, String)> = None;
    if let Some(doc) = &mut app.subs {
        let speakers = doc.speakers.clone();
        ui.label("Speakers — rename here; same person twice? merge:");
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
                let resp = ui.add(
                    egui::TextEdit::singleline(&mut name)
                        .desired_width(220.0)
                        .hint_text("speaker name"),
                );
                #[cfg(test)]
                {
                    if DIAG_RENAME_RECT.get().is_none() {
                        DIAG_RENAME_RECT.set(Some(resp.rect));
                    }
                    DIAG_LAST_RENAME_RECT.set(Some(resp.rect));
                }
                if resp.changed() && !name.trim().is_empty() {
                    doc.rename_speaker(&sp.id, &name);
                }
                if resp.lost_focus() {
                    rename_finished = true;
                }
                // W2: "this speaker is actually <other>" — the target's
                // color wins, so pick the row whose color you want to keep.
                let targets: Vec<&subtitle::Speaker> =
                    speakers.iter().filter(|o| o.id != sp.id).collect();
                if !targets.is_empty() {
                    egui::ComboBox::from_id_salt(("merge", sp.id.as_str()))
                        .width(96.0)
                        .selected_text("merge into…")
                        .show_ui(ui, |ui| {
                            for other in targets {
                                let label = format!("{} ({})", other.name, other.id);
                                if ui.selectable_label(false, label).clicked() {
                                    merge_request = Some((sp.id.clone(), other.id.clone()));
                                }
                            }
                        })
                        .response
                        .on_hover_text(
                            "Same person as this speaker? Merge them — \
                                        all cues move there and this color disappears.",
                        );
                }
            });
        }
        ui.separator();
    }
    if let Some((source, target)) = merge_request {
        let label = {
            let speakers = &app.subs.as_ref().expect("doc for merge").speakers;
            let name_of = |id: &str| {
                speakers
                    .iter()
                    .find(|s| s.id == id)
                    .map(|s| s.name.clone())
                    .unwrap_or_else(|| id.to_string())
            };
            format!("{} → {}", name_of(&source), name_of(&target))
        };
        if let Some(doc) = &mut app.subs {
            match doc.merge_speakers(&source, &target) {
                Ok(()) => {
                    if let Some(project) = &mut app.project {
                        project.speaker_merges.insert(source, target);
                    }
                    app.gen_note = Some(format!("merged {label}"));
                    app.save_project_now();
                }
                Err(e) => app.gen_error = Some(format!("merge failed: {e:#}")),
            }
        }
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

    // Cue list. Scrolls in its own capped area so the speakers section at
    // the top always stays visible; rows wrap so long cues never overflow
    // horizontally (session-3).
    let Some(doc) = &app.subs else {
        ui.label("No subtitles loaded yet.");
        ui.small(
            "Drop a subtitle file (srt/vtt/ass), use “Load subs…”, or \
             ✨ Generate subtitles — speakers can be renamed here afterwards.",
        );
        return;
    };
    let pattern = app.settings.prefix_pattern.clone();
    let editing = app.editing_cue;
    ui.small("Click a line to edit its text — saved automatically.");
    // Mutations collected during the immutable borrow, applied afterwards.
    let mut select_cue: Option<usize> = None;
    let mut pending_text: Option<(usize, String)> = None;
    let mut pending_speaker: Option<(usize, String)> = None;
    let mut end_edit = false;
    let mut first_cue_row: Option<egui::Rect> = None;
    let speakers_list = doc.speakers.clone();
    egui::ScrollArea::vertical()
        .id_salt("cue_list")
        .auto_shrink(false)
        .max_height(420.0)
        .show(ui, |ui| {
            for (i, cue) in doc.cues.iter().enumerate() {
                let name = doc.cue_speaker_name(cue).unwrap_or("");
                let rgb = doc.cue_color(cue);
                let color = egui::Color32::from_rgb(rgb[0], rgb[1], rgb[2]);
                if editing == Some(i) {
                    // Inline editor for the selected cue; text lands in the
                    // file via the dirty flag (autosave ≤5 s / app close).
                    ui.horizontal(|ui| {
                        ui.monospace(fmt_time(cue.start));
                        let mut text = cue.text.clone();
                        let resp = ui.add(
                            egui::TextEdit::singleline(&mut text)
                                .desired_width(300.0)
                                .font(egui::FontId::proportional(16.0))
                                .id_salt(("cue_edit", i))
                                .hint_text("cue text"),
                        );
                        // Autofocus once when the editor appears — but never
                        // steal focus on a frame where the user just clicked
                        // somewhere else.
                        let clicked_this_frame = ui.input(|i| i.pointer.any_click());
                        if !resp.has_focus() && !resp.lost_focus() && !clicked_this_frame {
                            resp.request_focus();
                        }
                        if resp.changed() && text != cue.text {
                            pending_text = Some((i, text));
                        }
                        if resp.lost_focus() {
                            end_edit = true;
                        }
                    });
                    continue;
                }
                // Timestamp before the text (same click behaviour: enter
                // edit mode); fixed width + monospace keeps rows aligned.
                let ts_label = ui.add_sized(
                    [62.0, 18.0],
                    egui::Label::new(
                        egui::RichText::new(fmt_time(cue.start))
                            .monospace()
                            .color(egui::Color32::from_gray(150)),
                    )
                    .sense(egui::Sense::click()),
                );
                if ts_label.clicked() {
                    select_cue = Some(i);
                }
                let text_label = ui.add(
                    egui::Label::new(
                        egui::RichText::new(subtitle::speaker::apply_prefix(
                            &pattern,
                            Some(name),
                            &cue.text,
                        ))
                        .color(color)
                        // 16 px: the editor text is the thing users actually
                        // read and fix — the default body size is too small
                        // (Patrick, 31-12). Overlay keeps its own slider.
                        .size(16.0),
                    )
                    .sense(egui::Sense::click()),
                );
                if first_cue_row.is_none() {
                    first_cue_row = Some(text_label.rect);
                }
                if text_label.clicked() {
                    select_cue = Some(i);
                }
                if text_label.hovered() {
                    ui.ctx().set_cursor_icon(egui::CursorIcon::Text);
                }
                // Manual speaker override — overlapping speech sometimes
                // merges two voices into one cue; here the user gets the
                // final say on who said a line.
                if !speakers_list.is_empty() {
                    egui::ComboBox::from_id_salt(("cue_spk", i))
                        .width(110.0)
                        .selected_text(if name.is_empty() { "—" } else { name })
                        .show_ui(ui, |ui| {
                            for sp in &speakers_list {
                                let selected = sp.id == cue.speaker_id.as_deref().unwrap_or("");
                                let label = format!("{} ({})", sp.name, sp.id);
                                if ui.selectable_label(selected, label).clicked() {
                                    pending_speaker = Some((i, sp.id.clone()));
                                }
                            }
                        })
                        .response
                        .on_hover_text("Assign this line to a speaker");
                }
            }
        });
    if select_cue.is_some() {
        app.editing_cue = select_cue;
    }
    if let Some((i, text)) = pending_text {
        if let Some(doc) = &mut app.subs {
            if let Some(c) = doc.cues.get_mut(i) {
                c.text = text;
            }
        }
        app.sub_dirty = true;
    }
    if let Some((i, target)) = pending_speaker {
        if let Some(doc) = &mut app.subs {
            if let Err(e) = doc.set_cue_speaker(i, &target) {
                app.gen_error = Some(format!("speaker reassign failed: {e:#}"));
            }
        }
        app.sub_dirty = true;
    }
    if end_edit {
        app.editing_cue = None;
    }
    #[cfg(test)]
    {
        DIAG_CUE_ROW_RECT.set(first_cue_row);
    }
}

fn export_button(
    app: &mut MyVideoApp,
    ui: &mut egui::Ui,
    format: subtitle::SubtitleFormat,
    label: &str,
) {
    if ui.button(label).clicked() {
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
        let file_name = default
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or("subtitles")
            .to_string();
        // Async sheet with the suggested name — the synchronous dialog ran
        // a nested AppKit modal loop that panicked winit (session-3 crash).
        app.dialog_request = Some(crate::app::DialogKind::Export { format, file_name });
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
            ui.label(format!("Timbre v{}", env!("CARGO_PKG_VERSION")));
            ui.separator();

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
            ui.label("Sidecar folder (Generate subtitles)");
            ui.horizontal(|ui| {
                let current = app
                    .settings
                    .sidecar_root
                    .clone()
                    .map(|p| p.display().to_string())
                    .unwrap_or_else(|| "(dev checkout — auto)".to_string());
                ui.add(
                    egui::Label::new(egui::RichText::new(current).weak())
                        .truncate()
                        .sense(egui::Sense::hover()),
                );
                if ui.button("Choose…").clicked() {
                    app.dialog_request = Some(crate::app::DialogKind::PickSidecarRoot);
                }
            });
            ui.small(
                "Folder that contains sidecar/transcribe.py — set this when \
                 running an installed app (AppImage/.app) so Generate works \
                 without the dev checkout.",
            );

            ui.separator();
            ui.label(
                "Speaker prefix pattern — {name} = placeholder for the \
                 speaker's name (applied to display and exports)",
            );
            ui.horizontal(|ui| {
                ui.text_edit_singleline(&mut app.settings.prefix_pattern);
                if ui.button(crate::settings::DEFAULT_PREFIX_PATTERN).clicked() {
                    app.settings.prefix_pattern = crate::settings::DEFAULT_PREFIX_PATTERN.into();
                }
                if ui.button(crate::settings::ALT_PREFIX_PATTERN).clicked() {
                    app.settings.prefix_pattern = crate::settings::ALT_PREFIX_PATTERN.into();
                }
            });
            // Live preview: makes the effect of edits — and mistakes —
            // visible immediately (session-2 incident).
            let preview = subtitle::speaker::apply_prefix(
                &app.settings.prefix_pattern,
                Some("Jan"),
                "Hallo wereld",
            );
            ui.small(format!("Preview:  {preview}"));
            if !app.settings.prefix_pattern.contains("{name}") {
                ui.colored_label(
                    egui::Color32::from_rgb(255, 160, 120),
                    "Without {name} the speaker's name is not shown.",
                );
            }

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

// ── Video maker window (phase B) ──────────────────────────────────────────

fn backing_label(b: media_tools::render::BackingStyle) -> &'static str {
    match b {
        media_tools::render::BackingStyle::None => "None",
        media_tools::render::BackingStyle::Banner => "Black banner (band under the text)",
        media_tools::render::BackingStyle::Plate => "Black plate (box per line)",
    }
}

fn fit_label(f: media_tools::render::FitMode) -> &'static str {
    match f {
        media_tools::render::FitMode::Contain => "Contain (letterbox)",
        media_tools::render::FitMode::Cover => "Cover (crop)",
    }
}

fn path_label(p: &Option<std::path::PathBuf>) -> String {
    p.as_ref()
        .and_then(|p| p.file_name())
        .map(|s| s.to_string_lossy().to_string())
        .unwrap_or_else(|| "none".into())
}

#[expect(
    clippy::too_many_lines,
    reason = "one egui pass lays out every panel of the window in reading order"
)]
fn render_window(app: &mut MyVideoApp, ctx: &egui::Context) {
    use media_tools::render::{BackingStyle, FitMode};
    let mut open = app.show_render_dialog;
    egui::Window::new("Make video")
        .open(&mut open)
        .default_width(460.0)
        .show(ctx, |ui| {
            ui.label("Compose audio + a background image + the loaded subtitles into an mp4.");

            ui.horizontal(|ui| {
                ui.label("Audio:");
                ui.add(
                    egui::Label::new(egui::RichText::new(path_label(&app.render_audio)).weak())
                        .truncate()
                        .sense(egui::Sense::hover()),
                );
                if ui.button("Choose…").clicked() {
                    app.dialog_request = Some(crate::app::DialogKind::PickAudio);
                }
            });
            ui.horizontal(|ui| {
                ui.label("Image:");
                ui.add(
                    egui::Label::new(egui::RichText::new(path_label(&app.render_image)).weak())
                        .truncate()
                        .sense(egui::Sense::hover()),
                );
                if ui.button("Choose…").clicked() {
                    app.dialog_request = Some(crate::app::DialogKind::PickImage);
                }
            });

            ui.separator();
            ui.horizontal(|ui| {
                ui.label("Subtitle backing:");
                egui::ComboBox::from_id_salt("render_backing")
                    .selected_text(backing_label(app.render_backing))
                    .show_ui(ui, |ui| {
                        for b in [
                            BackingStyle::Plate,
                            BackingStyle::Banner,
                            BackingStyle::None,
                        ] {
                            if ui
                                .selectable_label(app.render_backing == b, backing_label(b))
                                .clicked()
                            {
                                app.render_backing = b;
                            }
                        }
                    });
            });
            ui.small(
                "Plate = opaque black box behind every line; banner = \
                 semi-transparent band across the bottom.",
            );

            ui.horizontal(|ui| {
                ui.label("Background fit:");
                egui::ComboBox::from_id_salt("render_fit")
                    .selected_text(fit_label(app.render_fit))
                    .show_ui(ui, |ui| {
                        for f in [FitMode::Cover, FitMode::Contain] {
                            if ui
                                .selectable_label(app.render_fit == f, fit_label(f))
                                .clicked()
                            {
                                app.render_fit = f;
                            }
                        }
                    });
                ui.label("Resolution:");
                egui::ComboBox::from_id_salt("render_res")
                    .selected_text(if app.render_hd {
                        "1920 × 1080"
                    } else {
                        "1280 × 720"
                    })
                    .show_ui(ui, |ui| {
                        ui.selectable_value(&mut app.render_hd, false, "1280 × 720");
                        ui.selectable_value(&mut app.render_hd, true, "1920 × 1080");
                    });
            });

            if app.render_audio.is_some() && app.render_audio_duration > 0.0 {
                let dur = app.render_audio_duration;
                let mut trim = app.render_trim;
                ui.add(egui::Slider::new(&mut trim.0, 0.0..=dur).text("start"));
                ui.add(egui::Slider::new(&mut trim.1, 0.0..=dur).text("end"));
                if trim.1 <= trim.0 {
                    trim.1 = dur;
                }
                app.render_trim = trim;
                ui.small(format!(
                    "Trim: {} → {} of {}",
                    fmt_time(trim.0),
                    fmt_time(trim.1),
                    fmt_time(dur)
                ));
            }

            ui.separator();
            let ready = app.render_audio.is_some()
                && app.render_image.is_some()
                && app.subs.is_some()
                && app.render.is_none();
            if app.subs.is_none() {
                ui.small("Load subtitles first (Load subs… / ✨ Generate).");
            }
            let render_resp = ui.add_enabled(ready, egui::Button::new("Render mp4"));
            if render_resp.clicked() {
                let stem = app
                    .render_audio
                    .as_ref()
                    .and_then(|p| p.file_stem())
                    .map(|s| s.to_string_lossy().to_string())
                    .unwrap_or_else(|| "timbre".into());
                app.dialog_request = Some(crate::app::DialogKind::PickRenderOutput {
                    file_name: format!("{stem}.mp4"),
                });
            }

            if let Some(percent) = app.render_progress {
                ui.add(egui::ProgressBar::new(f32::from(percent) / 100.0).show_percentage());
                if ui.button("Cancel").clicked() {
                    if let Some(worker) = &app.render {
                        worker.cancel();
                    }
                }
            }
            if let Some(note) = &app.render_note {
                ui.small(note);
            }
        });
    app.show_render_dialog = open;
}

/// The burn-in approval dialog: shows exactly what will be baked into the
/// open video (cue count, speakers, backing) and only starts after an
/// explicit pick of the output file — reviewing the cues in 📝 Cues is the
/// approval step; this window makes the consequences visible.
fn burn_window(app: &mut MyVideoApp, ctx: &egui::Context) {
    use media_tools::render::BackingStyle;
    let mut open = app.show_burn_dialog;
    egui::Window::new("Burn subtitles into video")
        .open(&mut open)
        .default_width(460.0)
        .show(ctx, |ui| {
            ui.label(
                "Bake the coloured speaker subtitles into the OPEN video. \
                 A new mp4 is written next to it — the original stays untouched.",
            );

            ui.horizontal(|ui| {
                ui.label("Video:");
                ui.add(
                    egui::Label::new(egui::RichText::new(path_label(&app.media_path)).weak())
                        .truncate()
                        .sense(egui::Sense::hover()),
                );
            });

            if let Some(doc) = &app.subs {
                let speakers: Vec<&str> = doc.speakers.iter().map(|s| s.name.as_str()).collect();
                ui.small(format!(
                    "{} cues, {} speaker{}: {}",
                    doc.cues.len(),
                    speakers.len(),
                    if speakers.len() == 1 { "" } else { "s" },
                    speakers.join(", ")
                ));
            }

            ui.separator();
            ui.horizontal(|ui| {
                ui.label("Subtitle backing:");
                egui::ComboBox::from_id_salt("burn_backing")
                    .selected_text(backing_label(app.burn_backing))
                    .show_ui(ui, |ui| {
                        for b in [
                            BackingStyle::Banner,
                            BackingStyle::Plate,
                            BackingStyle::None,
                        ] {
                            if ui
                                .selectable_label(app.burn_backing == b, backing_label(b))
                                .clicked()
                            {
                                app.burn_backing = b;
                            }
                        }
                    });
            });
            ui.small(
                "Plate = opaque black box behind every line; banner = \
                 semi-transparent band across the bottom.",
            );

            ui.separator();
            ui.small(
                "This burns exactly the cues you see now — your renames, \
                 merges, text edits and the subtitle offset included. \
                 Check them in 📝 Cues first.",
            );

            let ready = app.media_path.is_some() && app.subs.is_some() && app.burn.is_none();
            let burn_resp = ui.add_enabled(ready, egui::Button::new("Burn into video…"));
            if burn_resp.clicked() {
                let stem = app
                    .media_path
                    .as_ref()
                    .and_then(|p| p.file_stem())
                    .map(|s| s.to_string_lossy().to_string())
                    .unwrap_or_else(|| "timbre".into());
                app.dialog_request = Some(crate::app::DialogKind::PickBurnOutput {
                    file_name: format!("{stem} (timbre).mp4"),
                });
            }

            if let Some(percent) = app.burn_progress {
                ui.add(egui::ProgressBar::new(f32::from(percent) / 100.0).show_percentage());
                if ui.button("Cancel").clicked() {
                    if let Some(worker) = &app.burn {
                        worker.cancel();
                    }
                }
            }
            if let Some(note) = &app.burn_note {
                ui.small(note);
            }
        });
    app.show_burn_dialog = open;
}

fn icon_ok(is_error: &Option<String>) -> &'static str {
    if is_error.is_some() {
        "⚠"
    } else {
        "ℹ"
    }
}

/// Rough CPU/int8 estimate: transcription work-seconds per second of audio
/// (session-2 measurements: large-v3 ≈ realtime, small ≈ 4–5× faster).
/// Diarization adds roughly a third of a second per audio-second.
fn est_work_per_audio_sec(model: &str, diarize: bool) -> f64 {
    let asr = match model {
        "tiny" => 0.10,
        "small" => 0.20,
        "medium" => 0.45,
        _ => 1.0, // large-v3 and unknowns: conservative
    };
    asr + f64::from(diarize) * 0.35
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
        DIAG_CUES_BUTTON.get()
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
        DIAG_CUES_BUTTON.take();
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

    #[test]
    fn estimate_orders_models_sensibly() {
        assert_eq!(est_work_per_audio_sec("small", false), 0.20);
        assert!(
            est_work_per_audio_sec("tiny", false) < est_work_per_audio_sec("small", false),
            "tiny faster than small"
        );
        assert!(
            est_work_per_audio_sec("small", false) < est_work_per_audio_sec("medium", false),
            "small faster than medium"
        );
        assert!(
            est_work_per_audio_sec("medium", false) < est_work_per_audio_sec("large-v3", false),
            "medium faster than large-v3"
        );
        assert!(
            est_work_per_audio_sec("large-v3", false) < est_work_per_audio_sec("large-v3", true),
            "diarization adds work"
        );
        // Unknown model names get the conservative (slowest) estimate.
        assert_eq!(
            est_work_per_audio_sec("whatever", false),
            est_work_per_audio_sec("large-v3", false)
        );
    }

    /// Reproduction of the session-3 "cue editor doesn't open" report: click
    /// into a speaker-rename field (it grabs keyboard focus), close the
    /// editor, then press E. If the stale focus survives the editor hiding,
    /// `egui_wants_keyboard_input` stays true and the shortcut is dead.
    #[test]
    fn e_survives_stale_rename_field_focus() {
        let ctx = egui::Context::default();
        let mut app = app_with_subs();

        // Open the editor and let the rename field rect settle.
        frame(&mut app, &ctx, vec![key(egui::Key::E)]);
        for _ in 0..3 {
            DIAG_RENAME_RECT.take();
            frame(&mut app, &ctx, vec![]);
        }
        let rename_rect = DIAG_RENAME_RECT.get().expect("rename field");
        let pos = rename_rect.center();

        // Click into the rename field — egui gives it keyboard focus.
        frame(&mut app, &ctx, click(pos));
        frame(&mut app, &ctx, release(pos));
        for _ in 0..2 {
            frame(&mut app, &ctx, vec![]);
        }
        assert!(
            ctx.text_edit_focused(),
            "rename field should hold keyboard focus after click"
        );

        // Close the editor with the Cues button (the field disappears).
        let (rect, _) = cues_button().expect("cues button");
        let bpos = rect.center();
        frame(&mut app, &ctx, click(bpos));
        frame(&mut app, &ctx, release(bpos));
        assert!(!app.show_cue_editor, "button closes the editor");
        for _ in 0..3 {
            frame(&mut app, &ctx, vec![]);
        }

        eprintln!(
            "after editor close: wants_kb={} text_edit_focused={}",
            ctx.egui_wants_keyboard_input(),
            ctx.text_edit_focused()
        );

        // Press E — the editor must open even though a (now gone) rename
        // field held focus a moment ago.
        frame(&mut app, &ctx, vec![key(egui::Key::E)]);
        assert!(
            app.show_cue_editor,
            "E must open the editor after the rename field disappeared"
        );
    }

    /// Patrick's report: after renaming two speakers he could not reach
    /// speakers 3/4/2 — the window didn't scroll, so the remaining rename
    /// fields were unreachable. With the cue list in its own capped scroll
    /// area, ALL rename fields must sit together in the pinned top section
    /// (their vertical spread stays small regardless of speaker count).
    #[test]
    fn all_rename_fields_stay_visible_together() {
        let ctx = egui::Context::default();
        let mut app = MyVideoApp::for_tests(&ctx);
        let mut doc = subtitle::SubtitleDocument::new();
        for (id, name) in [
            ("SPEAKER_00", "Speaker 1"),
            ("SPEAKER_01", "Speaker 2"),
            ("SPEAKER_02", "Speaker 3"),
            ("SPEAKER_03", "Speaker 4"),
            ("SPEAKER_04", "Speaker 5"),
        ] {
            let sid = doc.ensure_speaker(id, name);
            let mut cue = subtitle::Cue::new(0.0, 5.0, "tekst");
            cue.speaker_id = Some(sid);
            cue.speaker_name = Some(name.into());
            doc.cues.push(cue);
        }
        app.subs = Some(doc);

        frame(&mut app, &ctx, vec![key(egui::Key::E)]);
        for _ in 0..4 {
            frame(&mut app, &ctx, vec![]);
        }
        let first = DIAG_RENAME_RECT.get().expect("first rename rect");
        let last = DIAG_LAST_RENAME_RECT.get().expect("last rename rect");
        eprintln!("first {first:?}  last {last:?}");
        let spread = last.bottom() - first.top();
        assert!(
            spread < 250.0,
            "all 5 rename fields must sit together in the pinned section \
             (spread={spread}) — unreachable fields are the session-3 bug"
        );
    }

    /// Session-3 screenshot: the cue panel's speaker section ended up
    /// off-screen. The editor is now a floating Window; verify the rename
    /// fields land at a sane position and width inside it.
    #[test]
    fn rename_fields_lay_out_inside_the_editor_window() {
        let ctx = egui::Context::default();
        let mut app = app_with_subs();

        frame(&mut app, &ctx, vec![key(egui::Key::E)]);
        for i in 0..4 {
            DIAG_RENAME_RECT.take();
            frame(&mut app, &ctx, vec![]);
            if i == 3 {
                let rename = DIAG_RENAME_RECT.get().expect("rename rect");
                eprintln!("rename field rect: {rename:?} (window is 1024 wide)");
            }
        }
        let rename = DIAG_RENAME_RECT.get().expect("rename rect");
        // Fixed width holds, and the field sits inside the editor window's
        // 460px width (headless the window defaults to the top-left, so
        // left≈43 is correct; what must NOT happen is a full-screen stretch).
        assert!(
            rename.width() <= 320.0 && rename.left() >= 20.0,
            "rename field sane position/width (rect={rename:?})"
        );
    }

    /// Clicking a cue row selects it for inline text editing; typed text
    /// lands in the document (write-back to file is covered by the app
    /// test `text_edits_write_back_without_offset`).
    #[test]
    fn clicking_cue_row_enables_text_editing() {
        let ctx = egui::Context::default();
        let mut app = app_with_subs();

        frame(&mut app, &ctx, vec![key(egui::Key::E)]);
        DIAG_CUE_ROW_RECT.take();
        frame(&mut app, &ctx, vec![]);
        let row = DIAG_CUE_ROW_RECT.get().expect("cue row rendered");
        let pos = row.center();

        frame(&mut app, &ctx, click(pos));
        frame(&mut app, &ctx, release(pos));
        frame(&mut app, &ctx, vec![]);
        eprintln!(
            "after click frames: editing_cue={:?} pos={pos:?} row_rect={row:?}",
            app.editing_cue
        );
        assert_eq!(app.editing_cue, Some(0), "click selects the cue");

        // Type into the now-open singleline editor.
        let text_events: Vec<egui::Event> = "XYZ"
            .chars()
            .map(|c| egui::Event::Text(c.to_string()))
            .collect();
        for e in text_events {
            frame(&mut app, &ctx, vec![e]);
        }
        frame(&mut app, &ctx, vec![]);
        let doc = app.subs.clone().expect("doc");
        assert!(
            doc.cues[0].text.ends_with("XYZ"),
            "typed text landed in the cue (cursor at end): {:?}",
            doc.cues[0].text
        );

        // Clicking elsewhere (focus lost) closes the editor.
        frame(&mut app, &ctx, click(egui::pos2(10.0, 400.0)));
        frame(&mut app, &ctx, release(egui::pos2(10.0, 400.0)));
        for _ in 0..2 {
            frame(&mut app, &ctx, vec![]);
        }
        assert_eq!(app.editing_cue, None, "focus loss ends editing");
    }

    /// Session-3 report: after clicking Load subs… (12:05/12:08 log), E no
    /// longer opened the editor. In egui 0.37 a clicked BUTTON can take
    /// focus; `egui_wants_keyboard_input` is then true forever and the
    /// shortcut guard suppresses every key. Check exactly that.
    #[test]
    fn e_dead_after_clicking_a_button() {
        let ctx = egui::Context::default();
        let mut app = app_with_subs();

        // Settle, then click the Cues button (an ordinary button) — the
        // editor opens; the question is what the click did to focus.
        for _ in 0..3 {
            frame(&mut app, &ctx, vec![]);
        }
        let (rect, _) = cues_button().expect("cues button");
        let pos = rect.center();
        frame(&mut app, &ctx, click(pos));
        frame(&mut app, &ctx, release(pos));
        assert!(app.show_cue_editor, "click 1 opens editor");
        for _ in 0..2 {
            frame(&mut app, &ctx, vec![]);
        }
        eprintln!(
            "after button click: wants_kb={} text_edit_focused={}",
            ctx.egui_wants_keyboard_input(),
            ctx.text_edit_focused()
        );

        // Now press E to close again — with button focus this may be
        // suppressed by the wants-keyboard guard.
        frame(&mut app, &ctx, vec![key(egui::Key::E)]);
        eprintln!(
            "after E post-click: show_cue_editor={} (false = E suppressed by button focus)",
            app.show_cue_editor
        );
    }

    /// The burn-in approval window paints with the real state (video +
    /// cues + speakers) and shows progress while a burn job reports it.
    /// A frame with the window open must not panic — it is the last thing
    /// the user sees before committing to a full re-encode.
    #[test]
    fn burn_window_paints_with_state_and_progress() {
        let ctx = egui::Context::default();
        let mut app = app_with_subs();
        app.media_path = Some(PathBuf::from("/tmp/voorbeeld.mp4"));
        app.show_burn_dialog = true;

        for _ in 0..3 {
            frame(&mut app, &ctx, vec![]);
        }
        assert!(app.show_burn_dialog, "window stays open while painting");

        // Progress + note render (the worker path is media-tools tested).
        app.burn_progress = Some(42);
        frame(&mut app, &ctx, vec![]);
        app.burn_note = Some("video written: /tmp/voorbeeld (timbre).mp4".into());
        frame(&mut app, &ctx, vec![]);
        assert!(app.show_burn_dialog);
    }
}
