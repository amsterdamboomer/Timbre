//! Decoder session management: start ffmpeg children, read their stdout
//! pipes on dedicated threads, stop the children on seek/teardown.
//!
//! ffmpeg is always started with a **literal program name** resolved through
//! an augmented `PATH` (Homebrew dirs included) and an explicit argv built
//! from `.arg()` calls — no shell, no dynamically-built executable path.

use crate::frame::Frame;
use crate::Shared;
use anyhow::{Context, Result};
use media_tools::locate;
use std::io::Read;
use std::process::{Child, Command, Stdio};
use std::sync::atomic::Ordering;
use std::sync::Arc;

/// Start the video decoder: rawvideo RGBA on stdout.
fn spawn_video_child(shared: &Shared, at: f64, hw: bool) -> Result<Child> {
    locate::require_ffmpeg()?;
    let mut cmd = Command::new("ffmpeg");
    cmd.env("PATH", locate::augmented_path());
    cmd.arg("-hide_banner")
        .arg("-nostdin")
        .arg("-loglevel")
        .arg("error");
    if hw {
        // Hardware decode is opt-in (MYVIDEO_HWACCEL=1) and platform-gated:
        // VideoToolbox on macOS; Linux (vaapi) is not wired yet (session 4).
        #[cfg(target_os = "macos")]
        cmd.arg("-hwaccel").arg("videotoolbox");
        #[cfg(not(target_os = "macos"))]
        tracing::warn!("MYVIDEO_HWACCEL=1 has no effect on this platform yet — decoding on CPU");
    }
    // Input seeking: fast and lands on the exact decoded frame.
    // The timestamp is a validated single argv entry — never shell-parsed.
    let seek = format!("{:.3}", at.max(0.0));
    cmd.arg("-ss").arg(&seek).arg("-i").arg(&shared.path);
    cmd.arg("-map")
        .arg("0:v:0")
        .arg("-vf")
        .arg("scale=out_color_matrix=bt709")
        .arg("-pix_fmt")
        .arg("rgba")
        .arg("-f")
        .arg("rawvideo")
        // -fps_mode passthrough == the old -vsync 0; -vsync was removed in
        // FFmpeg 9 (fps_mode exists since 5.1, so older hosts keep working).
        .arg("-fps_mode")
        .arg("passthrough")
        .arg("-");
    cmd.stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null());
    cmd.spawn().with_context(|| {
        format!(
            "could not start the video decoder for {}",
            shared.path.display()
        )
    })
}

/// Spawn the video reader thread feeding `tx`. The child handle is stored in
/// `Shared` so seeks can stop it.
pub fn spawn_video_with(
    shared: Arc<Shared>,
    at: f64,
    tx: crossbeam_channel::Sender<Frame>,
) -> Result<()> {
    let hw = std::env::var("MYVIDEO_HWACCEL").as_deref() == Ok("1");
    let mut child = spawn_video_child(&shared, at, hw)?;
    let stdout = child.stdout.take().expect("stdout piped above");
    *shared.video_child.lock().expect("video child lock") = Some(child);

    let my_session = shared.session.load(Ordering::SeqCst);
    let (w, h) = (shared.info.width, shared.info.height);
    let fps = if shared.info.fps > 0.0 {
        shared.info.fps
    } else {
        25.0
    };
    std::thread::Builder::new()
        .name("myvideo-video-reader".into())
        .spawn(move || {
            let mut stdout = stdout;
            let frame_bytes = (w as usize) * (h as usize) * 4;
            let mut buf = vec![0u8; frame_bytes];
            let mut frame_index: u64 = 0;
            loop {
                if shared.session.load(Ordering::SeqCst) != my_session {
                    return; // superseded by a seek
                }
                match read_exact_or_eof(&mut stdout, &mut buf) {
                    Ok(true) => {
                        let pts = at + (frame_index as f64) / fps;
                        frame_index += 1;
                        // Backpressure: bounded(3) channel blocks here until
                        // the UI consumes — decoder stalls, memory stays flat.
                        let frame = Frame {
                            pts,
                            session: my_session,
                            rgba: buf.clone(),
                            w,
                            h,
                        };
                        if tx.send(frame).is_err() {
                            return; // receiver dropped (player closed)
                        }
                    }
                    Ok(false) => return, // decoder EOF
                    Err(e) => {
                        tracing::warn!("video pipe read error: {e}");
                        return;
                    }
                }
            }
        })
        .map(|_| ())
        .map_err(|e| anyhow::anyhow!("could not start the video reader thread: {e}"))
}

/// Stop both children. ffmpeg is the only process started (no shell
/// wrapper), so stopping the child ends the whole decode.
pub fn kill_children(shared: &Shared) {
    kill_child(&shared.video_child, "video");
    kill_child(&shared.audio_child, "audio");
}

fn kill_child(slot: &std::sync::Mutex<Option<Child>>, name: &str) {
    if let Some(mut c) = slot.lock().expect("child lock").take() {
        let _ = c.kill();
        let _ = c.wait();
        tracing::debug!("stopped {name} decoder child");
    }
}

/// True when the video decoder child has exited.
pub fn video_reader_finished(shared: &Shared) -> bool {
    let child_alive = shared
        .video_child
        .lock()
        .expect("video child lock")
        .as_mut()
        .map(|c| matches!(c.try_wait(), Ok(None)))
        .unwrap_or(false);
    !child_alive
}

fn read_exact_or_eof(r: &mut impl Read, buf: &mut [u8]) -> std::io::Result<bool> {
    let mut filled = 0;
    while filled < buf.len() {
        let n = r.read(&mut buf[filled..])?;
        if n == 0 {
            return Ok(false); // EOF
        }
        filled += n;
    }
    Ok(true)
}

/// Teardown helper used when the Player is dropped.
pub fn wait_children(shared: &Shared) {
    kill_children(shared);
}

/// Test hook retained for symmetry; not used after the open() cleanup.
#[allow(dead_code)]
pub(crate) fn take_video_child(shared: Arc<Shared>) -> Option<Child> {
    shared.video_child.lock().expect("video child lock").take()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ring::Ring;
    use crate::Shared;
    use media_tools::MediaInfo;
    use std::sync::atomic::{AtomicBool, AtomicU64};
    use std::sync::Mutex;

    fn tiny_test_video(dir: &std::path::Path) -> std::path::PathBuf {
        let out = dir.join("smoke.mp4");
        let status = Command::new("ffmpeg")
            .env("PATH", locate::augmented_path())
            .arg("-hide_banner")
            .arg("-loglevel")
            .arg("error")
            .arg("-f")
            .arg("lavfi")
            .arg("-i")
            .arg("testsrc2=duration=2:size=320x180:rate=25")
            .arg("-f")
            .arg("lavfi")
            .arg("-i")
            .arg("sine=frequency=440:duration=2")
            .arg("-c:v")
            .arg("libx264")
            .arg("-pix_fmt")
            .arg("yuv420p")
            .arg("-c:a")
            .arg("aac")
            .arg("-shortest")
            .arg(&out)
            .arg("-y")
            .status()
            .expect("ffmpeg should start");
        assert!(status.success(), "test video generation failed");
        out
    }

    fn shared_for(path: std::path::PathBuf, info: MediaInfo) -> Arc<Shared> {
        Arc::new(Shared {
            path,
            info,
            base_pos: Mutex::new(0.0),
            frames_played: AtomicU64::new(0),
            playing: AtomicBool::new(false),
            eof: AtomicBool::new(false),
            session: AtomicU64::new(1),
            ring: Ring::with_capacity(4096),
            reader_done: AtomicBool::new(true),
            audio_ok: AtomicBool::new(false),
            audio_child: Mutex::new(None),
            video_child: Mutex::new(None),
            speed: Mutex::new(1.0),
            volume: Mutex::new(1.0),
            muted: AtomicBool::new(false),
            underruns: AtomicU64::new(0),
            video_pos: Mutex::new(0.0),
            wall_anchor: Mutex::new(None),
            output_rate: 48_000,
        })
    }

    #[test]
    fn video_decoder_produces_frames() {
        if locate::which("ffmpeg").is_none() {
            eprintln!("skipping: ffmpeg not installed");
            return;
        }
        let dir = tempfile::tempdir().expect("tempdir");
        let video = tiny_test_video(dir.path());
        let info = media_tools::probe::probe(&video).expect("probe");
        assert!(info.has_video, "test video must have a video stream");
        let shared = shared_for(video, info);
        let (tx, rx) = crossbeam_channel::bounded::<Frame>(3);
        spawn_video_with(shared.clone(), 0.0, tx).expect("spawn");

        // Collect frames for up to 5 s; expect a full 2 s × 25 fps stream.
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(5);
        let mut frames = 0;
        while frames < 50 {
            match rx.recv_timeout(std::time::Duration::from_millis(200)) {
                Ok(f) => {
                    assert_eq!(f.rgba.len(), 320 * 180 * 4, "RGBA frame size");
                    assert!((f.pts - frames as f64 / 25.0).abs() < 0.05, "pts {}", f.pts);
                    frames += 1;
                }
                Err(crossbeam_channel::RecvTimeoutError::Timeout)
                    if std::time::Instant::now() > deadline =>
                {
                    break
                }
                Err(crossbeam_channel::RecvTimeoutError::Disconnected) => break,
                Err(_) => {}
            }
        }
        kill_children(&shared);
        assert!(frames >= 45, "expected ~50 frames, got {frames}");
    }
}
