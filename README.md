<p align="center">
  <img src="frontend/renderer/assets/pip-logo.png" width="186" alt="pip">
</p>

<p align="center">
  A voice assistant for Windows and Linux.<br>Dictate a message or ask pip to show you where to click.
</p>

<p align="center">
  <a href="https://github.com/glacialtech/pip/releases/latest"><strong>Download pip</strong></a> &nbsp;·&nbsp;
  <a href="#first-run">First run</a> &nbsp;·&nbsp;
  <a href="#build-from-source">Build from source</a> &nbsp;·&nbsp;
  <a href="https://discord.gg/glacial">Discord</a>
</p>

## Install

**Windows x64** · Run [bootstrapper.exe](https://github.com/glacialtech/pip/releases/latest/download/bootstrapper.exe). It installs pip for your account, adds a Start menu shortcut and opens the app. Run it again to update. For a portable copy, extract [Pip-windows-x64.zip](https://github.com/glacialtech/pip/releases/latest/download/Pip-windows-x64.zip) and run `pip.exe`. For a scripted install, use [install.ps1](https://github.com/glacialtech/pip/blob/main/install.ps1).

**Linux x64** · Download [install.sh](https://github.com/glacialtech/pip/releases/latest/download/install.sh) and run `bash install.sh` from the download directory. You can also unpack [Pip-linux-x64.tar.gz](https://github.com/glacialtech/pip/releases/latest/download/Pip-linux-x64.tar.gz) and run `./pip-linux-x64/pip`. Choose an X11 session at login if you want pip to control windows, the mouse or the keyboard. Those controls depend on `xdotool` and won't work on Wayland.

## First run

1. Open **Settings** from the tray icon and select **Model**.
2. Choose a provider. For a local model, install [Ollama](https://ollama.com), run `ollama pull llama3.1` and select that model in pip. For a cloud model, choose your provider and enter its API key.
3. Press **Ctrl + Shift + K** and type “Open Calculator.” To ask out loud, hold **Ctrl + Shift + Space** while you speak.

For questions about images on your screen, choose a vision model such as `llava`. If your chosen model cannot see images, pip uses the strongest of your other configured models that can. Without one, it still reads text and control labels from the screen.

### What to try

| Ask pip | What happens |
| --- | --- |
| “Show me how to turn on Night light.” | On Windows, pip points out the controls on your screen. |
| “Explain how TLS works.” | pip can talk you through the handshake and sketch it on the whiteboard. |
| “Make a budget sheet with rent, food and a pie chart.” | pip adds the figures, formulas and chart to a desktop Excel workbook. |
| “Turn these notes into five slides.” | pip creates a PowerPoint presentation with speaker notes. |
| “Compare three USB microphones under $100 and save a summary.” | pip can research in the background while you keep chatting. |

### Keyboard shortcuts

Change these defaults in **Settings → Shortcuts**.

| Shortcut | Action |
| --- | --- |
| Ctrl + Shift + Space | Hold to talk |
| Ctrl + Shift + K | Open chat |
| Ctrl + Shift + A | Ask about the text you copied |
| Ctrl + Alt + Shift + D | Dictate into the active text field |
| Ctrl + Alt + Shift + C | Copy cleaned-up dictation to the clipboard |

### Computer access

Open **Settings → Computer** to choose what pip can do.

- **Off** disables computer control.
- **Ask before risky actions** is the default. pip asks for confirmation when it recognizes actions such as sending a message, buying something or deleting a file.
- **Full access** removes those prompts and allows commands that pip normally blocks. Leave this off for everyday use.

**Confirm background task actions** lets you approve or skip clicks, typing and file overwrites separately. Use **Screen awareness** to choose when pip can look at your screen.

Select **Stop** to end a task. On Windows, moving the mouse or typing pauses pip while you take over. Press **Esc** twice to stop it. On Linux, use the Stop button and answer confirmation prompts in chat.

### Local voice

In **Settings → Voice & Audio**, choose **Whisper** for transcription and **Neural** for spoken replies with Kokoro. Install Python 3.10 through 3.13 and restart pip. On first use, pip sets up the Python environment and downloads the speech models. You can test the voice with **Play sample** or turn off **Speak replies aloud**.

Whisper listens on `127.0.0.1:8123` and Kokoro on `127.0.0.1:8124`. Once the models are installed, you can use local speech and Ollama offline. Web searches and connected services still need a network connection.

### Data and privacy

pip stores settings and API keys in `config.json` and chat history in `pip.db`. Both files live in `%APPDATA%\pip` on Windows and `$XDG_CONFIG_HOME/pip/` on Linux (usually `~/.config/pip/`). Keep these files out of bug reports.

A cloud model receives your prompts and any context pip includes, which can contain screen content. A remote transcription service receives your audio. Connected apps receive the data needed for the actions you request.

## Apps and platform support

Windows 11 is the main development and test platform. There is no macOS build.

| Feature | Windows | Linux (X11) |
| --- | --- | --- |
| Chat, desktop overlay and whiteboard | Supported | Supported |
| Window and input control | Native Windows APIs | `xdg-open`, `wmctrl` and `xdotool` |
| Reading text on screen | Windows OCR | Tesseract with `maim` or `scrot` |
| Finding buttons by name | Windows UI Automation | Uses OCR and coordinates instead |
| Speech | Whisper, Kokoro and system voice | Whisper and Kokoro |
| Microsoft Office automation | Desktop Office | Unavailable |
| Discord messaging | Desktop app | Keyboard and mouse input only |
| Background Spotify playback | Premium | Premium, untested |

**Office.** pip edits open documents in Word, Excel and PowerPoint. In classic Outlook, it opens a draft for you to send. This integration doesn't cover Office on the web or the new Outlook app.

**Spotify.** Open **Integrations**, select Spotify and sign in. With Premium, pip appears as a Spotify Connect device named “pip” and plays through [librespot](https://github.com/librespot-org/librespot), an unofficial client. To use the desktop player instead, choose **Other ways to connect → Use the Spotify app**.

**Other services.** Open **Integrations** from the **+** button in the desktop overlay to connect apps such as GitHub, Gmail, Notion, Slack and Todoist.

## Build from source

Install [Rust](https://rustup.rs) 1.85 or later. The app uses Tauri 2. The packaging and test scripts also need [Node.js](https://nodejs.org) 20 or later. You can skip `npm install` because the scripts use Node's built-in modules.

On Windows, use the MSVC toolchain with Visual Studio C++ Build Tools and WebView2.

<details>
<summary>Linux build dependencies and X11 tools</summary>

On Debian or Ubuntu, run the following commands.

```bash
sudo apt update
sudo apt install -y \
  libwebkit2gtk-4.1-dev build-essential curl wget file \
  libxdo-dev libssl-dev libayatana-appindicator3-dev librsvg2-dev \
  libasound2-dev xdotool wmctrl tesseract-ocr maim xclip
```

On Fedora, install `webkit2gtk4.1-devel gtk3-devel libappindicator-gtk3-devel librsvg2-devel alsa-lib-devel`. On Arch, install `webkit2gtk-4.1 gtk3 libayatana-appindicator librsvg alsa-lib`. Both distributions also need `xdotool wmctrl tesseract maim xclip` for desktop control, OCR and clipboard access.

</details>

Clone the repository and run the app in debug mode.

```bash
git clone https://github.com/glacialtech/pip.git
cd pip
cargo run --manifest-path src-tauri/Cargo.toml
```

For a portable release, quit pip and run `npm run build`. The Windows build includes the native helper in `dist/pip-win32-x64/`. The Linux build goes to `dist/pip-linux-x64/`.

To compile the app without the background Spotify player, run the following command.

```bash
cargo build --release --manifest-path src-tauri/Cargo.toml --no-default-features
```

### Update from source

Save any work in progress. The update script stops pip, replaces the installed files and refreshes the launcher. Run it from the repository root.

```bash
git pull
npm run update
```

The default install directory is `%LOCALAPPDATA%\Programs\Pip` on Windows or `$XDG_DATA_HOME/pip` (usually `~/.local/share/pip`) on Linux. Set `PIP_INSTALL_DIR` to override it. Settings and chat history live separately.

### Development

- `npm run check` checks JavaScript syntax.
- `npm test` runs the Rust and Node test suites.
- `node scripts/third-party-notices.cjs` regenerates the third-party notices after dependency changes.

Keep Rust builds free of warnings. After a smoke test, quit pip and check that `pip` and `pip-native` have stopped.

The [Rust backend](src-tauri/src/) handles chat, tools and voice. The [renderer](frontend/renderer/) talks to it through the [Tauri bridge](src-tauri/shim/). The [browser extension](browser-extension/) is optional. The [Windows helper](rust/pip-native/) handles UI Automation and OCR. See the [architecture guide](docs/ARCHITECTURE.md), [engineering notes](HANDOFF.md) and [contribution guide](CONTRIBUTING.md) for more detail.

## Troubleshooting

| Problem | What to try |
| --- | --- |
| Another instance is running | Check the tray first. If pip is stuck, end `pip` and `pip-native` before reopening it. |
| Windows reports `os error 1224` or `EBUSY` during a build | Quit pip from the tray. If the error persists, run `cargo clean --manifest-path src-tauri/Cargo.toml -p pip` and rebuild. |
| Local speech is unavailable | Check your Python version, restart pip and try **Play sample** in **Voice & Audio**. |
| Linux clicks or typing have no effect | Check that `echo "$XDG_SESSION_TYPE"` prints `x11` and that `xdotool` and `wmctrl` are installed. |
| Linux screen reading fails | Install Tesseract and a screenshot tool such as `maim` or `scrot`. |

## Credits and license

glacial softworks publishes pip under the [MIT license](LICENSE). See [third-party notices](THIRD_PARTY_NOTICES.md) for dependency licenses and copyright notices. Product names and logos belong to their owners. Their use doesn't imply affiliation or endorsement.

The desktop app uses [Tauri](https://tauri.app), [windows-rs](https://github.com/microsoft/windows-rs), [Tokio](https://tokio.rs), [reqwest](https://github.com/seanmonstar/reqwest), [Serde](https://serde.rs) and [rusqlite](https://github.com/rusqlite/rusqlite). [Composio](https://composio.dev) and the [Model Context Protocol](https://modelcontextprotocol.io) support app integrations.

Local speech uses [faster-whisper](https://github.com/SYSTRAN/faster-whisper), [Whisper](https://github.com/openai/whisper), [Kokoro](https://huggingface.co/hexgrad/Kokoro-82M) and [kokoro-onnx](https://github.com/thewh1teagle/kokoro-onnx). [Symphonia](https://github.com/pdeljanov/Symphonia) decodes audio for the background player. Spotify supplies track names and album art.

[Freefall](https://github.com/walidboulanouar/freefall) inspired pip's confirmation prompts and mouse handoff. The interface draws on [HeyClicky](https://heyclicky.com), [Wispr Flow](https://wisprflow.ai), [OpenWhispr](https://github.com/OpenWhispr/openwhispr) and the Pixel Gemini glow. The whiteboard uses [Shantell Sans](https://github.com/arrowtype/shantell-sans).
