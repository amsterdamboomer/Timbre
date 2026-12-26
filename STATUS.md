# STATUS — Timbre

**Stand**: 2026-12-26 (sessie 9, Mac) — app heet **Timbre** (v0.2.0 zichtbaar
in titel/Settings/Info.plist), repo + werkdir hernoemd naar Timbre. Nieuw:
hallucinatiefilter in de sidecar (decode-knops + classificatie + herstel +
echo-collapse; Dialogue-2.0-garble verdwenen), spreker-splitsing op
woordniveau (inkortingen houden hun eigen kleur, end-to-end geverifieerd),
per-cue spreker-dropdown + timestamps in de cue-editor. 103 Rust-tests en
24 Python-tests groen; clippy schoon. Linux/AppImage-stand ongewijzigd.

## Live-staat

| Onderdeel | Status |
|---|---|
| `cargo build --release` | ✅ (arm64 macOS + x86_64 Linux, zelfde code) |
| `cargo test --workspace` | ✅ 102 tests (incl. E2E-render + cancel-path; was 87 in sessie 4) |
| `cargo clippy --workspace --all-targets -- -D warnings` | ✅ schoon |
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
- **Repo-privé-beleid (2026-10-26)**: GitHub-remote
  (`amsterdamboomer/Timbre`, vóór 26-12-2026 `amsterdamboomer/MyVideo`;
  oude URL verwijst automatisch door) is en blijft **privé**; nooit
  openbaar zonder expliciete opdracht van Patrick; alleen ZCode
  commit/pusht.

## Open punten

Zie AGENTS.md "Open punten" (3: Mimosa-heraudit; 4: Silicon-only vastgelegd;
nieuw: Debian/Arch-verify AppImage; visuele acceptatie video-maker door
Patrick; push 6+ commits naar `origin/main` vanaf de Mac — evo-x2 heeft
genen GitHub-credential).

## Rollback

Per-mijlpaal git-commits (sessie 4: fase A- en fase B-commit); app-data en
sidecar-venv zelfstandig verwijderbaar (zie AGENTS.md). Voor bronrepo QDN:
alleen gelezen (AC-8 onaangetast).
