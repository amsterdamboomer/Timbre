# Feedback on beta `1.1.3-beta.20261231` — POSTED 2027-01-01

English variant of `docs/obs-rust-beta-20261231-feedback-draft.md` (the Dutch version is leading).
Status: **posted** on 2027-01-01 at 12:50 CET under GitHub account `amsterdamboomer`, after Patrick's
"go": https://github.com/obs-rust/obs-studio/issues/8326#issuecomment-8280341935
(comment on #8326, read back and intact). The text below the rule is what was posted; the context
and choices are above it. Roll back: edit or delete the comment on GitHub — only on Patrick's
instruction (rule 5).

## What, where and why

- **Subject**: pre-release
  https://github.com/obs-rust/obs-studio/releases/tag/obs-studio-rust-v1.1.3-beta.20261231
  (commit `e3659d6796`), tested on 2027-01-01 on two Apple Silicon Macs next to stable 1.1.2.
  All measurements and findings: `docs/obs-rust-tracking.md` §15 (EN: `obs-rust-tracking-EN.md`).
- **Proposed placement**: a comment on **#8326**
  (https://github.com/obs-rust/obs-studio/issues/8326 — "no PR check runs the clang conversion
  replay, so a PR can break the macOS app build"). Since #8395 the macOS jobs run only in the
  nightly and for releases; a verification on real Macs is exactly the missing signal there and
  fits that thread. Alternative: as a comment on the release page in the web UI (release comments
  cannot be read or posted through the API; Patrick would have to paste it).
- **What the comment says**: the facts of the test (two machines, which build, which sources, which
  recordings, measurements), what was **not** tested, and two observations that exist in 1.1.2 too
  (not regressions of this beta). No request, no verdict on the changes as a whole.
- **Optional, separate issue**: the start burst on the 248 (a -17 dB peak at 0.2–1.1 s in
  `sck_audio_capture`, only on macOS 27.2.1). Search for duplicates first
  (`gh issue list -R obs-rust/obs-studio --search "sck_audio_capture burst" --state all`); open an
  issue only if Patrick wants that. The comment only offers it.
- **Assumption to check before posting**: the machine description of the 248 ("MacBook Pro, Apple
  M5, 24 GB"). The M5 Max is taken from its log (`Mac17,6`, 18 cores, 128 GB).
- **Not in the comment**: local paths, user names, the websocket password, IP addresses, our own
  use (sensitive client and project work stays out of view; "a video-conference recording workflow"
  is enough).

---

Context: since macOS and Windows jobs run in the nightly and for releases only (#8395), a note on how the daily beta behaves on real Macs may be useful here. This is not about the conversion replay itself.

Native macOS verification of the daily beta `obs-studio-rust-v1.1.3-beta.20261231` (`e3659d6796`, `OBS-Studio-Rust-1.1.3-beta.20261231-macos-arm64.dmg`: SHA256 matches `SHA256SUMS`, notarized, Developer ID NCFFSNX26D) on two Apple Silicon machines, each installed next to stable 1.1.2:

- MacBook Pro, Apple M5 Max, 128 GB, macOS 27.3.1
- MacBook Pro, Apple M5, 24 GB, macOS 27.2.1

Both report `OBS-Studio-Rust 1.1.3-beta.20261231 (based on OBS 33.0.0-beta6-5267-ge3659d679 (mac))`.

**Setup.** Scene with `display_capture` + `sck_audio_capture` (`type: 0`) + `coreaudio_input_capture`; Simple output, 1920x1080 at 30 fps; recordings started and stopped over obs-websocket v5. For the system-audio measurement the microphone source was muted and a -57 dBFS 440 Hz sine was played through the system output, so the track carries only `sck_audio_capture`.

**Recordings on the beta (M5 Max):**

| Recording | Wall clock | Video | Audio | Decode |
|---|---|---|---|---|
| mkv, 30 s | 30.34 s | 904 frames / 30.133 s | AAC 48 kHz stereo, 30.08 s | no errors |
| mkv, 3 s | 3.19 s | 94 frames / 3.133 s | 3.05 s | no errors |
| hybrid_mov, 10 s | 10.16 s | 302 frames / 10.067 s | 10.00 s | no errors; `ftyp wide mdat moov` |
| mkv, 20 s, system audio only | 20.17 s | 603 frames / 20.100 s | 19.99 s (939 packets) | no errors |

- Decoded audio ends 50–110 ms (2–3 video frames) before the last video frame in each file. Stable 1.1.2 shows the same offset for the same recording (20 s: 112 ms on both), so it is not new in the beta.
- System-audio path: the tone is present in 20/20 one-second windows at -57.2 dB, on both the beta and stable 1.1.2 (same measurement, same 603/939 packets) — no dropouts, unity gain.
- `GetStats` read after the 20 s recording: 30.0 fps active, 0 skipped frames (1962 rendered, 609 output since startup), CPU about 6%.
- Startup: all four macOS permissions granted on both machines; on the M5 Max the `Failed` lines are the same six as in the 1.1.2 log on that machine (the aja and decklink modules, which have no hardware here, and three missing nl-NL texts); shutdown prints `Number of memory leaks: 0`.

**Second machine (M5, macOS 27.2.1):** hybrid_mov 15 s (463 frames / 15.43 s, `ftyp mdat moov`, one audio track as expected for Simple output) and mkv 20 s (609 frames / 20.30 s); tone continuous in 15/15 and 19/19 windows, same as stable 1.1.2 there.

**Not verified:** the UI beyond opening the Settings dialog and clicking its categories (the lazily built Audio, Output, Advanced and Stream pages), recordings longer than 30 s, a real conference session, and a capture-device change (#8131).

**Two observations, both present in 1.1.2 as well, so not regressions of this beta:**

- `SetRecordDirectory` writes the path to the profile (`SimpleOutput.FilePath` and `AdvOut.RecFilePath`), so it survives a restart.
- On the macOS 27.2.1 machine every recording starts with a broadband burst in the system-audio path: it rises from 0.2 s, peaks at about -17 dB around 0.4 s and decays by about 1.1 s. It is still there with the `coreaudio_output_capture` source muted and the mic muted, so it comes through `sck_audio_capture`. It is absent on the macOS 27.3.1 machine with the same build and an equivalent scene (display capture, `sck_audio_capture`, microphone). I have not isolated the cause; I can open an issue with the recordings and logs if that is useful.

I can run the same set on future betas if that helps cover the macOS side.
