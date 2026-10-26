# ZCode-git-handoff — MyVideo (2026-10-26, door pi)

**Voor ZCode** — de git-situatie in de MyVideo-repo is hierdoor **vertakt /
unrelated-history**; ZCode pakt het op (ZCode is de coding-side, pi deed
alleen de branding/website).

## Wat er is

- **Local `main`**: de coding-historie + **5 branding-commits** (van pi,
  deze sessie), top `4ea0a83`:
  - `162dc2d` herlabeling gebruiker-zichtbare laag naar **Timbre**
    (venstertitel, `Timbre.app`, export-ASS-kopie, `.app`/dmg-namen)
  - `382c73e` docs: vóorstel/afronding
  - `eb23247` `scripts/make_icon.sh` + `.icns` in `Timbre.app`
  - `692c160` `branding/timbre-landing.html` (de `/timbre`-landing)
  - `4ea0a83` docs + live-screenshot
- **`origin/main`**: separate **"snapshot"-commits**
  (`4dd2db6` snapshot 2026-10-25, `5642575` snapshot 2026-10-26) — een
  **andere stamlijn** van de coding-side.
- `git merge origin/main` → **`fatal: refusing to merge unrelated
  histories`** — er is geen gemeenschappelijk `merge-base` (twee losse
  wortels). **NIET forceren** (dat zou de snapshot-commits overschrijven).
- Inhoudelijk: `git diff origin/main HEAD --stat` ≈ 3k+ inserties / 162
  deleties over 47 bestanden — de twee lijnen bevatten verschillende
  versies van (bijna) alles. Geen overlap te herkennen zonder merge.

## Feit (geen risico)

- Geen secretbestanden in de 5 branding-commits (gecheckt: `grep` op
  `token|secret|credential|.env|apikey|key|pem` → niets).
- De branding-commits raken **geen code** — alleen `branding/`,
  `scripts/{make_icon,make_app_bundle,make_appimage,make_dmg}.sh`,
  `docs/naam-logo-voorstel-2026-10-26.md`, `crates/**/src/main.rs`,
  `crates/subtitle/**/src/serializers/ass.rs`, `crates/myvideo-app/src/ui.rs`,
  `Cargo.toml`, `crates/myvideo-app/Cargo.toml`, `.gitignore`.

## Wat ZCode zou moeten beslissen (onder Patricks vraag — regel #5)

De vertakking is niet te "weg-geforceerd". Opties om met Patrick te
doen:
1. **Cherry-pick de 5 branding-commits op `origin/main`** en push dat
   (`git fetch origin; git checkout 5642575; git cherry-pick 162dc2d
   382c73e eb23247 692c160 4ea0a83`; conflicts handmatig; dan
   `git push`), **of**
2. **Local `main` naar een losse branch pushen** (`git push origin
   HEAD:relabel`) zodat de branding-commits veilig op github staan
   **zonder** de snapshot-stamlijn aan te raken — daarna een
   bewuste merge/fused-door Patrick, of

3. **Local `main` herschrijven** zodat de branding-commits bovenop
   de snapshot-stamlijn zitten (d.w.z.
   `git rebase --root 5642575 --onto`-achtige aanpak); **pas** dan
   push.

Geen van deze is automatisch goed — de keuze hangt af van welk
snapshot ZCode's is en of Patrick wilt dat de "snapshots" de canon zijn
of dat de branding-commitlijn het moet worden.

## Referentie naar de branding

- Volledige vóorstel/rationale:
  `MyVideo/docs/naam-logo-voorstel-2026-10-26.md`
- Assets: `MyVideo/branding/mark/*.svg` (+ PNG's in
  `branding/renders/`)
- Live: brainfusion.nl `/timbre` (WP-pagina **872**), later
  hernoemd naar `/myvideo` (zie website-ronde 26 okt, project AGENTS.md)
- Script: `MyVideo/scripts/make_brand.py` (regenereert alle svg's)
- Icon: `MyVideo/scripts/make_icon.sh` (maakt `Timbre.icns`)
