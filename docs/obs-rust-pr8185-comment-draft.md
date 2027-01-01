# Comment op PR #8185 — GEPOST 2026-12-30

Status: gepost onder `amsterdamboomer` na Patrick's "go":
https://github.com/obs-rust/obs-studio/pull/8185#issuecomment-8218501397

PR: https://github.com/obs-rust/obs-studio/pull/8185 — head `877a7f9dddd`
(getest 2026-12-30 op deze Mac: Apple Silicon, macOS 27.3.1, arm64, soldr
0.9.69, pinned nightly-2026-11-13, schone worktree van de PR-head).

---

Native macOS (arm64) verification of `877a7f9dddd`:

- `soldr cargo test --workspace --locked --no-fail-fast` (`SOLDR_LINKER=default`,
  fresh worktree): **15216 passed, 0 failed, 8 ignored**, exit 0.
- `soldr cargo test -p obs-data --test obs-tests-core --all-features audio_monitoring::`:
  **537 passed, 0 failed, 0 ignored** (10871 filtered out). The difference vs the
  541 on Windows is the four `#![cfg(windows)]` parity files
  (`wasapi_playback_parity`, `wasapi_monitor_parity`, `wasapi_enum_devices_parity`,
  `wasapi_probe_parity`), which are not compiled on macOS. Includes the new
  CoreAudio fake-host cases (`coreaudio_output` 34) and the C-oracle parity
  (`coreaudio_output_parity` 2), compiled and linked with Apple clang on arm64.
- `soldr cargo test -p obs-data --test obs-tests-core --all-features obs_core::audio_monitoring_device`:
  **17 passed, 0 failed**.
- `soldr cargo clippy --locked -p obs-audio-monitoring --all-features --all-targets -- -D warnings`:
  clean.

Not verified here: the real CoreAudio runtime path (a native `macos-ci` hybrid
libobs/OBS build needs Xcode.app, cmocka and the obs-deps; Xcode is not installed
on this machine), and the Tier 2 cmocka suite for the same reason.
