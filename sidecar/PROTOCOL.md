# Sidecar Protocol — v1

JSON-lines protocol between the MyVideo app (`crates/transcribe-bridge`) and
the Python sidecar (`transcribe.py`). One JSON object per line, UTF-8, over
the child's **stdin** (app → sidecar) and **stdout** (sidecar → app). Stderr
is log-only (forwarded to the app's tracing log, never parsed).

Transport/lifecycle:

- The app spawns `python3 transcribe.py` with `sidecar/.venv/bin` first on
  `PATH` and `PYTHONUNBUFFERED=1`.
- Handshake: app sends `ping`; sidecar must emit `ready` **at startup**
  (before reading jobs) and within the app's timeout, else the app reports a
  setup error pointing at `sidecar/setup.sh`.
- Cancellation has two paths: the `cancel` message (cooperative — checked
  between chunks) and the app killing the child (authoritative). A killed
  sidecar must never crash the app; the app surfaces a fatal `error` event
  (acceptance AC-7).
- Versioning: `ready.protocol_version` must equal the app's expected version
  (v1). A mismatch is a hard error with a "re-run setup" message.

## App → sidecar

```jsonc
// Submit a job. The audio file is already a 16 kHz mono WAV produced by the
// app's media-tools (QDN flags — MIGRATION §1). All option keys optional
// unless noted.
{"type":"job","id":"<opaque id>","audio_path":"/abs/path.wav",
 "model":"large-v3",            // whisper model tag; default large-v3 in both modes (env MYVIDEO_MODEL overrides)
 "language":"nl",               // ISO 639-1; omit = auto-detect
 "hf_token":"hf_…",             // Hugging Face token for gated pyannote models
 "diarize":true,                // default true
 "min_speakers":2,"max_speakers":4}   // optional hints for pyannote

{"type":"cancel","id":"<opaque id>"}

{"type":"ping"}
```

## Sidecar → app

```jsonc
{"type":"ready","protocol_version":1,"modes":{"whisperx":true,"asr_only":true}}

{"type":"progress","id":"…","stage":"asr","percent":42,"message":"transcribing"}
// stages in order: extract(unused server-side) → asr → align → diarize → merge
// percent: 0–100 whole numbers, monotonic per stage sequence (not per stage).

{"type":"segments","id":"…","segments":[
  {"start":0.0,"end":1.5,"text":"hello","speaker":"SPEAKER_00","confidence":0.9}
]}   // times in seconds; speaker null when diarization was unavailable;
     // confidence optional (0–1, from exp(avg_logprob); 0.3 when a suspect
     // segment survived the hallucination filter unrepairable)

{"type":"done","id":"…","mode":"whisperx|asr_only","language":"en","num_speakers":2}
// mode tells the app which engine produced the result:
//   whisperx  = ASR + pyannote diarization (real speaker ids)
//   asr_only  = no diarization → the app assigns speakers via its
//               gap-heuristic fallback AND reports that in the run output
//               (acceptance AC-4)

{"type":"error","id":"…","message":"human readable","fatal":false}
// fatal=true: job unrecoverable (engine missing, model download failed…).
// fatal=false: warning; the sidecar keeps the process alive.
```

## Degradation ladder (never hard-fail on missing models)

1. `whisperx` — full stack importable (+ HF token when diarize=true).
2. `asr_only` — faster-whisper importable, whisperx/pyannote not (or
   diarization threw): real ASR, `speaker: null` segments.
3. `error(fatal)` — neither importable: app shows "run sidecar/setup.sh".

The app additionally falls back to generic labels (`Speaker 1…N` via the
gap heuristic, `crates/subtitle/src/diarize_fallback.rs`) whenever segments
arrive without speaker ids — the run result always states which mode ran.

## Cue timing (whisperx mode)

After alignment and diarization, cues are rebuilt from the aligned word
timestamps (`speaker_sync.py`, the default since 0.2.2):

- a cue starts 0.08 s before its first word and ends 0.18 s after its last
  one, instead of at the coarse recognizer segment bounds;
- cues longer than 6 s are split at sentence punctuation — never inside a
  word, and never into a piece shorter than 1.2 s;
- a label flip of at most 2 words or 0.8 s wedged between two runs of the
  same other speaker is folded into that speaker;
- words the aligner could not time stay in the cue text.

Neighbouring cues can therefore overlap by up to 0.26 s; the app removes
those overlaps when it receives the transcript (`normalize_cues`). Set the
environment variable `MYVIDEO_SYNC=0` to restore the previous pass
(`transcribe.split_by_speaker_words`) for a side-by-side comparison. Every job
logs one `[sync]` summary line to stderr.

## Performance & privacy notes

- A 1-hour job stays memory-bounded: WhisperX batches internally
  (batch_size=16), faster-whisper streams segments as produced and the
  sidecar forwards them once at end-of-job (single `segments` message; the
  v1 payload for 1 h of speech is a few MB — acceptable, documented).
- Model files download only on first use (user-initiated job) into
  `~/.cache/myvideo`. No telemetry, no other network traffic.
- The HF token is passed per job in `options` (or `HF_TOKEN` env) and never
  logged.
