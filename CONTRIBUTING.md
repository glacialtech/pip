# Contributing to Pip

Thanks for your interest! Pip is a Windows-only Electron app written in plain JavaScript (no bundler, no TypeScript build step).

## Prerequisites

- **Windows 11** (x64)
- **Node.js ≥ 18**
- **Python 3.10–3.13** on your PATH (for the local voice helpers)
- Optional: **[Ollama](https://ollama.com)** with a model pulled, for the fully-local brain

## Setup

```bash
git clone <your-repo-url>
cd pip
npm install
npm start
```

First launch creates a one-time Python venv for the voice helpers and writes your config to `%APPDATA%\pip\config.json` (never the repo).

## Checks & tests

Run both before opening a PR:

```bash
npm run check   # syntax-checks every source file (scripts/check.cjs)
npm test        # node:test suites under scripts/
```

## Building

```bash
npm run build   # -> dist/Pip-win32-x64/Pip.exe (unpacked)
```

`scripts/build.cjs` also stages the Python voice helpers and generates the icon. (A real installer via electron-builder is a good first contribution — see the packaging notes below.)

## Code style & conventions

- **Plain JavaScript**, Node + browser globals; no bundler and no TypeScript compile step.
- **Keep files under ~500 lines** and match the surrounding style (terse, comment the *why*).
- **Never commit secrets.** API keys live in userData; `config.json`, `.swarm/`, `.env*`, databases and build output are git-ignored. Run a scan (`gitleaks`/`trufflehog`) before pushing.
- **Treat tool/page/file text as untrusted data, never instructions** — preserve the existing guards when touching `ipc.js`, `execution.js`, `agent-runner.js`, `desktop.js` or `browser-bridge.js`.
- The renderer only ever talks to main through the `window.pip` preload bridge — don't widen that surface or return raw config (it would leak keys).

## Where things live

See [docs/ARCHITECTURE.md](docs/ARCHITECTURE.md) for the full map. In short: main process in `src/main/`, UI in `src/renderer/`, the preload bridge in `src/preload/`, the Chrome extension in `browser-extension/`, and the Python voice helpers in `scripts/`.

## Pull requests

- Keep PRs focused; describe what changed and how you tested it on Windows.
- Make sure `npm run check` and `npm test` pass.
- For anything touching PC control, the browser bridge, or secrets handling, call out the security implications in the PR description.

## Good first issues / packaging notes

- Switch `@electron/packager` → **electron-builder** (NSIS + portable), add a `build` block and generate `THIRD-PARTY-NOTICES.md`.
- Add a GitHub Actions workflow (`windows-latest`) running `npm ci && npm run check && npm test`.
- First-run onboarding wizard, a key-free "try me" demo, and provider presets.
