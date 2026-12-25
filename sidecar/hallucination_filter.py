"""Hallucination detection for faster-whisper segments (Timbre sidecar).

Why this exists: the Dialogue 2.0 item (16-12-2026) shipped with a repetition
loop plus multilingual garble (Cyrillic/Polish/CJK) at 12:30–12:45 —
faster-whisper's default decode (``condition_on_previous_text=True``, default
thresholds, no post-filters) hallucinated on echo/crosstalk audio and nothing
in the pipeline caught it. The filter, in order of certainty:

1.  **decode knobs** (set in ``transcribe.py``): ``condition_on_previous_text``
    = False plus explicit no-speech/logprob/compression thresholds — prevents
    most loops before they happen.
2.  **per-segment classification** (this module, from ASR metadata):
      - repetition loop    — an n-gram repeated consecutively
      - foreign script     — non-Latin characters in a Latin-script transcript
      - decode fallback    — decode needed high temperature *and* scored low
                             (word-salad that survives the loop check)
      - no-speech          — near-silence that still produced low-grade text
      - blacklist          — the classic silence-hallucination endings
3.  **repair** (in transcribe.py): a suspect window is re-decoded in isolation
    (fresh context, temperature 0.2); a clean retry replaces the segment,
    otherwise it is dropped — except foreign-script, which may be legitimate
    foreign speech and is kept with low confidence when repair fails.
4.  **duplicate collapse**: adjacent near-identical segments (echo artefacts)
    are merged into one cue.

Pure functions only — no sidecar/torch imports — so the unit tests run on any
Python without the heavy dependencies.
"""

from __future__ import annotations

import difflib
import re

# Verdicts returned by classify().
FOREIGN_SCRIPT = "foreign-script"
REPETITION_LOOP = "repetition-loop"
DECODE_FALLBACK = "decode-fallback"
NO_SPEECH = "no-speech"
BLACKLIST = "blacklist"

# Languages whose transcript is expected to be Latin-script; only these get
# the foreign-script check (a Russian transcript must not flag Cyrillic).
LATIN_LANGS = frozenset({
    "en", "nl", "de", "fr", "es", "it", "pt", "ca", "gl", "eu", "cy", "ga",
    "gd", "br", "sv", "no", "nb", "nn", "da", "fi", "is", "fo", "et", "lv",
    "lt", "pl", "cs", "sk", "sl", "hr", "bs", "hu", "ro", "tr", "az", "sq",
    "mt", "af", "sw", "id", "ms", "vi", "tl", "wo", "ln", "qu",
})

# The classic silence/music hallucinations Whisper is known for.
_BLACKLIST_PREFIXES = (
    "thanks for watching", "thanks for listening", "like and subscribe",
    "please subscribe", "subscribe to my channel", "follow me on",
    "amara.org", "subtitles by", "subtitle by", "пожалуйста", "в эфире",
    "さようなら", "앵커", "렌더링",
)

# Unicode ranges that never belong in a Latin-script transcript: Greek,
# Cyrillic, Hebrew, Arabic, Devanagari, Thai, Kana, CJK, Hangul.
_NON_LATIN_RANGES = (
    (0x0370, 0x03FF), (0x0400, 0x04FF), (0x0590, 0x05FF), (0x0600, 0x06FF),
    (0x0900, 0x097F), (0x0E00, 0x0E7F), (0x3040, 0x30FF), (0x3400, 0x4DBF),
    (0x4E00, 0x9FFF), (0xAC00, 0xD7AF), (0xF900, 0xFAFF),
)

# Any of these ratios of non-Latin letters flags the segment for repair.
MIN_FOREIGN_RATIO = 0.01

# Consecutive n-gram repeats that indicate a loop (n → minimum run).
_LOOP_RUNS = {1: 5, 2: 3, 3: 3, 4: 2}


def words(text: str) -> list[str]:
    """Lowercase word tokens (Unicode letters, no underscores)."""
    return re.findall(r"[^\W_]+", (text or "").lower(), re.UNICODE)


def non_latin_ratio(text: str) -> float:
    """Fraction of alphabetic characters outside the Latin script."""
    alpha = [c for c in (text or "") if c.isalpha()]
    if not alpha:
        return 0.0
    bad = sum(1 for c in alpha
              if any(lo <= ord(c) <= hi for lo, hi in _NON_LATIN_RANGES))
    return bad / len(alpha)


def loop_run(text: str) -> tuple[int, int]:
    """Worst consecutive n-gram loop as (n-gram size, run length), (0, 0) if none.

    Genuinely rhetorical repetition ("fear of not having enough, fear of
    losing what…") has gaps between repeats and stays below the thresholds;
    echo artefacts ("daughter came and his daughter came and his…") hit them.
    """
    w = words(text)
    best_n, best_run = 0, 0
    for n, need in _LOOP_RUNS.items():
        i = 0
        while i + n <= len(w):
            run = 1
            while (i + (run + 1) * n <= len(w)
                   and w[i:i + n] == w[i + run * n:i + (run + 1) * n]):
                run += 1
            if run >= need and n * run > best_n * best_run:
                best_n, best_run = n, run
            i += 1
    return best_n, best_run


def normalize(text: str) -> str:
    return " ".join(words(text))


def similar(a: str, b: str) -> float:
    return difflib.SequenceMatcher(None, normalize(a), normalize(b)).ratio()


def classify(text: str,
             avg_logprob: float | None = None,
             no_speech_prob: float | None = None,
             compression_ratio: float | None = None,
             temperature: float | None = None,
             latin_language: bool = True) -> str | None:
    """Return a verdict constant when the segment is suspect, else None.

    All metadata arguments are optional (None = check skipped); ``text``-only
    classification still catches loops, foreign script and the blacklist.
    """
    t = (text or "").strip()
    if not t:
        return None
    low = t.lower()
    for prefix in _BLACKLIST_PREFIXES:
        if low.startswith(prefix) and len(low) <= 80:
            return BLACKLIST
    if latin_language and non_latin_ratio(t) >= MIN_FOREIGN_RATIO:
        return FOREIGN_SCRIPT
    n, _run = loop_run(t)
    if n:
        return REPETITION_LOOP
    if ((temperature or 0.0) > 0.3 and avg_logprob is not None
            and avg_logprob <= -0.85):
        return DECODE_FALLBACK
    if (no_speech_prob is not None and no_speech_prob >= 0.6
            and avg_logprob is not None and avg_logprob <= -1.0):
        return NO_SPEECH
    return None


def should_collapse(prev: dict, cur: dict) -> bool:
    """True when ``cur`` is an echo-duplicate of the adjacent ``prev``.

    Guard rails so genuine short repetitions survive: at least 6 words and
    2 seconds, near-zero gap, high text similarity, and (when speaker labels
    exist) the same speaker.
    """
    if not prev or not cur:
        return False
    gap = float(cur.get("start", 0)) - float(prev.get("end", prev.get("start", 0)))
    if gap < -0.5 or gap > 0.25:
        return False
    if float(cur.get("end", 0)) - float(cur.get("start", 0)) < 2.0:
        return False
    if len(words(cur.get("text", ""))) < 6:
        return False
    ps, cs = prev.get("speaker"), cur.get("speaker")
    if ps and cs and ps != cs:
        return False
    return similar(prev.get("text", ""), cur.get("text", "")) >= 0.85


def collapse_duplicates(segments: list[dict]) -> tuple[list[dict], int]:
    """Merge adjacent echo-duplicates; returns (list, collapsed count).

    The surviving cue keeps the earlier text and extends over the duplicate's
    span, so nothing disappears from the timeline — the duplicated words are
    simply shown once.
    """
    kept: list[dict] = []
    collapsed = 0
    for cur in segments:
        prev = kept[-1] if kept else None
        if prev is not None and should_collapse(prev, cur):
            if float(cur.get("end", 0)) > float(prev.get("end", 0)):
                prev["end"] = cur["end"]
            collapsed += 1
            continue
        kept.append(cur)
    return kept, collapsed
