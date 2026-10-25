#!/usr/bin/env python3
"""MyVideo transcription sidecar (protocol v1 — see PROTOCOL.md).

Reads JSON lines on stdin, writes JSON lines on stdout. Degradation ladder
(the app is told which mode produced the result, AC-4):

1. ``whisperx``  — faster-whisper ASR + alignment + pyannote diarization
                   (real SPEAKER_xx ids; needs the heavy deps + HF token for
                   the gated pyannote models).
2. ``asr_only``  — faster-whisper alone when whisperx/pyannote are unusable
                   (missing deps, no HF token); the app then applies its
                   gap-heuristic fallback and reports it.
3. ``error``     — even ASR failed (missing venv/deps); the app shows a
                   readable message and keeps playback working.

Offline-first: the only network traffic is model downloads on first use,
always user-initiated from the app.
"""

from __future__ import annotations

import json
import os
import sys
import threading
import traceback

PROTOCOL_VERSION = 1

# Cancel flag: set by the stdin watcher thread, polled between chunks.
_cancel_ids: set[str] = set()


def send(obj: dict) -> None:
    sys.stdout.write(json.dumps(obj) + "\n")
    sys.stdout.flush()


def progress(job_id: str, stage: str, percent: int, message: str = "") -> None:
    send({"type": "progress", "id": job_id, "stage": stage,
          "percent": max(0, min(100, int(percent))), "message": message})


def fail(job_id: str, message: str, fatal: bool = False) -> None:
    send({"type": "error", "id": job_id, "message": message, "fatal": fatal})


def probe_capabilities() -> dict:
    modes = {"whisperx": False, "asr_only": False}
    try:
        import faster_whisper  # noqa: F401
        modes["asr_only"] = True
    except Exception:
        return modes
    try:
        import torch  # noqa: F401
        import whisperx  # noqa: F401
        modes["whisperx"] = True
    except Exception:
        pass
    return modes


def watch_stdin_for_cancel() -> None:
    """Belt-and-braces cancellation; the app's kill is the reliable path."""
    try:
        for line in sys.stdin:
            line = line.strip()
            if not line:
                continue
            try:
                msg = json.loads(line)
            except json.JSONDecodeError:
                continue
            if msg.get("type") == "cancel":
                _cancel_ids.add(msg.get("id", ""))
    except Exception:
        pass


def cancelled(job_id: str) -> bool:
    return job_id in _cancel_ids


def model_dir() -> str:
    # QDN convention (MIGRATION §3): models cached under ~/.cache.
    d = os.path.expanduser(os.environ.get("MYVIDEO_MODELS_DIR", "~/.cache/myvideo"))
    os.makedirs(d, exist_ok=True)
    return d


def run_whisperx(job: dict) -> None:
    """Full pipeline: ASR → align → diarize → merged speaker segments."""
    import whisperx

    job_id = job["id"]
    audio = job["audio_path"]
    opts = job
    device = os.environ.get("MYVIDEO_DEVICE", "cpu")
    compute = os.environ.get("MYVIDEO_COMPUTE", "int8")
    model_name = opts.get("model") or "large-v3"

    progress(job_id, "asr", 5, f"loading model {model_name} ({device})")
    model = whisperx.load_model(model_name, device, compute_type=compute,
                                download_root=model_dir())
    language = opts.get("language") or None
    audio_data = whisperx.load_audio(audio)
    progress(job_id, "asr", 15, "transcribing")
    result = model.transcribe(audio_data, batch_size=16, language=language)
    detected = result.get("language")

    progress(job_id, "align", 55, "aligning word timestamps")
    align_model, meta = whisperx.load_align_model(
        result.get("language", "en"), device)
    result = whisperx.align(result["segments"], align_model, meta, audio_data,
                            device, return_char_alignments=False)

    segments = result["segments"]
    num_speakers = None

    if opts.get("diarize", True):
        try:
            progress(job_id, "diarize", 70, "diarizing (pyannote)")
            token = opts.get("hf_token") or os.environ.get("HF_TOKEN")
            pipeline = whisperx.DiarizationPipeline(
                use_auth_token=token, device=device)
            diarize_segments = pipeline(
                audio_data,
                min_speakers=opts.get("min_speakers"),
                max_speakers=opts.get("max_speakers"),
            )
            progress(job_id, "merge", 85, "merging speakers into cues")
            result = whisperx.assign_word_speakers(diarize_segments, result)
            speakers = {s.get("speaker") for s in result["segments"]
                        if s.get("speaker")}
            num_speakers = len(speakers) if speakers else None
            segments = result["segments"]
        except Exception as e:  # diarization is optional — degrade
            traceback.print_exc(file=sys.stderr)
            progress(job_id, "merge", 85,
                     f"diarization unavailable ({e.__class__.__name__}) — "
                     "ASR-only result; the app will apply its fallback")

    out = []
    for seg in segments:
        text = (seg.get("text") or "").strip()
        if not text:
            continue
        out.append({
            "start": float(seg["start"]),
            "end": float(seg["end"]),
            "text": text,
            "speaker": seg.get("speaker"),
        })
        if cancelled(job_id):
            fail(job_id, "cancelled")
            return

    send({"type": "segments", "id": job_id, "segments": out})
    mode = "whisperx" if any(s["speaker"] for s in out) else "asr_only"
    send({"type": "done", "id": job_id, "mode": mode,
          "language": detected, "num_speakers": num_speakers})


def run_asr_only(job: dict) -> None:
    """faster-whisper without diarization (mode=asr_only)."""
    from faster_whisper import WhisperModel

    job_id = job["id"]
    audio = job["audio_path"]
    model_name = job.get("model") or "small"
    device = os.environ.get("MYVIDEO_DEVICE", "cpu")
    compute = os.environ.get("MYVIDEO_COMPUTE", "int8")

    progress(job_id, "asr", 5, f"loading model {model_name} ({device})")
    model = WhisperModel(model_name, device=device, compute_type=compute,
                         download_root=model_dir())
    segments_iter, info = model.transcribe(
        audio,
        language=job.get("language") or None,
        vad_filter=True,  # QDN convention: VAD-first (MIGRATION §3)
    )
    duration = max(info.duration or 0.0, 0.001)

    out = []
    for seg in segments_iter:
        text = seg.text.strip()
        if text:
            out.append({"start": float(seg.start), "end": float(seg.end),
                        "text": text, "speaker": None})
        pct = int(10 + 80 * min(seg.end / duration, 1.0))
        progress(job_id, "asr", pct, "transcribing")
        if cancelled(job_id):
            fail(job_id, "cancelled")
            return

    progress(job_id, "merge", 95, "packing segments")
    send({"type": "segments", "id": job_id, "segments": out})
    send({"type": "done", "id": job_id, "mode": "asr_only",
          "language": info.language, "num_speakers": None})


def handle_job(job: dict) -> None:
    modes = probe_capabilities()
    if modes["whisperx"]:
        try:
            run_whisperx(job)
            return
        except Exception:
            traceback.print_exc(file=sys.stderr)
            # Fall through to faster-whisper only.
    if modes["asr_only"]:
        try:
            run_asr_only(job)
            return
        except Exception as e:
            traceback.print_exc(file=sys.stderr)
            fail(job["id"],
                 f"transcription failed: {e.__class__.__name__}: {e}",
                 fatal=True)
            return
    fail(job["id"],
         "no transcription engine available — run sidecar/setup.sh to "
         "install the models (see README)", fatal=True)


def main() -> int:
    # The app pings at startup; reply with capabilities immediately.
    threading.Thread(target=watch_stdin_for_cancel, daemon=True).start()
    send({"type": "ready", "protocol_version": PROTOCOL_VERSION,
          "modes": probe_capabilities()})

    # Main loop reads job lines (the cancel watcher consumes cancel lines).
    for line in sys.stdin:
        line = line.strip()
        if not line:
            continue
        try:
            msg = json.loads(line)
        except json.JSONDecodeError:
            continue
        mtype = msg.get("type")
        if mtype == "job":
            handle_job(msg)
        elif mtype == "cancel":
            continue  # handled by watcher
        elif mtype == "ping":
            continue  # ready already sent
    return 0


if __name__ == "__main__":
    sys.exit(main())
