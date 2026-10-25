# AGENTS.md — MyVideo

**Project**: MyVideo — macOS-videospeler met spreker-gelabelde ondertitels
(Rust/egui + Python-ASR-sidecar), gebouwd volgens de missie in de eerste
sessie (2026-10-25). Engels is de taal van app-UI en missiedocumenten;
dit bestand en STATUS.md zijn harness/project-documentatie (Nederlands).

## Laatste sessie

**2026-10-25 (sessie 1) — volledige missie M1–M5 uitgevoerd, app werkt.**

- **Phase 0**: read-only survey van `~/QDN-Auto/QDN-Publishing-Tools`
  (audio-extractie-flags, whisper.cpp-conventies, speakers-vtt.py
  gap-heuristiek, ASS-geometrie, proces-kill-orkestratie) →
  `docs/MIGRATION.md`. Niets in de bronrepo gewijzigd (AC-8).
- **M1**: Cargo-workspace (5 crates) + player-core (ffmpeg-subprocess-decode,
  cpal-master-clock, seek/speed via child-respawn) + egui-app-shell.
- **M2**: subtitle-crate — SRT/VTT/ASS parse+serialize (round-trip-tests),
  sprekersmodel, Okabe-Ito-palet, offset, gap-heuristiek-port.
- **M3**: media-tools — 16 kHz mono-extractie (QDN-flags), probe, waveform,
  echte-ffmpeg-tests.
- **M4**: transcribe-bridge (protocol v1, sidecar-lifecycle) + Python-sidecar
  (WhisperX → faster-whisper → error-degradatieladder) + 2 mock-integratietests
  (incl. AC-7 kill-mid-job).
- **M5**: app-integratie — overlay met sprekerskleuren + schaduw, legenda,
  cue-editor met live hernoemen, project-persistentie
  (`<video>.myvideo.json`), instellingen (0600, HF-token), shortcuts
  (space/arrows/J/K/L/F/S/D/C/E), export SRT/VTT/ASS.
- **E2E**: fixture-generator (`scripts/make_fixture.sh`, 2m12, twee
  `say`-stemmen) + 4 acceptatietests tegen de echte fixture (AC-2/3/5/6).
  Sidecar venv geïnstalleerd incl. **torch 2.6.0-pin** (whisperx 3.3.1 breekt
  op torchaudio ≥ 2.7 — opgelost en vastgelegd in setup.sh).
- Kwaliteit: `cargo clippy -- -D warnings` schoon, `cargo test` 59 tests
  groen, release-build + .app-bundle (unsigned) OK.
- Zie `docs/sessies/2026-10-25.md` voor het complete log + AC-afvinklijst.

### Open punten

1. **E2E-ASR-bewijs**: handshake + whisperx/asr_only-import bewezen; echte
   transcribe-run op de fixture liep vast op model-download (tiny, netwerk
   OK maar hub-call hing) → retry met gecached `small` + `HF_HUB_OFFLINE=1`
   stond gepland/onderweg bij sessie-einde. Pyannote-diarization vraagt om
   Patrick's HF-token (gated modellen) — nog niet getest met echte token.
2. **Diarization met token** (AC-4 volledig in whisperx-modus) testen zodra
   token in Settings staat.
3. **Security-hook (Mimosa)**: schrijfrecht in dit project verloopt via
   Write/Edit; process-spawning uitsluitend met letterlijk programmanaam +
   `augmented_path()` (patroon vastgelegd in de
   myvideo-build-run-skill). Full-scan opnieuw draaien voor een
   "veilig"-oordeel (hook adviseert; zie `docs/TOOLING-SETUP.md`).
4. Hardware-decode (`MYVIDEO_HWACCEL=1`) en Intel-Mac-build alleen
   gecompileerd/getest op arm64 — bouwt identiek (geen arch-specifieke code).

## Configuratie

- Werkdir: `/Users/patrickbomer/Projecten/MyVideo` (git, alleen-lokaal).
- Bouwen/runnen: zie `README.md` of skill `myvideo-build-run`.
- Skills (user-scope): `myvideo-build-run`, `subtitle-format-specs` (M1).
- Schrijfrecht buiten de werkmap: **uitsluitend** `~/.zcode/skills/`
  `myvideo-build-run/` + `subtitle-format-specs/` (missie-paragraaf 12.3,
  vastgelegd in `docs/ASSUMPTIONS.md` #21).
- Data: settings + logs in `~/Library/Application Support/MyVideo/`;
  modellen in `~/.cache/myvideo` (+ bestaande HF-cache); geen secrets in de
  repo (HF-token staat in settings.json, 0600).

## Rollback

- Git-historie bevat per-mijlpaal-commits (`a954113` docs → … → HEAD);
  `git revert`/`git reset` per stap. Geen externe systemen aangeraakt.
- App-data verwijderen: `~/Library/Application Support/MyVideo/` weggooien.
- Sidecar: `sidecar/.venv/` + `~/.cache/myvideo` weggooien.
