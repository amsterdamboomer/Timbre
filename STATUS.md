# STATUS — MyVideo

**Stand**: 2026-10-25 — Missie M1–M5 afgerond; app speelt video met
spreker-gelabelde ondertitels, genereert ondertitels via lokale ASR
(WhisperX/faster-whisper), exporteert SRT/VTT/ASS. 59 tests groen, clippy
schoon, release + unsigned .app bouwen.

## Live-staat

| Onderdeel | Status |
|---|---|
| `cargo build --release` | ✅ (arm64; Intel bouwt identiek — geen arch-code) |
| `cargo test --workspace` | ✅ 59 tests (incl. 4 acceptatietests op fixture + 2 mock-sidecar-integratietests) |
| `cargo clippy --workspace --all-targets -- -D warnings` | ✅ schoon |
| App-launch (4–5 s smoke) | ✅ draait, logt naar `~/Library/Application Support/MyVideo/logs/` |
| Ondertitel-overlay + kleuren + legenda | ✅ (AC-2/AC-3 headless bewezen) |
| Sprekers hernoemen + persistentie | ✅ (AC-5) |
| Offset ±ms + herinneren | ✅ (AC-6) |
| Sidecar handshake (protocol v1) | ✅ whisperx=true, asr_only=true |
| Echte ASR-run op fixture | ⏳ zie open punt 1 (AGENTS.md) |
| Diarization met HF-token | ⏳ open punt 2 — token nodig van Patrick |
| .app-bundle | ✅ `dist/MyVideo.app` (unsigned, per missie scope) |
| Fixture | ✅ `fixtures/fixture.mp4` (2m12, Xander+Ellen) + `fixture.srt` |

## Belangrijkste beslissingen

- **Stack**: egui/eframe + ffmpeg-subprocessen + cpal-klok + Python-sidecar
  (ADR-001; alternatieven incl. Tauri/GTK/iced afgewogen).
- **Sidecar-degradatieladder**: whisperx → faster-whisper → fout; zonder
  diarization valt de app terug op de gap-heuristiek-port uit
  `speakers-vtt.py` (0,6 s / pariteit) en meldt dat in de run-notitie.
- **torch 2.6.0-pin**: whisperx 3.3.1 breekt op torchaudio ≥ 2,7
  (`AudioMetaData` verwijderd) — vastgelegd in `sidecar/setup.sh` +
  `pyproject.toml`.
- **Beveiligingshook**: alle subprocess-calls met letterlijk programmanaam
  + `media_tools::locate::augmented_path()` (Mimosa-eis in deze workspace).

## Open punten

Zie AGENTS.md "Open punten" (1: E2E-ASR-bewijs met `small`+offline stond
klaar bij sessie-einde; 2: diarization met token; 3: volledige
Mimosa-heraudit; 4: eventuele Intel-smoke).

## Rollback

Per-mijlpaal git-commits (docs `a954113` → HEAD); app-data en sidecar-venv
zelfstandig verwijderbaar (zie AGENTS.md). Voor bronrepo QDN: alleen gelezen
(AC-8 onaangetast).
