"""A single faster-whisper instance shared by both native input channels.
The parent sends one JSON line per utterance, using base64 PCM16 (16 kHz mono).
Keep stdout protocol-only even if an inference dependency prints to stdout.
"""
import base64
import json
import math
import os
import sys

def choose_language(engine, audio, fixed, prior):
    """Only long auto-mode finals arrive without a fixed language."""
    if fixed:
        return fixed
    try:
        _, _, probabilities = engine.detect_language(audio=audio)
        scores = dict(probabilities)
        zh, en = scores["zh"], scores["en"]
        # Softmax normalizes every token by the same factor. Subtracting
        # log probabilities recovers the previous decoder's logit margin.
        if zh == 0 and en > 0:
            return "en"
        if en == 0 and zh > 0:
            return "zh"
        gap = math.log(zh) - math.log(en)
        if abs(gap) >= 1.0:
            return "zh" if gap > 0 else "en"
    except (AttributeError, KeyError, TypeError, ValueError, RuntimeError):
        # Detection is optional. Keep the last decision if LID is unavailable.
        pass
    return prior


def reply(payload):
    print("MC_WHISPER " + json.dumps(payload, ensure_ascii=True), file=output, flush=True)


def resolve_model(name, cache, *, lookup, offline):
    """Check both the app cache and the user's standard HF cache before downloading."""
    if os.path.isdir(name):
        return name
    for root in (cache, None):
        try:
            return lookup(name, cache_dir=root, local_files_only=True)
        except (OSError, ValueError):
            continue
    if offline:
        raise FileNotFoundError("Whisper model is not cached")
    return lookup(name, cache_dir=cache)


def load(device):
    params = dict(
        device=device,
        compute_type="float16" if device == "cuda" else "int8",
        download_root=CACHE,
    )
    # Resolve the exact checkpoint only once, even when retrying on CPU.
    engine = WhisperModel(MODEL, local_files_only=True, **params)
    # CUDA binary incompatibilities sometimes surface only at first decode.
    list(engine.transcribe(np.zeros(8000, np.float32), language="en", beam_size=1)[0])
    return engine


def decode(model, audio, lang):
    parts, _ = model.transcribe(
        audio,
        language=lang,
        beam_size=1,
        condition_on_previous_text=False,
        vad_filter=False,
        without_timestamps=True,
    )
    return "".join(item.text for item in parts).strip()


def main():
    device = None
    try:
        device = "cuda" if ctranslate2.get_cuda_device_count() else "cpu"
        model = load(device)
    except Exception:
        if device == "cpu":
            raise
        device = "cpu"
        model = load(device)
    reply({"ready": device})

    for line in sys.stdin:
        try:
            request = json.loads(line)
            pcm = base64.b64decode(request["audio"], validate=True)
            samples = np.frombuffer(pcm, dtype="<i2").astype(np.float32) / 32768.0
            lang = choose_language(model, samples, request.get("language"), request.get("prior", "zh"))
            try:
                text = decode(model, samples, lang)
            except RuntimeError:
                if device == "cpu":
                    raise
                device = "cpu"
                model = load(device)
                text = decode(model, samples, lang)
            reply({"text": text, "device": device, "language": lang})
        except Exception:
            # Do not return model paths, tokens or a transcript in diagnostics.
            reply({"error": True})


if __name__ == "__main__":
    output = sys.stdout
    sys.stdout = sys.stderr
    import ctranslate2
    import numpy as np
    from faster_whisper import WhisperModel
    from faster_whisper.utils import download_model

    CACHE = sys.argv[1]
    MODEL = resolve_model(
        os.environ.get("MC_WHISPER_MODEL") or "large-v3-turbo",
        CACHE,
        lookup=download_model,
        offline=os.getenv("HF_HUB_OFFLINE", "").upper() in ("1", "TRUE", "YES", "ON"),
    )
    main()
