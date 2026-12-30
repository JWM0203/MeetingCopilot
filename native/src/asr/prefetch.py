"""Download only the selected public checkpoint after explicit install consent.
The native app runs its own offline sample test afterward, through the normal
sidecar protocol. A successful download is not a successful inference.
"""
import hashlib
import os
import sys
from pathlib import Path


# Exact published ModelScope/Hugging Face checkpoint equivalence. The mirror
# uses the model author's official repository, at a fixed revision, and
# checks the content of every file required to load the decoder (not just size).
MIRRORS = {
    "paraformer-zh-streaming": (
        "funasr/paraformer-zh-streaming", "609a2e83fe06c4db306c117e908b7bccbfade6f6",
        {
            "configuration.json": "1aae0f45e3e503f52512eee4798d241611a44cc732a7a91d2e2d2f65dd9755be",
            "config.yaml": "35e6bf41f8c7eaf9a0f787af7fdc8fc5ed75fa8009ade7d3c2f3ef5bce20c648",
            "model.pt": "4fdfb48ed4471777c9a511e96a2acae17f77cac9d709cc756634622769192a64",
            "tokens.json": "2b20c2b12572d682afff84ce1c8d560f67b8b32a4c1f21567411d141ed352127",
            "am.mvn": "29b3c740a2c0cfc6b308126d31d7f265fa2be74f3bb095cd2f143ea970896ae5",
            "seg_dict": "59a2ef803a3f1648ad03a2e1480db1c1ee0c0d7dc4ef4dbd16cea33944329022",
        },
    ),
    "fun-asr-nano": (
        "FunAudioLLM/Fun-ASR-Nano-2512", "20f42c348597488bb9f5a11f1bae073b6b14a440",
        {
            "configuration.json": "b64a3a55d35bcbe2cf4d31f2d3ef25a423d3ba2ebff203298c27fa055f3c7612",
            "config.yaml": "daed38ea6484f5650fb32cbd9069b9aa13880acaf2bcb1f0bf4be2712837917c",
            "model.pt": "81fec8616083c69377f3ceef36aba3655660ee0ca69a5d4a1e9810cd340ca499",
            "multilingual.tiktoken": "747979631e813193436aabcff7c1c235d37de8097b71c563ec8b63b7a515c718",
            "Qwen3-0.6B/config.json": "660db3b73d788119c04535e48cf9be5f55bc3100841a718637ae695b442f27dd",
            "Qwen3-0.6B/generation_config.json": "2325da0f15bb848e018c5ae071b7943332e9f871d6b60e2ed22ca97d4cb993d2",
            "Qwen3-0.6B/merges.txt": "8831e4f1a044471340f7c0a83d7bd71306a5b867e95fd870f74d0c5308a904d5",
            "Qwen3-0.6B/tokenizer.json": "aeb13307a71acd8fe81861d94ad54ab689df773318809eed3cbe794b4492dae4",
            "Qwen3-0.6B/tokenizer_config.json": "d5d09f07b48c3086c508b30d1c9114bd1189145b74e982a265350c923acd8101",
            "Qwen3-0.6B/vocab.json": "ca10d7e9fb3ed18575dd1e277a2579c16d108e32f27439684afa0e10b1440910",
        },
    ),
}
MARKER = ".mc-verified-revision"


def mismatched(root, checks):
    bad = []
    for name, expected in checks.items():
        try:
            with (root / name).open("rb") as stream:
                actual = hashlib.file_digest(stream, "sha256").hexdigest()
            if actual == expected:
                continue
        except OSError:
            pass
        bad.append(name)
    return bad


def marker_valid(root, revision):
    try:
        return (root / MARKER).read_text(encoding="ascii").strip() == revision
    except (OSError, UnicodeError):
        return False


def publish_mirror(root, revision):
    tmp = root / (MARKER + ".tmp")
    tmp.write_text(revision, encoding="ascii")
    os.replace(tmp, root / MARKER)


def fetch_mirror(model, root, *, download=None):
    repo, revision, checks = MIRRORS[model]
    root = Path(root)
    root.mkdir(parents=True, exist_ok=True)
    bad = mismatched(root, checks)
    if not bad:
        print(f"Verified {len(checks)} cached official mirror files (SHA-256)", flush=True)
        publish_mirror(root, revision)
        return
    # A partial generation cannot be exposed to the decoder. Remove only the
    # app's own verification marker, never the user's ModelScope/HF cache.
    (root / MARKER).unlink(missing_ok=True)
    print(f"Downloading publisher mirror {repo} at fixed revision {revision}", flush=True)
    if download is None:
        from huggingface_hub import snapshot_download
        download = snapshot_download
    # The fixed local dir supports interrupted download reuse. Force a fresh
    # download of corrupt *existing* files so stale SDK metadata cannot accept
    # them; missing files can still use the Hub cache and resume partial blobs.
    corrupt = [name for name in bad if (root / name).is_file()]
    if corrupt:
        download(repo, revision=revision, local_dir=str(root), token=False,
                 allow_patterns=corrupt, force_download=True)
    missing = [name for name in bad if name not in corrupt]
    if missing:
        download(repo, revision=revision, local_dir=str(root), token=False,
                 allow_patterns=missing)
    print(f"Checking SHA-256 for {len(checks)} official mirror files", flush=True)
    if mismatched(root, checks):
        raise RuntimeError("Official FunASR mirror checksum mismatch")
    publish_mirror(root, revision)
    print("Official FunASR mirror checksum verification passed", flush=True)

def required_files(root, names):
    root = Path(root)
    return all((root / name).is_file() and (root / name).stat().st_size > 0 for name in names)


def prefetch(model, whisper_cache, mirror_root=None, prefer_mirror=False):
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
        checks = MIRRORS[model][2]
        if mirror_root:
            mirror_root = Path(mirror_root)
            revision = MIRRORS[model][1]
            # A previous explicit and verified mirror download is local cache,
            # not an automatic network switch. Reuse it before new traffic.
            if marker_valid(mirror_root, revision):
                if not mismatched(mirror_root, checks):
                    print("Using verified publisher mirror checkpoint cache", flush=True)
                    return
                (mirror_root / MARKER).unlink(missing_ok=True)
        try:
            local = snapshot_download(repo, revision="master", local_files_only=True)
            if required_files(local, required):
                # With an explicit mirror request, only reuse primary files
                # if their full hashes already match the requested snapshot.
                # Otherwise allow repairing a corrupt/stale primary cache by
                # installing the verified separate mirror, without deleting it.
                if not prefer_mirror or not mismatched(Path(local), checks):
                    print("Using existing ModelScope checkpoint cache", flush=True)
                    return
        except Exception:
            pass
        if mirror_root and prefer_mirror:
            fetch_mirror(model, mirror_root)
            return
        print(f"Downloading default ModelScope checkpoint {repo}", flush=True)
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
    prefetch(sys.argv[1], sys.argv[2], sys.argv[3] if len(sys.argv) > 3 else None,
             len(sys.argv) > 4 and sys.argv[4] == "mirror")
