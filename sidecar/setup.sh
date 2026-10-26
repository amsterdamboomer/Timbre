#!/bin/bash
# MyVideo sidecar setup — idempotent.
#
# Creates sidecar/.venv (Python 3.11 via uv) and installs the pinned ASR /
# diarization stack. Falls back to the light set (faster-whisper only) when
# the full whisperx install fails; the app degrades accordingly
# (gap-heuristic speaker labels — see ASSUMPTIONS #11 and PROTOCOL.md).
set -uo pipefail
cd "$(dirname "$0")"

PY="3.11"
VENV=".venv"

need() { command -v "$1" >/dev/null 2>&1; }

if ! need uv; then
    case "$(uname -s)" in
        Darwin) echo "uv is missing — install it with: brew install uv" >&2 ;;
        Linux)  echo "uv is missing — install it via your package manager or the official installer (https://docs.astral.sh/uv/getting-started/installation/)" >&2 ;;
        *)      echo "uv is missing — install it from https://docs.astral.sh/uv/" >&2 ;;
    esac
    exit 1
fi

echo "· creating $VENV (Python $PY)…"
uv venv --python "$PY" "$VENV" >/dev/null 2>&1 || uv venv "$VENV" >/dev/null 2>&1 || {
    echo "could not create the venv" >&2
    exit 1
}

echo "· installing pinned dependencies (whisperx + faster-whisper)…"
# torch/torchaudio pinned: whisperx 3.3.1 breaks against torchaudio ≥2.7
# (AudioMetaData removal) — 2.6.0 is the verified combo on macOS arm64;
# official Linux wheels exist for x86_64 + aarch64 (verified live on first
# Linux run — the faster-whisper fallback covers any surprise).
if uv pip install --python "$VENV/bin/python" -r <(printf '%s\n' \
        "torch==2.6.0" "torchaudio==2.6.0" "matplotlib" \
        "whisperx==3.3.1" "faster-whisper==1.1.0") 2>setup-full.err; then
    echo "✓ full stack installed (ASR + diarization)"
else
    echo "⚠ full install failed (see setup-full.err) — falling back to light set (ASR only)" >&2
    uv pip install --python "$VENV/bin/python" "faster-whisper==1.1.0" || {
        echo "light install failed too — see README troubleshooting" >&2
        exit 1
    }
    echo "✓ light stack installed (ASR only; diarization will use the app fallback)"
fi

echo "· verifying import…"
"$VENV/bin/python" - << 'EOF'
import sys
ok = {"faster_whisper": False, "whisperx": False}
try:
    import faster_whisper  # noqa: F401
    ok["faster_whisper"] = True
except Exception as e:
    print(f"  faster_whisper import failed: {e}", file=sys.stderr)
try:
    import whisperx  # noqa: F401
    ok["whisperx"] = True
except Exception as e:
    print(f"  whisperx import failed (light install?): {type(e).__name__}", file=sys.stderr)
print(f"✓ engines: faster_whisper={ok['faster_whisper']} whisperx={ok['whisperx']}")
sys.exit(0 if ok["faster_whisper"] or ok["whisperx"] else 1)
EOF

echo
echo "Done. Models download on first use (user-initiated) into ~/.cache/myvideo."
echo "For diarization, set your Hugging Face token in MyVideo Settings (gated pyannote models)."
