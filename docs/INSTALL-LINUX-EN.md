# MyVideo on Linux — installation (phase A, session 4)

English version; `INSTALL-LINUX.md` (Dutch) is leading.

MyVideo runs on Linux as a native app (Rust/egui + ffmpeg subprocess +
optional Python sidecar). Target distros: **Ubuntu 22.04+**, **Debian 12+**,
**Arch Linux** — on **x86_64 and aarch64**. For macOS (Apple Silicon) see
`README.md`. There is deliberately no Intel-Mac path (session-4 decision;
the ASR stack no longer ships macOS-x86 wheels).

Two ways to run:

1. **From source** (developers / first proof it works).
2. **AppImage** (the install package; same host packages required).

## 1. System packages (build + run)

### Ubuntu / Debian

```bash
sudo apt update
sudo apt install build-essential pkg-config libasound2-dev ffmpeg git curl
```

The apt `rustc` is too old (MyVideo requires Rust ≥ 1.85) — use rustup:

```bash
curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs -o rustup-init.sh
sh rustup-init.sh -y --default-toolchain stable
source "$HOME/.cargo/env"
```

### Arch Linux

```bash
sudo pacman -S --needed base-devel pkgconf alsa-lib ffmpeg rust git curl
```

(`rust` via pacman is recent enough; rustup works too.)

Builds run through **soldr** (`soldr cargo …` instead of bare `cargo`); install it with uv:

```bash
curl -LsSf https://astral.sh/uv/install.sh | sh
uv tool install 'soldr==0.9.69'
```

### Graphical runtime libraries

The app uses both X11 and Wayland out of the box (eframe). Regular desktop
installs (GNOME/KDE) already have these; at minimum:

- **X11 session**: `libxkbcommon-x11-0`, `libx11-6`, `libxcb1` (Ubuntu) /
  `libxkbcommon-x11`, `libx11`, `libxcb` (Arch)
- **Wayland session**: `libwayland-client0`, `libxkbcommon0` (Ubuntu) /
  `wayland`, `libxkbcommon` (Arch)

File dialogs go through **xdg-desktop-portal** — present by default on
GNOME/KDE (`xdg-desktop-portal-gnome`/`-kde`); on wlroots compositors
install `xdg-desktop-portal-wlr` + `xdg-desktop-portal-gtk`.

## 2. Build and run

```bash
git clone https://github.com/amsterdamboomer/Timbre.git Timbre && cd Timbre   # or your existing checkout
soldr cargo run --release
```

Quality gates: `soldr cargo fmt && soldr cargo clippy --workspace --all-targets -- -D warnings && soldr cargo test --workspace`
(the fixture acceptance tests skip cleanly without `fixtures/`; the fixture
script itself is macOS-only because of `say`).

## 3. Generating subtitles (sidecar, optional)

```bash
cd sidecar && ./setup.sh
```

Needs `uv` (the script prints a hint when it is missing — via the package
manager or the official installer,
<https://docs.astral.sh/uv/getting-started/installation/>). The pinned
stack (whisperx 3.3.1 + torch 2.6.0) ships official Linux wheels for
x86_64 and aarch64; if the full install fails, setup.sh automatically
falls back to faster-whisper (ASR without diarization).

Diarization: HF token + model licenses — see README §"Model & Hugging Face
setup" (same steps as macOS).

Logs on Linux: `~/.local/share/MyVideo/logs/` (XDG).

## 4. Building the AppImage (the install package)

```bash
./scripts/make_appimage.sh          # on the Linux machine itself
```

Output: `dist/MyVideo-<arch>.AppImage`. Run it:

```bash
chmod +x dist/MyVideo-*.AppImage
./dist/MyVideo-*.AppImage
```

- On distros without FUSE (e.g. minimal Arch): run with
  `--appimage-extract-and-run` or install `libfuse2`.
- **Deliberately not hermetic**: the AppImage carries the app only
  (binary + icon + .desktop). The host provides `ffmpeg`/`ffprobe`, the
  X11/Wayland libraries and audio (ALSA/PipeWire) — the same packages as
  §1 (minus build-only deps).
- **Generate inside the AppImage**: set ⚙ Settings → **Sidecar folder** to
  the directory containing `sidecar/transcribe.py` (e.g. your checkout
  after §3). The worker restarts immediately; the setting persists.

## 5. Known limitations (phase A)

- `MYVIDEO_HWACCEL=1` (VideoToolbox) is macOS-only; Linux decodes on CPU
  with a log warning.
- The acceptance fixture (`scripts/make_fixture.sh`) is macOS-only (`say`);
  the committed `fixtures/` are plain files, so tests do run on Linux.
- Diarization on Linux has not been verified live by us yet — the first
  real run is the proof (fallback labels always exist).

## 6. Troubleshooting

- **"could not find ffmpeg"** — install ffmpeg (§1); the app searches
  `PATH`.
- **No sound** — without a playable audio output the player falls back to
  a wall clock; check `pactl info` / PipeWire.
- **File dialogs do nothing** — xdg-desktop-portal is missing or not
  starting (§1, last bullet); log: `~/.local/share/MyVideo/logs/`.
- **No diarization / 401** — same HF steps as macOS (README).
