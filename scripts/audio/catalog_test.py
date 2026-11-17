"""API regression checks with model doubles; no model downloads or mic recording."""
import importlib.util
import io
from pathlib import Path
import unittest
from unittest.mock import patch

ROOT = Path(__file__).resolve().parents[2]


def load(name, file):
    spec = importlib.util.spec_from_file_location(name, file)
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    return module


class CatalogueTests(unittest.TestCase):
    def test_whisper_catalogue_and_selected_model(self):
        server = load("catalogue_whisper", ROOT / "scripts/whisper-server/server.py")
        server.state["ok"] = True
        selected = []

        class Model:
            def __init__(self, name, **_kwargs):
                selected.append(name)

            def transcribe(self, _file, **kwargs):
                self.language = kwargs.get("language")
                return [type("Segment", (), {"text": "Selected model worked."})()], None

        client = server.app.test_client()
        self.assertEqual({r["id"] for r in client.get("/v1/models").json["data"]}, set(server.available_models()))
        with patch.object(server, "WhisperModel", Model):
            for _ in range(2):
                response = client.post("/v1/audio/transcriptions", data={"model": "tiny.en", "language": "en-US", "file": (io.BytesIO(b"test-audio"), "test.wav")})
                self.assertEqual(response.status_code, 200)
                self.assertEqual(response.json["text"], "Selected model worked.")
            self.assertEqual(selected, ["tiny.en"])
            self.assertEqual(server.model.language, "en")
            rejected = client.post("/v1/audio/transcriptions", data={"model": "invented-model", "file": (io.BytesIO(b"test"), "test.wav")})
            self.assertEqual(rejected.status_code, 400)

    def test_voices_come_from_actual_engine(self):
        server = load("catalogue_kokoro", ROOT / "scripts/audio/tts_server.py")
        server.state["ok"] = True
        server.engine = type("Engine", (), {"get_voices": lambda self: ["af_heart", "bm_george"]})()
        response = server.app.test_client().get("/v1/audio/voices")
        self.assertEqual(response.status_code, 200)
        self.assertEqual([v["id"] for v in response.json["voices"]], ["af_heart", "bm_george"])
        self.assertEqual(response.json["voices"][1]["language"], "English (UK)")


if __name__ == "__main__":
    unittest.main()
