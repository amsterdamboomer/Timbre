# MyVideo op Linux — installatie (fase A, sessie 4)

Nederlands is leidend; Engelse variant: `INSTALL-LINUX-EN.md`.

MyVideo draait op Linux als native app (Rust/egui + ffmpeg-subprocess +
optionele Python-sidecar). Geteste doelen: **Ubuntu 22.04+**, **Debian 12+**,
**Arch Linux** — op **x86_64 én aarch64**. macOS (Apple Silicon) zie
`README.md`. Er is bewust géén Intel-Mac-pad (besluit sessie 4; de
ASR-stack heeft geen macOS-x86-wheels meer).

Twee manieren om te draaien:

1. **Vanaf source** (ontwikkelaars / eerste keer bewezen werken).
2. **AppImage** (het installatie-package; zelfde host-pakketten nodig).

## 1. Systeempakketten (build + run)

### Ubuntu / Debian

```bash
sudo apt update
sudo apt install build-essential pkg-config libasound2-dev ffmpeg git curl
```

`rustc` uit apt is te oud (MyVideo vraagt Rust ≥ 1.85) — gebruik rustup:

```bash
curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs -o rustup-init.sh
sh rustup-init.sh -y --default-toolchain stable
source "$HOME/.cargo/env"
```

### Arch Linux

```bash
sudo pacman -S --needed base-devel pkgconf alsa-lib ffmpeg rust git curl
```

(`rust` via pacman is recent genoeg; rustup mag ook.)

Builds lopen via **soldr** (`soldr cargo …` in plaats van kale `cargo`); installeer het met uv:

```bash
curl -LsSf https://astral.sh/uv/install.sh | sh
uv tool install 'soldr==0.9.69'
```

### Grafische runtime-bibliotheken

De app gebruikt standaard X11 én Wayland (eframe). Op gewone desktop-
installaties (GNOME/KDE) is dit al aanwezig; minimaal:

- **X11-sessie**: `libxkbcommon-x11-0`, `libx11-6`, `libxcb1` (Ubuntu) /
  `libxkbcommon-x11`, `libx11`, `libxcb` (Arch)
- **Wayland-sessie**: `libwayland-client0`, `libxkbcommon0` (Ubuntu) /
  `wayland`, `libxkbcommon` (Arch)

Bestandsdialogen lopen via **xdg-desktop-portal** — op GNOME/KDE standaard
aanwezig (`xdg-desktop-portal-gnome`/`-kde`); op wlroots-compositors
installeer `xdg-desktop-portal-wlr` + `xdg-desktop-portal-gtk`.

## 2. Bouwen en starten

```bash
git clone https://github.com/amsterdamboomer/Timbre.git Timbre && cd Timbre   # of de bestaande checkout
soldr cargo run --release
```

Kwaliteitspoorten: `soldr cargo fmt && soldr cargo clippy --workspace --all-targets -- -D warnings && soldr cargo test --workspace`
(de fixture-acceptatietests skippen netjes zonder `fixtures/`; het
fixture-script zelf is macOS-only vanwege `say`).

## 3. Ondertitels genereren (sidecar, optioneel)

```bash
cd sidecar && ./setup.sh
```

Heeft `uv` nodig (zie de hint die het script geeft bij ontbreken — via de
pakketbeheerder of het officiële installatiescript,
<https://docs.astral.sh/uv/getting-started/installation/>). De gepinde
stack (whisperx 3.3.1 + torch 2.6.0) heeft officiële Linux-wheels voor
x86_64 en aarch64; faalt de full-install, dan valt setup.sh automatisch
terug op faster-whisper (ASR zonder diarization).

Diarization: HF-token + model-licenties — zie README §"Model & Hugging Face
setup" (zelfde stappen als macOS).

Logs op Linux: `~/.local/share/MyVideo/logs/` (XDG).

## 4. AppImage bouwen (het installatie-package)

```bash
./scripts/make_appimage.sh          # op de Linux-machine zelf
```

Output: `dist/MyVideo-<arch>.AppImage`. Starten:

```bash
chmod +x dist/MyVideo-*.AppImage
./dist/MyVideo-*.AppImage
```

- Op distro's zonder FUSE (bv. minimale Arch): draai met
  `--appimage-extract-and-run` of installeer `libfuse2`.
- **Niet-hermetisch (bewust)**: de AppImage bevat alleen de app (binair +
  icoon + .desktop). De host levert `ffmpeg`/`ffprobe`, de X11/Wayland-
  bibliotheken en audio (ALSA/PipeWire) — dat zijn dezelfde pakketten als
  in §1 (zonder de build-only-deps).
- **Generate in de AppImage**: stel in ⚙ Settings → **Sidecar folder** de
  map in die `sidecar/transcribe.py` bevat (bijv. je checkout waar §3
  is gedraaid). De worker herstart direct; de instelling blijft bewaard.

## 5. Bekende beperkingen (fase A)

- `MYVIDEO_HWACCEL=1` (VideoToolbox) werkt alleen op macOS; op Linux wordt
  CPU-gedecodeerd met een waarschuwing in het log.
- Het acceptatie-fixture (`scripts/make_fixture.sh`) is macOS-only (`say`);
  de meegeleverde `fixtures/` zijn gewone bestanden, dus de tests draaien
  wel op Linux.
- Diarization op Linux is niet eerder live geverifieerd door ons — de
  eerste echte run is het bewijs (fallback-labels bestaan altijd).

## 6. Probleemoplossing

- **"could not find ffmpeg"** — installeer ffmpeg (§1); de app zoekt op
  `PATH`.
- **Geen geluid** — zonder audiospeelbare uitgang valt de speler terug op
  een wandklok; check `pactl info` / PipeWire.
- **Bestandsdialogen doen niets** — xdg-desktop-portal ontbreekt of start
  niet (§1, laatste bullet); log: `~/.local/share/MyVideo/logs/`.
- **Geen diarization / 401** — zelfde HF-stappen als macOS (README).
