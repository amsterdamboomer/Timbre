# Naam & logo — MyVideo (merkvoorstel, 2026-10-26)

Merknaam voor de **MyVideo**-app (intern projectnaam; open-source desktop-app,
Rust/egui) + een logo dat past in de pentecost-"etcho"-familie op
`brainfusion.nl/mychat/` en in de app zelf.

## 1. Wat de app écht doet (de essentie waaraan de naam zich moet hechten)

- Videospeler (mp4/mov/mkv/webm/avi + audio) met **elke ondertitel voorzien
  van de spreker** — `[Jan]: welkom terug` — **per spreker een eigen kleur**.
- Genereert die ondertitels **automatisch lokaal** via **ASR +
  speaker-diarization** (WhisperX → pyannote), met herkenning van
  "wie-zegt-één-moment-twee-sprekers" (een stem splitsen in twee).
- Sprekers **hernoemen / samenvoegen** in een cue-editor, export **SRT / VTT /
  ASS**.
- **100% lokaal** — de enige netwerktraffic is de eenmalige model-download
  die de gebruiker zelf doet.

Kern van de kern: **elke stem krijgt een eigen naam én een eigen kleur.**
Dát is wat de app onderscheidt, en dát is wat de merknaam/logo moet dragen.

---

## 2. De Pentecost-premisse (waarom we meespelen in die traditie)

Pentecost (MyChat) is **niet** zomaar gekozen: de naam heeft
**betekenis** — Pinksteren, tongen van vuur, "iedere stem in
zijn eigen taal." De tagline was *"Every voice, in its own tongue —
translated."* De look is vast: donkere navy-veld met gradiënt
(`#1a1d3a` → `#101226`), `#2e3160` rand, **Montserrat 600**
woordmerk, **italic `#9aa3c7`** tagline, en één herkenbaar *mark*
(bij Pentecost: concentrische vlammenringen).

Een goede zuster-merk voor MyVideo volgt die premisse: een woord met
**verhaal**, een **mark** die de essentie draagt, en de **zelfde
visuele taal** — net een kind van dezelfde familie.

---

## 3. Onderzoek — drie richtingen (met inneming-controle)

### A. TIMBRE — *aanbevolen* 🥇

**Betekenis:** *timbre* = "de luidkleur / toonkwaliteit die één stem
onderscheidt van elke andere" (muziekterm, via het Latijn).
Dát is **exact** de signatuur van de app: elke spreker is te herkennen
niet alleen aan de tekst maar aan de *kleur* die we eraan hangen.
Timbre = de eigenschap die een stem *uniek* maakt; de app trekt die
eigenschap als kleur naar buiten.

**Voor**
- Draagt de app's kernidee (stem → kleur) in één woord.
- Modern, herkenbaar, minder "esoterisch" dan Shema (geen preek-bagage);
  pasklaar als desktop-app-naam én op een brainfusion-landing.
- Zuster van Pentecost: Pentecost = *iedere stem in zijn eigen
  **taal***; Timbre = *iedere stem in zijn eigen **kleur***.
- **Kleurbewijs**: de mark gebruikt *letterlijk* de Okabe-Ito-palette
  die de app zelf tekent (`crates/subtitle/src/palette.rs`). Het logo is
  dus geen los icoon, maar "een stukje van wat de app toont": de
  speaker-legend als compact mark.

**Tegen / te weten**
- Het *lege woord* "Timbre" is ingezet in de **muziekapp**-ruimte
  (een Boston-muziekservice, overgenomen in 2014 door Seatwave; plus
  "Timbre Media" in India). **Geen** collision in de subtitle-/video-/
  desktop-ruimte en de app is een persoonlijke desktop-app, geen
  concurrerend SaaS — dus laag risico; wel noteren dat het woord in de
  muziekwereld bestaat.

**Tagline:** *"Every voice, its own name and color."*
(Direct parallel aan Pentecost's "Every voice, in its own tongue…".)

**Mark:** een symmetrische audio-vooruitloper uit 7 gestileerde bars in de
7 app-kleuren (orange, hemelsblauw, groen, geel, blauw, oranje-rood,
roze-paars), met een near-white "huidige spreker"-stip op de hoogste bar
(het woord dat *nu* gesproken wordt). Letterlijk de speaker-legend die de
app toont, als compact mark.

**Assets**
- `branding/mark/timbre-emblem.svg` — 400×400 (mark + woordmerk + tagline)
- `branding/mark/timbre-icon.svg` — 400×400 mark-only (app-/fav-icoon)
- `branding/mark/timbre-hero.svg` — 1200×460 (landing / `/mychat`-parallel)
- `branding/renders/timbre-*.svg.png` — PNG-preview's (de hero-PNG toont
  witte rand door qlmanage's vierkante thumb; de **SVG is het web-asset**,
  net als Pentecost "vanuit SVG-bron" rendert).

---

### B. SHEMA — *diepste parallel, met één kanttekening*

**Betekenis:** Hebreeuws *shama* = "luister / versta / gehoorzaam" (met
in de Talmud ook "begrijp"); het centrale Joodse gebed *"Shema Yisrael"*
(Deut. 6:4, "**Hoor, o Israël**"). De diepste
**betekenisparallel** met Pentecost: beide uit de *zelfde traditie* van
"elke stem begrepen in zijn eigen taal."

**Voor**
- **De beste *verhaal*-naam** — Pentecost (Pinksteren) → Shema (Hoor, o
  Israël); een logische, spiritueel-waar makerige tweetal.
- Mark: concentrische **"luister"-golven** uitgaand van een kern, in de
  warm-gekleurde etcho-stijl van Pentecost. Leest als luisteren / verstrekken.

**Tegen / te weten**
- Shema is **een heilig gebed** in het Joodse ritueel. Het als
  *generieke app-naam* gebruiken kan als **culturele leening** van een
  heilig begrip worden gelezen (niet bedoeld, maar een reële perceptie
  voor een open-brainfusion product) — de "verhaalwaarde" is dus dubbel:
  indrukwekkend óf als preek-klank misgehoord.
- Uitspraak SHAY-mah; minder direct herkenbaar in het Engels dan "Timbre".

**Tagline:** *"Hear every speaker — in their own name."*
**Mark:** `branding/mark/shema-emblem.svg` (warm-rode concentrische bogen + kern).

---

### C. VOX — *meest schoon / minimalistisch*

**Betekenis:** *Vox* = Latijn voor *stem*. Drie letters, direct herkenbaar
(ook in het Nederlands: "met de stem"), klassiek (Vox Populi = de stem
van het volk).

**Voor**
- Kort, makkelijk, **meest minimalistisch** van de drie; makkelijk
  uit te spreken in een paar talen.
- Mark: één schone **opwaartse "V-chevron"** als "stem / echo"
  (geneste chevrons + twee stippen) in koeelblauw — past in de
  etcho-familie zonder de warme Pentecost-vlam (zuster, niet kopie).

**Tegen / te weten**
- De *lege* "Vox"-naam is gangbaar (Vox Media, vele "Vox"-merken) —
  **niet-uniek** als merknaam; het "verhaal" minder rijk dan
  Timbre/Shema.
- De V-mark is elegant maar **niet direct** "sprekers / kleuren" aan de
  lezer te associëren (Vox = "stem" in het algemeen, niet "elke stem
  zijn eigen kleur").

**Tagline:** *"Every voice, named and in color."*
**Mark:** `branding/mark/vox-emblem.svg` (koeelblauwe geneste V's).

---

## 4. Aanbeveling

**TIMBRE** als merknaam voor de app.

Het is de **enige** naam die de *signatuur van de app* — elke spreker
een eigen *kleur* — in één woord vangt, het past als **zuster** van
Pentecost zonder de "geen-verhaal-klank" van Vox, en het heeft **niet**
de heilig-bagage van Shema. De mark gebruikt **de eigen app-palette** als
mark — de enige van de drie waar het logo *een stuk van wat de app
toont* is.

**Shema** is de *runner-up* als Patrick liever de **dieptewinst** van
Pentecost (het Joodse "Hoor, o Israël") wil — met de kanttekening dat het
een heilig gebed is. **Vox** is de *runner-up* als **meest
minimalistisch + kort** boven betekenis-waarde gaat.

---

## 5. Hoe de naam + logo de app & brainfusion *inkomen* (op Patrick's akkoord — niet automatisch)

| In | Nu | Naam | Verandering |
|---|---|---|---|
| App-venstertitel (`main.rs` `with_title(...)`) | `MyVideo` | **Timbre** | `with_title("Timbre")` |
| macOS `.app`-naam (`scripts/make_app_bundle.sh`) | `MyVideo.app` | **Timbre.app** | herlabel |
| **Favicon** (indien brainfusion-landing) | — | **Timbre** | `timbre-icon.svg` → icoon |
| **Landing** `brainfusion.nl/timbre` (bij `/mychat`) | — | **Timbre** | `timbre-hero.svg` inline (net als Pentecost op `/mychat`) |
| App-menu / "About" | — | **Timbre** | herlabel van de app-bundle |
| **Installeer-naam** (PWA, als later) | — | **Timbre** | `name: "Timbre"` in manifest |

**Niet** veranderen: de **interne** projectnaam `MyVideo`
(alle code, `MyVideoApp`, `myvideo.json`-projectbestanden,
`~/.cache/myvideo`). De *publieke* merknaam loopt **bovenop** — zoals
Pentecost boven MyChat liep. Het herlabel is beperkt tot de
**gebruiker-zichtbare laag** (titel / icoon / landing); de intern
`MyVideo`-naam blijft de **code-merknaam**.

---

## 6. Assets

Allemaal in `branding/mark/`, herschrijfbaar met
`python3 scripts/make_brand.py`.

- `timbre-emblem.svg` — 400×400: mark + `TIMBRE` + tagline
- `timbre-icon.svg` — 400×400: mark-only (icoon / favicon / app-icoon)
- `timbre-hero.svg` — 1200×460: landing / brainfusion
- `shema-emblem.svg` / `vox-emblem.svg` — de runner-up-marken (klein,
  voor vergelijking)
- `branding/renders/*.svg.png` — PNG-previews (vierkante rendering via
  qlmanage; de SVG's zijn het echte asset)

**Herbouw** alles met `python3 scripts/make_brand.py` (schrijft de SVG's
opnieuw uit en vervangt de oude).

**Kleurtokens (familie)**
- Achtergrond: `#1a1d3a` → `#101226` (verticale gradiënt)
- Rand: `#2e3160`
- Woordmerk: Montserrat 600, wit
- Tagline: Montserrat italic, `#9aa3c7`
- App-palette (7 per-spreker-kleuren uit `crates/subtitle/src/palette.rs`):
  `#E69F00` · `#56B4E9` · `#009E73` · `#F0E442` · `#0072B2` · `#D55E00` ·
  `#CC79A7` · `#EDEDED` (near-white, "huidige spreker"-stip)

---

## 7. Beslissing & status (2026-10-26)

**Patrick koos: Timbre + nu herlabelen** (optie 1).

- **UITGEVOERD** (commit `162dc2d`): de gebruiker-zichtbare laag is
  herlabeld naar **Timbre** — venstertitel (`main.rs`), `.app`
  (`Timbre.app`, CFBundleName/Exec/Id `nl.brainfusion.timbre`/
  DisplayName), AppImage + dmg-namen, export-ASS-kopie
  ("Generated by Timbre"), default render-filename (`timbre`).
  `Timbre.app` is herbouwd en geverifieerd.
- **Bewust NIET** herlabeld (intern, geen orphan): binary `myvideo`,
  threadnamen, data-/log-/temp-dirs, `.myvideo.json`-extensie,
  `/opt/myvideo` sidecar-root, `MYVIDEO_*`-env-vars — zodat bestaande
  bestanden/data niet orphanen (parallel aan MyChat die intern achter
  Pentecost blijft).
- **Shema / Vox** blijven gecureerd als runner-
  ups in `branding/mark/`. Om te schakelen: `python3
  scripts/make_brand.py` na de gekozen variant aan te hebben geduid en
  de display-strings aan te passen.
- **Icoon + landing (vervolg, zelfde dag)**: beide gedaan.
  - **Icoon** (commit `eb23247`): `scripts/make_icon.sh` zet
    `timbre-icon.svg` → `Timbre.iconset` (10 maten + @2x) → `Timbre.icns`,
    en `make_app_bundle.sh` injecteert `CFBundleIconFile` +
    `Contents/Resources/Timbre.icns` (graceful als qlmanage afwezig).
    Gegenereerde icon-binaries + `sessie/` zijn gitignored (git = code, geen
    data; herlaatbaar via het script).
  - **Landing `/timbre`** (commit `692c160`): eigen hero (3 spreker-
    gestileerde ondertitels + waveform + "now-speaking"-dot) + copy (Waarom
    / Hoe werkt / Lokaal-privacy / Status / Platformen), pentecost-stijl,
    in `branding/timbre-landing.html`. **Publiceerd op brainfusion.nl** (WP
    via `wp post create`, pbfs2): **pagin-ID 872, slug `timbre`, live HTTP
    200**, in de site-thema getoond (verifieerd met de headless-Chrome-
    screenshot `branding/renders/timbre-live-2026-10-26.png`). **Status op
    de pagina = eerlijk "in ontwikkeling"**, CTA "Vroege toegang →" naar
    `/contact/?dienst=Timbre` (pag. 125). **Rolback**: `wp post delete 872
    --force` + WP-DB-backup `/root/bfwp-db-pre-timbre-20261026-220626.sql`
    op pbfs2. **Nog níet in de nav-menu** (bewust; menu-item is een aparte
    act op een live site — op verzoek).
- **Open, op Patrick's verzoek**: (1) `/timbre` in de **nav-menu** zetten;
  (2) **publieke Linux-build** beschikbaar; (3) **publieke Mac-download**
  (nu is de app een ongetekende `.app` in de project-`dist/`).
