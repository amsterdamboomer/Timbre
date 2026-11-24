# Handover — MyVideo/Timbre → evo-x2

**Doel**: de repo op evo-x2 (`patrick@100.64.0.6` / `~/MyVideo/`) verder afwerken
met de lokale LLM via het PI-harnas. Dit document is de pick-up-instructie.

**Datum**: 2026-11-24 (v2; v1 stond op 2026-11-22 en was na een halve sessie
deels achterhaald — onder "Wat er sinds v1 gebeurd is" hieronder)
**Machine**: evo-x2 (GMKtec Strix Halo, `192.168.10.15` / `100.64.0.6`, x86_64,
Ubuntu 26.04, kernel 7.0.0-44, GNOME/Wayland met Xwayland)
**SSH**: `ssh evo-x2` (user `patrick`, identity `~/.ssh/id_ed25519_ser5` —
⚠️ evo accepteert `~/.ssh/id_ed25519` NIET)

---

## 1. Wat er sinds v1 (2026-11-22) gebeurd is

| Punt uit v1 | Stand van 24-11 |
|---|---|
| "Geen cargo/rustc op evo-x2" | ✅ Rustup-toolchain staat (`~/.cargo/bin`: cargo/rustc/clippy/rust-analyzer) |
| "`cyber-tiel-coder` NIET geïnstalleerd" | ✅ Gepulld + alias: `ollama cp hf.co/peculiar-ragdoll/Cyber-Tiel-Coder-35B-A3B-GGUF:latest cyber-tiel-coder:latest` (zelfde blob `3d3c416bc439`, 23 GB); geverifieerd via de OpenAI-compat-API (40 s cold load) |
| "GitHub-fetch faalt op evo-x2" | ✅ opgelost 24-11: credential in `~/.git-credentials` (600). Lezen gaat; **push gaf 403** — de token heeft op dit moment geen toegang tot de privé-repo (owner `amsterdamboomer` vs token-owner). **Push dus via de Mac (recept §4)** |
| AppImage kon niet gebouwd worden | ✅ `dist/Timbre-x86_64.AppImage` gebouwd (11 MB, x86_64, **échte Timbre-look**) + smoke-getest op de grafische sessie (wgpu-Vulkan op de Radeon 8060S, RADV/Mesa 26) |
| — | 🆕 4 klassen Linux-issues gefixt (zie sessienotitie `docs/sessies/2026-11-24.md`): twee clippy-1.99-lints, FFmpeg-9-opties weg (`-filter_complex_script`, `-vsync`), en de `text_edits_write_back`-regressie (bracketed-prefix-huisstijl wordt nu bewaard via `SubtitleDocument.loaded_bracketed`) |

Tussentijdse stand door eerdere sessie: **102 tests groen, clippy
`-D warnings` schoon**, release-build groen op Linux.

## 2. Wat er staat op evo-x2

- Repo `~/MyVideo/` = rsync-kopie van de Mac-repo (2026-11-22, `.git` incl.)
  + de Linux-fixes van 24-11. `main` is nu **~10 commits vóór `origin/main`**
  (exacte aantal checken met `git log origin/main..main` na een fetch op een
  machine mét netwerk-credentials).
- Toolchain: rustup/cargo (`~/.cargo/bin`), ffmpeg 9.0.1
  (`~/.hermes/tools/ffmpeg-9.0.1-linux-x64/bin/`), linuxdeploy in
  `target/appimage/` (door het script gedownload).
- Ollama draait (systemd, user `ollama`, `OLLAMA_KEEP_ALIVE=2m`); modellen:
  `cyber-tiel-coder:latest` (alias hf.co/peculiar-ragdoll/…, 23 GB),
  `gpt-oss:20b`, `qwen3.5:35b`, `nomic-embed-text`, cloud-modellen.
- PI-config `~/.pi/agent/models.json`: ollama-provider met `qwen3.5:35b` en
  `cyber-tiel-coder:latest` (ctx 131 072, reasoning, text+image) geregistreerd.
- ⚠️ evo-x2 draait al ollama met LLM's. **Geen `systemctl restart ollama` of
  eigen `ollama serve`** — alleen `ollama pull/list/run/cp`.

## 3. AppImage bouwen (herhaal-recept op evo-x2)

```bash
cd ~/MyVideo
cargo clippy --workspace --all-targets -- -D warnings   # groen vereist vóór elke commit
cargo test --workspace                                  # 102 groen (ffmpeg op PATH nodig)
./scripts/make_appimage.sh                              # → dist/Timbre-x86_64.AppImage
```
- Het icoon komt uit `branding/renders/timbre-icon.svg.png` (800→512, lanczos).
- Smoke-test (grafische sessie, Wayland/Xwayland van mutter):
```bash
env XDG_RUNTIME_DIR=/run/user/1000 \
    XAUTHORITY=/run/user/1000/.mutter-Xwaylandauth.* \
    WAYLAND_DISPLAY=wayland-0 DISPLAY=:0 \
    nohup ./dist/Timbre-x86_64.AppImage &
# log: ~/.local/share/MyVideo/logs/ ; stoppen: pkill -f usr/bin/timbre
```
- Publiceren = **AppImage als GitHub Release-asset (vanaf de Mac)**; `dist/`
  is gitignored en hoort niet in git.

## 4. Openstaande punten

- **Push naar origin — recept (via de Mac)**: evo-x2 is 14 commits vóór
  `origin/main`, en de lijn is **opgeschoond** (23-11-vondst: commit
  `d8b8588` had ~2,8 GB aan `06-renders/07-renders*/myanonmail-video`-mp4's
  in de repo gegooid — GitHub weigert blobs >100 MB; de media is uit de
  git-historie, blijft in de werkboom en is herstelbaar via de ref
  `backup-fat-main`). Let op: door de schoonmaak zijn de SHA's van de
  14-nov-commits veranderd.

  ```bash
  cd /Users/patrickbomer/Projecten/MyVideo
  git fetch origin && git log origin/main --oneline -3   # echte GitHub-stand
  git status                                             # moet clean zijn
  GIT_SSH_COMMAND='ssh -i ~/.ssh/id_ed25519_ser5' \
      git fetch patrick@100.64.0.6:/home/patrick/MyVideo main
  git reset --hard FETCH_HEAD          # neem de opgeschoonde evo-lijn over
  MC=$(git commit-tree main^{tree} -p main -p origin/main \
       -m "merge: evo-x2 sessie 7 (24-11) — tree = evo main; beide historieën behouden")
  git reset --hard "$MC"
  git push origin main
  ```

  De commit-tree-merge adopteert bewust de evo-tree (inhoudelijk de
  nieuwste code, geen snapshot-binaire) zonder conflicten; beide
  historieën blijven bereikbaar in de merge-parents. Als GitHub om
  inloggen vraagt: normale Mac-GitHub-inlog werkt. Vangnet zonder SSH:
  op evo-x2 ligt de bundle `~/MyVideo-push-2026-11-24.bundle` (68 KB);
  op de Mac `git fetch ~/Downloads/…bundle main:from-evo`, daarna het
 zelfde reset/commit-tree/push-recept met `from-evo` als FETCH_HEAD.
- **Vanaf de Mac hertesten**: dezelfde fixes zijn ffmpeg-8-veilig ontworpen
  (`fps_mode` bestaat sinds 5.1, probe valt terug op de legacy-optie,
  `as_chunks`-lint vermeden) maar zijn nog niet op arm64/ffmpeg-8 gedraaid.
- Debian/Arch-verify (netjes volhouden: Ubuntu is bewezen, de rest moet nog).
- `timbre-game/`, `clip-bot/`-wijzigingen en `OBS-Stusio-RUST` bewust nog
  untracked (geen akkoord over committen).
- `.zwork/`-rest: het werkboom-log is verwijderd + gecommit; map leeg.
- Landingpagina `brainfusion.nl/myvideo/` kan nu verwezen worden naar de
  Linux-status ("Linux testing next") zodra Patrick dat wil.

## 5. Rollback / opruiming

- Systeembreder is op evo-x2 niets kapot te maken: ollama stond er al, de
  rustup-toolchain is per-user, linuxdeploy staat in `target/` (gitignored).
- `.git`-geschiedenis intact: alle fixes per conventionele commit; zie
  `git log --oneline` na datum 2026-11-24.
