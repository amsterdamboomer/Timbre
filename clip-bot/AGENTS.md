# AGENTS.md — clip-bot

**Project**: clip-bot — maakt van publieke audio/video een clip met ondertitels.
Ligt binnen `MyVideo/` maar is een zelfstandig project: eigen map, eigen regels.
Aanvulling op de gebruikersbrede AGENTS.md (user-scope); die blijft leidend.

Schrijfrecht: `~/Projecten/MyVideo/clip-bot/` (deze map). Buiten deze map
alleen-lezen (de bovenliggende MyVideo-repo dus ook) — tenzij Patrick het in de
sessie expliciet vraagt.

## Laatste sessie

**2026-11-14 (sessie 1) — basis gebouwd + eerste test geslaagd.**

- Opdracht: basis van de skill — van publieke audio/video een clip, keuze
  audio of video, **altijd ondertiteling in de gesproken taal** (of een gekozen
  taal zoals NL). Eerste test: DTV Ep. 175, ~30 min waar Todd spreekt, tot 35:00.
- Gebouwd: `scripts/clipbot.py` (v0.2, alleen stdlib) met `probe`, `clip`,
  `subs`; Rumble-resolver via cookie-jar + HLS, eigen segment-downloader met
  retries, whisper-transcriptie met woordtijden, cue-bouwer (2 regels,
  interpunctie als breekpunt), zachte of ingebrande ondertitels, `--snap` voor
  een afgeronde zin aan het eind.
- Resultaat: `output/dtv175-todd-0500-3500.mp4` — 29:58,6, 720p, 556 cues
  (en), zachte ondertitelspoor + losse `.srt`. Zie `STATUS.md`.
- Details en valkuilen: `docs/sessies/2026-11-14.md`.

## Afspraken voor dit project

1. **Geen installaties zonder melding** — de tool gebruikt wat er is:
   `python3`, `curl`, `ffmpeg`, `whisper-cli`, `yt-dlp`.
2. **Niets naar buiten** — geen upload, geen publicatie, geen `git push/commit`
   zonder expliciete vraag van Patrick (regel 5 user-scope).
3. **`work/` is wegwerpbaar** — grote tussenbestanden horen daar, niet in
   `output/`. Beide staan in `.gitignore`.
4. **Eén bron van waarheid** — de CLI is `scripts/clipbot.py`; geen tweede
   script ernaast dat hetzelfde doet.
5. **Nieuwe bron-site?** Eerst kijken of `yt-dlp` het al kan; pas daarna een
   eigen resolver toevoegen, met dezelfde retry-aanpak.
