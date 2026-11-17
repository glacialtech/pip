# Pip Setup (bootstrapper)

A small, native **Windows app** (`Pip-Setup.exe`) that sets up Pip **fully** on
this PC — installs dependencies, builds the app, and creates shortcuts — with **Repair**
and **Uninstall** built in. The UI is a frameless window that matches Pip's notch
design: the Pip **mascot** (its expression changes with what's happening — curious
while checking, attentive while working, proud when done, sad on failure), dark
**notch-style pill buttons** with accent icons, transparent rounded glass and a soft shadow.

It's a real compiled app — **no PowerShell, no installer framework, no admin, no telemetry**.
It uses only what ships with Windows (.NET Framework / WPF), so there's nothing to install
first except Node.

## Run it

Double-click **`Pip-Setup.exe`**. A Pip window opens and checks your PC. Pick one:

| Button | What it does |
|--------|--------------|
| **Set up Pip** | `npm install` -> `npm run build` -> Desktop + Start-menu shortcuts. Becomes **Reinstall** once built. |
| **Repair** | Stops Pip, reinstalls dependencies, rebuilds, and recreates shortcuts. Fixes a half-finished or broken setup. |
| **Uninstall** | Stops Pip, removes shortcuts, the startup entry and the built app. Choose **Keep settings** or **Remove everything**. |

When setup finishes you'll get a **Launch** button.

## Requirements

- **Node.js** (LTS) — required to build. Get it from <https://nodejs.org/en/download>. The Node chip shows red and setup is disabled until it's installed.
- **Python 3.10–3.13** — *optional*, for the local voice helpers (Whisper + Kokoro). Pip runs without it; the voice runtime is created by Pip itself on first launch.
- **Ollama** — *optional*, for a fully-local brain. Install from <https://ollama.com> and `ollama pull qwen2.5vl:7b`, or add a cloud API key in **Settings → Model**.

The chips (Node / Python / Ollama / Built) show what's detected — green = ready, amber = optional and missing, red = required and missing.

## What it changes

Everything stays at the **user** level (no `Program Files`, no services):

- `dist\Pip-win32-x64\` — the built app (created by the build).
- `Desktop\Pip.lnk` and Start-menu `Pip.lnk` — shortcuts.
- `%APPDATA%\pip\` — your settings, API keys and conversations (created by the app on first run).
- A `HKCU\…\Run` entry — launch-at-login, which the app adds itself (Uninstall removes it).

Your **source folder** and `node_modules` are left alone by Uninstall — delete them by hand to reclaim disk.

## Troubleshooting

- **SmartScreen / "Windows protected your PC"** — the exe is unsigned; choose *More info → Run anyway*.
- **Build fails** — the log pane shows the real error (npm output). Node must be installed and on PATH.

## Building from source

The exe is already built. To rebuild after changing `PipSetup.cs` or `setup.xaml`:

```bash
powershell -ExecutionPolicy Bypass -File "installer\build.ps1"
```

It compiles with the C# compiler that ships with .NET Framework (`csc.exe`) — no .NET SDK or
other tooling needed — and embeds `setup.xaml` and the mascot PNGs into the single exe.

## Files

- `Pip-Setup.exe` — the app (double-click to run). Self-contained; XAML + mascot are embedded.
- `PipSetup.cs` — C# source (WPF UI wiring + the install/repair/uninstall logic).
- `setup.xaml` — the UI markup (embedded into the exe at build time).
- `mascot/*.png` — mascot expressions (neutral / curious / attentive / proud / happy / sad), rasterized from `assets/mascot/expr/*.svg`; embedded into the exe.
- `build.ps1` — rebuilds the exe with `csc.exe`.
