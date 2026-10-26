#!/usr/bin/env python3
"""Generate Timbre / Shema / Vox brand SVGs in the Pentecost 'etcho' family.

Style tokens are taken from MyChat/branding/v5-emblem.svg (dark navy field,
#2e3160 border, Montserrat 600 wordmark, italic #9aa3c7 tagline). The Timbre
mark deliberately uses *the app's own Okabe-Ito speaker palette* (see
crates/subtitle/src/palette.rs) so the logo is literally the per-speaker
colors the app draws.

Usage: python3 scripts/make_brand.py
Writes SVGs to branding/mark/ ; PNGs are rendered separately with qlmanage.
"""
from pathlib import Path

OUT = Path(__file__).resolve().parent.parent / "branding" / "mark"
OUT.mkdir(parents=True, exist_ok=True)

# --- family style tokens (Pentecost etcho look) ----------------------------
BG0, BG1 = "#1a1d3a", "#101226"      # vertical background gradient
BORDER = "#2e3160"
INK = "#ffffff"                       # wordmark
MUTED = "#9aa3c7"                    # italic tagline
FONT = "Montserrat,'Helvetica Neue',Arial,sans-serif"

# --- the app's real per-speaker colors (palette.rs PALETTE, slots 0..6) -----
SPEAKERS = [
    ("#E69F00", "orange"),
    ("#56B4E9", "sky blue"),
    ("#009E73", "bluish green"),
    ("#F0E442", "yellow"),
    ("#0072B2", "blue"),
    ("#D55E00", "vermilion"),
    ("#CC79A7", "reddish purple"),
]


def bg_defs():
    return f"""<defs>
  <linearGradient id="bg" x1="0" y1="0" x2="0" y2="1">
    <stop offset="0" stop-color="{BG0}"/><stop offset="1" stop-color="{BG1}"/>
  </linearGradient>
  <radialGradient id="glow" cx="0.5" cy="0.46" r="0.55">
    <stop offset="0" stop-color="#56B4E9" stop-opacity="0.28"/>
    <stop offset="1" stop-color="#56B4E9" stop-opacity="0"/>
  </radialGradient>
  <linearGradient id="warm" x1="0" y1="-70" x2="0" y2="70" gradientUnits="userSpaceOnUse">
    <stop offset="0" stop-color="#ffc44d"/><stop offset="0.5" stop-color="#ff8a3d"/>
    <stop offset="1" stop-color="#d61f3c"/>
  </linearGradient>
  <linearGradient id="cool" x1="0" y1="-70" x2="0" y2="70" gradientUnits="userSpaceOnUse">
    <stop offset="0" stop-color="#7cd6ff"/><stop offset="0.5" stop-color="#56B4E9"/>
    <stop offset="1" stop-color="#0072B2"/>
  </linearGradient>
</defs>"""


def frame(size, rx):
    return (
        f'<rect width="{size}" height="{size}" rx="{rx}" fill="url(#bg)"/>'
        f'<rect x="1.5" y="1.5" width="{size-3}" height="{size-3}" rx="{rx-1.5}" '
        f'fill="none" stroke="{BORDER}" stroke-width="2"/>'
    )


def wordmark(text, tagline, size, y_word, y_tag, fs_word, fs_tag, ls):
    return (
        f'<text x="{size/2}" y="{y_word}" text-anchor="middle" fill="{INK}" '
        f'font-family="{FONT}" font-weight="600" font-size="{fs_word}" '
        f'letter-spacing="{ls}">{text}</text>\n'
        f'<text x="{size/2}" y="{y_tag}" text-anchor="middle" fill="{MUTED}" '
        f'font-family="{FONT}" font-size="{fs_tag}" font-style="italic">'
        f'{tagline}</text>'
    )


def envelope(cx, cy, heights, colors, bar_w=16, gap=12, rx=8):
    """A symmetric audio waveform: vertical capsules centered on cy."""
    n = len(heights)
    total = n * bar_w + (n - 1) * gap
    x0 = cx - total / 2
    bars = []
    for i, (h, (col, _name)) in enumerate(zip(heights, colors)):
        x = x0 + i * (bar_w + gap)
        top = cy - h / 2
        bars.append(
            f'<rect x="{x:.1f}" y="{top:.1f}" width="{bar_w}" height="{h:.1f}" '
            f'rx="{rx}" fill="{col}"/>'
        )
    return "".join(bars)


# --- TIMBRE: the 7 per-speaker colors as a live waveform -------------------
def em_timbre(icon=False):
    size = 400
    heights = [42, 78, 108, 84, 128, 58, 92]
    colors = [SPEAKERS[i % len(SPEAKERS)] for i in range(7)]
    mark = envelope(200, 168, heights, colors)
    # a near-white "current speaker" dot rides the tallest bar (speech-now)
    dot = '<circle cx="200" cy="104" r="6.5" fill="#EDEDED" opacity="0.95"/>'
    body = f'<circle cx="200" cy="168" r="150" fill="url(#glow)"/>{mark}{dot}'
    if icon:
        return svg_doc(size, bg_defs() + frame(size, 90) + body, "Timbre icon")
    # emblem: mark + wordmark + tagline
    words = wordmark(
        "TIMBRE", "Every voice, its own name and color.",
        size, 352, 384, 30, 13.5, 12)
    return svg_doc(size, bg_defs() + frame(size, 88) + body + words, "Timbre emblem")


# --- SHEMA: concentric 'hearing' arcs (warm, sibling of Pentecost) ----------
def em_shema(icon=False):
    size = 400
    arcs = []
    for i, r in enumerate([54, 96, 138]):
        op = (0.95 - 0.22 * i)
        w = (3.2 - 0.6 * i)
        arcs.append(
            f'<path d="M {200 - r} 186 A {r} {r} 0 0 1 {200 + r} 186" '
            f'fill="none" stroke="url(#warm)" stroke-width="{w:.1f}" '
            f'opacity="{op:.2f}" stroke-linecap="round"/>')
    core = f'<circle cx="200" cy="186" r="16" fill="url(#warm)"/>' \
           f'<circle cx="200" cy="186" r="7" fill="#fff4d6" opacity="0.85"/>' \
           f'<circle cx="200" cy="186" r="120" fill="url(#glow)"/>'
    body = f'{core}{"".join(arcs)}'
    if icon:
        return svg_doc(size, bg_defs() + frame(size, 90) + body, "Shema icon")
    words = wordmark("SHEMA", "Hear every speaker — in their own name.",
                     size, 352, 384, 30, 13.5, 14)
    return svg_doc(size, bg_defs() + frame(size, 88) + body + words, "Shema emblem")


# --- VOX: a single clean 'V' voice waveform (cool, modern) ------------------
def em_vox(icon=False):
    size = 400
    # nested upward-opening 'V' chevrons = a voice glyph + its echo
    apex = (200, 252)
    vs = []
    for i, (w, h, op) in enumerate([(62, 132, 0.95), (41, 88, 0.7), (25, 54, 0.5)]):
        left = f"M {apex[0]-w} {apex[1]-h} L {apex[0]} {apex[1]} L {apex[0]+w} {apex[1]-h}"
        vs.append(
            f'<path d="{left}" fill="none" stroke="url(#cool)" '
            f'stroke-width="{3.6 - i*0.6}" opacity="{op}" stroke-linecap="round" '
            f'stroke-linejoin="round"/>')
    dots = ('<circle cx="200" cy="176" r="118" fill="url(#glow)"/>'
            '<circle cx="138" cy="150" r="4" fill="#56B4E9" opacity="0.9"/>'
            '<circle cx="262" cy="150" r="4" fill="#7cd6ff" opacity="0.9"/>')
    body = f'{dots}{"".join(vs)}'
    if icon:
        return svg_doc(size, bg_defs() + frame(size, 90) + body, "Vox icon")
    words = wordmark("VOX", "Every voice, named and in color.",
                     size, 352, 384, 32, 13.5, 18)
    return svg_doc(size, bg_defs() + frame(size, 88) + body + words, "Vox emblem")


# --- TIMBRE hero (wide, for a brainfusion landing like /mychat) -------------
def hero():
    W, H = 1200, 460
    heights = [42, 78, 108, 84, 128, 58, 92]
    colors = [SPEAKERS[i % len(SPEAKERS)] for i in range(7)]
    mark = envelope(300, 214, heights, colors, bar_w=22, gap=16, rx=11)
    dot = '<circle cx="300" cy="130" r="9" fill="#EDEDED" opacity="0.95"/>'
    glow = '<circle cx="300" cy="214" r="190" fill="url(#glow)"/>'
    right = f"""
    <text x="560" y="205" fill="{INK}" font-family="{FONT}" font-weight="600" font-size="88" letter-spacing="6">TIMBRE</text>
    <text x="562" y="250" fill="{MUTED}" font-family="{FONT}" font-size="26" font-style="italic">Every voice, its own name and color.</text>
    <text x="562" y="308" fill="#c9d1f0" font-family="{FONT}" font-size="21">Speaker-labeled subtitles, generated locally.</text>
    <text x="562" y="348" fill="#c9d1f0" font-family="{FONT}" font-size="21">One color per speaker — export to SRT · VTT · ASS.</text>
    <text x="562" y="404" fill="{MUTED}" font-family="{FONT}" font-size="15" font-style="italic">Runs on your machine. Nothing leaves it.</text>"""
    svg = (f'<svg xmlns="http://www.w3.org/2000/svg" width="{W}" height="{H}" '
           f'viewBox="0 0 {W} {H}" role="img" aria-label="Timbre — speaker-labeled '
           f'subtitles, one color per speaker">\n{bg_defs()}\n'
           f'<rect width="{W}" height="{H}" rx="22" fill="url(#bg)"/>'
           f'<rect x="1.5" y="1.5" width="{W-3}" height="{H-3}" rx="20.5" '
           f'fill="none" stroke="{BORDER}" stroke-width="2"/>\n{glow}{mark}{dot}{right}\n</svg>')
    return svg


def svg_doc(size, inner, title):
    return (f'<svg xmlns="http://www.w3.org/2000/svg" width="{size}" '
            f'height="{size}" viewBox="0 0 {size} {size}" role="img" '
            f'aria-label="{title}">\n{inner}\n</svg>\n')


if __name__ == "__main__":
    files = {
        "timbre-emblem.svg": em_timbre(icon=False),
        "timbre-icon.svg": em_timbre(icon=True),
        "shema-emblem.svg": em_shema(icon=False),
        "vox-emblem.svg": em_vox(icon=False),
        "timbre-hero.svg": hero(),
    }
    for name, doc in files.items():
        (OUT / name).write_text(doc, encoding="utf-8")
        print("wrote", OUT / name, f"({len(doc)} bytes)")
