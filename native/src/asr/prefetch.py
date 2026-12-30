"""Download only the selected public checkpoint after explicit install consent.
The native app runs its own offline sample test afterward, through the normal
sidecar protocol. A successful download is not a successful inference.
"""
import os
import sys
from pathlib import Path


def required_files(root, names):
    root = Path(root)
    return all((root / name).is_file() and (root / name).stat().st_size > 0 for name in names)


def prefetch(model, whisper_cache):
    if model in ("fun-asr-nano", "paraformer-zh-streaming"):
        from modelscope.hub.snapshot_download import snapshot_download

        nano = model == "fun-asr-nano"
        repo = ("FunAudioLLM/Fun-ASR-Nano-2512" if nano else
                "iic/speech_paraformer-large_asr_nat-zh-cn-16k-common-vocab8404-online")
        required = ("configuration.json", "config.yaml", "model.pt")
        if nano:
            required += ("multilingual.tiktoken", "Qwen3-0.6B/config.json", "Qwen3-0.6B/tokenizer.json")
        else:
            required += ("tokens.json", "am.mvn", "seg_dict")
        try:
            local = snapshot_download(repo, revision="master", local_files_only=True)
            if required_files(local, required):
                return
        except Exception:
            pass
        root = snapshot_download(repo, revision="master")
        if not required_files(root, required):
            raise RuntimeError("Incomplete FunASR checkpoint")
    elif model == "whisper":
        from faster_whisper.utils import download_model
        # Deliberately resolve only the built-in model, not an arbitrary
        # user-supplied HF repo. Custom MC_WHISPER_MODEL remains manual.
        for cache in (whisper_cache, None):
            try:
                root = download_model("large-v3-turbo", cache_dir=cache, local_files_only=True)
                if required_files(root, ("model.bin", "config.json", "tokenizer.json", "preprocessor_config.json", "vocabulary.json")):
                    return
                # The decoder chooses the first local resolution. Repair an
                # incomplete preferred cache even if the second is complete.
                break
            except Exception:
                pass
        root = download_model("large-v3-turbo", cache_dir=whisper_cache)
        if not required_files(root, ("model.bin", "config.json", "tokenizer.json", "preprocessor_config.json", "vocabulary.json")):
            raise RuntimeError("Incomplete Whisper checkpoint")
    elif model == "moss-transcribe-diarize":
        from huggingface_hub import snapshot_download
        repo = "OpenMOSS-Team/MOSS-Transcribe-Diarize"
        revision = "e6d68cdfcddbdad1a7e8454f0cb859cad76e2502"
        # Pin the same revision used by tools/moss_asr_server.py.
        # The offline decoder checks the full tokenizer/processor/weights.
        # This call reuses complete cache entries but also fills missing shards.
        root = snapshot_download(repo, revision=revision)
        if not required_files(root, ("config.json", "model-00000-of-00001.safetensors",
                                     "model.safetensors.index.json", "tokenizer.json",
                                     "preprocessor_config.json", "processor_config.json",
                                     "configuration_moss_transcribe_diarize.py",
                                     "modeling_moss_transcribe_diarize.py",
                                     "processing_moss_transcribe_diarize.py")):
            raise RuntimeError("Incomplete MOSS checkpoint")
    else:
        raise ValueError("Unknown model")


if __name__ == "__main__":
    # Public models need no account/API key. Respect custom cache paths but
    # do not send implicit Hugging Face tokens or telemetry.
    os.environ["HF_HUB_DISABLE_IMPLICIT_TOKEN"] = "1"
    os.environ["HF_HUB_DISABLE_TELEMETRY"] = "1"
    os.environ.setdefault("HF_HUB_DISABLE_XET", "1")
    prefetch(sys.argv[1], sys.argv[2])
