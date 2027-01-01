# STATUS — Timbre

**Stand**: 2027-01-01 — **v0.2.2** (tag `v0.2.2` op GitHub, met **GitHub Release**). Sinds 0.2.1: cue-timing
op woordniveau (`sidecar/speaker_sync.py`, de nieuwe standaard), `normalize_cues` op elk
vers gegenereerd transcript, één herkenningsmodel in beide sidecar-modi, cue-editor-tekst
16 px, `make_app_bundle.sh` leest de versie vóór het bouwen en valt terug op `Cargo.toml`
als soldr de versie niet kan leveren. 112 Rust-tests en 45
Python-tests groen, op macOS (arm64) én Linux (x86_64, evo-x2); `cargo fmt`, clippy
`-D warnings` en de repo-eigen Dylint schoon op beide. **Release `v0.2.2`** (1-1-2027, "Latest"):
`Timbre-0.2.2-arm64.dmg` (8.579.688 B) en `Timbre-0.2.2-x86_64.AppImage` (10.856.952 B), beide
vanaf `a397002`, gebouwd met soldr 0.9.70 en de gepinde nightly; checksums in de
release-notities. Op de 248 is de app uit de tag herbouwd en geïnstalleerd (1-1-2027);
soldr is daar nu 0.9.70 (was 0.9.53).

**Eerder**: 2026-12-26 (sessie 9, Mac) — app heet **Timbre** (v0.2.0 zichtbaar
in titel/Settings/Info.plist), repo + werkdir hernoemd naar Timbre. Nieuw:
hallucinatiefilter in de sidecar (decode-knops + classificatie + herstel +
echo-collapse; Dialogue-2.0-garble verdwenen), spreker-splitsing op
woordniveau (inkortingen houden hun eigen kleur, end-to-end geverifieerd),
per-cue spreker-dropdown + timestamps in de cue-editor. 103 Rust-tests en
24 Python-tests groen; clippy schoon. Linux/AppImage-stand ongewijzigd.

## Cue-hygiëne bij gegenereerde transcripten (2026-12-28)

Aanleiding: vergelijking van twee SRT's van hetzelfde gesprek (`master-kort-vanaf-0503.srt`)
liet zien wat er mis kan gaan bij een nabewerking buiten Timbre om: 51 getallen weg
("Dialogue 2.0" → "Dialogue", 2007/1862/1930/96 % verdwenen), 110 in stukken geknipte cues
en 625 overlappende cue-paren (tot 0,51 s) — onbruikbaar om in te branden.

- **`subtitle::timing`**: nieuw `Hygiene { merge_shorter_than: 0.8 s, merge_max_gap: 0.35 s,
  overlap_min_gap: 0.04 s }`, `merge_short_cues`, `resolve_overlaps`, `normalize_cues`
  (sorteren → micro-fragmenten van dezelfde spreker samenvoegen → overlappen inkorten tot
  minimaal 0,2 s schermtijd). 7 nieuwe unit-tests (31-12 aangevuld met de randgevallen
  geneste cue en overlap tussen twee sprekers).
- **`myvideo-app`**: `normalize_cues` draait op elk vers gegenereerd transcript vóór het
  opslaan (beide sporen: open media + wachtrij auto-export); gelogd als er iets is aangepast.
- **Regressietest in de SRT-serializer**: getallen (`Dialogue 2.0`, `2007`, `1862`, `96 %`,
  `10 000`) overleven parse → serialize → parse. Getallen zijn tekst, geen cue-index.
- **Sidecar**: één modelstandaard (`DEFAULT_MODEL`, env `MYVIDEO_MODEL`, default `large-v3`) voor
  zowel de whisperx- als de `asr_only`-terugvalweg; die tweede pakte hiervoor `small`.
- **Gate (31-12)**: 112 Rust-tests groen (subtitle 44, media-tools 27, app 26, e2e 4,
  player-core 5, transcribe-bridge 6) op macOS én Linux; clippy `-D warnings` en Dylint
  schoon; sidecar-unittests 45/45 (ook met de systeem-Python 3.14 op Linux, zonder venv).
  **Let op**: een oudere soldr weigert dit manifest — tot 1-1-2027 stond op de 248 0.9.53,
  en die kent `Cargo.toml` regel 66 `dylint_targets` niet ("expected `steps` or `extra`");
  daar is daar met `cargo` getest. Sinds de upgrade naar 0.9.70 draait de volledige
  soldr-poort op alle drie de machines (M5 Max, 248, evo-x2).

## Linux-poort 0.2.2 (2026-12-31, evo-x2)

Ubuntu 26.04, x86_64, soldr 0.9.70, dezelfde commits als de tag.

- **Gevonden en gefixt vóór de tag**: clippy op Linux scoort `pump_generation`
  (`crates/myvideo-app/src/app.rs`) op cognitieve complexiteit **30/25**; op macOS blijft
  dezelfde functie onder de 25. Aanleiding was het `normalize_cues`-blok van 0.2.2. De stap
  heeft nu een eigen functie `tidy_generated_cues` (met unit-test); gedrag ongewijzigd.
  Zonder Linux-test was dit met de tag meegegaan.
- **Groen**: `soldr lint --host-only --check` (fmt, clippy, Dylint voor het Linux-doel),
  `soldr cargo test --workspace` 112/112, `soldr build --release`,
  `scripts/make_appimage.sh` → `dist/Timbre-x86_64.AppImage` (10.856.952 B, glibc ≥ 2.43).
- **Rooktest**: 12 s gestart op de grafische sessie (wgpu/Vulkan op de RADV 8060S), geen
  fouten in de log, daarna gestopt. De ASR-sidecar is op Linux niet getest (geen venv en
  geen modellen op de evo-x2) — alleen de Python-unittests. Let op bij het checken: in dit
  AppImage is `AppRun` een symlink naar de app-binary, dus het app-proces heet `AppRun`.
- **Rood, al aanwezig in `main`**: `soldr test` (de eigen ci-test-flow) stopt bij
  `cargo-deny-bans`: soldr 0.9.70 wijst dubbele crate-versies in de boom af (bitflags,
  getrandom, hashbrown, objc2, …); op de Mac hetzelfde. Oplossing: `deny.toml` of dedupe.
- De release-AppImage is op 1-1-2027 vanaf de tag herbouwd (SHA256
  `4242cb0e93404cbe9ad796a0bded9aa2f772e8fd500360d3626ac346fe91ca22`) en als asset bij
  `v0.2.2` gezet; de lokale kopie in `~/Timbre/dist/` op de evo-x2 overschreef de 0.2.1-build
  (die blijft als asset bij `v0.2.1` op GitHub).

## Opnamekant: OBS-Studio-Rust (2026-01-01)

Op beide Macs (M5 Max, 248) staat de dagbèta **`OBS-Studio-Rust-Beta.app`** (`1.1.3-beta.20261231`,
commit `e3659d679`, notarized) **naast** stable 1.1.2; stable is niet vervangen en de bron-checkouts
blijven op `ede2ee0` (27 dec). Getest via obs-websocket met scherm + systeemgeluid + microfoon:
mkv, korte opname en hybrid_mov zijn foutloos, het systeemgeluid-pad is identiek aan 1.1.2
(20/20 s op −57,2 dB), Timbre-extractie OK. **Geen regressie gevonden**; oordeel: rijp om naast
stable te blijven staan, nog niet om stable te vervangen (pre-release, macOS-CI sinds #8395 alleen
nog nightly/release). Config is na de test teruggezet uit de back-up. Details: `docs/obs-rust-tracking.md`
§15 (+ `-EN.md`); feedback is geplaatst als comment op #8326
(https://github.com/obs-rust/obs-studio/issues/8326#issuecomment-8280341935, tekst in
`docs/obs-rust-beta-20261231-feedback-draft.md`).

Aandachtspunten uit de test: `SetRecordDirectory` schrijft blijvend naar het profiel (ook 1.1.2) —
na geautomatiseerde opnames het pad herstellen; op de 248 zit een start-burst van −17 dB in
`sck_audio_capture` (ook 1.1.2, oorzaak onbekend).

## Live-staat

| Onderdeel | Status |
|---|---|
| `soldr build --release` | ✅ (arm64 macOS + x86_64 Linux, zelfde code) |
| `soldr cargo test --workspace` | ✅ 112 tests (31-12, macOS én Linux; was 87 in sessie 4) |
| `soldr clippy --workspace --all-targets -- -D warnings` | ✅ schoon (macOS en Linux) |
| `soldr lint` (fmt + clippy + Dylint, per doel) | ✅ arm64 op de Mac, x86_64 op de evo-x2 (31-12) |
| `soldr test` (ci-test-flow) | ⚠️ rood op `cargo-deny-bans` (dubbele crate-versies, soldr 0.9.70; al in `main`) |
| App-launch | ✅ draait, logt naar platform-datadir (macOS: `~/Library/Application Support/MyVideo/logs/`, Linux: `~/.local/share/MyVideo/logs/`) |
| Echte ASR-run + diarization | ✅ sessie 3: large-v3, 5 echte sprekers |
| Dialogen + crash-fixes | ✅ sessie 3: async sheets, transcript direct als `<video>.srt` |
| Sprekers mergen + cue-tekst bewerken | ✅ sessie 3 |
| **Linux-port (fase A)** | ✅ code-side gereed: hwaccel per-OS, OS-hints bij ontbrekende ffmpeg, XDG-logpad in fouttekst, cross-platform setup.sh; X11+Wayland al gelinkt door eframe |
| **Sidecar instelbaar (fase A)** | ✅ Settings → Sidecar folder; worker herstart direct; `workspace_root()` eert de override (getest) |
| **macOS-packages (fase A)** | ✅ `dist/MyVideo.app` + `dist/MyVideo-0.1.0-arm64.dmg` (unsigned) |
| **Linux-packages (fase A)** | ✅ `dist/Timbre-x86_64.AppImage` gebouwd + gestart op evo-x2 (Ubuntu 26.04) met het échte Timbre-icoon; Debian/Arch-verify open |
| **Video-maker (fase B)** | ✅ 🎬 Video…-dialoog: audio + afbeelding + cues → mp4; backing-stijlen plate/banner/none; 720p/1080p; fit cover/contain; trim; progress + cancel |
| **Tekst-rasterizer (fase B)** | ✅ `media-tools::textstrip` (ab_glyph + png): cues → transparante PNG-strookjes; E2E bewezen tegen de kale brew-ffmpeg 8 (géén libass/drawtext nodig) |
| Fixture | ✅ `fixtures/fixture.mp4` + `fixture.srt` (tests skippen netjes zonder) |

## Belangrijkste beslissingen (nieuw in sessie 4)

- **Apple-Silicon-only**: geen Intel-Mac-pad; de ASR-stack (torch ≥ 2,3)
  heeft geen macOS-x86-wheels meer. Linux ondersteund op x86_64 + aarch64.
- **Inbranden via PNG-strips, niet via `ass`/`drawtext`**: Homebrew-ffmpeg
  8.x heeft libass én freetype niet meer; `scale`/`overlay`/`drawbox` wel.
  Tekst wordt in Rust gegerasterd (ab_glyph — al in de boom via egui) en
  per cue met `overlay` + `enable='between(t,…)'` ingebrand. Zwarte
  **plate** (per regel) bakt de rasterizer in de strook; de **banner**
  (onderin) is een ffmpeg-drawbox.
- **AppImage bewust niet-hermetisch**: alleen app + icoon + .desktop; de
  host levert ffmpeg/X11/Wayland/audio (gedocumenteerd in
  `docs/INSTALL-LINUX.md`).
- **Nieuwe dependencies** (regel 4: gemeld): `ab_glyph 0.2` (tekstrastering,
  zat al transitive via egui) en `png 0.17` (strookjes wegschrijven) in
  media-tools; `dirs 6` in transcribe-bridge (logpad-hint).
- **Codesigning bewust níét gepland (2026-10-26, besluit Patrick)**: app/DMG
  blijven ongetekend — geen Apple Developer-account, geen notarisering;
  **geen bigtech-koppeling gewenst**. Dit is de bedoelde eindstaat, geen
  tussenstap; Gatekeeper-workaround blijft in README/INSTALL-docs.
- **Repo-zichtbaarheid (gewijzigd 2026-12-26, opdracht Patrick)**:
  `amsterdamboomer/Timbre` is **publiek** (vóór 26-12 privé; oude URL
  `amsterdamboomer/MyVideo` verwijst automatisch door; secrets-scan van
  tree + historie was schoon vóór de wissel).

## Open punten

Zie AGENTS.md "Open punten" (3: Mimosa-heraudit; 4: Silicon-only vastgelegd;
nieuw: Debian/Arch-verify AppImage; visuele acceptatie video-maker door
Patrick). Van 0.2.2 (31-12 / 1-1):

- **`soldr test` groen**: `deny.toml` of het wegnemen van dubbele crate-versies.
- **`speaker_sync`**: korte tussenvoorbeelden (≤ 2 woorden of ≤ 0,8 s tussen twee stukken
  van dezelfde andere spreker) krijgen de kleur van die spreker — een echte kort "ja" van
  een tweede spreker verdwijnt daarmee in het blok van de eerste. Afweging, bewust; knoppen
  staan bovenin `sidecar/speaker_sync.py`.
- **`normalize_cues`**: volgorde overlap-vóór-merge voorkomt een flits-cue bij
  bijna-geneste invoer; blip-label in de legacy-split-pass (`MYVIDEO_SYNC=0`);
  `make_dmg.sh` heeft hetzelfde `soldr metadata`-patroon als de gefixte `make_app_bundle.sh`.
- **README/INSTALL-LINUX pinnen soldr 0.9.69**, terwijl op alle drie de machines 0.9.70
  draait. Conclusie van 30-12: de pin pas aanpassen als er een `deny.toml` is en soldr#5654
  gefixt is.

## Rollback

Per-mijlpaal git-commits (sessie 4: fase A- en fase B-commit); app-data en
sidecar-venv zelfstandig verwijderbaar (zie AGENTS.md). Voor bronrepo QDN:
alleen gelezen (AC-8 onaangetast).
