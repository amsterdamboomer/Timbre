# Changelog

Notable changes to Timbre, newest first. Dates are the day a version was built or released.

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
