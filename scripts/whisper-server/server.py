#!/usr/bin/env python3
import os
import tempfile
import threading

from flask import Flask, request, jsonify
from faster_whisper import WhisperModel, available_models
from waitress import serve

MODEL = os.environ.get("PIP_WHISPER_MODEL", "small.en")
DEVICE = os.environ.get("PIP_WHISPER_DEVICE", "cpu")
COMPUTE = os.environ.get("PIP_WHISPER_COMPUTE", "int8")

app = Flask(__name__)
app.config["MAX_CONTENT_LENGTH"] = 25 * 1024 * 1024
model = None
active_model = MODEL
model_lock = threading.Lock()
state = {"ok": False, "state": "loading", "service": "pip-whisper", "model": MODEL, "message": "Loading the local transcriber (first launch may download its model)"}


def load():
    global model
    try:
        print(f"[pip-whisper] loading '{MODEL}' on {DEVICE} ...", flush=True)
        model = WhisperModel(MODEL, device=DEVICE, compute_type=COMPUTE, cpu_threads=min(4, os.cpu_count() or 2))
        state.update(ok=True, state="ready", message="Local transcriber ready")
        print("[pip-whisper] ready.", flush=True)
    except Exception as exc:
        state.update(ok=False, state="error", message=str(exc))
        print("[pip-whisper] " + str(exc), flush=True)


@app.post("/audio/transcriptions")
@app.post("/v1/audio/transcriptions")
def transcribe():
    global model, active_model
    if not state["ok"]:
        return jsonify(error=state["message"]), 503
    f = request.files.get("file")
    if not f:
        return jsonify(error="no file uploaded (field 'file')"), 400
    language = request.form.get("language") or None
    prompt = (request.form.get("prompt") or "")[:800] or None
    selected = request.form.get("model") or MODEL
    if selected == "whisper-1":
        selected = MODEL
    if selected not in available_models():
        return jsonify(error="Unknown Whisper model. Fetch the model list and choose one."), 400
    if language:
        language = language.replace("_", "-").split("-")[0].lower()
    suffix = os.path.splitext(f.filename or "audio.webm")[1] or ".webm"
    with tempfile.NamedTemporaryFile(delete=False, suffix=suffix) as tmp:
        f.save(tmp.name)
        path = tmp.name
    try:
        with model_lock:
            if selected != active_model:
                replacement = WhisperModel(selected, device=DEVICE, compute_type=COMPUTE, cpu_threads=min(4, os.cpu_count() or 2))
                model = replacement
                active_model = selected
                state["model"] = selected
            segments, _info = model.transcribe(path, language=language, vad_filter=True, initial_prompt=prompt, beam_size=1, condition_on_previous_text=False)
            text = "".join(seg.text for seg in segments).strip()
        return jsonify(text=text)
    except Exception as exc:  # noqa: BLE001
        return jsonify(error=str(exc)), 500
    finally:
        try:
            os.remove(path)
        except OSError:
            pass


@app.get("/health")
def health():
    return jsonify(state), (200 if state["ok"] else 503)


@app.get("/v1/models")
def models():
    return jsonify(object="list", data=[{"id": name, "object": "model", "active": name == active_model,
                   "language": "English" if name.endswith(".en") else "Multilingual"}
                  for name in available_models()])


if __name__ == "__main__":
    threading.Thread(target=load, daemon=True).start()
    host = os.environ.get("PIP_WHISPER_HOST", "127.0.0.1")
    port = int(os.environ.get("PIP_WHISPER_PORT", "8123"))
    print(f"[pip-whisper] POST http://{host}:{port}/v1/audio/transcriptions", flush=True)
    serve(app, host=host, port=port, threads=4)
