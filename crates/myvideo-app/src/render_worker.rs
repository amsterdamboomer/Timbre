//! Video render worker (session 4, phase B): composes audio + background
//! image + burned-in subtitles into an mp4 on a dedicated thread, mirroring
//! the generation worker shape — the UI talks through channels, never
//! blocks, and cancels via a shared flag.

use media_tools::render::{self, RenderSpec};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{mpsc::Receiver, Arc};

/// Worker → UI events.
#[derive(Debug, Clone)]
pub enum RenderEvent {
    Progress { percent: u8 },
    Done { output: PathBuf },
    Failed { message: String },
}

pub struct RenderWorker {
    events: Receiver<RenderEvent>,
    cancel: Arc<AtomicBool>,
    running: Arc<AtomicBool>,
    join: Option<std::thread::JoinHandle<()>>,
}

/// A generic render job: the ffmpeg work runs on the worker thread and
/// reports 0.0–1.0 progress; the shared cancel flag kills the child on
/// cancel. Both the video maker and the burn-in job use this shape.
pub type RenderJob = Box<dyn FnOnce(&AtomicBool, &mut dyn FnMut(f64)) -> anyhow::Result<()> + Send>;

impl RenderWorker {
    /// Start the video-maker render (audio + image + cue strips → mp4).
    pub fn start(spec: RenderSpec, total: f64) -> RenderWorker {
        let output = spec.output.clone();
        Self::start_job(
            Box::new(move |cancel, progress| render::render(&spec, total, cancel, progress)),
            output,
        )
    }

    /// Start one generic job. The job computes its own progress fractions.
    pub fn start_job(job: RenderJob, output: PathBuf) -> RenderWorker {
        let (tx, rx) = std::sync::mpsc::channel::<RenderEvent>();
        let cancel = Arc::new(AtomicBool::new(false));
        let running = Arc::new(AtomicBool::new(true));
        let cancel_t = cancel.clone();
        let running_t = running.clone();
        let join = std::thread::Builder::new()
            .name("myvideo-render-worker".into())
            .spawn(move || {
                let mut last_percent: u8 = 0;
                let outcome = job(&cancel_t, &mut |frac| {
                    let percent = (frac * 100.0).round() as u8;
                    if percent > last_percent {
                        last_percent = percent;
                        let _ = tx.send(RenderEvent::Progress { percent });
                    }
                });
                running_t.store(false, Ordering::Relaxed);
                match outcome {
                    Ok(()) => {
                        let _ = tx.send(RenderEvent::Done { output });
                    }
                    Err(e) => {
                        let _ = tx.send(RenderEvent::Failed {
                            message: format!("{e:#}"),
                        });
                    }
                }
            })
            .expect("render worker thread");
        RenderWorker {
            events: rx,
            cancel,
            running,
            join: Some(join),
        }
    }

    /// Ask the render to stop (ffmpeg is killed at the next progress tick).
    pub fn cancel(&self) {
        self.cancel.store(true, Ordering::Relaxed);
    }

    /// Drain pending events (call once per UI frame).
    pub fn poll(&self) -> Vec<RenderEvent> {
        let mut out = Vec::new();
        while let Ok(ev) = self.events.try_recv() {
            out.push(ev);
        }
        out
    }

    pub fn is_running(&self) -> bool {
        self.running.load(Ordering::Relaxed)
    }
}

impl Drop for RenderWorker {
    fn drop(&mut self) {
        self.cancel();
        if let Some(handle) = self.join.take() {
            let _ = handle.join();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use media_tools::render::{BackingStyle, FitMode};

    /// Cancel mid-render surfaces as a Failed event mentioning cancellation
    /// (AC-7-style kill path, phase B edition).
    #[test]
    fn cancel_kills_the_render() {
        if !media_tools::locate::which("ffmpeg").is_some() {
            eprintln!("skipping: ffmpeg not installed");
            return;
        }
        let dir = tempfile::tempdir().expect("tempdir");
        let audio = dir.path().join("long.wav");
        let image = dir.path().join("bg.png");
        for (args, out) in [
            (
                vec![
                    "-f",
                    "lavfi",
                    "-i",
                    "sine=frequency=440:duration=60",
                    "-c:a",
                    "pcm_s16le",
                ],
                &audio,
            ),
            (
                vec![
                    "-f",
                    "lavfi",
                    "-i",
                    "color=c=red:s=32x18:d=1",
                    "-frames:v",
                    "1",
                ],
                &image,
            ),
        ] {
            let st = std::process::Command::new("ffmpeg")
                .env("PATH", media_tools::locate::augmented_path())
                .args(&args)
                .arg("-y")
                .arg("-loglevel")
                .arg("error")
                .arg(out)
                .status()
                .expect("ffmpeg should start");
            assert!(st.success());
        }

        let spec = RenderSpec {
            audio,
            image,
            output: dir.path().join("out.mp4"),
            width: 320,
            height: 180,
            fit: FitMode::Cover,
            backing: BackingStyle::None,
            fps: 10,
            trim: (0.0, 0.0),
            cues: Vec::new(),
        };
        let worker = RenderWorker::start(spec, 60.0);
        assert!(worker.is_running());
        worker.cancel();

        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(15);
        let mut failed = None;
        while std::time::Instant::now() < deadline {
            for ev in worker.poll() {
                if let RenderEvent::Failed { message } = ev {
                    failed = Some(message);
                }
            }
            if failed.is_some() {
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(100));
        }
        assert!(
            failed.as_deref().is_some_and(|m| m.contains("cancelled")),
            "expected a cancelled failure, got {failed:?}"
        );
        assert!(!worker.is_running());
    }
}
