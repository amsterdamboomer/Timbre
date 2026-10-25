//! Playback engine for MyVideo (ADR-001).
//!
//! - Video: one `ffmpeg` subprocess decodes to raw RGBA on a pipe; a reader
//!   thread pushes frames into a bounded channel (backpressure = decoder
//!   stalls → bounded memory).
//! - Audio: a second `ffmpeg` subprocess decodes to s16le 48 kHz stereo;
//!   a reader thread fills a bounded ring buffer; a `cpal` output callback
//!   drains it. The callback's consumed-sample count is the **master clock**.
//! - Seek = kill both children, respawn at the new timestamp (the same
//!   kill-the-process pattern the QDN app uses for cancellation, MIGRATION §9).
//! - Speed = respawn audio with an `atempo` filter chain; the clock divides
//!   consumed output samples by the speed factor.

mod audio;
mod clock;
mod frame;
mod ring;
mod session;

use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex};

use anyhow::{Context, Result};
use crossbeam_channel::{Receiver, Sender};
use media_tools::MediaInfo;

pub use clock::atempo_chain;
pub use frame::Frame;

/// Playback state as observed by the UI.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PlayState {
    Playing,
    Paused,
    /// Media finished; the UI may offer replay.
    Eof,
}

/// Shared state between the UI thread, reader threads and the audio callback.
pub(crate) struct Shared {
    pub path: PathBuf,
    pub info: MediaInfo,
    /// Clock base: media-time position at the last seek/pause, in seconds.
    pub base_pos: Mutex<f64>,
    /// Output audio frames (stereo frame = 2 samples) consumed since base.
    pub frames_played: AtomicU64,
    pub playing: AtomicBool,
    pub eof: AtomicBool,
    /// Increments on every seek/respawn; stale readers exit when it changes.
    pub session: AtomicU64,
    /// Audio ring buffer (s16le bytes).
    pub ring: ring::Ring,
    /// True once the audio reader hit EOF.
    pub reader_done: AtomicBool,
    /// True when a cpal stream is actually running.
    pub audio_ok: AtomicBool,
    pub audio_child: Mutex<Option<std::process::Child>>,
    pub video_child: Mutex<Option<std::process::Child>>,
    pub speed: Mutex<f64>,
    pub volume: Mutex<f32>,
    pub muted: AtomicBool,
    pub underruns: AtomicU64,
    /// Video-only clock: media time of the last displayed frame + one frame.
    pub video_pos: Mutex<f64>,
    /// Wall-clock fallback anchor (used only when no audio device exists).
    pub wall_anchor: Mutex<Option<std::time::Instant>>,
    pub output_rate: u32,
}

impl Shared {
    pub(crate) fn speed(&self) -> f64 {
        *self.speed.lock().expect("speed lock")
    }

    pub(crate) fn position_audio(&self) -> f64 {
        let played = self.frames_played.load(Ordering::Relaxed) as f64;
        let base = *self.base_pos.lock().expect("base lock");
        let speed = self.speed();
        (base + played / (f64::from(self.output_rate) * speed)).min(self.info.duration)
    }
}

/// An open media playback session. Call [`Player::next_frame`] once per UI
/// frame; all other methods are cheap accessors or control commands.
pub struct Player {
    shared: Arc<Shared>,
    video_rx: Receiver<Frame>,
    /// Kept so the sender half lives as long as the latest reader thread.
    video_tx: Sender<Frame>,
    /// The decoded frame waiting for its display time (replaces peek()).
    pending: Option<Frame>,
    last_frame: Option<Frame>,
}

impl Player {
    /// Open `path` (probed via `info`) and start decoding.
    pub fn open(path: PathBuf, info: MediaInfo) -> Result<Player> {
        let has_audio = info.has_audio;
        let output_rate = 48_000;
        let shared = Arc::new(Shared {
            path,
            info,
            base_pos: Mutex::new(0.0),
            frames_played: AtomicU64::new(0),
            playing: AtomicBool::new(true),
            eof: AtomicBool::new(false),
            session: AtomicU64::new(1),
            ring: ring::Ring::with_capacity(output_rate as usize * 2 * 2 * 2), // ~2 s stereo s16
            reader_done: AtomicBool::new(true),
            audio_ok: AtomicBool::new(false),
            audio_child: Mutex::new(None),
            video_child: Mutex::new(None),
            speed: Mutex::new(1.0),
            volume: Mutex::new(0.9),
            muted: AtomicBool::new(false),
            underruns: AtomicU64::new(0),
            video_pos: Mutex::new(0.0),
            wall_anchor: Mutex::new(None),
            output_rate,
        });

        let (tx, rx) = crossbeam_channel::bounded::<Frame>(3);
        session::spawn_video_with(shared.clone(), 0.0, tx.clone())
            .context("could not start the video decoder")?;
        if has_audio {
            // Audio engine failure is non-fatal: fall back to the wall clock.
            match audio::start(shared.clone(), 0.0) {
                Ok(()) => shared.audio_ok.store(true, Ordering::Relaxed),
                Err(e) => {
                    tracing::warn!("audio output unavailable, using wall clock: {e:#}");
                    *shared.wall_anchor.lock().expect("anchor lock") =
                        Some(std::time::Instant::now());
                }
            }
        } else {
            *shared.wall_anchor.lock().expect("anchor lock") = Some(std::time::Instant::now());
        }

        Ok(Player {
            shared,
            video_rx: rx,
            video_tx: tx,
            pending: None,
            last_frame: None,
        })
    }

    pub fn info(&self) -> &MediaInfo {
        &self.shared.info
    }

    pub fn duration(&self) -> f64 {
        self.shared.info.duration
    }

    pub fn speed(&self) -> f64 {
        self.shared.speed()
    }

    pub fn volume(&self) -> f32 {
        *self.shared.volume.lock().expect("volume lock")
    }

    pub fn is_muted(&self) -> bool {
        self.shared.muted.load(Ordering::Relaxed)
    }

    /// Current media position in seconds (master clock).
    pub fn position(&self) -> f64 {
        clock::position(&self.shared)
    }

    pub fn state(&self) -> PlayState {
        if self.shared.eof.load(Ordering::Relaxed) {
            return PlayState::Eof;
        }
        if self.shared.playing.load(Ordering::Relaxed) {
            PlayState::Playing
        } else {
            PlayState::Paused
        }
    }

    pub fn play(&self) {
        if self.shared.eof.load(Ordering::Relaxed) {
            // Replay from the start.
            self.seek_internal(0.0, true);
            return;
        }
        self.shared.playing.store(true, Ordering::Relaxed);
        *self.shared.wall_anchor.lock().expect("anchor lock") = Some(std::time::Instant::now());
    }

    pub fn pause(&self) {
        let pos = clock::position(&self.shared);
        self.shared.playing.store(false, Ordering::Relaxed);
        // Re-anchor the clock so pause freezes both clock variants.
        *self.shared.base_pos.lock().expect("base lock") = pos;
        *self.shared.wall_anchor.lock().expect("anchor lock") = None;
        self.shared.frames_played.store(0, Ordering::Relaxed);
    }

    pub fn toggle_play(&self) {
        match self.state() {
            PlayState::Playing => self.pause(),
            _ => self.play(),
        }
    }

    pub fn seek(&mut self, t: f64) {
        self.seek_internal(t, false);
    }

    fn seek_internal(&self, t: f64, force_play: bool) {
        let dur = self.duration();
        let t = t.clamp(0.0, if dur > 0.0 { dur } else { f64::MAX });
        self.shared.session.fetch_add(1, Ordering::SeqCst);

        session::kill_children(&self.shared);
        self.shared.ring.clear();
        self.shared.frames_played.store(0, Ordering::Relaxed);
        *self.shared.base_pos.lock().expect("base lock") = t;
        *self.shared.video_pos.lock().expect("video pos lock") = t;
        *self.shared.wall_anchor.lock().expect("anchor lock") = None;
        self.shared.reader_done.store(true, Ordering::Relaxed);
        self.shared.eof.store(false, Ordering::Relaxed);

        if force_play {
            self.shared.playing.store(true, Ordering::Relaxed);
        }

        if let Err(e) = session::spawn_video_with(self.shared.clone(), t, self.video_tx.clone()) {
            tracing::error!("video respawn after seek failed: {e:#}");
        }
        if self.shared.info.has_audio && self.shared.audio_ok.load(Ordering::Relaxed) {
            if let Err(e) = audio::restart(self.shared.clone(), t) {
                tracing::error!("audio respawn after seek failed: {e:#}");
            }
        } else {
            *self.shared.wall_anchor.lock().expect("anchor lock") = Some(std::time::Instant::now());
        }
    }

    pub fn set_speed(&mut self, speed: f64) {
        let speed = speed.clamp(0.25, 4.0);
        let pos = self.position();
        let was_playing = self.shared.playing.load(Ordering::Relaxed);
        *self.shared.speed.lock().expect("speed lock") = speed;
        // Re-anchor at the current position, then restart the decoders.
        self.seek_internal(pos, true);
        if !was_playing {
            self.pause();
        }
    }

    pub fn set_volume(&self, v: f32) {
        *self.shared.volume.lock().expect("volume lock") = v.clamp(0.0, 1.0);
    }

    pub fn toggle_mute(&self) {
        let now = !self.shared.muted.load(Ordering::Relaxed);
        self.shared.muted.store(now, Ordering::Relaxed);
    }

    /// True when playback is running but the audio buffer ran dry
    /// (decoder still catching up after a seek).
    pub fn is_buffering(&self) -> bool {
        self.shared.playing.load(Ordering::Relaxed)
            && self.shared.info.has_audio
            && self.shared.audio_ok.load(Ordering::Relaxed)
            && self.shared.ring.is_empty()
            && !self.shared.reader_done.load(Ordering::Relaxed)
            && !self.shared.eof.load(Ordering::Relaxed)
    }

    /// Pop the frame that should be on screen at the current clock position.
    /// Call once per UI frame. Advances the video-only clock when applicable.
    pub fn next_frame(&mut self) -> Option<&Frame> {
        let clock = clock::position(&self.shared);
        let current_session = self.shared.session.load(Ordering::SeqCst);
        // Drop a stale pending frame (from a superseded seek) and pull the
        // next frame into the pending slot.
        if let Some(p) = self.pending.take() {
            if p.session == current_session {
                self.pending = Some(p);
            }
        }
        if self.pending.is_none() {
            self.pending = self.video_rx.try_recv().ok();
        }
        // Advance while the pending frame's time has passed, keeping the
        // newest consumed frame as the display frame.
        while let Some(p) = self.pending.take() {
            let stale = p.session != current_session;
            let due = p.pts <= clock + frame::FRAME_EPS;
            if stale || due {
                if stale {
                    // Skip it; pull the next one.
                    self.pending = self.video_rx.try_recv().ok();
                    continue;
                }
                // Display p; prefetch the following frame.
                self.pending = self.video_rx.try_recv().ok();
                *self.shared.video_pos.lock().expect("video pos lock") =
                    p.pts + frame_duration(&self.shared);
                self.last_frame = Some(p);
            } else {
                // Not yet due — keep it pending.
                self.pending = Some(p);
                break;
            }
        }
        // EOF for video-only media: decoder exited and we're near the end.
        if !self.shared.info.has_audio
            && self.video_rx.is_empty()
            && self.last_frame.is_some()
            && session::video_reader_finished(&self.shared)
            && !self.shared.eof.load(Ordering::Relaxed)
            && self.position() + 0.5 >= self.duration()
        {
            self.shared.eof.store(true, Ordering::Relaxed);
        }
        self.last_frame.as_ref()
    }

    /// Total audio underruns since open (diagnostics).
    pub fn underruns(&self) -> u64 {
        self.shared.underruns.load(Ordering::Relaxed)
    }
}

fn frame_duration(shared: &Shared) -> f64 {
    let fps = shared.info.fps;
    if fps > 0.0 {
        1.0 / fps
    } else {
        1.0 / 25.0
    }
}

impl Drop for Player {
    fn drop(&mut self) {
        // Invalidate sessions, then stop the children.
        self.shared.session.fetch_add(1, Ordering::SeqCst);
        session::wait_children(&self.shared);
    }
}

// Player is used from the UI thread only; readers/callback share `Shared`.
impl std::fmt::Debug for Player {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Player")
            .field("path", &self.shared.path)
            .field("duration", &self.duration())
            .finish_non_exhaustive()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn play_state_derives() {
        assert_ne!(PlayState::Playing, PlayState::Paused);
        assert_ne!(PlayState::Paused, PlayState::Eof);
    }
}
