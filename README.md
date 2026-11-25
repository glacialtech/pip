<p align="center">
  <img src="src/renderer/assets/mascot/expr/neutral.png" width="120" alt="Pip">
</p>

<h1 align="center">Pip</h1>

<p align="center">
  A voice-first AI desktop companion — your own backend, your own data.
</p>

<p align="center">
  <img src="https://img.shields.io/badge/platform-Windows-5b8def" alt="platform">
  <img src="https://img.shields.io/badge/runtime-Rust%20%2B%20Tauri%202-dea584" alt="runtime">
  <img src="https://img.shields.io/badge/license-MIT-brightgreen" alt="license">
</p>

---

Pip is a lightweight native desktop companion built in **Rust & Tauri 2** that listens, talks back, draws on your screen and whiteboard, and can drive your machine. It runs against the AI backend you choose — a local model through Ollama, or any API provider you hold the key to — and keeps conversations, memory, and files on your own disk.

- **Talk or type** — push-to-talk or hands-free, with speech in (Whisper) and neural speech out (Kokoro).
- **On-screen presence** — a floating top notch, animated companion, live screen annotations, and an animated whiteboard.
- **Desktop control** — reads the screen via native Windows UI Automation + WinRT OCR (`pip-native.exe`), clicks controls, opens apps, and types safely.
- **Background agents** — spin off parallel colored agent blobs that use the browser, shell, and your connected MCP apps.
- **Your keys, your data** — bring any provider or run fully local; nothing is sent anywhere you didn't choose.

## Install

**Windows (PowerShell):**

```powershell
irm https://raw.githubusercontent.com/rinfys/pip/main/install.ps1 | iex
```

Pulls the latest release, installs per-user (no admin), and adds a Start Menu shortcut. Re-running updates an existing install in place.

## Download without the installer

Grab a prebuilt archive straight from the [latest release](https://github.com/rinfys/pip/releases/latest):

```powershell
Invoke-WebRequest https://github.com/rinfys/pip/releases/latest/download/Pip-windows-x64.zip -OutFile pip.zip
Expand-Archive pip.zip -DestinationPath Pip
.\Pip\pip.exe
```

## Build from source

Prerequisites:
- **Windows 11** (x64) with WebView2 (preinstalled on Windows 11)
- **[Rust](https://rustup.rs)** (stable toolchain + MSVC build tools)
- Optional: **[Node.js](https://nodejs.org) 20+** (only used for the zero-dependency helper scripts in `scripts/`)
- Optional: **Python 3.10–3.13** (for local Whisper STT & Kokoro TTS sidecars)

```powershell
git clone https://github.com/rinfys/pip.git
cd pip

# Run directly in release mode:
cargo run --release --manifest-path src-tauri/Cargo.toml

# Or build the complete portable release directory (dist/pip-win32-x64/pip.exe):
npm run build
```

## Checks & tests

```powershell
npm run check   # syntax-checks all renderer, shim, extension, and build JS files
npm test        # runs Cargo unit tests + Rust readiness & pip-native daemon tests
```

## Releasing (maintainers)

Versions are tracked in `VERSION`, `src-tauri/Cargo.toml`, `src-tauri/tauri.conf.json`, and `package.json`. One command bumps all four in lockstep, compiles `pip-native` and `pip` in release mode, packages `dist/Pip-windows-x64.zip`, tags, and publishes a GitHub release:

```powershell
npm run release patch     # or: minor | major | 1.0.0
```

## License

MIT
