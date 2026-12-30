# Optional local ASR installation

The Native installer remains lightweight. Python, inference packages and model weights are not bundled. Users who only use cloud recognition do not download any local components.

## User workflow
1. Open Settings → Recognition, select Local realtime (Fun-ASR-Nano, Chinese Paraformer or experimental MOSS) or Local Whisper.
2. Click **Install and verify (allow downloads)**. No paid API is called and no microphone or meeting data is used. Download requirements depend on the model and platform; reserve approximately 15 GB free disk and several GB of data.
3. The app checks previously selected or discovered interpreters by locally decoding its bundled Chinese sample. It installs a separate per-user Python only if needed. A previously verified managed FunASR runtime can serve both Nano and Paraformer. Retry can reuse model caches; no administrator privileges, global PATH changes or modification of existing Python installations.
4. The app first verifies the download and then performs local offline speech decoding through its real sidecar. Successful download alone is not sufficient. Use the verified runtime and save the settings. The manual interpreter textbox remains available for advanced users.
5. Cancellation kills the installer subprocess tree. Failed generations are removed; existing models and partially cached checkpoint files remain reusable. The application log is in its own data folder at `asr-runtime-v1/logs/last-install.log`. Keep this log private before sharing it (it may contain local paths).

## Supported installation targets

| Target | Whisper large-v3-turbo | FunASR Nano / Paraformer | Experimental MOSS |
| --- | --- | --- | --- |
| Windows x64 | Automatic; CPU INT8 fallback | Automatic; CUDA 12.8 PyTorch when suitable driver detected, or CPU | Automatic; CUDA/CPU |
| Apple silicon macOS | Automatic; CPU INT8 | Automatic; native ARM64 Python and CPU supported by sidecar | Automatic; CPU |
| Intel macOS | Automatic; CPU INT8 | Manual/existing runtime only | Manual/existing runtime only |

These describe the implemented installation paths, not a claim that every model/hardware combination has already passed physical-device testing. The pinned MOSS upstream project explicitly supports Python ≥3.10; its PyAV 16.0.1, librosa 0.11.0, NumPy/Numba, tokenizers and PyTorch dependencies have compatible CPython 3.11 wheels on Windows x64 and Apple Silicon. Newer PyAV/librosa versions may require 3.12/3.13, so the installer intentionally pins the compatible versions. This package metadata check is not a real model execution result. Intel macOS is intentionally excluded from automatic PyTorch setup because the pinned 2.11.0 wheel is not provided for that architecture. On macOS, CUDA is not available. Windows CUDA fallback depends on the driver, model and memory; if the GPU packages cannot be installed, retry with "CPU packages for new runtime". This installs CPU rather than CUDA PyTorch packages for a new Windows runtime; a pre-existing verified environment may still use GPU. Whisper can fall back to CPU when CUDA/cuDNN is unavailable. ModelScope and Hugging Face connectivity is required for initial downloads; manual paths continue to work independently.

## Developer verification

A native package can exercise the same worker headlessly in a new disposable app data directory. Set `MC_NATIVE_HOME` to a new directory and optionally `HF_HOME` and `MODELSCOPE_CACHE` under it. Invoke the packaged executable with:

```
--install-local-asr-test paraformer-zh-streaming --allow-downloads --cpu-only
```

This is an explicit real download, not a mock. On success, a receipt is recorded under `asr-runtime-v1/ready/<model>/`; read its generation ID and locate the interpreter in the corresponding runtime directory. Repeat through the actual native binary:

```
--verify-local-asr paraformer-zh-streaming /path/to/python
```

The verifier uses an owned new local sidecar, disables model fetching, and requires a finalized transcript from the bundled audio. It does not measure model accuracy, speaker diarization, live microphones, multi-hour stability, or GPU performance. Existing no-network unit tests cover route restrictions, cancellation before process launch, and incomplete cache repair. The initial CI branch performs cold installation and a second offline decode on Windows x64, Apple Silicon and Intel Mac (Intel uses Whisper). No release is published until those gates are evaluated.

# 中文说明

　　轻量安装包不再携带 Python、模型权重或推理依赖。只使用云端 ASR 的用户无需下载额外内容。打开设置，选择本地识别模型，点击「同意下载并安装／验证」，程序会检查已有环境、补装所需依赖与权重，并使用内置语音通过真实的本地识别链路离线试转写。成功后选择该环境并保存，既有会话、配置和手动 Python 设置不会被安装器覆盖。
　　Windows x64 和苹果芯片 Mac 支持自动安装所列模型，Intel Mac 自动安装仅支持 Whisper，其他模型保留手动环境测试。GPU 不支持或显存不足时可退回 CPU；需要注意首次下载的网络流量、磁盘空间及驱动兼容性。安装支持取消和重试，原有的模型缓存会被优先复用。安装并通过试转写不代表已验证实际会议的识别质量。
