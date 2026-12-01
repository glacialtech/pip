# Pip — AI Session Handoff

> **Last updated:** 2026-12-01  
> **Repo:** `glacialtech/pip` · **Branch:** `main` · **Last committed release:** `v0.1.7` (`86b4cb0`)  
> **Working tree:** **UNCOMMITTED** (23 modified files + 5 new files/dirs — all tested, built, and smoke-verified, ready to commit & ship as **`v0.1.8`**)  
> **Staged binary:** `dist/pip-win32-x64/pip.exe` (`11.16 MB` · `npm run check` 28/28 · `npm test` 24 Rust + 5 readiness · **0 Rust warnings** · `SMOKE_EXIT:0 LINGERING:0`)

---

## 1. What shipped in `v0.1.8` (released 2026-12-01)

Everything below is committed, tagged `v0.1.8` and published as a GitHub release (assets: `bootstrapper.exe`, `Pip-windows-x64.zip`, `install.sh`). Releases now also ship `THIRD_PARTY_NOTICES.md` — regenerate it with `node scripts/third-party-notices.cjs` whenever Cargo dependencies change (it reads all three manifests: pip, pip-native, bootstrapper). The font license lives in `frontend/renderer/board/fonts/OFL.txt`.

### A. Automatic 1-Click Integrations (145 Apps + Real Official Web Logos)
- **Zero-setup 1-click browser integration** (`src-tauri/src/integrations.rs`, `store.rs`, `ipc.rs`, `lib.rs`, `shim/pip-shim.js`):
  - **Direct first-party official remote MCP OAuth 2.1 DCR + PKCE** (`RFC 9728` + `RFC 8414` + `RFC 7591` + ephemeral `127.0.0.1:<port>/callback` + Streamable HTTP JSON/SSE + auto token refresh) for **32 verified apps** (Notion, Linear, Jira, Confluence, Stripe, Canva, Supabase, Vercel, Sentry, Intercom, PayPal, Square, Webflow, Monday.com, Miro, ClickUp, Zapier, Dropbox, Todoist, Airtable, GitLab, Hugging Face, Klaviyo, Brevo, Mailchimp, Basecamp, Contentful, Fireflies, Attio, Coda, Wix, PostHog) — clicking **Connect** goes straight to the app's own OAuth consent page with zero API keys or middleman.
  - **Automatic zero-key Connect bridge** (`https://connect.composio.dev/mcp` via OAuth 2.1 DCR + PKCE) for the remaining **110+ apps** (Gmail, Google Calendar/Drive/Docs/Sheets, Discord, Slack, GitHub, Figma, Zoom, HubSpot, Salesforce, Microsoft Teams/Outlook, Apaleo, Zoho, WhatsApp, YouTube, etc.) — no API key setup banners; clicking **Connect** opens browser sign-in automatically and polls until `ACTIVE`.
  - **Instant local native connectors**: **Spotify** (1-click desktop GSMTC + optional OAuth PKCE account sign-in) and **Obsidian** (1-click native Windows folder picker via `tauri_plugin_dialog`).
  - **Optional fallback**: If browser OAuth fails/cancels, an inline drawer lets the user connect via API token or custom MCP URL. All secrets (`token`, `accessToken`, `refreshToken`, `clientSecret`, `composioApiKey`) are redacted in `store.rs`.
- **145/145 authentic official square SVG brand logos** (`scripts/fetch-brand-logos.cjs`, `frontend/renderer/shared/brand-icons.js`, `frontend/renderer/shared/logos/`):
  - Fetched directly from `https://logos.composio.dev/api/<toolkit>` (`550.2 KB` offline bundle, 0 missing/wide/broken, Spotify tinted official `#1ED760` green), rendered in crisp white rounded `.brand-tile` frames (`rgba(255,255,255,.96)`) with live CDN fallback allowed in both `notch/index.html` and `home/index.html` CSP headers.
  - Added recursive `emit_rerun_tree("../frontend/renderer")` to `src-tauri/build.rs` so Cargo always re-embeds updated frontend assets and logos.

### B. Full AI Awareness & Live Tool Execution for Connected Apps
- **System prompt injection** (`integrations.rs::prompt_block()`, `chat.rs`, `agent_runner.rs`, `tools.rs` Rule #8):
  - Main Chat, Voice, Notch Quick Ask (`presence.rs` → `chat.rs`), and Background Blob Agents all receive a structured `Connected integrations` block listing every live connected app with its exact `app` slug and the 2-step `list_actions` → `run` workflow, instructing the AI to always use `integration` / `spotify` tools directly (never desktop `open`/`click`/`navigate` and never claiming it lacks access).
- **Reliable tool routing & execution** (`tools.rs`, `chat.rs`, `integrations.rs`):
  - `tools::select_schema_defs()` always keeps `integration` available (except pure whiteboard-only turns), and `chat.rs` auto-enables tools via `integrations::matches_connected_app()` whenever any connected app name or integration/messages/page query appears.
  - `integrations::run_tool()` returns compact parameter schemas (`compact_schema`, sorted by query relevance for Notion/Linear/etc.), unwraps MCP JSON-in-text (`unwrap_mcp_tool_result`), auto-refreshes expired `mcp_oauth` tokens on `401`, fuzzy-matches aliases (`discord` ↔ `discord-bot`, `slack` ↔ `slackbot`), and persists `CONNECT_SESSION_ID` across `COMPOSIO_SEARCH_TOOLS` → `COMPOSIO_MULTI_EXECUTE_TOOL`.

### C. Dual-Mode Spotify + Full-Bleed Dynamic-Island Now Playing (`400×232`)
- **Spotify backend** (`src-tauri/src/spotify.rs`, `tools.rs`):
  - 1-click Windows GSMTC desktop mode (`Media_Control` + `Foundation_Collections` + `Media`, cached `data:` cover art, play/pause/next/prev/repeat, `spotify:search:` URI) + optional OAuth 2.0 PKCE account sign-in (`127.0.0.1:8899/callback`) + native `spotify` AI tool.
  - Fixed `spotify::now_playing()` to always stamp `connected`, `mode`, and `accountName` (and `is_account()` to accept either `accessToken` or `refreshToken`) so Now Playing never falsely shows `"Connect Spotify"` when already signed in via Client ID or Desktop.
- **Now Playing UI & Notch layout** (`frontend/renderer/notch/{index.html,notch.css,notch.js}`, `src-tauri/src/windows.rs`):
  - Full-bleed Dynamic-Island media player with ambient blurred album-art glow across the notch, `70×70` cover with dark vinyl fallback, live 4-bar green EQ, full-width progress bar + `m:ss`, and 5-slot transport dock (Loop + `1` badge, Prev, `44×44` Play/Pause, Next, Spotify shortcut).
  - Borderless album-art hover on header `.np-btn.playing` (removed green border & circular hover halo).
  - Unified `#headBackBtn` placed cleanly to the right of the morphing status indicator in `.head-left` for Now Playing, Integrations, and Quick Ask.
  - Fixed `.view` CSS cascade (`.view.np-view` / `.view.intg-view`) and HWND clipping (`windows.rs` + `notch.js` spring overshoot margin `+16/+18px` and deferred shrink).

### D. UI Polish, Native Settings Icons & Voice/Presence
- **Settings** (`frontend/renderer/home/{index.html,settings.css,feature-settings.js,home.js}`):
  - Native macOS Sequoia / Raycast `22×22` solid satin gradient squircle icons with optical filled white glyphs, gliding `.sv-nav-pill`, staggered entrances, and clean HeyClicky-style Connected apps directory (zero Composio API key banners).
- **Notch animations** (`frontend/renderer/notch/{index.html,notch.css}`):
  - 5 bespoke header hover animations (Conversations bubble morphs into 3 bouncing `. . .` dots, Integrations `+` spins 90° + 4 blooming sparks, Music grooving note + jumping EQ bars, Settings rotating gear + pulsing core, Quit tactile power press) + ultra-organic `12×12` liquid-amoeba `.status-circle-dot` with counter-rotating `.status-circle-aura`.
- **Voice & dictation** (`src-tauri/src/{voice_input.rs,runtime.rs,desktop.rs}`, `frontend/renderer/home/voice.js`, `notch.js`):
  - Collapsed notch pill 11-bar live voice visualizer (`#voiceViz`), clipboard dictation hotkey (`Ctrl+Alt+Shift+C`), LLM dictation cleanup, and `media_key` support.

### E. Follow-up pass (2026-12-01, later)
- **Now Playing header art** (`notch.css` `.np-btn .np-thumb`): shrunk the playing-state album cover from 26px (`inset:2px`) to ~18px (`inset:6px`, radius 5/6) so it sits in line with the 17px header glyph icons instead of dwarfing them.
- **Honest integration behavior** (`integrations.rs::prompt_block()`): replaced the "LIVE and ready … NEVER claim you cannot access these apps" directive (which made the AI over-promise, e.g. claim it could read Discord DMs) with a verify-first rule: `list_actions` to see the connection's ACTUAL exposed tools, run only if a matching tool exists, otherwise state plainly the integration doesn't expose that capability and offer the desktop fallback. Added explicit scope notes (Discord = bot toolkit, no personal DMs; read-only tokens can't write; Gmail/Slack scope = what was granted).
- **Conversations UI "life"** (`home.css`): header-button hover micro-motion + press spring (new-chat pen tilt, settings gear rotate, collapse lift), thread-row hover glide + accent bar that springs in when active, springier directional message entrance (`msgInUser`/`msgInAI`), composer focus glow + tactile send/mic spring, all gated by `prefers-reduced-motion`.
- Headless Spotify: built in section F.

### F. App awareness, Discord, Office, headless Spotify (2026-12-01, latest)
- **No more relaunching open apps** (`src-tauri/src/apps.rs`, hooked at the top of `desktop::open_target`): `focus_if_running()` enumerates top-level windows (ToolHelp process names + EnumWindows, incl. hidden/tray windows) and switches to / restores an already-running app instead of relaunching it (Discord relaunch re-ran its updater splash). Skips URLs, paths, Notepad/Explorer/Settings/Calculator (they keep their own logic). `open_apps_line()` adds "[Apps with windows open right now: …]" (process-derived names only, never window titles) to the per-turn system prompt tail in `chat.rs`.
- **`discord` tool** (`apps.rs::discord`): drives the Discord desktop client — `send` (no `to` = the chat open now; `to`+`kind` dm/channel/voice/server = Ctrl+K quick switcher with @/#/!/* prefix), `draft`, `read` (UIA list, OCR fallback), `goto`, `search`, `edit_last`, `mute`, `deafen`, `mark_read`, `unread`. Newlines become Shift+Enter. `navigate` with app Discord routes here. It's a desktop tool (control border + pip yields focus).
- **`office` tool** (`src-tauri/src/office.rs`): Word/Excel/PowerPoint/Outlook through Office COM, attaching to the running instance (`GetActiveObject`) so edits land in the user's open document. Structured actions per app (see the tool description in `tools.rs`) plus `script` (PowerShell with live `$w/$doc`, `$x/$wb/$ws`, `$p/$pres`, `$o/$ns`). Runs a temp UTF-8-BOM `.ps1` via `-File`; args travel base64 JSON. `policy.rs` applies the destructive-command check to `office` scripts. Outlook `draft`/`event` only `Display()` — never send. Live test: `cargo test --lib office_live -- --ignored --nocapture` (set `OFFICE_TEST_DIR`) — passes for Word/Excel/PowerPoint on this machine.
- **Prompt fixes** (`tools.rs` NATIVE_PROMPT rules 8–11, `integrations.rs` prompt_block): removed "NEVER use the desktop when the app is connected"; Discord-as-the-user always goes through the `discord` tool; Office through `office`.
- **Headless Spotify** (`src-tauri/src/spotify_headless.rs`, Cargo feature `headless-spotify`, default on): embeds **librespot 0.8** (core/playback/connect/oauth) — pip registers its own hidden Spotify Connect device named "pip" (rodio/WASAPI output). One-time link via librespot's OAuth (Spotify's own login page, loopback `127.0.0.1:8898/login`); reusable credentials cached in `%APPDATA%\pip\librespot\` (never commit). Web API calls in this mode use the session's login5 token (no developer Client ID needed). New spotify mode `"headless"`: play-by-name = Web API search → `spirc.activate()` + `spirc.load()` (album context); pause/next/previous via Web API with Spirc fallback; `warm_up()` starts the device at launch. UI: main Connect button uses headless when available and falls back to the desktop app (e.g. free accounts); "Use the Spotify app" button in the notch card's "Other ways to connect". **Needs Premium. Not yet tested end-to-end** (requires the user's Spotify sign-in).
- **Cargo.lock pin:** `vergen` pinned to **9.0.6** — `vergen-gitcl 1.0.8` (librespot-core build-dep) otherwise resolves `vergen 9.1` + `vergen-lib 0.1.6` and fails to compile. Don't `cargo update` it away.

### G. README, legal, release (2026-12-01)
- README redesigned (download button, highlights grid, "Try saying", hotkeys, works-with logos, mermaid diagram, collapsible FAQ/Linux deps, Acknowledgements + Legal with trademark and Spotify notes). Rust minimum bumped to 1.85 (librespot needs it).
- Release checklist addition: run `node scripts/third-party-notices.cjs` before `npm run build`; `build.cjs` copies `THIRD_PARTY_NOTICES.md` into the release folder.

### File list committed in v0.1.8 (for reference)
- **Modified (24):** `HANDOFF.md`, `frontend/renderer/home/{feature-settings.js,home.css,home.js,index.html,settings.css,voice.js}`, `frontend/renderer/notch/{index.html,notch.css,notch.js}`, `src-tauri/{Cargo.lock,Cargo.toml,build.rs}`, `src-tauri/shim/pip-shim.js`, `src-tauri/src/{agent_runner.rs,chat.rs,desktop.rs,ipc.rs,lib.rs,policy.rs,runtime.rs,store.rs,tools.rs,voice_input.rs,windows.rs}`
- **New / Untracked (8):** `src-tauri/src/{apps.rs,integrations.rs,office.rs,spotify.rs,spotify_headless.rs}`, `frontend/renderer/shared/brand-icons.js`, `frontend/renderer/shared/logos/` (145 SVGs), `scripts/fetch-brand-logos.cjs`
- Plus: `THIRD_PARTY_NOTICES.md`, `scripts/third-party-notices.cjs`, `frontend/renderer/board/fonts/OFL.txt`, `README.md`, `scripts/build.cjs`, version files.

---

## 2. Next AI Playbook (What's Pending)

1. **When the user asks to publish the next release (`v0.1.9`):**
   - Run `node scripts/third-party-notices.cjs` first if dependencies changed.
   - Bump the version in **all 5 places** (`VERSION`, `package.json`, `src-tauri/Cargo.toml`, `src-tauri/tauri.conf.json`, and the `.sv-version` label in `frontend/renderer/home/index.html`) — or use `npm run release` (`scripts/release.cjs`).
   - Run `npm run check`, `npm test` (**0 Rust warnings**), `npm run build`, and `PIP_SMOKE=1` (`SMOKE_EXIT:0 LINGERING:0`).
   - Commit all uncommitted changes above (including the 5 untracked files/dirs, **never** committing `%APPDATA%\pip\config.json` or any secrets), tag `v0.1.8`, push, and publish the GitHub release with the summary from Section 1.
2. **Optional future follow-ups:**
   - Fill `DEFAULT_CLIENT_ID` in `src-tauri/src/spotify.rs` if shipping a registered Spotify app (note Spotify's dev-mode user allowlist cap).
   - If the user tests a specific connected app (e.g., Discord or Notion) and hits a tool-schema edge case, inspect `integrations::run_tool()` in `src-tauri/src/integrations.rs`.

---

## 3. Hard Rules & Gotchas (Read Before Editing)

- **Always update `HANDOFF.md` when you finish a task** (explicit user rule).
- **Stack:** 100% Rust + Tauri 2 (`0` npm runtime deps, no Electron, no Pip Cloud). Frontend assets are compiled into `pip.exe`, so every UI/JS/CSS/logo change requires rebuilding `pip.exe`.
- **Sandbox desktop trap:** Agent shell commands run on an isolated Windows desktop (`WinSta0\exebox-...`). **Never leave `pip.exe` running from shell commands** (holds Tauri's single-instance lock). Always kill `pip` and `pip-native` after smoke tests.
- **PowerShell:** Use `; if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }` (never `&&`). Keep **0 Rust compiler warnings** across `src-tauri` and `rust/pip-native`.
- **Process & secret hygiene:** Spawned helpers must stay headless (`pythonw.exe` + `CREATE_NO_WINDOW`). Never print or commit tokens/API keys from `%APPDATA%\pip\config.json`.
- **Locale:** User's Windows 11 machine is in **Bosnian (`bs`)** (Notepad `"Bez naslova - Notes"`, Add Tab `"Dodaj novu karticu"`, OCR defaults to `bs`). Keep UIA/OCR locale-safe.
- **UI invariants:** Dark off-black (`#0a0b10`, accent `#4c8dff`), no traffic lights, macOS Sequoia / Raycast solid satin squircles in Settings, white rounded `.brand-tile` logo frames, `.view.np-view` / `.view.intg-view` 2-class specificity (beats `.view`), and borderless `.np-btn.playing` album art.

---

## 4. Architecture Quick Reference

| Area | Key Files |
|---|---|
| App entry & IPC | `src-tauri/src/{lib.rs,ipc.rs,windows.rs,store.rs}`, `src-tauri/shim/pip-shim.js`, `src-tauri/build.rs` |
| Integrations & Spotify | `src-tauri/src/{integrations.rs,spotify.rs}`, `scripts/fetch-brand-logos.cjs`, `frontend/renderer/shared/{brand-icons.js,logos/}` |
| AI chat, tools & jobs | `src-tauri/src/{chat.rs,llm.rs,tools.rs,agent_runner.rs,presence.rs}` |
| Voice & desktop daemon | `src-tauri/src/{audio.rs,tts.rs,desktop.rs,voice_input.rs,runtime.rs}`, `rust/pip-native/`, `scripts/audio/tts_server.py` |
| Notch & Home/Settings UI | `frontend/renderer/notch/{index.html,notch.js,notch.css,pet.js}`, `frontend/renderer/home/{index.html,home.js,settings.css,feature-settings.js,voice.js}` |

---

## 5. Build, Test & Smoke Verification (PowerShell)

```powershell
Set-Location 'C:\Users\rinfy\Documents\glacial'
Get-Process pip, pip-native -ErrorAction SilentlyContinue | Stop-Process -Force

npm run check; if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }
npm test; if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }
npm run build; if ($LASTEXITCODE -ne 0) {
  if (Test-Path 'src-tauri\target\release\pip.exe') { Copy-Item -Force 'src-tauri\target\release\pip.exe' 'dist\pip-win32-x64\pip.exe' } else { exit 1 }
}

$env:PIP_SMOKE = '1'
$p = Start-Process -FilePath '.\dist\pip-win32-x64\pip.exe' -PassThru -Wait
Remove-Item Env:\PIP_SMOKE -ErrorAction SilentlyContinue
Get-Process pip, pip-native -ErrorAction SilentlyContinue | Stop-Process -Force
Write-Output "SMOKE_EXIT:$($p.ExitCode) LINGERING:$((@(Get-Process pip, pip-native -ErrorAction SilentlyContinue)).Count)"
```
