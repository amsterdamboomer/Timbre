# STATUS — MyVideo

**Stand**: 2026-10-25 (sessie 2) — Missie M1–M5 afgerond; app speelt video
met spreker-gelabelde ondertitels, genereert ondertitels via lokale ASR
(WhisperX/faster-whisper), exporteert SRT/VTT/ASS. Cue-editor-knop altijd
zichtbaar (grijs zonder subs) + hint in lege editor. 62 tests groen, clippy
schoon, release + unsigned .app bouwen. Eerste echte transcribe-run
(large-v3 + diarize + token, 111 min video) gestart en gezond aan het
lopen bij laatste meting.

## Live-staat

| Onderdeel | Status |
|---|---|
| `cargo build --release` | ✅ (arm64; Intel bouwt identiek — geen arch-code) |
| `cargo test --workspace` | ✅ 62 tests (incl. 2 nieuwe headless UI-regressietests) |
| `cargo clippy --workspace --all-targets -- -D warnings` | ✅ schoon |
| App-launch (4–5 s smoke) | ✅ draait, logt naar `~/Library/Application Support/MyVideo/logs/` |
| Ondertitel-overlay + kleuren + legenda | ✅ (AC-2/AC-3 headless bewezen) |
| Sprekers hernoemen + persistentie | ✅ (AC-5) |
| Offset ±ms + herinneren | ✅ (AC-6) |
| Sidecar handshake (protocol v1) | ✅ whisperx=true, asr_only=true |
| Echte ASR-run | ✅ large-v3 + diarize + token, 111 min Jitsi-video: 5 echte sprekers (sessie 3) |
| Diarization met HF-token | ✅ pyannote live bewezen; gate + hub/torch-compat gefixt |
| Cue-editor-knop zonder subs | ✅ altijd zichtbaar, grijs uitgeschakeld + hint (sessie 2) |
| .app-bundle | ✅ `dist/MyVideo.app` (unsigned, per missie scope) |
| Voortgang/duur/focus-fixes fase 1 | ✅ ASR-percentages live (W4-bewijs), balk hertekent, prefix-preview, duur-advies, focus na dialogen — actief na herstart |
| Dialog-crash + transcript-persistentie | ✅ sessie 3: async sheet-dialogen (geen nested runModal), transcript direct als <video>.srt — actief na herstart |
| Sprekers samenvoegen (W2) | ✅ merge-dropdown in editor, persistent in projectbestand |
| Cue-tekst bewerken | ✅ klik op regel → inline edit → raw write-back naar geladen bestand |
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
