import argparse
import importlib.metadata
import json
import os
from pathlib import Path
import subprocess
import sys
import urllib.request

HERE = Path(__file__).resolve().parent
VENV = HERE.parent / "whisper-server" / ".venv"
PYTHON = VENV / ("Scripts/python.exe" if os.name == "nt" else "bin/python")
MODELS = HERE / "models"
ASSETS = {
    "kokoro-v1.0.int8.onnx": 92361271,
    "voices-v1.0.bin": 28214398,
}
RELEASE = "https://github.com/thewh1teagle/kokoro-onnx/releases/download/model-files-v1.0/"


def progress(stage, message):
    print("PIP_AUDIO " + json.dumps({"stage": stage, "message": message}), flush=True)


def download(name, size):
    target = MODELS / name
    if target.exists() and target.stat().st_size == size:
        return
    progress("downloading", "Downloading the local Kokoro voice: " + name)
    MODELS.mkdir(parents=True, exist_ok=True)
    temporary = target.with_suffix(target.suffix + ".part")
    req = urllib.request.Request(RELEASE + name, headers={"User-Agent": "Pip-local-audio"})
    try:
        with urllib.request.urlopen(req, timeout=90) as source, temporary.open("wb") as output:
            while chunk := source.read(1024 * 1024):
                output.write(chunk)
        if temporary.stat().st_size != size:
            raise RuntimeError("Incomplete voice download: " + name)
        temporary.replace(target)
    finally:
        temporary.unlink(missing_ok=True)


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("--tts", action="store_true")
    args = parser.parse_args()
    if sys.version_info < (3, 10) or sys.version_info >= (3, 14):
        raise RuntimeError("Local voice needs Python 3.10–3.13. Install Python 3.13, then retry.")
    if not PYTHON.exists():
        progress("installing", "Creating the local speech environment")
        subprocess.run([sys.executable, "-m", "venv", str(VENV)], check=True)
    if Path(sys.prefix).resolve() != VENV.resolve():
        return subprocess.call([str(PYTHON), str(Path(__file__).resolve()), *sys.argv[1:]])
    requirements = HERE / "requirements.txt"
    missing = []
    try:
        from packaging.requirements import Requirement
        for line in requirements.read_text(encoding="utf-8").splitlines():
            if not line.strip() or line.lstrip().startswith("#"):
                continue
            req = Requirement(line)
            try:
                if importlib.metadata.version(req.name) not in req.specifier:
                    missing.append(req.name)
            except importlib.metadata.PackageNotFoundError:
                missing.append(req.name)
        for name in ("espeakng-loader", "onnxruntime"):
            try:
                importlib.metadata.version(name)
            except importlib.metadata.PackageNotFoundError:
                missing.append(name)
    except ImportError:
        missing.append("packaging")
    if missing:
        progress("installing", "Installing local speech dependencies (first launch)")
        subprocess.run([str(PYTHON), "-m", "pip", "install", "--disable-pip-version-check", "-r", str(requirements)], check=True)
    if args.tts:
        for name, size in ASSETS.items():
            download(name, size)
    progress("prepared", "Local speech dependencies are ready")
    return 0


if __name__ == "__main__":
    try:
        sys.exit(main())
    except Exception as exc:
        progress("error", str(exc))
        sys.exit(1)
