# STATUS — clip-bot

Laatst bijgewerkt: 2026-11-14

## Actuele stand

**v0.2 — werkend end-to-end.** Van een publieke Rumble-URL naar een clip met
ondertitels, zonder handwerk en zonder extra installaties.

Eerste test geslaagd op *DTV — Zach-Adams Effect with Zach Vorhies, Ep. 175
(13 nov 2026)*, fragment **05:00 → 35:00** (Todd Pitner in gesprek):

| | |
|---|---|
| bestand | `output/dtv175-todd-0500-3500.mp4` |
| duur | 29:58,6 (einde op afgeronde zin) |
| beeld | 1280×720, h264, ~1,4 Mbps, 319 MB |
| ondertitels | 556 cues, taal `eng`, **zacht** ingespoeld (mov_text) + losse `.srt` |
| transcriptie | whisper `large-v3-turbo`, taal automatisch gedetecteerd (en) |

## Wat werkt

- Bronnen: Rumble (via HLS, 720p) en alles wat `yt-dlp` kent.
- Alleen het gevraagde bereik wordt gedownload; segmenten worden hergebruikt bij
  een tweede run.
- Video- én audioclip; ondertitels in de gesproken taal of vertaald.
- Ondertitels zachten inspoelen (standaard) of inbranden (`--burn`).
- Einde wordt automatisch op een afgeronde zin gelegd (`--snap`, standaard 15 s).

## Open punten

1. **Bron met ingebakken ondertitels** — DTV heeft eigen captions in beeld; onze
   ondertitels komen daar bovenop. Nog geen detectie/positie-aanpassing.
2. **Vertalen nog niet getest** — code zit erin (Argos offline voor en→nl, anders
   Ollama), maar de keten is nog niet op een echte clip gedraaid.
3. **Spreker-labels** — geen diarisatie; één tekststroom. Wenselijk voor
   "waar spreekt X"-selectie.
4. **Automatisch fragment kiezen** — nu geeft de gebruiker start/einde op;
   zoeken op onderwerp of spreker kan later.
5. **Rumble-kwaliteit** — 720p is het hoogste dat deze aflevering aanbiedt.
6. **Opruimen** — `work/` groeit (~0,5 GB per 30 min op 720p); nog geen
   `clean`-commando.

## Terugdraaien

Alles is nieuw en staat in `clip-bot/`; verwijderen van de map volstaat.
Binnen de map: `work/` en `output/` zijn wegwerpbaar (staan in `.gitignore`).
Er is niets buiten deze map gewijzigd en er is niets gecommit of gepusht.
