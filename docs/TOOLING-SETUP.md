# TOOLING-SETUP — ZCode extension status for this mission

Assessed on 2026-10-25 (session start, before code was written), re-checked at
M1 close. Per mission §12: enable what is missing, never stall on what cannot
be enabled, record gaps + reproduction steps.

## 12.1 Built-in plugins (Settings → Plugins)

| Plugin | Status | Notes |
|---|---|---|
| skill-creator | ✅ enabled (available in session) | Used for authoring the two project skills below; its SKILL.md format (frontmatter with `name` + `description`) was followed directly. |
| document-skills | ✅ enabled (available in session) | `documents:docx` / `pdf` skills present for polished document deliverables; the mission's markdown deliverables did not need binary document rendering. |
| android-emulator | ⬜ left off (by instruction) | Not relevant to a macOS desktop app. |
| ios-simulator | ⬜ left off (by instruction) | Not relevant. |

## 12.2 MCP servers (Settings → MCP Servers)

| Server | Status | Evidence / reproduction |
|---|---|---|
| context7 | ✅ available (`mcp__context7__*`) | Used live: resolved `/emilk/egui` + `/rustaudio/cpal` and pulled current API docs for eframe 0.37 (`App::ui`), image textures, dropped files, and cpal 0.18 traits. If missing: add at User scope, type stdio, command `npx`, args `-y @upstash/context7-mcp`. |
| memory | ✅ available (`mcp__memory__*`) | Connected (`mcp__memory__read_graph` etc.). Not heavily used: this mission keeps its own persisted state (project files, STATUS.md, milestone commits), so the graph stayed empty by choice. |
| sequential-thinking | ❌ unavailable | No `mcp__sequential-thinking__*` tools in this session. Continued without it (mission rule: do not stall); milestone planning used the session todo list + milestone docs. Reproduction: Settings → MCP Servers → New MCP Server → User scope, stdio, `npx -y @modelcontextprotocol/server-sequentialthinking`, then restart the session. |
| git (optional) | ❌ not added (deliberate) | Plain `git` CLI covers the commit cadence; the optional server was left out to keep the toolset lean (mission note). If wanted: `uvx mcp-server-git --repository /Users/patrickbomer/Projecten/MyVideo`. |

uv/uvx were already installed (uv 0.11.33 via Homebrew) — no install needed.

## 12.3 Project skills authored (M1, both at user level)

| Skill | Path | Status |
|---|---|---|
| myvideo-build-run | `~/.zcode/skills/myvideo-build-run/SKILL.md` | ✅ created — build/test/clippy/release conventions, sidecar setup, fixture generation, egui 0.37 + literal-program-name security rules. |
| subtitle-format-specs | `~/.zcode/skills/subtitle-format-specs/SKILL.md` | ✅ created — SRT/VTT/ASS parsing rules, colour formats, speaker-prefix + palette conventions, offset semantics, gap-heuristic fallback parameters. |

Note: writing outside the workspace was explicitly authorized by the mission
for these two directories (scope recorded in `docs/ASSUMPTIONS.md` #21).

## 12.4 Workflow features

| Feature | Status | Notes |
|---|---|---|
| Goal Mode | ❌ not used | Not available in this harness; milestones tracked via the session todo list, per-milestone conventional commits, and STATUS.md. |
| Pre-commit clippy hook | ➖ replaced by discipline | No hooks configured (ZCode hooks apply to tool calls, not git). Equivalent guarantee enforced by running `cargo clippy -- -D warnings` before every commit (kept AC-1 continuously true throughout). |
| Idle-time tasks | ❌ not used | Non-urgent work (fixture generation, doc polish) was done inline; the off-peak queue was not needed for this mission's flow. |

## Extra tooling facts discovered during setup

- **egui/eframe 0.37 breaking changes** vs. most training data: `App::ui(&mut self, ui, frame)` replaces `update`; `TopBottomPanel`/`SidePanel` merged into `egui::Panel::{top,bottom,left,right}`; `CentralPanel::no_frame()/default_margins()` replace `default()`; `DroppedFile::path()` returns `&Path` directly; `ctx.egui_wants_keyboard_input()`.
- **Mimosa write-scan hook is active** in this workspace: process spawning is
  only accepted with a literal program name (`Command::new("ffmpeg")`) +
  `media_tools::locate::augmented_path()` — the codebase follows this
  everywhere (also recorded in the myvideo-build-run skill).
