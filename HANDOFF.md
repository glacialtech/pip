# Pip, AI Session Handoff

> **Last updated:** 2026-12-24  
> **Repo:** `glacialtech/pip` (private) · **Branch:** `main` · **Latest release:** **`v0.1.10`** (`3f560c1`, published 2026-12-02, https://github.com/glacialtech/pip/releases/tag/v0.1.10)  
> **Working tree:** uncommitted section R computer-use changes (plus leftover `src-tauri/target-codex-llm/` folder, which must not be committed). Wording across the app and docs follows the style rules in section 3.  
> **v0.1.10 verification:** `npm run check` 29/29 · `npm test` 27 Rust + 5 readiness · **0 Rust warnings** (incl. bootstrapper) · `SMOKE_EXIT:0 LINGERING:0` · assets `bootstrapper.exe` (6.7 MB), `Pip-windows-x64.zip` (7.9 MB), `install.sh`; `Pip-linux-x64.tar.gz` is attached by the Linux CI workflow on the tag push.  
> **Prior releases:** `v0.1.9` (`5f2d88e`), `v0.1.8` (`8770ec0`).  
> **Note:** the full commit history was reworded on 2026-12-02 (professional, single subject line, no bodies), so commit hashes differ from earlier notes; all release tags were re-pointed and the releases are intact.

---

## 1. What shipped in `v0.1.8` (released 2026-12-01)

Everything below is committed, tagged `v0.1.8` and published as a GitHub release (assets: `bootstrapper.exe`, `Pip-windows-x64.zip`, `install.sh`). Releases now also ship `THIRD_PARTY_NOTICES.md`, regenerate it with `node scripts/third-party-notices.cjs` whenever Cargo dependencies change (it reads all three manifests: pip, pip-native, bootstrapper). The font license lives in `frontend/renderer/board/fonts/OFL.txt`.

### A. Automatic 1-Click Integrations (145 Apps + Real Official Web Logos)
- **Zero-setup 1-click browser integration** (`src-tauri/src/integrations.rs`, `store.rs`, `ipc.rs`, `lib.rs`, `shim/pip-shim.js`):
  - **Direct first-party official remote MCP OAuth 2.1 DCR + PKCE** (`RFC 9728` + `RFC 8414` + `RFC 7591` + ephemeral `127.0.0.1:<port>/callback` + Streamable HTTP JSON/SSE + auto token refresh) for **32 verified apps** (Notion, Linear, Jira, Confluence, Stripe, Canva, Supabase, Vercel, Sentry, Intercom, PayPal, Square, Webflow, Monday.com, Miro, ClickUp, Zapier, Dropbox, Todoist, Airtable, GitLab, Hugging Face, Klaviyo, Brevo, Mailchimp, Basecamp, Contentful, Fireflies, Attio, Coda, Wix, PostHog), clicking **Connect** goes straight to the app's own OAuth consent page with zero API keys or middleman.
  - **Automatic zero-key Connect bridge** (`https://connect.composio.dev/mcp` via OAuth 2.1 DCR + PKCE) for the remaining **110+ apps** (Gmail, Google Calendar/Drive/Docs/Sheets, Discord, Slack, GitHub, Figma, Zoom, HubSpot, Salesforce, Microsoft Teams/Outlook, Apaleo, Zoho, WhatsApp, YouTube, etc.), no API key setup banners; clicking **Connect** opens browser sign-in automatically and polls until `ACTIVE`.
  - **Instant local native connectors**: **Spotify** (1-click desktop GSMTC + optional OAuth PKCE account sign-in) and **Obsidian** (1-click native Windows folder picker via `tauri_plugin_dialog`).
  - **Optional fallback**: If browser OAuth fails/cancels, an inline drawer lets the user connect via API token or custom MCP URL. All secrets (`token`, `accessToken`, `refreshToken`, `clientSecret`, `composioApiKey`) are redacted in `store.rs`.
- **145/145 authentic official square SVG brand logos** (`scripts/fetch-brand-logos.cjs`, `frontend/renderer/shared/brand-icons.js`, `frontend/renderer/shared/logos/`):
  - Fetched directly from `https://logos.composio.dev/api/<toolkit>` (`550.2 KB` offline bundle, 0 missing/wide/broken, Spotify tinted official `#1ED760` green), rendered in crisp white rounded `.brand-tile` frames (`rgba(255,255,255,.96)`) with live CDN fallback allowed in both `notch/index.html` and `home/index.html` CSP headers.
  - Added recursive `emit_rerun_tree("../frontend/renderer")` to `src-tauri/build.rs` so Cargo always re-embeds updated frontend assets and logos.

### B. Full AI Awareness & Live Tool Execution for Connected Apps
> Superseded in part by E/F: the "never use the desktop / never say you lack access" wording was replaced with verify-first behavior, and Discord-as-the-user now goes through the `discord` desktop tool.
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
- **`discord` tool** (`apps.rs::discord`): drives the Discord desktop client, `send` (no `to` = the chat open now; `to`+`kind` dm/channel/voice/server = Ctrl+K quick switcher with @/#/!/* prefix), `draft`, `read` (UIA list, OCR fallback), `goto`, `search`, `edit_last`, `mute`, `deafen`, `mark_read`, `unread`. Newlines become Shift+Enter. `navigate` with app Discord routes here. It's a desktop tool (control border + pip yields focus).
- **`office` tool** (`src-tauri/src/office.rs`): Word/Excel/PowerPoint/Outlook through Office COM, attaching to the running instance (`GetActiveObject`) so edits land in the user's open document. Structured actions per app (see the tool description in `tools.rs`) plus `script` (PowerShell with live `$w/$doc`, `$x/$wb/$ws`, `$p/$pres`, `$o/$ns`). Runs a temp UTF-8-BOM `.ps1` via `-File`; args travel base64 JSON. `policy.rs` applies the destructive-command check to `office` scripts. Outlook `draft`/`event` only `Display()`, never send. Live test: `cargo test --lib office_live -- --ignored --nocapture` (set `OFFICE_TEST_DIR`), passes for Word/Excel/PowerPoint on this machine.
- **Prompt fixes** (`tools.rs` NATIVE_PROMPT rules 8–11, `integrations.rs` prompt_block): removed "NEVER use the desktop when the app is connected"; Discord-as-the-user always goes through the `discord` tool; Office through `office`.
- **Headless Spotify** (`src-tauri/src/spotify_headless.rs`, Cargo feature `headless-spotify`, default on): embeds **librespot 0.8** (core/playback/connect/oauth), pip registers its own hidden Spotify Connect device named "pip" (rodio/WASAPI output). One-time link via librespot's OAuth (Spotify's own login page, loopback `127.0.0.1:8898/login`); reusable credentials cached in `%APPDATA%\pip\librespot\` (never commit). Web API calls in this mode use the session's login5 token (no developer Client ID needed). New spotify mode `"headless"`: play-by-name = Web API search → `spirc.activate()` + `spirc.load()` (album context); pause/next/previous via Web API with Spirc fallback; `warm_up()` starts the device at launch. UI: main Connect button uses headless when available and falls back to the desktop app (e.g. free accounts); "Use the Spotify app" button in the notch card's "Other ways to connect". **Needs Premium. Not yet tested end-to-end** (requires the user's Spotify sign-in).
- **Cargo.lock pin:** `vergen` pinned to **9.0.6**, `vergen-gitcl 1.0.8` (librespot-core build-dep) otherwise resolves `vergen 9.1` + `vergen-lib 0.1.6` and fails to compile. Don't `cargo update` it away.

### G. README, legal, release (2026-12-01)
- README redesigned (download button, highlights grid, "Try saying", hotkeys, works-with logos, mermaid diagram, collapsible FAQ/Linux deps, Acknowledgements + Legal with trademark and Spotify notes). Rust minimum bumped to 1.85 (librespot needs it).
- Release checklist addition: run `node scripts/third-party-notices.cjs` before `npm run build`; `build.cjs` copies `THIRD_PARTY_NOTICES.md` into the release folder.

### File list committed in v0.1.8 (for reference)
- **Modified (24):** `HANDOFF.md`, `frontend/renderer/home/{feature-settings.js,home.css,home.js,index.html,settings.css,voice.js}`, `frontend/renderer/notch/{index.html,notch.css,notch.js}`, `src-tauri/{Cargo.lock,Cargo.toml,build.rs}`, `src-tauri/shim/pip-shim.js`, `src-tauri/src/{agent_runner.rs,chat.rs,desktop.rs,ipc.rs,lib.rs,policy.rs,runtime.rs,store.rs,tools.rs,voice_input.rs,windows.rs}`
- **New / Untracked (8):** `src-tauri/src/{apps.rs,integrations.rs,office.rs,spotify.rs,spotify_headless.rs}`, `frontend/renderer/shared/brand-icons.js`, `frontend/renderer/shared/logos/` (145 SVGs), `scripts/fetch-brand-logos.cjs`
- Plus: `THIRD_PARTY_NOTICES.md`, `scripts/third-party-notices.cjs`, `frontend/renderer/board/fonts/OFL.txt`, `README.md`, `scripts/build.cjs`, version files.

---

## 1b. What shipped in `v0.1.9` (released 2026-12-02)

Sections H–L. All committed, tagged `v0.1.9`, and published as a GitHub release (assets: `bootstrapper.exe`, `Pip-windows-x64.zip`, `install.sh`).

### H. Notch click-through fix (2026-12-02)
- **Bug:** apps right next to the collapsed pill couldn't be clicked. The notch HWND is a rectangle (118×12 collapsed, 176×42 while the hold ring shows, 118×32 in voice mode, bigger mid-animation) and every transparent pixel in it swallowed clicks.
- **Fix:** the notch window is now click-through by default (`windows.rs` sets `set_ignore_cursor_events(true)` at startup). `notch.js::updateNotchHit()` hit-tests every cursor update (backend `notch:cursor` feed + webview `mousemove`) against the live pill/panel rect (1px pad collapsed, 4px expanded) and the visible mascot-dock pieces, and calls the new `notch_hit` IPC (`ipc.rs`, shim `setNotchHit`) to accept clicks only over real UI. It's re-run from `reportHitRegion()` after layout changes. The cursor feed in `runtime.rs` now covers 420px below the top (was 300) so tall panels stay covered.
- **Verified:** with `WS_EX_TRANSPARENT` readings, the area beside the pill is click-through (it wasn't in v0.1.8), and the pill itself takes clicks. Via WebView2 CDP (`WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS=--remote-debugging-port=…`), hover-hold still expands after 900 ms, the panel takes clicks, and leaving closes it. The agent sandbox desktop's cursor feed doesn't follow `SetCursorPos`, so real hover can't be tested there; CDP `handleHover(x, y)` is the reliable way.
- Not released yet; ship as `v0.1.9` when the user says so.

### I. Livelier first-run tour with full-screen dim + spotlight (2026-12-02)
- **Full-screen dim:** `onboarding.js` calls the new `tour_fullscreen` IPC (`ipc.rs` → `windows::set_home_fullscreen`, shim `tourFullscreen`) to stretch the home/island window over the whole primary monitor while the tour runs, then restores `island_bounds` after the exit fade. The island is CSS-centered at the top, so it doesn't move.
- **Spotlight:** `.pt-spot` is a rounded cutout whose `0 0 0 200vmax` box-shadow is the dim; it glides/morphs (spring transitions on left/top/width/height/radius, radius copied from the target + padding) between targets, with a glow, a breathing `.pt-ring`, and a ripple pulse each step. It opens over the whole screen and irises in at start, and irises out on finish. The island is no longer raised above the scrim, so everything except the spotlit control is dimmed; only the card and pip sit above.
- **Moving card + pip:** the card glides under the target (above it if there's no room) with a pointer tail aimed at the target's center, leans into the direction of travel (`.moving`), and lands with a squash (`.landing`). Content re-enters staggered from the travel direction, with a typing caret and a progress-bar shimmer. Pip perches on the card edge facing the target, follows with a slight delay, leans toward it, floats, and hops each step. Everything respects `prefers-reduced-motion`.
- **Verified** in a browser preview of `home/index.html` (served locally) by driving `PipTour.start()`: the spotlight lands exactly on each target (mic: 9px pad, tail centered on it), and finish removes all tour nodes/classes. A hidden preview pane throttles animations, so mid-motion screenshots look stale. Rust compiled with 0 warnings and readiness tests pass. **Not yet seen in the real app window** (the user's own `npm run dev` instance held the single-instance lock).


### J. Rewrite mode, integrations pass, Now Playing + small fixes (2026-12-02)
- **Wispr-style rewriting (`src-tauri/src/rewrite.rs`, new):** styles `prompt` (rough words → a clear prompt for an AI; never answers it), `smarter` (sharper but human), `humanize` (de-AI text), `polish`, `shorter`, `formal`, `casual`, `friendly`, `email`. Every style shares `HUMAN_RULES` (no em dashes, no stock AI words like delve/tapestry/pivotal, varied sentence length, contractions, no triplets or summary endings, keep meaning, output only the text); `strip_wrapping` removes fences, quotes, labels and stray em dashes. Result always goes to the clipboard, a `notch:toast` says "Improved prompt copied", and `paste:true` presses Ctrl+V in the focused app. Sources: `text`, `clipboard`, `selection` (Ctrl+C from the foreground app; refused when pip is focused).
  - **AI:** new `rewrite` tool in `tools.rs` (schema, NATIVE_PROMPT rule 12, PC_TOOLS_PROMPT line, `wants_rewrite()` regex feeds both tool selection and `needs_tools`, `is_mutator` only when `paste`, label "improving your prompt").
  - **Voice hotkeys:** `voice_input.rs` `styled_or_clean()`, if a dictation / copy-transcript recording starts with a command ("make my prompt better, …", "make this sound smarter: …", "humanize this …", "make it more formal …"), `rewrite::detect_command` picks the style and rewrites the rest instead of plain cleanup. `voice.js` announces the styled message.
  - IPC `rewrite_text` + shim `rewriteText(opts)` for any future UI button. Unit tests: `rewrite::tests` (command detection, wrapper stripping).
- **Integrations pass (inspired by ChatGPT/Claude connectors, Poke/Martin-style briefings):**
  - Catalog is now sectioned: **Daily brief** card → **Connected** → **On this PC · no sign-in** → **Add more**. Connected apps that aren't in the static catalog (custom MCP, synced Composio) are listed too.
  - **Health check:** `integrations::check(slug)` (IPC `integrations_check`, shim `integrationsCheck`) runs the same `list_actions` the AI uses and stores `actions` / `checkError` / `checkedAt` on the app entry; `status()` returns them. The notch auto-checks newly connected apps and shows "N actions ready for pip" or "needs attention" + Retry.
  - **Try-asking chips:** per-app starter prompts (`INTG_TRY`, `BUILTIN_TRY` in `notch.js`); clicking one sends it to the notch quick ask (`askPipFromNotch`).
  - **On this PC:** `apps::builtin_status()` (IPC `apps_builtin_status`, shim `builtinApps`) reports Discord / Word / Excel / PowerPoint / Outlook installed+running (process snapshot + Office16/15 and `%LOCALAPPDATA%\Discord*\Update.exe` paths). Logos map to the "Microsoft X" brand icons.
  - **Daily brief:** "Brief me" asks pip now; the "Every morning at 8:30" checkbox creates/pauses a routine named `Daily brief` via `saveRoutine` / `pauseRoutine`.
  - `integrations::prompt_block` gained cross-app guidance (read in one app, act in another; "catch me up" sweeps connected apps; state exactly what will be sent before sending).
- **Now Playing:** the placeholder vinyl is replaced by a record sleeve (album art, or a gradient + note when there's no art) with a grooved disc that slides out and spins while playing (label = album art, static shine layer). The progress bar is now a seek slider (18px hit area, knob on hover/drag, arrow keys ±5 s / Shift ±15 s, Home/End). Seeking goes through new `spotify::seek` → Web API `/me/player/seek`, librespot `spirc.set_position_ms` (headless), or SMTC `TryChangePlaybackPositionAsync` (desktop app). IPC `spotify_seek`, shim `spotifySeek`. Polls within 1.8 s of a seek keep the local position so the knob doesn't snap back.
- **Fixes:** settings view, the bar's Conversations button now closes settings and opens the history drawer, New conversation closes settings and starts a chat (`home.js`). Tour card, the progress bar is a full-card clip layer with `border-radius: inherit`, so it follows the rounded corners instead of sticking out as a flat strip (`onboarding.css`).
- **Verified:** `cargo test` 26 passed (2 ignored live tests), readiness tests 5/5, no compiler warnings. Notch UI checked in a browser preview with a mocked `window.pip` (seek drag → one `spotifySeek(173390)` call; sleeve/disc with and without art; integrations sections, health text, chips → quick ask). **Not verified:** real seeking on each Spotify mode, rewrite quality on the user's model, selection grab/paste in real apps, Office/Discord detection on the user's PC.
- **Gotcha:** Python `open(..., 'w')` on Windows writes CRLF; this repo is LF. Use `newline=''` or run `sed -i 's/\r$//'` afterwards.

### K. Developer settings: working Reload UI, debug terminal, richer diagnostics (2026-12-02)
- **Reload UI bug:** `location.reload()` restarted the home page with the island closed while `runtime.island_open` stayed true and `HOME_READY` stayed set, so the window came back empty and the button looked dead. Now `dev::reload_ui(scope, reopen)` (IPC `dev_reload_ui`, shim `devReloadUi`) marks home unready (`windows::mark_home_unready`), clears `island_open`, hides home, and `eval("location.reload()")`s every webview ("all") or just home. `home_ready` then calls `dev::take_reopen()` → `open_island` + `ui:openSettings {cat:"developer"}`. `openSettingsView(opts)` in `home.js` accepts `{cat}`.
- **Log buffer (`debug_log.rs`, new):** 2000-line ring buffer. `debug_log::install()` runs first in `run()` and is the `log` crate logger (previously no logger was set, so every `log::` call was dropped). All `eprintln!` in `src/*.rs` (except `main.rs`/`debug_log.rs`) became `crate::dlog!`, which prints and records. Webview errors, unhandled rejections and `console.error`/`warn` (max 10/s, shim) go through `pip_log` into the buffer with source `ui:<window>`.
- **Debug terminal (`dev.rs`, new; UI in Developer settings):** live log stream (polls `dev_logs` every 1 s only while Developer is visible), Errors-only and Follow toggles, Copy/Clear, history (↑/↓), Ctrl L, quick chips. Commands: help, status, logs [n], errors, clear-logs, config [path] (secrets redacted; `hotkey` keys kept), tools <message> (shows the exact tool set the router would send), tool <name> <json> (runs one pip tool via `tools::execute_calls`), fg, windows, apps, ui [filter], integrations, spotify, rewrite <style> <text>, ps <cmd> / !<cmd>, reload [home], clear.
- **Diagnostics card:** backend `dev::snapshot` (IPC `dev_snapshot`): version + build profile, uptime, pid, working-set RAM (`Win32_System_ProcessStatus` feature added), state, model, STT/TTS modes, hotkeys, integrations, Spotify mode, window visibility, log/warn/error counts, data folder. Buttons: Copy diagnostics (now includes snapshot + recent errors; clipboard fallback for WebView2), Reload UI, Reload this window, Export logs (`dev_export_logs` → `Downloads\pip-log-<time>.txt`, revealed in Explorer), Open data folder (`dev_open`; reveal is limited to exported `pip-log-*.txt`).
- **Verified:** `cargo test` 27 passed (new `dev::tests::redacts_secrets_but_keeps_shape`), readiness 5/5, JS syntax checks. **Not seen in the real app yet.**

### L. Bootstrapper runs fully windowless (2026-12-02)
- **Bug:** the installer/updater (`rust/bootstrapper/src/main.rs`) is a Tauri GUI app, but every console helper it spawned used a bare `Command::new`, so each flashed a black terminal window: `where` (dependency probe), the `python`/`py`/`ollama` `--version` probes (these run at startup via the `status` command, so windows popped the moment the installer opened), `taskkill` (stop running pip), `tar` (extract the archive), and the final `pip.exe` launch.
- **Fix:** new `quiet_command()` helper sets the Windows `CREATE_NO_WINDOW` creation flag (`0x08000000`) via `std::os::windows::process::CommandExt::creation_flags`; all five spawn sites go through it. Guarded with `#[cfg(windows)]` (+ `#[allow(unused_mut)]`) so it still builds on other platforms.
- **Verified:** `cargo check` and `cargo build --release` on the bootstrapper both at **0 warnings**; `bootstrapper.exe` 6.7 MB. Real end-user install flow not re-run on hardware (behavior change is the creation flag only).

### M. Linux build + CI (2026-12-02, after v0.1.9)
- **Problem:** `install.sh` downloads `Pip-linux-x64.tar.gz` from the latest release, but no release had ever shipped it (every build ran on Windows), so the Linux one-liner always 404'd. pip can't be cross-compiled from Windows (needs webkit2gtk/GTK), and the user's local Docker was broken (Inference-manager socket bug), so the Linux build moved to **GitHub Actions**.
- **Workflow (`.github/workflows/linux-build.yml`):** builds on `ubuntu-latest`, installs `libwebkit2gtk-4.1-dev`, `libgtk-3-dev`, `libayatana-appindicator3-dev`, `librsvg2-dev`, `libasound2-dev` (ALSA for rodio), `libssl-dev`, `pkg-config`, `build-essential`, then runs `node scripts/build.cjs` and tars `dist/pip-linux-x64` → `Pip-linux-x64.tar.gz`. Triggers: push to `linux-build` (CI artifact only), `workflow_dispatch` with a `release_tag` input, and `push` of a `v*` tag (attaches the tarball to that release via `gh release upload`). Needs `permissions: contents: write`; Rust cache via `Swatinem/rust-cache`.
- **build.cjs:** now skips the `rust/pip-native` build on non-Windows (Windows-only UIA/OCR helper); staging already only bundled it when present.
- **Result:** the Linux app **compiled clean on the first CI run**, the codebase was already cfg-gated (every `windows::` use is behind `#[cfg(windows)]`, with `#[cfg(not(windows))]` fallbacks in `windows.rs`, `apps.rs mod sys`, `tts.rs`, `spotify.rs mod local`; `office.rs` shells PowerShell with no Win32 imports). `Pip-linux-x64.tar.gz` (8.7 MB; top-level `pip-linux-x64/` with the ELF `pip`, `pip.png`, scripts, browser-extension, docs; no `pip-native`) was attached to the **v0.1.9** release, so the Linux install command now works. Future `vX.Y.Z` tag pushes build and attach the Linux tarball automatically.
- **Runtime deps (`install.sh`):** the Linux binary dynamically links WebKitGTK 4.1 + GTK3, so a bare system fails at launch with `libwebkit2gtk-4.1.so.0: cannot open shared object file`. `install.sh` now auto-installs the runtime libs for the detected package manager (pacman: `webkit2gtk-4.1 gtk3 libayatana-appindicator librsvg alsa-lib`; apt/dnf/zypper equivalents), skips when `libwebkit2gtk-4.1.so.0` is already linkable, and is opt-out via `PIP_SKIP_DEPS=1`. Confirmed needed on Arch.
- **Startup crash fixed (first real run, Arch/CachyOS):** the Linux `pip` launched (hotkeys + tray OK) but aborted in tao `event_loop.rs:459` (`window.window().unwrap()` on None), the notch/companion overlays called `set_ignore_cursor_events(true)` *before* being shown, and on GTK that unwraps an unrealized GDK window. Fixed with `windows::set_click_through()` (on non-Windows only applies once the window is visible) plus reordering so overlays are shown before click-through is set; the other `set_ignore_cursor_events` calls (open_island, set_home_fullscreen, yield_to_desktop, island_hit, notch_hit) route through the same helper. Rebuilt via CI and re-attached to **v0.1.9** (`--clobber`). Windows build stays 0-warning.
- **Not verified on hardware:** whether the webkit2gtk window actually renders and audio/global-shortcuts/tray behave on Linux is still unconfirmed, awaiting the user's re-test after the crash fix. Windows-only features (SMTC/GSMTC Spotify, Office COM, EnumWindows app control, UIA/OCR via pip-native) are no-op stubs there; webkit2gtk rendering, ALSA audio, global shortcuts, and the tray are untested on Linux.

---

### N. antislop UI pass (2026-12-10, unreleased)
- Ran the antislop skills (core, ui, copywriting, human, code) in AFTER mode over every UI surface. Report with all 135 findings, outcomes and the Delivery Gate: `anti-slop/audit-001-2026-12-10.md`. 131 fixed, 1 refuted, 3 held for the owner (R-30: HeyClicky-style integrations list, Dynamic-Island Now Playing, macOS-notch pill shape).
- Highlights: shared `--text-3` raised to #878d9b (was 3.6 to 4.1:1); accent buttons with white text use #2f6fe0; every JS animation loop checks prefers-reduced-motion; the whiteboard has its own reduced-motion rule; endless idle loops, decorative glows and orbs removed; the status dot only morphs while pip is busy; error/empty states name cause and next step; whiteboard Clear clears instead of closing; installer uninstall dialog manages focus; disabled buttons use cursor: not-allowed; Model settings icon is a chip, not a sparkle.
- Browser click-through harness (not in the repo): serve the repo and inject a fake `window.__TAURI__` (invoke returns defaults, listen records callbacks) plus the real `src-tauri/shim/pip-shim.js` before each renderer `index.html`. Feed it `store.rs` DEFAULTS for `settings_get` or Settings throws on missing sections.
- UI changes ship only in the next build (v0.1.11).

### O. unslop UI pass (`heydamir/unslop`, 2026-12-22, unreleased)
- Ran the nine-pass `unslop` workflow (by Damir Sokolovsky, `@heydamir`, CC BY 4.0) across every UI surface: shared tokens (`shared/{theme.css,m3.css}`), island chat and settings (`home/*`), onboarding tour (`home/onboarding.*`), notch (`notch/*`), whiteboard (`board/*`), companion overlay (`companion/companion.css`), bootstrapper (`rust/bootstrapper/ui/*`), and browser extension (`browser-extension/popup.css`).
- Direction: Night-Sky Ink palette (`#07080d`, `#0b0d14`, `#11141c`, `#1a1e28`, `#222836`, `#eef0f5` / `#a3a9b8` / `#848ca2` ink, cool hairlines, cobalt `#4c8dff` accent and `#2f6fe0` primary actions with white text at 4.70:1 WCAG AA and subtle 1px top highlights) paired with pip's living moments and a consistent `<kbd>` keycap signature detail.
- Focal moments and additions: unboxed floating 64px pixel-cloud mascot in the Island empty state perched over a softly edge-masked day/night slice of `notch/meadow-{night,day}.png` (`Say it, pip does it`), plus unboxed floating mascot in Developer Mascot Lab and bootstrapper; live `<kbd>` keycaps in conversation search (`Ctrl K`), composer push-to-talk hint, and Settings Shortcuts (live-updated on input); upgraded Settings Model and Usage with muted title context (`Model Dynamic`, `Connected apps 3 active`), right-aligned mono sidebar counts, 2-column provider cards with colored series dots (no truncated subtitles), 28px `tabular-nums` Requests/Tokens KPIs, proportional share bar with `%` scale, and aligned ranked provider share bars; restored liquid-morphing `.status-circle-dot` notch orb (kept per owner preference), matte night-sky vinyl sleeve with pressed center ring and subtle blurred album-art backdrop on Now Playing, warm morning-amber Daily Brief card, and live colored dots in bootstrapper status badges.
- Craft cleanup: replaced pastel M3 dark tints (fixing white-on-`#adc6ff` Save button contrast) and rainbow gradient Settings sidebar squircles with unified 16px stroke-1.5 monochrome line icons (cobalt on active nav item, cobalt mono `Dynamic` pill); toned repeating catalog `Connect` buttons to cobalt-tinted fills (solid cobalt on hover) while keeping single screen CTAs solid cobalt; snapped spacing onto the 4px scale with nested radii; removed neon box-shadow glows, uppercase tracked labels, negative tracking on small text, and bouncy overshoot curves in favor of `cubic-bezier(0.22, 1, 0.36, 1)`; cleaned copy (removed greetings, wordy placeholders, and trailing periods on short captions); added `flex: 0 0 auto` to `.sv-nav-btn` so the Settings nav indicator pill never squishes on open.
- Verified visually via headless Chrome screenshots across home, settings (Model, Usage, Connected apps, Shortcuts, Developer), tour, notch, whiteboard, and bootstrapper, plus `npm run check` and `npm test`. Requires rebuilding `pip.exe` and `bootstrapper.exe` to ship.

### P. Browser extension pairing, profile lifecycle & SPA navigation (`browser-extension/*`, 2026-12-22, unreleased)
- Coordinated with the backend `browser_bridge` loopback server (`127.0.0.1:17374` with fallback port, 64-char hex token, `X-Pip-Client` single-profile ownership, and extension-origin enforcement):
  - **Honest pairing & disconnect** (`browser-extension/{worker.js,popup.js,popup.html,README.md}`, `frontend/renderer/home/{feature-settings.js,home.js}`): popup and Settings → Browser report live `/hello` + `/poll` connection status, show the bound local address with one-click copy buttons for both pairing code and address, and send `POST /disconnect` when disconnecting.
  - **409 conflict vs restart handling** (`worker.js`): a rival-profile `409` persists `pausedConflict` in `chrome.storage.local` so `pip-reconnect` alarms and MV3 worker restarts never steal the session back until the user clicks **Connect to Pip** in that profile; a Pip-restart `409` (`Call /hello before polling`) immediately re-runs `/hello`.
  - **Signed-in SPA & navigation hardening** (`worker.js`): `open` supports `active: true` for foreground requests (keeping background job tabs collapsed in `Pip · <task>` tab groups) and optional single-round-trip `observe: true`; added `navigate` for in-place owned-tab navigation; `click` / `type` / `key` / `batch` recover cleanly when an action triggers a full-page unload and automatically adopt `target="_blank"` child tabs; `observe` extracts nested `[aria-label]`/`[title]` on icon buttons and link `href`s; `type` resets React `_valueTracker` and supports `submit: true`; covered targets refuse automatic consent clicks.
- Added `scripts/browser-extension.test.js` (6 tests wired into `npm test` in `package.json`), all passing alongside `npm run check` (30/30 JS files) and live Rust-worker interop checks.

### Q. Computer-use backend overhaul & loopback browser bridge (`src-tauri/src/*`, `rust/pip-native/*`, 2026-12-22, unreleased)
- Upgraded Pip's Rust computer-use engine using Anthropic Claude Computer Use, OpenAI CUA / Operator, Browser-Use, and OmniParser Set-of-Mark grounding patterns so signed-in browser workflows (such as `"Open olx.ba find my saved listings"`) and multi-step desktop tasks execute end-to-end:
  - **Universal domain resolution & page-load settling** (`desktop.rs::looks_like_domain_url`, `open_target`): replaced the 12-TLD whitelist with general domain syntax validation across all 2-24 letter country/generic TLDs (`.ba`, `.de`, `.co.uk`, `localhost:port`, etc.), native `ShellExecuteW` URL opening, automatic browser foregrounding, title/hydration settling, and tool activation on bare domains (`tools.rs`).
  - **Set-of-Mark (`#id`) visual grounding, screenshot coordinate scaling, & Claude-style `zoom`** (`desktop.rs`, `tools.rs`, `policy.rs`): screenshots (`1366px` max width) now overlay crisp `#1..#N` Set-of-Mark badges, subtle control outlines, and 4-edge `.1`..`.9` coordinate markers matched to an `[Interactive Elements on Screen]` table; `click`, `move`, `type` (`clear`, `submit`), and `scroll` target `id: N` at exact control centers (with `double`, `triple`, and `modifiers`), while downscaled screenshot pixel coordinates scale proportionately back to physical monitor pixels (`resolve_screen_coord`); added `zoom` for 2x native-pixel region crops with full-screen `0..1` reference ticks and regional WinRT OCR (`ocr_region`).
  - **Chromium/Firefox live DOM-to-UIA wakeup, active URL extraction, hardware hover events, & Bosnian diacritic folding** (`rust/pip-native/src/{winrt.rs,win.rs,linux.rs}`): sends `WM_GETOBJECT` / `AccessibleObjectFromWindow` to `Chrome_RenderWidgetHostHWND` / `MozillaWindowClass` so browsers expose live webpage UIA trees immediately, extracts the active address-bar URL, prioritizes webpage controls ahead of browser tabs/bookmarks (`ui_som`, `ui_list`), emits real `MOUSEEVENTF_MOVE | MOUSEEVENTF_ABSOLUTE` events so `:hover` dropdown menus open reliably, and folds Latin/Bosnian diacritics (`š/č/ć/ž/đ`, `fold_diacritics`) across UIA and OCR matching.
  - **Real loopback `browser_bridge` server & honest `browser` tool routing** (`browser_bridge.rs`, `lib.rs`, `tools.rs`): async `127.0.0.1:17374` HTTP bridge storing a 64-char hex token in `%APPDATA%/pip/browser/pairing.json`, enforcing extension-only `Origin`, Bearer auth, single-profile `X-Pip-Client` sessions, and generation-guarded long-polls (`/hello`, `/poll`, `/result`, `/disconnect`); hides the unpaired HTTP-only `browser` tool in foreground chat when disconnected so signed-in tasks never fall into cookie-less `reqwest` fetches, and drives the live signed-in extension (`open` with `observe: true`, `navigate`, `click`, `type`, `extract`, `screenshot`, etc.) when connected.
  - **Closed-loop verification & computer-use model routing** (`chat.rs`, `agent_runner.rs`, `providers.rs`): retains the 2 most recent screenshots for before/after visual verification, prevents premature stops after `open` on multi-step requests, fixes `verified_once` when spoken text streamed first, adds visual Set-of-Mark feedback to desktop steps in `agent_runner.rs`, routes computer-use prompts away from `"easy"` text-only models toward vision-capable models and `controlModel` (e.g. `gpt-4.1`), and embeds the Common Controls v6 manifest in `#[cfg(test)]` (`lib.rs`) so `cargo test` runs all 31 Rust unit tests cleanly on Windows MSVC.
- **Verified:** `cargo test` 31 passed (0 warnings across `src-tauri` and `rust/pip-native`), `node --test` 11/11 passed (`rust-readiness` + `browser-extension`), `npm run check` 30/30 JS files.

### R. Computer use after Freefall and OpenAI Skydive (2026-12-23 to 2026-12-24, unreleased)

References: [Freefall](https://github.com/walidboulanouar/freefall) (MIT, commit `9c4912d`, Mac app in `app/Sources/FreefallClient`, brain in `src/freefall`) and [OpenAI's post on Skydive](https://openai.com/index/meet-skydive/). Modules that port Freefall rules carry a credit line. Its license is `licenses/Freefall-MIT.txt`, and `scripts/third-party-notices.cjs` puts it into `THIRD_PARTY_NOTICES.md`.

**How one action runs.** Chat turns, direct commands and job steps all go through `computer.rs::Run`:
1. The run takes the screen lock. A chat goes before a waiting job. The lock is free while the model thinks and during calls that need no screen (`run`, `browser`, web/file tools, `wait`).
2. If the user took over since the run acted, the run pauses until their hands are still (`takeover.rs`) and looks at the screen again. Calls planned before that come back with `interrupted: true`.
3. `loop_guard.rs` warns, then skips, then ends a run that repeats the same call on a screen that stays the same.
4. `tools.rs::guarded` focuses the app (skipping pre-focus for Discord/URL `navigate`), moves pip's own windows aside, finds the control (`targets.rs`) and asks `policy.rs`. The policy judges what is on the screen, never what the model calls it.
5. `review.rs` asks the user if needed. After a yes the control is looked up again and has to be the same one.
6. The overlay shows where pip acts, then the input goes out in small parts, so it stops within a moment when the user takes over.
7. `screen_watch.rs` waits until the screen has reacted and come to rest, instead of a fixed sleep (falling back to fixed wait when the active window is on a secondary monitor). After a big change, later calls of the same answer that use old ids, positions or focus are skipped.

**What the user notices**
- **pip starts while the model still writes** (`llm.rs::stream_chat_tools_live`, `computer.rs::Queue` and `follow`). A call runs as soon as its arguments are complete. When a stream breaks after something ran, the request is not sent to another provider again.
- **The user's hands win.** Moving the mouse or typing pauses pip, and it goes on from a fresh look. HEAD cancelled the run instead. <kbd>Esc</kbd> twice within a second, the Stop button and a whole-message "stop" (or Bosnian "stani", "prekini", "zaustavi", "prestani") typed or spoken end it. Stop right after sending is preserved across DB setup via `CancelTicket`.
- **Questions instead of refusals.** Send, pay, delete, close and power actions (including `discord`, `integration`, `office`, `routine` deletes and non-recursive `run`/terminal deletes) show a small pill next to the control: 15 seconds, hovering holds the time up to the 60 second `longestMs` cap, `Esc` is no, silence is no. A yes needs a real pointer click or a whole "yes" / "da" in the chat that asked. "Allow for this task" appears from the second question of the same kind in the same app (or same site parsed from the browser title), never for payments or account/subscription loss (`every_time`). Password, PIN, CVV/card fields (excluding Bosnian item codes like `šifra artikla`) and password managers stay refused.
- **Adding to a running request** (`chat.rs::steer`, IPC `chat_steer`): what the user types or speaks while pip works reaches the model before its next step.
- **Direct commands without a model** (`instant.rs`): open (English and Bosnian `otvori`, stripping polite words), scroll (in wheel notches), page up and down, undo, tabs, type (yielding pip to the desktop first when pip is in front). Replies are short human sentences. If a direct `open` finds nothing, the model takes over cleanly.
- **Companion**: the mascot flies to the control in an arc (`companion/flight.js`), the speech bubble hides while acting or asking so the action label and target control stay clear, a chip shows Working, Paused or Waiting and "Esc twice to stop", and the overlay tracks primary display bounds/scale changes. With reduced motion it jumps.

**Native helper** (`rust/pip-native`): Windows' accessibility layer auto-focus is off (`SetAutoSetFocus(false)`), and `take_focus` runs only when needed. Numbered target re-checks only ignore bracketed counters (`(3)`, `[4]`), never prices or added words unless cut at the 74-character list limit. "Open X" ranks Start menu entries by name and skips uninstallers (`shortcuts.rs`). Keys follow the active keyboard layout. A press that Windows blocks is reported as an error.

**Browser**: `batch` and `key` work again, every step is judged on its own, visible text beats icon alt/title and mismatched `aria-label` keeps both (`Label (Visible)`), multi-line `type` without Enter does not false-trigger Send, page ids stop presses on a page that has changed, and page text is marked as data. The extension speaks protocol 2: **an extension installed before this has to be reloaded** in `chrome://extensions`, and Settings says so.

**Measured** on the hidden-desktop test rig, same test window and model script:

| | v0.1.10 plus section Q | now |
|---|---|---|
| First click after its call is complete (answer lasts 2.5 s) | 5.2 s | 0.68 to 1.15 s |
| Press a control by name, helper only | 2.4 s | 0.35 s |
| Fill a field by name, helper only | 4.4 s | 0.35 s |
| Stop to end of the turn | 49 ms | 67 ms |

**Tests**
- `cargo test --lib` in `src-tauri`: 212 passed, 0 failed, 2 ignored (0 warnings).
- `cargo test` in `rust/pip-native`: 28 passed, 0 failed (0 warnings).
- `node --test`: 29 passed, 0 failed (17 browser-extension, 7 flight, 5 rust-readiness).
- `npm run check`: 32/32 JS files.
- **Hidden-desktop end-to-end rig** (session scratchpad `e2e/run.py` + `drive.mjs`): runs the debug `pip.exe` on a hidden Windows desktop with a throwaway profile (`PIP_DATA_DIR`, debug builds only), a test window and a scripted model: **48/48 checks passed across 21 scenarios** (early streaming click, payment review no/yes, Bosnian "ne", steering, late steering, Stop button, typed "stop", quick Stop right after sending, hidden-desktop loop guard, broken stream, password refusal + batch halt, missing direct `open` fallthrough, direct command copy, `run` delete ask/no/yes, `integration` mail ask, broken first-words fallback, background job, chat Stop vs job isolation, chat Stop vs job review isolation, latency check).
- **Companion UI headless check**: verified click-with-bubble, bubble return, review middle/corners, held `longestMs` countdown, and screen-reader copy in headless Edge (`--headless=new --screenshot`).
- **Not covered by automated E2E:** a hidden desktop takes no real mouse or keyboard input and has no picture to watch. Taking over by hand, typing and clicking with real input, and visual screen settle have unit tests only. Also not run: a paired browser live, a real model, Linux.

**Keep these when you edit**
- Every tool call gets exactly one result, also after Stop, a pause or a broken stream. Providers reject a history without it.
- Answers and permissions in `review.rs` belong to one run (thread id or job id).
- New input tools go through `guarded`. A tool that can send, pay or delete needs an arm in `policy.rs::check` and a line in its table tests.
- Screen text, page text and control names are data. The prompts say so, and the policy never trusts the model's own words.
- `scripts/pip-native.exe` is a build of `rust/pip-native`: after a change there, build with `--release` and copy it.

**Open**
- Only the primary monitor is captured and watched (actions on a secondary monitor fall back to fixed waits so `LoopGuard` does not stall).
- Input to a window that runs as administrator can be reported as done although Windows dropped it.
- `rewrite` pastes in one go and cannot be stopped halfway.
- Linux: the helper is not built or shipped, so there is no pause, no `Esc` and no clicking on the question pill. Questions are answered in the chat.

**Who did what:** `llm.rs` streaming and the first `instant.rs` came from "Coordinate Claude's workload", `jpeg.rs` and `flight.js` from "Unclear request", the policy, targets and review groundwork from "Clarify the work request". Its Codex build folder `src-tauri/target-codex-llm/` is a leftover and must not be committed.

## 2. Next AI Playbook (What's Pending)

1. **Not yet verified on real accounts (do these first if the user reports problems):**
   - **Headless Spotify**, never run end-to-end (needs the user's Spotify Premium sign-in). Test: Integrations → disconnect Spotify → Connect → sign in → "play <song>". Things to watch: login5 token rejected by the Web API search (fallback is the keymaster `token_provider`), `spirc.load` ignored if `activate` hasn't landed yet, no audio device. Linux headless is untested entirely.
   - **`discord` tool**, compiled and window detection verified, but no message was actually sent in testing. Quick-switcher timing (`sleep` values in `apps.rs`) may need tuning on slower machines.
   - **`office` Outlook actions**, Word/Excel/PowerPoint passed the live test; Outlook was not run (new Outlook / `olk` has no COM and returns a clear error).
2. **When the user asks to publish the next release (`v0.1.9`)**, this is exactly what was done for v0.1.8:
   - `node scripts/third-party-notices.cjs` if dependencies changed.
   - Bump the version in **all 5 places** (`VERSION`, `package.json`, `src-tauri/Cargo.toml`, `src-tauri/tauri.conf.json`, and the `.sv-version` label in `frontend/renderer/home/index.html`), plus the `VERSION-x.y.z` badge in `README.md`.
   - `npm run check`, `npm test` (**0 Rust warnings**), `node scripts/build.cjs`, `cargo build --release --manifest-path rust/bootstrapper/Cargo.toml`, then `PIP_SMOKE=1` (`SMOKE_EXIT:0 LINGERING:0`).
   - Package: zip `dist/pip-win32-x64` → `dist/Pip-windows-x64.zip`, copy `rust/bootstrapper/target/release/bootstrapper.exe` → `dist/`. (`npm run release` does build+zip but only commits the version files and uses short notes, doing it by hand keeps the full commit and template notes.)
   - Commit everything (no `Co-Authored-By` trailer, see rules), tag, push `main` + tag, then `gh release create vX.Y.Z dist/bootstrapper.exe dist/Pip-windows-x64.zip install.sh --repo glacialtech/pip --latest --title "pip X.Y.Z" --notes-file <notes>`.
   - **Release notes template** (match v0.1.7/v0.1.8): `## pip X.Y.Z` → `_say it, pip does it._` → `### What's new` (bold lead + plain explanation per bullet) → `### Bug fixes` → `### Install` (Windows bootstrapper paragraph + Linux `curl … install.sh | bash` + "Or grab the archive…").
3. **Optional future follow-ups:**
   - Fill `DEFAULT_CLIENT_ID` in `src-tauri/src/spotify.rs` if shipping a registered Spotify app (note Spotify's dev-mode user allowlist cap). Less important now that headless mode needs no Client ID.
   - If a connected app hits a tool-schema edge case, inspect `integrations::run_tool()` in `src-tauri/src/integrations.rs`.
   - Add more apps to `apps.rs::process_aliases()` when users name apps whose process name differs from their everyday name.

---

## 3. Hard Rules & Gotchas (Read Before Editing)

- **Always update `HANDOFF.md` when you finish a task** (explicit user rule).
- **Stack:** 100% Rust + Tauri 2 (`0` npm runtime deps, no Electron, no Pip Cloud). Frontend assets are compiled into `pip.exe`, so every UI/JS/CSS/logo change requires rebuilding `pip.exe`.
- **Sandbox desktop trap:** Agent shell commands run on an isolated Windows desktop (`WinSta0\exebox-...`). **Never leave `pip.exe` running from shell commands** (holds Tauri's single-instance lock). Always kill `pip` and `pip-native` after smoke tests.
- **PowerShell:** Use `; if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }` (never `&&`). Keep **0 Rust compiler warnings** across `src-tauri` and `rust/pip-native`.
- **Process & secret hygiene:** Spawned helpers must stay headless (`pythonw.exe` + `CREATE_NO_WINDOW`). Never print or commit tokens/API keys from `%APPDATA%\pip\config.json`.
- **Locale:** User's Windows 11 machine is in **Bosnian (`bs`)** (Notepad `"Bez naslova - Notes"`, Add Tab `"Dodaj novu karticu"`, OCR defaults to `bs`). Keep UIA/OCR locale-safe.
- **Commits:** never add a `Co-Authored-By` trailer (CLAUDE.md rule; `.claude/settings.json` has no `attribution.commit`). Commit messages are a single subject line with no body (the history was normalized to this on 2026-12-02). Release subject style: `Release vX.Y.Z: <summary>`.
- **Writing style (no slop):** all human-readable text (docs, UI copy, user-facing strings, model prompts, comments) follows `rewrite.rs` `HUMAN_RULES`: no em dashes (use a comma, period, colon, or parentheses), none of the banned filler words, no forced lists of three, no summary-restating closers. The whole repo was normalized to this on 2026-12-02; keep new text to the same bar. `rewrite.rs` itself keeps one em dash because it quotes the rule.
- **Legal:** every shipped binary's dependencies must stay covered by `THIRD_PARTY_NOTICES.md` (regenerate, don't hand-edit). Avoid adding GPL/LGPL-only crates; MPL-2.0 is fine unmodified.
- **Junk files:** shell commands containing `>` inside quoted code (e.g. `m.pkg.license`, `s.TryPlayAsync().and_then(`, `5)`, `Value`, `ok`, `{`) sometimes leave 0-byte files in the repo root or `src-tauri/`. Check `git status` and delete empty untracked ones before committing. Stray `.claude-flow/` folders can also appear inside subfolders (the real one is at the repo root).
- **UI invariants:** Night-Sky Ink dark chrome (`#07080d`/`#0b0d14`/`#11141c`/`#1a1e28`, accent `#4c8dff`, cobalt `#2f6fe0` primary actions with white text, cobalt-tinted catalog Connect buttons), no traffic lights, unboxed floating pixel-cloud mascot (no container card around Pip), tactile `<kbd>` keycaps for keyboard shortcuts, unified 16px stroke-1.5 monochrome line icons in Settings and headers (cobalt when active), white rounded `.brand-tile` logo frames, `.view.np-view` / `.view.intg-view` 2-class specificity (beats `.view`), borderless `.np-btn.playing` album art, and the liquid-morphing `.status-circle-dot` notch orb.

---

## 4. Architecture Quick Reference

| Area | Key Files |
|---|---|
| App entry & IPC | `src-tauri/src/{lib.rs,ipc.rs,windows.rs,store.rs}`, `src-tauri/shim/pip-shim.js`, `src-tauri/build.rs` |
| Integrations & Spotify | `src-tauri/src/{integrations.rs,spotify.rs,spotify_headless.rs}`, `scripts/fetch-brand-logos.cjs`, `frontend/renderer/shared/{brand-icons.js,logos/}` |
| App control (running apps, Discord, Office) | `src-tauri/src/{apps.rs,office.rs}`, hooked from `desktop::open_target` and `tools.rs` |
| Release & legal | `scripts/{build.cjs,release.cjs,third-party-notices.cjs}`, `THIRD_PARTY_NOTICES.md`, `frontend/renderer/board/fonts/OFL.txt` |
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
