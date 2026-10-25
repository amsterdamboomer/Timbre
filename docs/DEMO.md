# DEMO — end-to-end walkthrough: generate, rename speakers, export, play

Every step below was actually executed during the build (2026-10-25); the
commands are repeatable from a fresh clone of this workspace.

## 0. One-time setup

```bash
cd /Users/patrickbomer/Projecten/MyVideo
cargo run --release            # build + launch (logs → ~/Library/.../MyVideo/logs)
cd sidecar && ./setup.sh       # Python venv: whisperx 3.3.1 + torch 2.6.0 (pinned)
```

Setup output ends with `✓ engines: faster_whisper=True whisperx=True`.
Paste a Hugging Face token in the app (⚙ Settings) for diarization — see
README "Model & Hugging Face setup".

## 1. Create the demo fixture (~2 min video, two voices)

```bash
scripts/make_fixture.sh
# · voices: A=Xander B=Ellen
# ✓ fixture ready: fixtures/fixture.mp4 + fixtures/fixture.srt (132 s)
```

## 2. Play a video with speaker-labeled subtitles

Drop `fixtures/fixture.mp4` onto the app (or **Open… → File…**). The
same-named `fixture.srt` auto-loads and the overlay shows:

```
[Jan]: Welcome back to the show.        ← orange (speaker 1)
[Marie]: Thank you for having me.       ← sky blue (speaker 2)
```

- Press `S` a few times → subtitles shift later; `D` shifts earlier (50 ms
  steps, shown in the control bar, remembered in `fixture.myvideo.json`).
- Press `C` to toggle; `F` fullscreen; arrows/J/L to seek; space to pause.

## 3. Generate subtitles from audio (the real ASR path)

Click **✨ Generate subtitles** with the fixture open. The bottom bar shows
live progress (`extract → asr → align → diarize → merge`) with a Cancel
button, then the cue editor opens. The run note states exactly which mode
produced the labels, e.g.:

- `Done (en) — WhisperX diarization (2)` — full stack with HF token, or
- `Done (en) — no diarization model available — speakers estimated from
  speech gaps (fallback)` — no token / light install (AC-4: the fallback is
  documented in the run output, never a crash).

Headless proof run (same protocol the app speaks; executed during the
build — real numbers):

```
ready: {'whisperx': True, 'asr_only': True}
  asr      15%  transcribing
  align    55%  aligning word timestamps
DONE 14s mode=asr_only lang=en segs=41
note: diarization skipped — no Hugging Face token (set one in Settings); the app will apply its fallback
  [   0.0-   1.1]  Welcome back to the show.
  [   1.4-   3.6]  Today we are talking about home automation.
  [   5.3-   6.4]  Thank you for having me.
```

(With an HF token in Settings the `diarize` stage runs pyannote and the
segments arrive with `SPEAKER_xx` ids instead of the fallback note.)

## 4. Rename a speaker (AC-5)

In the cue editor (**E**), the Speakers section lists `Jan` / `Marie` (or
`Speaker 1` / `Speaker 2` after generation). Type over `Speaker 1`:

- every cue of that speaker updates live in the list **and** the overlay,
- the name is written to `fixtures/fixture.myvideo.json`
  (`speaker_names: {"spk_1": "Patrick"}`),
- reopening the video restores "Patrick" automatically.

## 5. Export

**Export SRT** (or VTT/ASS) in the editor saves with the configured prefix
pattern and the current offset baked into the timings. For a renamed
speaker:

```srt
4
00:00:11,760 --> 00:00:12,720
Patrick: Welcome back to the show.
```

The ASS export contains one style per speaker with distinct colors:

```
Style: Speaker:Patrick,Arial,20,&H007F2A00&,...
Style: Speaker:Marie,Arial,20,&H00E9A6FF&,...
```

and `PlayResX/Y` = the probed video resolution.

## 6. Verify (the acceptance suite)

```bash
cargo test --workspace   # 4 acceptance tests run against fixtures/ when present
```

`tests/acceptance_test.rs` covers: `[Jan]:` cues parse to a colored speaker
and render in sync (AC-2); VTT/ASS round-trips keep speakers/timing, ASS has
per-speaker styles (AC-3); renames flow to every cue and the exported SRT
(AC-5); ±500 ms offset math + project persistence (AC-6).
