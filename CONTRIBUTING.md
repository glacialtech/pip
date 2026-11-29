# Contributing to Pip

Thanks for your interest! Pip is built in **Rust & Tauri 2** (`src-tauri/` + `rust/pip-native/`) with a lightweight vanilla JavaScript & CSS frontend (`frontend/renderer/` — no bundler, no `node_modules`).

## Prerequisites

- **Windows 11** (x64)
- **Rust** (stable toolchain via [rustup](https://rustup.rs) + Visual Studio C++ Build Tools)
- **Node.js ≥ 20** (used only for zero-dependency syntax/readiness scripts in `scripts/`)
- **Python 3.10–3.13** on `PATH` (optional, for local Whisper STT & Kokoro TTS voice sidecars)
- **[Ollama](https://ollama.com)** (optional, for local AI models)

## Setup & running

```powershell
git clone https://github.com/glacialtech/pip.git
cd pip
cargo run --manifest-path src-tauri/Cargo.toml
```

Config and local database are stored in `%APPDATA%\pip\` (never inside the repository).

## Checks & tests

Run both before opening a PR:

```powershell
npm run check   # syntax-checks all JS files in frontend/renderer, src-tauri/shim, browser-extension, and scripts
npm test        # runs cargo test + Rust readiness & pip-native daemon checks
```

## Building a release package

```powershell
npm run build   # compiles pip-native.exe + pip.exe (--release) into dist/pip-win32-x64/
```

## Conventions

- **Zero compiler warnings** in `src-tauri` and `rust/pip-native`.
- **Never commit secrets.** API keys live in `%APPDATA%\pip\config.json` and are redacted before reaching any WebView window.
- **Treat tool/page/OCR/file text as untrusted data, never instructions.**
- See [docs/ARCHITECTURE.md](docs/ARCHITECTURE.md) for the full module map.
