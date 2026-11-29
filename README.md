<p align="center">
  <img src="frontend/renderer/assets/pip-banner-split.png" alt="pip — say it, pip does it" width="100%">
</p>

<p align="center">
  <a href="https://discord.gg/glacial"><img src="https://img.shields.io/badge/DISCORD-JOIN%20THE%20SERVER-5865F2?style=flat-square&labelColor=23272e&logo=discord&logoColor=white" alt="Discord"></a>
  <img src="https://img.shields.io/badge/LICENSE-MIT-3fb950?style=flat-square&labelColor=23272e" alt="License">
  <img src="https://img.shields.io/badge/WINDOWS-10%20%2F%2011%20x64-4c8dff?style=flat-square&labelColor=23272e&logo=windows&logoColor=white" alt="Windows">
  <img src="https://img.shields.io/badge/LINUX-x64%20X11-dea584?style=flat-square&labelColor=23272e&logo=linux&logoColor=white" alt="Linux">
</p>

<p align="center">
  <img src="https://img.shields.io/badge/RUNTIME-TAURI%202-ffc131?style=flat-square&labelColor=23272e&logo=tauri&logoColor=white" alt="Tauri 2">
  <img src="https://img.shields.io/badge/RUST-stable--msvc-29b6d8?style=flat-square&labelColor=23272e&logo=rust&logoColor=white" alt="Rust">
  <img src="https://img.shields.io/badge/DEPS-0%20npm-4c8dff?style=flat-square&labelColor=23272e" alt="Dependencies">
</p>

---

pip is a little desktop buddy you talk to. Ask it something and it answers out loud; tell it to *do* something and it actually goes and does it — opens apps, clicks around, types, fills forms in. It's a native app (Rust + Tauri 2, no Electron) and it runs on whatever AI you point it at: a local model through Ollama, or any provider you've got an API key for. Your chats, your memory, your files all stay on your machine. pip doesn't phone home.

**What it does**

- **It listens.** Hold a hotkey and talk, or go fully hands-free — speech in through Whisper, speech back out through Kokoro. Not in the mood to talk? Just type in the little chat island.
- **It lives on your screen.** There's a slim notch pill up top, a cloud mascot that trails your cursor, arrows and boxes it scribbles straight onto the screen, and a whiteboard it sketches on when it's explaining something.
- **It drives your PC.** pip reads what's actually on screen (UI Automation + OCR), then opens apps, clicks buttons and types — and it sticks with a task until it's done, not just the first step.
- **It runs errands in the background.** Hand it something bigger and it spins off little colored agent "blobs" that go research, write files, or poke at the browser and your MCP apps while you keep chatting.
- **It won't do anything reckless behind your back.** Every action gets sorted into safe / effectful / irreversible, and the irreversible stuff (power off, `rm -rf`, hitting Delete / Send / Buy) is refused outright — unless you flip the *"let pip run anything"* switch yourself.
- **It's yours.** Bring your own model or key, or run the whole thing offline. Nothing leaves your machine unless you send it there.

## Table of contents

- [Platform support](#platform-support)
- [Quick start (Windows)](#quick-start-windows)
- [Build from source](#build-from-source)
  - [Windows](#windows)
  - [Linux](#linux)
- [Update from source](#update-from-source)
- [Local voice (optional)](#local-voice-optional)
- [Configuration](#configuration)
- [Checks & tests](#checks--tests)
- [Project layout](#project-layout)
- [FAQ](#faq)
- [Troubleshooting](#troubleshooting)
- [Community](#community)
- [License](#license)

## Platform support

pip is built and tested primarily on **Windows 11**. A **Linux (X11)** build is supported for the core app and most computer-use, with a few Windows-only extras.

| Capability | Windows 11 | Linux (X11) |
|---|:---:|:---:|
| Chat, streaming, providers (local + API) | ✅ | ✅ |
| Notch pill, companion, whiteboard, screen drawing | ✅ | ✅ |
| Open apps / focus windows / list windows | ✅ | ✅ (`xdg-open`, `wmctrl`, `xdotool`) |
| Mouse, keyboard, typing, scrolling | ✅ | ✅ (`xdotool`) |
| Screen OCR (`screen_text`, `click_text`) | ✅ (WinRT OCR) | ✅ (`tesseract` + `maim`/`scrot`) |
| Named UI controls (`ui_list`, `ui_click`) | ✅ (UI Automation) | ❌ (not available) |
| Neural / system text-to-speech | ✅ (WinRT + Kokoro) | ⚠️ (Kokoro sidecar only) |
| Speech-to-text (Whisper) | ✅ | ✅ |

> **Linux notes:** the computer-use layer targets **X11** (Wayland sessions can't be driven by `xdotool`). UI Automation has no Linux equivalent, so pip falls back to OCR + coordinate clicks there. macOS is not supported.

## Quick start (Windows)

Grab **`bootstrapper.exe`** from the [latest release](https://github.com/glacialtech/pip/releases/latest) and run it. It installs pip per-user (no admin), drops a Start Menu shortcut, and launches it — run it again any time to update in place.

Rather use the terminal? This one-liner still works:

```powershell
irm https://raw.githubusercontent.com/glacialtech/pip/main/install.ps1 | iex
```

Or just unzip it yourself:

```powershell
Invoke-WebRequest https://github.com/glacialtech/pip/releases/latest/download/Pip-windows-x64.zip -OutFile pip.zip
Expand-Archive pip.zip -DestinationPath pip
.\pip\pip.exe
```

On first launch, open **Settings** from the tray icon (or hit `Ctrl+Shift+K` for the chat island) and point pip at a provider — see [Configuration](#configuration).

## Build from source

It all builds with the Rust toolchain. Node.js only shows up for a few tiny, dependency-free helper scripts in `scripts/` (syntax checks, packaging, releases) — there's no `npm install` to run, because there are no npm dependencies.

You'll want:

- **[Rust](https://rustup.rs)** — stable toolchain (edition 2021, `rustc` ≥ 1.77)
- **[Node.js](https://nodejs.org) 20+** — optional, only for `npm run check` / `build` / `release`
- **Python 3.10–3.13** — optional, only for the local Whisper STT & Kokoro TTS sidecars

### Windows

Install Rust with the **MSVC** toolchain (the Visual Studio C++ Build Tools) and make sure **WebView2** is present (it ships with Windows 11).

```powershell
git clone https://github.com/glacialtech/pip.git
cd pip

# Run straight from source (debug):
cargo run --manifest-path src-tauri/Cargo.toml

# ...or release mode:
cargo run --release --manifest-path src-tauri/Cargo.toml

# Build the full portable release directory -> dist/pip-win32-x64/pip.exe
npm run build
```

`npm run build` builds the native helper (`rust/pip-native` → `scripts/pip-native.exe`), compiles the Tauri app in release mode, and stages a self-contained `dist/pip-win32-x64/` with the binary, helper scripts, and docs.

> Close any running `pip.exe` before building — the staged `dist/` binary is locked while the app is open.

### Linux

Install the Tauri 2 system libraries and the X11 computer-use tools.

**Debian / Ubuntu:**

```bash
sudo apt update
sudo apt install -y \
  libwebkit2gtk-4.1-dev build-essential curl wget file \
  libxdo-dev libssl-dev libayatana-appindicator3-dev librsvg2-dev \
  xdotool wmctrl tesseract-ocr maim xclip
```

- `libwebkit2gtk-4.1-dev`, `libxdo-dev`, `libayatana-appindicator3-dev`, `librsvg2-dev` — Tauri 2 / tray / global-shortcut.
- `xdotool` (input + windows), `wmctrl` (window list), `tesseract-ocr` + `maim` (or `scrot` / ImageMagick `import`) for screen OCR, `xclip` for the clipboard.

**Fedora:** use `webkit2gtk4.1-devel gtk3-devel libappindicator-gtk3-devel librsvg2-devel` plus `xdotool wmctrl tesseract maim xclip`.
**Arch:** `webkit2gtk-4.1 gtk3 libayatana-appindicator librsvg` plus `xdotool wmctrl tesseract maim xclip`.

Then:

```bash
git clone https://github.com/glacialtech/pip.git
cd pip

# Run from source:
cargo run --release --manifest-path src-tauri/Cargo.toml

# Or stage a portable release -> dist/pip-linux-x64/pip
npm run build
```

Log in to an **X11** session (not Wayland) for mouse/keyboard/window control to work.

## Update from source

Already have pip installed and just want the latest code? Update in place by building — no installer, no download:

```bash
git pull
npm run update
```

`npm run update` builds the portable release, stops any running pip, copies the fresh build over your existing install, and refreshes the launcher (Start Menu shortcut on Windows, `~/.local/bin/pip` symlink + desktop entry on Linux). It targets the same directory the installers use:

- **Windows:** `%LOCALAPPDATA%\Programs\Pip`
- **Linux:** `$XDG_DATA_HOME/pip` (default `~/.local/share/pip`)

Your settings and data (the pip config directory) are never touched. This also works as a first install if you never ran the installer — it creates the launcher too. To install to a custom location, set `PIP_INSTALL_DIR`:

```powershell
$env:PIP_INSTALL_DIR = "D:\Apps\pip"; npm run update
```

> Quit pip before updating so its files aren't locked (the script stops running `pip` / `pip-native` for you).

## Local voice (optional)

pip can run speech fully offline via two small Python sidecars it launches on demand (nothing is downloaded unless you enable local voice):

- **Whisper STT** — `scripts/whisper-server/` (serves on `127.0.0.1:8123`, uses `faster-whisper`).
- **Kokoro TTS** — `scripts/audio/tts_server.py` (serves on `127.0.0.1:8124`, neural speech).

Set up the Whisper virtual environment once (the build bundles `requirements.txt` for each):

```bash
cd scripts/whisper-server
python -m venv .venv
# Windows:  .venv\Scripts\python -m pip install -r requirements.txt
# Linux:    .venv/bin/python   -m pip install -r requirements.txt
```

Do the same under `scripts/audio/` for Kokoro. pip discovers these `.venv`s automatically. If you'd rather use a cloud speech provider (or no voice at all), skip this entirely — it's not required to build or run.

## Configuration

Settings and data live in your per-user config directory, created on first run:

- **Windows:** `%APPDATA%\pip\` (`config.json`, `pip.db`)
- **Linux:** `~/.config/pip/` (`config.json`) and `~/.local/share/pip/`

Pick your AI backend in **Settings → Provider**:

- **Local (Ollama):** install [Ollama](https://ollama.com), pull a model (e.g. `ollama pull llama3.1`), and select it. For screen understanding, pull a vision model (e.g. `llava`); otherwise pip falls back to text-only screen context.
- **API provider:** paste an OpenAI-compatible or Anthropic API key. Keys are stored only in your local `config.json` and never committed or logged.

Other useful settings: global hotkeys (talk / ask / dictation / text), **Computer access** on/off, and **"Let pip run anything"** (disables the irreversible-action safety gate — leave off unless you know you want it).

## Checks & tests

```bash
npm run check   # syntax-checks every renderer, shim, extension, and build JS file
npm test        # cargo unit tests + Rust readiness & pip-native daemon tests
```

Keep the build at **zero Rust warnings**. After a smoke test, make sure no `pip` / `pip-native` processes are left running (the app holds Tauri's single-instance lock).

## Project layout

```
glacial/
├─ src-tauri/          Rust + Tauri 2 backend (windows, chat loop, tools, LLM, voice, policy gate)
│  ├─ src/             lib.rs, windows.rs, chat.rs, tools.rs, desktop.rs, llm.rs, policy.rs, ...
│  └─ shim/            pip-shim.js — the window.pip bridge injected into every webview
├─ rust/pip-native/    Native UIA/OCR daemon (win.rs/winrt.rs on Windows, linux.rs on X11)
├─ rust/bootstrapper/  Windows installer app (bootstrapper.exe) — downloads + installs pip
├─ frontend/renderer/       Four webviews: notch, home (island + settings), companion, board
├─ frontend/skills/         Embedded skill playbooks
├─ scripts/            check.cjs, build.cjs, release.cjs, whisper-server/, audio/ (sidecars)
├─ browser-extension/  Optional companion browser extension
└─ HANDOFF.md          Detailed engineering notes & invariants
```

## FAQ

**Is my data or are my API keys sent anywhere?**
No. Conversations, memory, and files stay on your disk; keys live only in your local `config.json`. pip talks to exactly the provider you configure, and nothing else.

**Do I need an internet connection?**
Only if you use a cloud API provider or ask pip to browse/search the web. With Ollama + the local voice sidecars, pip runs fully offline.

**Do I have to run `npm install`?**
No. pip has zero npm runtime dependencies. Node is optional and only runs the helper scripts in `scripts/`.

**Why does pip need my screen and mouse?**
That's just how it does things for you — it looks at the active window's controls (UI Automation on Windows) or reads the screen with OCR, then clicks and types like you would. Don't want any of that? Flip **Computer access** off in Settings and it's gone.

**What's the "Let pip run anything" toggle?**
By default a safety gate refuses irreversible actions (power off, destructive shell commands, clicking buttons like *Delete* / *Send* / *Buy*, writing to system paths). Enabling this toggle allows them. Leave it off unless you specifically need it.

**Does it work on macOS or Wayland?**
No macOS build. On Linux you need an **X11** session — Wayland can't be driven by the underlying `xdotool` tooling.

**Can it run background tasks while I keep chatting?**
Yes — ask for multi-step research, comparisons, or file deliverables and pip spawns colored background "blob" agents. Say *"stop"* / *"pause"* / *"resume"* to control them.

**How do I update?**
On Windows, just run `bootstrapper.exe` again — it reinstalls the latest over your existing copy. Building from source? `git pull && npm run update` does the same thing straight from your checkout (see [Update from source](#update-from-source)).

## Troubleshooting

- **Build error `os error 1224` ("user-mapped section open")** on Windows: close the running app, then `cargo clean -p pip` and build again.
- **`dist/` binary won't overwrite (EBUSY/locked):** quit `pip.exe` first; it stays resident in the tray.
- **"Local speech is unavailable":** the Whisper/Kokoro `.venv` isn't set up — see [Local voice](#local-voice-optional), or switch to a cloud speech provider.
- **Linux: clicks/typing do nothing:** you're probably on Wayland, or missing `xdotool`/`wmctrl`. Log into an X11 session and install the tools listed above.
- **Linux: `screen_text` returns an OCR error:** install `tesseract-ocr` and `maim` (or `scrot`).
- **pip won't launch / "another instance is running":** a leftover `pip` process holds the single-instance lock — end `pip` and `pip-native` and relaunch.

## Community

pip is made by **glacial softworks**. Got a bug, an idea, or just want to say hi? Come hang out in the Discord: **[discord.gg/glacial](https://discord.gg/glacial)**.

## License

[MIT](LICENSE) © glacial softworks — do what you like with it, just keep the notice.
