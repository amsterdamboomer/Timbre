//! Render audio + a background image + burned-in subtitles into a video
//! (session 4, phase B — the "Make video" feature from the old Electron
//! pipeline).
//!
//! Composition: the image is scaled/cropped (or letterboxed) to the target
//! resolution and looped for the audio's duration; subtitles are burned in
//! as **pre-rasterized transparent PNG strips** (see [`crate::textstrip`]),
//! one `overlay` per cue with an `enable='between(t,…)'` window. Why not
//! the `ass`/`drawtext` filters? ffmpeg builds vary: Homebrew's current
//! ffmpeg (8.x) ships without libass and freetype — but `scale`, `overlay`
//! and `drawbox` exist in every build. The black readability **plate**
//! (per-cue box) is baked into the strip pixels; the full-width **banner**
//! is an ffmpeg `drawbox`.
//!
//! Same process posture as every ffmpeg wrapper in this workspace: a
//! **literal** program name plus [`locate::augmented_path`] — no shell.

use crate::locate;
use crate::validate_media_file;
use anyhow::{Context, Result};
use std::io::{BufRead, BufReader};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::atomic::AtomicBool;

/// How the background image fills the output frame.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FitMode {
    /// Scale down to fit; black bars fill the rest (no pixels lost).
    Contain,
    /// Scale up to cover; the overflow is cropped (frame always filled).
    Cover,
}

/// Readability backing for the burned subtitles.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BackingStyle {
    /// Text with a thin black outline, straight onto the image.
    None,
    /// Semi-transparent black band across the lower part of the frame.
    Banner,
    /// Opaque black box behind every cue — baked into the strip pixels by
    /// [`crate::textstrip::render_strip`]; identical to [`BackingStyle::None`]
    /// at the ffmpeg level.
    Plate,
}

/// One pre-rasterized cue: its PNG strip, active time window and position
/// (already computed for the output resolution).
#[derive(Debug, Clone)]
pub struct StripInput {
    pub png: PathBuf,
    pub start: f64,
    pub end: f64,
    pub x: u32,
    pub y: u32,
}

/// Everything needed to render one video.
#[derive(Debug, Clone)]
pub struct RenderSpec {
    pub audio: PathBuf,
    pub image: PathBuf,
    pub output: PathBuf,
    pub width: u32,
    pub height: u32,
    pub fit: FitMode,
    pub backing: BackingStyle,
    pub fps: u32,
    /// Trim window on the audio in seconds: `(start, end)`; `end = 0` means
    /// "to the end".
    pub trim: (f64, f64),
    /// Subtitle strips in cue order (non-overlapping, as subtitle timing is).
    pub cues: Vec<StripInput>,
}

impl RenderSpec {
    /// Effective render duration (seconds), given the probed audio duration.
    pub fn duration(&self, audio_total: f64) -> f64 {
        let start = self.trim.0.max(0.0);
        let end = if self.trim.1 > start {
            self.trim.1
        } else {
            audio_total
        };
        (end - start).max(0.0)
    }

    fn banner_height(&self) -> u32 {
        // 22% of the frame — covers the subtitle block with MarginV (5%).
        ((self.height as f64) * 0.22).round() as u32
    }
}

/// The filter_complex script for this spec — written to a file (passed via
/// the option from [`crate::locate::filter_complex_script_option`]). Cue strips enter as regular `-i` inputs, so
/// the graph itself contains no paths at all.
pub fn filter_script(spec: &RenderSpec) -> String {
    let (w, h) = (spec.width, spec.height);
    let mut script = String::from("[1:v]");
    match spec.fit {
        FitMode::Cover => script.push_str(&format!(
            "scale={w}:{h}:force_original_aspect_ratio=increase,crop={w}:{h}"
        )),
        FitMode::Contain => script.push_str(&format!(
            "scale={w}:{h}:force_original_aspect_ratio=decrease,\
             pad={w}:{h}:(ow-iw)/2:(oh-ih)/2:color=black"
        )),
    }
    script.push_str(",setsar=1[bgb];\n");

    // Input indices: 0 = audio, 1 = image, 2.. = cue strips.
    let mut base = String::from("bgb");
    if spec.backing == BackingStyle::Banner {
        let band = spec.banner_height();
        script.push_str(&format!(
            "[bgb]drawbox=x=0:y={}:w={w}:h={band}:color=black@0.55:t=fill[bg];\n",
            h - band
        ));
        base = String::from("bg");
    }

    // Overlay chain: [base][strip0]overlay→[o0]; [o0][strip1]overlay→[o1]…
    // The last overlay's output label is the final [v] (aliased at the end).
    for (i, cue) in spec.cues.iter().enumerate() {
        let out = format!("o{i}");
        script.push_str(&format!(
            "[{base}][{}:v]overlay=x={}:y={}:enable='between(t,{:.2},{:.2})'[{out}];\n",
            i + 2,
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

/// The exact ffmpeg argv for this spec (literal program name prepended by
/// the caller). Pure so tests can pin the composition.
pub fn args(spec: &RenderSpec, filter_file: &Path) -> Vec<String> {
    let mut a: Vec<String> = ["-hide_banner", "-nostdin", "-loglevel", "error", "-y"]
        .iter()
        .map(|s| s.to_string())
        .collect();
    let (start, end) = spec.trim;
    if start > 0.0 {
        a.push("-ss".into());
        a.push(format!("{start:.3}"));
    }
    a.push("-i".into());
    a.push(spec.audio.display().to_string());
    a.push("-loop".into());
    a.push("1".into());
    a.push("-framerate".into());
    a.push(spec.fps.to_string());
    a.push("-i".into());
    a.push(spec.image.display().to_string());
    for cue in &spec.cues {
        a.push("-loop".into());
        a.push("1".into());
        a.push("-framerate".into());
        a.push(spec.fps.to_string());
        a.push("-i".into());
        a.push(cue.png.display().to_string());
    }
    a.push(crate::locate::filter_complex_script_option().into());
    a.push(filter_file.display().to_string());
    a.push("-map".into());
    a.push("[v]".into());
    a.push("-map".into());
    a.push("0:a:0".into());
    if end > start {
        a.push("-t".into());
        a.push(format!("{:.3}", end - start));
    }
    a.extend(
        [
            "-shortest",
            "-c:v",
            "libx264",
            "-preset",
            "medium",
            "-crf",
            "20",
            "-pix_fmt",
            "yuv420p",
            "-c:a",
            "aac",
            "-b:a",
            "192k",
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

/// Render, blocking the calling thread. Reports progress as 0.0–1.0 through
/// `progress`; setting `cancel` kills ffmpeg (the function then reports
/// cancellation via `Err` with "cancelled" in the message).
pub fn render(
    spec: &RenderSpec,
    total: f64,
    cancel: &AtomicBool,
    mut progress: impl FnMut(f64),
) -> Result<()> {
    locate::require_ffmpeg()?;
    if let Some(dir) = spec.output.parent() {
        std::fs::create_dir_all(dir)
            .with_context(|| format!("could not create {}", dir.display()))?;
    }
    let filter_file = spec.output.with_extension("filter.txt");
    std::fs::write(&filter_file, filter_script(spec))
        .with_context(|| format!("could not write {}", filter_file.display()))?;

    let mut cmd = Command::new("ffmpeg");
    cmd.env("PATH", locate::augmented_path())
        .args(args(spec, &filter_file))
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null());
    let mut child = cmd
        .spawn()
        .context("could not start ffmpeg for rendering")?;
    let stdout = child.stdout.take().expect("stdout piped above");
    let mut reader = BufReader::new(stdout);

    let outcome = loop {
        if cancel.load(std::sync::atomic::Ordering::Relaxed) {
            let _ = child.kill();
            break Err(anyhow::anyhow!("render cancelled"));
        }
        let mut line = String::new();
        match reader.read_line(&mut line) {
            Ok(0) => break Ok(finish(child.wait())?),
            Ok(_) => {
                if let Some(secs) = parse_out_time(line.trim_end()) {
                    let frac = if total > 0.0 {
                        (secs / total).clamp(0.0, 1.0)
                    } else {
                        0.0
                    };
                    progress(frac);
                }
            }
            Err(e) => {
                let _ = child.kill();
                break Err(anyhow::anyhow!("render progress read failed: {e}"));
            }
        }
    };
    let _ = std::fs::remove_file(&filter_file);
    if outcome.is_ok() {
        validate_media_file(&spec.output, "rendering")?;
    }
    outcome
}

/// `out_time_us=` lines from `-progress pipe:1` (microseconds).
pub(crate) fn parse_out_time(line: &str) -> Option<f64> {
    let rest = line.strip_prefix("out_time_us=")?.trim();
    rest.parse::<f64>().ok().map(|us| us / 1_000_000.0)
}

pub(crate) fn finish(status: std::io::Result<std::process::ExitStatus>) -> Result<()> {
    match status {
        Ok(s) if s.success() => Ok(()),
        Ok(s) => Err(anyhow::anyhow!(
            "ffmpeg render failed (exit {:?})",
            s.code()
        )),
        Err(e) => Err(anyhow::anyhow!("ffmpeg render wait failed: {e}")),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn spec() -> RenderSpec {
        RenderSpec {
            audio: PathBuf::from("/tmp/in.mp3"),
            image: PathBuf::from("/tmp/bg.png"),
            output: PathBuf::from("/tmp/out.mp4"),
            width: 1280,
            height: 720,
            fit: FitMode::Cover,
            backing: BackingStyle::None,
            fps: 25,
            trim: (0.0, 0.0),
            cues: Vec::new(),
        }
    }

    #[test]
    fn args_are_deterministic_and_literal() {
        let s = spec();
        let a = args(&s, Path::new("/tmp/f.txt"));
        assert_eq!(a.first().map(String::as_str), Some("-hide_banner"));
        assert!(a.windows(2).any(|w| w == ["-i", "/tmp/in.mp3"]));
        let script_opt = crate::locate::filter_complex_script_option();
        assert!(a.contains(&script_opt.to_string()));
        assert!(a.windows(2).any(|w| w == [script_opt, "/tmp/f.txt"]));
        assert!(a.contains(&"libx264".to_string()));
        assert_eq!(a.last().map(String::as_str), Some("/tmp/out.mp4"));
    }

    #[test]
    fn cues_become_loop_inputs() {
        let mut s = spec();
        s.cues = vec![
            StripInput {
                png: PathBuf::from("/tmp/s0.png"),
                start: 1.0,
                end: 2.0,
                x: 10,
                y: 20,
            },
            StripInput {
                png: PathBuf::from("/tmp/s1.png"),
                start: 2.0,
                end: 3.5,
                x: 12,
                y: 22,
            },
        ];
        let a = args(&s, Path::new("/f"));
        assert!(a.windows(2).any(|w| w == ["-i", "/tmp/s0.png"]));
        assert!(a.windows(2).any(|w| w == ["-i", "/tmp/s1.png"]));
    }

    #[test]
    fn trim_becomes_ss_and_t() {
        let mut s = spec();
        s.trim = (1.5, 4.25);
        let a = args(&s, Path::new("/f"));
        let ss = a.iter().position(|x| x == "-ss").unwrap();
        assert_eq!(a[ss + 1], "1.500");
        let t = a.iter().position(|x| x == "-t").unwrap();
        assert_eq!(a[t + 1], "2.750");
    }

    #[test]
    fn filter_script_cover_banner_overlays_and_plate() {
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
        assert!(f.contains("scale=1280:720:force_original_aspect_ratio=increase,crop=1280:720"));
        // 22% of 720 = 158.4 → 158; y = 720-158 = 562.
        assert!(f.contains("drawbox=x=0:y=562:w=1280:h=158:color=black@0.55:t=fill"));
        assert!(f.contains("[bg][2:v]overlay=x=640:y=500:enable='between(t,1.00,2.00)'[o0];"));
        assert!(f.trim_end().ends_with("[o0]null[v]"));

        // Plate strips carry their own box → no drawbox.
        s.backing = BackingStyle::Plate;
        let f = filter_script(&s);
        assert!(!f.contains("drawbox"), "plate styling is baked into strips");
        assert!(f.contains("[bgb][2:v]overlay="));

        s.fit = FitMode::Contain;
        let f = filter_script(&s);
        assert!(f.contains("force_original_aspect_ratio=decrease"));
        assert!(f.contains("pad=1280:720:(ow-iw)/2:(oh-ih)/2:color=black"));
    }

    #[test]
    fn filter_script_without_cues_maps_the_base() {
        let mut s = spec();
        s.backing = BackingStyle::Banner;
        let f = filter_script(&s);
        assert!(
            f.contains("[bg]null[v]"),
            "banner-only still maps a [v]: {f}"
        );
        let f = filter_script(&spec());
        assert!(f.contains("[bgb]null[v]"), "bare spec maps a [v]: {f}");
    }

    #[test]
    fn duration_uses_trim_or_total() {
        let mut s = spec();
        assert_eq!(s.duration(120.0), 120.0);
        s.trim = (10.0, 0.0); // end=0 → to the end
        assert_eq!(s.duration(120.0), 110.0);
        s.trim = (10.0, 30.0);
        assert_eq!(s.duration(120.0), 20.0);
    }

    #[test]
    fn out_time_parsing() {
        assert_eq!(parse_out_time("out_time_us=1500000"), Some(1.5));
        assert_eq!(parse_out_time("progress=end"), None);
    }

    /// Real E2E: 1 s sine + solid background + one rasterized cue strip
    /// (banner backing) → mp4. Needs an ffmpeg with libx264 (standard on
    /// Homebrew/apt/pacman builds) and one system font.
    #[test]
    fn renders_audio_image_and_cues_to_mp4() {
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
        let audio = dir.path().join("a.wav");
        let image = dir.path().join("bg.png");
        let output = dir.path().join("out.mp4");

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
                "sine=frequency=440:duration=1",
                "-c:a",
                "pcm_s16le",
            ],
            &audio,
        );
        run(
            &[
                "-f",
                "lavfi",
                "-i",
                "color=c=navy:s=64x36:d=1",
                "-frames:v",
                "1",
            ],
            &image,
        );

        let strip = crate::textstrip::render_strip(
            &font_bytes,
            "hallo",
            [255, 255, 255],
            false,
            24.0,
            400.0,
        )
        .expect("render strip");
        let png = dir.path().join("cue0.png");
        crate::textstrip::write_png(&png, &strip).expect("write strip png");

        let spec = RenderSpec {
            audio,
            image,
            output: output.clone(),
            width: 320,
            height: 180,
            fit: FitMode::Cover,
            backing: BackingStyle::Banner,
            fps: 10,
            trim: (0.0, 0.0),
            cues: vec![StripInput {
                png,
                start: 0.0,
                end: 1.0,
                x: (320 - strip.width) / 2,
                y: 180 - strip.height - 9,
            }],
        };
        let mut progress = Vec::new();
        render(&spec, 1.0, &AtomicBool::new(false), |f| progress.push(f))
            .expect("render should succeed");

        let info = crate::probe::probe(&output).expect("probe rendered file");
        assert!(
            info.has_video && info.has_audio,
            "mp4 must have both tracks"
        );
        assert!(
            (0.8..=2.0).contains(&info.duration),
            "duration ≈ 1 s, got {}",
            info.duration
        );
        assert!(
            progress.iter().any(|f| *f >= 0.5),
            "progress was reported: {progress:?}"
        );
    }
}
