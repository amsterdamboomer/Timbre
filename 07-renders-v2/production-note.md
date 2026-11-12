# production-note.md — v2-MONTAGE (myvpn-promo-v2)

Datum: 2026-11-06 · alles blijft in de werkmap (niets extern gepubliceerd).

## Deliverables (07-renders)

| bestand | duur | res | I (LUFS) | TP (dBTP) | opmerking |
|---|---|---|---|---|---|
| brainfusion-myvpn-hero-nl-v1.mp4 | 88.88 s | 1920x1080 @25fps | **-14.0** | -1.13 | VO nl 84.864 s + 4.88→100f endcard |
| brainfusion-myvpn-hero-en-v1.mp4 | 81.36 s | 1920x1080 @25fps | **-14.08** | -1.06 | VO en 77.352 s + 4.0 s endcard |
| brainfusion-myvpn-teaser-nl-16x9-v1.mp4 | 30.00 s | 1920x1080 @25fps | **-14.13** | -1.17 | atempo VO 1.175 |
| brainfusion-myvpn-teaser-nl-9x16-v1.mp4 | 30.00 s | 1080x1920 @25fps | **-14.13** | -1.17 | zelfde audiobed als 16x9 |
| brainfusion-myvpn-teaser-en-16x9-v1.mp4 | 30.00 s | 1920x1080 @25fps | **-14.12** | -1.17 | atempo VO 1.105 |
| brainfusion-myvpn-teaser-en-9x16-v1.mp4 | 30.00 s | 1080x1920 @25fps | **-14.12** | -1.17 | zelfde audiobed als 16x9 |

Encodering: H.264 libx264 preset medium, crf 17, profile high, yuv420p, 25 fps;
AAC 192 k (ingesteld; effectieve stereo-VBR 175–192 k), 48 kHz, faststart.

## Tools

- FFmpeg 9.0.1 (`~/.hermes/tools/ffmpeg-9.0.1-linux-x64/bin`) — zoompan/xfade/
  drawtext/subtitles/amix/loudnorm/alimiter/libx264.
- sdvenv-Python (v1, `env -u PYTHONPATH`) met PIL + numpy — endcards, thread-
  overlay, veils, ash-plate, 16:9/9:16 plates.
- Scripts (06-project/): `align_vo.py` (STAP 1), `srt2ass.py` (STAP 1b),
  `make_assets_v2.py` (STAP 3), `build_video_v2.py` (STAP 2+5), `build_audio_v2.py`
  (STAP 4), `qc_v2.py` (STAP 6). tussenlagen in `06-project/{segs2,plates2,ass,build,threads2}`.

## STAP 1 — ondertitels

- 4 SRT's in 06-project: hero-en, hero-nl (15 cues), teaser-en, teaser-nl
  (8 cues). Max 2 regels per cue (breuken op clausgrenzen), gebaseerd op de
  VO-timecodes uit 01-script/*.md.
- De edge-draft VO pauzeert per claus (measured: ~0.86 s EN / ~0.93 s NL).
  Hero-cues zijn geplaatst op de **gemeten** line-onsets (silencedetect +
  DP-fit op woordtempo; clausnauwkeurig). Teaser-cues in film-tijd: lead
  0.25 s + t/atempo (zelfde mapping als de montage).
- Burn-in via ASS (srt2ass.py; DejaVu Sans 22, bottom-centre) in alle 6 exports.

## STAP 2 — montage / 2.5D AI-camera

- zoompan met **4x supersample**: plate → lanczos 7680x4320 (16:9) of
  4320x7680 (9:16) → zoompan s=1920x1080 / 1080x1920, 25 fps; per shot een
  langzame zoom/pan ("2.5D"): CU SF01-v2 z 2.20→1.85, gangen push 1.03→1.12,
  gast push 1.0→1.10.
- **Langzame dissolves tussen de danger-shots** (s02→…→s08): 0.9–1.1 s
  xfade (fade); s08→s09 = fadeblack (stilst-stilte-beat); sneller 0.12–0.5 s
  binnen montages en act 4 (behalve turn→dawn 1.0 s).
- **SF09 kosmische zoom-out**: z 1.35 → 1.00 over de hele turn-shot
  (EN 9.2 s / NL 10.2 s). **SF10 dawn-swell**: eq brightness +0.06 en
  saturatie +0.15 ingetimed over 3 s naast z 1.18→1.00.
- Duur: hero = VO-lengte + **4.00 s endcard** exact (EN 81.36 / NL 88.88,
  kader ≤ 90 s). Teaser **30.00 s exact**, VO met atempo; montage-grenzen op de
  versnelde VO-onsets (sync behouden), endcard start op de laatste VO-onset.

## STAP 3 — composites (PIL/ffmpeg)

- **SF06 + NO LOGS**: drawtext (DejaVuSans-Bold, wit, scherp, fontsize 92
  op 16:9) gecomposited ná zoompan; alpha 0.4 s in → **1.0 s full** (0.95–2.15)
  → 0.4 s out, met subtiele flikker (0.85+0.15·sin(8.5t)); positie gemeten op
  SF06-v2 (netto cirkelveld y 85–175). Daarna **ash-dissolve**: zelf-xfade naar
  een ash-plate (PIL: desaturatie 0.12, brightness 1.14, blur, grey-noise,
  as-helling onder) 1.0 s, klaar vlak vóór de 1.1 s dissolve naar SF07
  (gemeten saturatie in het cirkelveld: 74% → 21% over de ramp).
- **SF11 thread**: EEN dunne bewaakte thread (PIL bezier: 2 px core + dubbele
  teal glow + node-glow op het bol-eindpunt, klein kijklicht bij de wanderer)
  gecomposited op SF11-v2 (wanderer 625,610 → sphere ±530,500), daarna
  16:9-band (y 336–768) / 9:16-venster (x 330–762). QC: alleen deze éne actieve
  draad; node-glow zichtbaar.
- **Act 4 teal-glow veil**: subtiele blend (teal #2AA9A2, alpha 0.075; web-montage
  0.125) gebakken in de plates s10/s12/s13 (SF10-v2, SF10-v2, SF04-v1) en de
  warme Germany-variant s16 (SF03-v1, alpha 0.11); in de teaser hetzelfde voor
  t05/t05b/t06.
- Endcards (PIL): hexagon-oog mark → wordmark brainfusion(.nl) → catchlines
  "PRIVATE BY DESIGN · YOUR TRAFFIC. INVISIBLE TO US." (9:16: alleen
  "PRIVATE BY DESIGN") → **brainfusion.nl/myvpn** (teal onderstreep) →
  "€10 per maand — installatiebegeleiding inbegrepen" (NL) / "€10 per month —
  incl. installation guidance" (EN). Stadia hero: o1 1.2 / o2 2.2 / d 0.6
  (full ≥1.2 s); teaser per taal o1 0.35·L, o2 L−2.0.

## STAP 4 — audio per export

- amix (normalize=0): VO vol (hero onveranderd op t=0 s; teaser atempo + lead
  0.25 s); music: dark 0.13 vol (0:00–0:38, drop tot 0:40 → film-map), warm pad
  0.15 vanaf map(40) (loop tot eind, uit over laatste 2.6 s); teaser:
  music-teaser **pulse vol 0.45**; sfx: rain 0.20 [map(12.5)–map(20.5)],
  serverhum 0.16 [map(15)–map(35) van de kathedraal tot de turn, loop],
  turn-tone 0.30 op map(38), pulse-ticks 0.45 elke 0.24 s [map(57)–map(60)]
  (teaser: guest-line-venster), dawn-ambience 0.10 (rain lowpass 900 Hz) vanaf
  map(63) tot einde.
- **loudnorm twee-pass linear** I=-14, TP=-1.0, LRA=11 **+ alimiter**
  (limit 0.87 ≈ -1.2 dBFS, level=disabled) om AAC-overshoot te vangen:
  gemeten TP op de AAC-streams -1.06…-1.17 dBTP; I -14.0…-14.13 LUFS.
- Exacte lengtes: apad+atrim in een aparte stap (amix stopte bij de teasers op
  29.75 s — gefixt naar 30.000 exact).

## STAP 6 — QC

- ffprobe per export (6/6 OK): duur exact, res/fps/pix_fmt zoals hierboven.
- loudnorm-meting per export (waarden in de tabel).
- Vision op geëxtraheerde frames: laatste/CTA-frame van alle exports:
  **CTA-spelling exact "brainfusion.nl/myvpn"** (16:9 én 9:16, EN en NL),
  endcard-tekst scherp/ongarbled; eerste frame = nette fade-in op de maker-CU;
  mid frames: NO LOGS scherp in de holo-cirkel (NL t≈19.9), ash-ramp objectief
  (saturatie 74→21%), EEN thread met node (t≈65.2, sub-sync), dawn-veil (t≈39.5),
  teaser-ash (sat 14.9%). Ondertitels meten tot op shotniveau de VO.
- qc-report.json in 07-renders; frames in 06-project/build/qc-*.png.

## v2-lijst (per shot)

hero: s01a/b/c = SF01-v2 (CU/hands/mist-venster) · s02 = SF04-v1 (aerial zwerm)
· s03 = SF02-v1 (kathedraal storm) · s04 = SF03-v1 koud (gangen) · s05 = SF05-v1
(handen achter glas) · s06 = SF06-v2 + drawtext + ash · s07 = SF07-v2 (leaks) ·
s08 = SF08-v1 (fingerprint, 16:9-band) · s09 = SF09-v1 (TURN, kosmische
zoom-out) · s10 = SF10-v2 veil + swell (dawn) · s11 = SF10-v2 tight (orb 605,490)
· s12 = SF10-v2 veil² (web links) · s13 = SF04-v1 veil (3ms/27ms ticks) ·
s14 = SF10-v2 tight (orb 235,485) · s15 = SF11-v2 + thread (gast) ·
s16 = SF03-v1 warm veil (Germany rack) · s17/s17b = SF12-v1 (keuken A + B) ·
EC = PIL endcards. Teaser: t01 SF01-v2 · t02 SF02 · t03a SF03 · t03b SF08 ·
t03c **SF06-ash** · t04 SF09 · t05/t05b SF10(veil) · t06 SF11+thread · EC per taal.

## DEVIATIES

1. **SF06-tekst via compositing**: 'NO LOGS' is drawtext/ffmpeg-compositing op
   de lege holo-cirkel (SF06-v2 bevat tekst-vrij veld); ash = ash-plate via
   PIL + zelf-xfade.
2. **SF11-thread composited**: de ENE bewaakte draad ontbrak in de SF11-v2
   render (bekende thin-thread-attractor-les); PIL-overlay met node-glow, gebakken
   vóór de aspect-crops.
3. **VO = edge-draft (draft2)**: alle VO's zijn de draft2 edge-TTS-opnames
   (77.352/84.864/32.568/34.776 s). Draft1-paren onverkort op disk.
4. **Keukenslag verlengd ivm VO-lengte**: plan noemde ±5,6 s; uitgevoerd
   conform de gemeten draft2-VO: keuken A+B EN **12.6 s** (+9.6 s) / NL
   **14.1 s** (+11.1 s), want master = VO-lengte + 4.0 s endcard (NL 88.88 ≤ 90).
   De endcard blijft precies 4.0 s (EN 77.36 → 81.36; NL 84.88 → 88.88).
5. **Teaser VO atempo**: EN 1.105, NL 1.175 (30.0 s exact; eindvoordeel ≤ 29.9 s);
   uitsnijdingen op de versnelde line-onsets i.p.v. de script-beats.
6. **Teaser endcard ≈ 4.9 s** (start 25.04/25.08, = de laatste VO-onset) i.p.v.
   de genoteerde 3 s — volgt uit '30 exact + VO-atempo + leesbare CTA'.
7. **Teaser S03c zonder NO LOGS-tekst**: de rapid-slag is 0.8–1.0 s; getoond is
   de **ash-toestand direct** (sat 15%); de belofte-tekst staat alleen in de hero.
8. **Dawn-ambience gesynthetiseerd** uit rain (lowpass 900 Hz, vol 0.10) — er is
   geen dedicated asset (sfx-list is 4 bestanden).
9. **Hero-ondertitel NL cue 4 bevat 'hinter het glas'** — letterlijke
   script-copy (01-script/hero-script-NL.md) behouden om VO-copy te matchen;
   vlag: 'hinter' leest als germanisme, mogelijke typo voor 'achter' — her-tik
   VO + copy-check nodig in een volgende draft.
10. **AAC-bitrate**: ingesteld 192 k; ffprobe toont 175–192 k gemiddeld (stereo-
    VBR) — normaal gedrag, geen kwaliteitsafwijking.
11. **SF03/SF04/SF05/SF08/SF09/SF12 = v1-frames** (alleen SF01/SF06/SF07/SF10/
    SF11 hebben v2-versies per RENDER-NOTES); hergebruik met cam-sets en veils.
12. **SFX rain toegevoegd** bovenop de gevraagde set (storm/kathedraal-beat,
    shotlist vermeldt 'thunder + hum'; geen thunder-asset — rain 0.20).

## Bestanden (nieuw in 06-project)

align_vo.py, srt2ass.py, make_assets_v2.py, build_video_v2.py,
build_audio_v2.py, qc_v2.py; hero-{en,nl}.srt, teaser-{en,nl}.srt;
ass/*.ass; plates2/* (26), segs2/* (82: 76 shots + 6 endcards),
threads2/overlay-sf11.png,
endcard-*.png (10), build/{align.json, sil-*.txt, mix-*.wav, audio-*.wav,
audio-pass1.json, qc-report.json, qc-*.png}.
