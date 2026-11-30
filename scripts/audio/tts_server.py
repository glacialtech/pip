import io
import os
from pathlib import Path
import threading

from flask import Flask, jsonify, request, send_file
import numpy as np
import onnxruntime as ort
import soundfile as sf
from kokoro_onnx import Kokoro
from waitress import serve

HERE = Path(__file__).resolve().parent
app = Flask(__name__)
app.config["MAX_CONTENT_LENGTH"] = 65536
state = {"ok": False, "state": "loading", "service": "pip-kokoro", "model": "kokoro", "voice": "af_heart", "message": "Loading the natural voice"}
engine = None
synthesis_lock = threading.Lock()

def resolve_models_dir() -> Path:
    candidates = []
    env_dir = os.environ.get("PIP_AUDIO_MODELS_DIR", "").strip()
    if env_dir:
        candidates.append(Path(env_dir))
    candidates.append(HERE / "models")
    appdata = os.environ.get("APPDATA", "").strip()
    if appdata:
        candidates.append(Path(appdata) / "pip" / "voice-runtime" / "scripts" / "audio" / "models")
        candidates.append(Path(appdata) / "pip" / "runtime" / "scripts" / "audio" / "models")
    for parent in list(HERE.parents)[:5]:
        candidates.append(parent / "scripts" / "audio" / "models")
    for cand in candidates:
        if (cand / "kokoro-v1.0.int8.onnx").exists() and (cand / "voices-v1.0.bin").exists():
            return cand
    return HERE / "models"

def load():
    global engine
    try:
        models_dir = resolve_models_dir()
        options = ort.SessionOptions()
        options.intra_op_num_threads = min(4, os.cpu_count() or 2)
        options.inter_op_num_threads = 1
        session = ort.InferenceSession(str(models_dir / "kokoro-v1.0.int8.onnx"), sess_options=options, providers=["CPUExecutionProvider"])
        engine = Kokoro.from_session(session, str(models_dir / "voices-v1.0.bin"))
        engine.create("Hello.", voice="af_heart", speed=1.0, lang="en-us")
        state.update(ok=True, state="ready", message="Natural voice ready")
    except Exception as exc:
        state.update(ok=False, state="error", message=str(exc))
        print("[pip-kokoro] " + str(exc), flush=True)

@app.get("/health")
def health():
    return jsonify(state), (200 if state["ok"] else 503)

@app.get("/v1/models")
def models():
    return jsonify(object="list", data=[{"id": "kokoro", "object": "model"}])

@app.get("/v1/audio/voices")
@app.get("/voices")
def voices():
    if not state["ok"]:
        return jsonify(error=state["message"]), 503
    languages = {"a": "English (US)", "b": "English (UK)", "e": "Spanish", "f": "French",
                 "h": "Hindi", "i": "Italian", "j": "Japanese", "p": "Portuguese", "z": "Mandarin"}
    return jsonify(voices=[{"id": name, "name": name.split("_", 1)[-1].replace("_", " ").title(),
                           "language": languages.get(name[0], name[0]), "gender": "Female" if name[1:2] == "f" else "Male"}
                          for name in sorted(engine.get_voices())])

@app.post("/v1/audio/speech")
def speech():
    if not state["ok"]:
        return jsonify(error=state["message"]), 503
    body = request.get_json(silent=True) or {}
    text = str(body.get("input") or "").strip()
    if not text or len(text) > 4000:
        return jsonify(error="Speech needs between 1 and 4000 characters."), 400
    if body.get("response_format", "wav") not in ("wav", "pcm"):
        return jsonify(error="The local Kokoro voice supports wav or pcm."), 400
    voice = str(body.get("voice") or "af_heart")
    voice = {"alloy": "af_heart", "nova": "af_heart", "echo": "am_michael", "onyx": "am_michael"}.get(voice, voice)
    if voice not in engine.get_voices():
        return jsonify(error="Unknown local voice: " + voice), 400
    try:
        speed = float(body.get("speed", 1.0))
        if not 0.5 <= speed <= 2.0:
            return jsonify(error="Voice speed must be between 0.5 and 2."), 400
        with synthesis_lock:
            language = {"a": "en-us", "b": "en-gb", "e": "es", "f": "fr-fr", "h": "hi", "i": "it",
                        "j": "ja", "p": "pt-br", "z": "cmn"}.get(voice[0], "en-us")
            samples, rate = engine.create(text, voice=voice, speed=speed, lang=language)
        output = io.BytesIO()
        if body.get("response_format") == "pcm":
            return np.clip(samples * 32767, -32768, 32767).astype("<i2").tobytes(), 200, {"Content-Type": "audio/pcm"}
        sf.write(output, samples, rate, format="WAV", subtype="PCM_16")
        output.seek(0)
        return send_file(output, mimetype="audio/wav", download_name="speech.wav")
    except (ValueError, TypeError) as exc:
        return jsonify(error=str(exc)), 400
    except Exception as exc:
        app.logger.exception("Speech synthesis failed")
        return jsonify(error="Local speech failed: " + str(exc)), 500

if __name__ == "__main__":
    threading.Thread(target=load, daemon=True).start()
    serve(app, host=os.environ.get("PIP_AUDIO_HOST", "127.0.0.1"), port=int(os.environ.get("PIP_AUDIO_PORT", "8124")), threads=4)
