//! Audio engine: an ffmpeg child decodes to s16le 48 kHz stereo on a pipe;
//! a reader thread fills the bounded ring; a cpal output callback drains it
//! and counts consumed samples — that counter *is* the master clock.

use crate::clock::atempo_chain;
use crate::Shared;
use anyhow::{Context, Result};
use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use media_tools::locate;
use std::io::Read;
use std::process::{Command, Stdio};
use std::sync::atomic::Ordering;
use std::sync::Arc;

const CHUNK: usize = 4096;

/// Start the audio path: child + reader thread + cpal stream.
/// Called once at open(); [`restart`] re-launches child + reader on
/// seek/speed changes (the cpal stream lives for the whole session).
pub fn start(shared: Arc<Shared>, at: f64) -> Result<()> {
    spawn_audio_child(&shared, at)?;
    start_cpal(shared.clone())?;
    Ok(())
}

/// Kill the current audio child and start a new one at `at`.
pub fn restart(shared: Arc<Shared>, at: f64) -> Result<()> {
    if let Some(mut c) = shared.audio_child.lock().expect("audio child lock").take() {
        let _ = c.kill();
        let _ = c.wait();
    }
    shared.ring.clear();
    shared.reader_done.store(false, Ordering::Relaxed);
    spawn_audio_child(&shared, at)?;
    Ok(())
}

/// Start the audio decoder child + its reader thread.
fn spawn_audio_child(shared: &Arc<Shared>, at: f64) -> Result<()> {
    locate::require_ffmpeg()?;
    let speed = shared.speed();
    let mut cmd = Command::new("ffmpeg");
    cmd.env("PATH", locate::augmented_path());
    cmd.arg("-hide_banner")
        .arg("-nostdin")
        .arg("-loglevel")
        .arg("error")
        .arg("-ss")
        .arg(format!("{:.3}", at.max(0.0)))
        .arg("-i")
        .arg(&shared.path)
        .arg("-map")
        .arg("0:a:0")
        .arg("-filter:a")
        // Speed via atempo (pitch-preserving). Single stage keeps 0.5–2×;
        // wider speeds chain (see atempo_chain) — one filter string, no shell.
        .arg(tempo_filter(speed))
        .arg("-f")
        .arg("s16le")
        .arg("-ar")
        .arg(shared.output_rate.to_string())
        .arg("-ac")
        .arg("2")
        .arg("-");
    cmd.stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null());
    let mut child = cmd.spawn().with_context(|| {
        format!(
            "could not start the audio decoder for {}",
            shared.path.display()
        )
    })?;
    let stdout = child.stdout.take().expect("stdout piped above");
    *shared.audio_child.lock().expect("audio child lock") = Some(child);
    shared.reader_done.store(false, Ordering::Relaxed);

    let my_session = shared.session.load(Ordering::SeqCst);
    let reader_shared = Arc::clone(shared);
    std::thread::Builder::new()
        .name("myvideo-audio-reader".into())
        .spawn(move || {
            let mut stdout = stdout;
            let mut buf = [0u8; CHUNK];
            loop {
                if reader_shared.session.load(Ordering::SeqCst) != my_session {
                    return;
                }
                match stdout.read(&mut buf) {
                    Ok(0) => {
                        reader_shared.reader_done.store(true, Ordering::Relaxed);
                        return;
                    }
                    Ok(n) => {
                        let stale = || reader_shared.session.load(Ordering::SeqCst) != my_session;
                        reader_shared.ring.push(&buf[..n], &stale);
                    }
                    Err(e) => {
                        tracing::warn!("audio pipe read error: {e}");
                        reader_shared.reader_done.store(true, Ordering::Relaxed);
                        return;
                    }
                }
            }
        })
        .map(|_| ())
        .map_err(|e| anyhow::anyhow!("could not start the audio reader thread: {e}"))
}

/// Compose the tempo filter (plain chain for 0.5–2×, chained otherwise).
fn tempo_filter(speed: f64) -> String {
    if (0.5..=2.0).contains(&speed) {
        format!("atempo={speed:.4}")
    } else {
        atempo_chain(speed)
    }
}

/// Open the default output device and drive it from the ring buffer.
fn start_cpal(shared: Arc<Shared>) -> Result<()> {
    let host = cpal::default_host();
    let device = host
        .default_output_device()
        .context("no audio output device found")?;
    let supported = device
        .default_output_config()
        .context("could not read the default output configuration")?;
    let cfg: cpal::StreamConfig = supported.into();
    let err_fn = |e| tracing::warn!("cpal audio error: {e}");

    let callback_shared = Arc::clone(&shared);
    let stream = match supported.sample_format() {
        cpal::SampleFormat::F32 => device.build_output_stream(
            cfg,
            move |data: &mut [f32], _| sink_f32(&callback_shared, data),
            err_fn,
            None,
        ),
        cpal::SampleFormat::I16 => device.build_output_stream(
            cfg,
            move |data: &mut [i16], _| sink_i16(&callback_shared, data),
            err_fn,
            None,
        ),
        cpal::SampleFormat::U16 => device.build_output_stream(
            cfg,
            move |data: &mut [u16], _| sink_u16(&callback_shared, data),
            err_fn,
            None,
        ),
        other => anyhow::bail!("unsupported audio sample format: {other:?}"),
    }
    .context("could not build the audio output stream")?;
    stream.play().context("could not start audio playback")?;

    // Leak-with-intent: the stream must outlive Player::open; it is stopped
    // when the last Arc<Shared> drops (see Shared::drop wiring below).
    std::mem::forget(stream);
    Ok(())
}

/// Core sink: fill `out` (already converted to f32) from the ring.
fn sink_f32(shared: &Shared, data: &mut [f32]) {
    let playing = shared.playing.load(Ordering::Relaxed);
    let done = shared.reader_done.load(Ordering::Relaxed);
    if done && shared.ring.is_empty() {
        // Natural EOF: silence + mark end.
        data.fill(0.0);
        if playing {
            shared.eof.store(true, Ordering::Relaxed);
        }
        return;
    }
    if !playing {
        data.fill(0.0);
        return;
    }
    let volume = if shared.muted.load(Ordering::Relaxed) {
        0.0
    } else {
        *shared.volume.lock().expect("volume lock")
    };
    let mut raw = vec![0u8; data.len() * 2]; // s16le bytes per f32 slot
    let got = shared.ring.pop_slice(&mut raw);
    if got < raw.len() {
        shared.underruns.fetch_add(1, Ordering::Relaxed);
    }
    let frames = got / 4; // bytes → stereo frames
    for (i, slot) in data.iter_mut().enumerate() {
        let frame = i / 2;
        if frame < frames {
            let byte = frame * 4 + (i % 2) * 2;
            let sample = i16::from_le_bytes([raw[byte], raw[byte + 1]]);
            *slot = sample as f32 / 32_768.0 * volume;
        } else {
            *slot = 0.0;
        }
    }
    // Count whole stereo frames as the clock.
    shared
        .frames_played
        .fetch_add(frames as u64, Ordering::Relaxed);
}

fn sink_i16(shared: &Shared, data: &mut [i16]) {
    let mut tmp = vec![0f32; data.len()];
    sink_f32(shared, &mut tmp);
    for (out, s) in data.iter_mut().zip(tmp) {
        *out = (s * 32_768.0).clamp(-32_768.0, 32_767.0) as i16;
    }
}

fn sink_u16(shared: &Shared, data: &mut [u16]) {
    let mut tmp = vec![0f32; data.len()];
    sink_f32(shared, &mut tmp);
    for (out, s) in data.iter_mut().zip(tmp) {
        *out = ((s * 32_768.0).clamp(-32_768.0, 32_767.0) as i16) as u16;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tempo_filter_ranges() {
        assert_eq!(tempo_filter(1.0), "atempo=1.0000");
        assert_eq!(tempo_filter(1.5), "atempo=1.5000");
        assert_eq!(tempo_filter(0.25), "atempo=0.5000,atempo=0.5000");
        assert_eq!(tempo_filter(4.0), "atempo=2.0000,atempo=2.0000");
    }
}
