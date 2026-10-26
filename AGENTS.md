# AGENTS.md — MyVideo

**Project**: MyVideo — videospeler met spreker-gelabelde ondertitels voor
macOS (Apple Silicon) en Linux (Rust/egui + Python-ASR-sidecar), gebouwd
volgens de missie in de eerste sessie (2026-10-25). Engels is de taal van
app-UI en missiedocumenten; dit bestand en STATUS.md zijn
harness/project-documentatie (Nederlands).

## Laatste sessie

**2026-10-26 (sessie 5) — merknaam + logo-voorstel (pentecost-premisse); wacht op Patrick.**

- Opgave: MyVideo = intern projectnaam; Patrick wilde een **publieke merknaam
  + logo**, in de *pentecost-*traditie (naam met betekenis; zuster-logo van
  MyChat's *Pentecost* op `brainfusion.nl/mychat`).
- 3 richtingen na **onderzoek** (inkomings-check): **TIMBRE** 🥇 ("de
  luidkleur die een stem uniek maakt" = de app-signatuur *elke spreker zijn
  eigen kleur*), **SHEMA** (Hebreeuws "Hoor" / „Hoor, o Israël" — diepste
  parallel, maar heilig-gebed-bagage), **VOX** (Latijn „stem" — meest
  minimalistisch, maar generiek).
- **Logo** in de etcho-stijl (donker `#1a1d3a`→`#101226`, `#2e3160` rand,
  Montserrat 600 + italic `#9aa3c7`). **Timbre-mark = de app's eigen
  Okabe-Ito-palet** (`crates/subtitle/src/palette.rs`, 7 per-spreker-kleuren)
  als audio-vooruitloper — het logo is „een stukje van wat de app toont".
- Generator: `scripts/make_brand.py` (emblem + icon + hero + twee
  runner-ups). Assets: `branding/mark/*.svg`, previews `branding/renders/`,
  volledige rationale: `docs/naam-logo-voorstel-2026-10-26.md`.
- **Status = vóorstel, nog niet in gebruik.** Code-naam `MyVideo` blijft
  (net als MyChat achter Pentecost); herlabel is beperkt tot de
  gebruiker-zichtbare laag (venstertitel/.app/landing) — **op Patrick's
  akkoord**. Open: welke naam + of/wanneer herlabelen (§ merk-doc).

**2026-10-26 (sessie 4) — fase A: Linux-port + packages; fase B: video-maker.**

- **Fase A (Linux)**: code-side port gereed — `-hwaccel videotoolbox` nu
  per-OS gegated (Linux: CPU + waarschuwing), ffmpeg-hint in foutmeldingen
  OS-afhankelijk, sidecar-foutmelding noemt het echte (XDG-)logpad,
  `setup.sh` cross-platform uv-hint. eframe linkt X11+Wayland al; cpal heeft
  ALSA + wall-clock-fallback. Settings → **Sidecar folder**: geïnstalleerde
  apps (AppImage/.app) wijzen naar een map met `sidecar/transcribe.py`;
  `workspace_root()` eert de override (getest), gen-worker herstart direct.
- **Fase A (packages)**: `scripts/make_dmg.sh` → `dist/MyVideo-0.1.0-arm64.dmg`;
  `scripts/make_appimage.sh` (draait op de Linux-machine; linuxdeploy,
  bewust niet-hermetisch). `docs/INSTALL-LINUX.md` + `-EN` (Ubuntu/Debian/
  Arch, x86_64+aarch64). **Silicon-only besluit**: geen Intel-Mac-pad
  (torch ≥ 2.3 heeft geen macOS-x86-wheels). Linux-verify op echte machine
  is nog open.
- **Fase B (video-maker)**: 🎬 Video…-dialoog — audio + achtergrondafbeelding
  + geladen cues → mp4 (libx264/aac, `-shortest`), backing-stijlen **plate**
  (ondoorzichtig zwart plaatje per regel), **banner** (semi-transparante
  balk onderin) of **none**, 720p/1080p, fit cover/contain, audio-trim,
  voortgangsbalk + annuleren (kill-pad getest).
- **Belangrijkste vondst**: Homebrew-ffmpeg 8.x heeft géén libass/freetype
  meer (`ass`/`drawtext` bestaan niet) — ondertiteltekst wordt daarom in
  Rust gegerasterd (`media-tools::textstrip`, ab_glyph + png; al transitief
  in de boom via egui) en per cue met `overlay`+`enable` ingebrand.
  E2E-bewijs tegen exact deze kale build. ASS-plate-serializer blijft
  beschikbaar (`subtitle::serialize_ass_plate`).
- 87 tests groen, clippy `-D warnings` schoon, release + .app + DMG
  gebouwd. Nieuwe deps gemeld aan Patrick (ab_glyph, png, dirs).
  Zie `docs/sessies/2026-10-26-2.md`.

### Sessie 3 (2026-10-26, ochtend) — diarization live bewezen + merge + tekstbewerking.

- **Diarization volledig werkend en bewezen**: grote run (large-v3 + diarize
  + token) op de 111-min Jitsi-video leverde 5 echte sprekers; sidecar
  3 compat-fixes (hf_hub-rename ook in pyannote.audio.core.model, torch 2.6
  safe-globals allowlist, gate-acceptatie door Patrick). Open punt 2 afgerond.
- **Crash-fix (SIGABRT bij native dialoog)**: synchrone rfd-dialogen lieten
  winit re-entrant panicken; alle dialogen nu async sheets + transcript
  wordt direct na genereren als `<video>.srt` op schijf gezet (crash-proof;
  de verloren overnightrun was hiervan het slachtoffer).
- **Fase 1 fixes**: live ASR-percentages (15→50), balk hertekent zelf,
  prefix-preview in Settings, duur-advies bij Generate.
- **W2 sprekers samenvoegen**: dropdown per spreker ("merge into…"),
  merges persistent in projectbestand (transitief, cyclus-veilig), kleur
  van doelspreker wint. **Cue-tekst bewerken**: klik op regel → inline
  veld → raw write-back naar geladen bestand (≤5 s, geen offset gebakken).
  **Cue-editor is nu een zwevend venster** (paneel-quirk werkt eruit).
- 72 tests groen, clippy schoon. Zie `docs/sessies/2026-10-26.md`.

### Sessie 2 (2026-10-25, avond) — cue-editor diagnose + fix, fase 1, diarization-reparatie.

- **Diagnose** met nieuwe headless egui-testharness (`MyVideoApp::for_tests`
  in app.rs + UI-tests in ui.rs; echte app-code via `ctx.run_ui` met
  gesimuleerde klikken/toetsaanslagen): de 📝 Cues-knop werd **zonder geladen
  ondertitels helemaal niet gerenderd**; de E-toets bleek in alle geteste
  toestanden gewoon te werken (mét/zonder subs, na klikken, slider-focus,
  Settings-focus). E-symptoom bij Patrick: vermoedelijk vensterfocus
  (native dialoog / ander venster actief).
- **Fix** (op Patrick's verzoek): knop altijd zichtbaar, **grijs zonder
  subs** (`add_enabled`); lege cue-editor toont nu een hint (drop / Load
  subs… / Generate). Regressietests toegevoegd; **62 tests groen**, clippy
  `-D warnings` schoon, release herbouwd (draaiende app gebruikt nog de oude
  binary — herstart pakt de fix op).
- **Eerste echte transcribe-run live**: large-v3 + diarize + HF-token op
  111 min Jitsi-video (BaF); sidecar gezond (~4,8 kerngebruik), liep bij
  sessie-einde nog. Settings stonden na sessie 1 al goed ingesteld
  (nl, token, diarize aan).
- Patrick's `prefix_pattern` in settings was per ongeluk gewijzigd naar
  `{name}:  Rob , Patrick` — instructie gegeven om via de preset-knop in
  Settings te herstellen (extern geen settings.json aangeraakt; het patroon
  beïnvloedt de lopende transcriptie niet).
- **Fase 1 (zelfde avond)**: F1 sidecar zendt echte ASR-percentages
  (15→50) + F2 live voortgangsbalk + F4 prefix-preview in Settings + F5
  duur-advies bij Generate + F3 vensterfocus na dialogen. W4-bewijs:
  E2E small-run op fixture offline gelukt (27 NL-segmenten, progress loopt
  door). 63 tests groen. Fixpas 2 (W1/W2) wacht op resultaat grote run.
- Zie `docs/sessies/2026-10-25-2.md`.

### Sessie 1 (2026-10-25) — volledige missie M1–M5 uitgevoerd, app werkt.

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

1. **E2E-ASR-bewijs**: ✅ afgerond — echte run (large-v3 + diarize) op
   111 min Jitsi-video voltooid met 5 echte sprekers; fixture-bewijs met
   `small` + `HF_HUB_OFFLINE=1` ook binnen (W4, sessie 2).
2. **Diarization met token**: ✅ afgerond — pyannote draait live (5
   sprekers), merges/hernoemingen verifieert Patrick in de praktijk.
3. **Security-hook (Mimosa)**: schrijfrecht in dit project verloopt via
   Write/Edit; process-spawning uitsluitend met letterlijk programmanaam +
   `augmented_path()` (patroon vastgelegd in de
   myvideo-build-run-skill). Full-scan opnieuw draaien voor een
   "veilig"-oordeel (hook adviseert; zie `docs/TOOLING-SETUP.md`).
4. **Platform-besluit (sessie 4)**: Apple-Silicon-only — geen Intel-Mac-pad
   (ASR-stack heeft geen macOS-x86-wheels). `MYVIDEO_HWACCEL=1` is
   macOS-only (VideoToolbox); Linux decodeert op CPU met log-waarschuwing.
5. **Linux-verify (fase A)**: `scripts/make_appimage.sh` draaien op een
   echte Ubuntu/Debian/Arch-machine (build + smoke: venster, dialoogn,
   audio, AppImage-start); sidecar-setup live verifiëren (torch 2.6 op
   Linux). Bevestiging via Patrick.
6. **Video-maker visuele acceptatie (fase B)**: Patrick beoordeelt look &
   feel van plate/banner/none, 720p/1080p en trim in de praktijk.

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
