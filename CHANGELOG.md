# Changelog

Notable changes to Timbre, newest first. Dates are the day a version was built or released.

## Unreleased

## 0.2.2 — 2026-12-31

### Added

- Word-level cue timing (`sidecar/speaker_sync.py`, now the default). A cue starts and ends with its words — the aligned word timestamps — instead of with the coarse bounds of the recognizer segment, so it appears when the first word is spoken and leaves shortly after the last one instead of hanging on through the silence tail. On top of that: cues longer than 6 s are split at sentence punctuation (never inside a word, and not when a piece would be shorter than 1.2 s); a short label flip by the speaker recognizer in the middle of one speaker's sentence is folded back into that speaker, so the colour stops flickering; and words the aligner could not time (often numbers such as "2007") stay in the cue text instead of being dropped. Set the environment variable `MYVIDEO_SYNC=0` to get the previous behaviour for a side-by-side comparison.
- `normalize_cues` (subtitle timing), applied to every freshly generated transcript before it is saved: very short cues merge into the next one when both belong to the same speaker and the pause between them is small, and cue overlaps are resolved — this stops micro-cues from flashing by when the speech recognizer splits a sentence into many fragments.

### Changed

- Cue editor text raised to 16 px (both the cue list rows and the inline edit field) — the default body size was too small for reading and fixing lines (Patrick, 31-12). The subtitle overlay default stays 22 px (its own Settings slider keeps the 12–64 px range).
- The speech-recognition model is the same in both sidecar modes now. The fallback without speaker recognition used to switch to the `small` model for the same file; it keeps `large-v3` (overridable per job, or with the environment variable `MYVIDEO_MODEL`).
- Build policy from Forge CI applied to the repository (the soldr guidelines by Zach Vorhies, `forge-ci/ci.yml` `docs/policy-rust.md`): the Rust toolchain is pinned to `nightly-2026-11-13` (`rust-toolchain.toml`; the declared minimum `rust-version` is 1.100) with the fleet toolchain declared in `Cargo.toml`; the shipped targets and lint steps are declared for `soldr lint`; the canonical dev/test dependency profile and the fleet `tokio_unstable` build flag are set; clippy's function-complexity limits are enabled, and the nine existing functions above the ceiling carry `#[expect]` with a reason.

### Fixed

- Linux build: clippy's ceiling on function complexity (`cognitive_complexity`) was exceeded on Linux by the event pump of the generation worker — 30 against a ceiling of 25, while the same source passes on macOS. The cue-hygiene step now has its own function, `tidy_generated_cues`, with a unit test; behaviour is unchanged.
- `scripts/make_app_bundle.sh` reads the version before it touches `dist/`, and falls back to the version in `Cargo.toml` when `soldr metadata` yields nothing — no `soldr` on PATH (plain terminal, ssh, cron), or a soldr too old for this manifest. Before, it died on an empty version and left a half-built bundle behind without an `Info.plist`.
- The sidecar's `[sync]` summary line overstated the speech time trimmed off cue heads and tails: they were counted once per cue instead of once per segment (15.3 s reported where 1.24 s was real).

## 0.2.1 — 2026-12-27

### Changed

- The macOS release build is now made with [soldr](https://github.com/forge-ci/soldr) 0.9.69 (`soldr build --release`, `rustc` 1.95.0 stable) instead of a build started with the `cargo` command directly. The application code is the same as in 0.2.0; the version shown in the window title, in Settings and in the app bundle is now 0.2.1.
- The build instructions (README, Linux install docs, DEMO) and the scripts (`doctor.sh`, app bundle, DMG, AppImage) now run every Rust command through `soldr` in its own verb form (`soldr build`, `soldr run`, `soldr clippy`, `soldr fmt`); the test suite runs as `soldr cargo test` because soldr's own `test` verb is a separate flow that needs a pinned toolchain. `doctor.sh` checks that `soldr` is installed.

### Added

- First macOS release on GitHub: `Timbre-0.2.1-arm64.dmg` for Apple Silicon (unsigned; see the release notes for install steps and requirements).
- Linux x86_64 AppImage, `Timbre-0.2.1-x86_64.AppImage`, built and started on Ubuntu 26.04.1. It requires glibc 2.43 or newer, so it does not run on Ubuntu 24.04, Ubuntu 22.04 or Debian 12.

## 0.2.0 — 2026-12-26

No separate GitHub release was made for this version; its changes are part of 0.2.1.

### Added

- Per-cue speaker correction: pick a different speaker for one cue in the cue list; the choice is written back to the SRT file.
- Clickable timestamps in the cue list.

### Changed

- Hallucination filter for faster-whisper transcriptions: decoding no longer conditions on the previous text; segments that look like a repetition loop, stray script, a decode fallback or no speech are filtered or decoded again in isolation; echo duplicates are collapsed.
- Cues are split at speaker changes (per word), so a short remark by another speaker inside a longer cue gets its own cue.

## 0.1.0 — 2026-11-24

- First public build: Linux x86_64 AppImage (release `v0.1.0-linux-x86_64`).
