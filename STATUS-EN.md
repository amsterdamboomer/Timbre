# STATUS — Timbre (English version; STATUS.md is leading)

**State**: 2027-01-01 — **v0.2.2** (tag `v0.2.2` on GitHub, with a **GitHub Release**). Since 0.2.1: word-level cue
timing (`sidecar/speaker_sync.py`, the new default), `normalize_cues` on every freshly
generated transcript, one speech-recognition model in both sidecar modes, cue editor text
at 16 px, `make_app_bundle.sh` reads the version before building and falls back to
`Cargo.toml` when soldr cannot supply it. 112 Rust tests and 45
Python tests green, on macOS (arm64) and Linux (x86_64, evo-x2); `cargo fmt`, clippy
`-D warnings` and the repository's own Dylint clean on both. **Release `v0.2.2`** (2027-01-01,
"Latest"): `Timbre-0.2.2-arm64.dmg` (8,579,688 B) and `Timbre-0.2.2-x86_64.AppImage`
(10,856,952 B), both from `a397002`, built with soldr 0.9.70 and the pinned nightly;
checksums in the release notes. On the 248 the app was rebuilt from the tag and installed
(2027-01-01); soldr there is 0.9.70 now (was 0.9.53).

**Earlier**: 2026-12-26 (session 9, Mac) — the app is called **Timbre** (v0.2.0 visible
in the title/Settings/Info.plist), repo + working directory renamed to Timbre. New:
hallucination filter in the sidecar (decode knobs + classification + repair +
echo-collapse; the Dialogue-2.0 garble is gone), speaker splitting at word level
(interjections keep their own colour, verified end-to-end), per-cue speaker dropdown +
timestamps in the cue editor. 103 Rust tests and 24 Python tests green; clippy clean.
Linux/AppImage state unchanged.

## Cue hygiene for generated transcripts (2026-12-28)

Reason: comparing two SRTs of the same conversation (`master-kort-vanaf-0503.srt`)
showed what can go wrong in post-processing outside Timbre: 51 numbers gone
("Dialogue 2.0" → "Dialogue", 2007/1862/1930/96 % disappeared), 110 cues cut into
pieces and 625 overlapping cue pairs (up to 0.51 s) — unusable for burn-in.

- **`subtitle::timing`**: new `Hygiene { merge_shorter_than: 0.8 s, merge_max_gap: 0.35 s,
  overlap_min_gap: 0.04 s }`, `merge_short_cues`, `resolve_overlaps`, `normalize_cues`
  (sort → merge micro-fragments of the same speaker → trim overlaps until each cue keeps
  at least 0.2 s of screen time). 7 new unit tests (completed on 31-12 with the edge cases
  nested cue and overlap between two speakers).
- **`myvideo-app`**: `normalize_cues` runs on every freshly generated transcript before it
  is saved (both paths: open media + queue auto-export); logged when something changed.
- **Regression test in the SRT serializer**: numbers (`Dialogue 2.0`, `2007`, `1862`, `96 %`,
  `10 000`) survive parse → serialize → parse. Numbers are text, not a cue index.
- **Sidecar**: one model default (`DEFAULT_MODEL`, env `MYVIDEO_MODEL`, default `large-v3`)
  for both the whisperx path and the `asr_only` fallback; the latter used to pick `small`.
- **Gate (31-12)**: 112 Rust tests green (subtitle 44, media-tools 27, app 26, e2e 4,
  player-core 5, transcribe-bridge 6) on macOS and Linux; clippy `-D warnings` and Dylint
  clean; sidecar unit tests 45/45 (also with the system Python 3.14 on Linux, without a
  venv). **Note**: an older soldr rejects this manifest — until 2027-01-01 the 248 had
  0.9.53, which does not know `Cargo.toml` line 66 `dylint_targets` ("expected `steps` or
  `extra`"); testing there was done with `cargo`. Since the upgrade to 0.9.70 the full
  soldr gate runs on all three machines (M5 Max, 248, evo-x2).

## Linux gate for 0.2.2 (2026-12-31, evo-x2)

Ubuntu 26.04, x86_64, soldr 0.9.70, the same commits as the tag.

- **Found and fixed before the tag**: clippy on Linux scores `pump_generation`
  (`crates/myvideo-app/src/app.rs`) at a cognitive complexity of **30/25**; on macOS the
  same function stays under 25. The trigger was the `normalize_cues` block of 0.2.2. The
  step now has its own function `tidy_generated_cues` (with a unit test); behaviour
  unchanged. Without the Linux test this would have shipped with the tag.
- **Green**: `soldr lint --host-only --check` (fmt, clippy, Dylint for the Linux target),
  `soldr cargo test --workspace` 112/112, `soldr build --release`,
  `scripts/make_appimage.sh` → `dist/Timbre-x86_64.AppImage` (10,856,952 B, glibc ≥ 2.43).
- **Smoke test**: started for 12 s on the graphical session (wgpu/Vulkan on the RADV
  8060S), no errors in the log, stopped afterwards. The ASR sidecar was not tested on
  Linux (no venv and no models on the evo-x2) — only the Python unit tests. When checking:
  in this AppImage `AppRun` is a symlink to the app binary, so the app process is called
  `AppRun`.
- **Red, already present in `main`**: `soldr test` (its own ci-test flow) stops at
  `cargo-deny-bans`: soldr 0.9.70 rejects duplicate crate versions in the tree (bitflags,
  getrandom, hashbrown, objc2, …); the same on the Mac. Fix: `deny.toml` or dedupe.
- The release AppImage was rebuilt from the tag on 2027-01-01 (SHA256
  `4242cb0e93404cbe9ad796a0bded9aa2f772e8fd500360d3626ac346fe91ca22`) and attached to
  `v0.2.2`; the local copy in `~/Timbre/dist/` on the evo-x2 replaced the 0.2.1 build
  (that one remains as an asset of `v0.2.1` on GitHub).

## Recording side: OBS-Studio-Rust (2027-01-01)

On both Macs (M5 Max, 248) the daily beta **`OBS-Studio-Rust-Beta.app`** (`1.1.3-beta.20261231`,
commit `e3659d679`, notarized) sits **next to** stable 1.1.2; stable was not replaced and the
source checkouts stay on `ede2ee0` (27 Dec). Tested over obs-websocket with screen + system audio +
microphone: mkv, a short recording and hybrid_mov are error-free, the system-audio path is identical
to 1.1.2 (20/20 s at −57.2 dB), the Timbre extraction works. **No regression found**; verdict: fit to
stay next to stable, not yet to replace stable (pre-release; macOS CI nightly/release-only since
#8395). The config was restored from the backup after the test. Details: `docs/obs-rust-tracking.md`
§15 (EN: `obs-rust-tracking-EN.md`); the feedback is posted as a comment on #8326
(https://github.com/obs-rust/obs-studio/issues/8326#issuecomment-8280341935, text in
`docs/obs-rust-beta-20261231-feedback-draft-EN.md`).

Points of attention from the test: `SetRecordDirectory` is written persistently to the profile (also
in 1.1.2) — restore the path after automated recordings; on the 248 every recording starts with a
−17 dB burst in `sck_audio_capture` (also in 1.1.2, cause unknown).

## Live state

| Component | Status |
|---|---|
| `soldr build --release` | ✅ (arm64 macOS + x86_64 Linux, same code) |
| `soldr cargo test --workspace` | ✅ 112 tests (31-12, macOS and Linux; was 87 in session 4) |
| `soldr clippy --workspace --all-targets -- -D warnings` | ✅ clean (macOS and Linux) |
| `soldr lint` (fmt + clippy + Dylint, per target) | ✅ arm64 on the Mac, x86_64 on the evo-x2 (31-12) |
| `soldr test` (ci-test flow) | ⚠️ red at `cargo-deny-bans` (duplicate crate versions, soldr 0.9.70; already in `main`) |
| App launch | ✅ runs, logs to the platform data dir (macOS: `~/Library/Application Support/MyVideo/logs/`, Linux: `~/.local/share/MyVideo/logs/`) |
| Real ASR run + diarization | ✅ session 3: large-v3, 5 real speakers |
| Dialogs + crash fixes | ✅ session 3: async sheets, transcript saved instantly as `<video>.srt` |
| Speaker merge + cue text editing | ✅ session 3 |
| **Linux port (phase A)** | ✅ code-side done: per-OS hwaccel, OS-specific hints for missing ffmpeg, XDG log path in error text, cross-platform setup.sh; X11+Wayland already linked by eframe |
| **Sidecar configurable (phase A)** | ✅ Settings → Sidecar folder; worker restarts immediately; `workspace_root()` honors the override (tested) |
| **macOS packages (phase A)** | ✅ `dist/MyVideo.app` + `dist/MyVideo-0.1.0-arm64.dmg` (unsigned) |
| **Linux packages (phase A)** | ✅ `dist/Timbre-x86_64.AppImage` built + started on evo-x2 (Ubuntu 26.04) with the real Timbre icon; Debian/Arch verification open |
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
- **Repo visibility (changed 2026-12-26, Patrick's instruction)**:
  `amsterdamboomer/Timbre` is **public** (private before 26-12; the old URL
  `amsterdamboomer/MyVideo` redirects automatically; a secrets scan of the
  tree + history was clean before the switch).

## Open points

See AGENTS.md "Open punten" (3: Mimosa re-audit; 4: Silicon-only recorded;
new: Debian/Arch verification of the AppImage; visual acceptance of the video
maker by Patrick). From 0.2.2 (31-12 / 1-1):

- **`soldr test` green**: `deny.toml`, or removing the duplicate crate versions.
- **`speaker_sync`**: short interjections (≤ 2 words or ≤ 0.8 s between two runs of the
  same other speaker) take that speaker's colour — a genuine short "yes" by a second
  speaker thereby disappears into the first speaker's block. A deliberate trade-off; the
  knobs are at the top of `sidecar/speaker_sync.py`.
- **`normalize_cues`**: doing overlap-before-merge avoids a flash cue on near-nested input;
  blip label in the legacy split pass (`MYVIDEO_SYNC=0`); `make_dmg.sh` has the same
  `soldr metadata` pattern as the fixed `make_app_bundle.sh`.
- **README/INSTALL-LINUX pin soldr 0.9.69**, while all three machines run 0.9.70.
  Conclusion of 30-12: only change the pin once there is a `deny.toml` and soldr#5654 is
  fixed.

## Rollback

Per-milestone git commits (session 4: phase-A and phase-B commits); app
data and the sidecar venv can be deleted independently (see AGENTS.md).
The QDN source repo was read-only (AC-8 untouched).
