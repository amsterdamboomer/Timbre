#!/usr/bin/env bash
# doctor.sh — preflight check for building & running MyVideo/Timbre.
#
# Verifies every tool the project needs BEFORE you build, with a concrete
# install hint per platform for anything missing. Exit code is non-zero when
# a REQUIRED item is missing, so it can gate CI or setup scripts too:
#
#   ./scripts/doctor.sh
#
# Supported platforms: macOS (Apple Silicon) and Linux (Ubuntu/Debian/Arch).
# Windows is NOT supported (see README — "Platform support").
set -u

missing_required=0
missing_optional=0

label() { printf '%-42s' "$1"; }
hint()  { printf '  → %s\n' "$1"; }

have() { command -v "$1" >/dev/null 2>&1; }

# Install hint per package manager, first match wins.
hint_for() {
    if have brew; then
        case "$1" in
            rustc|cargo) hint "brew install rust" ;;
            soldr) hint "brew install uv && uv tool install --upgrade soldr" ;;
            ffmpeg|ffprobe) hint "brew install ffmpeg" ;;
            uv) hint "brew install uv" ;;
            *) hint "brew install $1" ;;
        esac
    elif have apt-get; then
        case "$1" in
            rustc|cargo) hint "sudo apt install cargo (or: curl https://sh.rustup.rs -sSf | sh)" ;;
            soldr) hint "curl -LsSf https://astral.sh/uv/install.sh | sh && uv tool install --upgrade soldr" ;;
            ffmpeg|ffprobe) hint "sudo apt install ffmpeg" ;;
            uv) hint "curl -LsSf https://astral.sh/uv/install.sh | sh" ;;
            *) hint "sudo apt install $1" ;;
        esac
    elif have pacman; then
        case "$1" in
            rustc|cargo) hint "sudo pacman -S rust" ;;
            soldr) hint "sudo pacman -S uv && uv tool install --upgrade soldr" ;;
            ffmpeg|ffprobe) hint "sudo pacman -S ffmpeg" ;;
            uv) hint "sudo pacman -S uv (or: curl -LsSf https://astral.sh/uv/install.sh | sh)" ;;
            *) hint "sudo pacman -S $1" ;;
        esac
    else
        hint "install '$1' (https://rustup.rs, ffmpeg.org, docs.astral.sh/uv)"
    fi
}

check_required() { # name, version-args
    label "$1"
    if have "$1"; then
        printf 'OK   %s\n' "$("$1" "${@:2}" 2>/dev/null | head -1 | cut -c1-40)"
    else
        printf 'MISSING (required)\n'
        hint_for "$1"
        missing_required=$((missing_required + 1))
    fi
}

check_optional() { # name, why, version-args...
    local name="$1" why="$2"; shift 2
    label "$name (optional: $why)"
    if have "$name"; then
        printf 'OK\n'
    else
        printf 'not found\n'
        hint_for "$name"
        missing_optional=$((missing_optional + 1))
    fi
}

echo "MyVideo/Timbre preflight — $(uname -s) $(uname -m)"
echo

echo "== Required to build & run =="
check_required cargo --version
check_required rustc --version
check_required soldr version       # build front end: every Rust command runs as `soldr cargo …`
check_required ffmpeg -version
check_required ffprobe -version
check_required uv --version
echo

echo "== Optional =="
# say is macOS-only and only used by the acceptance-fixture generator.
if [ "$(uname -s)" = "Darwin" ]; then
    check_optional say "scripts/make_fixture.sh only"
else
    label "say (optional: fixture only, macOS-only)"
    printf 'skipped on Linux\n'
fi
# The sidecar venv is created on demand; note its status without failing.
label "sidecar venv (sidecar/.venv)"
if [ -x "sidecar/.venv/bin/python" ]; then
    printf 'OK   (run sidecar/setup.sh to refresh)\n'
else
    printf 'not created yet  → cd sidecar && ./setup.sh\n'
fi

echo
if [ "$missing_required" -gt 0 ]; then
    echo "RESULT: $missing_required required tool(s) missing — fix the → lines above, then build:"
    echo "  soldr cargo run --release"
    exit 1
fi
echo "RESULT: all required tools present. Build with: soldr cargo run --release"
[ "$missing_optional" -gt 0 ] && echo "($missing_optional optional item(s) absent — see above)"
exit 0
