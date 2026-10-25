#!/bin/bash
# make_fixture.sh — generate the acceptance-test fixture (mission §8):
# ~2 minutes of video with two alternating synthetic voices (macOS `say`),
# muxed to fixtures/fixture.mp4. Also writes fixture.srt with matching,
# hand-written cues ([Jan]: / Marie:) for AC-2/AC-6 playback checks.
#
# Idempotent: overwrites previous fixtures. Requires macOS (`say`) + ffmpeg.
set -euo pipefail
cd "$(dirname "$0")/.."

OUT_DIR="fixtures"
OUT="$OUT_DIR/fixture.mp4"
SRT="$OUT_DIR/fixture.srt"
TMP="$(mktemp -d)"
trap 'rm -rf "$TMP"' EXIT

# Two clearly different voices: Xander (NL male) and Ellen (NL female).
# Fallbacks for systems with different voice packs.
VOICE_A="Xander"; VOICE_B="Ellen"
say -v ? 2>/dev/null | grep -qi "^$VOICE_A " || VOICE_A="Alex"
say -v ? 2>/dev/null | grep -qi "^$VOICE_B " || VOICE_B="Samantha"
echo "· voices: A=$VOICE_A B=$VOICE_B"

# Dialogue: alternating lines, English text (app UI language) so ASR and
# the fixture subtitles agree. Two rounds of 13 exchanges ≈ 2¼ minutes.
lines=(
  "A|Welcome back to the show. Today we are talking about home automation."
  "B|Thank you for having me. I have been experimenting with smart lights."
  "A|That sounds interesting. Where did you start?"
  "B|I began with the living room. One lamp, one plug, and a small script."
  "A|A script? So you did not use an off the shelf hub?"
  "B|Exactly. I wanted to understand what happens under the hood."
  "A|And what did you learn from that first lamp?"
  "B|That latency matters. Two seconds feels slow, half a second feels magic."
  "A|Good point. Slow automation is worse than no automation."
  "B|Right. And every device you add multiplies the delay if you chain them."
  "A|So what is next in your experiment?"
  "B|Voice control, but local only. No cloud, no data leaving the house."
  "A|A private assistant. I like that. Thanks for sharing, and see you next week."
  "A|Welcome back for part two. Last week we left off with local voice control."
  "B|Yes, and this week the microphone finally arrived."
  "A|How is the accuracy without any cloud service?"
  "B|Surprisingly good. Nine out of ten commands work on the first try."
  "A|What about the tenth one?"
  "B|Usually my own fault. Mumbling, or the radio playing in the background."
  "A|Background noise is the classic problem."
  "B|But a good microphone solved most of it. Placement matters even more."
  "A|Where did you put it?"
  "B|On the shelf near the door, pointing into the room, away from the window."
  "A|Simple and effective. Any final advice for our listeners?"
  "B|Start small, measure everything, and keep your data at home."
  "A|Words to live by. Thanks again, and until next week."
)
echo "· synthesizing ${#lines[@]} dialogue lines…"
idx=0
inputs=()
concat_list="$TMP/list.txt"
: > "$concat_list"
for entry in "${lines[@]}"; do
  voice="${entry%%|*}"
  text="${entry#*|}"
  aiff="$TMP/line-$idx.aiff"
  if [ "$voice" = "A" ]; then v="$VOICE_A"; else v="$VOICE_B"; fi
  say -v "$v" -o "$aiff" "$text"
  # 1.4 s pause between turns helps both diarization and the gap fallback.
  ffmpeg -hide_banner -loglevel error -i "$aiff" -af "apad=pad_dur=1.4" \
    -ar 16000 -ac 1 "$TMP/seg-$idx.wav" -y
  echo "file '$TMP/seg-$idx.wav'" >> "$concat_list"
  idx=$((idx+1))
done

echo "· concatenating dialogue…"
ffmpeg -hide_banner -loglevel error -f concat -safe 0 -i "$concat_list" \
  -c:a pcm_s16le "$TMP/dialogue.wav" -y

# Measure the real duration (lines vary by voice speed).
DUR=$(ffprobe -v error -show_entries format=duration -of csv=p=0 "$TMP/dialogue.wav")
echo "· dialogue duration: ${DUR}s"

echo "· rendering video (testsrc2 at 640x360)…"
mkdir -p "$OUT_DIR"
ffmpeg -hide_banner -loglevel error \
  -f lavfi -i "testsrc2=duration=${DUR}:size=640x360:rate=25" \
  -i "$TMP/dialogue.wav" \
  -c:v libx264 -pix_fmt yuv420p -preset fast \
  -c:a aac -b:a 128k -shortest -movflags +faststart \
  "$OUT" -y

echo "· writing reference SRT ($SRT)…"
# Timings derived from equal division over the measured duration; each cue
# covers its line's speech window (line duration minus the trailing pause).
N=${#lines[@]}
SEG=$(python3 -c "print($DUR / $N)")
python3 - "$SRT" "$SEG" "$N" << 'EOF'
import sys
srt, seg, n = sys.argv[1], float(sys.argv[2]), int(sys.argv[3])
names = {"A": "Jan", "B": "Marie"}
texts = [
    "Welcome back to the show.",
    "Thank you for having me.",
    "That sounds interesting. Where did you start?",
    "I began with the living room.",
    "A script? So you did not use an off the shelf hub?",
    "Exactly. I wanted to understand what happens under the hood.",
    "And what did you learn from that first lamp?",
    "That latency matters.",
    "Good point. Slow automation is worse than no automation.",
    "Right. Every device multiplies the delay.",
    "So what is next in your experiment?",
    "Voice control, but local only.",
    "A private assistant. See you next week.",
    "Welcome back for part two.",
    "Yes, and this week the microphone finally arrived.",
    "How is the accuracy without any cloud service?",
    "Surprisingly good. Nine out of ten commands work.",
    "What about the tenth one?",
    "Usually my own fault. Mumbling, or the radio playing.",
    "Background noise is the classic problem.",
    "But a good microphone solved most of it.",
    "Where did you put it?",
    "On the shelf near the door, away from the window.",
    "Simple and effective. Any final advice?",
    "Start small, measure everything, keep your data at home.",
    "Words to live by. Thanks again, and until next week.",
]
def ts(t):
    h = int(t // 3600); m = int((t % 3600) // 60); s = int(t % 60)
    ms = int(round((t - int(t)) * 1000))
    return f"{h:02d}:{m:02d}:{s:02d},{ms:03d}"
with open(srt, "w", encoding="utf-8") as f:
    for i in range(n):
        start = i * seg
        end = start + seg - 1.2  # speech before the pause
        speaker = names["A" if i % 2 == 0 else "B"]
        f.write(f"{i+1}\n{ts(start)} --> {ts(end)}\n[{speaker}]: {texts[i % len(texts)]}\n\n")
EOF

echo "✓ fixture ready:"
ls -la "$OUT" "$SRT"
ffprobe -v error -show_entries format=duration -of csv=p=0 "$OUT" | \
  xargs -I{} echo "  duration: {}s"
