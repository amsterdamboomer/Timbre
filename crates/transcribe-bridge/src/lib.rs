//! Python ASR/diarization sidecar lifecycle for MyVideo (M4).
//!
//! Spawns the sidecar as `python3 <script>` with the sidecar venv's `bin`
//! prepended to `PATH` (literal program name — same security posture as the
//! ffmpeg wrappers). Communication is JSON lines over stdin/stdout
//! (`sidecar/PROTOCOL.md`, v1). Health = `ready` handshake; cancellation =
//! kill the child (AC-7); a crashed sidecar surfaces as an `Error` event the
//! app can show and recover from, never a panic.

pub mod protocol;

use anyhow::{Context, Result};
use protocol::{FromSidecar, ToSidecar};
use std::io::{BufRead, BufReader, Write};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::mpsc::{Receiver, RecvTimeoutError, Sender};
use std::sync::{Arc, Mutex};
use std::time::Duration;

pub use protocol::{JobOptions, Modes, RunMode, Segment, Stage, PROTOCOL_VERSION};

/// How the sidecar program is started.
#[derive(Debug, Clone)]
pub struct SidecarLauncher {
    /// Directory whose `bin/` goes first on PATH (the sidecar venv).
    pub venv_dir: PathBuf,
    /// Path to `transcribe.py` inside the sidecar directory.
    pub script: PathBuf,
}

impl SidecarLauncher {
    pub fn new(project_root: &Path) -> Self {
        SidecarLauncher {
            venv_dir: project_root.join("sidecar").join(".venv"),
            script: project_root.join("sidecar").join("transcribe.py"),
        }
    }

    fn venv_bin(&self) -> PathBuf {
        // Windows layout would be Scripts/; macOS/Linux = bin/.
        self.venv_dir.join("bin")
    }

    /// PATH for the child: venv bin first, then Homebrew (macOS) + current PATH.
    fn child_path(&self) -> std::ffi::OsString {
        let mut dirs = vec![self.venv_bin()];
        #[cfg(target_os = "macos")]
        {
            dirs.push(PathBuf::from("/opt/homebrew/bin"));
            dirs.push(PathBuf::from("/usr/local/bin"));
        }
        if let Some(current) = std::env::var_os("PATH") {
            dirs.extend(std::env::split_paths(&current));
        }
        let mut seen = std::collections::HashSet::new();
        let dirs: Vec<PathBuf> = dirs
            .into_iter()
            .filter(|d| seen.insert(d.clone()))
            .collect();
        std::env::join_paths(dirs).expect("valid PATH components")
    }

    fn spawn(&self) -> Result<(Child, Sender<String>, Receiver<FromSidecar>)> {
        if !self.script.is_file() {
            anyhow::bail!(
                "sidecar script not found at {} — run sidecar/setup.sh first",
                self.script.display()
            );
        }
        let venv_python = self.venv_bin().join("python3");
        if !venv_python.is_file() {
            anyhow::bail!(
                "sidecar venv not found at {} — run sidecar/setup.sh first",
                self.venv_dir.display()
            );
        }
        let mut cmd = Command::new("python3");
        cmd.env("PATH", self.child_path())
            .env("PYTHONUNBUFFERED", "1")
            .arg(&self.script)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped());
        let mut child = cmd
            .spawn()
            .context("could not start the transcription sidecar")?;

        // stderr → tracing (log only; protocol never uses stderr).
        if let Some(stderr) = child.stderr.take() {
            std::thread::Builder::new()
                .name("myvideo-sidecar-stderr".into())
                .spawn(move || {
                    let reader = BufReader::new(stderr);
                    for line in reader.lines().map_while(Result::ok) {
                        tracing::debug!("sidecar: {line}");
                    }
                })
                .ok();
        }

        // stdin writer thread.
        let (tx_out, rx_out) = std::sync::mpsc::channel::<String>();
        let mut stdin = child.stdin.take().context("sidecar stdin was not piped")?;
        std::thread::Builder::new()
            .name("myvideo-sidecar-stdin".into())
            .spawn(move || {
                while let Ok(line) = rx_out.recv() {
                    if writeln!(stdin, "{line}").is_err() {
                        break; // sidecar gone; writer exits
                    }
                    let _ = stdin.flush();
                }
                let _ = stdin.flush();
            })
            .ok();

        // stdout reader thread → parsed events.
        let stdout = child
            .stdout
            .take()
            .context("sidecar stdout was not piped")?;
        let (tx_in, rx_in) = std::sync::mpsc::channel::<FromSidecar>();
        std::thread::Builder::new()
            .name("myvideo-sidecar-stdout".into())
            .spawn(move || {
                let reader = BufReader::new(stdout);
                for line in reader.lines().map_while(Result::ok) {
                    let line = line.trim();
                    if line.is_empty() {
                        continue;
                    }
                    match serde_json::from_str::<FromSidecar>(line) {
                        Ok(ev) => {
                            if tx_in.send(ev).is_err() {
                                return; // consumer dropped
                            }
                        }
                        Err(e) => {
                            tracing::warn!("sidecar sent unparseable line ({e}): {line}");
                        }
                    }
                }
                // Stream ended = sidecar exited; signal via channel close.
            })
            .ok();

        Ok((child, tx_out, rx_in))
    }
}

/// A running sidecar session.
pub struct Sidecar {
    child: Arc<Mutex<Option<Child>>>,
    writer: Sender<String>,
    events: Receiver<FromSidecar>,
    /// True after the `ready` handshake succeeded.
    ready: bool,
    modes: protocol::Modes,
}

impl Sidecar {
    /// Start the sidecar and complete the `ready` handshake.
    pub fn start(launcher: &SidecarLauncher, timeout: Duration) -> Result<Sidecar> {
        let (child, writer, events) = launcher.spawn()?;
        let mut sidecar = Sidecar {
            child: Arc::new(Mutex::new(Some(child))),
            writer,
            events,
            ready: false,
            modes: protocol::Modes::default(),
        };
        sidecar.handshake(timeout)?;
        Ok(sidecar)
    }

    fn handshake(&mut self, timeout: Duration) -> Result<()> {
        self.writer
            .send(serde_json::to_string(&ToSidecar::Ping)?)
            .ok();
        match self.events.recv_timeout(timeout) {
            Ok(FromSidecar::Ready {
                protocol_version,
                modes,
            }) => {
                if protocol_version != protocol::PROTOCOL_VERSION {
                    anyhow::bail!(
                        "sidecar speaks protocol v{protocol_version}, app expects v{} — \
                         re-run sidecar/setup.sh to update",
                        protocol::PROTOCOL_VERSION
                    );
                }
                self.modes = modes;
                self.ready = true;
                Ok(())
            }
            Ok(other) => anyhow::bail!(
                "sidecar handshake: expected ready, got {other:?} — \
                 run sidecar/setup.sh and retry"
            ),
            Err(RecvTimeoutError::Timeout) => {
                anyhow::bail!("sidecar did not answer the health check within {timeout:?}")
            }
            Err(RecvTimeoutError::Disconnected) => anyhow::bail!(
                "sidecar exited before the health check — run sidecar/setup.sh \
                 and check the log ({})",
                log_dir_hint()
            ),
        }
    }

    pub fn is_ready(&self) -> bool {
        self.ready
    }

    pub fn modes(&self) -> protocol::Modes {
        self.modes
    }

    /// Submit a transcription job. Events (progress/segments/done/error)
    /// arrive on [`Sidecar::recv`].
    pub fn submit_job(
        &self,
        id: &str,
        audio_path: &Path,
        options: protocol::JobOptions,
    ) -> Result<()> {
        self.send(ToSidecar::Job {
            id: id.to_string(),
            audio_path: audio_path
                .to_str()
                .ok_or_else(|| anyhow::anyhow!("non-UTF-8 audio path"))?
                .to_string(),
            options,
        })
    }

    /// Ask the sidecar to cancel a job (the kill path is the reliable one).
    pub fn cancel(&self, id: &str) -> Result<()> {
        self.send(ToSidecar::Cancel { id: id.to_string() })
    }

    fn send(&self, msg: ToSidecar) -> Result<()> {
        let line = serde_json::to_string(&msg)?;
        self.writer
            .send(line)
            .map_err(|_| anyhow::anyhow!("sidecar is not running (writer closed)"))
    }

    /// Wait for the next protocol event (or None when the sidecar exited).
    pub fn recv_timeout(&self, timeout: Duration) -> Option<FromSidecar> {
        match self.events.recv_timeout(timeout) {
            Ok(ev) => Some(ev),
            Err(RecvTimeoutError::Timeout) => None,
            Err(RecvTimeoutError::Disconnected) => {
                tracing::warn!("transcription sidecar exited");
                Some(FromSidecar::Error {
                    id: String::new(),
                    message: "the transcription sidecar exited unexpectedly".into(),
                    fatal: true,
                })
            }
        }
    }

    /// Try to receive without blocking.
    pub fn try_recv(&self) -> Option<FromSidecar> {
        self.events.try_recv().ok()
    }

    /// Hard-stop the sidecar (cancellation + drop path). Idempotent.
    pub fn kill(&self) {
        if let Some(mut c) = self.child.lock().expect("child lock").take() {
            let _ = c.kill();
            let _ = c.wait();
            tracing::debug!("stopped the transcription sidecar");
        }
    }

    /// True while the child process is alive.
    pub fn is_alive(&self) -> bool {
        self.child
            .lock()
            .expect("child lock")
            .as_mut()
            .map(|c| matches!(c.try_wait(), Ok(None)))
            .unwrap_or(false)
    }
}

impl Drop for Sidecar {
    fn drop(&mut self) {
        self.kill();
    }
}

/// Where the app's rotating log lives on this platform (error-message hint;
/// macOS: `~/Library/Application Support/MyVideo/logs`, Linux: XDG data dir).
fn log_dir_hint() -> String {
    match dirs::data_local_dir() {
        Some(dir) => dir.join("MyVideo").join("logs").display().to_string(),
        None => "the application log directory".to_string(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn launcher_paths_point_at_sidecar_layout() {
        let l = SidecarLauncher::new(Path::new("/proj"));
        assert_eq!(l.script, Path::new("/proj/sidecar/transcribe.py"));
        assert_eq!(l.venv_dir, Path::new("/proj/sidecar/.venv"));
        let path = l.child_path().to_string_lossy().to_string();
        assert!(path.contains("/proj/sidecar/.venv/bin"), "{path}");
        #[cfg(target_os = "macos")]
        assert!(path.contains("/opt/homebrew/bin"), "{path}");
    }
}
