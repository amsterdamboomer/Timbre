# ADR-001 — Technology stack for MyVideo

- **Status:** Accepted (2026-10-25, Milestone 1)
- **Deciders:** ZCode (autonomous, per mission §4 "You decide, then justify")

## Context

MyVideo needs, on macOS (Apple Silicon primary, Intel must compile):

1. Reliable local playback of mp4/mov/mkv/webm/avi + mp3/wav/m4a — **including
   formats AVFoundation/WKWebView cannot play natively (mkv, avi)**.
2. Frame-accurate subtitle overlay with per-speaker colors and prefix injection.
3. A path to integrate a Python ASR/diarization sidecar.
4. Minimal packaging friction; `cargo run --release` must just work.
5. Rust Cargo workspace at the core; no Electron/Node in the final app.

## Decision

**egui/eframe (glow) UI + ffmpeg/ffprobe subprocess decoding + cpal audio
output + Python (uv-venv) sidecar for ASR/diarization.**

| Layer | Choice | Role |
|---|---|---|
| UI + render loop | `eframe`/`egui` 0.3x (glow backend) | Screens, cue editor, settings, subtitle overlay as native text |
| Video decode | `ffmpeg` **subprocess** → raw RGBA on a pipe | One decoder process per open file; killed/respawned on seek |
| Audio decode/output | `ffmpeg` subprocess → s16le 48 kHz stereo pipe → `cpal` | Audio callback is the playback master clock |
| Subtitles | own crate `subtitle` | SRT/VTT/ASS parse+serialize, speakers, colors, offset |
| ASR/diarization | `sidecar/` Python venv (WhisperX; degrades to faster-whisper, then to gap-heuristic) | spawned/managed by `transcribe-bridge` |
| Media utilities | `media-tools` | ffprobe JSON, 16 kHz mono WAV extraction (QDN flags), thumbnails |
| Persistence | serde JSON | `<video>.myvideo.json` project files + settings |

### Why ffmpeg-as-subprocess for playback (not FFI, not a native player)

- **Format coverage:** ffmpeg decodes everything FR-1 lists; AVFoundation does
  not (mkv/avi/webm), so any "native" player still needs a transcode shim.
- **Zero linking risk:** no `libav*` dylibs to bundle or break on macOS updates;
  `cargo build --release` stays pure Rust. ffmpeg is already a hard dependency
  of this app (media-tools extraction), so no new requirement is introduced.
- **Frame-accurate seeking:** `ffmpeg -ss <t> -i …` (input seeking) is fast and,
  when decoding (not stream-copying), lands on the exact frame; on seek we
  respawn the decoder at the new position — the same kill-process-group pattern
  the QDN Electron app proved for cancellation (MIGRATION §9).
- **Hardware decode:** not required for v1 (software decode of ≤1080p on Apple
  Silicon is far faster than realtime). VideoToolbox can be added later by
  adding `-hwaccel videotoolbox` to the decoder invocation — no architectural
  change.

### A/V sync model

The cpal audio callback counts consumed samples → wall-clock playback position.
The video reader thread uploads the newest decoded frame whose PTS ≤ clock
(skipping stale frames, waiting when ahead). Audio-less media uses frame count
× frame duration as the clock. Speed changes re-launch audio with an `atempo`
filter chain and scale the video clock (FR-1: 0.25×–4×).

### Why egui over the alternatives

| Candidate | Verdict | Reason |
|---|---|---|
| **egui/eframe** | ✅ chosen | Immediate-mode = trivial per-frame subtitle overlay with per-speaker colors; strong text layout; single binary; no JS toolchain; texture-per-frame video display is a well-trodden path; pure Cargo. |
| Tauri 2 + webview | ❌ | Best-in-class native look, but WKWebView `<video>` cannot play mkv/avi/webm → every format would need an on-the-fly transcode proxy with its own seek/sync complexity; ships a node build toolchain; sidecar IPC adds a second hop (JS↔Rust↔Python). |
| iced | ❌ | Solid retained-mode Rust UI, but video-as-texture support is far less mature than egui's, and building the dense cue-list editor is faster in immediate mode. |
| Slint | ❌ | Declarative and pretty, but the video/frame-overlay story is the same problem with a smaller ecosystem; license options add friction for distribution. |
| GTK4 | ❌ | Heavy non-Rust runtime on macOS (brew dylibs), foreign look, packaging friction — fails "minimal packaging". |
| libmpv embed | ❌ | Superb playback, but render-API integration into a Rust GUI is significant FFI work, the component is GPL, and we'd still build our own overlay path for speaker-colored cues. |

## Consequences

- Video path is RGBA-over-a-pipe: ~8 MB/frame at 1080p — fine on Apple Silicon,
  but 4K60 would need a hardware-decode pass later (documented, not built).
- Intel Macs compile and run identically (no arch-specific code); software
  decode of 1080p is realtime there as well.
- The Python sidecar is optional at runtime: absent venv/models → playback and
  subtitle import still work; only "Generate subtitles" reports a clear error
  or degrades (AC-4).
- `.app` bundling only needs the Rust binary (script in `scripts/`); ffmpeg/ffprobe
  are discovered from PATH (Homebrew) at runtime.
