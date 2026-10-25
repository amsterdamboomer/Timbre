# ASSUMPTIONS

Every assumption made during the build, per mission rule "Ask nothing; assume
sensibly and record every assumption". Numbered for reference from other docs.

## Environment

1. **ffmpeg/ffprobe from Homebrew are present at runtime** (`/opt/homebrew/bin`,
   on PATH). The app discovers them via `PATH` (+ common Homebrew locations as
   fallback) and shows a readable error if missing. Not bundled in the `.app`.
2. **System python3 is 3.14** — too new for the torch-family wheels WhisperX
   needs. The sidecar setup script therefore creates its venv with **uv,
   pinned to Python 3.11** (uv auto-downloads a managed interpreter; no
   Homebrew python install required). This is the only place a specific Python
   version is required; everything else uses the system python3.
3. **First run of the sidecar downloads models** (Whisper `large-v3`-class,
   pyannote) from Hugging Face — this is the *only* network traffic, and it is
   user-initiated (explicit "Generate subtitles" / model download action),
   satisfying the privacy requirement. No telemetry, no update checks.
4. **Hugging Face token** (needed only for the gated pyannote diarization
   model) is stored in the app settings file under the user's home
   (`~/Library/Application Support/MyVideo/settings.json`) — file permission
   0600. Mission says "handle via settings"; we assume local settings storage
   is acceptable (no keychain in v1; noted as future hardening).

## Product decisions

5. **UI language is English** (mission: all user-facing text in English), even
   though the developer's household language is Dutch. Fixture speech content
   is bilingual (Dutch `say` voices) — harmless for ASR which auto-detects.
6. **Speaker color palette**: 10 fixed, colorblind-friendly colors (derived
   from the Okabe–Ito palette, plus light variants), assigned in order of
   first appearance; stored per project so colors are stable across sessions.
7. **ASS styles override app colors** when an imported ASS file defines
   `Speaker:`-convention styles or explicitly colored styles; otherwise app
   palette colors apply (FR-3 "overridable by ASS styles when present").
8. **Speaker detection in imported files**: `[Jan]: text`, `Jan: text` (also
   `Jan — text`) at cue start are recognized as speaker prefixes on import
   (so AC-2's `[Jan]:` cues get a real speaker entity, not literal text).
   Export re-applies the *configured* pattern, normalizing whatever the import
   had (documented in README).
9. **The gap-heuristic fallback** (ported from `speakers-vtt.py`, MIGRATION §4)
   labels turns as generic `Speaker N` when diarization is unavailable; the
   run report states which mode produced the labels (AC-4 requires the
   fallback be "documented in the run output").
10. **`main` speaker mode** from speakers-vtt.py is not ported (single-main-
    speaker + audience) — MyVideo has N-speaker diarization; the parity-based
    `turn` heuristic is the fallback.
11. **whisper.cpp CLI fallback is not shipped**: the sidecar already has a
    no-torch degradation path (faster-whisper alone), and a third engine would
    triple the test surface. Model *vocabulary* and cache conventions are
    reused (MIGRATION §3).
12. **Subtitle offset semantics**: positive offset = subtitles appear *later*
    (shift right on the timeline); persisted in ms in the project file; `S`/`D`
    nudge ∓50 ms (shortcuts chosen per FR-6 "offset nudges").
13. **"Resume last position"** stores position every 5 s + on close, in the
    project file; resuming is a prompt-free automatic seek on open.
14. **Playlist** = in-app queue of files (not persisted beyond the recent-files
    list) — "consecutive playback" only.
15. **Job queue for generation** (FR-4) is sequential (one sidecar at a time);
    model inference is memory-heavy, parallel jobs would thrash.

## Scope cuts (v1)

16. **No code signing/notarization** (mission: out of scope). The `.app`
    bundle script produces an unsigned bundle; Gatekeeper "Open anyway" or
    `xattr -cr` is documented in README troubleshooting.
17. **No subtitle editing of timing/text in the cue list beyond speaker
    rename** — FR-4 asks for speaker renaming; full text/timing editing is a
    natural v2 (data model already supports it).
18. **Hardware decode off by default** (ADR-001); `MYVIDEO_HWACCEL=1` env
    toggle exists for experimentation.
19. **No network protocol restrictions needed in-app**: the app itself makes
    no outbound connections at all; the only network use is model downloads
    performed by the user-invoked sidecar (assumption 3).

## Conventions (from the developer's global rules)

20. **Session/persistence convention files are added alongside the mission
    deliverables** (harness-facing, per the user-scope AGENTS.md rules):
    project `AGENTS.md` (no `-EN` variant needed for harness files),
    `STATUS.md` (Dutch, leading) + `STATUS-EN.md`, `docs/sessies/` append-only
    logs. The mission-named docs (README, MIGRATION, ADR, ASSUMPTIONS, DEMO,
    TOOLING-SETUP) are written in English as specified by the mission.
21. **Write grant outside the workspace**: the mission explicitly authorizes
    creating two skills under `~/.zcode/skills/` (scope: those two skill
    directories only, 2026-10-25). Nothing else outside the project dir is
    written. Recorded here and in the project AGENTS.md per the global rule.
22. **Git**: local commits only; no push (no remote exists; publishing would
    require an explicit request anyway).
