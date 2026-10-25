# MIGRATION — Components reused from QDN-Publishing-Tools

Phase 0 survey of the existing Electron application at
`/Users/patrickbomer/QDN-Auto/QDN-Publishing-Tools` (read-only; nothing there was
modified). This document maps every reused component to its fate in MyVideo.

Fates used below:

- **Rust port** — logic reimplemented natively in a Rust crate.
- **Subprocess call** — the behavior is replicated by shelling out to a system
  binary (ffmpeg/ffprobe) with the exact same flags, from `crates/media-tools`.
- **Python-sidecar bridge** — behavior lives in the ASR/diarization sidecar
  (`sidecar/`), orchestrated from `crates/transcribe-bridge`.
- **Not reused** — out of scope for MyVideo.

## 1. Audio extraction for ASR — `ffmpeg` 16 kHz mono WAV

| | |
|---|---|
| Provenance | `media-pipeline-ipfs.sh` lines 492 and 519 (`transcribe()`), `audiobook-nightly/capture-audiobook-hq.sh` (downmix step) |
| Original flags | `ffmpeg -i "$INPUT" -vn -ar 16000 -ac 1 -f wav -c:a pcm_s16le "$AUDIO_TMP" -y -loglevel error` |
| Fate | **Subprocess call** — `media-tools::extract_audio_16k_mono()` uses the identical flag set (incl. `-loglevel error`, `-y`). This is the canonical ASR input format both for the sidecar and for whisper-family models. |

## 2. Probe / validation pattern — `ffprobe` JSON + output sanity checks

| | |
|---|---|
| Provenance | `media-pipeline-ipfs.sh` lines 317–322, 392–399 (post-encode validation), 589–591 (`burn_subs` width/height probe) |
| Original behavior | After every ffmpeg run: reject 0-byte outputs and verify with `ffprobe -v error -select_streams a:0 -show_entries stream=codec_name -of csv=p=0`. Resolution probing via `-select_streams v:0 -show_entries stream=width/height`. |
| Fate | **Rust port** — `media-tools::probe()` (`ffprobe -v error -print_format json -show_format -show_streams`) returns typed metadata; every wrapper validates the produced file (exists, non-empty, probe-able) before reporting success. |

## 3. whisper.cpp invocation conventions

| | |
|---|---|
| Provenance | `audiobook-transcribe.sh` lines 26–27, 61–84, 89–95, 106–122; `media-pipeline-ipfs.sh` `whisper_run()` / `whisper_detect_lang()` / `ensure_whisper_model()` |
| Original flags | `whisper-cli -m <ggml-model> -f <16k-wav> -osrt -of <prefix> -l <lang> -mc 0 -t 8 --vad -vm ggml-silero-v6.2.0.bin [-tr]`; language detect via `-dl -l auto` then parse `auto-detected language:`; models under `~/.cache/whisper-cpp/ggml-*.bin`; VAD model from `ggml-org/whisper-vad`. |
| Fate | **Partially reused.** MyVideo's primary ASR is the Python sidecar (WhisperX/faster-whisper, section 10 below), but the conventions survive: 16 kHz mono input (section 1), the **model tag vocabulary** (`tiny`, `small`, `medium`, `large-v3` → offered in settings), **language auto-detect with explicit override**, and the **cache dir convention** (`~/.cache/…` for downloaded models). `-mc 0` (no previous-context bias) and VAD-before-transcribe are mirrored by the sidecar's VAD-based batching. The optional whisper.cpp fallback is not shipped (see ASSUMPTIONS). |

## 4. Speaker labeling heuristic — `speakers-vtt.py`

| | |
|---|---|
| Provenance | `speakers-vtt.py` (whole file, 174 lines), invoked from `media-pipeline-ipfs.sh` lines 845–853 with env `SPEAKER_MODE`, `SPEAKER_LABELS`, `SPEAKER_GAP_S` |
| Original behavior | Gap-based turn detection: every inter-cue gap ≥ `gap_s` (default **0.6 s**) starts a new turn. Mode `turn` = 2 speakers by turn parity (even turns = speaker who begins); mode `main` = the turn with the most airtime (≥ `main_min_s`, default 45 s) is the main speaker, everything else "audience". Labels default to `Spreker 1/Spreker 2`. Idempotent re-labeling: known `Name: ` prefixes are stripped before assigning. X1-fix: **no cue merging** — every cue keeps whisper granularity and gets its own prefix. |
| Fate | **Rust port** — `subtitle::diarize_fallback::gap_heuristic()` reimplements the turn-parity algorithm (language-independent, works on any cue list) as MyVideo's graceful-degradation path when pyannote diarization is unavailable (generic labels are then assigned from turns). The 0.6 s default gap and parity rule are kept verbatim. The `main` mode is not ported (MyVideo has real diarization plus N-speaker support; recorded in ASSUMPTIONS). |

## 5. SRT parsing rules

| | |
|---|---|
| Provenance | `speakers-vtt.py` `read_sub()` (lines 55–82): BOM-tolerant read (`utf-8-sig`, `errors=replace`), CRLF/CR normalization, block split on blank lines, SRT-index skip, `-->` line regex `[0-9:.,]+` on both sides (comma or dot milliseconds), tag stripping `<[^>]+>`, sort by start. |
| Fate | **Rust port** — `subtitle::parsers::srt` keeps every rule (BOM tolerance, `\r` handling, optional index, tag stripping, sort). |

## 6. SRT → WebVTT conversion

| | |
|---|---|
| Provenance | `media-pipeline-ipfs.sh` line 871: `{ printf 'WEBVTT\n\n'; sed -E 's/([0-9]{2}:[0-9]{2}:[0-9]{2}),([0-9]{3})/\1.\2/g' "$SRT"; }` |
| Original behavior | Header + comma→dot in timestamps only. |
| Fate | **Rust port** — `subtitle::serializers::vtt` (dot-millisecond timestamps, `WEBVTT` header). MyVideo additionally emits `NOTE`-free minimal cues and speaker prefixes per FR-5. |

## 7. SRT → ASS styling (font size = % of video height)

| | |
|---|---|
| Provenance | `media-pipeline-ipfs.sh` lines 88–89, 585–595 (`burn_subs`): `SUB_FONT_PCT=5.5` "VLC-matching: FontSize as % of video height (5.5% at 720p = 40px)", `SUB_MARGIN_V`, ASS written with `PlayResX/Y` = real video resolution so FontSize is literal pixels; filtergraph escaping of `\` and `:` for the `ass=` filter (lines 587–590). |
| Fate | **Rust port** — `subtitle::serializers::ass` writes `[Script Info] PlayResX/PlayResY` = probed video resolution, default style font size = `5.5%` of height (min 12 px, same clamp), same MarginV behavior, and per-speaker `Style` entries with distinct `PrimaryColour`s (FR-5). MyVideo renders rather than burns, but ASS export reuses the proven geometry. |

## 8. Video compression defaults

| | |
|---|---|
| Provenance | `media-pipeline-ipfs.sh` lines 94–96, 314, 360–363, 378–399: `libx264`, `CRF 23`, `-preset fast`, `-pix_fmt yuv420p`, `-vsync vfr`, audio `-c:a libopus -b:a <k> -ac 2 -vbr on` or `-c:a aac -b:a 160k -ac 2`, `-movflags +faststart`, `-sn`. |
| Fate | **Not reused** (MyVideo is a player/editor, not a publisher/encoder). Recorded here because the survey inventorized it; only the validation pattern (section 2) carries over. |

## 9. Process orchestration & cancellation

| | |
|---|---|
| Provenance | `electron-app/main.js` lines 76–77, 122, 197, 257: children spawned `detached: true` (own process group); cancel = kill the **entire process group** (bash → ffmpeg/whisper descendants); stderr streamed to UI as incremental logs. |
| Fate | **Rust port** — `transcribe-bridge` spawns the sidecar in its own process group, kills the group on cancel (AC-7), and forwards sidecar stderr into the tracing log. `player-core` uses the same pattern for its ffmpeg decoder processes (kill + respawn on seek). |

## 10. ASR + diarization pipeline shape

| | |
|---|---|
| Provenance | `media-pipeline-ipfs.sh` steps 1–4 (extract → detect language → transcribe → per-language outputs), `speakers-vtt.py` applied post-ASR. |
| Fate | **Python-sidecar bridge** — the same stage sequence (extract → ASR → diarize → merge) runs inside the sidecar with WhisperX (faster-whisper + pyannote), reporting progress per stage. The post-ASR speaker-labeling position in the pipeline is where the Rust gap-heuristic fallback (section 4) plugs in when diarization is unavailable. |

## 11. File-naming conventions

| | |
|---|---|
| Provenance | `<base>_ENsub.srt` / `<base>_NLsub.srt` (whisper output), `<base>_spek.vtt` (speaker-labeled), `<base>_compressed.mp4`, `<base>_FINAL_<LANG>.mp4`. |
| Fate | **Partially reused** — MyVideo writes exports next to the media file as `<base>.srt` / `<base>.vtt` / `<base>.ass` (a player convention; users expect the same-name auto-load of FR-2, which matches `<video-name>.srt`). Project metadata file: `<videoname>.myvideo.json` per the mission spec. |

## 12. Explicitly not reused

| Component | Provenance | Reason |
|---|---|---|
| Qortal/QDN publishing, IPFS pinning, Dialogue artifacts | `electron-app/main.js`, `media-pipeline-ipfs.sh` upload sections | Out of scope (MyVideo is local-first). |
| yt-dlp Downloader | `Downloader/` | Out of scope. |
| TTS (Piper) | `tts/` | Out of scope. |
| Audiobook capture (`say`-loop recording) | `audiobook-nightly/` | Out of scope; the fixture generator uses `say` differently (synthesizes speech files, no live capture). |
| SRT translation (`translate_srt.py`, LibreTranslate) | `translate_srt.py` | Out of scope for v1. |
| Subtitle burn-in via ffmpeg `ass=` filter | `media-pipeline-ipfs.sh` `burn_subs` | MyVideo renders overlays live instead of burning; the ASS *styling knowledge* is reused (section 7). |
