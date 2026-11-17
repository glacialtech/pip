# Pip transcriber (local Whisper)

Human-grade speech-to-text using `faster-whisper`, with an OpenAI-compatible endpoint.

## Run on your PC
```bash
cd scripts/whisper-server
python -m venv .venv
. .venv/Scripts/activate      # Windows (PowerShell: .venv\Scripts\Activate.ps1)
pip install -r requirements.txt
python server.py              # http://127.0.0.1:8123
```
First run downloads the model (a few hundred MB). CPU/int8 is the default to avoid
requiring CUDA libraries. Set `PIP_WHISPER_DEVICE=cuda` and an appropriate
compute type only if your CUDA setup is ready. The `/health` endpoint reports
loading and errors while startup is in progress.

Normally you can simply run `npm start` from the project root: Pip prepares
and starts Whisper and the Kokoro natural voice automatically. See
[the local voice setup](../LOCAL-SETUP.md).

Then in **Pip → Settings → Transcription**:
- Mode: **Local / your API (Whisper)**
- STT base URL: `http://127.0.0.1:8123`
- STT key: leave blank

## Better accuracy
Set the model before launching:
```bash
PIP_WHISPER_MODEL=medium.en python server.py   # or small/medium for non-English
```

## Run on a separate server
Start it on the box, then expose it **behind your own auth** (reverse proxy or SSH tunnel):
```bash
PIP_WHISPER_HOST=0.0.0.0 PIP_WHISPER_MODEL=medium python server.py
```
Point Pip's STT base URL at that host (e.g. `https://stt.yourdomain`), and put the
auth token in the STT key field (forwarded as `Authorization: Bearer <key>`). Do not
expose it open to the internet without auth.
