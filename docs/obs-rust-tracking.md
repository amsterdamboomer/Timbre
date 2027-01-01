# OBS-Studio-Rust — installatie, Zoom→Timbre-pijplijn en issue-tracking

Doel: een Zoom-meeting opnemen met de Rust-editie van OBS (Zach Vorhies /
obs-rust), de opname door Timbre halen voor sprekerherkenning + ondertitels,
en eventuele OBS-problemen gecontroleerd terugmelden (issue/PR) aan
`obs-rust/obs-studio` onder GitHub-account **amsterdamboomer**.

## 1. Herkomst en installatie (2026-11-04)

| Item | Waarde |
|---|---|
| Repo | `github.com/obs-rust/obs-studio` (GEEN `obsproject/obs-studio`) |
| Branch | `master` (shallow clone, `--depth 1`) |
| Lokale repo | `OBS-Stusio-RUST/` (subdir zoals door Patrick aangemaakt) |
| Release | `obs-studio-rust-v1.0.0` (2026-11-01) |
| Artefact | `OBS-Studio-Rust-1.0.0-macos-arm64.dmg` (218 MB) |
| SHA256 | `ce528d7066c0c43e665d16cde5d67e7a3ae9f233add4e4d631e43b32f51173f6` (matcht SHA256SUMS) |
| Signing | Developer ID Application: Zachary Vorhies (NCFFSNX26D), hardened runtime, **notarized** |
| Gatekeeper | `spctl`: accepted / `source=Notarized Developer ID` |
| `codesign --verify --deep --strict` | valid on disk + satisfies Designated Requirement |
| Geïnstalleerd | `/Applications/OBS-Studio-Rust.app` |
| Versie | `OBS-Studio-Rust 1.0.0 (based on OBS 33.0.0-beta6-2803-g7dcabc390)` |
| App-bundle-id | `io.github.obs_rust.OBSStudioRust` |
| Config/logs | `~/Library/Application Support/obs-studio-rust/` (**niet** `obs-studio/`) |

Build-from-source is bewust niet gedaan: de repo is een hybride Rust/C++-build
met een eigen toolchain (`soldr`, `uv run`, `./lint`, cmocka/Docker-Tier2).
De notarized release-DMG geeft exact dezelfde binary zonder uren toolchain-werk.
Wel is de shallow clone aanwezig voor brononderzoek en voor het maken van
gecontroleerde fixes/PR's.

## 2. Eerste start — macOS-permissies

Bij de eerste start logt OBS (zie logbestand in de map hierboven):

```
[macOS] Permission for audio device access denied.
[macOS] Permission for video device access denied.
[macOS] Permission for input monitoring denied.
[macOS] Permission for screen capture denied.
```

Te verlenen in Systeeminstellingen → Privacy en beveiliging:
- **Schermopname** (Screen & System Audio Recording) — verplicht voor het
  vastleggen van het Zoom-venster én voor **systeemgeluid** (de stemmen van de
  andere deelnemers).
- **Microfoon** — verplicht voor Patrick's eigen stem.
- **Invoerbewaking** (Input Monitoring) — alleen nodig voor sneltoetsen/global
  hotkeys; niet vereist om op te nemen.
- **Camera** — alleen nodig als we een camera-bron toevoegen.

Na toekennen OBS volledig herstarten (TCC wordt bij processtart gelezen).

## 3. Analyse: volle resolutie of verkleinen voor Timbre?

Bron: Timbre-codetree.

1. ASR-extractie — `crates/media-tools/src/lib.rs:28`:
   ```
   ffmpeg -i IN -vn -ar 16000 -ac 1 -f wav -c:a pcm_s16le
   ```
   Alleen **audio** gaat naar de ASR/diarization. Video-resolutie heeft dus
   **nul** invloed op transcriptie- of sprekerkwaliteit.

2. Weergave/decode — `crates/player-core/src/session.rs:38-48`:
   `-map 0:v:0`, filter `scale=out_color_matrix=bt709` (kleurmatrix, géén
   resolutie-downscale), uitvoer `rawvideo` RGBA op **volledige** resolutie.
   Bij 1080p ≈ 8 MB/frame, prima. Bij 4K ≈ 33 MB/frame door de pipe — dat kan
   op een M-serie nog steeds, maar is onnodig zwaar; hardware-decode is opt-in
   (`MYVIDEO_HWACCEL=1`, VideoToolbox, alleen macOS).

**Advies: opnemen op 1080p en origineel laten.** Zoom levert sowieso maximaal
1080p voor de spreker/galerij-weergave, dus 1080p is het natuurlijke plafond en
geen concessie. Niet verkleinen. Alleen als er ooit 1440p/4K wordt opgenomen:
voor weergave-comfort verkleinen naar 1080p/1440p met ffmpeg, maar dat is puur
UX, geen correctheid.

## 4. Analyse: eerst ondertitels genereren of niet?

**Nee — geen ondertitels vooraf genereren.** Timbre doet zelf:
- audio-extractie (16 kHz mono),
- ASR (WhisperX → faster-whisper fallback),
- diarization (pyannote) → sprekerlabels,
- eigen SRT/VTT/ASS-export.

Een vooraf gegenereerd subtitle-bestand wordt door Timbre niet ingelezen als
ASR-bron; het is dus verloren werk. Patrick's aanname (vol formaat, geen
ondertitel) is correct.

## 5. De echte valkuil: audiotrack-selectie (OBS multi-track)

- Timbre's extractie gebruikt `ffmpeg -i IN -vn ...` **zonder `-map`** → pakt
  de **eerste** audiostream (`0:a:0`). De videomaker gebruikt expliciet
  `-map 0:a:0` (`crates/media-tools/src/render.rs:176`).
- OBS kan tot 6 audiosporen opnemen. Zodra mic en systeemgeluid op
  **verschillende** sporen staan, hoort Timbre alleen spoor 1.

Voor een Zoom-opname wil je álle stemmen (remote deelnemers via systeemgeluid
+ Patrick via mic) in **één** spoor hebben, zodat diarization ze kan scheiden.

Aanbevolen opname-instellingen:
- **Uitvoer → Eenvoudig (Simple)** modus: OBS mixt alle audiobronnen naar één
  track. Dit is de veiligste keuze voor Timbre.
- Of Geavanceerd (Advanced) met **alleen track 1** aangevinkt: ook dan mixt OBS
  alles naar track 1.
- Wil je tóch multi-track opnemen (bijv. voor nabewerking): meng vóór Timbre
  met
  `ffmpeg -i in.mkv -filter_complex amix=inputs=N -c:v copy out.mp4`,
  of map expliciet het juiste spoor.

Container: `.mkv` is het veiligst tijdens opnemen (crash-bestendig); Timbre
probeert en decodeert mkv prima. Wil je zekerheid, remux na afloop naar mp4
met `-c copy` (geen kwaliteitsverlies, secondenwerk).

## 6. Aanbevolen Zoom→Timbre-werkstroom

1. OBS: scène met **Vensteropname** (Zoom-venster) of **Beeldschermopname**,
   plus **Audio-uitvoeropname** (desktop) en **Audio-invoeropname** (mic).
2. Uitvoer: Simple, 1080p, 30 fps, encoder Apple VT H.264 hardware, MKV.
3. Opnemen → stoppen → bestand in een map naar keuze.
4. Timbre: video erin slepen → Generate (taal nl/en, diarize aan) → sprekers
   hernoemen/samenvoegen → exporteren.

## 7. Issue-tracking voor obs-rust/obs-studio

Werkwijze (onder account **amsterdamboomer**, via `gh`):

1. **Reproduceren** op deze machine; noteer OBS-versie, macOS-versie en de
   exacte stappen. Log bewaren uit
   `~/Library/Application Support/obs-studio-rust/logs/`.
2. **Zoeken naar duplicaten** vóór melden:
   `gh issue list -R obs-rust/obs-studio --search "<trefwoord>" --state all`
3. **Issue** met template (bug report) — feiten, geen speculatie; logfragment
   en repro-stappen. Repo-conventie: issue claimen vóór werk, en de
   `obs-worker`-skill volgen bij het maken van een fix
   (`.claude/skills/obs-worker/SKILL.md` in de repo).
4. **Fix**: branch vanaf `origin/master`, RED-test eerst, dan GREEN, `./lint`
   groen, PR naar `master`. `docs/features.md` bijwerken bij user-visible
   wijziging. Nooit bestaande C-tests of publieke headers aanpassen.
5. Vastleggen in de logtabel hieronder; pas na expliciet "go" van Patrick
   daadwerkelijk een issue of PR openen op GitHub.

### Logtabel

| Datum | Symptoom | Repro | Status | Issue/PR |
|---|---|---|---|---|
| 2026-11-04 | Eerste start: TCC-permissies geweigerd (verwacht) | app starten | opgelost — alle vier permissies verleend, log zegt `granted` | — |
| 2026-11-04 | `deepseek-v4-flash:cloud` verwees naar retired remote model | `ollama show deepseek-v4-flash:cloud` | opgelost (niet OBS-gerelateerd) | — |
| 2026-11-04 | "Desktop Audio" (`coreaudio_output_capture`, default) levert **stilte** bij systeemgeluid | source toevoegen, toon afspelen, meten | **verklaard** — bond aan BlackHole 16ch (niets voedt die); oplossing = `sck_audio_capture` | kandidaat: UI-waarschuwing |
| 2026-11-04 | `screen_capture` (ScreenCaptureKit) levert **zwart beeld** (YAVG=16) op de AirPlay-display; `display_capture` werkt (YAVG≈68) | zie §9 | **open** | kandidaat upstream issue A |
| 2026-11-04 | `screen_capture` display-lijst bevat een lege eerste entry (`' '`, uuid `''`) die standaard gekozen wordt → stil zwart beeld | `GetInputPropertiesListPropertyItems … display_uuid` | **open** | kandidaat upstream issue A (zelfde melding) |

## 9. Testresultaten 2026-11-04 (bewijs)

Alle tests via obs-websocket v5 (poort 4455), opnemen met Simple output,
1080p60, AAC 48 kHz stereo, naar `/Users/patrickbomer/Movies/`.

| # | Opstelling | Video (YAVG) | Audio | Conclusie |
|---|---|---|---|---|
| 1 | alleen `Mic/Aux` | zwart (16) | max −2.6 dB | mic werkt |
| 2 | `coreaudio_output_capture` ("Desktop Audio") + toon | — | **0.0000 / −inf** | **faalt** |
| 3 | `screen_capture` + `capture_audio:true` | zwart (16) | 0.0000 / −inf | faalt |
| 4 | `sck_audio_capture` type 0 + toon | — | 0.0884 / **−21.1 dBFS** | **werkt** |
| 5 | `display_capture` | **68.8** | — | **werkt** |
| 6 | `screen_capture` met expliciete AirPlay-`display_uuid` | zwart (16) | — | faalt (SCK op AirPlay) |
| 7 | eindopstelling: `display_capture` + `sck_audio_capture`(type 0) + `Mic/Aux` | **68.4** | max −20.1 dB, 440 Hz-band −21.1 dB | **volledig werkend** |

Bewijsbestanden (laatste = eindopstelling):
```
~/Movies/2026-11-04 15-25-41.mov   mic-only
~/Movies/2026-11-04 15-26-10.mov   desktop-audio faalt
~/Movies/2026-11-04 15-26-37.mov   screen_capture faalt
~/Movies/2026-11-04 15-27-03.mov   sck_audio_capture werkt
~/Movies/2026-11-04 15-27-24.mov   display_capture werkt
~/Movies/2026-11-04 15-27-34.mov   screen_capture default -> zwart
~/Movies/2026-11-04 15-27-46.mov   screen_capture expliciet -> zwart
~/Movies/2026-11-04 15-28-36.mov   EINDOPSTELLING — goed
```

Analyse-commando's die als bewijs zijn gebruikt:
```
ffprobe -show_entries stream=index,codec_type,codec_name,width,height,sample_rate,channels -of csv=p=0 F.mov
ffmpeg -ss 2 -i F.mov -frames:v 1 -vf "signalstats,metadata=mode=print:key=lavfi.signalstats.YAVG" -f null -
ffmpeg -i F.mov -map 0:a:0 -af volumedetect -f null -
ffmpeg -i F.mov -map 0:a:0 -af "bandpass=f=440:width_type=h:w=30,volumedetect" -f null -
```

### Vastgestelde werkende opstelling (deze Mac, macOS 27.2, OBS-Rust 1.0.0)

| Rol | Source kind | Instellingen |
|---|---|---|
| Beeld | `display_capture` | leeg (pakt de actieve display) |
| Systeemgeluid (Zoom-deelnemers) | `sck_audio_capture` | `{"type": 0}` = Desktop |
| Microfoon (Patrick) | `coreaudio_input_capture` (globaal `Mic/Aux`) | `device_id: default` |

Resultaat: één audiospoor, AAC 48 kHz stereo → precies wat Timbre's
`-vn -ar 16000 -ac 1` verwacht.

### Omgevingsdetail dat de SCK-bug verklaart

De actieve display is **"Apple TV 4K (AirPlay): 1920x1080"** — het scherm wordt
gedeeld/gemirrord naar een Apple TV. ScreenCaptureKit levert daar zwarte frames;
het legacy AVFoundation-pad (`display_capture`) werkt wel. Dit is een concrete,
reproduceerbare upstream-melding (issue A hierboven).

### Audio-apparaten (stand 2026-11-04)

| Apparaat | Rol |
|---|---|
| MacBook Pro luidsprekers | default output |
| MacBook Pro microfoon | default input (en nu vastgepind voor `Mic/Aux`) |
| **BlackHole 2ch / 16ch** (Existential Audio) | geïnstalleerd, virtueel — wordt door niets gevoed |
| Microfoon iPhone | Continuity |
| AirPods | **op moment van testen niet verbonden** |

Belangrijke correctie op de eerste analyse: er *is* wel een loopback
(BlackHole). "Desktop Audio" (`coreaudio_output_capture`, `device_id: default`)
bond bij het laden aan **BlackHole 16ch** — en omdat daar niets naartoe speelt,
was het resultaat stilte. Het is dus geen "geen loopback"-probleem maar een
verkeerd gebonden default-apparaat. `sck_audio_capture` omzeilt dat volledig.

### AirPods-risico (HFP) en de mic-pin

Zodra AirPods als **default input** staan, pakt `Mic/Aux` met `device_id:
default` de AirPods-microfoon. Gevolg:
1. je eigen stem wordt opgenomen met de veel slechtere AirPods-mic;
2. macOS schakelt de AirPods naar **HFP/handsfree** (lage kwaliteit), en dat
   verlaagt óók de kwaliteit van de output — dus het systeemgeluid dat we
   opnemen (de Zoom-deelnemers) wordt dan blikkerig.

Daarom is `Mic/Aux` vastgepind op `BuiltInMicrophoneDevice`:
```
Mic/Aux: device_id = BuiltInMicrophoneDevice
```
AirPods blijven dan in A2DP (hoge kwaliteit) voor weergave; de MacBook-mic doet
de stem. Terugzetten naar de AirPods-mic kan met één klik in OBS, of via
`SetInputSettings` met `device_id: default`.

**Nog te verifiëren:** systeemgeluid opnemen terwijl AirPods daadwerkelijk
verbonden zijn als output. De SCK-desktopbron zou apparaat-onafhankelijk moeten
zijn (hij pakt de systeemmix), maar dat is pas bewezen als de AirPods aan staan.


### Kanttekeningen bij de huidige profielinstellingen

- `RecFormat2=hybrid_mov`: werkt, maar **mkv** is crash-bestendiger bij lange
  meetings (OBS kan mp4/mov slecht afsluiten bij een crash).
- 60 fps voor een Zoom-meeting verdubbelt onnodig de bestandsgrootte; 30 fps is
  ruim voldoende. (Niet aangepast — jouw keuze.)


## 10. Openstaand
- [x] macOS-permissies verlenen en OBS herstarten — alle vier `granted`.
- [x] Scène + audio-bronnen instellen; testopname gemaakt (zie §9).
- [x] Bevestigd: één audiospoor met mic + systeemgeluid (Timbre-klaar).
- [x] Opnameformaat → **mkv**, fps → **30** (profiel `Naamloos`; OBS herstart,
      log bevestigt `fps: 30/1`).
- [x] Timbre-handoff bewezen: het exacte `media-tools`-extractiecommando op de
      mkv levert 16 kHz mono PCM WAV met de testtoon erin (−22.5 dB @ 440 Hz).
- [x] Mic/Aux vastgepind op `BuiltInMicrophoneDevice` (AirPods/HFP-risico).
- [ ] Eerste echte Zoom-opname (met Zoom actief, scherm delen).
- [ ] Upstream issue A publiceren — **concept klaar** in
      `docs/obs-rust-issue-a-draft.md`, wacht op expliciet "go".

## 11. Tweede machine: mbp-m5-248 (100.64.0.3, `ssh 248`)

Ook daar staat OBS-Studio-Rust; de opname voor de Zoom-meeting gebeurt daar.
Uitgangssituatie was **niet** opnameklaar: geen systeemgeluid-bron, mic op
`default`, `RecTracks=2`, `hybrid_mov`.

Wat is aangepast (via obs-websocket op poort 4455, live, zonder herstart):

| Onderdeel | Voor | Na |
|---|---|---|
| Systeemgeluid | ontbrak | `sck_audio_capture` `{"type":0}`, in **alle drie** de scènes |
| `Desktop Audio` | `coreaudio_output_capture` → BlackHole 16ch, unmuted | **muted** — gemeten: −91 dB (BlackHole wordt niet gevoed) |
| `Mic/Aux` | `device_id: default` | `BuiltInMicrophoneDevice` |
| Profiel `Naamloos` | `RecTracks=2`, `hybrid_mov` | `RecTracks=1`, `mkv`, `FPSCommon=30` |
| Beeld | `display_capture` ("Scherm volledig (legacy)") | ongewijzigd — werkt |
| Uitvoermap | `~/Projecten/MyAnonMail/video/v6/opname` | **`~/Movies/Zoom`** (beide sleutels: `SimpleOutput.FilePath` én `AdvOut.RecFilePath`) |

Verificatie (opname in de **nieuwe** map, `~/Movies/Zoom/2026-11-04_16-29-04.mkv`, inmiddels verwijderd):
```
streams: 0,h264,video,1920,1080,30/1 | 1,aac,audio,48000,2
audio max -7.4 dB | 440 Hz-band -16.2 dB | video YAVG 104.6
```
Eén audiospoor, echt beeld, toon aanwezig → Timbre-klaar. `~/Movies/Zoom` is
leeg opgeleverd.

**Valkuil bij het pad:** Simple output leest `[SimpleOutput] FilePath`, Advanced
leest `[AdvOut] RecFilePath`. Alleen `RecFilePath` zetten schrijft netjes weg,
leest correct terug via `GetProfileParameter` en doet **niets** — opnames
blijven in de oude map landen, ook na een herstart van OBS. Beide sleutels
gezet, en pas een testopname bewees dat het pad echt gebruikt werd.

Scènes na de fix: `1 Scherm`, `2 Scherm + camera`, `3 Camera` — alle drie met
`Systeemgeluid`, zodat wisselen van scène het systeemgeluid niet meer weghaalt.

A/B-meting die de keuze onderbouwt: BlackHole-pad (Desktop Audio) −91 dB versus
SCK-pad (Systeemgeluid) −22.8 dB bij dezelfde toon. BlackHole 16ch bestaat wel
maar krijgt niets aangeleverd; de SCK-bron is apparaat-onafhankelijk.

## 12. 2026-12-27 — checkout gerebased op upstream + eerste lokale soldr-build

§1 zei "build-from-source bewust niet gedaan". Dat is nu één keer wel gedaan,
beperkt tot de Rust-workspace (niet de volledige OBS-app met Qt/CMake).

- **Rebase**: `git fetch origin && git rebase --autostash origin/master` bracht de
  checkout van `cc5014e` (4 nov) naar `dfb5450` (27 dec, 2201 commits,
  fast-forward; er waren geen lokale commits). Backup-branch
  `backup/master-pre-rebase-2026-12-27`. De clone blijft shallow. Upstream
  pinnt `nightly-2026-11-13` (`rust-toolchain.toml`) en gebruikt soldr 0.9.69.
- **`kernal-api`** (github.com/forge-ci/kernal-api) is **geen** onderdeel van
  obs-studio: het komt nergens in de boom, de `Cargo.lock` of de obs-rust-organisatie
  voor. Het is een crate die in soldr's eigen vendor-boom zit (`_vender/kernal-api`).
- **Bouwen via soldr** (repo-regel: alles via soldr, de `cargo`-opdracht nooit rechtstreek; vanaf de
  repo-root, niet vanuit `rust/`):
  ```bash
  export PATH="$HOME/.local/bin:$PATH"      # uv-tool-shim van soldr 0.9.69
  cd OBS-Stusio-RUST
  soldr toolchain ensure                     # zet de gepinde nightly + rustfmt/clippy
  SOLDR_LINKER=default soldr build        # zie linker-opmerking hieronder
  ```
  Resultaat op deze Mac: 56 van de 60 workspace-crates met artefacten; de 4
  zonder zijn platform-gebonden (D3D11, ASIO, VST3-native). De 42 glad-symbolen
  zitten in `target/debug/libobs_graphics_opengl.dylib`.
- **Linker-omzeiling `SOLDR_LINKER=default`**: zonder die optie kiest de upstream
  `[workspace.metadata.soldr] linker = "reld"`, wat op macOS een brug naar
  `ld64.lld` is. Die faalt hier in de link van `obs-graphics-opengl`: de glad-code
  (`deps/glad/src/glad.c`, via de `cc`-crate) levert common symbols en de linker
  haalt de archief-member niet binnen ("undefined symbol: glad_gl…"). Met de
  standaard Apple-linker linkt het wel. De repo kent deze opt-out zelf
  (`OBS_LINKER=default` → `SOLDR_LINKER=default`, docs/ci-tooling.md §reld).
  Niet gerapporteerd bij obs-rust/forge-ci (pas na "go").
- **Niet gedaan**: `./lint`, `./unittest` (Tier 2 vraagt Docker; niet geïnstalleerd),
  volledige OBS-app-build. Soldr's Forge-CI-koppeling staat uit: alles bouwt lokaal.

## 13. 2026-12-27 — "volg de GitHub-versie van Zach Vorhies" (Patrick): apps + checkouts + dagelijkse controle

- **Apps**: nieuwste stabiele release = `obs-studio-rust-v1.1.2` (25 dec; bèta 1.1.3 van 27 dec
  bewust overgeslagen). Deze Mac stond nog op 1.0.0 (4 nov) → **1.1.2 geïnstalleerd** uit
  `OBS-Studio-Rust-1.1.2-macos-arm64.dmg`: SHA256 gelijk aan `SHA256SUMS` (`c5e0de1b…590a`),
  `codesign --verify --deep --strict` OK, `spctl` accepted (Notarized Developer ID:
  Zachary Vorhies, NCFFSNX26D), bundle-versie 1.1.2, rooktest gestart/gestopt. De oude
  1.0.0-app en beide DMG's staan in `OBS-Stusio-RUST/.install/` (terugdraaien = app terug
  kopiëren). De **Mac 248 stond al op 1.1.2** (25 dec) — niets geïnstalleerd.
- **Checkouts (bron) volgen `origin/master`**: deze Mac `Timbre/OBS-Stusio-RUST` en op de 248
  `~/OBS-RUST` (volle kloon) én `~/Projecten/Timbre/OBS-Stusio-RUST` (shallow) — alle drie
  fast-forward naar `ede2ee0` (27 dec 21:09), geen lokale commits. De 248-kloon `~/OBS-RUST`
  heeft een afwijkende submodule-pointer `plugins/obs-browser` (ongewijzigd gelaten).
- **Alleen op aanwijzing van Patrick — geen automatische controle, geen hulpscripts**: de dagelijkse
  Hermes-cron die eerder vandaag was aangemaakt (`62cae209496b`, 09:20) is op zijn instructie ("ik geef
  aan wanneer je checked — niet hier en niet op de mac 248") verwijderd, en de daarbij gemaakte
  hulpscripts (check + installatie op deze Mac, bouw-/rooktestscripts op evo-x2) op "ook geen
  hulpscripts — jou interpretaties geven rommel" eveneens. Niets controleert of wijzigt automatisch op
  een van zijn machines. Checken/bijwerken alleen als hij het aangeeft, met gewone commando's:
  (1) per checkout `git fetch origin && git rebase --autostash origin/master` (deze Mac
  `Timbre/OBS-Stusio-RUST`; 248: `~/OBS-RUST` en `~/Projecten/Timbre/OBS-Stusio-RUST`), (2) nieuwste
  stabiele release via `gh release list -R obs-rust/obs-studio`, (3) bij een nieuwe release: DMG uit
  de release halen, SHA256 tegen `SHA256SUMS` controleren, `codesign --verify --deep --strict` +
  `spctl --assess`, oude app bewaren in `OBS-Stusio-RUST/.install/` en de nieuwe in `/Applications`
  zetten.




## 14. 2026-12-30 — PR #8185 op echte Mac getest (obs-rust/obs-studio, CoreAudio monitoring)

- **Aanleiding**: audit-brief #7999 noemt allerlei macOS-problemen; enige open PR die
  macOS-code raakt = **#8185** (`fix(audio-monitoring): snapshot monitoring device IDs and
  retry stale starts`, Fixes #8045, head `877a7f9dddd`, branch van Garuda2703). Auteur had
  alleen Windows-verificatie; "Native macOS/CoreAudio runtime" stond expliciet open.
- **Opzet**: losse worktree `Timbre/OBS-pr8185` (van `pr-8185`, shallow gefetcht t/m
  merge-base `7cd62f86055`), niet in de hoofd-clone `OBS-Stusio-RUST`. `SOLDR_LINKER=default`
  nodig voor de link van `obs-graphics-opengl` (zie §12).
- **Resultaat (macOS 27.3.1, arm64, soldr 0.9.69, nightly-2026-11-13)**:
  - `soldr cargo test --workspace --locked --no-fail-fast` → **15216 passed, 0 failed, 8 ignored** (exit 0)
  - `audio_monitoring::` met `--all-features` → **537 passed, 0 failed** (10871 gefilterd;
    verschil met 541 op Windows = 4 `#![cfg(windows)]` parity-bestanden)
  - `obs_core::audio_monitoring_device` → **17 passed, 0 failed**
  - `soldr cargo clippy -p obs-audio-monitoring --all-features --all-targets -- -D warnings` → clean
  - Daarin: de nieuwe CoreAudio fake-host tests (34) + C-oracle parity (2), met Apple clang
    op arm64 gecompileerd/gelinkt.
- **Niet mogelijk op deze Mac**: echte CoreAudio-runtime (volledige `macos-ci` hybrid
  libobs/OBS build vereist Xcode.app + cmocka + obs-deps; alleen Command Line Tools
  aanwezig; macos preset is Xcode-generator) en daarmee de Tier 2 cmocka-suite.
- **PR-commentaar GEPOST** (2026-12-30, na Patrick's "go", account `amsterdamboomer`):
  https://github.com/obs-rust/obs-studio/pull/8185#issuecomment-8218501397 — tekst in
  `docs/obs-rust-pr8185-comment-draft.md`.
- **Opgeruimd/behouden**: worktree `OBS-pr8185` (5,7 GB incl. `target/`) blijft staan voor
  eventueel vervolg (bijv. Xcode erop); opruimen = `git worktree remove
  OBS-pr8185 --force` vanuit `OBS-Stusio-RUST`.
- **Mac 248**: bewust niets op gedaan (Patrick: nog niet).

### 14a. 2026-12-30 — soldr 0.9.69 → 0.9.70 + hertest PR #8185

- **Upgrade**: `uv tool install "soldr==0.9.70"` (was via uv-tool geïnstalleerd, pin
  `==0.9.69`; wheel uit PyPI). Terugdraaien: `uv tool install "soldr==0.9.69"`. Oude
  broker (0.9.69) gestopt met `soldr broker stop`; daarna draait 0.9.70. Reden: alle
  obs-studio-workflows pinnen setup-soldr met soldr **0.9.70** (o.a. PR #7759), onze lokale
  build liep één versie achter.
- **Hertest #8185** (`OBS-pr8185`, `SOLDR_LINKER=default`):
  - run 1: 15214 passed, **1 failed**, 8 ignored → `obs-preflight` test
    `cli_returns_a_stdout_error_when_the_consumer_closes_early` (preflight.rs:530,
    `assert!(!output.status.success())`)
  - **flake**: los 5/5 groen, run 2 van de workspace **15216 passed, 0 failed, 8 ignored**
    (identiek aan soldr 0.9.69). Oorzaak patroon: test spawnt de CLI, dropt daarna pas
    stdout; onder parallelle load kan het kind al geschreven hebben vóór de drop → exit 0.
    Niet aan soldr 0.9.70 gerelateerd; niet gerapporteerd op GitHub.
  - `audio_monitoring::` --all-features → 537 passed; `obs_core::audio_monitoring_device`
    → 17 passed; clippy `obs-audio-monitoring` → clean.
- **Comment geplaatst** (2026-12-30): hertest met soldr 0.9.70 + flake-melding →
  https://github.com/obs-rust/obs-studio/pull/8185#issuecomment-8218882438
- **soldr/kernal-api PR's**: huidige open PR's (#5910, #5909, #784, #814) zijn CI/Linux —
  geen Mac-testwaarde. Mac-relevant om ooit te testen: kernal-api #796 (NormalizedPath
  macOS case-folding + dylint), kernal-api #786 (webview macOS), soldr #4291 (Darwin
  ASan-deadlock), #5306 (ld deployment target), #5158 (install_name_tool/otool).

## 15. 2027-01-01 — bèta `1.1.3-beta.20261231` getest op M5 Max + 248 (naast stable 1.1.2)

- **Aanleiding**: Patrick: "obs-rust heeft wijzigingen op github gepost — zowel op de 248 als hier moet
  obs-rust-studio er mee getest worden, zijn we akkoord met de wijzigingen en kunnen we feedback geven?"
  De werkruimte van de sessie stond op een andere projectmap; Patrick verleende schrijfrecht voor
  dit project (zie AGENTS.md) en koos: **1a** hier verder, **2a** bèta náást stable, **3a** bron-checkouts
  blijven op `ede2ee0`.
- **Wat er gepost was**: pre-release `obs-studio-rust-v1.1.3-beta.20261231` (31 dec 18:21 UTC, commit
  `e3659d6796`), de derde dagbèta (27/30/31 dec); stable bleef v1.1.2. **288 commits sinds v1.1.2**
  (144 fix, 39 feat/port); master inmiddels 33 commits verder (GPU-encode-poorten #7707, encoder-eigenaar
  #7706, update-thread-fix #8391 — niet in de bèta). PR #8185: geen reactie op onze comments van 30 dec
  (head `877a7f9dd`, `CHANGES_REQUESTED`). Release-notities zonder changelog; de bèta is niet
  gecertificeerd (de in-app updater biedt hem niet aan).
- **Relevant voor onze opnameketen** (Zoom → Timbre): #8131 (`coreaudio_stop()` stopt de unit nu echt bij
  apparaatwissel, `legacy_audioqueue` aangesloten, HAL-monitoring-kanalen), #8127 (CoreAudio
  RT-ring-tijdstempels per chunk), het opnamepad (ffmpeg-mux naar Rust #7969, "eind van opname behouden"
  #8008, MP4/MOV-boxes #7967/#8058, hybrid MP4 #8128/#8202, audio-timing #8176/#8191/#8194/#8297,
  resampler bij layout-reset #8205, canvas-kleuren #8291), OpenGL-poort + zes fixes, instellingenpagina's
  lui opgebouwd (#7797). **CI**: sinds #8395 (1 jan) draaien macOS/Windows-jobs alleen nog in de nightly
  en bij releases; de macOS-app-build brak twee keer op master (#8263: 28 dec 21:05 → 29 dec ~14:00;
  #8325: 29 dec → 30 dec 00:23), beide door een GCC/clang-verschil dat geen PR-check ziet (#8326 open).
- **Artefact**: `OBS-Studio-Rust-1.1.3-beta.20261231-macos-arm64.dmg`, 233.222.162 B, SHA256
  `280b5dabee5d4dbf1a1381ef8a8b7126b5aea3e69893e408084acfa9021c180e` (gelijk aan `SHA256SUMS`,
  gecontroleerd op beide Macs). Developer ID Zachary Vorhies (NCFFSNX26D), `codesign --verify --deep --strict` OK,
  Gatekeeper `accepted — Notarized Developer ID`, ticket gestapeld op de DMG; bundle 1.1.3 / 2026.12.31,
  zelfde bundle-id als stable (machtigingen en config worden gedeeld); logkop
  `OBS-Studio-Rust 1.1.3-beta.20261231 (based on OBS 33.0.0-beta6-5267-ge3659d679 (mac))`.
- **Opzet**: op beide Macs eerst een config-back-up (`~/Library/Application Support/obs-studio-rust.bak-20260101-pre-beta`,
  buiten de projectmap omdat `obs-websocket/config.json` het wachtwoord bevat), daarna de bèta als
  `/Applications/OBS-Studio-Rust-Beta.app` **naast** stable. Tests via obs-websocket v5 (poort 4455; client
  `obsws-python` tijdelijk via `uv run --with`, niets permanent geïnstalleerd; op de 248 door een SSH-tunnel
  zodat het wachtwoord die machine niet verliet). Meting: zachte 440 Hz-toon (−57 dBFS) via het
  systeemgeluid, `Mic/Aux` tijdens de meting gedempt zodat alleen `sck_audio_capture` overblijft;
  opnamemap tijdelijk via `SetRecordDirectory`. Stable 1.1.2 is op beide Macs als A/B-basislijn meegenomen.
  Na afloop: apps netjes afgesloten en config teruggezet uit de back-up (`diff -rq`: identiek).
- **Resultaten M5 Max (macOS 27.3.1, profiel `Naamloos`: Simple, mkv, 30 fps)**

  | Opname (bèta) | Wandklok | Bestand | Videoframes | Audio | Decode |
  |---|---|---|---|---|---|
  | mkv 30 s | 30,34 s | 30,133 s | 904 | 30,08 s (1412 packets) | foutloos |
  | mkv 3 s | 3,19 s | 3,133 s | 94 | 3,05 s | foutloos |
  | hybrid_mov 10 s | 10,16 s | 10,067 s (`ftyp wide mdat moov`) | 302 | 10,00 s | foutloos |
  | mkv 20 s, alleen systeemgeluid | 20,17 s | 20,100 s | 603 | 19,99 s (939 packets) | foutloos |

  - Systeemgeluid-pad: toon in **20/20 s op −57,2 dB** (unity gain). Stable 1.1.2, zelfde meting: 20,100 s,
    603/939, **20/20 s op −57,2 dB** — identiek.
  - Verder: echt beeld (YAVG 203/212/72), 30,0 fps, 0 overgeslagen frames (1962 gerenderd / 609 output),
    CPU ±6 %, 287 MB; Timbre-extractie (`-vn -ar 16000 -ac 1 -c:a pcm_s16le`) geeft een 30,08 s WAV met
    de toon erin. Gedecodeerde audio eindigt in elk bestand 50–110 ms (2–3 videoframes) vóór het laatste
    beeld; stable 1.1.2 geeft voor dezelfde 20 s-opname dezelfde offset (112 ms bij beide) — bestaand
    gedrag. (Een eerdere versie van deze regel zei "binnen ~20 ms", gebaseerd op pakketten × 1024 samples;
    dat onderschat de laatste AAC-pakketrest.)
  - Startup: alle vier macOS-machtigingen `granted` (overgenomen van stable), dezelfde zes `Failed`-regels
    als de 1.1.2-log van 27 dec (aja/decklink/nl-NL — geen regressie); afsluiten `Number of memory leaks: 0`.
  - Instellingen-dialoog opent en alle negen categorieën aanklikken crasht niet; of de lui opgebouwde
    pagina's (Audio/Uitvoer/Geavanceerd/Stream) correct renderen is **niet visueel** gecontroleerd.
- **Resultaten 248 (macOS 27.2.1)**: scènes "1 Scherm" (actief) / "2 Scherm + camera" / "3 Camera" /
  "4 Jitsi venster". Kopie van het VideoFlow-profiel `Jitsi` (Simple, hybrid_mov, `RecTracks=2`, testkopie
  `ZCodeBetaTest`): `.mov` 15,43 s, `ftyp mdat moov`, 463 frames, 721 packets, **één** audiospoor (Simple
  mengt alles naar spoor 1; `RecTracks` geldt alleen in Advanced), toon continu −63,5 dB (15/15 s). Profiel
  `Naamloos` (mkv, 1 spoor): 20,30 s, 609 frames, 951 packets, toon continu −59,2 dB (19/19 s). Stable
  1.1.2 daar: 12,50 s, 375 frames, toon −63,5 dB continu. Startup ook `granted`, 0 leaks. De stable op de
  248 codeert met **x264** (instelling van dat profiel), niet VideoToolbox.
- **Vondsten**
  1. **Geen regressie gevonden.** Opnamen, het systeemgeluid-pad, hybrid_mov en het afsluiten gedragen
     zich in de bèta hetzelfde als in 1.1.2, op beide Macs.
  2. **`SetRecordDirectory` schrijft blijvend naar het profiel** (`SimpleOutput.FilePath` én
     `AdvOut.RecFilePath`), in 1.1.2 én in de bèta; het protocol belooft ook niets anders ("Sets the
     current directory that the record output writes files to"). Regel voor ons: na elke geautomatiseerde
     opname het pad herstellen of de config terugzetten — anders neemt stable de volgende keer naar een
     tijdelijke map op.
  3. **Start-burst op de 248 (bestaand, ook in 1.1.2)**: in de eerste seconde van elke opname een brede piek
     van −17 dB bij 0,2–1,1 s in het systeemgeluid. Niet afkomstig van `Desktop Audio` (ook met die bron
     gedempt aanwezig), dus via `sck_audio_capture`; oorzaak onbekend; op de M5 Max afwezig. Kandidaat voor
     eigen onderzoek of een upstream-issue (eerst duplicaten zoeken).
  4. **Meterval**: de eerste toon stond op −41 dBFS en mat −22 dB in de band — dat was de microfoon die de
     luidsprekers oppikte (systeemvolume 100 %) terwijl Patrick het geluid dempte. Pas met `Mic/Aux` gedempt
     en een −57 dBFS-toon is het systeemgeluid-pad zuiver te meten.
  5. Stable 1.1.2 toont een **modale "critical alert"** bij een onbestaande opnamemap ("The configured
     Recording Path could not be opened…", knop OK); dat dialoog blokkeert ook afsluiten via AppleScript.
  6. Op de 248 staat "Desktop Audio" (`coreaudio_output_capture` → `BlackHole16ch_UID`) sinds 4 nov weer
     **ingedempt** (toen werd hij bewust gedempt omdat BlackHole niet gevoed wordt).
- **Oordeel**: akkoord met de richting van de wijzigingen; de bèta mag naast stable blijven staan om mee te
  oefenen, maar is nog geen vervanger voor stable (pre-release, grote ingrepen in het opnamepad in zes
  dagen, dunne macOS-dekking in CI).
- **Niet gedaan**: visuele controle van de instellingenpagina's, opnames langer dan 30 s, een echte
  Zoom-sessie, AirPods-apparaatwissel (#8131), bron-checkouts bijwerken (3a).
- **Feedback GEPLAATST** (2027-01-01 12:50 NL-tijd, na Patrick's "go", account `amsterdamboomer`):
  https://github.com/obs-rust/obs-studio/issues/8326#issuecomment-8280341935 — feitelijke
  verificatie van de bèta op twee Macs als comment op #8326 (macOS-CI-dekking); tekst in
  `docs/obs-rust-beta-20261231-feedback-draft.md` (+ `-EN.md`). Voor het plaatsen is één getal
  gecorrigeerd: gedecodeerde audio eindigt 50–110 ms vóór het laatste beeld (zie hierboven).
  De start-burst op de 248 is in de comment alleen aangeboden als mogelijke issue; **geen** issue
  geopend (wacht op Patrick).
- **Terugdraaien**: `/Applications/OBS-Studio-Rust-Beta.app` verwijderen (beide Macs). De config is al
  teruggezet; de back-upmap `obs-studio-rust.bak-20260101-pre-beta` blijft als rollback staan en de
  testlogo's staan in `obs-studio-rust.post-beta-test-20260101/logs/` (beide Macs, buiten het project).
