"""Word-level cue synchronisation — make the subtitle track the speaker.

Built from the 2026-12-27 analysis session (proposal accepted by Patrick;
implementation prepared while his reference run was in flight — the running
sidecar already has the old code loaded, so nothing was disturbed).

The legacy pass (``transcribe.split_by_speaker_words``) is kept untouched
for A/B comparison; this module is the new default (``MYVIDEO_SYNC``, env
toggle: ``0``/``false``/``no`` restores the legacy behaviour for a job).

What it changes, and why:

1. **Cue bounds come from the alignment word timestamps.** faster-whisper
   segment bounds are coarse: a segment can end seconds after the speaker
   stopped (VAD silence tail up to ~2 s) and start late. After whisperx
   alignment every word has exact start/end, so a cue starts at its first
   word (minus a small PRE_ROLL) and ends at its last word (plus a small
   POST_ROLL). The legacy pass only did this for *split* runs; whole-segment
   cues kept the coarse bounds. Unaligned words (whisperx can score a word
   as unmatchable — often numbers: "2007,", "1862"; the first A/B run
   lost 53 words to this) are kept in the cue text, attached to their
   timed neighbour — complete text, exact timing.
2. **Speaker-flap stabilisation.** pyannote sometimes flips the label for a
   short stretch in the middle of one continuous utterance (a run of ≤ 2
   words or ≤ 0.8 s wedged between two runs of the *same other* speaker).
   Those mid-run flips are folded into the surrounding speaker — colour
   stops flapping mid-sentence. A run at the start/end of a segment is never
   re-labelled, and unknown (None) labels are never overwritten.
3. **Stray single-word blips fold** exactly like the legacy pass (one word
   AND < 0.5 s → neighbouring run), preserving its proven behaviour.
4. **Long cues chunk at sentence boundaries.** A cue longer than
   MAX_CUE_SEC is split at a sentence-ending word (. ! ? …; falls back to
   , ; :) so the text keeps pace with the speaker instead of sitting as one
   static block. Chunks are word-timed too, never forced mid-word: no valid
   split point (or a chunk would fall below MIN_CHUNK_SEC) → no split.
5. **Metrics** per job (splits, flips fixed, folds, chunks, head/tail trims)
   are returned for the ``[sync]`` stderr audit line, so an A/B run can be
   judged on numbers, not just feel.

Runs with ``unittest`` (pure functions, no heavy deps):

    cd sidecar && .venv/bin/python -m unittest test_speaker_sync -v
"""

from __future__ import annotations

# Cue bounds: the cue appears a hair after the first word starts and stays
# a hair after the last word ends. Small on purpose — the point is tracking
# the speech, not adding hang time.
PRE_ROLL = 0.08
POST_ROLL = 0.18

# Chunking: cues longer than this get split at sentence punctuation;
# a split piece must be at least this long or the split is skipped.
MAX_CUE_SEC = 6.0
MIN_CHUNK_SEC = 1.2

# Flap stabilisation: a run this small *inside* one segment, wedged between
# two runs of the same other speaker, is treated as a pyannote flap.
MAX_FLIP_WORDS = 2
MAX_FLIP_SEC = 0.8

# Stray-fold thresholds — identical to the legacy split pass (0.5 s / 1 word).
FOLD_MAX_WORDS = 1
FOLD_MAX_SEC = 0.5

# Sentence punctuation for chunk split points (soft = fallback).
PUNCT_END = (".", "!", "?", "…", "।", "。", "؟")
PUNCT_SOFT = (",", ";", ":")


def _prepare_words(seg: dict) -> tuple[list[dict], int]:
    """Timed words carrying their unaligned neighbours as text.

    whisperx alignment can fail on individual words (start/end None —
    often numbers); dropping them shortens the cue text ("And then in
    I became aware" instead of "And then in 2007, I became aware").
    Instead each timed word carries the unaligned words that sat before
    it in the original order as ``extra_before`` (the trailing rest lands
    as ``extra_after`` on the last timed word), so timing stays exact while
    the text stays complete. Empty-text words are noise and are dropped.

    Returns (timed_words, n_recovered).
    """
    timed: list[dict] = []
    pending: list[str] = []
    recovered = 0
    for w in seg.get("words") or []:
        text = str(w.get("word", "")).strip()
        if not text:
            continue
        if w.get("start") is None or w.get("end") is None:
            pending.append(text)
            recovered += 1
            continue
        entry = dict(w)
        entry["word"] = text
        entry["extra_before"] = pending
        pending = []
        timed.append(entry)
    if pending and timed:
        timed[-1].setdefault("extra_after", []).extend(pending)
    return timed, recovered


def _runs(words: list[dict]) -> list[list[dict]]:
    """Consecutive same-speaker word runs (same semantics as the legacy
    pass: None labels group with None, any change starts a new run)."""
    if not words:
        return []
    runs, cur = [], [words[0]]
    for w in words[1:]:
        if w.get("speaker") == cur[-1].get("speaker"):
            cur.append(w)
        else:
            runs.append(cur)
            cur = [w]
    runs.append(cur)
    return runs


def _run_start(run: list[dict]) -> float:
    return float(run[0]["start"])


def _run_end(run: list[dict]) -> float:
    return float(run[-1]["end"])


def _run_dur(run: list[dict]) -> float:
    return _run_end(run) - _run_start(run)


def _run_text(run: list[dict]) -> str:
    parts: list[str] = []
    for w in run:
        parts.extend(w.get("extra_before") or [])
        parts.append(str(w.get("word", "")).strip())
        parts.extend(w.get("extra_after") or [])
    return " ".join(p for p in parts if p).strip()


def _merge_adjacent(runs: list[list[dict]]) -> list[list[dict]]:
    """Merge neighbouring runs that ended up with the same speaker label."""
    out: list[list[dict]] = []
    for run in runs:
        if out and out[-1][0].get("speaker") == run[0].get("speaker"):
            out[-1].extend(run)
        else:
            out.append(run)
    return out


def _stabilize_flips(runs: list[list[dict]]) -> tuple[list[list[dict]], int]:
    """Fold short mid-segment label flaps into the surrounding speaker.

    A short run (≤ MAX_FLIP_WORDS words or ≤ MAX_FLIP_SEC) at index i with
    the *same other* speaker on both sides is a pyannote flap: re-label it
    and merge. First/last runs of the segment are never re-labelled, and
    None (unknown) labels are never overwritten.
    """
    fixed = 0
    for _ in range(8):  # merges shrink the list; 8 iterations is ample
        changed = False
        for i in range(1, len(runs) - 1):
            prev_sp = runs[i - 1][0].get("speaker")
            next_sp = runs[i + 1][0].get("speaker")
            cur_sp = runs[i][0].get("speaker")
            if prev_sp is None or prev_sp != next_sp or cur_sp == prev_sp:
                continue
            if len(runs[i]) > MAX_FLIP_WORDS and _run_dur(runs[i]) > MAX_FLIP_SEC:
                continue
            for w in runs[i]:
                w["speaker"] = prev_sp
            fixed += 1
            runs = _merge_adjacent(
                runs[: i - 1] + [runs[i - 1] + runs[i]] + runs[i + 1:])
            changed = True
            break
        if not changed:
            break
    return runs, fixed


def _fold_strays(runs: list[list[dict]]) -> tuple[list[list[dict]], int]:
    """Legacy stray-fold (ported verbatim): a single word shorter than
    0.5 s is a blip — fold it into the neighbouring run (previous by
    preference, next at a segment start). Anything longer stands alone."""
    folded = 0
    changed = True
    while changed and len(runs) > 1:
        changed = False
        for i, run in enumerate(runs):
            dur = _run_end(run) - _run_start(run)
            if len(run) <= FOLD_MAX_WORDS and dur < FOLD_MAX_SEC:
                # A blip's label is noise — adopt the target run's label so
                # the folded word stops colouring the whole cue (the legacy
                # pass kept the blip's own label here).
                if i > 0:
                    target_sp = runs[i - 1][0].get("speaker")
                    for w in run:
                        w["speaker"] = target_sp
                    runs[i - 1].extend(run)
                    del runs[i]
                else:
                    target_sp = runs[1][0].get("speaker")
                    for w in run:
                        w["speaker"] = target_sp
                    runs[1] = run + runs[1]
                    del runs[0]
                folded += 1
                changed = True
                break
    return runs, folded


def _punct_candidates(run: list[dict], punct: tuple[str, ...]) -> list[int]:
    """Indices of words that end a chunk-able point (i must leave a
    non-empty right side)."""
    out = []
    for i, w in enumerate(run[:-1]):  # last word can never split
        tail = str(w.get("word", "")).strip()[-1:]
        if tail in punct:
            out.append(i)
    return out


def _chunk_run(run: list[dict]) -> list[list[dict]]:
    """Split a long run at sentence punctuation, closest to the middle.

    Both sides must be at least MIN_CHUNK_SEC, else the candidate is
    rejected; no sentence punctuation → soft punctuation fallback; no valid
    candidate → the run stays whole (never forced mid-word).
    """
    if _run_dur(run) <= MAX_CUE_SEC:
        return [run]
    for punct in (PUNCT_END, PUNCT_SOFT):
        cands = _punct_candidates(run, punct)
        valid = []
        for i in cands:
            left = float(run[i]["end"]) - _run_start(run)
            right = _run_end(run) - float(run[i + 1]["start"])
            if left >= MIN_CHUNK_SEC and right >= MIN_CHUNK_SEC:
                valid.append(i)
        if not valid:
            continue
        mid = (_run_start(run) + _run_end(run)) / 2
        best = min(valid, key=lambda i: abs(float(run[i]["end"]) - mid))
        left, right = run[: best + 1], run[best + 1:]
        if left and right:
            return _chunk_run(left) + _chunk_run(right)
        break
    return [run]


def build_cues(segments: list[dict]) -> tuple[list[dict], dict]:
    """Rebuild cues from alignment word timestamps.

    Returns (cues, metrics). Cues have the same shape the legacy pass
    emits (start/end/text/speaker + ASR metadata), so the rest of the
    pipeline (confidence attach, duplicate collapse) is unchanged.
    Segments without usable word timings pass through untouched (their
    bounds stay the ASR segment's — the honest fallback).
    """
    m = {
        "segments": 0, "cues": 0, "splits": 0, "flipfix": 0,
        "folds": 0, "chunks": 0, "head_trims": 0, "tail_trims": 0,
        "trim_sec": 0.0, "no_words": 0, "recovered_words": 0,
    }
    cues: list[dict] = []
    for seg in segments:
        m["segments"] += 1
        words, recovered = _prepare_words(seg)
        m["recovered_words"] += recovered
        if not words:
            m["no_words"] += 1
            cues.append(seg)
            continue

        runs = _runs(words)
        m["splits"] += max(0, len(runs) - 1)
        runs, flips = _stabilize_flips(runs)
        m["flipfix"] += flips
        runs, folds = _fold_strays(runs)
        m["folds"] += folds
        runs = _merge_adjacent(runs)

        seg_start = float(seg.get("start", _run_start(runs[0])))
        seg_end = float(seg.get("end", _run_end(runs[-1])))
        seg_cues: list[dict] = []

        for run in runs:
            chunks = _chunk_run(run)
            m["chunks"] += max(0, len(chunks) - 1)
            for chunk in chunks:
                text = _run_text(chunk)
                if not text:
                    continue
                start = max(0.0, _run_start(chunk) - PRE_ROLL)
                end = _run_end(chunk) + POST_ROLL
                if end < start:
                    end = start
                cue = {
                    "start": start,
                    "end": end,
                    "text": text,
                    "speaker": chunk[0].get("speaker"),
                    **{k: seg[k] for k in ("avg_logprob", "no_speech_prob",
                                           "compression_ratio", "temperature")
                       if k in seg},
                }
                cues.append(cue)
                seg_cues.append(cue)

        # "Head trim" = the segment's FIRST cue starts LATER than the coarse
        # segment bound (empty lead-in cut off); "tail trim" = its LAST cue
        # ends earlier (silence tail cut off). Measured once per segment:
        # measuring every cue against the segment bounds counted each split
        # or chunk as a full head+tail trim and inflated trim_sec many times
        # over (a 3-cue segment reported 15.3 s where 1.24 s was real).
        if seg_cues:
            head = max(0.0, seg_cues[0]["start"] - seg_start)
            tail = max(0.0, seg_end - seg_cues[-1]["end"])
            if head > 0.3:
                m["head_trims"] += 1
            if tail > 0.3:
                m["tail_trims"] += 1
            m["trim_sec"] += head + tail
    m["cues"] = len(cues)
    return cues, m


def summary(m: dict) -> str:
    """Human-readable one-liner for the [sync] stderr audit log."""
    return (f"segmenten {m['segments']} -> cues {m['cues']} "
            f"(splits {m['splits']}, flipfix {m['flipfix']}, folds {m['folds']}, "
            f"chunks {m['chunks']}), "
            f"head-trims {m['head_trims']}, tail-trims {m['tail_trims']}, "
            f"{m['trim_sec']:.1f}s spraak-staart eraf, zonder woordtiming {m['no_words']}, "
            f"woorden teruggeplakt {m['recovered_words']}")
