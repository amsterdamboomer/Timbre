# MyVideo — a video player with speaker-labeled subtitles

A native desktop app (Rust + egui) for **macOS (Apple Silicon)** and
**Linux** (Ubuntu/Debian/Arch, x86_64 + aarch64) that plays videos with
subtitles in which **every cue is prefixed with the speaker's name** —
`[Jan]: Welcome back to the show.` — colored per speaker. It can also
**generate** those subtitles automatically from any video/audio file using
local speech recognition (WhisperX: ASR + speaker diarization), let you
rename the speakers, and export to SRT/WebVTT/ASS.

Everything runs locally. The only network traffic is the one-time model
download you trigger yourself by running a transcription.

Prebuilt builds are on the [releases page](https://github.com/amsterdamboomer/Timbre/releases);
what changed in each version is listed in [CHANGELOG.md](CHANGELOG.md).

## Platform support

| Platform | Status |
|---|---|
| **macOS (Apple Silicon)** | ✅ supported & tested |
| **Linux** (Ubuntu/Debian/Arch, x86_64 + aarch64) | ✅ supported |
| **Windows** | ❌ **not supported** — not built, not tested, no instructions. We don't support Winblows 🙂 |
| **Intel Mac** | ❌ not supported (the ASR stack has no macOS-x86 wheels) |

Check your machine before building:

```bash
./scripts/doctor.sh            # verifies soldr, ffmpeg/ffprobe, uv — with install hints
```

## Features

- **Playback** (FR-1): mp4/mov/mkv/webm/avi + mp3/wav/m4a; play/pause, scrub,
  ±5 s / ±10 s (arrows / J,L), speed 0.25×–4×, volume/mute, fullscreen,
  resume-last-position.
- **Subtitles** (FR-2): load SRT/WebVTT/ASS via file picker or drag-and-drop;
  same-named files next to the video auto-load; on/off toggle; millisecond
  offset (±50 ms nudges on `S`/`D`) persisted per video.
- **Speaker display** (FR-3): configurable prefix pattern (`{name}: ` or
  `[{name}]: `), a distinct accessible color per speaker, a color legend over
  the video; ASS styles override app colors when present.
- **Generation** (FR-4): one click extracts audio (ffmpeg, QDN-pipeline
  flags), runs the Python sidecar (WhisperX or faster-whisper), shows live
  progress with cancel, and opens an editable cue list where speakers are
  renamed in place. Sequential job queue for multiple files.
- **Export** (FR-5): SRT/VTT with prefixed text; ASS with one style row per
  speaker (distinct colors, QDN geometry: 5.5 %-of-height font).
- **Editor + project state** (AC-5/6): renames and offsets persist to
  `<video>.myvideo.json` next to the media file.

## Install (prerequisites)

macOS (Apple Silicon) with Homebrew:

```bash
./scripts/doctor.sh            # preflight: checks everything below, with hints
brew install ffmpeg            # ffmpeg/ffprobe (playback, audio extraction, rendering)
brew install uv               # sidecar setup (Python 3.11 venv); also installs soldr
uv tool install 'soldr==0.9.69'   # build front end; the Rust toolchain is pinned in rust-toolchain.toml
```

Linux (Ubuntu/Debian/Arch): see **[docs/INSTALL-LINUX.md](docs/INSTALL-LINUX.md)**
for the per-distro package list, rustup setup, and the AppImage
(`scripts/make_appimage.sh`). Prebuilt AppImages on the releases page are built on
Ubuntu 26.04 and need glibc 2.43 or newer; on an older distribution, build from source.

## Build & run

```bash
cd Timbre                     # your checkout of this repository
soldr run --release
```

Every Rust command goes through `soldr` (`soldr build`, `soldr clippy`, `soldr fmt`,
`soldr run`; see the note on tests below). The Rust toolchain is pinned to
`nightly-2026-11-13` in `rust-toolchain.toml` (the minimum supported Rust version, 1.100,
is declared as `rust-version` in `Cargo.toml`), and `soldr toolchain ensure` installs the
pinned toolchain when it is missing. The
repository follows the Forge CI build policy for soldr users: the shipped targets and
lint steps, the fleet toolchain declaration and the canonical dev profile are declared
in `Cargo.toml`.

First launch shows a drop target — drop a video on it or use **Open…**.

Quality gates (kept green in CI-style runs):

```bash
soldr fmt
soldr clippy --workspace --all-targets -- -D warnings
soldr cargo test --workspace      # the test suite (soldr's own `test` verb is a different flow, see note)
```

Note on tests: `soldr test` is soldr's own ci-test flow, not the test suite, and it is
not green on this repository yet (with soldr 0.9.70 it stops at `cargo-deny-bans`, which
rejects the duplicate crate versions in the dependency tree), so the suite itself runs
as `soldr cargo test`. `soldr lint` checks every declared target,
including the Linux one, which soldr can only prepare on a Linux host; on macOS run
`soldr clippy`.

Optional `.app` bundle + disk image (after `soldr build --release`):
`scripts/make_app_bundle.sh && scripts/make_dmg.sh` → `dist/Timbre.app`,
`dist/Timbre-<version>-<arch>.dmg` (unsigned; see Troubleshooting).

## Model & Hugging Face setup (speaker diarization)

1. `cd sidecar && ./setup.sh` — creates an isolated venv (Python 3.11 via
   uv) and installs the pinned stack (whisperx 3.3.1, torch 2.6.0). If the
   full install fails it falls back to faster-whisper only; the app then
   labels speakers via its built-in gap heuristic and says so in the run
   note.
2. **Diarization needs a Hugging Face token** because pyannote's models are
   gated: create a read token at <https://huggingface.co/settings/tokens>,
   accept the model licenses for
   [`pyannote/speaker-diarization-3.1`](https://huggingface.co/pyannote/speaker-diarization-3.1)
   (and `pyannote/segmentation-3.0`), then paste the token in
   **MyVideo → ⚙ Settings → Hugging Face token**. It is stored locally with
   0600 permissions and sent only to huggingface.co for the gated models.
3. On the first "Generate subtitles" run, the Whisper model downloads into
   `~/.cache/myvideo` (large-v3 ≈ 3 GB, choose `small`/`tiny` in Settings
   for less).

## Usage walkthrough

1. Open a video (drag-drop or **Open… → File…**).
2. If `movie.srt`/`.vtt`/`.ass` exists next to it, subtitles load
   automatically; otherwise **Load subs…** or drop a subtitle file on the
   window.
3. Play with **space**, scrub the bar, adjust speed/volume. Press **S**/**D**
   to nudge subtitle timing ∓50 ms; the offset is remembered per video.
4. **✨ Generate subtitles** transcribes the audio; the cue editor (E)
   opens. Rename `Speaker 1` → a real name (renames every cue, instantly).
   Export via **Export SRT/VTT/ASS**.

Keyboard: `space` play/pause · `←/→` ±5 s · `J/L` ±10 s · `K` play/pause ·
`S/D` offset ∓50 ms · `C` subtitles on/off · `E` cue editor · `F`
fullscreen.

## Acceptance fixture

```bash
scripts/make_fixture.sh        # ~1 min; needs macOS say + ffmpeg
soldr cargo test --workspace    # acceptance tests use the fixture when present
```

Creates `fixtures/fixture.mp4` (≈2 min, two alternating `say` voices) plus a
reference `fixture.srt` with `[Jan]:`/`[Marie]:` cues.

## Architecture (short version)

- `crates/player-core` — playback engine: ffmpeg subprocesses (rawvideo RGBA
  + s16le audio), cpal audio callback as the master clock, seek/speed via
  child respawn.
- `crates/subtitle` — SRT/VTT/ASS parse+serialize, speaker model, palette,
  offset utilities, gap-heuristic diarization fallback.
- `crates/media-tools` — ffprobe JSON + the 16 kHz mono extraction flags
  ported from the QDN publishing pipeline (see `docs/MIGRATION.md`).
- `crates/transcribe-bridge` — sidecar lifecycle + versioned JSON-lines
  protocol (`sidecar/PROTOCOL.md`).
- `crates/myvideo-app` — egui UI, settings, per-video project files,
  generation worker.
- `sidecar/` — Python venv (WhisperX/faster-whisper).

Decisions and alternatives: `docs/ADR-001-tech-stack.md`.
Everything reused from the old Electron pipeline: `docs/MIGRATION.md`.

## Troubleshooting

- **"could not find ffmpeg"** — macOS: `brew install ffmpeg`; Linux:
  `sudo apt install ffmpeg` / `sudo pacman -S ffmpeg`. The app also checks
  the Homebrew bin dirs (macOS) automatically.
- **Generate → "sidecar script not found / venv not found"** — run
  `sidecar/setup.sh` once; in an installed app (.app/AppImage), point
  ⚙ Settings → **Sidecar folder** at the checkout that has run it.
- **Generate → error mentioning torch/torchaudio** — the pinned combo is
  torch 2.6.0 + torchaudio 2.6.0 (whisperx 3.3.1 breaks on newer
  torchaudio). Re-run `sidecar/setup.sh`, which pins both.
- **Diarization says "401/gated model"** — accept the pyannote license on
  both gated models and paste a working HF token in Settings. Without it you
  still get subtitles with fallback speaker labels (the run note says so).
- **"MyVideo.app can't be opened" (unsigned bundle)** —
  `xattr -cr dist/MyVideo.app` or right-click → Open.
- **Logs** — macOS: `~/Library/Application Support/MyVideo/logs/`, Linux:
  `~/.local/share/MyVideo/logs/` (rotating; also mirrored to stderr with
  `RUST_LOG=debug`).
- **No audio device** (headless): playback falls back to a wall clock.

## Scope notes

Hardware decode by default (`MYVIDEO_HWACCEL=1` is opt-in and macOS-only —
Linux decodes on CPU) is out of scope for v1. **Code signing/notarization
is deliberately not planned** (decision 2026-10-26): the app and DMG stay
unsigned by design — no Apple Developer coupling. Platform targets are
macOS Apple Silicon + Linux (no Intel-Mac build — the ASR stack no longer
ships macOS-x86 wheels). See `docs/ASSUMPTIONS.md` for every recorded
assumption.

## Thanks

Thanks to tips from Zach Vorhies ([@zackees](https://github.com/zackees)), this is
an improved version! His advice — compile Rust with
[soldr](https://github.com/forge-ci/soldr) instead of plain cargo — is how Timbre
has been built since 0.2.1.

## License

Apache License 2.0 — see [LICENSE](LICENSE) and [NOTICE](NOTICE).

© 2026 Patrick Bömer (Brainfusion). Attribution: amsterdamboomer on
[GitHub](https://github.com/amsterdamboomer) / [brainfusion.nl](https://brainfusion.nl).
If you modify Timbre, keep the LICENSE/NOTICE intact and mark your changes
(Apache-2.0 §4b).

Commercial use is allowed by Apache-2.0. We *ask* (do not require) commercial
users to get in touch so we can be involved — see
[COMMERCIAL.md](COMMERCIAL.md); that request is not a license condition.

Name & branding: the Apache-2.0 license grants no trademark rights
(§6). See [TRADEMARK.md](TRADEMARK.md): derivates keep the name **Timbre**,
credit amsterdamboomer / brainfusion.nl, and — if distributed — publish the
modified source as a public fork under the same name with a link to upstream.
