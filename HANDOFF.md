# Pip — Engineering Handoff

> **Compact handoff (updated 2026-11-29).** Pip is a **100% Rust + Tauri 2** native Windows 11 voice-first AI desktop companion (`0` npm dependencies, no Electron, no Pip Cloud). Target binary: `dist/pip-win32-x64/pip.exe`.

---

## 1. Core Constraints & User Preferences

- **Stack**: Rust + Tauri 2 (`src-tauri/`) + native Win32/UIA/WinRT helper (`rust/pip-native/`) + vanilla JS/CSS renderer (`frontend/renderer/`). **Not a git repo.**
- **UI**: Approved off-black (`#0a0b10`, accent `#4c8dff`) HeyClicky-inspired design (plain monochrome icons, rounded cards, no traffic lights, no title text). **Do not restyle.**
- **Process hygiene**: Spawned helpers must be headless (`pythonw.exe` + `CREATE_NO_WINDOW`). Ollama runs only when selected (`manageOllama`). Never commit or print API keys from `%APPDATA%\pip\config.json`.
- **Sandbox desktop trap**: Agent terminal commands run on an isolated Windows desktop (`WinSta0\exebox-...`), not the user's visible desktop. **Never leave `pip.exe` running from shell commands** (it holds Tauri's single-instance lock and blocks the user from launching it). Always kill `pip` and `pip-native` after smoke tests.
- **Locale**: User's Windows 11 machine is in **Bosnian (`bs`)** (e.g., Notepad is `"Bez naslova - Notes"`, Add Tab is `"Dodaj novu karticu"`, profile OCR defaults to `bs`). Keep UIA/OCR/Notepad logic locale-safe.

---

## 2. Repository Map

| Path | Role |
|---|---|
| `src-tauri/src/lib.rs` | Tauri 2 entry, window builder, plugins (`global-shortcut`, `clipboard-manager`, `single-instance`, etc.), IPC command registry (`generate_handler!`). |
| `src-tauri/src/windows.rs` | Frameless transparent window bounds, DWM frame stripping, notch hit-region sizing, island/board/companion choreography. |
| `src-tauri/src/ipc.rs` | All `#[tauri::command]` handlers, instant quit (`quit_immediately`), interactive walkthroughs (`start_walkthrough_session` + live watcher), MCP connections. |
| `src-tauri/src/chat.rs` | 20-round native tool-calling loop, ambient screen/cursor capture, post-action `[Active Window Controls]` + screenshot checks, text-only vision fallback, fenced `pip-*` dispatch. |
| `src-tauri/src/tools.rs` | Tool schemas (`schema_defs`), `NATIVE_PROMPT`, tool execution (`open`, `focus`, `ui_*`, `click_text`, `click`, `drag`, `scroll`, `type`, `key`, `clipboard`, `board`, `draw`, `point`, `guide`, `job`, `search_web`, `web_fetch`, `memory`, `routine`, `skill`, `game_*`). |
| `src-tauri/src/desktop.rs` | Persistent `pip-native.exe` JSON-line daemon bridge, `resolve_coord`, `candidate_queries`, `with_pip_excluded` (`WDA_EXCLUDEFROMCAPTURE`), bilinear marked screenshots, Notepad launch/typing. |
| `src-tauri/src/llm.rs` & `providers.rs` | OpenAI-compatible + Anthropic SSE streaming, tool-call parsing, provider fallback, vision model routing, Whisper STT & Kokoro TTS HTTP clients. |
| `src-tauri/src/audio.rs`, `runtime.rs`, `voice_input.rs` | Local Whisper (`127.0.0.1:8123`) & Kokoro (`127.0.0.1:8124`) sidecar lifecycle, cursor loop, tray, global hotkeys (`hotkey`, `askHotkey`, `dictationHotkey`, `textHotkey`), dictation typing + clipboard fallback. |
| `src-tauri/src/agent_runner.rs`, `db.rs`, `skills.rs`, `game_knowledge.rs` | Autonomous background job blobs, SQLite (`%APPDATA%\pip\pip.db`), 69 embedded playbooks (`frontend/skills/`), 50-game profile library. |
| `rust/pip-native/src/{main,win,winrt}.rs` | Native Win32/UIA/WinRT OCR daemon (`--daemon`): dual `en-US` + profile OCR, span matching, role-scored `ui_click`/`ui_list`, `ui_at_cursor`, `ui_layout`, `notepad_new`/`notepad_type`, smooth `drag`. |
| `frontend/renderer/{notch,home,companion,board,shared}/` | Four webviews (`notch`, `home` island + settings, `companion` overlay, `board` whiteboard). Bridge is `src-tauri/shim/pip-shim.js` (`window.pip`). |
| `scripts/` | `check.cjs` (JS syntax), `build.cjs` (stages `dist/pip-win32-x64/pip.exe`), `rust-readiness.test.js`, `whisper-server/` (with `.venv`), `audio/tts_server.py`. |

---

## 3. Build, Test & Verify (PowerShell)

Close any running `pip.exe` before building (`dist/pip-win32-x64` will `EBUSY` if open):

```powershell
# Rebuild native helper (when rust/pip-native changes)
cargo build --release --manifest-path rust/pip-native/Cargo.toml
Copy-Item -Force rust\pip-native\target\release\pip-native.exe scripts\pip-native.exe

# Check JS syntax + Rust unit tests (19) + readiness/daemon tests (5) — keep 0 Rust warnings
npm run check
npm test

# Stage portable release -> dist/pip-win32-x64/pip.exe
npm run build

# Smoke test (must exit 0 and leave 0 lingering pip/pip-native processes)
$env:PIP_SMOKE = '1'; .\dist\pip-win32-x64\pip.exe; Remove-Item Env:\PIP_SMOKE
Get-Process pip, pip-native -ErrorAction SilentlyContinue | Stop-Process -Force
```

---

## 4. Critical Invariants (Do Not Regress)

- **Low-RAM Idle WebView2 Lifecycle (`lib.rs`, `windows.rs`, `ipc.rs`, `runtime.rs`, `notch.css/.js`)**:
  - `notch` and `home` build at startup (`home` on a background thread so sync UI commands like Conversations/Settings never deadlock WebView2); `companion` (when docked) and `board` are lazy-created on demand. Do **not** `destroy()`/recreate WebView2 windows or build `home` inside a sync `#[tauri::command]`.
  - WebView2 runs with `--renderer-process-limit=1 --process-per-site --js-flags=--max-old-space-size=64` so all webviews share one Chromium renderer process, and `notch` defers meadow PNG textures and `ensurePet()` until first expand. On collapse, `notch.js` waits `480ms` for the `.46s` CSS spring animation before shrinking the HWND to `118×12` (1px bottom anti-alias margin preserves the `7px` rounded corners).
- **Zero-Box Windows 11 WebView2 Transparency (`lib.rs`, `windows.rs`)**:
  - **Never** call `.background_color(Color(0,0,0,0))` on `WebviewWindowBuilder` (causes `tao`'s alpha-blind `WM_ERASEBKGND` `FillRect` box; `wry` already sets transparent WebView2 background when `.transparent(true)`).
  - **Never** use `DwmExtendFrameIntoClientArea(-1)` (paints a DWM glass box) or `DWMNCRP_DISABLED` (classic borders). `strip_dwm_frame` must keep `Margins { 0, 0, 0, 0 }` + `DwmEnableBlurBehindWindow(CreateRectRgn(0, 0, -1, -1))`.
- **Zero-Dead-Zone Pill, Unclipped Hold Ring & Instant Quit (`notch.js`, `windows.rs`, `ipc.rs`)**:
  - Collapsed notch HWND is strictly `118×11` so adjacent window `X`/tab buttons stay clickable. While `holdActive` (hovering on the pill), it transiently expands to `176×42` so the `15×15` `holdRing` (anchored relative to `notch.getBoundingClientRect()`) is never clipped, snapping straight back to `118×11` on leave.
  - Quit uses `ipc::quit_immediately` (hides windows, Win32 `TerminateProcess` on sidecar PIDs, `std::process::exit(0)` in `<20ms`).
- **Computer-Use Accuracy (`winrt.rs`, `desktop.rs`, `tools.rs`, `chat.rs`)**:
  - **OCR**: `run_ocr` runs `en-US` / `en` first via `windows::Globalization::Language` and merges non-duplicate user-profile lines; `find_hits` uses `alnum_compact` span matching.
  - **UIA**: `ui_click`/`ui_list` support optional `app`, prioritize interactive roles over `Group`/`Text` wrappers, focus target `HWND`, and cross-fallback UIA ↔ `with_pip_excluded` OCR across `candidate_queries`.
  - **Coordinates & Screenshots**: `resolve_coord` handles `0..1`, `"50%"`, `"640px"`, and monitor `(ox, oy)` origin. `capture_screen_base64` uses `WDA_EXCLUDEFROMCAPTURE`, fixed-point bilinear downsampling, `0.1..0.9` cyan edge ticks, and a hollow red/white cursor ring at `GetCursorPos`.
  - **Post-action feedback & text-only models**: Every post-action check attaches `[Active Window Controls]` (`ui_list`), and `chat.rs` strips `image_url` to text automatically if no vision provider is available/pulled.
- **Bosnian Windows 11 Notepad (`winrt.rs`, `desktop.rs`)**:
  - `open_target("Notepad")` waits `400ms` on fresh launch and calls `notepad_new` with `forceNew: true`. `notepad_new_note` matches `AddButton` + English/Bosnian labels (`"Dodaj novu karticu"`, `"Bez naslova"`), focuses `RichEditD2DPT` *before* creating a tab, and verifies `tab_count` increases via `Invoke()` → physical click → focused `Ctrl+N`.
- **Local Whisper STT, Kokoro TTS & Fresh-Install Auto-Provisioning (`audio.rs`, `tts.rs`, `runtime.rs`, `voice_input.rs`, `install.ps1`)**:
  - `audio::start_sidecars` syncs voice scripts into writable `%APPDATA%\pip\voice-runtime\scripts\`, reuses any already-provisioned venv, or automatically discovers real Python 3.10–3.13 (skipping 0-byte `WindowsApps` stubs) and runs `setup.py --tts` on first launch (streaming `PIP_AUDIO` progress to the UI) to create `.venv`, install `faster-whisper` + `kokoro-onnx`, and download Kokoro models.
  - `tts::synthesize_wav` cascades Kokoro → WinRT `SpeechSynthesizer` → Windows SAPI5 (`System.Speech`) so AI speech never errors even on fresh/stripped Windows PCs without Python. `install.ps1` also installs per-user Python 3.12 via `winget` when missing.
  - `dictationHotkey` (`Control+Alt+Shift+D`) supports both press-and-hold (`>=450ms`) and tap-to-toggle; `voice_input::dictate` falls back to real clipboard write when Pip is focused or typing fails.
- **Token Optimization (`tools.rs`, `llm.rs`, `chat.rs`, `desktop.rs`)**:
  - Dynamic intent-based tool subsetting (`tools::openai_tools_for` / `anthropic_tools_for` — e.g., pure whiteboard turns send ≤5 tools instead of all 37), lean plain-chat system prompt (skips `PC_TOOLS_PROMPT`/`EXTRA_TOOLS`/`skills::prompt()` when no tools are needed), Anthropic `cache_control: ephemeral` on system + last tool, static-first/dynamic-last prompt ordering for OpenAI/Gemini/DeepSeek prefix caching, relevance-ranked top-5 memory retrieval, sliding-window history compaction (last 6 full, older compacted), multi-round stale tool-output pruning (`compact_old_tool_results`), single latest screenshot retention (`prune_images(1)`), and 1280px max screenshot width.
- **Whiteboard, Walkthroughs, Message Queue & Rust Regex Safety (`board.js`, `home.js`, `tools.rs`, `ipc.rs`)**:
  - Per-thread chat message queue (`frontend/renderer/home/home.js`, `index.html`, `home.css`): typing while Pip is busy queues follow-up messages in `#queueTray` (with Send now, Edit, Remove, and Clear all) and auto-dequeues on `completeResponse()` (never auto-drains on user Stop/Esc).
  - Whiteboard arrows anchor to container borders (never inside a single box), route around obstacles, and never auto-inject onto `table` shapes.
  - Walkthroughs (`guide`) pass `openedApp` context and watch live mouse/key + UIA changes before advancing.
  - Rust's `regex` crate does not support backreferences (`\1`) — never introduce them (caused a prior `0xc0000409` panic).
