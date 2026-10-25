# STATUS — MyVideo (English version; STATUS.md is leading)

**State**: 2026-10-25 — Mission M1–M5 complete; the app plays video with
speaker-labeled subtitles, generates subtitles via local ASR
(WhisperX/faster-whisper), exports SRT/VTT/ASS. 59 tests green, clippy
clean, release + unsigned .app build.

## Live state

| Component | Status |
|---|---|
| `cargo build --release` | ✅ (arm64; Intel builds identically — no arch-specific code) |
| `cargo test --workspace` | ✅ 59 tests (incl. 4 acceptance tests on the fixture + 2 mock-sidecar integration tests) |
| `cargo clippy --workspace --all-targets -- -D warnings` | ✅ clean |
| App launch (4–5 s smoke) | ✅ runs, logs to `~/Library/Application Support/MyVideo/logs/` |
| Subtitle overlay + colors + legend | ✅ (AC-2/AC-3 proven headless) |
| Speaker rename + persistence | ✅ (AC-5) |
| Offset ±ms + remembered | ✅ (AC-6) |
| Sidecar handshake (protocol v1) | ✅ whisperx=true, asr_only=true |
| Real ASR run on fixture | ⏳ see open point 1 (AGENTS.md) |
| Diarization with HF token | ⏳ open point 2 — token needed from Patrick |
| .app bundle | ✅ `dist/MyVideo.app` (unsigned, per mission scope) |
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
