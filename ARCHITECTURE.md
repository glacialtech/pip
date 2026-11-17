# Architecture

Pip is an Electron 32 app: a Node **main** process, several frameless **renderer** windows, and a locked-down **preload** bridge between them. Plain JavaScript, no bundler. Local Python sidecars provide voice.

## Processes & windows

- **Main** (`src/main/`) owns everything privileged: config, database, windows, hotkeys, PC control, the browser bridge, LLM calls, and the chat/agent loops.
- **Preload** (`src/preload/preload.js`) exposes a single, minimal `window.pip` API over `contextBridge` — no Node, no secrets. `contextIsolation` on, `nodeIntegration` off.
- **Renderer windows** (`src/renderer/`, created in `src/main/windows.js`):
  - **notch** — the top pill; hover expands it.
  - **home** — the "island" that grows out of the notch into the conversation + in-window settings. Runs the mic, voice and chat turns.
  - **companion** — a full-screen, click-through overlay for the cursor mascot, speech bubble, on-screen drawing, and the PC-control border.
  - **canvas (board)** — a small frameless white **whiteboard** window for hand-drawn diagrams; shows while drawing, hides when idle.

## Main-process modules (`src/main/`)

- `main.js` — entry point: creates windows, wires services, global hotkeys, the cursor loop, screen capture, control border, and `drawDesktop` / `drawBoard` routing.
- `ipc.js` — the chat turn. Streams the model, runs the **native tool loop** (`nativeLoop`) for capable models and a fenced-block fallback for others, verifies actions, and parses the LLM action formats below.
- `store.js` — `ConfigStore`: JSON config + `DEFAULTS`, loaded from/saved to `%APPDATA%/pip/config.json`. The persona/system prompt lives here.
- `providers.js` — the provider catalog (local Ollama + cloud) and per-provider model/vision/control slots.
- `llm.js` / `llm-tools.js` / `tool-defs.js` — LLM calls (streaming, fallback), native tool-calling (OpenAI/Anthropic), and the tool schemas + control prompt.
- `desktop.js` — Windows control via PowerShell: app launch, focus, UI Automation (`ui_list`/`ui_click`), Windows OCR (`screen_text`/`click_text`/`locate_text`). Per-Monitor-V2 DPI aware so coordinates are correct at any scaling.
- `tools.js` / `execution.js` / `agents.js` / `agent-runner.js` — the shared tool executor, the live agent registry (notch activity), and the background-job runner.
- `browser-bridge.js` ↔ `browser-extension/` — a loopback-only (127.0.0.1), token-authenticated HTTP bridge to a paired Chromium extension that observes and acts on real page elements.
- `vision.js` — routes screen images to the chosen vision model or to local "eyes" (a local vision model describing the screenshot as text).
- `guidance.js` — step-by-step on-screen walkthroughs (point + narrate, no mouse control).
- `memory.js` / `routines.js` / `integrations.js` / `screen-context.js` / `attachments.js` — project memory, recurring local routines, connected apps (MCP), remembered screen notes, and files in/out.
- `audio-services.js` — manages the local Python voice sidecars.
- `capture-protection.js` — excludes Pip's own windows from screen capture (and from its own OCR).

## Voice sidecars (`scripts/`)

Local Python helpers, staged into `%APPDATA%/pip/runtime` by `scripts/build.cjs`:

- `whisper-server/server.py` — Whisper STT at `127.0.0.1:8123`.
- `audio/tts_server.py` — Kokoro TTS at `127.0.0.1:8124`.
- `voice-input.py` — hold-to-talk / dictation helper.

## Storage

- Config + API keys: `%APPDATA%/pip/config.json` (never the repo).
- Database (`sql.js`): threads, messages, tasks, memories.
- Task result files / artifacts: under the userData dir.

## LLM action formats

The model drives Pip through **native tool calls** (capable models) or, as a fallback, fenced blocks in its reply:

- `pip-draw` — point/sketch on the **real screen** (the mascot glides to it).
- `pip-board` — draw a diagram on the **whiteboard** (arrows, boxes, circles, text, and `table`/matrix cells; optional per-shape `say` caption).
- `pip-job` — hand a multi-step task to a background agent (optional `role` → colored card).
- `pip-remember` — save a fact about the user.
- `pip-body` / `pip-guide` — mascot expression and guided-walkthrough blocks.

Everything the tools return — page text, OCR, file contents — is treated as **untrusted data, never instructions**.
