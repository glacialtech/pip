<p align="center">
  <img src="assets/mascot/expr/neutral.png" width="120" alt="Pip">
</p>

<h1 align="center">Pip</h1>

<p align="center">
  A voice-first AI desktop companion — your own backend, your own data.
</p>

<p align="center">
  <img src="https://img.shields.io/badge/platform-Windows%20%7C%20Linux-5b8def" alt="platform">
  <img src="https://img.shields.io/badge/license-MIT-brightgreen" alt="license">
  <img src="https://img.shields.io/badge/electron-32-47848f" alt="electron">
</p>

---

Pip is a desktop companion that listens, talks back, and can drive your
machine. It runs against the AI backend you choose — a local model through
Ollama, or any API provider you hold the key to — and keeps conversations,
memory, and files on your own disk.

- **Talk or type** — push-to-talk or hands-free, with speech in and neural speech out.
- **On-screen presence** — a floating notch and an animated companion that reacts.
- **Desktop control** — it can read the screen, click by what it sees, open apps, and type for you.
- **Background agents** — spin off tasks that use the browser, shell, and your connected apps.
- **Your keys, your data** — bring any provider or run fully local; nothing is sent anywhere you didn't choose.

Windows has the full feature set. Linux runs the companion today, with desktop
control through X11 tooling (see [Linux notes](#linux-notes)).

## Install

**Linux** — one line in a terminal:

```bash
curl -fsSL https://raw.githubusercontent.com/rinfys/pip/main/install.sh | bash
```

**Windows** — one line in PowerShell:

```powershell
irm https://raw.githubusercontent.com/rinfys/pip/main/install.ps1 | iex
```

Both pull the latest release, install per-user (no admin), and add a launcher.
Re-running either command updates an existing install in place.

## Download without the installer

Grab a prebuilt archive straight from the [latest release](https://github.com/rinfys/pip/releases/latest).

**Linux:**

```bash
curl -fL https://github.com/rinfys/pip/releases/latest/download/Pip-linux-x64.tar.gz -o pip.tar.gz
tar -xzf pip.tar.gz
./Pip-linux-x64/pip
```

**Windows (PowerShell):**

```powershell
Invoke-WebRequest https://github.com/rinfys/pip/releases/latest/download/Pip-windows-x64.zip -OutFile pip.zip
Expand-Archive pip.zip -DestinationPath Pip
.\Pip\Pip.exe
```

## Updating

On launch Pip checks the latest release. If you're behind, it tells you and,
with your OK, runs the installer to pull the new build. You can also update any
time by re-running the install command above.

## Build from source

You need [Node.js](https://nodejs.org) 20+ and npm. [Rust](https://rustup.rs) is
optional — it builds the native helper that powers desktop control.

```bash
git clone https://github.com/rinfys/pip.git
cd pip
npm install
```

### Windows

```powershell
cargo build --release --manifest-path rust/pip-native/Cargo.toml
Copy-Item rust/pip-native/target/release/pip-native.exe scripts/pip-native.exe
npm run build
```

The app lands in `dist/Pip-win32-x64/Pip.exe`. Skip the two `cargo`
lines for a build without desktop control.

### Linux

```bash
cargo build --release --manifest-path rust/pip-native/Cargo.toml
cp rust/pip-native/target/release/pip-native scripts/pip-native
npm run build linux
```

The app lands in `dist/Pip-linux-x64/pip`. Skip the two `cargo` lines
to build the companion without desktop control.

## Linux notes

Desktop control on Linux targets X11 and shells out to standard tools. Install
whichever features you want:

| Feature | Needs |
| --- | --- |
| Click, type, scroll, focus, open apps | `xdotool`, `wmctrl` |
| Read the screen / click by text (OCR) | `tesseract`, and `maim` or `scrot` |

```bash
sudo apt install xdotool wmctrl tesseract-ocr maim   # Debian/Ubuntu
```

Hold-to-talk hotkeys and UI-element automation aren't wired on Linux yet; screen
reading and click-by-text cover most of the same ground. Wayland sessions
restrict input and capture — run under X11 (or XWayland) for full control.

## Releasing (maintainers)

Versions are tracked by `package.json` and tagged `vX.Y.Z`. One command bumps the
version, builds both platforms, archives them, tags, and publishes a GitHub
release:

```bash
npm run release patch     # or: minor | major | 1.4.0
```

Every installer reads `releases/latest`, so a single release updates all of them
at once — nothing to edit per-platform. Publishing needs the [GitHub CLI](https://cli.github.com)
(`gh`) authenticated against the repo; without it the script still builds the
archives in `dist/` and prints the upload command.

## License

MIT
