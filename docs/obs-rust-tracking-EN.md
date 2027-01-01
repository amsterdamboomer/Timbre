# OBS-Studio-Rust — installation, Zoom→Timbre pipeline and issue tracking (EN)

English variant of `docs/obs-rust-tracking.md`. The Dutch version is leading; this one is for
readers abroad, not for the ZCode harness. Last synced: 2027-01-01 (§15).

Goal: record a Zoom meeting with the Rust edition of OBS (Zach Vorhies / obs-rust), run the
recording through Timbre for speaker recognition + subtitles, and report OBS problems back to
`obs-rust/obs-studio` in a controlled way (issue/PR) under GitHub account **amsterdamboomer**.

## 1. Origin and installation (2026-11-04)

| Item | Value |
|---|---|
| Repo | `github.com/obs-rust/obs-studio` (NOT `obsproject/obs-studio`) |
| Branch | `master` (shallow clone, `--depth 1`) |
| Local repo | `OBS-Stusio-RUST/` (subdir created by Patrick) |
| Release | `obs-studio-rust-v1.0.0` (2026-11-01) |
| Artifact | `OBS-Studio-Rust-1.0.0-macos-arm64.dmg` (218 MB) |
| SHA256 | `ce528d7066c0c43e665d16cde5d67e7a3ae9f233add4e4d631e43b32f51173f6` (matches SHA256SUMS) |
| Signing | Developer ID Application: Zachary Vorhies (NCFFSNX26D), hardened runtime, **notarized** |
| Gatekeeper | `spctl`: accepted / `source=Notarized Developer ID` |
| `codesign --verify --deep --strict` | valid on disk + satisfies Designated Requirement |
| Installed | `/Applications/OBS-Studio-Rust.app` |
| Version | `OBS-Studio-Rust 1.0.0 (based on OBS 33.0.0-beta6-2803-g7dcabc390)` |
| App bundle id | `io.github.obs_rust.OBSStudioRust` |
| Config/logs | `~/Library/Application Support/obs-studio-rust/` (**not** `obs-studio/`) |

Build-from-source was deliberately skipped: the repo is a hybrid Rust/C++ build with its own
toolchain (`soldr`, `uv run`, `./lint`, cmocka/Docker Tier 2). The notarized release DMG gives
exactly the same binary without hours of toolchain work. The shallow clone is present for source
research and for making controlled fixes/PRs.

## 2. First launch — macOS permissions

On first launch OBS logs (see log file in the folder above):

```
[macOS] Permission for audio device access denied.
[macOS] Permission for video device access denied.
[macOS] Permission for input monitoring denied.
[macOS] Permission for screen capture denied.
```

To grant in System Settings → Privacy & Security:
- **Screen Recording** (Screen & System Audio Recording) — required to capture the Zoom window
  and **system audio** (the other participants' voices).
- **Microphone** — required for Patrick's own voice.
- **Input Monitoring** — only needed for hotkeys/global hotkeys; not required to record.
- **Camera** — only needed if we add a camera source.

Restart OBS completely after granting (TCC is read at process start).

## 3. Analysis: full resolution or downscale for Timbre?

Source: the Timbre code tree.

1. ASR extraction — `crates/media-tools/src/lib.rs:28`:
   ```
   ffmpeg -i IN -vn -ar 16000 -ac 1 -f wav -c:a pcm_s16le
   ```
   Only **audio** goes to ASR/diarization. Video resolution therefore has **zero** influence on
   transcription or speaker quality.

2. Display/decode — `crates/player-core/src/session.rs:38-48`:
   `-map 0:v:0`, filter `scale=out_color_matrix=bt709` (colour matrix only, **no** resolution
   downscale), output `rawvideo` RGBA at **full** resolution.
   At 1080p ≈ 8 MB/frame, fine. At 4K ≈ 33 MB/frame through the pipe — still workable on an
   M-series machine but needlessly heavy; hardware decode is opt-in (`MYVIDEO_HWACCEL=1`,
   VideoToolbox, macOS only).

**Advice: record at 1080p and leave the original as is.** Zoom delivers at most 1080p for the
speaker/gallery view anyway, so 1080p is the natural ceiling and no compromise. Do not downscale.
Only if 1440p/4K is ever recorded: downscale to 1080p/1440p with ffmpeg for display comfort, but
that is pure UX, not correctness.

## 4. Analysis: generate subtitles beforehand or not?

**No — no pre-generated subtitles.** Timbre does it itself:
- audio extraction (16 kHz mono),
- ASR (WhisperX → faster-whisper fallback),
- diarization (pyannote) → speaker labels,
- its own SRT/VTT/ASS export.

A pre-generated subtitle file is not read by Timbre as an ASR source; it would be wasted work.
Patrick's assumption (full format, no subtitles) is correct.

## 5. The real pitfall: audio track selection (OBS multi-track)

- Timbre's extraction uses `ffmpeg -i IN -vn ...` **without `-map`** → picks the **first** audio
  stream (`0:a:0`). The video maker uses explicit `-map 0:a:0`
  (`crates/media-tools/src/render.rs:176`).
- OBS can record up to 6 audio tracks. As soon as mic and system audio sit on **different**
  tracks, Timbre only hears track 1.

For a Zoom recording you want **all** voices (remote participants via system audio + Patrick via
mic) in **one** track, so diarization can separate them.

Recommended recording settings:
- **Output → Simple** mode: OBS mixes all audio sources into one track. This is the safest
  choice for Timbre.
- Or Advanced with **only track 1** ticked: then too OBS mixes everything into track 1.
- If you do want multi-track recording (e.g. for post-processing): mix before Timbre with
  `ffmpeg -i in.mkv -filter_complex amix=inputs=N -c:v copy out.mp4`, or map the right track
  explicitly.

Container: `.mkv` is safest while recording (crash-resistant); Timbre probes and decodes mkv
fine. If you want certainty, remux to mp4 afterwards with `-c copy` (no quality loss, seconds of
work).

## 6. Recommended Zoom→Timbre workflow

1. OBS: scene with **Window Capture** (Zoom window) or **Display Capture**, plus **Audio Output
   Capture** (desktop) and **Audio Input Capture** (mic).
2. Output: Simple, 1080p, 30 fps, Apple VT H.264 hardware encoder, MKV.
3. Record → stop → file in a folder of choice.
4. Timbre: drag the video in → Generate (language nl/en, diarize on) → rename/merge speakers →
   export.

## 7. Issue tracking for obs-rust/obs-studio

Procedure (under account **amsterdamboomer**, via `gh`):

1. **Reproduce** on this machine; note the OBS version, macOS version and the exact steps. Keep
   the log from `~/Library/Application Support/obs-studio-rust/logs/`.
2. **Search for duplicates** before reporting:
   `gh issue list -R obs-rust/obs-studio --search "<keyword>" --state all`
3. **Issue** with the template (bug report) — facts, no speculation; log fragment and repro
   steps. Repo convention: claim an issue before working on it, and follow the `obs-worker` skill
   when making a fix (`.claude/skills/obs-worker/SKILL.md` in the repo).
4. **Fix**: branch from `origin/master`, RED test first, then GREEN, `./lint` green, PR to
   `master`. Update `docs/features.md` on user-visible changes. Never modify existing C tests or
   public headers.
5. Record it in the log table below; only open an issue or PR on GitHub after Patrick's explicit
   "go".

### Log table

| Date | Symptom | Repro | Status | Issue/PR |
|---|---|---|---|---|
| 2026-11-04 | First launch: TCC permissions denied (expected) | start app | resolved — all four granted, log says `granted` | — |
| 2026-11-04 | `deepseek-v4-flash:cloud` pointed to a retired remote model | `ollama show deepseek-v4-flash:cloud` | resolved (not OBS-related) | — |
| 2026-11-04 | "Desktop Audio" (`coreaudio_output_capture`, default) delivers **silence** for system audio | add source, play a tone, measure | **explained** — bound to BlackHole 16ch (nothing feeds it); fix = `sck_audio_capture` | candidate: UI warning |
| 2026-11-04 | `screen_capture` (ScreenCaptureKit) delivers a **black picture** (YAVG=16) on the AirPlay display; `display_capture` works (YAVG≈68) | see §9 | **open** | candidate upstream issue A |
| 2026-11-04 | `screen_capture` display list contains an empty first entry (`' '`, uuid `''`) that is selected by default → silent black picture | `GetInputPropertiesListPropertyItems … display_uuid` | **open** | candidate upstream issue A (same report) |

## 9. Test results 2026-11-04 (evidence)

All tests via obs-websocket v5 (port 4455), recording with Simple output, 1080p60, AAC 48 kHz
stereo, to `/Users/patrickbomer/Movies/`.

| # | Setup | Video (YAVG) | Audio | Conclusion |
|---|---|---|---|---|
| 1 | `Mic/Aux` only | black (16) | max −2.6 dB | mic works |
| 2 | `coreaudio_output_capture` ("Desktop Audio") + tone | — | **0.0000 / −inf** | **fails** |
| 3 | `screen_capture` + `capture_audio:true` | black (16) | 0.0000 / −inf | fails |
| 4 | `sck_audio_capture` type 0 + tone | — | 0.0884 / **−21.1 dBFS** | **works** |
| 5 | `display_capture` | **68.8** | — | **works** |
| 6 | `screen_capture` with explicit AirPlay `display_uuid` | black (16) | — | fails (SCK on AirPlay) |
| 7 | final setup: `display_capture` + `sck_audio_capture`(type 0) + `Mic/Aux` | **68.4** | max −20.1 dB, 440 Hz band −21.1 dB | **fully working** |

Evidence files (last = final setup):
```
~/Movies/2026-11-04 15-25-41.mov   mic-only
~/Movies/2026-11-04 15-26-10.mov   desktop-audio fails
~/Movies/2026-11-04 15-26-37.mov   screen_capture fails
~/Movies/2026-11-04 15-27-03.mov   sck_audio_capture works
~/Movies/2026-11-04 15-27-24.mov   display_capture works
~/Movies/2026-11-04 15-27-34.mov   screen_capture default -> black
~/Movies/2026-11-04 15-27-46.mov   screen_capture explicit -> black
~/Movies/2026-11-04 15-28-36.mov   FINAL SETUP — good
```

Analysis commands used as evidence:
```
ffprobe -show_entries stream=index,codec_type,codec_name,width,height,sample_rate,channels -of csv=p=0 F.mov
ffmpeg -ss 2 -i F.mov -frames:v 1 -vf "signalstats,metadata=mode=print:key=lavfi.signalstats.YAVG" -f null -
ffmpeg -i F.mov -map 0:a:0 -af volumedetect -f null -
ffmpeg -i F.mov -map 0:a:0 -af "bandpass=f=440:width_type=h:w=30,volumedetect" -f null -
```

### Established working setup (this Mac, macOS 27.2, OBS-Rust 1.0.0)

| Role | Source kind | Settings |
|---|---|---|
| Picture | `display_capture` | empty (picks the active display) |
| System audio (Zoom participants) | `sck_audio_capture` | `{"type": 0}` = Desktop |
| Microphone (Patrick) | `coreaudio_input_capture` (global `Mic/Aux`) | `device_id: default` |

Result: one audio track, AAC 48 kHz stereo → exactly what Timbre's `-vn -ar 16000 -ac 1` expects.

### Environmental detail that explains the SCK bug

The active display is **"Apple TV 4K (AirPlay): 1920x1080"** — the screen is shared/mirrored to an
Apple TV. ScreenCaptureKit delivers black frames there; the legacy AVFoundation path
(`display_capture`) works. This is a concrete, reproducible upstream report (issue A above).

### Audio devices (state 2026-11-04)

| Device | Role |
|---|---|
| MacBook Pro speakers | default output |
| MacBook Pro microphone | default input (and now pinned for `Mic/Aux`) |
| **BlackHole 2ch / 16ch** (Existential Audio) | installed, virtual — fed by nothing |
| iPhone Microphone | Continuity |
| AirPods | **not connected at the time of testing** |

Important correction to the first analysis: there *is* a loopback (BlackHole). "Desktop Audio"
(`coreaudio_output_capture`, `device_id: default`) bound at load to **BlackHole 16ch** — and
because nothing plays into it, the result was silence. So it is not a "no loopback" problem but a
wrongly bound default device. `sck_audio_capture` bypasses that entirely.

### AirPods risk (HFP) and the mic pin

As soon as AirPods are the **default input**, `Mic/Aux` with `device_id: default` picks the AirPods
microphone. Consequences:
1. your own voice is recorded with the much poorer AirPods mic;
2. macOS switches the AirPods to **HFP/handsfree** (low quality), and that also lowers the output
   quality — so the system audio we record (the Zoom participants) becomes tinny.

That is why `Mic/Aux` is pinned to `BuiltInMicrophoneDevice`:
```
Mic/Aux: device_id = BuiltInMicrophoneDevice
```
AirPods then stay in A2DP (high quality) for playback; the MacBook mic does the voice. Switching
back to the AirPods mic is one click in OBS, or `SetInputSettings` with `device_id: default`.

**Still to verify:** recording system audio while AirPods are actually connected as output. The
SCK desktop source should be device-independent (it takes the system mix), but that is only proven
once the AirPods are on.

### Notes on the then-current profile settings

- `RecFormat2=hybrid_mov`: works, but **mkv** is more crash-resistant for long meetings (OBS can
  close mp4/mov badly after a crash).
- 60 fps for a Zoom meeting needlessly doubles the file size; 30 fps is plenty. (Not changed —
  your choice.)

## 10. Open items
- [x] Grant macOS permissions and restart OBS — all four `granted`.
- [x] Set up scene + audio sources; made a test recording (see §9).
- [x] Confirmed: one audio track with mic + system audio (Timbre-ready).
- [x] Recording format → **mkv**, fps → **30** (profile `Naamloos`; OBS restarted, log confirms
      `fps: 30/1`).
- [x] Timbre handoff proven: the exact `media-tools` extraction command on the mkv yields 16 kHz
      mono PCM WAV with the test tone in it (−22.5 dB @ 440 Hz).
- [x] `Mic/Aux` pinned to `BuiltInMicrophoneDevice` (AirPods/HFP risk).
- [ ] First real Zoom recording (with Zoom active, screen sharing).
- [ ] Publish upstream issue A — **draft ready** in `docs/obs-rust-issue-a-draft.md`, waiting for
      an explicit "go".

## 11. Second machine: mbp-m5-248 (100.64.0.3, `ssh 248`)

OBS-Studio-Rust is installed there too; the Zoom-meeting recording happens there. The starting
situation was **not** recording-ready: no system-audio source, mic on `default`, `RecTracks=2`,
`hybrid_mov`.

What was changed (via obs-websocket on port 4455, live, without restart):

| Part | Before | After |
|---|---|---|
| System audio | missing | `sck_audio_capture` `{"type":0}`, in **all three** scenes |
| `Desktop Audio` | `coreaudio_output_capture` → BlackHole 16ch, unmuted | **muted** — measured: −91 dB (BlackHole is not fed) |
| `Mic/Aux` | `device_id: default` | `BuiltInMicrophoneDevice` |
| Profile `Naamloos` | `RecTracks=2`, `hybrid_mov` | `RecTracks=1`, `mkv`, `FPSCommon=30` |
| Picture | `display_capture` ("Screen full (legacy)") | unchanged — works |
| Output folder | `~/Projecten/MyAnonMail/video/v6/opname` | **`~/Movies/Zoom`** (both keys: `SimpleOutput.FilePath` and `AdvOut.RecFilePath`) |

Verification (recording in the **new** folder, `~/Movies/Zoom/2026-11-04_16-29-04.mkv`, since deleted):
```
streams: 0,h264,video,1920,1080,30/1 | 1,aac,audio,48000,2
audio max -7.4 dB | 440 Hz-band -16.2 dB | video YAVG 104.6
```
One audio track, real picture, tone present → Timbre-ready. `~/Movies/Zoom` was delivered empty.

**Pitfall with the path:** Simple output reads `[SimpleOutput] FilePath`, Advanced reads
`[AdvOut] RecFilePath`. Setting only `RecFilePath` writes away neatly, reads back correctly via
`GetProfileParameter` and does **nothing** — recordings keep landing in the old folder, even after
an OBS restart. Both keys were set, and only a test recording proved the path was really used.

Scenes after the fix: `1 Scherm`, `2 Scherm + camera`, `3 Camera` — all three with
`Systeemgeluid`, so switching scenes no longer removes the system audio.

A/B measurement backing the choice: BlackHole path (Desktop Audio) −91 dB versus SCK path
(Systeemgeluid) −22.8 dB for the same tone. BlackHole 16ch exists but is fed nothing; the SCK
source is device-independent.

## 12. 2026-12-27 — checkout rebased onto upstream + first local soldr build

§1 said "build-from-source deliberately skipped". That has now been done once, limited to the
Rust workspace (not the full OBS app with Qt/CMake).

- **Rebase**: `git fetch origin && git rebase --autostash origin/master` brought the checkout from
  `cc5014e` (4 Nov) to `dfb5450` (27 Dec, 2201 commits, fast-forward; there were no local
  commits). Backup branch `backup/master-pre-rebase-2026-12-27`. The clone stays shallow. Upstream
  pins `nightly-2026-11-13` (`rust-toolchain.toml`) and uses soldr 0.9.69.
- **`kernal-api`** (github.com/forge-ci/kernal-api) is **not** part of obs-studio: it appears
  nowhere in the tree, the `Cargo.lock` or the obs-rust organisation. It is a crate that lives in
  soldr's own vendor tree (`_vender/kernal-api`).
- **Building via soldr** (repo rule: everything through soldr, never the `cargo` command directly;
  from the repo root, not from `rust/`):
  ```bash
  export PATH="$HOME/.local/bin:$PATH"      # uv-tool-shim of soldr 0.9.69
  cd OBS-Stusio-RUST
  soldr toolchain ensure                     # installs the pinned nightly + rustfmt/clippy
  SOLDR_LINKER=default soldr build        # see the linker note below
  ```
  Result on this Mac: 56 of the 60 workspace crates with artifacts; the 4 without are
  platform-bound (D3D11, ASIO, VST3-native). The 42 glad symbols live in
  `target/debug/libobs_graphics_opengl.dylib`.
- **Linker workaround `SOLDR_LINKER=default`**: without that option upstream picks
  `[workspace.metadata.soldr] linker = "reld"`, a bridge to `ld64.lld` on macOS. It fails here in
  the link of `obs-graphics-opengl`: the glad code (`deps/glad/src/glad.c`, via the `cc` crate)
  yields common symbols and the linker does not pull in the archive member ("undefined symbol:
  glad_gl…"). With the standard Apple linker it links. The repo knows this opt-out itself
  (`OBS_LINKER=default` → `SOLDR_LINKER=default`, docs/ci-tooling.md §reld). Not reported to
  obs-rust/forge-ci (only after a "go").
- **Not done**: `./lint`, `./unittest` (Tier 2 needs Docker; not installed), full OBS app build.
  Soldr's Forge-CI link is off: everything builds locally.

## 13. 2026-12-27 — "follow Zach Vorhies' GitHub version" (Patrick): apps + checkouts + on-request checks

- **Apps**: newest stable release = `obs-studio-rust-v1.1.2` (25 Dec; beta 1.1.3 of 27 Dec
  deliberately skipped). This Mac was still on 1.0.0 (4 Nov) → **1.1.2 installed** from
  `OBS-Studio-Rust-1.1.2-macos-arm64.dmg`: SHA256 equal to `SHA256SUMS` (`c5e0de1b…590a`),
  `codesign --verify --deep --strict` OK, `spctl` accepted (Notarized Developer ID: Zachary
  Vorhies, NCFFSNX26D), bundle version 1.1.2, smoke test started/stopped. The old 1.0.0 app and
  both DMGs are in `OBS-Stusio-RUST/.install/` (roll back = copy the app back). **The 248 was
  already on 1.1.2** (25 Dec) — nothing installed.
- **Checkouts (source) follow `origin/master`**: this Mac `Timbre/OBS-Stusio-RUST` and on the 248
  `~/OBS-RUST` (full clone) and `~/Projecten/Timbre/OBS-Stusio-RUST` (shallow) — all three
  fast-forwarded to `ede2ee0` (27 Dec 21:09), no local commits. The 248 clone `~/OBS-RUST` has a
  deviating submodule pointer `plugins/obs-browser` (left unchanged).
- **Only at Patrick's instruction — no automatic checks, no helper scripts**: the daily Hermes
  cron created earlier that day (`62cae209496b`, 09:20) was removed on his instruction ("I tell
  you when to check — not here and not on the 248"), and the helper scripts made for it (check +
  install on this Mac, build/smoke-test scripts on evo-x2) too, on "no helper scripts either —
  your interpretations create clutter". Nothing checks or changes anything automatically on
  either of his machines. Check/update only when he says so, with plain commands: (1) per
  checkout `git fetch origin && git rebase --autostash origin/master` (this Mac
  `Timbre/OBS-Stusio-RUST`; 248: `~/OBS-RUST` and `~/Projecten/Timbre/OBS-Stusio-RUST`), (2)
  newest stable release via `gh release list -R obs-rust/obs-studio`, (3) on a new release: fetch
  the DMG from the release, verify SHA256 against `SHA256SUMS`, `codesign --verify --deep --strict`
  + `spctl --assess`, keep the old app in `OBS-Stusio-RUST/.install/` and put the new one in
  `/Applications`.

## 14. 2026-12-30 — PR #8185 tested on a real Mac (obs-rust/obs-studio, CoreAudio monitoring)

- **Reason**: audit letter #7999 lists all kinds of macOS problems; the only open PR touching
  macOS code = **#8185** (`fix(audio-monitoring): snapshot monitoring device IDs and retry stale
  starts`, Fixes #8045, head `877a7f9dddd`, branch by Garuda2703). The author had only Windows
  verification; "Native macOS/CoreAudio runtime" was explicitly open.
- **Setup**: separate worktree `Timbre/OBS-pr8185` (from `pr-8185`, shallow-fetched up to merge-base
  `7cd62f86055`), not in the main clone `OBS-Stusio-RUST`. `SOLDR_LINKER=default` needed for the
  link of `obs-graphics-opengl` (see §12).
- **Result (macOS 27.3.1, arm64, soldr 0.9.69, nightly-2026-11-13)**:
  - `soldr cargo test --workspace --locked --no-fail-fast` → **15216 passed, 0 failed, 8 ignored** (exit 0)
  - `audio_monitoring::` with `--all-features` → **537 passed, 0 failed** (10871 filtered out; the
    difference with 541 on Windows = 4 `#![cfg(windows)]` parity files)
  - `obs_core::audio_monitoring_device` → **17 passed, 0 failed**
  - `soldr cargo clippy -p obs-audio-monitoring --all-features --all-targets -- -D warnings` → clean
  - Including: the new CoreAudio fake-host tests (34) + C-oracle parity (2), compiled/linked with
    Apple clang on arm64.
- **Not possible on this Mac**: the real CoreAudio runtime (a full `macos-ci` hybrid libobs/OBS
  build needs Xcode.app + cmocka + obs-deps; only Command Line Tools present; the macos preset
  uses the Xcode generator) and with it the Tier 2 cmocka suite.
- **PR comment POSTED** (2026-12-30, after Patrick's "go", account `amsterdamboomer`):
  https://github.com/obs-rust/obs-studio/pull/8185#issuecomment-8218501397 — text in
  `docs/obs-rust-pr8185-comment-draft.md`.
- **Kept**: worktree `OBS-pr8185` (5.7 GB incl. `target/`) stays for possible follow-up (e.g.
  installing Xcode); remove with `git worktree remove OBS-pr8185 --force` from `OBS-Stusio-RUST`.
- **Mac 248**: deliberately nothing done (Patrick: not yet).

### 14a. 2026-12-30 — soldr 0.9.69 → 0.9.70 + retest PR #8185

- **Upgrade**: `uv tool install "soldr==0.9.70"` (was installed via uv-tool, pin `==0.9.69`;
  wheel from PyPI). Roll back: `uv tool install "soldr==0.9.69"`. Old broker (0.9.69) stopped with
  `soldr broker stop`; 0.9.70 runs since. Reason: all obs-studio workflows pin setup-soldr with
  soldr **0.9.70** (a.o. PR #7759); our local build was one version behind.
- **Retest #8185** (`OBS-pr8185`, `SOLDR_LINKER=default`):
  - run 1: 15214 passed, **1 failed**, 8 ignored → `obs-preflight` test
    `cli_returns_a_stdout_error_when_the_consumer_closes_early` (preflight.rs:530,
    `assert!(!output.status.success())`)
  - **flake**: alone 5/5 green, run 2 of the workspace **15216 passed, 0 failed, 8 ignored**
    (identical to soldr 0.9.69). Cause pattern: the test spawns the CLI and only then drops
    stdout; under parallel load the child may have written before the drop → exit 0. Not related
    to soldr 0.9.70; not reported on GitHub.
  - `audio_monitoring::` --all-features → 537 passed; `obs_core::audio_monitoring_device` → 17
    passed; clippy `obs-audio-monitoring` → clean.
- **Comment posted** (2026-12-30): retest with soldr 0.9.70 + flake report →
  https://github.com/obs-rust/obs-studio/pull/8185#issuecomment-8218882438
- **soldr/kernal-api PRs**: current open PRs (#5910, #5909, #784, #814) are CI/Linux — no Mac test
  value. Mac-relevant to test some day: kernal-api #796 (NormalizedPath macOS case-folding +
  dylint), kernal-api #786 (webview macOS), soldr #4291 (Darwin ASan deadlock), #5306 (ld deployment
  target), #5158 (install_name_tool/otool).

## 15. 2027-01-01 — beta `1.1.3-beta.20261231` tested on M5 Max + 248 (next to stable 1.1.2)

- **Reason**: Patrick: "obs-rust posted changes on github — OBS-Studio-Rust must be tested with
  them on the 248 and here; are we okay with the changes and can we give feedback?" The session's
  workspace was a different project folder; Patrick granted write access to this project (see
  AGENTS.md) and chose: **1a** continue here, **2a** beta next to stable, **3a** source checkouts
  stay on `ede2ee0`.
- **What was posted**: pre-release `obs-studio-rust-v1.1.3-beta.20261231` (31 Dec 18:21 UTC,
  commit `e3659d6796`), the third daily beta (27/30/31 Dec); stable stayed v1.1.2. **288 commits
  since v1.1.2** (144 fixes, 39 features/ports); master meanwhile 33 commits further (GPU-encode
  ports #7707, encoder owner #7706, update-thread fix #8391 — not in the beta). PR #8185: no
  reaction to our comments of 30 Dec (head `877a7f9dd`, `CHANGES_REQUESTED`). Release notes
  without a changelog; the beta is not certified (the in-app updater does not offer it).
- **Relevant to our recording chain** (Zoom → Timbre): #8131 (`coreaudio_stop()` now really stops
  the unit on a device change, `legacy_audioqueue` wired up, HAL monitoring channels), #8127
  (CoreAudio RT-ring timestamps per chunk), the recording path (ffmpeg-mux to Rust #7969, "keep
  the end of a recording" #8008, MP4/MOV boxes #7967/#8058, hybrid MP4 #8128/#8202, audio timing
  #8176/#8191/#8194/#8297, resampler on layout reset #8205, canvas colours #8291), OpenGL port +
  six fixes, settings pages built lazily (#7797). **CI**: since #8395 (1 Jan) macOS/Windows jobs
  run only in the nightly and for releases; the macOS app build broke twice on master (#8263:
  28 Dec 21:05 → 29 Dec ~14:00; #8325: 29 Dec → 30 Dec 00:23), both from a GCC/clang difference no
  PR check sees (#8326 open).
- **Artifact**: `OBS-Studio-Rust-1.1.3-beta.20261231-macos-arm64.dmg`, 233,222,162 B, SHA256
  `280b5dabee5d4dbf1a1381ef8a8b7126b5aea3e69893e408084acfa9021c180e` (equal to `SHA256SUMS`,
  verified on both Macs). Developer ID Zachary Vorhies (NCFFSNX26D), `codesign --verify --deep
  --strict` OK, Gatekeeper `accepted — Notarized Developer ID`, ticket stapled to the DMG; bundle
  1.1.3 / 2026.12.31, same bundle id as stable (permissions and config are shared); log header
  `OBS-Studio-Rust 1.1.3-beta.20261231 (based on OBS 33.0.0-beta6-5267-ge3659d679 (mac))`.
- **Setup**: on both Macs first a config backup (`~/Library/Application Support/obs-studio-rust.bak-20260101-pre-beta`,
  outside the project folder because `obs-websocket/config.json` holds the password), then the
  beta as `/Applications/OBS-Studio-Rust-Beta.app` **next to** stable. Tests via obs-websocket v5
  (port 4455; client `obsws-python` temporarily via `uv run --with`, nothing installed
  permanently; on the 248 through an SSH tunnel so the password never left that machine).
  Measurement: soft 440 Hz tone (−57 dBFS) through system audio, `Mic/Aux` muted during the
  measurement so only `sck_audio_capture` remains; recording folder temporarily via
  `SetRecordDirectory`. Stable 1.1.2 was included as an A/B baseline on both Macs. Afterwards:
  apps closed cleanly and the config restored from the backup (`diff -rq`: identical).
- **Results M5 Max (macOS 27.3.1, profile `Naamloos`: Simple, mkv, 30 fps)**

  | Recording (beta) | Wall clock | File | Video frames | Audio | Decode |
  |---|---|---|---|---|---|
  | mkv 30 s | 30.34 s | 30.133 s | 904 | 30.08 s (1412 packets) | error-free |
  | mkv 3 s | 3.19 s | 3.133 s | 94 | 3.05 s | error-free |
  | hybrid_mov 10 s | 10.16 s | 10.067 s (`ftyp wide mdat moov`) | 302 | 10.00 s | error-free |
  | mkv 20 s, system audio only | 20.17 s | 20.100 s | 603 | 19.99 s (939 packets) | error-free |

  - System-audio path: tone in **20/20 s at −57.2 dB** (unity gain). Stable 1.1.2, same
    measurement: 20.100 s, 603/939, **20/20 s at −57.2 dB** — identical.
  - Also: real picture (YAVG 203/212/72), 30.0 fps, 0 skipped frames (1962 rendered / 609 output),
    CPU ±6%, 287 MB; the Timbre extraction (`-vn -ar 16000 -ac 1 -c:a pcm_s16le`) yields a 30.08 s
    WAV with the tone in it. Decoded audio ends 50–110 ms (2–3 video frames) before the last frame in
    every file; stable 1.1.2 shows the same offset for the same 20 s recording (112 ms on both) —
    existing behaviour. (An earlier version of this line said "within ~20 ms", based on packets × 1024
    samples; that undercounts the final partial AAC packet.)
  - Startup: all four macOS permissions `granted` (taken over from stable), the same six `Failed`
    lines as the 1.1.2 log of 27 Dec (aja/decklink/nl-NL — no regression); shutdown `Number of
    memory leaks: 0`.
  - The Settings dialog opens and clicking all nine categories does not crash; whether the lazily
    built pages (Audio/Output/Advanced/Stream) render correctly was **not** checked visually.
- **Results 248 (macOS 27.2.1)**: scenes "1 Scherm" (active) / "2 Scherm + camera" / "3 Camera" /
  "4 Jitsi venster". Copy of the VideoFlow profile `Jitsi` (Simple, hybrid_mov, `RecTracks=2`, test
  copy `ZCodeBetaTest`): `.mov` 15.43 s, `ftyp mdat moov`, 463 frames, 721 packets, **one** audio
  track (Simple mixes everything into track 1; `RecTracks` only applies in Advanced), tone
  continuous at −63.5 dB (15/15 s). Profile `Naamloos` (mkv, 1 track): 20.30 s, 609 frames, 951
  packets, tone continuous at −59.2 dB (19/19 s). Stable 1.1.2 there: 12.50 s, 375 frames, tone
  −63.5 dB continuous. Startup also `granted`, 0 leaks. Stable on the 248 encodes with **x264**
  (that profile's setting), not VideoToolbox.
- **Findings**
  1. **No regression found.** Recordings, the system-audio path, hybrid_mov and shutdown behave in
     the beta the same as in 1.1.2, on both Macs.
  2. **`SetRecordDirectory` is written persistently to the profile** (`SimpleOutput.FilePath` and
     `AdvOut.RecFilePath`), in 1.1.2 and in the beta; the protocol promises nothing else ("Sets
     the current directory that the record output writes files to"). Rule for us: restore the path
     or the config after every automated recording — otherwise stable records to a temporary
     folder the next time.
  3. **Start burst on the 248 (pre-existing, also in 1.1.2)**: in the first second of every
     recording a broadband peak of −17 dB between 0.2 and 1.1 s in the system audio. Not from
     `Desktop Audio` (present with that source muted too), so via `sck_audio_capture`; cause
     unknown; absent on the M5 Max. Candidate for own research or an upstream issue (search for
     duplicates first).
  4. **Measurement pitfall**: the first tone was at −41 dBFS and measured −22 dB in the band — that
     was the microphone picking up the speakers (system volume 100%) while Patrick muted the
     sound. Only with `Mic/Aux` muted and a −57 dBFS tone is the system-audio path measured
     cleanly.
  5. Stable 1.1.2 shows a **modal "critical alert"** for a non-existing recording folder ("The
     configured Recording Path could not be opened…", button OK); that dialog also blocks quitting
     via AppleScript.
  6. On the 248, "Desktop Audio" (`coreaudio_output_capture` → `BlackHole16ch_UID`) is **unmuted**
     again since 4 Nov (it was deliberately muted then because BlackHole is fed nothing).
- **Verdict**: okay with the direction of the changes; the beta may stay next to stable to
  practise with, but is not yet a replacement for stable (pre-release, large changes to the
  recording path in six days, thin macOS coverage in CI).
- **Not done**: visual check of the settings pages, recordings longer than 30 s, a real Zoom
  session, AirPods device switch (#8131), updating the source checkouts (3a).
- **Feedback POSTED** (2027-01-01 12:50 CET, after Patrick's "go", account `amsterdamboomer`):
  https://github.com/obs-rust/obs-studio/issues/8326#issuecomment-8280341935 — a factual
  verification of the beta on two Macs as a comment on #8326 (macOS CI coverage); text in
  `docs/obs-rust-beta-20261231-feedback-draft-EN.md`. One number was corrected before posting:
  decoded audio ends 50–110 ms before the last frame (see above). The start burst on the 248 is only
  offered in the comment as a possible issue; **no** issue opened (waiting for Patrick).
- **Roll back**: delete `/Applications/OBS-Studio-Rust-Beta.app` (both Macs). The config is already
  restored; the backup folder `obs-studio-rust.bak-20260101-pre-beta` stays as the rollback and
  the test logs are in `obs-studio-rust.post-beta-test-20260101/logs/` (both Macs, outside the
  project).
