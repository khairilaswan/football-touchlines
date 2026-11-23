"""Football Simworld voice server.

Runs on this PC only (127.0.0.1). The game starts it, sends it checked words
and gets speech back; it never decides anything. It loads whichever engines
were installed:

* Chatterbox (Resemble AI, MIT licence): expressive speech with an emotion
  control. Each person's voice comes from a short reference clip the game
  makes with its own built-in stock voices, so no real person is copied.
* faster-whisper (SYSTRAN, MIT licence): optional voice input.

Endpoints: GET /health, POST /tts, POST /stt, POST /shutdown.
Only the Python standard library is used for the server itself.
"""

import argparse
import io
import json
import os
import sys
import threading
import traceback
import wave
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer

STATE = {"stage": "starting", "error": None, "device": "cpu", "tts": False, "stt": False}
TTS = {"model": None}
STT = {"model": None}
LOCK = threading.Lock()


def pick_device(want):
    if want and want != "auto":
        return want
    try:
        import torch

        if torch.cuda.is_available():
            return "cuda"
        mps = getattr(torch.backends, "mps", None)
        if mps is not None and mps.is_available():
            return "mps"
    except Exception:
        pass
    return "cpu"


def check_watermarker():
    """Chatterbox marks its speech with Resemble's Perth watermark. Perth hides
    its own import errors and leaves the class as None, which surfaces later as
    "'NoneType' object is not callable"; name the real cause instead."""
    import perth

    if getattr(perth, "PerthImplicitWatermarker", None) is not None:
        return
    try:
        from perth.perth_net.perth_net_implicit.perth_watermarker import PerthImplicitWatermarker  # noqa: F401
    except Exception as e:
        raise RuntimeError(
            f"the voice watermark library could not load ({type(e).__name__}: {e}). "
            "Restart the voice server, or remove Chatterbox and install it again"
        ) from e


def load(device, want_stt):
    try:
        try:
            import chatterbox  # noqa: F401

            have_tts = True
        except ImportError:
            have_tts = False
        if have_tts:
            STATE["stage"] = "loading the voice model (the first time it downloads about 3 GB)"
            check_watermarker()
            from chatterbox.tts import ChatterboxTTS

            TTS["model"] = ChatterboxTTS.from_pretrained(device=device)
            STATE["tts"] = True
        if want_stt:
            try:
                from faster_whisper import WhisperModel

                STATE["stage"] = "loading voice input"
                gpu = device == "cuda"
                STT["model"] = WhisperModel(os.environ.get("FSW_WHISPER", "small"), device="cuda" if gpu else "cpu", compute_type="float16" if gpu else "int8")
                STATE["stt"] = True
            except ImportError:
                pass
            except Exception as e:  # voice input is optional; speech still works
                print(f"voice input failed to load: {e}", file=sys.stderr)
        STATE["stage"] = "ready"
    except Exception as e:
        STATE["error"] = f"{type(e).__name__}: {e}"
        STATE["stage"] = "failed"
        traceback.print_exc()


def to_wav(samples, rate):
    import numpy as np

    pcm = (np.clip(samples, -1.0, 1.0) * 32767.0).astype("<i2")
    buf = io.BytesIO()
    with wave.open(buf, "wb") as w:
        w.setnchannels(1)
        w.setsampwidth(2)
        w.setframerate(int(rate))
        w.writeframes(pcm.tobytes())
    return buf.getvalue()


def speak(req):
    model = TTS["model"]
    if model is None:
        raise RuntimeError("the voice model is not loaded: " + (STATE["error"] or STATE["stage"]))
    import torch

    text = str(req.get("text", "")).strip()[:600]
    if not text:
        raise ValueError("no text")
    ref = req.get("ref") or None
    if ref and not os.path.exists(ref):
        ref = None
    seed = int(req.get("seed", 0)) % (2**31)
    with LOCK:
        torch.manual_seed(seed)
        wav = model.generate(
            text,
            audio_prompt_path=ref,
            exaggeration=float(req.get("exaggeration", 0.5)),
            cfg_weight=float(req.get("cfg_weight", 0.5)),
            temperature=float(req.get("temperature", 0.8)),
        )
    return to_wav(wav.squeeze(0).detach().cpu().float().numpy(), model.sr)


def listen(req):
    model = STT["model"]
    if model is None:
        raise RuntimeError("voice input is not installed")
    path = req.get("path")
    if not path or not os.path.exists(path):
        raise ValueError("no recording")
    lang = req.get("language") or None
    with LOCK:
        segments, _ = model.transcribe(path, language=lang, vad_filter=True, beam_size=1)
        return " ".join(s.text.strip() for s in segments).strip()


class Handler(BaseHTTPRequestHandler):
    def log_message(self, fmt, *args):
        pass

    def send(self, code, body, kind="application/json"):
        if isinstance(body, (dict, list)):
            body = json.dumps(body).encode("utf-8")
        self.send_response(code)
        self.send_header("Content-Type", kind)
        self.send_header("Content-Length", str(len(body)))
        self.end_headers()
        self.wfile.write(body)

    def body(self):
        n = int(self.headers.get("Content-Length") or 0)
        return json.loads(self.rfile.read(n) or b"{}")

    def do_GET(self):
        if self.path.startswith("/health"):
            self.send(200, dict(STATE, ready=STATE["stage"] == "ready"))
        else:
            self.send(404, {"error": "not found"})

    def do_POST(self):
        try:
            if self.path.startswith("/tts"):
                self.send(200, speak(self.body()), "audio/wav")
            elif self.path.startswith("/stt"):
                self.send(200, {"text": listen(self.body())})
            elif self.path.startswith("/shutdown"):
                self.send(200, {"ok": True})
                threading.Thread(target=self.server.shutdown, daemon=True).start()
            else:
                self.send(404, {"error": "not found"})
        except Exception as e:
            traceback.print_exc()
            self.send(500, {"error": f"{type(e).__name__}: {e}"})


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--port", type=int, required=True)
    ap.add_argument("--device", default="auto")
    ap.add_argument("--stt", action="store_true")
    a = ap.parse_args()
    STATE["device"] = pick_device(a.device)
    threading.Thread(target=load, args=(STATE["device"], a.stt), daemon=True).start()
    server = ThreadingHTTPServer(("127.0.0.1", a.port), Handler)
    print(f"fsw voice server on 127.0.0.1:{a.port} ({STATE['device']})", flush=True)
    server.serve_forever()


if __name__ == "__main__":
    main()
