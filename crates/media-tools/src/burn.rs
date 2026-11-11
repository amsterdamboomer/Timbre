//! Burn the rasterized speaker-coloured subtitle strips into the ORIGINAL
//! video (the counterpart of [`crate::render`], which composes audio + a
//! background image into a new video).
//!
//! Same composition trick as the video maker: text is pre-rasterized into
//! transparent PNG strips (see [`crate::textstrip`]) because Homebrew's
//! ffmpeg 8.x ships without libass/freetype, and each strip is an `overlay`
//! input with an `enable='between(t,…)'` window. The differences: input 0
//! is the source video itself (frames pass through untouched), the output
//! keeps the source resolution, and the audio is stream-copied so the
//! original sound is re-encoded never.
//!
//! Same process posture as every ffmpeg wrapper in this workspace: a
//! **literal** program name plus [`locate::augmented_path`] — no shell.

use crate::locate;
use crate::render::{BackingStyle, StripInput};
use crate::validate_media_file;
use anyhow::{Context, Result};
use std::io::{BufRead, BufReader};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::atomic::AtomicBool;

/// Everything needed to burn the cues into one video.
#[derive(Debug, Clone)]
pub struct BurnSpec {
    /// The source video (kept untouched; a new file is written).
    pub video: PathBuf,
    pub output: PathBuf,
    /// Source resolution — strips were rasterized for exactly this size.
    pub width: u32,
    pub height: u32,
    pub backing: BackingStyle,
    /// Subtitle strips in cue order (non-overlapping, as subtitle timing is).
    pub cues: Vec<StripInput>,
}

impl BurnSpec {
    fn banner_height(&self) -> u32 {
        // 22% of the frame — matches the video maker's band and covers the
        // subtitle block with MarginV (5%).
        ((self.height as f64) * 0.22).round() as u32
    }
}

/// The filter_complex script for this spec — written to a file (passed via
/// `-filter_complex_script`). Cue strips enter as regular `-i` inputs, so
/// the graph itself contains no paths at all.
pub fn filter_script(spec: &BurnSpec) -> String {
    let (w, h) = (spec.width, spec.height);
    let mut script = String::new();
    let mut base = String::from("0:v");
    if spec.backing == BackingStyle::Banner {
        let band = spec.banner_height();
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

/// The exact ffmpeg argv for this spec (literal program name prepended by
/// the caller). Pure so tests can pin the composition.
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
    a.push("-filter_complex_script".into());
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
/// `progress`; setting `cancel` kills ffmpeg (the function then reports
/// cancellation via `Err` with "cancelled" in the message).
pub fn burn(
    spec: &BurnSpec,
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
    let mut child = cmd.spawn().context("could not start ffmpeg for burning")?;
    let stdout = child.stdout.take().expect("stdout piped above");
    let mut reader = BufReader::new(stdout);

    let outcome = loop {
        if cancel.load(std::sync::atomic::Ordering::Relaxed) {
            let _ = child.kill();
            break Err(anyhow::anyhow!("burn cancelled"));
        }
        let mut line = String::new();
        match reader.read_line(&mut line) {
            Ok(0) => break Ok(crate::render::finish(child.wait())?),
            Ok(_) => {
                if let Some(secs) = crate::render::parse_out_time(line.trim_end()) {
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
                break Err(anyhow::anyhow!("burn progress read failed: {e}"));
            }
        }
    };
    let _ = std::fs::remove_file(&filter_file);
    if outcome.is_ok() {
        validate_media_file(&spec.output, "burning")?;
    }
    outcome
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
            cues: Vec::new(),
        }
    }

    #[test]
    fn args_are_deterministic_and_literal() {
        let s = spec();
        let a = args(&s, Path::new("/tmp/f.txt"));
        assert_eq!(a.first().map(String::as_str), Some("-hide_banner"));
        assert!(a.windows(2).any(|w| w == ["-i", "/tmp/in.mp4"]));
        assert!(a.contains(&"-filter_complex_script".to_string()));
        assert!(a.contains(&"libx264".to_string()));
        // Audio is stream-copied and optional (video-only sources survive).
        assert!(a.windows(2).any(|w| w == ["-map", "0:a?"]));
        assert!(a.windows(2).any(|w| w == ["-c:a", "copy"]));
        assert_eq!(a.last().map(String::as_str), Some("/tmp/out.mp4"));
    }

    #[test]
    fn cues_become_plain_inputs_without_loop() {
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

    /// Real E2E: burn one rasterized strip into a tiny real mp4 and PROVE
    /// pixels changed — extract the same frame from source and output and
    /// diff them (the skill's "diff a frame" rule: libass-style silent
    /// no-ops must not pass this test).
    #[test]
    fn burns_strips_into_a_real_video_and_changes_pixels() {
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
                "testsrc2=duration=1:size=320x180:rate=10",
                "-f",
                "lavfi",
                "-i",
                "sine=frequency=440:duration=1",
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

        let strip = crate::textstrip::render_strip(
            &font_bytes,
            "hallo spreker",
            [255, 140, 0], // orange — a speaker colour
            true,
            24.0,
            280.0,
        )
        .expect("render strip");
        let png = dir.path().join("cue0.png");
        crate::textstrip::write_png(&png, &strip).expect("write strip png");

        let output = dir.path().join("out.mp4");
        let spec = BurnSpec {
            video: video.clone(),
            output: output.clone(),
            width: 320,
            height: 180,
            backing: BackingStyle::Plate,
            cues: vec![StripInput {
                png,
                start: 0.2,
                end: 0.8,
                x: (320 - strip.width) / 2,
                y: 180 - strip.height - 9,
            }],
        };
        let mut progress = Vec::new();
        burn(&spec, 1.0, &AtomicBool::new(false), |f| progress.push(f))
            .expect("burn should succeed");

        let info = crate::probe::probe(&output).expect("probe burned file");
        assert!(info.has_video && info.has_audio, "mp4 keeps both tracks");
        assert!((0.8..=2.0).contains(&info.duration), "duration ≈ 1 s");
        assert!(progress.iter().any(|f| *f >= 0.5), "progress reported");

        // Pixel proof: frame at t=0.5 (inside the enable window) must
        // differ from the source frame; an identical frame means the
        // overlay silently never fired.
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
        let src_frame = dir.path().join("src.png");
        let out_frame = dir.path().join("out.png");
        grab(&video, "0.5", &src_frame);
        grab(&output, "0.5", &out_frame);

        let decode = |p: &Path| -> Vec<u8> {
            let file = std::fs::File::open(p).expect("open frame png");
            let decoder = png::Decoder::new(file);
            let mut reader = decoder.read_info().expect("png info");
            let mut buf = vec![0; reader.output_buffer_size()];
            let info = reader.next_frame(&mut buf).expect("png frame");
            buf[..info.buffer_size()].to_vec()
        };
        let (a, b) = (decode(&src_frame), decode(&out_frame));
        assert_eq!(a.len(), b.len(), "same-size frames");
        let diff = a
            .iter()
            .zip(&b)
            .filter(|(x, y)| x.abs_diff(**y) > 8)
            .count();
        assert!(
            diff > a.len() / 100,
            "burned frame must visibly differ ({diff} of {} bytes)",
            a.len()
        );
    }
}
