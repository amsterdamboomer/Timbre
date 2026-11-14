#!/usr/bin/env python3
# -*- coding: utf-8 -*-
"""
clip-bot v0.2 — maak een clip met ondertitels van publieke audio/video.

Basis:
  * bron  = publieke URL (Rumble, of alles wat yt-dlp kent) of lokaal mediabestand
  * uitvoer = video (mp4) of audio (m4a)
  * ondertitels standaard in de gesproken taal; optioneel vertaald (bv. NL)

Alleen standaard aanwezige tools: python3, curl, ffmpeg, whisper-cli, yt-dlp.
Er wordt niets geinstalleerd.

Voorbeelden:
  ./clipbot.py probe "https://rumble.com/v....html"
  ./clipbot.py clip URL -s 5:00 -e 35:00
  ./clipbot.py clip URL -s 5:00 -e 35:00 --mode audio --subs nl --burn
"""

import argparse
import json
import os
import re
import shutil
import subprocess
import sys
import time
import urllib.parse
import urllib.request
from concurrent.futures import ThreadPoolExecutor

PROJECT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
WORK = os.path.join(PROJECT, "work")
OUTDIR = os.path.join(PROJECT, "output")
CACHE = os.path.join(WORK, ".cache")
HOME = os.path.expanduser("~")

UA = ("Mozilla/5.0 (Macintosh; Intel Mac OS X 10_15_7) AppleWebKit/605.1.15 "
      "(KHTML, like Gecko) Version/17.4 Safari/605.1.15")
REFERER = "https://rumble.com/"
WHISPER_MODELS = os.path.join(HOME, ".cache", "whisper-cpp")
DEFAULT_MODEL = "large-v3-turbo"

# Whisper-turbo levert zonder prompt geen interpunctie; deze prompt dwingt dat af.
PROMPTS = {
    "en": "A podcast conversation. Here is the transcript, with punctuation, "
          "capitals and commas.",
}

LINE_CHARS = 42          # tekens per ondertitelregel

# ISO 639-1 -> 639-2 (ffmpeg schrijft de taal-tag alleen met de 3-lettercode weg)
LANG3 = {"en": "eng", "nl": "nld", "de": "deu", "fr": "fra", "es": "spa",
         "it": "ita", "pt": "por", "pl": "pol", "ru": "rus", "uk": "ukr",
         "tr": "tur", "ar": "ara", "zh": "zho", "ja": "jpn", "ko": "kor"}
MAX_CHARS = 84           # max twee regels per cue
MAX_CUE = 7.0            # seconden
MIN_CUE = 1.0


# --------------------------------------------------------------------------- #
# hulpfuncties
# --------------------------------------------------------------------------- #
def log(msg):
    print(msg, file=sys.stderr, flush=True)


def which(name, fallback):
    return shutil.which(name) or fallback


FFMPEG = which("ffmpeg", "/opt/homebrew/bin/ffmpeg")
FFPROBE = which("ffprobe", "/opt/homebrew/bin/ffprobe")
CURL = which("curl", "/usr/bin/curl")
YTDLP = which("yt-dlp", "/opt/homebrew/bin/yt-dlp")
WHISPER = which("whisper-cli", "/opt/homebrew/bin/whisper-cli")


def run(cmd, check=True, capture=False):
    res = subprocess.run(cmd, text=True,
                         stdout=subprocess.PIPE if capture else None,
                         stderr=subprocess.PIPE if capture else None)
    if check and res.returncode != 0:
        raise RuntimeError("commando faalde (%d): %s\n%s" %
                           (res.returncode, " ".join(cmd[:6]), (res.stderr or "")[-800:]))
    return res


def ensure_dirs():
    for d in (WORK, OUTDIR, CACHE):
        os.makedirs(d, exist_ok=True)


def ts(value):
    if isinstance(value, (int, float)):
        return float(value)
    sec = 0.0
    for part in str(value).strip().split(":"):
        sec = sec * 60 + float(part)
    return sec


def hms(sec):
    sec = max(0, int(round(sec)))
    h, rest = divmod(sec, 3600)
    m, s = divmod(rest, 60)
    return "%d:%02d:%02d" % (h, m, s) if h else "%02d:%02d" % (m, s)


def slugify(text, maxlen=60):
    text = re.sub(r"[^\w\s-]", "", text or "", flags=re.UNICODE).strip().lower()
    text = re.sub(r"[\s_]+", "-", text)
    return text[:maxlen].strip("-") or "clip"


def curl_get(url, referer=None, cookie_jar=None, out=None, max_time=120, retries=5):
    """GET via curl: Rumble/CDN blokkeert python-TLS en eist soms een Referer.

    De CDN antwoordt af en toe met een lege reply; daarom retries met backoff.
    """
    last = ""
    for attempt in range(retries):
        cmd = [CURL, "-sS", "-L", "--http1.1", "--max-time", str(max_time), "-A", UA]
        if referer:
            cmd += ["-H", "Referer: " + referer]
        if cookie_jar:
            cmd += ["-c", cookie_jar, "-b", cookie_jar]
        if out and attempt:
            cmd += ["-C", "-"]                     # hervatten bij eerdere afbreking
        if out:
            cmd += ["-o", out, "-w", "%{http_code}"]
        cmd.append(url)
        res = subprocess.run(cmd, text=True, stdout=subprocess.PIPE, stderr=subprocess.PIPE)
        if res.returncode == 0:
            if not out:
                return res.stdout
            code = (res.stdout or "").strip()
            if code in ("200", "206"):
                return out
            last = "HTTP " + code
        else:
            last = res.stderr.strip()[-200:]
        time.sleep(min(8.0, 1.2 * (attempt + 1)))
    raise RuntimeError("curl faalde op %s: %s" % (url[:120], last))


# --------------------------------------------------------------------------- #
# bronnen
# --------------------------------------------------------------------------- #
def resolve_rumble(url):
    """Rumble: pagina -> embed -> HLS-master (cookies + Referer verplicht)."""
    ensure_dirs()
    jar = os.path.join(CACHE, "rumble-cookies.txt")
    html = curl_get(url, cookie_jar=jar, referer="https://rumble.com/", max_time=90)

    m = re.search(r"embed/(v[0-9a-z]+)", html)
    if not m:
        raise RuntimeError("geen embed-id gevonden op de Rumble-pagina")
    embed_id = m.group(1)
    embed = curl_get("https://rumble.com/embed/%s/" % embed_id,
                     cookie_jar=jar, referer="https://rumble.com/")

    title = None
    mt = re.search(r'"title"\s*:\s*"([^"]{3,200})"', embed) or \
         re.search(r"<title>([^<]+)</title>", html)
    if mt:
        title = mt.group(1)
        if "\\u" in title:
            title = title.encode().decode("unicode_escape", "ignore")

    hls = re.search(r'"hls"\s*:\s*\{[^{}]*?"url"\s*:\s*"([^"]+\.m3u8[^"]*)"', embed)
    if not hls:
        hls = re.search(r'(https?:\\?/\\?/[^"\']*playlist\.m3u8[^"\']*)', embed)
    if not hls:
        raise RuntimeError("geen HLS-playlist in de embed-pagina")
    hls_url = hls.group(1).replace("\\/", "/")

    dur = 0.0
    md = re.search(r'"duration"\s*:\s*"?PT(?:(\d+)H)?(?:(\d+)M)?(?:(\d+)S)?', embed)
    if md:
        dur = int(md.group(1) or 0) * 3600 + int(md.group(2) or 0) * 60 + int(md.group(3) or 0)

    return {"provider": "rumble", "url": url, "embed_id": embed_id, "title": title,
            "hls": hls_url, "duration": dur, "cookie_jar": jar}


def hls_variants(master_url, referer, jar):
    txt = curl_get(master_url, referer=referer, cookie_jar=jar)
    variants, pending = [], None
    for line in [l.strip() for l in txt.splitlines() if l.strip()]:
        if line.startswith("#EXT-X-STREAM-INF"):
            res = re.search(r"RESOLUTION=(\d+)x(\d+)", line)
            bw = re.search(r"BANDWIDTH=(\d+)", line)
            pending = {"width": int(res.group(1)) if res else 0,
                       "height": int(res.group(2)) if res else 0,
                       "bandwidth": int(bw.group(1)) if bw else 0}
        elif pending is not None and not line.startswith("#"):
            pending["url"] = urllib.parse.urljoin(master_url, line)
            variants.append(pending)
            pending = None
    return variants


def hls_segments(variant_url, referer, jar):
    txt = curl_get(variant_url, referer=referer, cookie_jar=jar)
    segs, dur, pending = [], 0.0, None
    for line in txt.splitlines():
        line = line.strip()
        if line.startswith("#EXTINF:"):
            pending = float(line.split(":", 1)[1].split(",")[0])
        elif line and not line.startswith("#"):
            segs.append({"url": urllib.parse.urljoin(variant_url, line),
                         "dur": pending or 0.0, "t0": dur})
            dur += pending or 0.0
            pending = None
    return segs, dur


def _valid_ts(path):
    """MPEG-TS-controle: 188-byte packets en een sync-byte aan het begin."""
    try:
        size = os.path.getsize(path)
    except OSError:
        return False
    if size < 2000 or size % 188 != 0:
        return False
    with open(path, "rb") as fh:
        return fh.read(1) == b"G"


def download_window(segments, t0, t1, out_dir, referer, jar, workers=8):
    """Download de segmenten die [t0,t1] raken en plak ze aan elkaar (TS-concat)."""
    picked = [s for s in segments if s["t0"] + s["dur"] > t0 and s["t0"] < t1]
    if not picked:
        raise RuntimeError("geen segmenten in het opgegeven bereik")
    start_offset = picked[0]["t0"]
    total = sum(s["dur"] for s in picked)

    raw_dir = os.path.join(out_dir, "segs")
    os.makedirs(raw_dir, exist_ok=True)

    def fetch(item):
        idx, seg = item
        path = os.path.join(raw_dir, "%05d.ts" % idx)
        if _valid_ts(path):
            return path
        tmp = path + ".part"                   # pas hernoemen als de download slaagt
        curl_get(seg["url"], referer=referer, cookie_jar=jar, out=tmp, max_time=180)
        os.replace(tmp, path)
        if not _valid_ts(path):
            raise RuntimeError("segment %d is geen geldige MPEG-TS" % idx)
        return path

    log("  %d segmenten downloaden (%s - %s)" %
        (len(picked), hms(start_offset), hms(start_offset + total)))
    paths = []
    with ThreadPoolExecutor(max_workers=workers) as pool:
        for path in pool.map(fetch, enumerate(picked)):
            paths.append(path)

    combined = os.path.join(out_dir, "window.ts")
    with open(combined, "wb") as fh:
        for p in paths:
            with open(p, "rb") as src:
                shutil.copyfileobj(src, fh, 1024 * 1024)
    return combined, start_offset


def resolve_media(url):
    if "rumble.com" in url:
        info = resolve_rumble(url)
        variants = hls_variants(info["hls"], REFERER, info["cookie_jar"])
        info["variants"] = variants or [{"width": 0, "height": 0, "bandwidth": 0,
                                         "url": info["hls"]}]
        return info
    res = run([YTDLP, "-J", "--no-warnings", url], capture=True)
    meta = json.loads(res.stdout)
    return {"provider": meta.get("extractor_key", "generic"), "url": url,
            "title": meta.get("title"), "duration": meta.get("duration"),
            "ytdlp": True}


# --------------------------------------------------------------------------- #
# transcriptie
# --------------------------------------------------------------------------- #
def model_path(name):
    path = name if os.path.isabs(name) else os.path.join(WHISPER_MODELS, "ggml-%s.bin" % name)
    if not os.path.exists(path):
        raise RuntimeError("whisper-model niet gevonden: %s" % path)
    return path


def detect_language(wav, model=DEFAULT_MODEL, seconds=45):
    """Korte detectie op het eerste stuk audio (whisper -dl)."""
    probe = wav.replace(".wav", "_probe.wav")
    run([FFMPEG, "-hide_banner", "-loglevel", "error", "-t", str(seconds),
         "-i", wav, "-c", "copy", "-y", probe])
    res = run([WHISPER, "-m", model_path(model), "-f", probe, "-dl"], check=False, capture=True)
    both = (res.stdout or "") + (res.stderr or "")
    m = re.search(r"detected language:\s*([a-z]{2,3})", both, re.I)
    return m.group(1).lower() if m else "en"


def transcribe(wav, out_base, lang="auto", model=DEFAULT_MODEL):
    """Whisper -> .srt + volledige json (met woordtijden)."""
    if lang in (None, "auto"):
        lang = detect_language(wav, model)
        log("      taal gedetecteerd: %s" % lang)
    cmd = [WHISPER, "-m", model_path(model), "-f", wav, "-osrt", "-oj", "-ojf",
           "-of", out_base, "-l", lang, "-pp"]
    prompt = PROMPTS.get(lang)
    if prompt:
        cmd += ["--prompt", prompt]
    res = run(cmd, check=False, capture=True)
    if not os.path.exists(out_base + ".json"):
        raise RuntimeError("whisper gaf geen uitvoer: %s" % (res.stderr or "")[-500:])
    return out_base + ".json", lang


def words_from_json(path):
    """whisper-json -> [(start, end, woord)] op basis van tokentijden."""
    data = json.load(open(path, encoding="utf-8"))
    words = []
    for seg in data["transcription"]:
        for tok in seg.get("tokens", []):
            text = tok["text"]
            if text.startswith("[") and text.endswith("]"):
                continue
            start = tok["offsets"]["from"] / 1000.0
            end = tok["offsets"]["to"] / 1000.0
            if words and not text.startswith(" ") and not words[-1]["text"].endswith(" "):
                words[-1]["text"] += text          # sub-woord aanelkaar plakken
                words[-1]["end"] = max(words[-1]["end"], end)
            else:
                words.append({"start": start, "end": max(end, start + 0.02),
                              "text": text.lstrip()})
    return [w for w in words if w["text"].strip()]


def build_cues(words):
    """Woorden -> leesbare cues van max 2 regels, met punctuatie als breekpunt."""
    cues, cur = [], []

    def flush():
        if not cur:
            return
        text = " ".join(w["text"] for w in cur).strip()
        text = re.sub(r"\s+", " ", text)
        if text:
            cues.append({"start": cur[0]["start"], "end": cur[-1]["end"],
                         "text": text, "words": list(cur)})
        cur.clear()

    for i, w in enumerate(words):
        cur.append(w)
        text = " ".join(x["text"] for x in cur)
        nxt = words[i + 1] if i + 1 < len(words) else None
        gap = (nxt["start"] - w["end"]) if nxt else 99
        dur = w["end"] - cur[0]["start"]
        end_sentence = w["text"][-1:] in ".!?" and len(text) > 18
        if (end_sentence or gap > 1.0 or dur > MAX_CUE or len(text) > MAX_CHARS - 8):
            flush()

    out = []
    for cue in cues:
        out.extend(_wrap_cue(cue))
    return _clean(out)


def _wrap_cue(cue):
    """Splits een lange cue in stukken van max 2 regels, breek bij voorkeur na leesteken."""
    text = cue["text"]
    if len(text) <= LINE_CHARS:
        return [{"start": cue["start"], "end": cue["end"], "text": text}]
    words = cue.get("words")
    if not words:
        return [{"start": cue["start"], "end": cue["end"], "text": _two_lines(text)}]

    def length(group):
        return len(" ".join(w["text"] for w in group))

    groups, cur = [], []
    for w in words:
        cur.append(w)
        if length(cur) >= MAX_CHARS - 12:
            cut = None
            for i in range(len(cur) - 1, 0, -1):
                if cur[i - 1]["text"][-1:] in ",.!?;:" and length(cur[:i]) >= LINE_CHARS - 8:
                    cut = i
                    break
            if cut:
                groups.append(cur[:cut])
                cur = cur[cut:]
            else:
                groups.append(cur)
                cur = []
    if cur:
        groups.append(cur)

    if len(groups) == 1:
        return [{"start": cue["start"], "end": cue["end"], "text": _two_lines(text)}]

    out = []
    for group in groups:
        piece = " ".join(w["text"] for w in group)
        out.append({"start": max(cue["start"], group[0]["start"]),
                    "end": min(cue["end"], group[-1]["end"]),
                    "text": _two_lines(piece)})
    return out


def _two_lines(text):
    words = text.split()
    if len(words) < 4:
        return text
    best, best_score = len(words) // 2, 1e9
    for i in range(1, len(words)):
        a = " ".join(words[:i])
        b = " ".join(words[i:])
        if len(a) > LINE_CHARS or len(b) > LINE_CHARS:
            continue
        score = abs(len(a) - len(b))
        if score < best_score:
            best, best_score = i, score
    return " ".join(words[:best]) + "\n" + " ".join(words[best:])


def _clean(cues):
    """Flitsers opruimen en overlappen corrigeren."""
    out = []
    for cue in cues:
        cue["text"] = re.sub(r"\s*\n\s*", "\n", cue["text"]).strip()
        if not cue["text"] or len(re.sub(r"\W", "", cue["text"])) < 2:
            continue
        if cue["end"] - cue["start"] < 0.4:
            continue
        cue["end"] = max(cue["end"], cue["start"] + MIN_CUE)
        if out and out[-1]["end"] > cue["start"]:
            out[-1]["end"] = cue["start"] - 0.02
            if out[-1]["end"] - out[-1]["start"] < 0.6:
                out.pop()
        out.append(cue)
    return out


def write_srt(cues, path):
    def fmt(t):
        t = max(0.0, t)
        h, m = int(t // 3600), int((t % 3600) // 60)
        s = t % 60
        return "%02d:%02d:%02d,%03d" % (h, m, int(s), int(round((s - int(s)) * 1000)))

    with open(path, "w", encoding="utf-8") as fh:
        for i, cue in enumerate(cues, 1):
            fh.write("%d\n%s --> %s\n%s\n\n" %
                     (i, fmt(cue["start"]), fmt(cue["end"]), cue["text"]))
    return path


def shift_cues(cues, offset, limit=None):
    out = []
    for cue in cues:
        start, end = cue["start"] - offset, cue["end"] - offset
        if end - 0.4 <= 0 or (limit and start > limit):
            continue
        out.append({"start": max(0.0, start), "end": end, "text": cue["text"]})
    return out


# --------------------------------------------------------------------------- #
# vertalen
# --------------------------------------------------------------------------- #
def translate_cues(cues, target, source="en", backend="auto"):
    if source == target:
        return cues
    if backend in ("auto", "argos"):
        try:
            return _translate_argos(cues, target, source)
        except Exception as exc:                      # noqa: BLE001
            if backend == "argos":
                raise
            log("  argos niet beschikbaar (%s) -> ollama" % str(exc)[:90])
    return _translate_ollama(cues, target)


def _translate_argos(cues, target, source):
    from argostranslate import translate as argos                    # type: ignore
    langs = argos.get_installed_languages()
    src = next(l for l in langs if l.code == source)
    dst = next(l for l in langs if l.code == target)
    fn = src.get_translation(dst)
    return [{"start": c["start"], "end": c["end"],
             "text": fn.translate(c["text"].replace("\n", " "))} for c in cues]


def _translate_ollama(cues, target, model=None, batch=20):
    model = model or os.environ.get("CLIPBOT_OLLAMA_MODEL", "swift:latest")
    names = {"nl": "Dutch", "en": "English", "de": "German", "fr": "French",
             "es": "Spanish", "it": "Italian", "pt": "Portuguese"}
    out = []
    for i in range(0, len(cues), batch):
        chunk = cues[i:i + batch]
        numbered = "\n".join("%d| %s" % (n + 1, c["text"].replace("\n", " ").strip())
                             for n, c in enumerate(chunk))
        prompt = ("Translate these subtitle lines to %s. Keep the numbering 'n|'. "
                  "Output only the translated lines, nothing else.\n\n%s"
                  % (names.get(target, target), numbered))
        payload = json.dumps({"model": model, "prompt": prompt, "stream": False,
                              "options": {"temperature": 0}}).encode()
        req = urllib.request.Request("http://127.0.0.1:11434/api/generate", payload,
                                     {"Content-Type": "application/json"})
        with urllib.request.urlopen(req, timeout=900) as resp:
            text = json.loads(resp.read())["response"]
        mapping = {}
        for line in text.splitlines():
            m = re.match(r"\s*(\d+)\s*\|\s*(.+)", line)
            if m:
                mapping[int(m.group(1))] = m.group(2).strip()
        for n, cue in enumerate(chunk, 1):
            out.append({"start": cue["start"], "end": cue["end"],
                        "text": mapping.get(n, cue["text"])})
        log("  vertaald %d/%d" % (min(i + batch, len(cues)), len(cues)))
    return out


# --------------------------------------------------------------------------- #
# clippen
# --------------------------------------------------------------------------- #
def cut_clip(src, start_in_src, duration, dest, mode="video", burnsrt=None,
             softsrt=None, subtitle_lang="und", accurate=True, crf=20):
    cmd = [FFMPEG, "-hide_banner", "-loglevel", "error", "-stats",
           "-ss", "%.3f" % start_in_src, "-i", src]
    if softsrt:
        cmd += ["-i", softsrt]
    cmd += ["-t", "%.3f" % duration]
    if mode == "audio":
        cmd += ["-map", "0:a:0", "-vn", "-c:a", "aac", "-b:a", "192k"]
        if softsrt:
            cmd += ["-map", "1:0", "-c:s", "mov_text",
                    "-metadata:s:s:0", "language=" + subtitle_lang]
    else:
        cmd += ["-map", "0:v:0", "-map", "0:a:0"]
        if burnsrt:
            style = ("FontName=Helvetica,FontSize=17,Bold=0,Outline=1.4,Shadow=0,"
                     "MarginV=24,Alignment=2")
            esc = burnsrt.replace("\\", "/").replace(":", r"\:").replace("'", r"\'")
            cmd += ["-vf", "subtitles='%s':force_style='%s'" % (esc, style),
                    "-c:v", "libx264", "-preset", "veryfast", "-crf", str(crf),
                    "-pix_fmt", "yuv420p"]
        elif accurate:
            cmd += ["-c:v", "libx264", "-preset", "veryfast", "-crf", str(crf),
                    "-pix_fmt", "yuv420p"]
        else:
            cmd += ["-c:v", "copy"]
        cmd += ["-c:a", "aac", "-b:a", "192k"]
        if softsrt:
            cmd += ["-map", "1:0", "-c:s", "mov_text",
                    "-metadata:s:s:0", "language=" + subtitle_lang]
    cmd += ["-movflags", "+faststart", "-y", dest]
    run(cmd)
    return dest


# --------------------------------------------------------------------------- #
# commando's
# --------------------------------------------------------------------------- #
def cmd_probe(args):
    info = resolve_media(args.url)
    out = {"provider": info.get("provider"), "title": info.get("title"),
           "duur": hms(info["duration"]) if info.get("duration") else None,
           "hls": info.get("hls"),
           "varianten": [{"hoogte": v["height"], "kbps": v["bandwidth"] // 1000}
                         for v in info.get("variants", [])]}
    print(json.dumps(out, indent=2, ensure_ascii=False))


def cmd_clip(args):
    ensure_dirs()
    start, end = ts(args.start), ts(args.end)
    if end <= start:
        raise SystemExit("einde moet na start liggen")
    duration = end - start

    log("[1/6] bron ophalen")
    info = resolve_media(args.url)
    title = info.get("title") or "clip"
    log("      %s" % title)

    workdir = os.path.join(WORK, slugify(title, 40),
                           "%s-%s" % (hms(start).replace(":", ""),
                                       hms(end).replace(":", "")))
    os.makedirs(workdir, exist_ok=True)

    # --- 2. media binnenhalen
    if info.get("ytdlp"):
        log("[2/6] downloaden via yt-dlp (%s - %s)" % (hms(start), hms(end)))
        base = os.path.join(workdir, "source")
        run([YTDLP, "-f", "bv*[height<=%d]+ba/b[height<=%d]/b" % (args.height, args.height),
             "--download-sections", "*%s-%s" % (hms(start), hms(end)),
             "--force-keyframes-at-cuts", "--no-warnings", "-o", base + ".%(ext)s",
             args.url])
        cands = sorted(os.path.join(workdir, f) for f in os.listdir(workdir)
                       if f.startswith("source."))
        window_ts, source_t0 = cands[0], start
    else:
        variants = sorted(info["variants"], key=lambda v: (v["height"], v["bandwidth"]))
        pick = None
        for v in variants:
            if v["height"] and v["height"] <= args.height:
                pick = v
        pick = pick or variants[0]
        log("[2/6] downloaden %dp (%s - %s)" % (pick["height"], hms(start), hms(end)))
        segs, _ = hls_segments(pick["url"], REFERER, info["cookie_jar"])
        window_ts, source_t0 = download_window(segs, start, end, workdir,
                                               REFERER, info["cookie_jar"])

    # --- 3. audio
    wav = os.path.join(workdir, "audio16k.wav")
    log("[3/6] audiospoor")
    run([FFMPEG, "-hide_banner", "-loglevel", "error", "-i", window_ts,
         "-vn", "-ac", "1", "-ar", "16000", "-c:a", "pcm_s16le", "-y", wav])

    # --- 4. transcriptie
    json_path = os.path.join(workdir, "subs_%s.json" % (args.lang or "auto"))
    srt_base = os.path.splitext(json_path)[0]
    if not os.path.exists(json_path) or args.force:
        log("[4/6] transcriberen (whisper %s)" % args.model)
        json_path, spoken_lang = transcribe(wav, srt_base, lang=args.lang, model=args.model)
    else:
        spoken_lang = args.lang if args.lang not in (None, "auto") else "en"
    cues = build_cues(words_from_json(json_path))
    log("      %d ondertitel-cues" % len(cues))

    # --- verschuif naar clip-tijd
    offset = start - source_t0
    cues = shift_cues(cues, offset, limit=duration)
    for cue in cues:
        cue["end"] = min(cue["end"], duration)

    # einde bij voorkeur op een afgeronde zin leggen (binnen de marge)
    if args.snap and cues:
        tolerance = args.snap
        last_end = duration
        for cue in reversed(cues):
            if duration - cue["end"] > tolerance:
                break
            if cue["text"].rstrip()[-1:] in ".!?":
                last_end = cue["end"] + 0.35
                break
        if last_end < duration - 0.2:
            log("      einde bijgesteld van %s naar %s (afgeronde zin)" %
                (hms(duration), hms(last_end)))
            duration = last_end
            cues = [c for c in cues if c["start"] < duration]

    name = args.name or "%s_%s-%s" % (slugify(title, 45),
                                      hms(start).replace(":", ""), hms(end).replace(":", ""))
    ext = "m4a" if args.mode == "audio" else "mp4"
    out_media = os.path.join(OUTDIR, name + "." + ext)

    # --- 5. ondertitels in doeltaal
    subs_lang = (args.subs or "auto").lower()
    want = spoken_lang if subs_lang in ("auto", "spoken", "src", "same") else subs_lang
    if want == spoken_lang:
        final_cues = cues
    else:
        log("[5/6] vertalen %s -> %s" % (spoken_lang, want))
        try:
            final_cues = translate_cues(cues, want, source=spoken_lang)
        except Exception as exc:                       # noqa: BLE001
            log("  ! vertaling mislukt (%s) — brontaal gebruikt" % str(exc)[:120])
            final_cues, want = cues, spoken_lang

    suffix = ".srt" if want == spoken_lang else ".%s.srt" % want
    subs_out = os.path.join(OUTDIR, name + suffix)
    write_srt(final_cues, subs_out)
    # altijd ook de brontaal bewaren
    src_subs = os.path.join(OUTDIR, name + ".srt")
    if src_subs != subs_out:
        write_srt(cues, src_subs)

    # --- 6. clip
    log("[6/6] clip maken -> %s" % out_media)
    cut_clip(window_ts, offset, duration, out_media, mode=args.mode,
             burnsrt=subs_out if args.burn else None,
             softsrt=None if args.burn else subs_out,
             subtitle_lang=LANG3.get(want, "und"),
             accurate=not args.fast)

    manifest = {"titel": title, "bron": args.url, "start": hms(start), "end": hms(end),
                "duur": hms(duration), "modus": args.mode, "taal_gesproken": spoken_lang,
                "ondertitels": want, "bestand": out_media, "srt": subs_out,
                "model": args.model, "gebrand": bool(args.burn)}
    with open(os.path.join(OUTDIR, name + ".json"), "w", encoding="utf-8") as fh:
        json.dump(manifest, fh, indent=2, ensure_ascii=False)
    log("klaar")
    print(out_media)


def cmd_subs(args):
    ensure_dirs()
    base = os.path.splitext(args.file)[0]
    json_path, lang = transcribe(args.file, base, lang=args.lang, model=args.model)
    write_srt(build_cues(words_from_json(json_path)), base + ".srt")
    print(base + ".srt")


def main():
    ap = argparse.ArgumentParser(description="clip-bot — clips met ondertitels")
    sub = ap.add_subparsers(dest="cmd", required=True)

    p = sub.add_parser("probe", help="bron inspecteren")
    p.add_argument("url")
    p.set_defaults(func=cmd_probe)

    c = sub.add_parser("clip", help="clip maken")
    c.add_argument("url", help="publieke URL")
    c.add_argument("-s", "--start", default="0:00")
    c.add_argument("-e", "--end", required=True)
    c.add_argument("--mode", choices=["video", "audio"], default="video")
    c.add_argument("--subs", default="auto",
                   help="taal ondertitels: auto (=gesproken taal), nl, en, ...")
    c.add_argument("--lang", default="auto", help="gesproken taal (auto = detectie)")
    c.add_argument("--model", default=DEFAULT_MODEL)
    c.add_argument("--height", type=int, default=720)
    c.add_argument("--burn", action="store_true", help="ondertitels in beeld branden")
    c.add_argument("--fast", action="store_true", help="snijden zonder hercoderen")
    c.add_argument("--name", help="bestandsnaam zonder extensie")
    c.add_argument("--force", action="store_true", help="transcriptie opnieuw doen")
    c.add_argument("--snap", type=float, default=15.0, metavar="SEC",
                   help="einde op afgeronde zin leggen binnen N sec (0 = uit)")
    c.set_defaults(func=cmd_clip)

    s = sub.add_parser("subs", help="ondertitels bij bestaand bestand")
    s.add_argument("file")
    s.add_argument("--lang", default="auto")
    s.add_argument("--model", default=DEFAULT_MODEL)
    s.set_defaults(func=cmd_subs)

    args = ap.parse_args()
    args.func(args)


if __name__ == "__main__":
    main()
