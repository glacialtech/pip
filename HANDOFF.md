# Pip, AI Session Handoff

> **Last updated:** 2026-12-27 (v0.1.11 published)  
> **Repo:** `glacialtech/pip` (public, so keep personal details out of this file) · **Branch:** `main` · **Latest release:** **`v0.1.11`** (`8c51829`, published 2026-12-27, https://github.com/glacialtech/pip/releases/tag/v0.1.11)  
> **Working tree:** clean after v0.1.11 (sections N to X). Notes in `dist/relnotes-0.1.11.md`, Discord text in `dist/discord-0.1.11.md`.  
> **v0.1.10 verification:** `npm run check` 29/29 · `npm test` 27 Rust + 5 readiness · **0 Rust warnings** (incl. bootstrapper) · `SMOKE_EXIT:0 LINGERING:0` · assets `bootstrapper.exe` (6.7 MB), `Pip-windows-x64.zip` (7.9 MB), `install.sh`; `Pip-linux-x64.tar.gz` is attached by the Linux CI workflow on the tag push.  
> **Prior releases:** `v0.1.10` (`3f560c1`), `v0.1.9` (`5f2d88e`), `v0.1.8` (`8770ec0`).  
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
- **Companion**: the mascot flies to the control in an arc (`companion/flight.js`), the speech bubble hides while acting or asking so the action label and target control stay clear, a glow round the screen shows that pip is working (see section S), and the overlay tracks primary display bounds/scale changes. With reduced motion it jumps.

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

### S. General computer use, pip's own pointer (2026-12-24 to 2026-12-25, unreleased)

An earlier attempt hardcoded one kind of game (`geo.rs`, `geo_map.rs`, `src-tauri/data/`, a `geo_map` tool, a name check that decided about screenshots, step limit and model). All of it is gone. **Do not bring back lists of games, sites or keywords.** Rules that depend on what pip is doing live in `screen_task.rs`:

- **Follow-ups.** `screen_task::used` marks a thread whenever pip used the screen. The next message goes on with that task whatever its words are: fresh screenshot, the older request and the notes in the prompt, `Kit::whole()` (all tools), the same `MAX_ROUNDS` (80, one limit for every request) and `select_provider(.., on_screen = true)`. It ends after 30 minutes or three messages without screen work. Kept in memory only.
- **The window in front comes first.** "open X" runs without a model only when X is a known app, site, Start menu entry or address (`desktop::is_known_target`). A lone "open settings" checks the front window for a control of that name first. In a chat, the first `open` of something the user did not name (`screen_task::clearly_asked`) comes back once with `LOOK_IN_FRONT`; the same call again runs. "maps", "docs" and "drive" are no site shortcuts any more.
- **Which model looks** (`providers.rs`): `sees` tells from the id whether a model takes pictures, `vision_model_for` keeps the chosen model if it does, `order_for_pictures` keeps the provider in use if it sees and otherwise goes by `eye_strength` (family, size, generation). In automatic mode the strongest one looks. New model families may need a line in `sees`.
- **The loop** (`HOW_TO_WORK`, in chat and jobs): look, one step, look, compare, correct. The two newest screenshots stay in the history so the model can compare them. The `note` tool keeps up to 12 short facts per thread or job; they come back with every look.
- **Stopping needs proof.** After screen work, an answer without tool calls gets one hidden check with a fresh screenshot (`computer::check_note`). The model answers `DONE`, `ASK` or goes on; anything else is pushed back up to twice. This replaced the English phrase lists. It costs one more model call per task.
- **Tools for every request.** Any provider except Ollama on this PC always gets the tools, because word lists missed tasks. Ollama still uses `needs_tools`, since the long tool list is slow there.
- **Jobs**: 14 rounds per step as before, 80 once the step uses the screen.
- **pip's own pointer** (`pointer.rs`, `rust/pip-native`): clicks, drags, hovers and the wheel are posted to the window, the user's mouse does not move. Modifier-clicks are not possible that way, and some WinForms controls ignore a posted drag. The overlay shows `companion/pip-pointer.svg` and the glow; the chip text is for screen readers only.

**Tested** (debug build, hidden desktop, nothing on the user's screen):
- `cargo test --lib`: 223 passed, 0 failed, 3 ignored. `rust/pip-native`: see section R command. `node --test`: 29 passed. 0 warnings.
- Scripted model: all scenarios of `drive.mjs` pass except `job_vs_chat_stop`, plus follow-up, held-back Google Maps, proof before stopping and the pointer. `job_vs_chat_stop` fails with a build from 24 Dec too: stopping a chat reply counts as a takeover for a running job, which then looks again before it goes on. The scripted model does not go on.
- Real models: with DeepSeek chosen (cannot see), Claude Sonnet did the looking. WorldGuessr tutorial round: 6 miles off, 4,976 points. OpenGuessr random round, then "open the map and find the place, then guess" as a second message: stayed in the game, 3,040 m off. jspaint: a house with a red roof, a door and a sun, by position only.

**Not tested:** geoguessr.com itself (needs the user's account; its rules forbid outside help), the visible desktop with the user's hands on the mouse, a paired browser, Linux. In the live runs `open` was switched off (`PIP_TEST_NO_OPEN`, debug builds only) so nothing could open in the user's browser.

**Default model ids:** updated in section X.

### T. Hover that holds, speed, new cursor, quiet runs (2026-12-25, unreleased)

- **Why things closed.** After a posted `WM_MOUSEMOVE` Chromium asks Windows where the mouse is, finds the user's mouse elsewhere and sends "leave" within 100 ms. Posted messages cannot hold a hover.
- **How it holds now** (`rust/pip-native/src/hold.rs`). In Chromium windows a synthetic pen hovers, refreshed every 60 ms, and the user's mouse stays put. In other windows the real mouse rests on the spot and goes back afterwards. Presses, drags and scrolls in Chromium borrow the real mouse for about 30 to 300 ms, because the browser asks for it right after the pen lifts. The order matters: lift, hover again, only then put the mouse back. A first posted click or drag also leaves the pen on the spot.
- **pip's own press is not a hand.** Windows reports a pen press as a mouse button and may move the mouse to it. `OWN_PRESS` covers that. Before this, every click ended the hover.
- **Lost hover.** `pointer::slipped` and `hover_again` go back over the last 3 spots before the next screenshot. A click, drag or scroll by position is refused when the hover was lost. A click, or the first drag of a series, is also refused when the area there changed size since the screenshot (`Computer::is_outdated`), at most twice in a row.
- **Speed.** `timing.rs` logs `[timing]` lines per answer and per task. Changes: `opt-level = 1` for debug builds (screenshots 0.9 s to 0.1 s), shorter settle times in `screen_watch.rs`, shorter pointer flight, prompt caching for Claude and xAI, lower thinking effort for routine steps with the same model (`Thinking::Brief`, only while `goes_well()`), several safe steps per answer, and close-ups (`closeup:true`) for exact aim.
- **Quiet.** Screen work shows no comments, only the final answer or a question (`Reply.muted`, `Reply.held` in `chat.rs`).
- **Cursor and glow.** `pip-pointer.svg` is traced from the user's picture, tip at 6,6 of 90, no rotation. The mascot and its label are hidden while pip controls the computer. `flyMascot` stays for approval questions outside a run. `keep_overlay_on_top` raises the overlay at every step, because a clicked always-on-top window came in front of it. State and last action are sent again while the overlay page loads.

**Tested:** `cargo test --lib` 230 passed, 3 ignored; `rust/pip-native` 33 passed; `node --test` 29 passed; 0 warnings. Scripted scenarios pass except `job_vs_chat_stop`, which failed before too. On the real screen, with the mouse resting in the same browser window, a strict page (closes 250 ms after the pointer leaves) stayed open through zoom, pin and guess with grok-4.5, and a nested hover menu was opened and clicked. A simulated mouse movement closed it; pip restored the hover and looked again.

**Times** (WorldGuessr, grok-4.5, real screen): before 144 s; after, with close-ups, 70 s and 86 s, and a third run did not finish in 130 s because the model kept using the wrong zoom button and thought longer. Without close-ups one run took 82 s and three did not finish in 110 to 170 s. Treat "twice as fast" as not reached reliably. The last hover, flight and DONE changes have no finished WorldGuessr run.

**Not tested:** geoguessr.com itself, a real hand on the mouse, Claude caching and effort. Providers without credit could not be tested.

### U. The silent switch to a weak model (2026-12-25, unreleased)

The next real run failed completely: the first provider had no credit left, and in automatic mode pip went on with `gpt-4o-mini` without a word. It clicked the wrong things and then claimed success. Evidence: `ai-usage.json` and the thread in `pip.db`.

- **`visionModel` could downgrade.** The OpenAI slot had `model: gpt-4.1` and `visionModel: gpt-4o-mini`, and the vision setting always won. Now it wins only when the main model is blind or weaker (`vision_model_for`). `local` is unchanged.
- **Ranking.** GPT-4 and older rank below grok-4.5 for pictures (`eye_strength`). A provider that takes over in a screen task also gets its control model.
- **The switch is told.** `providers::switch_notice`: "Grok has no credit left. I'm using OpenAI (gpt-4.1) instead.", once per account until it works again, with a warning when the new model is a small one. Chat only: `agent_runner.rs` jobs do not say it yet.
- **DONE is always checked.** The shortcut of section T that accepted DONE without a separate check is gone. It costs one more answer per task.
- **Tested:** `cargo test --lib` 232 passed, 3 ignored; 0 warnings; `node --test` passed; scripted scenarios pass except `job_vs_chat_stop` (older). A scripted copy of the user's setup (Grok answers 403 without credit, OpenAI with the settings above) passes. The pointer scenarios need `E2E_WIN=testwin2.ps1` and `PIP_TEST_SCREEN=1`.
- **Not tested:** a real game with `gpt-4.1`. It may still aim and recognise places worse than grok-4.5. Ask the user before paid runs.

### V. Real rounds, exact places, newer OpenAI models (2026-12-26, unreleased)

Real OpenGuessr rounds with OpenAI models. `gpt-4.1` finished one 6,277 km off and got stuck in the next. Causes and fixes, none of them specific to maps:

- **Words with exact places.** Every look carries a list "Words on the screen" from `screen_words` in `rust/pip-native/src/winrt.rs`: four parts, enlarged twice, read at the same time, about 140 ms. `words_block` in `desktop.rs` leaves out what the control list has. Models read well and place badly, so they aim with these numbers.
- **Slanted text shifted all OCR places.** Windows turns the picture (`OcrResult.TextAngle`) and measures in the turned one, up to 80 px off. `turned()` puts it back, also for `click_text` and `zoom`. Measured within 1 px.
- **Circles.** `trail.rs` tells the model which text is new, which text is nearest to its click, and that the same step led to the same screen again. After 6 such rounds the run ends as stuck. `loop_guard` could not see it, because every pop-up or advert counted as a change.
- **Models that do not think first** (`providers::thinks`) are asked for one or two short lines before a call. The user does not see them.
- **GPT-5.4 and later with tools.** Chat Completions answers 400 unless `reasoning_effort` is `none`. `send_body` in `llm.rs` now sends that and remembers it. Before, such models fell back to plain text without any action. The Responses API would allow thinking; not done.
- The catalog's control model for OpenAI is `gpt-6.1-terra`. It ranks above grok-4.5 for pictures.
- **"Stopped"** shows at most four short last steps, no raw output.

| Round | Model | Time | Off by |
|---|---|---|---|
| og1 | gpt-4.1 | 96 s | 6,277 km |
| og2 | gpt-4.1, with the word list | stuck, 150 s | no guess |
| og4 | gpt-6.1-terra | 59 s | 105 km |
| og5 | gpt-6.1-terra | 99 s | 163 m |
| og6 | gpt-6.1-terra | guess at 146 s, then the test limit of 150 s | 394 km |
| og7 | gpt-6.1-terra | guess at 149 s, then the test limit | 13 m |

og6 walked along the street for long; og7 lost a minute on a slow web lookup by command. The prompt now limits both, but no real round ran after the last of these prompt changes and the shorter "Stopped" text.

**Tested:** `cargo test --lib` 237 passed, 3 ignored; helper 34; `node --test` 124; 0 warnings; scripted scenarios pass except `job_vs_chat_stop` (older). **Not tested:** geoguessr.com itself, jobs in the background with the new notes.

### W. The Skydive guide, applied (2026-12-26, unreleased)

The user gave a technical guide to Skydive and asked for the same way of working. Most of it was there already (look and act loop, stale position checks, takeover, settling, notes, close-ups, untrusted screen text, timing). Added:

- **Keys that stay down.** `key` takes `hold` (seconds, up to 10) and `times` (up to 50). The helper has `key_down` and `key_up`, repeats like a real keyboard, and lets go by itself after the time, on Stop, and when it ends.
- **Drags along a line.** `drag` takes `path` with 2 to 60 points, for drawing and sliders. `drag` and `move` also take `dx`/`dy` from the pointer. `computer::from_offset` turns these into places before anything else sees the call.
- **Typed text is read back** (`desktop::typed_well`). When the field holds something else, Enter is held back and the model is told what the field reads. Password fields are never read.
- **Looking again.** `wait` brings a new picture. A picture taken while the screen still changes says so.
- **Another monitor.** When the window in front is on a monitor outside the picture, the model is told to bring it over with `win+shift+left`. Pip still sees and controls only the captured monitor.
- **Steps carry over.** `screen_task::steps` gives the next message in the thread the last 12 steps and how each ended, without typed text.

**Tested:** `cargo test --lib` 242 passed, 3 ignored; helper 35; `node --test` 124; `npm run check` 33 files; 0 warnings. Scripted scenarios with a fake model pass, including new ones for path, offset, wait and steps, except `job_vs_chat_stop` (older). With real input in test windows, helper only: held keys, and reading a field that had cut the text. **Not tested:** a second monitor, Enter being held back in the whole app, step memory for text-only models, any real model with the new tools. **Known:** apps that ask Windows for the mouse position instead of reading window messages (a Tk canvas, for example) do not see background drags.

### X. Pip's own mouse, places on maps, release v0.1.11 (2026-12-26)

- **Never the user's mouse.** Hovers, clicks, drags and scrolls use a synthetic pen and posted messages (`rust/pip-native/src/hold.rs`, `win.rs`). `computerAccess.borrowMouse` (Settings → Computer, "Let pip borrow my mouse", off) allows the real mouse for clicks and drags in apps that ignore the pointer.
- **Two small exceptions in Chromium.** After any pen message Chromium drops posted mouse messages until a real mouse message arrives. A 2 px nudge there and back clears that, once before the first scroll. If the user's mouse is over another program at that moment, it is borrowed for about 12 to 25 ms.
- **Panels stay open after a press** because the pen keeps moving by 1 px for 8 steps.
- **`at` and `geo`** on click, move and scroll (`src-tauri/src/places.rs`). `at` finds a word on the live screen, with optional `dx`/`dy`. `geo` takes lat/lon and some known places on the screen and fits a Web Mercator map to them. Both are looked up at the moment of the step, so several steps fit in one answer.
- **Prompt** (`HOW_TO_WORK` in `screen_task.rs`): chain steps, prefer keys, give a usable answer first when time is short.
- **Default models** checked against the providers' own model lists: Claude `claude-sonnet-5-6`, DeepSeek `deepseek-flash`, Kimi `kimi-k3.1-pro`, Gemini `gemini-3.8-flash` (easy tasks `gemini-3.5-flash-lite`), Grok `grok-4.5` (from real runs, the list was not reachable). Saved settings are not changed. Plain Claude chat now allows 8192 tokens, because newer models think inside that limit.
- **`scripts/build.cjs` stops every running pip.** To build while pip is open, use a copy without that step.
- **Linux check from Windows:** `cargo check --target x86_64-unknown-linux-gnu` works with stand-ins for `pkg-config` and the C compiler. It passes. It does not link or run anything. The real build: run the Linux workflow on `main` with an empty `release_tag` before tagging, then attach its artifact to the release. The input used to default to `v0.1.9` and overwrote that release's Linux file once (restored from its original artifact); the default is now empty.

**Tested:** `cargo test --lib` 246 passed, 3 ignored; helper 35; `node --test` 124; `npm run check` 33 files; 0 warnings on Windows. Scripted scenarios pass except `job_vs_chat_stop` (older). On the real screen with a scripted model and a test map: map opened, zoomed twice, pin 22 km from the target, guess sent, 7.1 s, the user's mouse did not move. **Not tested:** `at`/`geo` with a real model, the borrow setting, scrolling while the user's mouse is over another program, a second monitor, new defaults for Gemini, Kimi and Groq in a real chat.

## 2. Next AI Playbook (What's Pending)

1. **Not yet verified on real accounts (do these first if the user reports problems):**
   - **Headless Spotify**, never run end-to-end (needs the user's Spotify Premium sign-in). Test: Integrations → disconnect Spotify → Connect → sign in → "play <song>". Things to watch: login5 token rejected by the Web API search (fallback is the keymaster `token_provider`), `spirc.load` ignored if `activate` hasn't landed yet, no audio device. Linux headless is untested entirely.
   - **`discord` tool**, compiled and window detection verified, but no message was actually sent in testing. Quick-switcher timing (`sleep` values in `apps.rs`) may need tuning on slower machines.
   - **`office` Outlook actions**, Word/Excel/PowerPoint passed the live test; Outlook was not run (new Outlook / `olk` has no COM and returns a clear error).
2. **When the user asks to publish the next release (`v0.1.9`)**, this is exactly what was done for v0.1.8:
   - `node scripts/third-party-notices.cjs` if dependencies changed.
   - Bump the version in **all 5 places** (`VERSION`, `package.json`, `src-tauri/Cargo.toml`, `src-tauri/tauri.conf.json`, and the `.sv-version` label in `frontend/renderer/home/index.html`), plus the `VERSION-x.y.z` badge in `README.md`.
   - `npm run check`, `npm test` (**0 Rust warnings**), `node scripts/build.cjs`, `cargo build --release --manifest-path rust/bootstrapper/Cargo.toml`, then `PIP_SMOKE=1` (`SMOKE_EXIT:0 LINGERING:0`).
   - Package: zip the **contents** of `dist/pip-win32-x64` (with `pip.exe` at the top, no folder around it, or the installer fails) → `dist/Pip-windows-x64.zip`, copy `rust/bootstrapper/target/release/bootstrapper.exe` → `dist/`. (`npm run release` does build+zip but only commits the version files and uses short notes, doing it by hand keeps the full commit and template notes.)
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
| Computer use | `src-tauri/src/{computer.rs,screen_task.rs,screen_watch.rs,loop_guard.rs,takeover.rs,pointer.rs,targets.rs,policy.rs,review.rs,instant.rs}` |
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
