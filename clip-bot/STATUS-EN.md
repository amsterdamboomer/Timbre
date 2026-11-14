# STATUS — clip-bot (English)

Last updated: 2026-11-14

## Current state

**v0.2 — working end to end.** From a public Rumble URL to a subtitled clip, with
no manual steps and no extra installations.

First test passed on *DTV — Zach-Adams Effect with Zach Vorhies, Ep. 175
(13 Nov 2026)*, segment **05:00 → 35:00** (Todd Pitner in conversation):

| | |
|---|---|
| file | `output/dtv175-todd-0500-3500.mp4` |
| duration | 29:58.6 (ends on a completed sentence) |
| picture | 1280×720, h264, ~1.4 Mbps, 319 MB |
| subtitles | 556 cues, language `eng`, **soft** track (mov_text) + separate `.srt` |
| transcription | whisper `large-v3-turbo`, language detected automatically (en) |

## What works

- Sources: Rumble (via HLS, 720p) and anything `yt-dlp` supports.
- Only the requested range is downloaded; segments are reused on a second run.
- Video and audio clips; subtitles in the spoken language or translated.
- Soft subtitles (default) or burned into the picture (`--burn`).
- The end is moved to a sentence boundary automatically (`--snap`, default 15 s).

## Open points

1. **Sources with burned-in captions** — DTV already has captions on screen, so
   ours sit on top of them. No detection/repositioning yet.
2. **Translation not yet tested** — the code is there (Argos offline for en→nl,
   otherwise Ollama), but the chain has not run on a real clip.
3. **Speaker labels** — no diarisation; one text stream. Would help with
   "where does X speak" selection.
4. **Automatic segment selection** — the user supplies start/end; searching by
   topic or speaker can come later.
5. **Rumble quality** — 720p is the highest this episode offers.
6. **Cleanup** — `work/` grows (~0.5 GB per 30 min at 720p); no `clean` command yet.

## Rollback

Everything is new and lives in `clip-bot/`; deleting the folder is enough.
Inside the folder, `work/` and `output/` are disposable (they are in
`.gitignore`). Nothing outside this folder was changed and nothing was committed
or pushed.
