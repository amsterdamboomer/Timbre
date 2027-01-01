# AGENTS.md — Timbre

**Project**: Timbre (publieke naam; interne crates blijven `myvideo-*`) —
videospeler met spreker-gelabelde ondertitels voor macOS (Apple Silicon) en
Linux (Rust/egui + Python-ASR-sidecar), gebouwd volgens de missie in de
eerste sessie (2026-10-25). Engels is de taal van app-UI en
missiedocumenten; dit bestand en STATUS.md zijn harness/project-
documentatie (Nederlands).

## Laatste sessie

**Schrijfrecht buiten deze projectmap — verleend door Patrick in de ZCode-sessie van 2026-01-01** (de werkruimte
stond op een andere, privé-projectmap; Patricks keuze "1a, 2a, 3a"). Scope, niet meer dan dit:
- `/Applications/OBS-Studio-Rust-Beta.app` — de bèta `1.1.3-beta.20261231` als **nieuwe app naast** stable 1.1.2
  (die blijft staan); via SSH (`mbp-m5-248`) hetzelfde op de 248.
- Een config-back-up in `~/Library/Application Support/` naast de originele map (beide Macs) — bewust **buiten** de
  projectmap, omdat `plugin_config/obs-websocket/config.json` het websocket-wachtwoord bevat (regel 9).
- Tijdelijke testbestanden onder `/tmp/`. Geen andere paden: stable-app, `OBS-Stusio-RUST/.install/` en de
  bron-checkouts blijven onaangeroerd (3a).
- Terugdraaien: bèta-app verwijderen, back-upmap terugzetten over `obs-studio-rust/`.

**2027-01-01 (middag) — OBS-Studio-Rust-bèta `1.1.3-beta.20261231` getest op M5 Max + 248, naast stable 1.1.2 (ZCode; werkruimte stond op een andere projectmap, schrijfrecht zie hierboven).**
- Patrick: "obs-rust heeft wijzigingen op github gepost — zowel op de 248 als hier moet obs-rust-studio er mee
  getest worden, zijn we akkoord met de wijzigingen en kunnen we feedback geven?" Keuzes: 1a/2a/3a. Volledige
  metingen: `docs/obs-rust-tracking.md` §15 (+ nieuw: `-EN.md`, eerste Engelse variant van de tracking-doc).
- **Gepost sinds 27 dec**: pre-release `obs-studio-rust-v1.1.3-beta.20261231` (commit `e3659d6796`; derde
  dagbèta 27/30/31 dec), 288 commits sinds v1.1.2, geen changelog, niet gecertificeerd. Stable bleef 1.1.2.
  PR #8185: geen reactie op onze comments van 30 dec. Master 33 commits verder (o.a. #8395: macOS/Windows-jobs
  alleen nog nightly/release; #8326 open over de macOS-CI-kleur).
- **Bèta geverifieerd**: DMG SHA256 = `SHA256SUMS` (`280b5dad…c180e`), Developer ID NCFFSNX26D, notarized,
  ticket op de DMG gestapeld, zelfde bundle-id als stable (machtigingen en config gedeeld).
- **Gedaan op beide Macs**: config-back-up `~/Library/Application Support/obs-studio-rust.bak-20260101-pre-beta`
  (buiten de projectmap — bevat het websocket-wachtwoord), bèta als `/Applications/OBS-Studio-Rust-Beta.app`
  **naast** stable; tests via obs-websocket v5 (tijdelijke client via `uv run --with obsws-python`, niets
  permanent geïnstalleerd; op de 248 via SSH-tunnel zodat het wachtwoord daar bleef); daarna config
  teruggezet en `diff -rq`-identiek aan de back-up. Bron-checkouts onaangeroerd (3a).
- **Resultaat**: géén regressie. M5 Max (27.3.1): mkv 30 s / 3 s en hybrid_mov 10 s foutloos, gedecodeerde
  audio eindigt 50–110 ms vóór het laatste beeld (in 1.1.2 net zo), Timbre-extractie OK, 0 overgeslagen
  frames, 0 leaks; systeemgeluid-pad
  (`sck_audio_capture`) 20/20 s op −57,2 dB, identiek aan stable 1.1.2. 248 (27.2.1): kopie van het
  VideoFlow-profiel `Jitsi` (hybrid_mov, `RecTracks=2` → één audiospoor, want Simple) en `Naamloos` (mkv)
  goed, toon continu, zelfde beeld als stable daar. Instellingen-dialoog opent zonder crash; de lui
  opgebouwde pagina's zijn niet visueel gecontroleerd.
- **Vondsten** (bestaand in 1.1.2, geen bèta-regressie): (1) `SetRecordDirectory` schrijft blijvend
  `SimpleOutput.FilePath` + `AdvOut.RecFilePath` naar het profiel — na geautomatiseerde opnames altijd het
  pad herstellen; (2) op de 248 zit in de eerste seconde van elke opname een brede piek van −17 dB
  (0,2–1,1 s) in `sck_audio_capture`, niet via `Desktop Audio`, oorzaak onbekend, afwezig op de M5 Max —
  kandidaat voor eigen onderzoek of upstream-issue; (3) op de 248 staat `Desktop Audio` (BlackHole16ch) weer
  ingedempt; (4) stable 1.1.2 opent een modale "critical alert" bij een onbestaande opnamemap, die ook
  afsluiten blokkeert. Meterval geleerd: alleen met `Mic/Aux` gedempt en een −57 dBFS-toon is het
  systeemgeluid-pad zuiver te meten (de microfoon pikt de luidsprekers op).
- **Oordeel**: akkoord met de richting; de bèta mag naast stable blijven staan om mee te oefenen, stable nog
  niet vervangen (pre-release, grote ingrepen in het opnamepad in zes dagen, dunne macOS-CI).
- **Feedback GEPLAATST** (2027-01-01 12:50 NL-tijd, na Patrick's "go", account `amsterdamboomer`):
  https://github.com/obs-rust/obs-studio/issues/8326#issuecomment-8280341935 — feitelijke verificatie
  als comment op #8326 (macOS-CI-dekking); tekst in `docs/obs-rust-beta-20261231-feedback-draft.md`
  (+ `-EN.md`). Terugdraaien: comment op GitHub bewerken/verwijderen, alleen op opdracht. **Geen** issue
  over de start-burst geopend (alleen aangeboden; wacht op Patrick).
- **Stand nu**: bèta-app staat op beide Macs (548 MB); stable 1.1.2 onaangeroerd; back-upmap en testlogo's
  (`obs-studio-rust.post-beta-test-20260101/logs/`) blijven buiten het project staan; tijdelijke testbestanden
  onder `/tmp/obsrust-beta-20261231/` (M5 Max: DMG + opnamen; 248: opnamen) gaan vanzelf weg. Tijdens de test
  vroeg macOS eenmalig schermopname-recht voor ZCode (mijn screenshot-poging) — door Patrick te negeren of
  in te trekken; niets is ermee gedaan. Dezelfde dag werkte een andere ZCode-sessie in deze map
  (v0.2.2-release). **Gecommit op Patrick's "commit", niet gepusht** (push alleen op zijn vraag):
  eerst de achtergebleven notities van 30 dec (§14 van de tracking-doc, soldr-notitie, PR-commentconcept)
  in een eigen commit (`2466c0d`), daarna die van deze sessie. Vóór het committen zijn de naam van de
  privé-projectmap en een verwijzing naar een geheimhoudingsverplichting uit de nieuwe teksten
  gehaald, omdat de repo publiek is.

**2027-01-01 — release `v0.2.2` live + soldr 0.9.70 op de 248 (ZCode, M5 Max + evo-x2 + 248).**
- Patrick: "releases bouwen, soldr upgraden" (na mijn vraag of hij een GitHub Release wilde).
- **GitHub Release `v0.2.2`** ("Latest", tag → `a397002`):
  https://github.com/amsterdamboomer/Timbre/releases/tag/v0.2.2 — `Timbre-0.2.2-arm64.dmg`
  8.579.688 B, SHA256 `d17b1fe493233c8f1c2bc0a076f261e3690592e842a1a3ad51f474bf5e72079f`;
  `Timbre-0.2.2-x86_64.AppImage` 10.856.952 B, SHA256
  `4242cb0e93404cbe9ad796a0bded9aa2f772e8fd500360d3626ac346fe91ca22`. Beide met soldr 0.9.70 en
  `nightly-2026-11-13`, elk vanaf de tag op één machine: de dmg op de M5 Max (schone
  release-build 27 s, 112 tests, `make_app_bundle.sh` + `make_dmg.sh`; bundel in het dmg
  byte-identiek aan de gebouwde; rooktest 9 s), de AppImage op de evo-x2 (rooktest 12 s).
  Aanpak: concept-release → assets terug downloaden en checksums vergelijken → publiceren →
  anoniem bereikbaar gecontroleerd. Notities naar het voorbeeld van 0.2.1, met de mededeling
  dat het cue-timing-deel van 0.2.2 ook in de sidecar zit (checkout bijwerken).
  Rollback: `gh release delete v0.2.2 --repo amsterdamboomer/Timbre --yes` (zonder
  `--cleanup-tag`: de tag blijft).
- **soldr op de 248**: `uv tool install "soldr==0.9.70"` (was 0.9.53; rollback `==0.9.53`).
  Daarna daar de volledige poort via soldr: `soldr lint --host-only --check` groen
  (clippy 61 s, Dylint 138 s), `soldr cargo test` 112/112, release, bundel via de
  soldr-route. `~/.soldr` op de 248 is 4,1 GB (vooraf niet gemeten). De README-pin blijft
  0.9.69 (conclusie 30-12: pas aanpassen met een `deny.toml` en soldr#5654 gefixt).
- **Les uit de Linux-rooktest**: in het AppImage is `AppRun` een symlink naar de app-binary,
  dus het draaiende app-proces heet `AppRun`, niet `timbre`. Controleer op dat proces en
  gebruik `pgrep -x`/`kill <pid>` — `pkill -f` treft je eigen ssh-regel (31-12 gebeurd).
- **Werkmap M5 Max** `~/Projecten/Timbre`: fast-forward van `f1b5885` naar `v0.2.2`; alleen
  `AGENTS.md` botste met de drie ongecommitte notities van 30-12 (soldr 0.9.70-test, PR
  #8185) — opgelost door beide blokken te houden, inhoud ongewijzigd, nog steeds
  ongecommit; de stash `notities-30-12 (soldr 0.9.70-test + PR 8185) — vóór sync naar v0.2.2`
  blijft daar als vangnet.
- **Schrijfrecht (Patrick, 1-1-2027, in de sessie: "releases bouwen, soldr upgraden")**: de
  GitHub Release `v0.2.2` aanmaken (dmg + AppImage + notities) en publiceren; soldr op de
  248 upgraden via uv; de werkmap `~/Projecten/Timbre` op de M5 Max naar `v0.2.2` brengen.

**2026-12-31 — 0.2.2: review- en commitronde (ZCode, M5 Max + evo-x2) — `speaker_sync`
als standaard, `normalize_cues` afgerond, tag `v0.2.2`.**
- **Bron**: werkmap op de 248 (pi): 10 gewijzigde + 4 nieuwe bestanden, ongecommit.
  Het handoff-doc `docs/zcode-handoff-2026-12-31.md` en de review
  `docs/review-0.2.2.md` zijn agent-werkdocumenten en bewust **niet** in git gezet;
  ze staan lokaal op de 248.
- **Build gecontroleerd**: de op de 248 geïnstalleerde 0.2.2 is exact de werkmap
  (md5 van de binary gelijk, gebouwd ná de laatste bronwijziging), met de gepinde
  compiler (`nightly-2026-11-13`, rustc 1.102.0-nightly). De handmatig afgemaakte
  bundel was compleet.
- **Review in een losse kopie op de M5 Max** (GitHub-main + patch): poort groen —
  `cargo fmt`, clippy `-D warnings`, 112 Rust-tests, 45 Python-tests, release,
  bundel 0.2.2; `soldr lint --host-only --check` (arm64) groen.
- **Linux-poort op de evo-x2** (Ubuntu 26.04, dezelfde commits): `soldr lint --host-only
  --check` (x86_64) groen, 112/112 tests, release + AppImage 0.2.2 gebouwd
  (`~/Timbre/dist/Timbre-x86_64.AppImage`, 10.856.952 B, SHA256 `e3cff52c…0d2`) en 12 s
  gestart op de grafische sessie; Python-tests 45/45 met systeem-Python 3.14. De AppImage
  was op 31-12 **niet** gepubliceerd (de release van 1-1: zie hierboven); de ASR-sidecar
  is op Linux niet getest (geen venv/modellen).
  **Gevonden en gefixt vóór de tag**: clippy op Linux scoort `pump_generation` op
  complexiteit 30/25 (macOS ≤ 25, zelfde bron) door het `normalize_cues`-blok → eigen
  functie `tidy_generated_cues` + unit-test, gedrag ongewijzigd. `soldr test` blijft rood
  op `cargo-deny-bans` (dubbele crate-versies onder soldr 0.9.70, op beide machines, al in
  `main`). Details: STATUS.md "Linux-poort 0.2.2".
- **Vóór de tag meegenomen**: `cargo fmt` (3 bestanden); `make_app_bundle.sh` leest de
  versie vóór `dist/` en valt terug op `[workspace.package]` in `Cargo.toml` zodra
  `soldr metadata` niets levert — geen soldr op PATH, of een soldr die dit manifest
  afwijst (0.9.53 op de 248; pi moest de bundel daar drie keer met de hand afmaken).
  Eerder: halve bundel zonder Info.plist. Getest op de Mac (soldr-route, terugvalroute
  en het foutgeval zonder versie) en op de 248; de `[sync]`-metriek telt head/tail één
  keer per segment (was tot 12×
  te hoog); CHANGELOG aangevuld (`speaker_sync`, `DEFAULT_MODEL`) en gecorrigeerd
  (toolchain-pin, "(or a web player)"); PROTOCOL.md (model-default + cue-timing; losse
  regel `PROTOCOL test commit` uit 2026-10-25 weg); `normalize_cues`-docstring + 2 tests;
  README: toolchain-pin is `nightly-2026-11-13` (stond 1.100.1) en de echte reden dat
  `soldr test` niet de suite is; STATUS-EN.md bijgewerkt (regel 11; stond nog op 26-10).
  **Correctie op pi's STATUS-tekst**: de soldr op de 248 is 0.9.53 (niet 0.9.69); die
  wijst `Cargo.toml` regel 66 `dylint_targets` af, vandaar daar `cargo` in plaats van soldr.
- **Niet meegenomen, opvolgers**: volgorde in `normalize_cues` (overlap vóór merge
  voorkomt een flits-cue bij bijna-geneste invoer); blip-label in de legacy-split-pass
  (`MYVIDEO_SYNC=0`); `make_dmg.sh` heeft hetzelfde `soldr metadata`-patroon; `deny.toml`
  voor `soldr test`; `speaker_sync` vouwt korte tussenvoorbeelden (≤ 2 woorden of ≤ 0,8 s)
  in de omringende spreker — een echt kort "ja" van een tweede spreker verliest zo zijn
  kleur; README/INSTALL-LINUX pinnen soldr 0.9.69 terwijl 0.9.70 draait; `cargo` op de
  248 waarschuwt over vier `profile.dev.package`-specs die niets matchen (blake3,
  constant_time_eq, cpufeatures, sha2 — al in `main`).
- **Let op (M5 Max)**: in een gewone shell staat Homebrew-rust (1.97.1) vóór rustup en
  is te oud sinds `rust-version = 1.100` — gebruik `~/.cargo/bin/cargo` of zet
  `~/.cargo/bin` vooraan in PATH. Op de 248 speelt dit niet.
- **248 (1-1-2027)**: werkmap `~/Projecten/Timbre` op de tag, remote-URL naar
  `amsterdamboomer/Timbre`; pi's ongecommitte wijzigingen staan in de stash
  `pi-0.2.2-werkmap-voor-zcode-20261231` (vangstnet). Poort daar groen met `cargo`
  (fmt, clippy, 112 Rust-tests, 45 Python-tests in de sidecar-venv, release). De app is
  uit de tag herbouwd en geïnstalleerd in `~/Applications/Timbre.app` (binary md5
  `16c5d06d…`; pi's bundel blijft als `Timbre.app.bak-0.2.2-pi-20261231`); rooktest 9 s.
- **Schrijfrecht (Patrick, 31-12, in de sessie)**: de Timbre-repo (commit, tag, push)
  en de werkmap `~/Projecten/Timbre` op de 248 (bijwerken naar main, review-md plaatsen);
  en — "voor linux test mag je de evo-x2 weer gebruiken" — de checkout `~/Timbre` op de
  evo-x2: naar 0.2.2 brengen, lint/tests/release/AppImage/rooktest
  (12 s). Scope = die checkout en `dist/`; niets geïnstalleerd, geen hulpscripts achtergelaten.
- **Schrijfrecht (Patrick, 1-1-2027, in de sessie: "je hebt schrijfrecht op de 248")**,
  naar aanleiding van mijn melding dat herbouwen/installeren daar buiten het recht van
  31-12 viel: de app op de 248 — werkmap naar de tag (stash, remote-URL), review-md,
  bouwen en installeren van `~/Applications/Timbre.app` met de oude bundel als backup ernaast.
  Scope = Timbre op de 248; niets geïnstalleerd of geüpgraded (soldr bleef daar 0.9.53 —
  tot de upgrade later die dag, zie hierboven).

**2026-12-30 — soldr 0.9.70 getest tegen Timbre (Mac + evo-x2): `soldr cargo test` groen, `soldr test` rood door nieuwe warning-gate + open #5654.**
- **soldr 0.9.69 → 0.9.70** op Mac (`uv tool install "soldr==0.9.70"`, rollback `==0.9.69`) en op evo-x2 (`~/Timbre` bijgewerkt naar `f1b5885`).
- **`soldr cargo test --workspace`**: 103/103 groen op beide hosts.
- **`soldr test` op 0.9.70 faalt meteen in de policy-preflight** (`cargo-deny-bans`): de 26 bestaande `warning[duplicate]`-regels (dubbele crate-versies in Cargo.lock: bitflags, block2, calloop, syn, thiserror, windows-sys, …) worden door de nieuwe stderr-warning-gate `error[duplicate]` → exit 2, en clippy/dylint/nextest draaien niet. Op 0.9.69 waren het warnings → `bans ok` (exit 0) en eindigde de DAG alleen rood op `cargo-audit` (zbus-advies, bekend). **Fix voor Timbre bij overstap**: `deny.toml` met `[bans] multiple-versions = "allow"` (of skip-lijst) — nu nog niet toegevoegd.
- **evo-x2 met tijdelijke `deny.toml`** (weer verwijderd): clippy ✓, dylint-library/cook/workspace/test ✓, `cargo-audit` meldt 3 vulnerabilities + 1 denied warning maar blokkeert niet (policy #3785/#4134, lockfile ongewijzigd), en **`nextest-compile` faalt nog steeds** op `__libc_csu_init/fini` via conda `gcc-13.3.0-glibc-2.17` → **soldr issue #5654 is op 0.9.70 niet gefixt** (comment met bewijs geplaatst: https://github.com/forge-ci/soldr/issues/5654#issuecomment-8219027887).
- **Conclusie**: Timbre blijft op **soldr 0.9.69** (README/INSTALL pinnen die) tot (a) Timbre een `deny.toml` heeft voor de duplicate-warnings en (b) #5654 gefixt is.

**2026-12-28 — licentie: Apache-2.0.** `Cargo.toml` `license` MIT→`Apache-2.0`;
canonieke `LICENSE` (apache.org), nieuw `NOTICE` (© 2026 Patrick Bömer (Brainfusion),
attributie amsterdamboomer op GitHub / brainfusion.nl) en een `## License`-sectie
onderaan de README. Commit `ce53bb2` gepusht; GitHub detecteert nu Apache-2.0.
**Naamclausule** (Patrick akkoord): `TRADEMARK.md` in de root — Apache-2.0 §6 geeft geen
merkrechten, dus apart: attributie (amsterdamboomer/brainfusion.nl + link upstream),
afgeleiden houden de naam **Timbre** (geen rebranding; qualifier mag), en bij distributie
moeten wijzigingen gemarkeerd + als publieke fork onder dezelfde naam gepubliceerd worden
(privégebruik uitgezonderd). Verwezen vanuit README `## License` en `NOTICE`. Commit `1382180`.
**Commercieel** (Patrick, 28 dec): Apache-2.0 blijft ongewijzigd — een commercial-use-
beperking kan niet (Apache §2 geeft onherroepelijk royaltyvrij gebruik, ook commercieel).
Keuze: `COMMERCIAL.md` = **vrijwillig verzoek** (geen licentievoorwaarde) om bij commercieel
gebruik contact op te nemen/zaken te doen; README verwijst ernaar.

**2026-12-27 (sessie 11, Mac) — repo Dylint lint finished and green under `soldr test`; dependency-security bumps; manifest hygiene.**

- **The repo-shipped Dylint lint is complete**: `dylints/soldr_dylints` (lint `ban_debug_macros` — bans `dbg!`, `todo!`, `unimplemented!` in `crates/<crate>/src/**`, inline unit tests included; `#[path]`-included tests and `tests/` stay out of scope; UI fixtures + scope unit tests). Declared in `[workspace.metadata.dylint]` and added to `[workspace.metadata.soldr.lint] steps` (`fmt`, `clippy`, `dylint`) with `dylint_targets = ["all-targets"]` (soldr#4530 S2). The library path follows the soldr 0.9.69 ci-test convention `dylints/soldr_dylints` (soldr#5466). Crate layout matches the obs-rust convention exactly (`.cargo/config.toml` with `linker=dylint-link`, own `rust-toolchain.toml` = `nightly-2026-11-13` with rustc-dev/llvm-tools/rust-src, own Cargo.lock — all tracked; obs-rust `git ls-files` checked).
- **Verification**: the lint's own suite is 4/4 green (`cargo test` in the crate with nightly + dylint-link on PATH + `RUSTUP_TOOLCHAIN`); `soldr test` (ci-test DAG): fmt, clippy, **dylint-library / dylint-workspace / dylint-test stages all exit 0**, nextest 103/103, doctests, cargo-deny-bans, cargo-machete — all green. Only `cargo-audit` is still red (see below). No debug markers exist in `crates/` today, so the lint produces no false positives.
- **Root cause of the earlier dylint-stage failures** (the 21:5x attempts, incl. the Hermes-agent runs): soldr's zccache served **poisoned no-op/stub outputs** for the dylint library identities — "builds" of 126–217 ms with `crate_count=0` producing a 16 KB symbol-less stub dylib (or nothing at all, empty libraries dir), plus `.soldr-fallback-output-scrub-v1` markers everywhere; the driver probe then failed with "could not find `dylint_version`". **Fix**: `soldr cache shutdown` + `soldr clean` (wiped the 7.6 GB zccache) + remove `target/dylint/` and `dylints/soldr_dylints/target/` → clean rebuild produces a valid 708 KB dylib (dlopen OK, `dylint_version` = `0.1.0` = the expected ABI constant in both dylint_linting and dylint_driver). The crate and its Cargo.toml wiring were never the problem.
- **soldr ci-test bug (report upstream — Zach/soldr)**: the `cargo-machete` stage runs `soldr cargo machete --skip ./_vender/zccache`, but `_vender/zccache` does not exist in this repo (nor in obs-rust) → `Error: invalid --skip path` → exit 2 → the whole dependency-policy group (doctests/deny/audit) gets cancelled. **Local workaround**: an empty `_vender/zccache/` directory (empty dirs are invisible to git, nothing to commit) makes the skip valid; machete then reports clean. Also note: GitHub API rate-limiting from the home IP makes soldr fall back to cached tools (machete v0.10.1); `SOLDR_GITHUB_TOKEN` would raise the limit.
- **Manifest hygiene** (all cargo warnings gone): `rust-version.workspace = true` added to all five members (the workspace `rust-version = "1.100"` field is now used — RUST-035 MSRV floor actually declared per crate); `crossbeam-channel` moved under workspace management in player-core (was declared with its own version while the workspace entry sat unused); unused workspace dependency `myvideo-app` dropped; unused `tracing` dependency removed from `subtitle` and `media-tools` (cargo-machete clean).
- **Dependency security** (`cargo update`, lock-only): `serde_json` 1.0.154 → 1.0.157 (RUSTSEC-2026-0649/0650/0659), `url` 2.5.8 → 2.5.9 (RUSTSEC-2026-0592), `form_urlencoded` → 1.2.3. **Open — `zbus` 5.19.0** (RUSTSEC-2026-0724, medium 5.5, published 26 dec): fix needs zbus ≥ 6.9, but the chain `rfd 0.15 → ashpd 0.11 → zbus 5` and `egui-winit 0.37 → accesskit_unix 0.24 / atspi-* → zbus 5` has no compatible zbus 6 (verified: `cargo update -p zbus --precise 6.9.0` rejected; no newer parent within current ranges). Linux-only code path (D-Bus/accessibility; not compiled on macOS). `cargo-audit` is therefore the only red stage of `soldr test` until the eframe/rfd chain moves to zbus 6 — track as a dependency-upgrade task, do not ignore the advisory silently.
- **Repo hygiene**: three empty stray files removed (`plan.rs`, `execute.rs`, `dylint_library_marker.rs` — 0-byte artifacts of 21:50); `.gitignore`: `target/` at any depth (covers `dylints/*/target/`), `sidecar/*.bak*` (the 20-dec `transcribe.py.bak` stays on disk, now ignored), `.soldr-*` tool-state markers at any depth.
- **Rollback**: the dylint work is additive — `git revert` of the dylint commit removes `dylints/` + the Cargo.toml wiring; the hygiene/lock commits revert independently. If `soldr test` ever regresses to the stub behavior: `soldr cache shutdown && soldr clean` + remove `target/dylint` + `dylints/soldr_dylints/target`.

**2026-12-27 (sessie 11 vervolg, Mac + evo-x2) — fleet nightly per Zach's steering; Linux gate run; two fixes; evo blocked on a soldr sysroot link bug.**

- **Zach Vorhies steering (via Patrick, 27 dec)**: "There are two types of compilers in rust, the nightly and stable — you want to run the nightly always without exception." Applied: `rust-toolchain.toml` 1.100.1 → **nightly-2026-11-13** (the fleet nightly: obs-rust's pin = the dylint-driver toolchain; present in both machines' soldr rustup home) and `[workspace.metadata.soldr.toolchain] channel` likewise. rust-toolchain.toml takes precedence over the metadata for soldr's resolution (measured). The MSRV floor stays in `rust-version = "1.100"`. `soldr config set` cannot persist this (key rejection + TOML parse bug on its own `[section]` header) — the repo files are the mechanism.
- **run_one cognitive-complexity platform divergence**: Linux clippy (both stable 1.100.1 and nightly-2026-11-13, clippy 0.1.100 on both machines) scores `run_one` (crates/myvideo-app/src/gen.rs:214) as **31/25**; macOS scores ≤25 for identical source (no cfg in the function; verified with explicit -W and content-bust on both machines). Fix: `#[allow(clippy::cognitive_complexity)]` + explanatory comment — `#[expect]` would fire "unfulfilled" on macOS under `-D warnings`. Follow-up: split the event pump into helpers. Commit `4e6f65b`.
- **Linux pkg-config fix** (`.cargo/config.toml` `[env]`): soldr's ci-test stages build against their vendored GNU sysroot (gcc-13.3.0/glibc-2.17) and point PKG_CONFIG_LIBDIR at it; that sysroot ships no alsa .pc → the alsa-sys probe fails even though libasound2-dev is installed. `SOLDR_GNU_LINUX_SYSROOT=/` fixes direct `soldr cargo` runs but is not honored by the stage env builder (measured: the stage still builds the conda LIBDIR with the variable present in broker+daemon environ). The durable repo fix: cargo `[env]` forces the system pkg-config dirs for build scripts (harmless on macOS).
- **evo-x2 gate (nightly)**: rustfmt ✓ lint-ci ✓ **clippy ✓ (after the fix)** dylint-library/cook/workspace/test ✓ (UI tests 4/4) — blocked at **nextest-compile**: linking the player-core lib test fails: the conda `Scrt1.o` (glibc-2.17 era) references `__libc_csu_init/fini`, but the linked libc is Ubuntu 26.04's (2.4x, pulled in via alsa.pc's `-L/usr/lib/x86_64-linux-gnu`) → undefined references. The vendored sysroot cannot link Timbre's test binaries once system libraries are mixed in; alsa is not in the syslib catalogue. **This is a soldr/fleet issue — report upstream to Zach with this evidence.**
- **Mac gate (nightly)**: all stages green except `cargo-audit` (1 vulnerability: zbus 5.19.0, RUSTSEC-2026-0724 — blocked upstream by rfd 0.15/ashpd 0.11 + egui-winit 0.37/accesskit_unix 0.24 pinning zbus 5; Linux-only path). nextest 103/103, four dylint stages, doctests, deny-bans, machete ✓.
- **soldr quirks — reported upstream 27 dec (Patrick's go, split into focused issues)**: [#5654](https://github.com/forge-ci/soldr/issues/5654) Linux sysroot: no alsa .pc + conda-crt/system-libc link mismatch (`__libc_csu_*`), `SOLDR_GNU_LINUX_SYSROOT` ignored by stage env; [#5655](https://github.com/forge-ci/soldr/issues/5655) `cargo-machete --skip ./_vender/zccache` invalid path cancels the dependency group; [#5656](https://github.com/forge-ci/soldr/issues/5656) zccache serves failed build scripts / no-op stub library builds under env-independent identities; [#5657](https://github.com/forge-ci/soldr/issues/5657) `soldr config set` broken + metadata toolchain-channel precedence. Drafts + evidence: `~/.pi/agent/logs/MyVideo/soldr-issues/`. Operational tips that stayed: the verdict cache can mask stale results — verify with `SOLDR_VERDICTS=off`; GitHub API rate-limiting from the home IP makes soldr fall back to cached tool versions (`SOLDR_GITHUB_TOKEN` would help).
- Commits pushed: `4e6f65b` (nightly + Linux fixes). Repo in sync (Mac == origin).

**2026-12-27 (sessie 10, Mac) — macOS-release v0.2.1 via soldr; obs-rust-checkout gerebased + via soldr gebouwd.**

- **Release live**: `v0.2.1` (https://github.com/amsterdamboomer/Timbre/releases/tag/v0.2.1, "Latest"), asset `Timbre-0.2.1-arm64.dmg` 8.827.500 bytes, SHA256 `0fc709e8…2f7b`, target = `f55de1d`. Patrick's correctie: niet 0.2.0 maar **0.2.1 met de wijzigingsbeschrijving in de repo** → nieuw `CHANGELOG.md` (0.2.1 / 0.2.0 / 0.1.0) + README-link naar changelog en releases; versie `Cargo.toml` 0.2.0→0.2.1 (`Cargo.lock` automatisch mee). **Commit `f55de1d` door pi gepusht naar `main`** (fast-forward `f4a910f..f55de1d`; uitzondering op "alleen ZCode commit/pusht", op Patrick's expliciete opdracht). De tussentijdse `v0.2.0-macos-arm64`-release is op zijn correctie verwijderd (release + remote tag; lokaal staan `dist/Timbre-0.2.0-arm64.dmg` en de oude `Timbre.app`-kopie nog). Release-notities (Engels): wijziging 0.2.1 + de meegenomen 0.2.0-features, install (rechtsklik Open of `xattr -cr`), eisen (Apple Silicon, ffmpeg op PATH, **sidecar niet in de DMG** → Settings → Sidecar folder, nog geen Linux-0.2.1-build). Rollback: `gh release delete v0.2.1 --repo amsterdamboomer/Timbre --cleanup-tag --yes`; bron: `git revert f55de1d`.
- **Gebouwd met soldr, niet met Homebrew-cargo** (Patricks opdracht): `uv tool install soldr==0.9.69` (de versie die obs-rust-CI pint; shim `~/.local/bin/soldr`), `cargo clean --release` vooraf, `soldr cargo build --release` (0.2.0-boom cold: 258 units in 34 s; na de versie-bump 6 units opnieuw in 12,6 s), `soldr cargo test --workspace` = 103/103 groen (twee keer gedraaid), daarna `make_app_bundle.sh` + `make_dmg.sh` (bundle-binary byte-identiek aan de soldr-binary; plist 0.2.1; "Timbre v0.2.1" 2× in de binary). Rooktest (start → proces draait → quit via AppleScript) is gedaan op de binary vóór de versie-bump; die code wijkt alleen af in de versiestring. **Toolchain-feit**: Timbre heeft geen `rust-toolchain.toml`, dus soldr nam rustup-`stable` = **rustc 1.95.0** (niet de Homebrew-1.97.1 van alle eerdere builds); linker `/usr/bin/cc` (Apple-standaard; reld werd hier niet ingezet). Forge-CI-koppeling staat uit (`soldr sign status`): alles lokaal.
- **soldr i.p.v. cargo doorgevoerd in de repo** (Patrick: "github heeft nog steeds de cargo entries in readme"): README (prerequisites met `uv tool install 'soldr==0.9.69'`, build/kwaliteitspoorten/fixture via `soldr cargo …`, stale `MyVideo`-namen → `Timbre`), `docs/INSTALL-LINUX.md` + `-EN.md`, `docs/DEMO.md`, `scripts/doctor.sh` (soldr nu vereist + install-hints per pakketbeheerder), `make_app_bundle.sh`/`make_dmg.sh` (`soldr cargo metadata`, schone JSON op stdout), `make_appimage.sh` (`soldr cargo build --release`; **ongtest op Linux**, evo-x2 heeft soldr nog niet), ZCode-skill `~/.zcode/skills/myvideo-build-run` (commando's + pad). `docs/ADR-001` bewust ongewijzigd (historisch besluit). Geverifieerd: `bash -n`, `doctor.sh` mét en zonder soldr op PATH, versieregel via soldr. **Tweede opmerking Patrick ("waarom vind ik nog steeds cargo entries", met Zach's instructie "use this tool to compile rust instead of cargo")**: alle commando's staan nu in de vorm zonder het woord `cargo` — `soldr build`, `soldr run`, `soldr clippy`, `soldr fmt`, `soldr metadata` (README, STATUS(-EN), CHANGELOG, DEMO, INSTALL-LINUX(-EN), obs-rust-tracking, de vier scripts, ZCode-skill); cargo/rustc-controles uit `doctor.sh`. **Uitzondering tests**: `soldr test` is in soldr 0.9.69 de eigen ci-test-flow en weigert ("rust-toolchain.toml has no pinned [toolchain].channel") → de suite blijft `soldr cargo test --workspace` (103/103), met een uitleg in de README; een toolchain-pin om `soldr test` mogelijk te maken is Patrick's/ZCode's besluit. **`kernal-api`: niet toegepast** — geen rebase-doel en geen bestaand gebruik in Timbre; wacht op Patrick's doel (zie einde sessie). **Forge-CI-beleid toegepast (Patrick: "ask it to apply more policy — i don't see toolchain pinning or anything else", naar aanleiding van Zach)** — gelezen in `forge-ci/ci.yml` (`docs/policy-rust.md` RUST-018/019/034/035/041/042 + `docs/forge-ci-readiness.md` checklist items 1–4): nieuw `rust-toolchain.toml` (pin **1.100.1**, = soldr 0.9.69's eigen pin; `rust-version` 1.85→1.100), in `Cargo.toml` `[workspace.metadata.soldr]` (targets `aarch64-apple-darwin` + `x86_64-unknown-linux-gnu`, `[…toolchain] channel = "floating"`, `[…lint] steps = ["fmt","clippy"]`), `[workspace.lints.clippy]` (complexiteitsgrenzen warn, async-guards deny; `[lints] workspace = true` in alle 5 crates), canoniek `[profile.dev]`-blok (RUST-041), nieuw `.cargo/config.toml` met `--cfg tokio_unstable` (RUST-042). 9 bestaande functies boven de plafonds kregen `#[expect(clippy::too_many_lines|cognitive_complexity, reason = …)]` (geen gedragswijziging; `gen.rs` had al een `#[allow(clippy::too_many_arguments)]`, onaangeroerd). **Geverifieerd**: `soldr toolchain ensure` installeert 1.100.1 (soldr-eigen rustup-home; ook actief voor gewone rustup in de map), `soldr fmt`, `soldr clippy -D warnings` (1 manifestwaarschuwing `subtitle`: ongebruikte dependency `tracing`, voorgekomen), release-build, `soldr cargo test` 103/103 — alles op rustc 1.100.1. **Grenzen van soldr 0.9.69 hier**: `soldr test` (ci-test) weigert nog steeds — nu omdat er geen Dylint-bibliotheek is gedeclareerd (`workspace.metadata.dylint.libraries`) → tests blijven `soldr cargo test`; `soldr lint rust --check` faalt op de Mac voor het Linux-doel ("catalogue GNU/Linux toolchain cannot run on this host") → volledige lint hoort op een Linux-host, op de Mac `soldr clippy`. CI-werkflow (`forge-ci/setup-soldr`, `ci.yml`, Dell-routing: checklist items 5–9) **niet toegevoegd** — wacht op Patrick's go. De release-assets van v0.2.1 zijn vóór deze beleidswijziging gebouwd (1.95.0/1.99.1); een volgende build gebruikt 1.100.1 (evo-x2 haalt die toolchain bij de eerstvolgende build).
- **Package-vraag "mac / linux / windows" (Patrick, 27 dec) — gemeten, niets gebouwd behalve de bestaande Mac-DMG**: macOS arm64 = `v0.2.1` (aanwezig); plist `LSMinimumSystemVersion` 12.0, alleen getest op macOS 27.3.1; Intel-Mac = projectbesluit "nee" (ASR heeft geen x86_64-macOS-wheels), de player zelf zou wél compileren. **Linux**: evo-x2 draait **Ubuntu 26.04.1** (x86_64, glibc 2.43; de hub-notitie "24.04.5" is achterhaald), checkout `~/MyVideo` staat daar (22-11), `uv` en `soldr` ontbreken, cargo/rustc staan in `~/.cargo/bin` (niet op de niet-interactieve PATH). Een AppImage gebouwd op 26.04 is niet aantoonbaar bruikbaar op Ubuntu 22.04/24.04 of Debian 12 (glibc); de README-claim "Ubuntu 22.04+/Debian 12+/Arch ✅" is daarmee niet geverifieerd. **Windows**: `cargo check --target x86_64-pc-windows-msvc` (rustup-stable 1.95.0 met de toolchain vooraan in PATH) compileert alle afhankelijkheden en stopt op één unix-regel, `crates/media-tools/src/locate.rs:62` (`permissions().mode()`); later crates niet gecheckt; linken en testen vergt een Windows-SDK of -machine. Niet gewijzigd (projectbesluit "niet ondersteund"). Bijwerkingen van de meting: Windows-std in `~/.rustup` (109 MB), `target/x86_64-pc-windows-msvc` (209 MB) en soldr's eigen rustup-home `~/.soldr/rustup` (1,3 GB; ontstond door een probe met `RUSTUP_TOOLCHAIN`); `~/.soldr` totaal 6,8 GB. **Linux-fase (Patrick's "go") uitgevoerd**: verse kloon `~/Timbre` op evo-x2 (HEAD `9c6e078`; oude `~/MyVideo` onaangeroerd), `uv 0.14.0` + `soldr 0.9.69` geïnstalleerd (`~/.local/bin`, nieuw op evo-x2), `soldr cargo build --release` = 388 units in 26,5 s met rustup-stable **rustc 1.99.1**, tests 103/103, AppImage `Timbre-x86_64.AppImage` (10.938.872 B, SHA256 `d263c447…4189`); rooktest op de grafische sessie (Xwayland `:0`/`wayland-0`, wgpu Vulkan op de RADV 8060S, 14 s levend, netjes gestopt; schermafbeelding via x11grab is leeg onder Wayland). De binary vereist `GLIBC_2.43` (+ `libasound.so.2`) → draait alleen op Ubuntu 26.04, niet op 24.04/22.04/Debian 12. Asset `Timbre-0.2.1-x86_64.AppImage` aan `v0.2.1` toegevoegd (GitHub-digest = lokaal), release-notities/CHANGELOG/README vermelden de glibc-eis. Bouw- en rooktestscripts op evo-x2 zijn op Patrick's instructie ("ook geen hulpscripts") weer verwijderd; het recept staat in `docs/HANDOVER-EVO-X2.md` §3 en `scripts/make_appimage.sh`. **Mac 248**: `~/Applications/Timbre.app` 0.1.0 → 0.2.1 (oude bundle bewaard als `Timbre.app.bak-0.1.0-20261227`; binary SHA256 `23916002…378d` = de lokale soldr-build; de draaiende instantie was 1d10h idle zonder transcriptie → netjes afgesloten, vervangen, herstart). **OBS-Studio-Rust "moet de GitHub-versie van Zach Vorhies volgen" (Patrick)**: zie `docs/obs-rust-tracking.md` §13 — apps op beide Macs op 1.1.2 (deze Mac was 1.0.0; geverifieerd geïnstalleerd), drie checkouts fast-forward naar `ede2ee0`; **geen automatische controle en geen hulpscripts** (Patrick: "ik geef aan wanneer je checked — niet hier en niet op de mac 248"; "ook geen hulpscripts — jou interpretaties geven rommel") — de eerder die avond aangemaakte dagelijkse cron `62cae209496b` is verwijderd en de hulpscripts (check/installatie hier, bouw-/rooktestscripts op evo-x2) ook; alleen op zijn aanwijzing, met gewone git-/gh-commando's.
- **`OBS-Stusio-RUST/`** (gitlink in deze repo, zonder `.gitmodules`): **entry uit de repo verwijderd op Patrick's opdracht ("houd buiten de repo", 27 dec)** — `git rm --cached OBS-Stusio-RUST` + `/OBS-Stusio-RUST/` in `.gitignore`; de checkout zelf blijft ongewijzigd op schijf. Een verse kloon kreeg eerst een lege map met een verwijzing naar commit `cc5014e` (toegevoegd in ZCode-commit `c3537b8` van 24 nov). Checkout gerebased `cc5014e` (4 nov) → upstream `origin/master` `dfb5450` (27 dec, 2201 commits, fast-forward; backup-branch `backup/master-pre-rebase-2026-12-27`). Upstream pinnt `nightly-2026-11-13` + soldr 0.9.69. `kernal-api` (forge-ci) is **geen** onderdeel van obs-studio of Timbre — het zit in soldr's eigen vendor-boom (`_vender/kernal-api`). `soldr cargo build` faalt op deze Mac in de link van `obs-graphics-opengl`: de glad-symbolen in de `cc`-archief zijn common symbols en de door de workspace gekozen reld→`ld64.lld`-brug haalt de archief-member niet binnen; met de repo-eigen opt-out **`SOLDR_LINKER=default soldr cargo build`** bouwt de volledige Rust-workspace (56/60 crates; 4 platform-gebonden; 28,8 s). Geen volledige OBS-app gebouwd (Qt/CMake), `./lint`/`./unittest` niet gedraaid. De obs-rust-checkout zelf (HEAD `dfb5450`) staat sinds de verwijdering buiten de repo (genegeerd); de oude stand blijft via de backup-branch.
- **Nieuw op de Mac**: `~/.soldr` (±3,7 GB: reld, cmake/ninja, zccache-cache), `~/.rustup/toolchains/nightly-2026-11-13-*` (439 MB). Logs: `~/.hermes/cache/scratch/timbre-soldr-*.log`, `obs-rust-soldr-build-*.log`. Procedure voor obs-rust: `docs/obs-rust-tracking.md` §12.

**2026-12-26 (sessie 9, Mac) — hallucinatiefilter, spreker-splitsing,
handmatige spreker-correctie, v0.2.0; repo + map hernoemd naar Timbre.**

- **Hallucinatiefilter** (sidecar): decode-knops (`condition_on_previous_
  text=False` + expliciete drempels), per-segment classificatie (repetitie-
  lus, vreemd script, decode-fallback, no-speech, blacklist), geïsoleerde
  her-decode van verdachte segmenten, echo-duplicaat-collapse; `[filter]`-
  stderr-log. 20 unittests met de echte Dialogue-2.0-garble als fixtures.
  Volledige hertest op 2:14:55 Dialogue 2.0: vreemde-tekens-cues 2→0,
  dubbele cues 6→1. Commit `cd080af`.
- **Spreker-splitsing**: `split_by_speaker_words` — cues worden op
  woordniveau gesplitst bij een sprekerwissel (whisperx labelt per woord);
  herstelt end-to-end de verdwenen inkorting ("you forgot Patrick",
  Dialogue 2.0) op de volledige opname: SPEAKER_01 krijgt weer een eigen
  cue. Oorzaak was dat `condition_on_previous_text=False` langere cues
  maakt (gem. 4,2→5,3 s) die inkortingen opslokten. Commit `13219a5`.
- **App**: per-cue spreker-dropdown (handmatige correctie bij overlap,
  `set_cue_speaker`, SRT write-back) + klikbare timestamps in de cue-lijst.
- **Versie 0.2.0** zichtbaar in titel/Settings/Info.plist/dmg-script
  (`f6369e7`).
- **Repo hernoemd**: `github.com/amsterdamboomer/MyVideo` →
  **`github.com/amsterdamboomer/Timbre`** (GitHub-redirect actief van de
  oude URL); beschrijving + homepage verwijzen naar
  https://brainfusion.nl/myvideo. Werkdir = `~/Projecten/Timbre` (map
  hernoemd; release-binary herbouwd zodat het compile-time sidecar-pad
  klopt). Remote-URL bijgewerkt.
- Tests: 103 Rust + 24 Python groen; clippy `-D warnings` schoon.

**2026-11-24 (sessie 8, Mac) — push-recept uitgevoerd: evo-lijn op GitHub; Mac-hertest groen; release-asset live; ZCode-media-commit opgeruimd.**

Sessielog:
`~/.pi/agent/logs/MyVideo/2026-11-24-mac-push-recept-afgerond.md`.
Kort:

- **Push afgerond (na het §4-recept van de handover)**: bundel van evo-x2
  gefetcht, reset naar `60251ae`, merge-commit **`62b95c0`** (tree =
  evo-main, beide historieën behouden) → fast-forward push
  `93f4be4..62b95c0` → `origin/main`. Timbre-game/
  clip-bot/docs zat al in die tree. max blob 663 KB, pack 0,6 MB.
- **Mac-hertest openstaand punt afgerond: 102 tests groen op
  arm64/ffmpeg-8.1.2** (incl. realtime render/burn-tests die
  de `-filter_complex_script`-probe raken), clippy `-D warnings` schoon
  (rustc 1.97.1). Fixes bewezen op beide platformen.
- **Release v0.1.0-linux-x86_64 live**
  (https://github.com/amsterdamboomer/MyVideo/releases/tag/
  v0.1.0-linux-x86_64, asset `Timbre-x86_64.AppImage`, 11,1 MB, rsync
  van evo-x2; gh-account amsterdamboomer heeft repo-scope).
- **ZCode-incident**: parallelle zcode-cli-sessie committe direct ná de
  push `f0db09c` ("Klaar — push is binnen.") met **32 bestanden / 3,4 GB
  clips-media** (1,65 GB blob) — local-only, GitHub zou weigeren.
  Patrick's beslissing: opgeruimd door pi (`git reset --hard 62b95c0` +
  `.gitignore` += `clips/`/`.DS_Store` → commit/push `a2b8937`). Afspraak
  "alleen ZCode commit/pusht" is dus in de praktijk een dubbel-
  agent-risico geworden.
- **Open**: Debian/Arch-verify AppImage; evo-token mag vervallen
  (niets aan gedaan); `backup-fat-main` alleen op evo-x2.
- **Landing bijgewerkt (23:59)**: pagina 872 `/myvideo/` + blogpost 883
  staan nu op **"public Linux testing has started — first Linux
  release build (AppImage, x86_64) ready for testers / verified on
  Ubuntu 26.04"** (i.p.v. "planned next"); geen publieke download-link
  (privé-repo), early access via `/contact/?dienst=MyVideo`. Backups:
  `/root/bfwp-db-pre-linux-testing-{872,883}-20261124.sql` op pbfs2.

### Sessie 7 (eerder, evo-x2)

**2026-11-24 (sessie 7, evo-x2) — Timbre Linux-versie gebouwd + smoke-getest; FFmpeg-9-/clippy-fixes; échte icoon in de AppImage.**

Volledige notitie: `docs/sessies/2026-11-24.md`; pick-up:
`docs/HANDOVER-EVO-X2.md` (v2). Kort:

- **Doel Patrick**: de repo alhier (rsync-kopie 22-11) de Mac-only-status
  uitdrukken: tooling aanvullen, **AppImage bouwen** en de handover vandaag.
- **LLM**: `cyber-tiel-coder` gecp't naar de korte tag + in
  `~/.pi/agent/models.json` geregistreerd; geverifieerd via de OpenAI-API.
- **Codefixes** (102 tests groen, clippy `-D warnings` schoon op Linux):
  clippy-1.99-lints (waveform chunks, gen.rs late init), **FFmpeg 9** dropde
  `-filter_complex_script` (→ runtime-probe `filter_complex_script_option()`,
  valt op de Mac terug op legacy) en `-vsync` (→ `-fps_mode passthrough`),
  en de `text_edits_write_back`-regressie: geladen `[Name]:`-huisstijl
  overleeft nu cue-edits (`SubtitleDocument.loaded_bracketed` + 2 tests).
- **AppImage**: `dist/Timbre-x86_64.AppImage` (11 MB) met het **échte
  Timbre-icoon** (`branding/renders/timbre-icon.svg.png`, zelfde look als de
  brainfusion-pagina); smoke-test gestart op de grafische sessie, wgpu-Vulkan
  op de Radeon 8060S, netjes gestopt.
- **Open**: push (Mac), Mac-hertest van de fixes, Debian/Arch-verify,
  untracked-pakket (`timbre-game/`, `clip-bot/…`) nog zonder akkoord.

**2026-10-26 (sessie 5) — merknaam Timbre + logo (etcho-stijl); Patrick koos Timbre, herlaben uitgevoerd.**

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
- **Status = UITGEVOERD (commit `162dc2d`).** Patrick koos **Timbre + nu
  herlaben**. Gebruiker-zichtbare laag herlaben: venstertitel → "Timbre",
  `.app` → `Timbre.app` (CFBundleName/Exec/Id `nl.brainfusion.timbre`/
  DisplayName), AppImage + dmg-namen → `Timbre`, export-ASS-kopie →
  "Generated by Timbre", default render-filename → `timbre`. `Timbre.app`
  herbouwd + geverifieerd. **Intern** `myvideo`-namen (binary/thread/data/
  `.myvideo.json`/`/opt/myvideo`) blijven — geen orphan (parallel aan
  MyChat achter Pentecost). Tests + clippy groen. **Open (op verzoek):**
  `.icns`-icoon in de `.app` + brainfusion-landing `/timbre` = **beide gedaan**.
- **Icoon (commit `eb23247`)**: `scripts/make_icon.sh` zet `timbre-icon.svg` →
  `Timbre.iconset` (10 maten + @2x) → `Timbre.icns`, en `make_app_bundle.sh`
  injecteert `CFBundleIconFile` + `Contents/Resources/Timbre.icns` (graceful
  als qlmanage afwezig). Gegenereerde icon-binaries + `sessie/` zijn gitignored
  (git = code, geen data; herlaatbaar via het script).
- **Landing `/timbre` (commit `692c160`)**: eigen hero (3 spreker-gestileerde
  ondertitels + waveform + "now-speaking"-dot) + copy (Waarom / Hoe werkt /
  Lokaal-privacy / Status / Platformen), pentecost-stijl, `branding/timbre-
  landing.html`. **Publiceerd op brainfusion.nl** (WP via `wp post create`,
  pbfs2) — **pagina-ID 872, slug `timbre`, live HTTP 200**, in de site-thema
  getoond (verifieerd met headless-Chrome-screenshot `branding/renders/timbre-
  live-2026-10-26.png`). Rolback: `wp post delete 872 --force` + WP-DB-backup
  `/root/bfwp-db-pre-timbre-20261026-220626.sql` op pbfs2. **Status op de
  pagina = eerlijk "in ontwikkeling"**, CTA "Vroege toegang →" naar
  `/contact/?dienst=Timbre` (pag. 125). ~~Nog niet in de nav-menu (bewust;
  menu-item is een aparte act — op verzoek).~~ **Inmiddels achterhaald door
  sessie 6: pagina = `/myvideo` + menu-item + homepage-tegel.**
- **GIT-HANDOFF VOOR ZCODE (dezelfde sessie)**: de MyVideo-repo is **vertakt
  / unrelated-history** — `origin/main` draait op aparte "snapshot"-commits
  (coding-side = ZCode), `local main` heeft de coding-historie + **5 branding-
  commits** (pi: 162dc2d→4ea0a83). `git merge origin/main` faalt (unrelated,
  geen gemeenschappelijke root) → **niets geforced, git aan ZCode overgelaten**
  (Patrick: coding + git-afstemming = ZCode; pi deed alleen branding).
  Volledige handoff: `docs/zcode-git-handoff-2026-10-26.md`. **Website-ronde
  2 (KLAAR, zie hieronder): /timbre → /myvideo, menu-item, homepage-tegel.**

### Sessie 6 (2026-10-26, laat) — website-ronde 2: /myvideo in menu + homepage-tegel

Patrick's opdracht: **MyVideo in de navigatie + pagina op `/myvideo.html`
(→ `/myvideo/`) + homepage-tegel in brainfusion-stijl; in ontwikkeling,
komt snel; géén publieke GitHub-link op de site; GitHub-repo blijft
bijgewerkt (ZCode's taak).**

- **Pagina 872**: slug **`myvideo`** (ook `/myvideo.html` → 301 → `/myvideo/`),
  **paginatitel/H1 = "Timbre — ondertitels waarin je ziet wie praat"**
  (Patrick's correctie: *alleen de pagina- en tegelNAAM is MyVideo, de
  branding is Timbre*; net als Pentecost = H1 merk + tagline).
- **Pagina in PENTECOST-STIJL** (`branding/timbre-landing-pentecost.html`):
  `.qort-inner`-wrapper, **hero-PNG** (`wp media import` → media-ID **877**,
  `uploads/2026/10/timbre-hero-etch.png`, 2400×920, HTTP 200), intro-paragraaf,
  CTA-knop, en dezelfde h2-opmaak als pag. 573 — secties *Waarom Timbre? ·
  Hoe het werkt · Alles op je eigen machine · Eerlijk over de grenzen ·
  Status* ("in ontwikkeling en komt snel"), CTA `/contact/?dienst=timbre`.
  **Geen zichtbare "MyVideo"-tekst meer op de pagina**; geen GitHub-link.
- **Menu (Menu1)**: item **MyVideo** → `/myvideo/` als **kind van
  `Diensten`** (item 432) — dus **in de dropdown**, niet los; volgorde
  MyChat → **MyVideo** → Kinderboeken (Cloud onderaan). Menu-label staat
  expliciet op `_menu_item_title` = **MyVideo** (anders erft hij de
  paginatitel en werd het "Timbre — …").
- **Homepage-tegel** in `wp-content/themes/brainfusion-modern/template-home.php`
  (na de MyChat-tegel, vóór Kinderboeken): 🎬 **MyVideo** — "Ondertitels waarin
  je **ziet wie praat** — elke spreker een eigen naam en kleur. Lokaal op je
  Mac, je video verlaat je machine niet." `php -l` schoon.
- **Live geverifieerd**: `/` 200 + tegel **MyVideo** (plek 8) + MyVideo **in
  de Diensten-dropdown**; `/myvideo/` 200, H1 = Timbre, hero-PNG 200,
  Pentecost-secties aanwezig, geen zichtbare MyVideo-tekst, geen PHP-fouten.
- **Naamgeving (Patrick's regel)**: **alleen de pagina- en tegelnaam is
  MyVideo**; al het zichtbare merk/branding op de pagina is **Timbre**.
  `branding/myvideo-landing.html` (MyVideo-variant) bestaat nog als bestand
  maar is **niet** live.
- **WP-CLI-valkuilen (vastgelegd)**: `wp post update --post_content=@file`
  neemt het bestand **niet** (schrijft letterlijk `@/tmp/...` als content) →
  gebruik de **positionele file-arg** `wp post update 872 /tmp/f.html`.
  `--post_slug` bestaat niet (het is `--post_name`). `wp menu item add`/
  `create` bestaan niet → **`wp menu item add-post`**; `wp menu item update`
  neemt **alleen `<db-id>`** (geen menunaam); dropdown-kind maken =
  `--parent-id=<ouder-id>` (Diensten = **432**). `wp eval` is op deze box
  onbetrouwbaar (PHP-parse-fouten) → menu-werk via `add-post`/`update`.
- **Backups/rollback**: DB `/root/bfwp-db-pre-myvideo-20261026-230218.sql`
  (vóór pagina-edit) + `/root/bfwp-db-pre-myvideo-menu2-20261026-233134.sql`
  (vóór menu) op pbfs2; theme-backup `template-home.php.bak-pre-myvideo-tile-
  20261026-234559`. Rollback tegel = die `.bak` terugzetten; menu = item
  verwijderen; pagina = `wp post update 872 --post_name=timbre` of uit de DB.
- **`/myvideo.html` werkt** via nieuwe mu-plugin `bf-url-redirects.php`
  (kleine expliciete map): `/myvideo.html` → **301** → `/myvideo/`; ook
  `/myvideo`, `/timbre` en `/timbre.html` → `/myvideo/`. Rollback = bestand
  weggooien. `php -l` schoon.
- **Eindcheck live**: `/` 200, `/myvideo.html` 301→200, `/myvideo/` 200,
  `/mychat/` 200, 3 myvideo-links op de homepage, pagina heeft `MYVIDEO`
  en **0** github-verwijzingen.
- **Open**: publieke Linux-build + publieke Mac-download (ongetekende `.app`
  in `dist/`); pagina-status blijft eerlijk **"in ontwikkeling"**; `/myvideo`
  staat in het menu — een "komt snel"-badge is niet toegevoegd (kan later).
  2 (in uitvoering): /timbre in de menu als "MyVideo", URL → /myvideo,
  homepage-tegel "MyVideo", géén github-link op de pagina.**
- **GIT-RESOLUTIE (ZCode, op Patrick's "jij bent de baas over git")**: de
  snapshot-lijn is met een `ours`-merge (`--allow-unrelated-histories`,
  `8f2dc8a`) in `main` gegrafd — inhoud = coding-main, snapshots blijven
  bereikbaar in de historie; daarna **fast-forward gepusht** naar
  `github.com/amsterdamboomer/MyVideo` (`main = 8f2dc8a`). Geforce of
  herschreven is er niets; lokale branch `github-snapshot` verwijderd
  (redundant). **Let op**: de snapshot-commits slepen ~250 MB
  `target/debug`-binaries mee in de historie (GitHub-warnings ≥ 50 MB) —
  optionele cleanup via `git filter-repo` later, alleen op verzoek.
  Afspraak voortaan: **alleen ZCode commit/pusht** in deze repo.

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

### Sessie 7 (2026-10-27) — blogpost Timbre live + Telegram aan

- **Blogpost 883 "Timbre — je ziet wie praat" is LIVE**: Patrick herschreef de
  door pi gemaakte draft zelf (titel, sectie-volgorde, "Over de namen" naar
  onderen) en gaf daarna expliciet go. Gepubliceerd als `post_status=publish`,
  slug `timbre-ondertitels-waar-je-ziet-wie-praat`, categorie **AI**,
  uitgelichte afbeelding = Timbre-hero (media 877). HTTP 200, staat op
  `/blog/`. De verouderde "CONCEPT — NIET publiceren"-comment bovenaan de
  content is verwijderd; titel gelijkgetrokken naar een echte em-dash (het
  `<title>`-veld toonde `--`, de site zelf `—`).
- **Telegram-feed weer aangezet** op Patrick's verzoek:
  `~/.cache/telegram-export/site-config.json` → `channel_dry_run:false`
  (backup `.bak-pre-live-20261027-*`). Eerst dry-run (exact 1 item), toen
  echt → **@Brainfusion msg 77**. Let op: draai `site_monitor.py` met
  `~/.cache/telegram-export/.venv/bin/python3` (systeem-python mist `telethon`).
- Draftbron bewaard: `branding/blogpost-timbre.html` (pi-versie; de live versie
  is Patrick's bewerking).
- Backups: `/root/bfwp-db-pre-timbre-post-20261027-131527.sql` (pbfs2).
- **Telegram-feed daarna weer UIT** (Patrick, zelfde sessie):
  `channel_dry_run:true` terug (backup `site-config.json.bak-pre-dryrun-*`).
  Nieuwe posts gaan dus pas na expliciet "go" de deur uit.
- **Homepage-hero fix**: het venster "De Laatste Blog Post" stond hard op
  16:9 met `object-fit:cover`, waardoor de brede hero (1200×460) werd
  afgeknipt. Nu bepaalt `template-home.php` de `aspect-ratio` uit
  `wp_get_attachment_metadata()` van de uitgelichte afbeelding + `object-fit:
  contain` (fallback 16/9 zonder thumbnail). Gemeten: venster 800×307 vs
  afbeelding 2,609 vs 2,608 → **volledig zichtbaar**, ook op mobiel (350×134).
  Backup: `template-home.php.bak-pre-hero-ratio-20261027-*`; rollback = terugzetten.
- **Blogpost-poster in de vaste standaard** (Patrick: "hero lijkt niet op onze
  standaard met 4 pills"): nieuwe generator
  `Websites/BFWP/blogpost-timbre-je-ziet-wie-praat-poster.py` — 1200×630,
  `BRAINFUSION · TIMBRE · LOCAL AI`-eyebrow, tweeregelige titel, subtitle,
  scheidingslijn, **4 pills** (SPEAKER COLOURS / ON-DEVICE ASR / SRT · VTT ·
  ASS / NO UPLOAD) en als decor het ondertitelpaneel met Okabe-Ito-
  sprekerskleuren. Tekstbreedtes numeriek gecontroleerd (past naast het
  decor). Geüpload als **media 889**, uitgelichte afbeelding van post 883.
  Venster toont nu 1200/630 → homepage 800×420 en mobiel 350×184, **volledig
  zichtbaar**. (De oude etch-hero, media 877, blijft de hero van `/myvideo/`.)
  **Daarna (Patrick): het sprekerpaneel (PAT/RIK/NAN) vervangen door het
  Timbre-logo** — de poster plakt nu `timbre-emblem.png` (kopie van
  `MyVideo/branding/renders/timbre-emblem.svg.png`, 800×800 → 400×400, met
  zachte glow) op de rechterhelft. Media **890** (verving 889, dat is
  verwijderd); featured image van post 883. Tekst links blijft vrij
  (eindigt ≤ x=653, logo begint op x=730).

### Open punten


1. **E2E-ASR-bewijs**: ✅ afgerond — echte run (large-v3 + diarize) op
   111 min Jitsi-video voltooid met 5 echte sprekers; fixture-bewijs met
   `small` + `HF_HUB_OFFLINE=1` ook binnen (W4, sessie 2).
2. **Diarization met token**: ✅ afgerond — pyannote draait live (5
   sprekers), merges/hernoemingen verifieert Patrick in de praktijk.
3. **Security-hook (Mimosa)**: ✅ afgerond (2026-10-26, op Patrick's "nu
   doen") — volledige deep-scan, verzegeld:
   `scan-2026-10-26T22-21-16.087Z-3129fe8bbb89`,
   seal `sha256:72dd89ca…9b3d41`; **0 findings**, 476 pakketten
   gescand, 0 advisory-treffers, 1 pakket onbekend in de offline-advisorydb
   (geen oordeel). Procesregels blijven: schrijfrecht via Write/Edit;
   process-spawning uitsluitend met letterlijk programmanaam +
   `augmented_path()`. Scan-artefacten:
   `~/.mimosa/security-scans/project-4f0031c98ac55b0e105bd84b/…`.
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

- Werkdir: `/Users/patrickbomer/Projecten/Timbre` (was `…/MyVideo`,
  hernoemd 2026-12-26); remote:
  `github.com/amsterdamboomer/Timbre` — **PUBLIEK sinds 2026-12-26 op
  expliciete opdracht van Patrick** (vóór die datum privé; secrets-scan
  van tree + historie was schoon vóór de wissel). Alleen ZCode
  commit/pusht (afpraak sessie 5, git-resolutie `8f2dc8a`/`b825307`).
- Bouwen/runnen: zie `README.md` of skill `myvideo-build-run`.
- **Versie-afspraak (Patrick, 31-12-2026)**: geen wijziging die het gedrag van de
  app verandert zonder versiebump in `Cargo.toml` én een regel in `CHANGELOG.md`.
  Geldt ook voor de sidecar (die bepaalt het transcriptiegedrag) en ook voor ZCode.
  Vrijgesteld: documentatie, tests en `cargo fmt`.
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

## 2026-11-12 (sessie 8) — Timbre-blogpost (883) gelijkgetrokken aan /myvideo/ + Telegram-sync 1×

- **Post 883** (`/timbre-ondertitels-waar-je-ziet-wie-praat/`) bijgewerkt op Patrick's verzoek, meer
  gelijk aan de `/myvideo/`-pagina (872). Patrick's secties/tekst blijven staan — bijgewerkt:
  1. lead: "almost ready" → "**out of beta and in daily use**";
  2. CTA-knop "Early access →" (page-stijl) na de lead;
  3. technische afsluiter: macOS out of beta + daily use, Linux gebouwd + public testing planned;
  4. **nieuwe sectie "And then: a finished video"** (video-maker + burn-in, woorden van de pagina)
     vóór "What it brings you";
  5. status-sectie vervangen door pagina-feitelijk stand: macOS **out of beta**, Linux **public
     testing planned next**, source→**GitHub** wanneer groen, geen publieke download, contact-formulier;
  6. alle h2's in de pagina-stijl (inline `color:#fff`+border-bottom), zelfde in post als op de pagina.
- **Datum op vandaag**: `post_date = 2026-11-12 09:15:00` (+gmt). Live gecheckt: meta toont
  "12 November, 2026"; nieuwe secties/facts aanwezig. Backup `/root/bfwp-db-pre-timbre-update-20261112.sql`.
- **Telegram-sync 1× gedraaid** (expliciet verzoek Patrick): dry-run toonde exact 1 item →
  Timbre-link één keer uit `published.json` gehaald → live-run met
  `channel_dry_run:false` → **@Brainfusion msg 81** → dry_run **terug op true**, state weer 13 items
  (timbre opnieuw geregistreerd). Backups: `published.json.bak-presync-20261112`,
  `site-config.json.bak-pre-sync-20261112` in `~/.cache/telegram-export/`.
- Herinnering: elke volgende sync gaat pas live na expliciet "go" (regel 4 okt).
