# Pip local voice

Pip uses **Ollama** for its brain, **faster-whisper** for listening and
**Kokoro ONNX** for a natural neural voice. These run on your computer, without
an API key. Speech uses CPU inference; it does not install PyTorch or CUDA.

Install Python **3.10–3.13** and Ollama first, then run:

```powershell
ollama pull qwen2.5vl:7b
npm start
```

Pip automatically prepares and starts both speech servers in the background.
The first launch needs internet to download Python dependencies, the Whisper
model, and Kokoro's approximately 120 MB model/voice files. Later launches reuse
them locally. The notch shows whether listening or the voice is loading, ready,
or needs attention. A microphone/speech request waits for readiness.

To prepare the speech files ahead of time:

```powershell
python scripts/audio/setup.py --tts
```

The shared environment lives at `scripts/whisper-server/.venv`. Kokoro model
files live at `scripts/audio/models`. They are ignored by version control.
Setup checks installed package versions each launch and repairs incompatible
ones, including the PyAV 19 / faster-whisper 1.2.1 decoder mismatch.

## Settings

- **Transcription:** local/API, URL `http://127.0.0.1:8123`, model `whisper-1`.
- **Voice:** local/API, URL `http://127.0.0.1:8124`, model `kokoro`, voice
  `af_heart`, format `wav`. Alternatives include `af_sarah` and `am_michael`.
- Keep local speech management enabled for automatic startup and shutdown.
  Pip stops helper processes it started when it quits; a server you started
  separately stays running.

Legacy default system-voice settings migrate once to local neural voice. Explicit
remote endpoints, API keys and transcription-off settings are preserved.

## Diagnostics and verification

Service `/health` endpoints report `loading`, `ready` or `error`; a response is
ready only after its model has loaded. Logs are under Electron's user data folder
in `audio-logs/setup.log`, `stt.log` and `tts.log` (normally
`%APPDATA%/pip/audio-logs`). Failed installs and model loading errors appear
in voice status instead of silently falling back to a system voice.

```powershell
node --test scripts/audio-services.test.js
node scripts/audio/smoke.js
```

The real smoke test uses isolated ports 18123/18124. It generates a Kokoro WAV,
transcribes it with Whisper, repeats with browser-style WebM/Opus, verifies
process ownership, and stops its own helper processes. Its audible sample is
`scripts/audio/output/pip-natural-voice.wav`.

## Upstream documentation

- [Kokoro ONNX](https://github.com/thewh1teagle/kokoro-onnx)
- [Kokoro model and voice release](https://github.com/thewh1teagle/kokoro-onnx/releases/tag/model-files-v1.0)
- [faster-whisper](https://github.com/SYSTRAN/faster-whisper)
- [Waitress server](https://docs.pylonsproject.org/projects/waitress/en/stable/)
