# STATUS — MyVideo (English version; STATUS.md is leading)

**State**: 2026-10-26 (session 4) — Phase A (Linux port + install packages)
and Phase B (video maker: audio + background image + subtitles → mp4)
complete. 87 tests green, clippy clean, release + unsigned .app + DMG build.
Linux verification (Ubuntu/Debian/Arch) awaits a real run on Patrick's
Linux machine via `scripts/make_appimage.sh`.

## Live state

| Component | Status |
|---|---|
| `cargo build --release` | ✅ (arm64; Apple-Silicon-only decision recorded) |
| `cargo test --workspace` | ✅ 87 tests (incl. render E2E + cancel path) |
| `cargo clippy --workspace --all-targets -- -D warnings` | ✅ clean |
| App launch | ✅ runs, logs to the platform data dir (macOS: `~/Library/Application Support/MyVideo/logs/`, Linux: `~/.local/share/MyVideo/logs/`) |
| Real ASR run + diarization | ✅ session 3: large-v3, 5 real speakers |
| Dialogs + crash fixes | ✅ session 3: async sheets, transcript saved instantly as `<video>.srt` |
| Speaker merge + cue text editing | ✅ session 3 |
| **Linux port (phase A)** | ✅ code-side done: per-OS hwaccel, OS-specific hints for missing ffmpeg, XDG log path in error text, cross-platform setup.sh; X11+Wayland already linked by eframe |
| **Sidecar configurable (phase A)** | ✅ Settings → Sidecar folder; worker restarts immediately; `workspace_root()` honors the override (tested) |
| **macOS packages (phase A)** | ✅ `dist/MyVideo.app` + `dist/MyVideo-0.1.0-arm64.dmg` (unsigned) |
| **Linux packages (phase A)** | ✅ `scripts/make_appimage.sh` (runs on the Linux machine); verification on Ubuntu/Debian/Arch open |
| **Video maker (phase B)** | ✅ 🎬 Video… dialog: audio + image + cues → mp4; backing styles plate/banner/none; 720p/1080p; fit cover/contain; trim; progress + cancel |
| **Text rasterizer (phase B)** | ✅ `media-tools::textstrip` (ab_glyph + png): cues → transparent PNG strips; E2E-proven against the bare brew ffmpeg 8 (no libass/drawtext needed) |
| Fixture | ✅ `fixtures/fixture.mp4` + `fixture.srt` (tests skip cleanly without) |

## Key decisions (new in session 4)

- **Apple-Silicon-only**: no Intel-Mac path; the ASR stack (torch ≥ 2.3)
  no longer ships macOS-x86 wheels. Linux supported on x86_64 + aarch64.
- **Burn-in via PNG strips, not `ass`/`drawtext`**: Homebrew's ffmpeg 8.x
  ships without libass and freetype; `scale`/`overlay`/`drawbox` are
  universally present. Text is rasterized in Rust (ab_glyph — already in
  the tree via egui) and burned in per cue with `overlay` +
  `enable='between(t,…)'`. The black **plate** (per cue) is baked into the
  strip by the rasterizer; the bottom **banner** is an ffmpeg drawbox.
- **AppImage deliberately not hermetic**: app + icon + .desktop only; the
  host provides ffmpeg/X11/Wayland/audio (documented in
  `docs/INSTALL-LINUX.md`).
- **New dependencies** (reported per house rule): `ab_glyph 0.2` (text
  rasterization, already transitive via egui) and `png 0.17` (writing the
  strips) in media-tools; `dirs 6` in transcribe-bridge (log-path hint).
- **Code signing deliberately not planned (2026-10-26, Patrick's decision)**:
  app/DMG stay unsigned — no Apple Developer account, no notarization;
  **no big-tech coupling desired**. This is the intended end state, not an
  interim step; the Gatekeeper workaround stays in README/INSTALL docs.
- **Private-repo policy (2026-10-26)**: the GitHub remote
  (`amsterdamboomer/Timbre`, before 2026-12-26 `amsterdamboomer/MyVideo`;
  the old URL redirects automatically) is and stays **private**; never
  public without Patrick's explicit instruction; only ZCode commits/pushes.

## Open points

See AGENTS.md "Open punten" (3: Mimosa re-audit; 4: Silicon-only recorded;
new: Linux verification on a real machine — build the AppImage + smoke
test; visual acceptance of the video maker by Patrick).

## Rollback

Per-milestone git commits (session 4: phase-A and phase-B commits); app
data and the sidecar venv can be deleted independently (see AGENTS.md).
The QDN source repo was read-only (AC-8 untouched).
