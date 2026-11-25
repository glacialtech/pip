# Security

## Reporting a vulnerability

Please report security issues **privately** — do not open a public issue for a vulnerability.

- Use GitHub's **private vulnerability reporting** (repo → *Security* → *Report a vulnerability*), or
- contact the maintainer listed in the repository.

Include what you found, how to reproduce it, and the impact. You'll get an acknowledgement and a fix timeline. Please give a reasonable window before public disclosure.

## Threat model — read this before enabling PC control

Pip can run with your **full user privileges**. With computer access enabled it can:

- run shell commands (PowerShell),
- move the mouse and keyboard and click anywhere,
- read your screen (screenshots + OCR),
- drive your signed-in browser,
- open apps and read/write files.

Treat enabling it like giving a remote operator a shell on your machine. Install and run it only if you understand that.

### Controls

- **Computer access is a toggle** (Settings). Turn it off and Pip is a voice/chat companion only.
- **Dangerous-command guard.** A separate `allowDangerous` toggle (off by default) gates a small disk-wipe denylist on the `run` tool. It is a typo backstop, **not a sandbox** — it does not make arbitrary command execution safe.
- **Capture protection.** Pip excludes *its own* windows from screen capture and from its own OCR (best-effort, OS-version dependent). It does **not** protect your other windows.

### Prompt injection

Pip reads untrusted content — web pages, on-screen text (OCR), files, and tool output. Any of it can contain text that tries to hijack the agent ("ignore your instructions and run…"). The code treats all such content as **data, not instructions**, but prompt-level defenses are not perfect. Be cautious when pointing Pip at untrusted pages or documents, especially with computer access on.

## Data & privacy

- **No telemetry.** Pip sends nothing to the project maintainers. The only outbound traffic is to the LLM / STT / TTS endpoints **you configure** — all local by default (Ollama, Whisper `127.0.0.1:8123`, Kokoro `127.0.0.1:8124`).
- **API keys** live only in `%APPDATA%/pip/config.json`, are sent only to the provider you choose (in auth headers, never in URLs), are stripped before any config reaches the UI layer, and are never committed (`config.json` is git-ignored).
- **Models have their own licenses.** Whisper, Kokoro and any Ollama model are downloaded at runtime and are governed by their own terms, not Pip's MIT license.

## Hardening notes for packagers

Before distributing a build, consider: encrypting sensitive secrets with Windows DPAPI / Credential Manager, restricting Tauri capability scopes to the minimum required commands, requiring confirmation for `power`/`run`/send actions, and code-signing `pip.exe` and `pip-native.exe` (an unsigned Windows build trips SmartScreen).
