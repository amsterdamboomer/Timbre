//! Burn the speaker-coloured subtitles into the ORIGINAL video (the
//! counterpart of [`crate::render`], which composes audio + a background
//! image into a new video).
//!
//! Two paths, chosen automatically in [`burn`]:
//!
//! 1. **libass (preferred)** — when an ffmpeg build with the `ass` filter
//!    is available (the `ffmpeg-full` keg, Debian/Ubuntu's, Arch's), the
//!    styled ASS burns in ONE pass, whatever the cue count: a 68-minute
//!    interview is thousands of cues and a single `ass=` filter handles
//!    them all. Same technique as the proven QDN publishing pipeline.
//! 2. **Strip overlay (fallback)** — Homebrew's plain ffmpeg 8.x ships
//!    without libass, so the text is pre-rasterized into transparent PNG
//!    strips (see [`crate::textstrip`]) and overlaid per cue with
//!    `enable='between(t,…)'` windows. ffmpeg dies around ~1000 inputs
//!    (thread/poll limits — the beyond_limits failure), so long videos
//!    are split into CHUNKS: every chunk re-encodes its own time window
//!    once (input seek, enable windows re-based) and the parts are
//!    concatenated with `-c copy`. Each frame is encoded exactly once.
//!
//! Audio is stream-copied on single-pass paths; chunked passes re-encode
//! audio (AAC) so concat boundaries stay exact. The source video is never
//! modified — a new file is written.
//!
//! Same process posture as every ffmpeg wrapper in this workspace: a
//! **literal** program name plus [`locate::augmented_path`] — no shell.

use crate::locate;
use crate::render::{BackingStyle, StripInput};
use crate::validate_media_file;
use anyhow::{Context, Result};
use std::io::{BufRead, BufReader, Read};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};

/// Strips per ffmpeg pass in the fallback path. ffmpeg gives up opening
/// decoders around ~1000 inputs on macOS (thread/poll limits); 384 keeps
/// a comfortable margin while keeping the chunk count small.
const MAX_STRIPS_PER_PASS: usize = 384;

/// Everything needed to burn the subtitles into one video.
#[derive(Debug, Clone)]
pub struct BurnSpec {
    /// The source video (kept untouched; a new file is written).
    pub video: PathBuf,
    pub output: PathBuf,
    /// Source resolution — ASS PlayRes and strip positions target this.
    pub width: u32,
    pub height: u32,
    pub backing: BackingStyle,
    /// Styled ASS text (per-speaker colours, 23-field Style lines). When a
    /// libass ffmpeg is available this burns in a single pass.
    pub ass: Option<String>,
    /// Strip fallback inputs in cue order (non-overlapping, as subtitle
    /// timing is).
    pub cues: Vec<StripInput>,
}

/// `ass='…'` filtergraph path escaping: backslash first, then the
/// characters the filter-option parser treats specially.
fn escape_filter_path(p: &Path) -> String {
    let s = p.to_string_lossy();
    let mut out = String::with_capacity(s.len() + 8);
    for c in s.chars() {
        match c {
            '\\' | '\'' | ':' | ',' => {
                out.push('\\');
                out.push(c);
            }
            _ => out.push(c),
        }
    }
    out
}

fn banner_height(height: u32) -> u32 {
    // 22% of the frame — matches the video maker's band and covers the
    // subtitle block with MarginV (5%).
    ((height as f64) * 0.22).round() as u32
}

/// Split the cues into consecutive groups of at most [`MAX_STRIPS_PER_PASS`].
fn strip_chunks(cues: &[StripInput]) -> Vec<Vec<StripInput>> {
    cues.chunks(MAX_STRIPS_PER_PASS)
        .map(<[StripInput]>::to_vec)
        .collect()
}

/// The libass program for this spec, when its ASS text is usable.
fn ass_program(spec: &BurnSpec) -> Option<PathBuf> {
    spec.ass
        .as_ref()
        .filter(|a| !a.trim().is_empty())
        .and_then(|_| locate::ffmpeg_with_ass())
}

/// The filter_complex script for a single-pass strip spec — written to a
/// file (passed via the option from [`crate::locate::filter_complex_script_option`]). Cue strips enter as
/// regular `-i` inputs, so the graph itself contains no paths at all.
pub fn filter_script(spec: &BurnSpec) -> String {
    let (w, h) = (spec.width, spec.height);
    let mut script = String::new();
    let mut base = String::from("0:v");
    if spec.backing == BackingStyle::Banner {
        let band = banner_height(h);
        script.push_str(&format!(
            "[0:v]drawbox=x=0:y={}:w={w}:h={band}:color=black@0.55:t=fill[b0];\n",
            h - band
        ));
        base = String::from("b0");
    }
    // Overlay chain: [base][strip0]overlay→[o0]; [o0][strip1]overlay→[o1]…
    // The last overlay's output label is the final [v] (aliased at the end).
    for (i, cue) in spec.cues.iter().enumerate() {
        let out = format!("o{i}");
        script.push_str(&format!(
            "[{base}][{}:v]overlay=x={}:y={}:enable='between(t,{:.2},{:.2})'[{out}];\n",
            i + 1,
            cue.x,
            cue.y,
            cue.start.max(0.0),
            cue.end.max(cue.start)
        ));
        base = out;
    }
    // Name the final stream [v] for `-map [v]`.
    script.push_str(&format!("[{base}]null[v]"));
    script
}

/// The exact ffmpeg argv for a single-pass strip spec (literal program
/// name prepended by the caller). Pure so tests can pin the composition.
pub fn args(spec: &BurnSpec, filter_file: &Path) -> Vec<String> {
    let mut a: Vec<String> = ["-hide_banner", "-nostdin", "-loglevel", "error", "-y"]
        .iter()
        .map(|s| s.to_string())
        .collect();
    a.push("-i".into());
    a.push(spec.video.display().to_string());
    // Single-frame strip inputs: overlay's default eof_action=repeat keeps
    // the frame available for the whole enable window — no `-loop` needed.
    for cue in &spec.cues {
        a.push("-i".into());
        a.push(cue.png.display().to_string());
    }
    a.push(crate::locate::filter_complex_script_option().into());
    a.push(filter_file.display().to_string());
    a.push("-map".into());
    a.push("[v]".into());
    a.push("-map".into());
    a.push("0:a?".into()); // optional: works for video-only sources too
    a.extend(
        [
            "-c:v",
            "libx264",
            "-preset",
            "medium",
            "-crf",
            "20",
            "-pix_fmt",
            "yuv420p",
            "-c:a",
            "copy",
            "-movflags",
            "+faststart",
            "-progress",
            "pipe:1",
            "-nostats",
        ]
        .iter()
        .map(|s| s.to_string()),
    );
    a.push(spec.output.display().to_string());
    a
}

/// Burn, blocking the calling thread. Reports progress as 0.0–1.0 through
/// `progress` (relative to `total` seconds of output); setting `cancel`
/// kills ffmpeg (the function then reports cancellation via `Err` with
/// "cancelled" in the message).
pub fn burn(
    spec: &BurnSpec,
    total: f64,
    cancel: &AtomicBool,
    mut progress: impl FnMut(f64),
) -> Result<()> {
    if let Some(dir) = spec.output.parent() {
        std::fs::create_dir_all(dir)
            .with_context(|| format!("could not create {}", dir.display()))?;
    }
    if let Some(program) = ass_program(spec) {
        return burn_with_ass(spec, &program, total, cancel, &mut progress);
    }
    burn_with_strips(spec, total, cancel, &mut progress)
}

/// Single-pass burn through libass (`ass=` filter) — one ffmpeg run for
/// any cue count. `plate` backing lives inside the ASS (BorderStyle=3);
/// `banner` draws a translucent band ahead of the text.
fn burn_with_ass(
    spec: &BurnSpec,
    program: &Path,
    total: f64,
    cancel: &AtomicBool,
    progress: &mut impl FnMut(f64),
) -> Result<()> {
    let ass_text = spec
        .ass
        .as_ref()
        .expect("burn_with_ass requires ASS text; caller checks ass_program");
    let stamp = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_millis())
        .unwrap_or(0);
    let ass_path = std::env::temp_dir().join(format!("myvideo-burn-{stamp}.ass"));
    std::fs::write(&ass_path, ass_text)
        .with_context(|| format!("could not write {}", ass_path.display()))?;

    let mut vf = String::new();
    if spec.backing == BackingStyle::Banner {
        let band = banner_height(spec.height);
        vf.push_str(&format!(
            "drawbox=x=0:y={}:w={}:h={band}:color=black@0.55:t=fill,",
            spec.height - band,
            spec.width
        ));
    }
    vf.push_str(&format!("ass='{}'", escape_filter_path(&ass_path)));

    let mut cmd = Command::new(program);
    cmd.env("PATH", locate::augmented_path())
        .args(["-hide_banner", "-nostdin", "-loglevel", "error", "-y", "-i"])
        .arg(&spec.video)
        .arg("-vf")
        .arg(&vf)
        .args([
            "-c:v",
            "libx264",
            "-preset",
            "medium",
            "-crf",
            "20",
            "-pix_fmt",
            "yuv420p",
            "-c:a",
            "copy",
            "-movflags",
            "+faststart",
            "-progress",
            "pipe:1",
            "-nostats",
        ])
        .arg(&spec.output);
    let outcome = run_ffmpeg(cmd, 0.0, total, cancel, progress);
    let _ = std::fs::remove_file(&ass_path);
    outcome?;
    validate_media_file(&spec.output, "burning")
}

/// Strip-overlay fallback: single pass when the cue count fits, otherwise
/// chunked passes over consecutive time windows + `-c copy` concat.
#[expect(
    clippy::too_many_lines,
    reason = "builds the ffmpeg strip filter graph in one pass over the cue list"
)]
fn burn_with_strips(
    spec: &BurnSpec,
    total: f64,
    cancel: &AtomicBool,
    progress: &mut impl FnMut(f64),
) -> Result<()> {
    locate::require_ffmpeg()?;
    let chunks = strip_chunks(&spec.cues);
    if chunks.is_empty() {
        anyhow::bail!("there are no subtitle strips to burn");
    }
    if chunks.len() == 1 {
        let filter_file = spec.output.with_extension("filter.txt");
        std::fs::write(&filter_file, filter_script(spec))
            .with_context(|| format!("could not write {}", filter_file.display()))?;
        let outcome = run_ffmpeg(
            strip_command(spec, &filter_file, 0.0, None, spec.output.clone()),
            0.0,
            total,
            cancel,
            progress,
        );
        let _ = std::fs::remove_file(&filter_file);
        outcome?;
        return validate_media_file(&spec.output, "burning");
    }

    // Chunked: re-base each chunk's enable windows onto its own window
    // (input seek resets timestamps to 0), encode every chunk to its own
    // mp4 part, then concatenate with stream copy.
    let stamp = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_millis())
        .unwrap_or(0);
    let part_dir = std::env::temp_dir().join(format!("myvideo-burn-{stamp}"));
    std::fs::create_dir_all(&part_dir)
        .with_context(|| format!("could not create {}", part_dir.display()))?;

    let mut parts: Vec<PathBuf> = Vec::new();
    let mut outcome: Result<()> = Ok(());
    for (k, chunk) in chunks.iter().enumerate() {
        if cancel.load(Ordering::Relaxed) {
            outcome = Err(anyhow::anyhow!("burn cancelled"));
            break;
        }
        let a = if k == 0 { 0.0 } else { chunk[0].start.max(0.0) };
        let b = chunks
            .get(k + 1)
            .map(|next| next[0].start.max(a))
            .unwrap_or_else(|| total.max(a));
        let part = part_dir.join(format!("part{k:03}.mp4"));
        let mut filter = String::new();
        let mut base = String::from("0:v");
        if spec.backing == BackingStyle::Banner {
            let band = banner_height(spec.height);
            filter.push_str(&format!(
                "[0:v]drawbox=x=0:y={}:w={}:h={band}:color=black@0.55:t=fill[b0];\n",
                spec.height - band,
                spec.width
            ));
            base = String::from("b0");
        }
        for (i, cue) in chunk.iter().enumerate() {
            let out = format!("o{i}");
            filter.push_str(&format!(
                "[{base}][{}:v]overlay=x={}:y={}:enable='between(t,{:.2},{:.2})'[{out}];\n",
                i + 1,
                cue.x,
                cue.y,
                (cue.start - a).max(0.0),
                (cue.end - a).max(0.0)
            ));
            base = out;
        }
        filter.push_str(&format!("[{base}]null[v]"));
        let filter_file = part.with_extension("filter.txt");
        if let Err(e) = std::fs::write(&filter_file, &filter) {
            outcome = Err(anyhow::anyhow!(
                "could not write {}: {e}",
                filter_file.display()
            ));
            break;
        }
        let mut cmd = Command::new("ffmpeg");
        cmd.env("PATH", locate::augmented_path())
            .args([
                "-hide_banner",
                "-nostdin",
                "-loglevel",
                "error",
                "-y",
                "-ss",
            ])
            .arg(format!("{a:.3}"))
            .arg("-t")
            .arg(format!("{:.3}", b - a))
            .arg("-i")
            .arg(&spec.video);
        for cue in chunk {
            cmd.arg("-i").arg(&cue.png);
        }
        cmd.arg(crate::locate::filter_complex_script_option())
            .arg(&filter_file)
            .args(["-map", "[v]", "-map", "0:a?"])
            .args([
                "-c:v",
                "libx264",
                "-preset",
                "medium",
                "-crf",
                "20",
                "-pix_fmt",
                "yuv420p",
                // Re-encoded so concat boundaries stay exact.
                "-c:a",
                "aac",
                "-b:a",
                "192k",
                "-progress",
                "pipe:1",
                "-nostats",
            ])
            .arg(&part);
        raise_nofile(&mut cmd, (chunk.len() as u64) * 4 + 512);
        outcome = run_ffmpeg(cmd, a, total, cancel, progress);
        let _ = std::fs::remove_file(&filter_file);
        if outcome.is_err() {
            break;
        }
        parts.push(part);
    }

    if outcome.is_ok() {
        let list = part_dir.join("concat.txt");
        let listing = parts
            .iter()
            .map(|p| format!("file '{}'\n", p.display()))
            .collect::<String>();
        outcome = std::fs::write(&list, listing)
            .with_context(|| format!("could not write {}", list.display()));
        if outcome.is_ok() {
            let mut cmd = Command::new("ffmpeg");
            cmd.env("PATH", locate::augmented_path())
                .args([
                    "-hide_banner",
                    "-nostdin",
                    "-loglevel",
                    "error",
                    "-y",
                    "-f",
                    "concat",
                    "-safe",
                    "0",
                    "-i",
                ])
                .arg(&list)
                .args(["-c", "copy", "-movflags", "+faststart"])
                .arg(&spec.output);
            outcome = run_ffmpeg(cmd, total, total, cancel, progress);
        }
        outcome = outcome.and_then(|()| validate_media_file(&spec.output, "burning"));
    }
    let _ = std::fs::remove_dir_all(&part_dir);
    outcome
}

/// Build the ffmpeg command for a single-pass strip burn. `seek` seconds
/// are cut from the video start (`None` = start at 0); `output` is the
/// destination (the real output or a chunk part).
fn strip_command(
    spec: &BurnSpec,
    filter_file: &Path,
    seek: f64,
    duration: Option<f64>,
    output: PathBuf,
) -> Command {
    let mut cmd = Command::new("ffmpeg");
    cmd.env("PATH", locate::augmented_path()).args([
        "-hide_banner",
        "-nostdin",
        "-loglevel",
        "error",
        "-y",
    ]);
    if seek > 0.0 {
        cmd.arg("-ss").arg(format!("{seek:.3}"));
    }
    if let Some(d) = duration {
        cmd.arg("-t").arg(format!("{d:.3}"));
    }
    cmd.arg("-i").arg(&spec.video);
    for cue in &spec.cues {
        cmd.arg("-i").arg(&cue.png);
    }
    cmd.arg(crate::locate::filter_complex_script_option())
        .arg(filter_file)
        .args(["-map", "[v]", "-map", "0:a?"])
        .args([
            "-c:v",
            "libx264",
            "-preset",
            "medium",
            "-crf",
            "20",
            "-pix_fmt",
            "yuv420p",
            "-c:a",
            "copy",
            "-progress",
            "pipe:1",
            "-nostats",
        ])
        .arg(output);
    raise_nofile(&mut cmd, (spec.cues.len() as u64) * 4 + 512);
    cmd
}

/// Raise the child's file-descriptor soft limit: GUI-launched apps on
/// macOS start at 256, and every strip input costs a handful of fds.
/// Best effort — clamped to the hard limit, ignored when unsupported.
#[cfg(unix)]
fn raise_nofile(cmd: &mut Command, needed: u64) {
    use std::os::unix::process::CommandExt;
    unsafe {
        cmd.pre_exec(move || {
            let mut lim = libc::rlimit {
                rlim_cur: 0,
                rlim_max: 0,
            };
            if libc::getrlimit(libc::RLIMIT_NOFILE, &mut lim) != 0 {
                return Ok(());
            }
            let target = needed.min(lim.rlim_max);
            if lim.rlim_cur < target {
                lim.rlim_cur = target;
                let _ = libc::setrlimit(libc::RLIMIT_NOFILE, &lim);
            }
            Ok(())
        });
    }
}

#[cfg(not(unix))]
fn raise_nofile(_cmd: &mut Command, _needed: u64) {}

/// Spawn the prepared command, watch `-progress` stdout, honour `cancel`,
/// and surface the last stderr lines on failure. `offset`/`total` map a
/// chunk's out_time onto the overall 0.0–1.0 progress scale.
fn run_ffmpeg(
    mut cmd: Command,
    offset: f64,
    total: f64,
    cancel: &AtomicBool,
    progress: &mut impl FnMut(f64),
) -> Result<()> {
    cmd.stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    let mut child = cmd.spawn().context("could not start ffmpeg for burning")?;
    let stdout = child.stdout.take().expect("stdout piped above");
    let stderr = child.stderr.take().expect("stderr piped above");
    let err_reader = std::thread::spawn(move || {
        let mut buf = String::new();
        let mut reader = BufReader::new(stderr);
        let _ = reader.read_to_string(&mut buf);
        buf
    });
    let mut reader = BufReader::new(stdout);

    let outcome = loop {
        if cancel.load(Ordering::Relaxed) {
            let _ = child.kill();
            break Err(anyhow::anyhow!("burn cancelled"));
        }
        let mut line = String::new();
        match reader.read_line(&mut line) {
            Ok(0) => break finish(child.wait()),
            Ok(_) => {
                if let Some(secs) = crate::render::parse_out_time(line.trim_end()) {
                    let overall = offset + secs;
                    let frac = if total > 0.0 {
                        (overall / total).clamp(0.0, 1.0)
                    } else {
                        0.0
                    };
                    progress(frac);
                }
            }
            Err(e) => {
                let _ = child.kill();
                break Err(anyhow::anyhow!("burn progress read failed: {e}"));
            }
        }
    };
    let stderr_tail = err_reader
        .join()
        .unwrap_or_default()
        .lines()
        .rev()
        .take(4)
        .collect::<Vec<_>>()
        .into_iter()
        .rev()
        .collect::<Vec<_>>()
        .join(" | ");
    match outcome {
        Ok(()) => Ok(()),
        Err(e) if format!("{e}").contains("cancelled") => Err(e),
        Err(e) => Err(anyhow::anyhow!("{e} — ffmpeg said: {stderr_tail}")),
    }
}

fn finish(status: std::io::Result<std::process::ExitStatus>) -> Result<()> {
    match status {
        Ok(s) if s.success() => Ok(()),
        Ok(s) => Err(anyhow::anyhow!("ffmpeg burn failed (exit {:?})", s.code())),
        Err(e) => Err(anyhow::anyhow!("ffmpeg burn wait failed: {e}")),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn spec() -> BurnSpec {
        BurnSpec {
            video: PathBuf::from("/tmp/in.mp4"),
            output: PathBuf::from("/tmp/out.mp4"),
            width: 1280,
            height: 720,
            backing: BackingStyle::None,
            ass: None,
            cues: Vec::new(),
        }
    }

    fn strip(n: usize) -> StripInput {
        StripInput {
            png: PathBuf::from(format!("/tmp/s{n}.png")),
            start: n as f64,
            end: n as f64 + 1.0,
            x: 10,
            y: 20,
        }
    }

    #[test]
    fn args_are_deterministic_and_literal() {
        let s = spec();
        let a = args(&s, Path::new("/tmp/f.txt"));
        assert_eq!(a.first().map(String::as_str), Some("-hide_banner"));
        assert!(a.windows(2).any(|w| w == ["-i", "/tmp/in.mp4"]));
        let script_opt = crate::locate::filter_complex_script_option();
        assert!(a.contains(&script_opt.to_string()));
        assert!(a.windows(2).any(|w| w == [script_opt, "/tmp/f.txt"]));
        assert!(a.contains(&"libx264".to_string()));
        // Audio is stream-copied and optional (video-only sources survive).
        assert!(a.windows(2).any(|w| w == ["-map", "0:a?"]));
        assert!(a.windows(2).any(|w| w == ["-c:a", "copy"]));
        assert_eq!(a.last().map(String::as_str), Some("/tmp/out.mp4"));
    }

    #[test]
    fn cues_become_plain_inputs_without_loop() {
        let mut s = spec();
        s.cues = vec![strip(0), strip(1)];
        let a = args(&s, Path::new("/f"));
        assert!(a.windows(2).any(|w| w == ["-i", "/tmp/s0.png"]));
        assert!(a.windows(2).any(|w| w == ["-i", "/tmp/s1.png"]));
        // No -loop/-framerate anywhere: the video dictates the timeline.
        assert!(!a.contains(&"-loop".to_string()));
    }

    #[test]
    fn filter_script_overlays_on_the_video() {
        let mut s = spec();
        s.cues = vec![StripInput {
            png: PathBuf::from("/tmp/s0.png"),
            start: 1.0,
            end: 2.0,
            x: 640,
            y: 500,
        }];
        let f = filter_script(&s);
        assert!(f.contains("[0:v][1:v]overlay=x=640:y=500:enable='between(t,1.00,2.00)'[o0];"));
        assert!(f.trim_end().ends_with("[o0]null[v]"));
    }

    #[test]
    fn filter_script_banner_draws_a_band_first() {
        let mut s = spec();
        s.backing = BackingStyle::Banner;
        s.cues = vec![StripInput {
            png: PathBuf::from("/tmp/s0.png"),
            start: 1.0,
            end: 2.0,
            x: 640,
            y: 500,
        }];
        let f = filter_script(&s);
        // 22% of 720 = 158.4 → 158; y = 720-158 = 562.
        assert!(f.contains("drawbox=x=0:y=562:w=1280:h=158:color=black@0.55:t=fill"));
        assert!(f.contains("[b0][1:v]overlay="));
        assert!(f.trim_end().ends_with("[o0]null[v]"));

        // Plate strips carry their own box → no drawbox.
        s.backing = BackingStyle::Plate;
        let f = filter_script(&s);
        assert!(!f.contains("drawbox"), "plate styling is baked into strips");
        assert!(f.contains("[0:v][1:v]overlay="));
    }

    #[test]
    fn filter_script_without_cues_maps_the_video() {
        let f = filter_script(&spec());
        assert!(f.contains("[0:v]null[v]"), "bare spec maps a [v]: {f}");
        let mut s = spec();
        s.backing = BackingStyle::Banner;
        let f = filter_script(&s);
        assert!(
            f.contains("[b0]null[v]"),
            "banner-only still maps a [v]: {f}"
        );
    }

    #[test]
    fn strip_chunks_cap_inputs_per_pass() {
        let cues: Vec<_> = (0..(MAX_STRIPS_PER_PASS * 2 + 5)).map(strip).collect();
        let chunks = strip_chunks(&cues);
        assert_eq!(chunks.len(), 3);
        assert!(
            chunks.iter().all(|c| c.len() <= MAX_STRIPS_PER_PASS),
            "no chunk exceeds the per-pass input cap"
        );
        assert_eq!(chunks.iter().map(|c| c.len()).sum::<usize>(), cues.len());
        let few = strip_chunks(&cues[..2]);
        assert_eq!(few.len(), 1, "small sets stay single-pass");
    }

    #[test]
    fn filter_paths_escape_special_characters() {
        let escaped = escape_filter_path(Path::new("/a b/c'd:e,f\\g.ass"));
        assert_eq!(escaped, "/a b/c\\'d\\:e\\,f\\\\g.ass");
        assert_eq!(
            escape_filter_path(Path::new("/tmp/plain.ass")),
            "/tmp/plain.ass"
        );
    }

    /// Real E2E through the LIBASS path with the workspace's own ASS
    /// serializer (dev-dependency): proves the 23-field style fix renders
    /// visible text — the exact bug that used to pass silently. Skipped
    /// when no libass ffmpeg exists on the machine.
    #[test]
    #[expect(
        clippy::too_many_lines,
        reason = "one end-to-end test arranges, renders and asserts a real ffmpeg run"
    )]
    fn burns_ass_subtitles_into_a_real_video_and_changes_pixels() {
        let Some(_program) = locate::ffmpeg_with_ass() else {
            eprintln!("skipping: no libass ffmpeg on this machine");
            return;
        };
        let dir = tempfile::tempdir().expect("tempdir");
        let video = dir.path().join("in.mp4");
        let run = |args: &[&str], out: &Path| {
            let st = Command::new("ffmpeg")
                .env("PATH", locate::augmented_path())
                .args(args)
                .arg("-y")
                .arg("-loglevel")
                .arg("error")
                .arg(out)
                .status()
                .expect("ffmpeg should start");
            assert!(st.success(), "fixture generation failed for {out:?}");
        };
        run(
            &[
                "-f",
                "lavfi",
                "-i",
                "testsrc2=duration=2:size=320x180:rate=10",
                "-f",
                "lavfi",
                "-i",
                "sine=frequency=440:duration=2",
                "-c:v",
                "libx264",
                "-pix_fmt",
                "yuv420p",
                "-c:a",
                "aac",
                "-shortest",
            ],
            &video,
        );

        // The real serializer: per-speaker style, plate backing, prefix.
        let mut doc = subtitle::SubtitleDocument::new();
        let id = doc.ensure_speaker("spk_bohm", "Bohm");
        let mut cue = subtitle::Cue::new(0.3, 1.7, "hallo spreker");
        cue.speaker_id = Some(id);
        cue.speaker_name = Some("Bohm".into());
        doc.cues.push(cue);
        let ass =
            subtitle::serialize_ass_sized(&doc, "{name}: ", (320, 180), true).expect("serialize");

        let output = dir.path().join("out.mp4");
        let spec = BurnSpec {
            video: video.clone(),
            output: output.clone(),
            width: 320,
            height: 180,
            backing: BackingStyle::Plate,
            ass: Some(ass),
            cues: Vec::new(),
        };
        let mut progress = Vec::new();
        burn(&spec, 2.0, &AtomicBool::new(false), |f| progress.push(f))
            .expect("burn should succeed");

        let info = crate::probe::probe(&output).expect("probe burned file");
        assert!(info.has_video && info.has_audio, "mp4 keeps both tracks");
        assert!((1.5..=4.0).contains(&info.duration), "duration ≈ 2 s");
        assert!(progress.iter().any(|f| *f >= 0.5), "progress reported");

        // Pixel proof inside the cue window: burned frame must visibly
        // differ from the source frame.
        let grab = |src: &Path, at: &str, out: &Path| {
            run(
                &[
                    "-ss",
                    at,
                    "-i",
                    src.to_str().expect("utf8 path"),
                    "-frames:v",
                    "1",
                    "-update",
                    "1",
                ],
                out,
            );
        };
        grab(&video, "1.0", &dir.path().join("src.png"));
        grab(&output, "1.0", &dir.path().join("out.png"));
        let decode = |p: &Path| -> Vec<u8> {
            let file = std::fs::File::open(p).expect("open frame png");
            let decoder = png::Decoder::new(file);
            let mut reader = decoder.read_info().expect("png info");
            let mut buf = vec![0; reader.output_buffer_size()];
            let info = reader.next_frame(&mut buf).expect("png frame");
            buf[..info.buffer_size()].to_vec()
        };
        let (a, b) = (
            decode(&dir.path().join("src.png")),
            decode(&dir.path().join("out.png")),
        );
        assert_eq!(a.len(), b.len(), "same-size frames");
        let diff = a
            .iter()
            .zip(&b)
            .filter(|(x, y)| x.abs_diff(**y) > 8)
            .count();
        assert!(
            diff > a.len() / 200,
            "burned frame must visibly differ ({diff} of {} bytes)",
            a.len()
        );
    }

    /// Real E2E through the CHUNKED strip path: more cues than
    /// MAX_STRIPS_PER_PASS forces multiple passes + concat. This is the
    /// beyond_limits failure mode (ffmpeg dies at ~1000 inputs), proven
    /// fixed — text must appear in BOTH the first and the last chunk.
    #[test]
    #[expect(
        clippy::too_many_lines,
        reason = "one end-to-end test arranges, renders and asserts the chunked burn path"
    )]
    fn chunks_strips_when_there_are_too_many_for_one_pass() {
        if locate::which("ffmpeg").is_none() {
            eprintln!("skipping: ffmpeg not installed");
            return;
        }
        let Ok(font_path) = crate::textstrip::find_font() else {
            eprintln!("skipping: no system font for strip rasterization");
            return;
        };
        let font_bytes = std::fs::read(&font_path).expect("read font");

        let dir = tempfile::tempdir().expect("tempdir");
        let video = dir.path().join("in.mp4");
        let run = |args: &[&str], out: &Path| {
            let st = Command::new("ffmpeg")
                .env("PATH", locate::augmented_path())
                .args(args)
                .arg("-y")
                .arg("-loglevel")
                .arg("error")
                .arg(out)
                .status()
                .expect("ffmpeg should start");
            assert!(st.success(), "fixture generation failed for {out:?}");
        };
        run(
            &[
                "-f",
                "lavfi",
                "-i",
                "testsrc2=duration=8:size=320x180:rate=10",
                "-f",
                "lavfi",
                "-i",
                "sine=frequency=440:duration=8",
                "-c:v",
                "libx264",
                "-pix_fmt",
                "yuv420p",
                "-c:a",
                "aac",
                "-shortest",
            ],
            &video,
        );

        // MAX+2 cues: the first at t≈0 (chunk 0), the last at t≈7.6 (final
        // chunk), the rest spread between — so both the chunk split AND
        // every concat boundary carry visible proof.
        let n = MAX_STRIPS_PER_PASS + 2;
        let mut cues = Vec::with_capacity(n);
        for i in 0..n {
            let text = if i == 0 {
                "eerste chunk"
            } else if i == n - 1 {
                "laatste chunk"
            } else {
                "middel"
            };
            let strip =
                crate::textstrip::render_strip(&font_bytes, text, [255, 140, 0], true, 16.0, 200.0)
                    .expect("render strip");
            let png = dir.path().join(format!("s{i}.png"));
            crate::textstrip::write_png(&png, &strip).expect("write strip");
            let start = if i == 0 {
                0.0
            } else if i == n - 1 {
                7.6
            } else {
                0.2 + (i as f64) * 7.4 / (n as f64 - 2.0)
            };
            cues.push(StripInput {
                png,
                start,
                end: start + 0.2,
                x: (320 - strip.width) / 2,
                y: 180 - strip.height - 6,
            });
        }

        let output = dir.path().join("out.mp4");
        let spec = BurnSpec {
            video: video.clone(),
            output: output.clone(),
            width: 320,
            height: 180,
            backing: BackingStyle::None,
            ass: None,
            cues,
        };
        let mut progress = Vec::new();
        burn(&spec, 8.0, &AtomicBool::new(false), |f| progress.push(f))
            .expect("chunked burn should succeed");

        let info = crate::probe::probe(&output).expect("probe burned file");
        assert!(info.has_video && info.has_audio, "mp4 keeps both tracks");
        assert!(
            (7.0..=16.0).contains(&info.duration),
            "duration ≈ 8 s after concat, got {}",
            info.duration
        );
        assert!(progress.iter().any(|f| *f >= 0.5), "progress reported");

        // Pixel proof in BOTH chunks: t=0.1 (chunk 0) and t=7.7 (last).
        let grab = |src: &Path, at: &str, out: &Path| {
            run(
                &[
                    "-ss",
                    at,
                    "-i",
                    src.to_str().expect("utf8 path"),
                    "-frames:v",
                    "1",
                    "-update",
                    "1",
                ],
                out,
            );
        };
        let decode = |p: &Path| -> Vec<u8> {
            let file = std::fs::File::open(p).expect("open frame png");
            let decoder = png::Decoder::new(file);
            let mut reader = decoder.read_info().expect("png info");
            let mut buf = vec![0; reader.output_buffer_size()];
            let info = reader.next_frame(&mut buf).expect("png frame");
            buf[..info.buffer_size()].to_vec()
        };
        for at in ["0.1", "7.7"] {
            grab(&video, at, &dir.path().join("src.png"));
            grab(&output, at, &dir.path().join("out.png"));
            let (a, b) = (
                decode(&dir.path().join("src.png")),
                decode(&dir.path().join("out.png")),
            );
            assert_eq!(a.len(), b.len(), "same-size frames");
            let diff = a
                .iter()
                .zip(&b)
                .filter(|(x, y)| x.abs_diff(**y) > 8)
                .count();
            assert!(
                diff > a.len() / 300,
                "burned frame at t={at} must visibly differ ({diff} of {} bytes)",
                a.len()
            );
        }
    }
}
