# Architecture

Pip is a native **Rust + Tauri 2** desktop application (`src-tauri/`) paired with four frameless transparent WebView2 windows (`frontend/renderer/`), a native Windows UIA/OCR daemon (`rust/pip-native/`), embedded domain playbooks (`frontend/skills/`), and optional local Python voice sidecars (`scripts/`).

## Processes & windows

- **Rust Core (`src-tauri/src/`)** owns all privileged operations: config, SQLite database (`rusqlite`), DWM-stripped transparent windows, global hotkeys, system tray, native PC control, screen PNG capture, the browser bridge, LLM streaming + native tool calling, autonomous background jobs, routines, and MCP connections.
- **Compatibility Shim (`src-tauri/shim/pip-shim.js`)** is injected at document-start into every WebView2 window, exposing a locked-down `window.pip` API backed by Tauri `invoke` and events — no Node, no raw secrets.
- **Renderer windows (`frontend/renderer/`, managed in `src-tauri/src/windows.rs`)**:
  - **notch** — the top Dynamic-Island pill; expands on hover and hosts the side-mascot background job dock.
  - **home** — the conversation island + settings drawer + microphone/TTS UI.
  - **companion** — full-screen click-through overlay for cursor mascot visits, live screen annotations (`draw`/`point`), and the PC-control aura.
  - **board** — floating hand-drawn graph-paper whiteboard window for animated concept diagrams.

## Rust modules (`src-tauri/src/`)

- `lib.rs` / `main.rs` — entry point, window builder, startup orchestration, and IPC command registration.
- `windows.rs` — display geometry, Win32 `DwmSetWindowAttribute` frame/border stripping, `show_inactive`, `move_top`, and `draw_desktop` / `draw_board`.
- `ipc.rs` — complete Tauri command surface (`settings_*`, `chat_*`, `job_*`, `guide_*`, `connections_*`, `routines_*`, `memory_*`, `attachments_*`, `providers_*`).
- `chat.rs` — full chat turn orchestrator: NL task control, ambient screen vision, 20-round native function-calling loop, visual verification, whiteboard enforcement, and fenced `pip-*` action parsing.
- `tools.rs` / `policy.rs` — OpenAI/Anthropic tool schemas, system prompts, safety policy gate, forgiving diagram shape normalization, fallback whiteboard synthesis, and unified tool execution.
- `agent_runner.rs` — autonomous multi-step background blob runner (pause, resume, stop, desktop approval gates, follow-up steering, artifact tracking).
- `desktop.rs` ↔ `rust/pip-native/` — persistent JSON-RPC bridge to `pip-native.exe` (Windows UI Automation + WinRT OCR), Win32 `SendInput` keyboard/mouse synthesis, and GDI screen PNG capture.
- `llm.rs` / `providers.rs` / `ollama.rs` — reqwest SSE streaming + native tool calling (`OpenAI` & `Anthropic`), provider catalog/health/usage, and local Ollama lifecycle.
- `db.rs` / `store.rs` — native SQLite (`rusqlite`) persistence and `%APPDATA%\pip\config.json` store.
- `skills.rs` / `game.rs` / `game_knowledge.rs` — 60 compile-time embedded `SKILL.md` playbooks (`build.rs`) and 50 PC game HUD profiles.
- `audio.rs` / `tts.rs` / `voice_input.rs` — local Python Whisper STT (`127.0.0.1:8123`) & Kokoro TTS (`127.0.0.1:8124`) sidecar management with native Windows TTS fallback and dictation injection.
- `browser_bridge.rs` ↔ `browser-extension/` — loopback-only token-authenticated bridge to the Chromium Manifest V3 extension.

## Storage

- Config + API keys: `%APPDATA%\pip\config.json` (keys redacted before reaching the UI).
- Database (`rusqlite`): `%APPDATA%\pip\pip.db` (threads, messages, tasks, projects, memories, routines).
- Attachments & deliverables: `%APPDATA%\pip\attachments\` and `~/Downloads`.
