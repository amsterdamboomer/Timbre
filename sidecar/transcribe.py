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

Every job's segments pass a hallucination filter (decode knobs + per-segment
classification + isolated repair + echo-duplicate collapse — see
``hallucination_filter.py``; actions are logged to stderr as ``[filter] …``).

Offline-first: the only network traffic is model downloads on first use,
always user-initiated from the app.
"""

from __future__ import annotations

import json
import math
import os
import sys
import traceback

# Filter module lives next to this script (script dir is sys.path[0]).
import hallucination_filter as hf
import speaker_sync as ss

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


# --- hallucination filter (see hallucination_filter.py) -----------------

# Decode knobs: the Dialogue 2.0 hallucination (repetition loop + multilingual
# garble) happened with faster-whisper's defaults, whose
# ``condition_on_previous_text=True`` lets one bad segment poison the next.
# Values mirror the library defaults except the conditioning, so the intent is
# explicit and stable across faster-whisper upgrades.
ASR_DECODE_OPTS = {
    "condition_on_previous_text": False,
    "temperature": (0.0, 0.2, 0.4, 0.6, 0.8, 1.0),
    "no_speech_threshold": 0.6,
    "log_prob_threshold": -1.0,
    "compression_ratio_threshold": 2.4,
}

# Repair passes per job (a very noisy file must not turn into an endless
# re-decode loop); afterwards suspects are dropped/kept without repair.
MAX_REPAIRS = 64

# Eén modelstandaard voor beide modi. De asr_only-terugval gebruikte "small"
# terwijl de whisperx-route "large-v3" pakte: hetzelfde bestand gaf dan ineens
# zwakkere tekst (en meer weggelaten getallen/eigennamen). Overschrijfbaar per
# job (job["model"]) en met MYVIDEO_MODEL.
DEFAULT_MODEL = os.environ.get("MYVIDEO_MODEL", "large-v3")


def _seg_meta(seg) -> dict:
    """Collect the ASR metadata the filter needs from a faster-whisper
    Segment (start/end/text plus the quality signals)."""
    return {
        "start": float(seg.start),
        "end": float(seg.end),
        "text": seg.text,
        "avg_logprob": seg.avg_logprob,
        "no_speech_prob": seg.no_speech_prob,
        "compression_ratio": seg.compression_ratio,
        "temperature": seg.temperature,
    }


def _confidence_of(meta: dict) -> float | None:
    """exp(avg_logprob) clamped to 0–1 (protocol: optional confidence)."""
    lp = meta.get("avg_logprob")
    if lp is None:
        return None
    return round(max(0.0, min(1.0, math.exp(lp))), 2)


def _confidence_list(asr_segs: list[dict]) -> list[tuple[float, float, float | None]]:
    return [(float(s["start"]), float(s["end"]),
             s.get("confidence_override") or _confidence_of(s))
            for s in asr_segs]


def _nearest_confidence(conf_list, start: float) -> float | None:
    """Confidence of the ASR-time segment nearest to ``start`` (alignment
    shifts timings slightly, so match within 0.75 s)."""
    best = min(conf_list, key=lambda c: abs(c[0] - start), default=None)
    if best and abs(best[0] - start) <= 0.75:
        return best[2]
    return None


def _repair_segment(model, audio_data, seg: dict, language) -> list[dict] | None:
    """Re-decode one suspect window in isolation (fresh context, temp 0.2).

    Returns clean replacement segments, or None when the retry itself is
    flagged (then the caller drops the segment or keeps the original).
    """
    pad = 0.25
    a = max(0.0, float(seg["start"]) - pad)
    b = float(seg["end"]) + pad
    chunk = audio_data[int(a * 16000):int(b * 16000)]
    if len(chunk) < 16000 * 0.3:
        return None
    try:
        seg_iter, _info = model.transcribe(
            chunk, language=language or None,
            temperature=0.2, condition_on_previous_text=False,
            vad_filter=False, beam_size=5)
        parts = []
        for s in seg_iter:
            text = s.text.strip()
            if not text:
                continue
            if hf.classify(text, s.avg_logprob, s.no_speech_prob,
                           s.compression_ratio, s.temperature, True):
                return None
            parts.append({"start": a + float(s.start), "end": a + float(s.end),
                          "text": text, "avg_logprob": s.avg_logprob,
                          "no_speech_prob": s.no_speech_prob,
                          "compression_ratio": s.compression_ratio,
                          "temperature": s.temperature})
        return parts or None
    except Exception:
        traceback.print_exc(file=sys.stderr)
        return None


def _apply_hallucination_filter(model, segments: list[dict], audio_data,
                                language, job_id: str) -> tuple[list[dict], dict]:
    """Classify → repair → drop/keep every ASR segment.

    Suspects get one isolated re-decode; a clean retry replaces them, other
    verdicts are dropped, foreign-script is kept with low confidence (it may
    be legitimate foreign speech). Every action is logged to stderr — the
    caller's log captures it as an audit trail.
    """
    latin = (language is None) or (language in hf.LATIN_LANGS)
    kept: list[dict] = []
    suspects = repaired = dropped = 0
    repairs_left = MAX_REPAIRS
    for seg in segments:
        reason = hf.classify(seg.get("text"), seg.get("avg_logprob"),
                             seg.get("no_speech_prob"),
                             seg.get("compression_ratio"),
                             seg.get("temperature"), latin)
        if not reason:
            kept.append(seg)
            continue
        suspects += 1
        span = f"{seg['start']:.1f}s-{seg['end']:.1f}s"
        if repairs_left > 0:
            repairs_left -= 1
            retry = _repair_segment(model, audio_data, seg, language)
        else:
            retry = None
        if retry:
            kept.extend(retry)
            repaired += 1
            print(f"[filter] {span} {reason} -> hersteld "
                  f"({len(retry)} segmenten)", file=sys.stderr)
        elif reason == hf.FOREIGN_SCRIPT:
            seg["confidence_override"] = 0.3
            kept.append(seg)
            print(f"[filter] {span} {reason} -> herstel mislukt, "
                  "behouden met lage confidence", file=sys.stderr)
        else:
            dropped += 1
            print(f"[filter] {span} {reason} -> verwijderd "
                  f"({(seg.get('text') or '')[:60]!r})", file=sys.stderr)
    return kept, {"suspects": suspects, "repaired": repaired, "dropped": dropped}


def split_by_speaker_words(segments: list[dict]) -> list[dict]:
    """Split segments at word-level speaker changes (whisperx diarization).

    A long ASR segment can span a brief interjection of another speaker; with
    a whole-segment label the interjection inherits the main speaker's color
    (Dialogue 2.0 26-12: Teun's "you forgot Patrick" vanished inside one 8 s
    Josh cue). whisperx assigns a speaker per *word* — regroup consecutive
    same-speaker words into their own cues so every speaker keeps their own
    color, regardless of how long the ASR segments are.

    Only truly stray runs fold into the previous run: a single word shorter
    than 0.5 s (a pyannote blip at a switch). Anything else — even a 2-word
    0.6 s interjection — keeps its own cue, so a speaker change never gets
    absorbed into a different speaker's color.
    """
    MIN_SPLIT_SEC = 0.5
    MIN_SPLIT_WORDS = 2

    out: list[dict] = []
    for seg in segments:
        words = seg.get("words") or []
        speakers = {w.get("speaker") for w in words if w.get("speaker")}
        if len(speakers) <= 1 or len(words) < 2:
            out.append(seg)
            continue
        runs, cur = [], [words[0]]
        for w in words[1:]:
            if w.get("speaker") == cur[-1].get("speaker"):
                cur.append(w)
            else:
                runs.append(cur)
                cur = [w]
        runs.append(cur)

        # Fold stray runs (one word AND very short) into the previous run
        # until stable; a longer or multi-word run always stands alone.
        changed = True
        while changed and len(runs) > 1:
            changed = False
            for i, run in enumerate(runs):
                dur = float(run[-1]["end"]) - float(run[0]["start"])
                if len(run) < MIN_SPLIT_WORDS and dur < MIN_SPLIT_SEC:
                    if i > 0:
                        runs[i - 1].extend(run)
                        del runs[i]
                    else:
                        runs[1] = run + runs[1]
                        del runs[0]
                    changed = True
                    break

        for run in runs:
            text = " ".join(str(w.get("word", "")).strip() for w in run).strip()
            if not text:
                continue
            out.append({
                "start": float(run[0]["start"]),
                "end": float(run[-1]["end"]),
                "text": text,
                "speaker": run[0].get("speaker"),
                **{k: seg[k] for k in ("avg_logprob", "no_speech_prob",
                                       "compression_ratio", "temperature")
                   if k in seg},
            })
    return out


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
    model_name = opts.get("model") or DEFAULT_MODEL

    progress(job_id, "asr", 5, f"loading model {model_name} ({device})")
    model = WhisperModel(model_name, device=device, compute_type=compute)
    language = opts.get("language") or None
    audio_data = whisperx.load_audio(audio)
    progress(job_id, "asr", 15, "transcribing")
    chunk_sec = float(opts.get("chunk_minutes") or 0) * 60
    segments = []
    if chunk_sec > 0:
        # Bloksgewijze transcribe met per blok de initial_prompt (prompt-effect
        # vervaagt op lange files). Grenzen liggen op natuurlijke stiltes
        # (silero-VAD) zodat geen zinsnede over een blokgrens gehakt wordt;
        # alleen als er binnen ±90 s geen stilte ≥ 1 s is, valt de grens terug
        # op het vaste raster.
        from faster_whisper.vad import get_speech_timestamps, VadOptions
        total = len(audio_data) / 16000.0
        speech = get_speech_timestamps(audio_data, VadOptions(min_silence_duration_ms=700))
        gaps = [((speech[i][ "end"]) / 16000.0, (speech[i + 1]["start"]) / 16000.0)
                for i in range(len(speech) - 1)
                if (speech[i + 1]["start"] - speech[i]["end"]) / 16000.0 >= 1.0]
        def _snap(x):
            # kies de stilte-gatgrens (eind van het gat) die er het dichtst bij ligt
            cands = [g for g in gaps if min(abs(g[0] - x), abs(g[1] - x)) <= 90.0]
            if not cands:
                return None
            return min(cands, key=lambda g: min(abs(g[0] - x), abs(g[1] - x)))[0]
        bounds = []
        x = 0.0
        while x < total - chunk_sec:
            nxt = x + chunk_sec
            snapped = _snap(nxt) if nxt < total - 0.5 else None
            nxt = snapped if snapped and snapped > x + 30.0 else nxt
            bounds.append((x, nxt))
            x = nxt
        bounds.append((x, None))
        last_pct, detected = 15, (language or None)
        for n, (a0, a1) in enumerate(bounds, 1):
            chunk = audio_data[int(a0 * 16000):int((a1 if a1 is not None else total) * 16000)]
            seg_iter, cinfo = model.transcribe(
                chunk, language=language, vad_filter=True,
                initial_prompt=opts.get("initial_prompt") or None,
                **ASR_DECODE_OPTS)
            detected = cinfo.language or detected
            for s in seg_iter:
                gs, ge = a0 + s.start, a0 + s.end
                if ge - gs < 0.04:  # micro-cue op een blokgrens → weg (opschonen vangt de rest)
                    continue
                segments.append({**_seg_meta(s), "start": gs, "end": ge})
                pct = int(15 + 35 * min(gs / total, 1.0))
                if pct > last_pct:
                    progress(job_id, "asr", pct, f"transcribing (blok {n}/{len(bounds)})")
                    last_pct = pct
            if cancelled(job_id):
                fail(job_id, "cancelled")
                return
            progress(job_id, "asr", int(15 + 35 * min((a1 if a1 is not None else total) / total, 1.0)), f"transcribing (blok {n}/{len(bounds)} klaar)")
        segments.sort(key=lambda x: x["start"])
        duration = total
    else:
        segments_iter, info = model.transcribe(
            audio_data, language=language, vad_filter=True,
            initial_prompt=opts.get("initial_prompt") or None,
            **ASR_DECODE_OPTS)
        duration = max(info.duration or 0.0, 0.001)
        last_pct = 15
        for s in segments_iter:
            segments.append(_seg_meta(s))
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
    segments, fstats = _apply_hallucination_filter(
        model, segments, audio_data, detected, job_id)
    progress(job_id, "asr", 52,
             f"hallucination filter: {fstats['suspects']} suspects, "
             f"{fstats['repaired']} repaired, {fstats['dropped']} dropped")
    asr_segs = segments  # metadata retained for confidence attachment
    result = {"segments": segments, "language": detected}

    try:
        progress(job_id, "align", 55, "aligning word timestamps")
        align_model, meta = whisperx.load_align_model(detected or "en", device)
        # Align copies of the ASR segments (align only needs start/end/text).
        result = whisperx.align(
            [{"start": s["start"], "end": s["end"], "text": s["text"]}
             for s in result["segments"]],
            align_model, meta, audio_data, device,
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

    # Word-level cue sync (proposal 2026-12-27): cue bounds from alignment
    # word timestamps, speaker-flap stabilisation, sentence-boundary
    # chunking. MYVIDEO_SYNC=0 keeps the legacy pass for an A/B reference.
    if os.environ.get("MYVIDEO_SYNC", "1") not in ("0", "false", "no"):
        segments, sync_metrics = ss.build_cues(segments)
        print(f"[sync] {ss.summary(sync_metrics)}", file=sys.stderr)
    else:
        # A/B reference: the legacy pass (pre-sync behaviour).
        segments = split_by_speaker_words(segments)

    conf_list = _confidence_list(asr_segs)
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
            "confidence": seg.get("confidence_override")
                          or _nearest_confidence(conf_list, float(seg["start"])),
        })
        if cancelled(job_id):
            fail(job_id, "cancelled")
            return

    out.sort(key=lambda s: (s["start"], s["end"]))
    out, n_collapsed = hf.collapse_duplicates(out)
    if n_collapsed:
        print(f"[filter] {n_collapsed} echo-duplicaten samengevoegd", file=sys.stderr)
    send({"type": "segments", "id": job_id, "segments": out})
    mode = "whisperx" if any(s["speaker"] for s in out) else "asr_only"
    send({"type": "done", "id": job_id, "mode": mode,
          "language": detected, "num_speakers": num_speakers})


def run_asr_only(job: dict) -> None:
    """faster-whisper without diarization (mode=asr_only)."""
    from faster_whisper import WhisperModel
    from faster_whisper.audio import decode_audio

    job_id = job["id"]
    audio = job["audio_path"]
    model_name = job.get("model") or DEFAULT_MODEL
    device = os.environ.get("MYVIDEO_DEVICE", "cpu")
    compute = os.environ.get("MYVIDEO_COMPUTE", "int8")

    progress(job_id, "asr", 5, f"loading model {model_name} ({device})")
    # Default HF cache (~/.cache/huggingface) — it is also where whisper
    # models from other tools already live on this machine.
    model = WhisperModel(model_name, device=device, compute_type=compute)
    audio_data = decode_audio(audio, sampling_rate=16000)
    segments_iter, info = model.transcribe(
        audio,
        language=job.get("language") or None,
        vad_filter=True,  # QDN convention: VAD-first (MIGRATION §3)
        **ASR_DECODE_OPTS,
    )
    duration = max(info.duration or 0.0, 0.001)

    collected = []
    for seg in segments_iter:
        collected.append(_seg_meta(seg))
        pct = int(10 + 80 * min(seg.end / duration, 1.0))
        progress(job_id, "asr", pct, "transcribing")
        if cancelled(job_id):
            fail(job_id, "cancelled")
            return

    kept, fstats = _apply_hallucination_filter(
        model, collected, audio_data, info.language, job_id)
    progress(job_id, "merge", 95,
             f"hallucination filter: {fstats['suspects']} suspects, "
             f"{fstats['repaired']} repaired, {fstats['dropped']} dropped")

    out = []
    for seg in kept:
        text = (seg.get("text") or "").strip()
        if text:
            out.append({"start": float(seg["start"]), "end": float(seg["end"]),
                        "text": text, "speaker": None,
                        "confidence": seg.get("confidence_override")
                                      or _confidence_of(seg)})
    out.sort(key=lambda s: (s["start"], s["end"]))
    out, n_collapsed = hf.collapse_duplicates(out)
    if n_collapsed:
        print(f"[filter] {n_collapsed} echo-duplicaten samengevoegd", file=sys.stderr)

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
