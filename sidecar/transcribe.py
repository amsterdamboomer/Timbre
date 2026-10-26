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


def cancelled(job_id: str) -> bool:
    # Cooperative cancel (a "cancel" line seen between chunks); the app's
    # process kill is the authoritative path.
    return job_id in _cancel_ids


def _patch_hub_for_whisperx() -> None:
    """whisperx 3.3.1 / pyannote predate huggingface_hub ≥0.20, which
    renamed ``use_auth_token`` to ``token``. Patch the module-level
    ``hf_hub_download`` references both libraries hold — the pipeline
    config loader (pyannote.audio.core.pipeline) AND the model-weights
    loader (pyannote.audio.core.model; missed by the first patch, which
    made diarization die with a TypeError on the weights fetch)."""
    import huggingface_hub as hh

    orig = hh.hf_hub_download

    def patched(*args, **kwargs):
        if "use_auth_token" in kwargs:
            kwargs["token"] = kwargs.pop("use_auth_token")
        return orig(*args, **kwargs)

    import pyannote.audio.core.model as pm
    import pyannote.audio.core.pipeline as pl
    pm.hf_hub_download = patched
    pl.hf_hub_download = patched


def _patch_torch_for_pyannote() -> None:
    """pyannote 3.1 checkpoints predate torch 2.6's safe-unpickler default
    (``weights_only=True``) and contain a handful of globals (TorchVersion,
    Specifications, Problem, Resolution), dying with UnpicklingError deep
    inside lightning's own torch.load binding — a module-attribute
    monkeypatch does not reach it, but allowlisting the globals does.
    This sidecar only loads checkpoints published by pyannote that the
    user explicitly accepted on huggingface.co."""
    import torch
    from pyannote.audio.core.task import Problem, Resolution, Specifications
    from torch.torch_version import TorchVersion

    torch.serialization.add_safe_globals([TorchVersion, Specifications, Problem, Resolution])


def run_whisperx(job: dict) -> None:
    """Full pipeline: ASR → align → diarize → merged speaker segments.

    ASR runs on faster-whisper's ``WhisperModel`` directly: whisperx 3.1's
    ``load_model`` hub-download path can stall; the direct path is proven
    and whisperx adds the alignment + diarization stages on top of its
    output (whisperx.align accepts plain faster-whisper segments).
    """
    import whisperx
    from faster_whisper import WhisperModel

    job_id = job["id"]
    audio = job["audio_path"]
    opts = job
    device = os.environ.get("MYVIDEO_DEVICE", "cpu")
    compute = os.environ.get("MYVIDEO_COMPUTE", "int8")
    model_name = opts.get("model") or "large-v3"

    progress(job_id, "asr", 5, f"loading model {model_name} ({device})")
    model = WhisperModel(model_name, device=device, compute_type=compute)
    language = opts.get("language") or None
    audio_data = whisperx.load_audio(audio)
    progress(job_id, "asr", 15, "transcribing")
    segments_iter, info = model.transcribe(
        audio_data, language=language, vad_filter=True)
    duration = max(info.duration or 0.0, 0.001)
    last_pct = 15
    segments = []
    for s in segments_iter:
        segments.append({"start": s.start, "end": s.end, "text": s.text})
        # ASR spans 15→50 % (align continues at 55): report real progress
        # so the app's bar moves during the longest stage.
        pct = int(15 + 35 * min(s.end / duration, 1.0))
        if pct > last_pct:
            progress(job_id, "asr", pct, "transcribing")
            last_pct = pct
        if cancelled(job_id):
            fail(job_id, "cancelled")
            return
    detected = info.language
    result = {"segments": segments, "language": detected}

    try:
        progress(job_id, "align", 55, "aligning word timestamps")
        align_model, meta = whisperx.load_align_model(detected or "en", device)
        result = whisperx.align(result["segments"], align_model, meta,
                                audio_data, device,
                                return_char_alignments=False)
        segments = result["segments"]
    except Exception as e:  # alignment is an enhancement — degrade cleanly
        traceback.print_exc(file=sys.stderr)
        progress(job_id, "align", 55,
                 f"alignment unavailable ({e.__class__.__name__}) — "
                 "keeping segment-level timings")

    num_speakers = None

    if opts.get("diarize", True):
        token = opts.get("hf_token") or os.environ.get("HF_TOKEN")
        if not token:
            # pyannote models are gated; without a token the hub fetch can
            # stall — skip fast and let the app apply its fallback.
            progress(job_id, "merge", 70,
                     "diarization skipped — no Hugging Face token "
                     "(set one in Settings); the app will apply its fallback")
        else:
            try:
                progress(job_id, "diarize", 70, "diarizing (pyannote)")
                _patch_hub_for_whisperx()
                _patch_torch_for_pyannote()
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
    # Default HF cache (~/.cache/huggingface) — it is also where whisper
    # models from other tools already live on this machine.
    model = WhisperModel(model_name, device=device, compute_type=compute)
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
    # Single reader: the main loop dispatches every line — a separate
    # watcher thread would race for stdin reads and could swallow jobs.
    send({"type": "ready", "protocol_version": PROTOCOL_VERSION,
          "modes": probe_capabilities()})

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
            _cancel_ids.add(msg.get("id", ""))
        elif mtype == "ping":
            continue  # ready already sent at startup
    return 0


if __name__ == "__main__":
    sys.exit(main())
