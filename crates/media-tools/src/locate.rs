//! Locate ffmpeg/ffprobe binaries.
//!
//! Discovery order: explicit override (`set_ffmpeg`), then `PATH`, then the
//! common Homebrew locations on macOS. The app is not bundled with
//! ffmpeg (ADR-001): on macOS the user installs it via Homebrew, on Linux
//! via the system package manager — both land on `PATH`.
//!
//! Process spawning in this workspace always uses a **literal** program name
//! (`Command::new("ffmpeg")`) plus [`augmented_path`] on the command's own
//! environment — never a dynamically resolved executable path.

#[cfg(unix)]
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::Mutex;

static FFMPEG: Mutex<Option<PathBuf>> = Mutex::new(None);
static FFPROBE: Mutex<Option<PathBuf>> = Mutex::new(None);

#[derive(Debug, thiserror::Error)]
pub struct LocateError {
    pub name: &'static str,
}

impl std::fmt::Display for LocateError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        // Platform-correct fix hint (session 4: Linux port).
        if cfg!(target_os = "macos") {
            write!(
                f,
                "could not find {} — install it with Homebrew: brew install {}",
                self.name, self.name
            )
        } else {
            write!(
                f,
                "could not find {} — install it with your package manager \
                 (e.g. sudo apt install {} / sudo pacman -S {})",
                self.name, self.name, self.name
            )
        }
    }
}

/// Look up an executable on `PATH` (no Homebrew fallback).
pub fn which(name: &str) -> Option<PathBuf> {
    let path = std::env::var_os("PATH")?;
    for dir in std::env::split_paths(&path) {
        let candidate = dir.join(name);
        if is_executable(&candidate) {
            return Some(candidate);
        }
    }
    None
}

fn is_executable(path: &std::path::Path) -> bool {
    let Ok(meta) = std::fs::metadata(path) else {
        return false;
    };
    meta.is_file() && (meta.permissions().mode() & 0o111 != 0)
}

/// Homebrew bin dirs (macOS only — harmless noise elsewhere, so gated).
#[cfg(target_os = "macos")]
fn homebrew_bin_dirs() -> Vec<PathBuf> {
    let mut out = Vec::new();
    if let Ok(home) = std::env::var("HOME") {
        out.push(PathBuf::from(format!("{home}/opt/homebrew/bin")));
        out.push(PathBuf::from(format!("{home}/usr/local/bin")));
        // Absolute fallbacks for Intel/Homebrew-default layouts.
        out.push(PathBuf::from("/opt/homebrew/bin"));
        out.push(PathBuf::from("/usr/local/bin"));
    }
    out
}

#[cfg(not(target_os = "macos"))]
fn homebrew_bin_dirs() -> Vec<PathBuf> {
    Vec::new()
}

/// A `PATH` value for child processes that includes the Homebrew bin dirs,
/// so `Command::new("ffmpeg")` (literal name) resolves correctly.
pub fn augmented_path() -> std::ffi::OsString {
    let mut dirs: Vec<PathBuf> = homebrew_bin_dirs();
    if let Some(current) = std::env::var_os("PATH") {
        dirs.extend(std::env::split_paths(&current));
    }
    // De-duplicate while keeping order.
    let mut seen = std::collections::HashSet::new();
    let dirs: Vec<PathBuf> = dirs
        .into_iter()
        .filter(|d| seen.insert(d.clone()))
        .collect();
    std::env::join_paths(dirs).expect("valid PATH components")
}

/// Resolve the ffmpeg binary, or an error telling the user how to fix it.
pub fn ffmpeg() -> Result<PathBuf, LocateError> {
    resolve("ffmpeg", &FFMPEG)
}

/// Resolve the ffprobe binary, or an error telling the user how to fix it.
pub fn ffprobe() -> Result<PathBuf, LocateError> {
    resolve("ffprobe", &FFPROBE)
}

/// Fail with a readable message when ffmpeg cannot be found. Call before
/// starting any ffmpeg child so the error surfaces as a normal anyhow error.
pub fn require_ffmpeg() -> Result<(), anyhow::Error> {
    ffmpeg().map(|_| ()).map_err(|e| anyhow::anyhow!("{e}"))
}

/// Same for ffprobe.
pub fn require_ffprobe() -> Result<(), anyhow::Error> {
    ffprobe().map(|_| ()).map_err(|e| anyhow::anyhow!("{e}"))
}

/// Override the ffmpeg binary path (used by tests and power users).
pub fn set_ffmpeg(path: PathBuf) {
    *FFMPEG.lock().expect("ffmpeg lock") = Some(path);
}

/// Override the ffprobe binary path.
pub fn set_ffprobe(path: PathBuf) {
    *FFPROBE.lock().expect("ffprobe lock") = Some(path);
}

/// FFmpeg 9 removed `-filter_complex_script` — in favour of the generic
/// read-value-from-file argument `-/filter_complex <file>`, which exists
/// since FFmpeg 7 — while FFmpeg 8 builds accept only the legacy flag.
/// Probe the host binary once per process and return the option spelling
/// it understands, so burn/render work on every supported host.
pub fn filter_complex_script_option() -> &'static str {
    use std::sync::OnceLock;
    static OPT: OnceLock<&'static str> = OnceLock::new();
    OPT.get_or_init(|| {
        // Tiny lavfi render that only parses the option — no real job.
        let legacy_ok = Command::new("ffmpeg")
            .env("PATH", augmented_path())
            .arg("-hide_banner")
            .arg("-loglevel")
            .arg("error")
            .arg("-filter_complex_script")
            .arg("/dev/null")
            .arg("-f")
            .arg("lavfi")
            .arg("-i")
            .arg("color=c=black:s=32x32:d=0.02")
            .arg("-f")
            .arg("null")
            .arg("-")
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status()
            .map(|s| s.success())
            .unwrap_or(false);
        if legacy_ok {
            "-filter_complex_script"
        } else {
            "-/filter_complex"
        }
    })
}

/// True when this ffmpeg build can render the `ass` filter (libass).
/// Homebrew's plain ffmpeg 8.x ships WITHOUT libass; the `ffmpeg-full`
/// keg, Debian/Ubuntu's and Arch's builds all have it.
fn supports_ass(program: &Path) -> bool {
    Command::new(program)
        .env("PATH", augmented_path())
        .arg("-hide_banner")
        .arg("-filters")
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .output()
        .map(|out| {
            String::from_utf8_lossy(&out.stdout)
                .lines()
                .any(|l| l.split_whitespace().nth(1) == Some("ass"))
        })
        .unwrap_or(false)
}

/// Locate an ffmpeg build with libass, preferred for burn-in: the
/// `ffmpeg-full` keg when installed, else the plain ffmpeg when it
/// carries the `ass` filter. `None` = only a libass-less build exists
/// and the caller must fall back to another technique.
pub fn ffmpeg_with_ass() -> Option<PathBuf> {
    let mut candidates: Vec<PathBuf> = Vec::new();
    if let Some(p) = which("ffmpeg-full") {
        candidates.push(p);
    }
    for dir in homebrew_bin_dirs() {
        // Homebrew's ffmpeg-full keg links into <prefix>/opt/ffmpeg-full.
        if let Some(prefix) = dir.parent() {
            let candidate = prefix
                .join("opt")
                .join("ffmpeg-full")
                .join("bin")
                .join("ffmpeg");
            candidates.push(candidate);
        }
        candidates.push(dir.join("ffmpeg-full"));
    }
    if let Ok(p) = ffmpeg() {
        candidates.push(p);
    }
    candidates
        .into_iter()
        .find(|c| c.is_file() && supports_ass(c))
}

fn resolve(name: &'static str, cache: &Mutex<Option<PathBuf>>) -> Result<PathBuf, LocateError> {
    if let Some(p) = cache.lock().expect("lock").clone() {
        return Ok(p);
    }
    if let Some(p) = which(name) {
        return Ok(p);
    }
    for dir in homebrew_bin_dirs() {
        let candidate = dir.join(name);
        if is_executable(&candidate) {
            return Ok(candidate);
        }
    }
    Err(LocateError { name })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn augmented_path_contains_current_path() {
        let aug = augmented_path();
        let aug_dirs: Vec<std::path::PathBuf> = std::env::split_paths(&aug).collect();
        for dir in std::env::split_paths(&std::env::var_os("PATH").unwrap_or_default()) {
            assert!(
                aug_dirs.contains(&dir),
                "augmented PATH lost directory {}",
                dir.display()
            );
        }
    }
}
