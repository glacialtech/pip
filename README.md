<a id="top"></a>

<p align="center">
  <img src="frontend/renderer/assets/pip-banner-split.png" alt="pip, say it, pip does it" width="100%">
</p>

<h3 align="center"><i>say it, pip does it.</i></h3>

<p align="center">
  A voice-first desktop buddy that answers out loud and actually <b>does</b> things on your PC.<br>
  Native Rust + Tauri 2 · runs on any AI you point it at · your data never leaves your machine.
</p>

<p align="center">
  <a href="https://github.com/glacialtech/pip/releases/latest"><img src="https://img.shields.io/badge/DOWNLOAD-WINDOWS%20x64-4c8dff?style=for-the-badge&labelColor=23272e&logo=windows&logoColor=white" alt="Download for Windows"></a>
</p>

<p align="center">
  <a href="https://discord.gg/glacial"><img src="https://img.shields.io/badge/DISCORD-JOIN%20THE%20SERVER-5865F2?style=flat-square&labelColor=23272e&logo=discord&logoColor=white" alt="Discord"></a>
  <img src="https://img.shields.io/badge/LICENSE-MIT-3fb950?style=flat-square&labelColor=23272e" alt="License">
  <img src="https://img.shields.io/badge/WINDOWS-10%20%2F%2011%20x64-4c8dff?style=flat-square&labelColor=23272e&logo=windows&logoColor=white" alt="Windows">
  <img src="https://img.shields.io/badge/LINUX-x64%20X11-dea584?style=flat-square&labelColor=23272e&logo=linux&logoColor=white" alt="Linux">
</p>

<p align="center">
  <img src="https://img.shields.io/badge/RUNTIME-TAURI%202-ffc131?style=flat-square&labelColor=23272e&logo=tauri&logoColor=white" alt="Tauri 2">
  <img src="https://img.shields.io/badge/RUST-1.85%2B-29b6d8?style=flat-square&labelColor=23272e&logo=rust&logoColor=white" alt="Rust">
  <img src="https://img.shields.io/badge/DEPS-0%20npm-4c8dff?style=flat-square&labelColor=23272e" alt="Dependencies">
  <img src="https://img.shields.io/badge/VERSION-0.1.10-a371f7?style=flat-square&labelColor=23272e" alt="Version">
</p>

<p align="center">
  <a href="#highlights"><b>Highlights</b></a> ·
  <a href="#quick-start-windows"><b>Install</b></a> ·
  <a href="#try-saying"><b>Try it</b></a> ·
  <a href="#build-from-source"><b>Build</b></a> ·
  <a href="#faq"><b>FAQ</b></a> ·
  <a href="#acknowledgements"><b>Credits</b></a>
</p>

---

pip is a little desktop buddy you talk to. Ask it something and it answers out loud. Tell it to *do* something and it goes and does it: opens apps, clicks around, types, fills in forms. It's a native app (Rust + Tauri 2, no Electron) and it runs on whatever AI you point it at, a local model through Ollama or any provider you've got an API key for. Your chats, memory, and files stay on your machine. pip doesn't phone home.

> [!TIP]
> **New in 0.1.9.** pip can now turn rough words into a clean prompt, or make your writing sharper, shorter, or more human, by voice or hotkey. There's a guided first-run tour, a reworked Integrations view (a daily brief, a health check per app, and starter prompts you can tap), a seek slider in Now Playing, and a Developer panel with a live debug terminal and diagnostics. And there's a Linux build now. [See the release notes.](https://github.com/glacialtech/pip/releases/latest)

## Highlights

<table>
  <tr>
    <td width="33%" valign="top">
      <h4>It listens</h4>
      Hold a hotkey and talk, or go fully hands-free. Speech in through Whisper, speech back out through Kokoro. Not in the mood to talk? Just type in the little chat island.
    </td>
    <td width="33%" valign="top">
      <h4>It lives on your screen</h4>
      A slim notch pill up top, a cloud mascot that trails your cursor, arrows and boxes it scribbles straight onto the screen, and a whiteboard it sketches on when it's explaining something.
    </td>
    <td width="33%" valign="top">
      <h4>It drives your PC</h4>
      pip reads what's actually on screen (UI Automation + OCR), then opens apps, clicks buttons and types. It starts on the first step while it's still working out the rest, and sticks with the task until it's done. Grab the mouse and it steps back until you're finished.
    </td>
  </tr>
  <tr>
    <td width="33%" valign="top">
      <h4>It knows your apps</h4>
      Real control of <b>Word, Excel, PowerPoint and Outlook</b> (writes, formats, builds charts and slides in the document you have open), <b>Discord</b> messages as you, and <b>Spotify</b> playback in the background.
    </td>
    <td width="33%" valign="top">
      <h4>It runs errands</h4>
      Hand it something bigger and it spins off little colored agent "blobs" that go research, write files, or poke at the browser and your connected apps while you keep chatting.
    </td>
    <td width="33%" valign="top">
      <h4>It's careful, and it's yours</h4>
      pip asks before it sends, pays or deletes, right next to the button it wants to press. Commands that can wreck a PC (<code>rm -rf</code>, format) are refused unless you flip <i>"let pip run anything"</i> yourself. Bring your own model or key, or run the whole thing offline.
    </td>
  </tr>
</table>

### Works with

<p>
  <img src="frontend/renderer/shared/logos/spotify.svg" height="26" alt="Spotify" title="Spotify">&nbsp;
  <img src="frontend/renderer/shared/logos/discord.svg" height="26" alt="Discord" title="Discord">&nbsp;
  <img src="frontend/renderer/shared/logos/notion.svg" height="26" alt="Notion" title="Notion">&nbsp;
  <img src="frontend/renderer/shared/logos/github.svg" height="26" alt="GitHub" title="GitHub">&nbsp;
  <img src="frontend/renderer/shared/logos/gmail.svg" height="26" alt="Gmail" title="Gmail">&nbsp;
  <img src="frontend/renderer/shared/logos/slack.svg" height="26" alt="Slack" title="Slack">&nbsp;
  <img src="frontend/renderer/shared/logos/linear.svg" height="26" alt="Linear" title="Linear">&nbsp;
  <img src="frontend/renderer/shared/logos/obsidian.svg" height="26" alt="Obsidian" title="Obsidian">&nbsp;
  <img src="frontend/renderer/shared/logos/todoist.svg" height="26" alt="Todoist" title="Todoist">&nbsp;
  <img src="frontend/renderer/shared/logos/figma.svg" height="26" alt="Figma" title="Figma">&nbsp;
  <img src="frontend/renderer/shared/logos/jira.svg" height="26" alt="Jira" title="Jira">
  &nbsp;<b>+130 more</b> in <i>Integrations</i>, plus Microsoft Office on your desktop.
</p>

## Try saying

| You say | pip does |
|---|---|
| *"Play Blinding Lights"* | Starts the song through its own background Spotify player, no window pops up |
| *"Tell the group chat I'm running 10 minutes late"* | Types it into the Discord chat you have open and sends it once you say yes |
| *"Make me a budget sheet with rent, food and a pie chart"* | Builds it in Excel with real formulas and a chart |
| *"Turn these notes into a 5-slide deck"* | Creates the slides in PowerPoint, titles, bullets and speaker notes included |
| *"Explain how TLS works"* | Talks you through it while sketching a diagram on its whiteboard |
| *"Walk me through turning on night light"* | Points at each step on your actual screen |
| *"Research the best budget mics and save a summary"* | Sends a background blob to do it while you keep chatting |

### Default hotkeys

| Hotkey | What it does |
|---|---|
| <kbd>Ctrl</kbd> + <kbd>Shift</kbd> + <kbd>Space</kbd> | Hold to talk to pip |
| <kbd>Ctrl</kbd> + <kbd>Shift</kbd> + <kbd>A</kbd> | Ask pip about whatever you've copied |
| <kbd>Ctrl</kbd> + <kbd>Shift</kbd> + <kbd>K</kbd> | Open the chat island |
| <kbd>Ctrl</kbd> + <kbd>Alt</kbd> + <kbd>Shift</kbd> + <kbd>D</kbd> | Dictate into whatever field is focused |
| <kbd>Ctrl</kbd> + <kbd>Alt</kbd> + <kbd>Shift</kbd> + <kbd>C</kbd> | Speak, and the cleaned-up text lands on your clipboard |

All of them can be changed in **Settings**.

## How it works

```mermaid
flowchart LR
    A["You<br/>voice or text"] --> B["pip<br/>Rust + Tauri 2"]
    B --> C{"Your AI<br/>Ollama or any API"}
    C -->|tool calls| D["Safety gate<br/>safe · effectful · irreversible"]
    D --> E["Your PC<br/>UI Automation · OCR · input"]
    D --> F["Your apps<br/>Office · Discord · Spotify"]
    D --> G["Connected services<br/>MCP · 140+ integrations"]
    B --> H["Kokoro voice<br/>+ on-screen drawing"]
```

## Table of contents

- [Platform support](#platform-support)
- [Quick start (Windows)](#quick-start-windows)
- [Build from source](#build-from-source)
- [Update from source](#update-from-source)
- [Local voice (optional)](#local-voice-optional)
- [Configuration](#configuration)
- [Checks & tests](#checks--tests)
- [Project layout](#project-layout)
- [FAQ](#faq)
- [Troubleshooting](#troubleshooting)
- [Acknowledgements](#acknowledgements)
- [Legal](#legal)
- [Community](#community)
- [License](#license)

## Platform support

pip is built and tested primarily on **Windows 11**. A **Linux (X11)** build is supported for the core app and most computer-use, with a few Windows-only extras.

| Capability | Windows 11 | Linux (X11) |
|---|:---:|:---:|
| Chat, streaming, providers (local + API) | Yes | Yes |
| Notch pill, companion, whiteboard, screen drawing | Yes | Yes |
| Open apps / focus windows / list windows | Yes | Yes (`xdg-open`, `wmctrl`, `xdotool`) |
| Mouse, keyboard, typing, scrolling | Yes | Yes (`xdotool`) |
| Screen OCR (`screen_text`, `click_text`) | Yes (WinRT OCR) | Yes (`tesseract` + `maim`/`scrot`) |
| Named UI controls (`ui_list`, `ui_click`) | Yes (UI Automation) | No (not available) |
| Microsoft Office control (Word, Excel, PowerPoint, Outlook) | Yes (Office desktop) | No |
| Discord desktop messaging | Yes | Partial (generic input only) |
| Background Spotify player | Yes (Premium) | Partial (Premium, untested) |
| Neural / system text-to-speech | Yes (WinRT + Kokoro) | Partial (Kokoro sidecar only) |
| Speech-to-text (Whisper) | Yes | Yes |

> [!NOTE]
> The computer-use layer on Linux targets **X11** (Wayland sessions can't be driven by `xdotool`). UI Automation has no Linux equivalent, so pip falls back to OCR + coordinate clicks there. macOS is not supported.

## Quick start (Windows)

Grab **`bootstrapper.exe`** from the [latest release](https://github.com/glacialtech/pip/releases/latest) and run it. It installs pip per-user (no admin), drops a Start Menu shortcut, and launches it. Run it again any time to update in place.

Rather use the terminal? This one-liner still works:

```powershell
irm https://raw.githubusercontent.com/glacialtech/pip/main/install.ps1 | iex
```

<details>
<summary><b>Or unzip it yourself</b></summary>

```powershell
Invoke-WebRequest https://github.com/glacialtech/pip/releases/latest/download/Pip-windows-x64.zip -OutFile pip.zip
Expand-Archive pip.zip -DestinationPath pip
.\pip\pip.exe
```

</details>

On first launch, open **Settings** from the tray icon (or hit `Ctrl+Shift+K` for the chat island) and point pip at a provider. See [Configuration](#configuration).

## Build from source

It all builds with the Rust toolchain. Node.js only shows up for a few tiny, dependency-free helper scripts in `scripts/` (syntax checks, packaging, releases). There's no `npm install` to run, because there are no npm dependencies.

You'll want:

- **[Rust](https://rustup.rs)**: stable toolchain (edition 2021, `rustc` ≥ 1.85)
- **[Node.js](https://nodejs.org) 20+**: optional, only for `npm run check` / `build` / `release`
- **Python 3.10–3.13**: optional, only for the local Whisper STT & Kokoro TTS sidecars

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

> [!IMPORTANT]
> Close any running `pip.exe` before building. The staged `dist/` binary is locked while the app is open.

<details>
<summary><b>Want a build without the background Spotify player?</b></summary>

It's a default Cargo feature (it compiles in librespot). Leave it out with:

```powershell
cargo build --release --manifest-path src-tauri/Cargo.toml --no-default-features
```

</details>

### Linux

<details>
<summary><b>Install the Tauri 2 system libraries and the X11 computer-use tools</b></summary>

**Debian / Ubuntu:**

```bash
sudo apt update
sudo apt install -y \
  libwebkit2gtk-4.1-dev build-essential curl wget file \
  libxdo-dev libssl-dev libayatana-appindicator3-dev librsvg2-dev \
  libasound2-dev \
  xdotool wmctrl tesseract-ocr maim xclip
```

- `libwebkit2gtk-4.1-dev`, `libxdo-dev`, `libayatana-appindicator3-dev`, `librsvg2-dev`: Tauri 2 / tray / global-shortcut.
- `libasound2-dev`: audio output for the background Spotify player.
- `xdotool` (input + windows), `wmctrl` (window list), `tesseract-ocr` + `maim` (or `scrot` / ImageMagick `import`) for screen OCR, `xclip` for the clipboard.

**Fedora:** use `webkit2gtk4.1-devel gtk3-devel libappindicator-gtk3-devel librsvg2-devel alsa-lib-devel` plus `xdotool wmctrl tesseract maim xclip`.
**Arch:** `webkit2gtk-4.1 gtk3 libayatana-appindicator librsvg alsa-lib` plus `xdotool wmctrl tesseract maim xclip`.

</details>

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

Already have pip installed and just want the latest code? Update in place by building, with no installer and no download:

```bash
git pull
npm run update
```

`npm run update` builds the portable release, stops any running pip, copies the fresh build over your existing install, and refreshes the launcher (Start Menu shortcut on Windows, `~/.local/bin/pip` symlink + desktop entry on Linux). It targets the same directory the installers use:

- **Windows:** `%LOCALAPPDATA%\Programs\Pip`
- **Linux:** `$XDG_DATA_HOME/pip` (default `~/.local/share/pip`)

Your settings and data (the pip config directory) are never touched. This also works as a first install if you never ran the installer, since it creates the launcher too. To install to a custom location, set `PIP_INSTALL_DIR`:

```powershell
$env:PIP_INSTALL_DIR = "D:\Apps\pip"; npm run update
```

> Quit pip before updating so its files aren't locked (the script stops running `pip` / `pip-native` for you).

## Local voice (optional)

pip can run speech fully offline via two small Python sidecars it launches on demand (nothing is downloaded unless you enable local voice):

- **Whisper STT:** `scripts/whisper-server/` (serves on `127.0.0.1:8123`, uses `faster-whisper`).
- **Kokoro TTS:** `scripts/audio/tts_server.py` (serves on `127.0.0.1:8124`, neural speech).

Set up the Whisper virtual environment once (the build bundles `requirements.txt` for each):

```bash
cd scripts/whisper-server
python -m venv .venv
# Windows:  .venv\Scripts\python -m pip install -r requirements.txt
# Linux:    .venv/bin/python   -m pip install -r requirements.txt
```

Do the same under `scripts/audio/` for Kokoro. pip discovers these `.venv`s automatically. If you'd rather use a cloud speech provider (or no voice at all), skip this entirely. It's not required to build or run.

## Configuration

Settings and data live in your per-user config directory, created on first run:

- **Windows:** `%APPDATA%\pip\` (`config.json`, `pip.db`)
- **Linux:** `~/.config/pip/` (`config.json`) and `~/.local/share/pip/`

Pick your AI backend in **Settings → Provider**:

- **Local (Ollama):** install [Ollama](https://ollama.com), pull a model (e.g. `ollama pull llama3.1`), and select it. For screen understanding, pull a vision model (e.g. `llava`); otherwise pip falls back to text-only screen context.
- **API provider:** paste an OpenAI-compatible or Anthropic API key. Keys are stored only in your local `config.json` and never committed or logged.

Connect apps in **Integrations** (the **+** button in the notch):

- **Spotify:** click **Connect** and sign in once on Spotify's own page. pip then runs its own hidden Spotify player (it shows up as **“pip”** in Spotify Connect), so music plays without a Spotify window. Needs Spotify Premium; on a free account pip falls back to controlling the Spotify app. The sign-in is saved in `%APPDATA%\pip\librespot\`.
- **Everything else:** one click each; pip signs in through the app's own login page.

Other useful settings: global hotkeys (talk / ask / dictation / text / clipboard), **Computer access** on/off, and **"Let pip run anything"** (pip stops asking before it sends, pays or deletes, and stops refusing dangerous commands, so leave it off unless you know you want it).

## Checks & tests

```bash
npm run check   # syntax-checks every renderer, shim, extension, and build JS file
npm test        # cargo unit tests + Rust readiness & pip-native daemon tests
node scripts/third-party-notices.cjs   # regenerate THIRD_PARTY_NOTICES.md after dependency changes
```

Keep the build at **zero Rust warnings**. After a smoke test, make sure no `pip` / `pip-native` processes are left running (the app holds Tauri's single-instance lock).

## Project layout

```
glacial/
├─ src-tauri/          Rust + Tauri 2 backend (windows, chat loop, tools, LLM, voice, policy gate)
│  ├─ src/             lib.rs, chat.rs, tools.rs, desktop.rs, apps.rs, office.rs, spotify*.rs, ...
│  └─ shim/            pip-shim.js, the window.pip bridge injected into every webview
├─ rust/pip-native/    Native UIA/OCR daemon (win.rs/winrt.rs on Windows, linux.rs on X11)
├─ rust/bootstrapper/  Windows installer app (bootstrapper.exe) that downloads + installs pip
├─ frontend/renderer/  Four webviews: notch, home (island + settings), companion, board
├─ frontend/skills/    Embedded skill playbooks
├─ scripts/            check.cjs, build.cjs, release.cjs, third-party-notices.cjs, sidecars
├─ browser-extension/  Optional companion browser extension
└─ HANDOFF.md          Detailed engineering notes & invariants
```

## FAQ

<details>
<summary><b>Is my data or are my API keys sent anywhere?</b></summary>

No. Conversations, memory, and files stay on your disk; keys live only in your local `config.json`. pip talks to exactly the provider you configure, and nothing else.
</details>

<details>
<summary><b>Do I need an internet connection?</b></summary>

Only if you use a cloud API provider or ask pip to browse/search the web. With Ollama + the local voice sidecars, pip runs fully offline.
</details>

<details>
<summary><b>Do I have to run <code>npm install</code>?</b></summary>

No. pip has zero npm runtime dependencies. Node is optional and only runs the helper scripts in `scripts/`.
</details>

<details>
<summary><b>Why does pip need my screen and mouse?</b></summary>

That's how it does things for you. It looks at the active window's controls (UI Automation on Windows) or reads the screen with OCR, then clicks and types like you would. Don't want any of that? Flip **Computer access** off in Settings and it's gone.
</details>

<details>
<summary><b>How do I stop pip, or take over while it's working?</b></summary>

- **Take over:** move the mouse or type. pip pauses, then carries on from the screen as you left it once your hands are still.
- **Stop:** press <kbd>Esc</kbd> twice, press the Stop button, or type "stop".
- **Add something:** type it while pip works. pip reads it before its next step, so you don't have to start over.
- **Yes or no:** before pip sends, pays, deletes or closes something, a small question appears next to the button. Click your answer, or press <kbd>Esc</kbd> for no. You can also type "yes" or "no" in the chat that asked. No answer within 15 seconds counts as no.

On Linux pip doesn't notice your mouse or <kbd>Esc</kbd> yet. Stop it with the Stop button there, and answer its questions in the chat.
</details>

<details>
<summary><b>What's the "Let pip run anything" toggle?</b></summary>

By default pip asks you before it presses buttons like *Delete*, *Send* or *Buy*, deletes files with a command, or turns the PC off. It refuses to run commands that can destroy data, to write into system folders, and to touch password managers. With this toggle on, pip neither asks nor refuses any of that. Password fields stay off limits either way. Leave it off unless you specifically need it.
</details>

<details>
<summary><b>How does Spotify play without the Spotify app?</b></summary>

pip includes [librespot](https://github.com/librespot-org/librespot), an open-source Spotify Connect client. After you sign in once, pip registers a hidden speaker called “pip” on your account and streams to it directly. It needs Spotify Premium, and it's an unofficial client. If you'd rather not use one, pick **Use the Spotify app** under *Other ways to connect*.
</details>

<details>
<summary><b>Does it work with Microsoft Office?</b></summary>

Yes, the desktop Word, Excel, PowerPoint and Outlook. pip uses Office's own automation, so it edits the document you already have open instead of clicking around. Outlook emails are only ever opened as drafts; you press Send. The web versions and the new Outlook app have no automation, so pip can't control those.
</details>

<details>
<summary><b>Does it work on macOS or Wayland?</b></summary>

No macOS build. On Linux you need an **X11** session, since Wayland can't be driven by the underlying `xdotool` tooling.
</details>

<details>
<summary><b>Can it run background tasks while I keep chatting?</b></summary>

Yes. Ask for multi-step research, comparisons, or file deliverables and pip spawns colored background "blob" agents. Say *"stop"* / *"pause"* / *"resume"* to control them.
</details>

<details>
<summary><b>How do I update?</b></summary>

On Windows, just run `bootstrapper.exe` again and it reinstalls the latest over your existing copy. Building from source? `git pull && npm run update` does the same thing straight from your checkout (see [Update from source](#update-from-source)).
</details>

## Troubleshooting

- **Build error `os error 1224` ("user-mapped section open")** on Windows: close the running app, then `cargo clean -p pip` and build again.
- **`dist/` binary won't overwrite (EBUSY/locked):** quit `pip.exe` first; it stays resident in the tray.
- **"Local speech is unavailable":** the Whisper/Kokoro `.venv` isn't set up. See [Local voice](#local-voice-optional), or switch to a cloud speech provider.
- **Spotify says the background player needs Premium:** that's Spotify's rule for Connect devices. pip falls back to controlling the Spotify app instead.
- **Linux: clicks/typing do nothing:** you're probably on Wayland, or missing `xdotool`/`wmctrl`. Log into an X11 session and install the tools listed above.
- **Linux: `screen_text` returns an OCR error:** install `tesseract-ocr` and `maim` (or `scrot`).
- **pip won't launch / "another instance is running":** a leftover `pip` process holds the single-instance lock. End `pip` and `pip-native` and relaunch.

## Acknowledgements

pip stands on a lot of great open-source work. Thank you to:

| Project | What it does in pip |
|---|---|
| [Tauri](https://tauri.app) | The native app shell, windows and tray |
| [librespot](https://github.com/librespot-org/librespot) | The background Spotify player (with [Symphonia](https://github.com/pdeljanov/Symphonia) for audio decoding) |
| [faster-whisper](https://github.com/SYSTRAN/faster-whisper) · [Whisper](https://github.com/openai/whisper) | Local speech-to-text |
| [Kokoro](https://huggingface.co/hexgrad/Kokoro-82M) · [kokoro-onnx](https://github.com/thewh1teagle/kokoro-onnx) | Local neural voice |
| [windows-rs](https://github.com/microsoft/windows-rs) | UI Automation, OCR, media controls and input on Windows |
| [Freefall](https://github.com/walidboulanouar/freefall) | The model for how pip uses the computer: asking before risky steps, giving the mouse back, waiting for the screen to react, direct commands |
| [tokio](https://tokio.rs) · [reqwest](https://github.com/seanmonstar/reqwest) · [serde](https://serde.rs) · [rusqlite](https://github.com/rusqlite/rusqlite) | The async runtime, networking, data and local database |
| [Shantell Sans](https://github.com/arrowtype/shantell-sans) | The hand-drawn whiteboard font |
| [Composio](https://composio.dev) · [Model Context Protocol](https://modelcontextprotocol.io) | One-click app integrations |
| [Ollama](https://ollama.com) | Running models locally |

Design inspiration came from [HeyClicky](https://heyclicky.com), [Wispr Flow](https://wisprflow.ai), [OpenWhispr](https://github.com/OpenWhispr/openwhispr) and the Pixel Gemini glow.

## Legal

- **Third-party licenses:** pip's binaries include open-source components under their own licenses (MIT, Apache-2.0, BSD, ISC, MPL-2.0 and others). Their copyright notices and full license texts are in **[THIRD_PARTY_NOTICES.md](THIRD_PARTY_NOTICES.md)**, which also ships in every release. MPL-2.0 components are used unmodified, with links to their source.
- **Trademarks:** all product names, logos and brands (Spotify, Discord, Microsoft Word / Excel / PowerPoint / Outlook and the apps in *Integrations*) are property of their respective owners. They're used only to identify the services pip works with; pip is not affiliated with or endorsed by any of them.
- **Spotify:** the background player uses librespot, an unofficial open-source client, with your own Spotify account. Track names and album art shown in pip come from Spotify.

## Community

pip is made by **glacial softworks**. Got a bug, an idea, or just want to say hi? Come hang out in the Discord: **[discord.gg/glacial](https://discord.gg/glacial)**.

## License

[MIT](LICENSE) © glacial softworks. Do what you like with it, just keep the notice.

<p align="right"><a href="#top">back to top ↑</a></p>
