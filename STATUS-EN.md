# STATUS — MyVideo (English version; STATUS.md is leading)

**State**: 2026-10-25 (session 2) — Mission M1–M5 complete; the app plays
video with speaker-labeled subtitles, generates subtitles via local ASR
(WhisperX/faster-whisper), exports SRT/VTT/ASS. The 📝 Cues button is now
always visible (grayed out without subtitles) with a hint in the empty
editor. 62 tests green, clippy clean, release + unsigned .app build. First
real transcription run (large-v3 + diarization + token, 111-minute video)
started and running healthily at last measurement.

## Live state

| Component | Status |
|---|---|
| `cargo build --release` | ✅ (arm64; Intel builds identically — no arch-specific code) |
| `cargo test --workspace` | ✅ 62 tests (incl. 2 new headless UI regression tests) |
| `cargo clippy --workspace --all-targets -- -D warnings` | ✅ clean |
| App launch (4–5 s smoke) | ✅ runs, logs to `~/Library/Application Support/MyVideo/logs/` |
| Subtitle overlay + colors + legend | ✅ (AC-2/AC-3 proven headless) |
| Speaker rename + persistence | ✅ (AC-5) |
| Offset ±ms + remembered | ✅ (AC-6) |
| Sidecar handshake (protocol v1) | ✅ whisperx=true, asr_only=true |
| Real ASR run | ✅ large-v3 + diarize + token, 111-min Jitsi video: 5 real speakers (session 3) |
| Diarization with HF token | ✅ pyannote proven live; gate + hub/torch compat fixed |
| Cues button without subs | ✅ always visible, grayed out + hint (session 2) |
| .app bundle | ✅ `dist/MyVideo.app` (unsigned, per mission scope) |
| Phase-1 progress/duration/focus fixes | ✅ live ASR percentages (W4 proof), bar repaints, prefix preview, duration advice, focus after dialogs — active after restart |
| Dialog crash + transcript persistence | ✅ session 3: async sheet dialogs (no nested runModal), transcript saved instantly as <video>.srt — active after restart |
| Speaker merge (W2) | ✅ merge dropdown in editor, persisted in project file |
| Cue text editing | ✅ click a line → inline edit → raw write-back to loaded file |
| Fixture | ✅ `fixtures/fixture.mp4` (2m12, Xander+Ellen) + `fixture.srt` |

## Key decisions

- **Stack**: egui/eframe + ffmpeg subprocesses + cpal clock + Python sidecar
  (ADR-001; alternatives incl. Tauri/GTK/iced considered).
- **Sidecar degradation ladder**: whisperx → faster-whisper → error; without
  diarization the app falls back to the gap-heuristic port from
  `speakers-vtt.py` (0.6 s / parity) and reports that in the run note.
- **torch 2.6.0 pin**: whisperx 3.3.1 breaks on torchaudio ≥ 2.7
  (`AudioMetaData` removed) — pinned in `sidecar/setup.sh` + `pyproject.toml`.
- **Security hook**: every subprocess call uses a literal program name +
  `media_tools::locate::augmented_path()` (Mimosa requirement in this
  workspace).

## Open points

See AGENTS.md "Open punten" (1: E2E ASR proof with `small`+offline was
prepared at session end; 2: diarization with token; 3: full Mimosa re-audit;
4: optional Intel smoke test).

## Rollback

Per-milestone git commits (docs `a954113` → HEAD); app data and the sidecar
venv can be deleted independently (see AGENTS.md). The QDN source repo was
read-only (AC-8 untouched).
