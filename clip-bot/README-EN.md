# clip-bot (English)

Turn **public audio or video** into a **subtitled clip**: video (mp4) or audio
(m4a), with subtitles in the spoken language — or in a language of your choice
(e.g. Dutch).

First version (v0.2) of the skill; the base is in place, extensions follow.

## What it does

1. Resolves the source (Rumble, or any site `yt-dlp` supports).
2. Downloads only the requested range (never the whole episode).
3. Extracts the audio and transcribes it with **whisper.cpp** (large model, word timings).
4. Builds readable subtitles (max. 2 lines, breaks on punctuation).
5. Cuts the clip and muxes the subtitles as a **soft subtitle track** (or burns
   them into the picture with `--burn`).
6. Always writes a `.srt` and a `.json` manifest next to the clip.

## Usage

```bash
cd ~/Projecten/MyVideo/clip-bot

python3 scripts/clipbot.py probe "<url>"                     # inspect source
python3 scripts/clipbot.py clip "<url>" -s 5:00 -e 35:00     # spoken-language subs
python3 scripts/clipbot.py clip "<url>" -s 12:00 -e 18:00 \
        --mode audio --subs nl --burn                        # audio + Dutch, burned in
python3 scripts/clipbot.py subs film.mp4 --lang nl           # subtitles for a local file
```

| option | meaning |
|---|---|
| `-s`, `-e` | start and end in the source (`5:00`, `1:02:03`) |
| `--mode video\|audio` | mp4 with video, or m4a audio only |
| `--subs auto\|nl\|en\|…` | subtitle language; `auto` = spoken language |
| `--lang` | language of the audio (`auto` = detect) |
| `--burn` | burn subtitles into the picture |
| `--snap SEC` | move the end to a sentence boundary within N seconds (default 15, `0` = off) |
| `--height` | maximum video height (default 720) |
| `--model` | whisper model (default `large-v3-turbo`) |
| `--fast` | cut without re-encoding (keyframe-accurate) |
| `--force` | redo the transcription instead of using the cache |

## Output

`output/<title>_<start>-<end>.mp4` + `.srt` + `.json`.
For a subtitle language other than the spoken one, `<name>.<lang>.srt` is added
and the spoken-language version is kept as `<name>.srt`.

## Requirements

Only what is already installed: `python3`, `curl`, `ffmpeg`, `whisper-cli`,
`yt-dlp`. Nothing is installed by the tool. Whisper models live in
`~/.cache/whisper-cpp/`.

## Notes

- **Sources with burned-in captions** (such as DTV) end up with our subtitles on
  top of the existing on-screen text. Use a different `--subs` language, or ask
  for a crop/reposition.
- **Rumble** blocks ordinary scrapers (Cloudflare). Solved with a cookie jar, a
  `Referer` header and a dedicated TS downloader with retries.
- **Speaker labels** (who says what) are not included yet; the transcript is a
  single text stream.
