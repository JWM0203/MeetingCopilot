# Native cloud model providers / 云端模型接入

The settings use provider presets as editable examples, not a provider allowlist. Existing configurations retain their previous protocols. No local ASR settings or model downloads are changed.

| Capability / 功能 | Default wire protocol / 接口 | Examples / 示例 |
|---|---|---|
| Text and translation / 文本和翻译 | OpenAI Chat Completions | DeepSeek, MiMo, Qwen Flash/Plus, OpenAI GPT-6 Luna, Gemini Helium, SiliconFlow DeepSeek |
| Screenshots / 视觉 | OpenAI Chat Completions with an image data URL | MiMo Flash, Gemini 3.5 Flash-Lite/Helium, Qwen3 VL Plus, OpenAI GPT-6 Luna |
| Cloud segmented ASR / 云端分段 | Chat Completions input audio (existing MiMo); OpenAI Audio Transcriptions (multipart WAV) | MiMo ASR, OpenAI Transcribe, Groq Whisper, SiliconFlow SenseVoice |
| Cloud realtime ASR / 云端流式 | DashScope WebSocket (existing); OpenAI Realtime transcription WebSocket | Fun-ASR, Paraformer, OpenAI Live Transcribe |

Select a role, select a preset or Custom, supply the provider's key, then run the sample. The help section displays the corresponding endpoint and model ID and official docs. A different host/URL clears the existing key. Cloud sample tests use bundled synthetic/example audio or image, not your microphone or screen. Provider charges may apply.

- Qwen / 千问北京地域: `https://dashscope.aliyuncs.com/compatible-mode/v1`, `qwen-flash` / `qwen-plus` or vision `qwen3-vl-plus`. Use a matching regional key or replace URL with your own regional workspace URL. [Alibaba docs](https://help.aliyun.com/zh/model-studio/compatibility-of-openai-with-dashscope), [vision docs](https://help.aliyun.com/zh/model-studio/qwen-vl-compatible-with-openai).
- [OpenAI Chat Completions](https://developers.openai.com/api/reference/resources/chat/subresources/completions/methods/create), [file transcription](https://developers.openai.com/api/docs/guides/speech-to-text), [Realtime transcription](https://developers.openai.com/api/docs/guides/realtime-transcription). OpenAI API keys/billing are separate from ChatGPT.
- [Gemini OpenAI compatibility](https://ai.google.dev/gemini-api/docs/openai): vision presets use `gemini-3.5-flash-lite` or `gemini-helium`. Google [deprecated the 2.5 Flash ID](https://aistudio.google.com/docs/deprecations#gemini-2.5-flash-deprecated-models) on December 1, 2026 and redirects it to 3.5 Flash-Lite. Saved custom IDs and keys are not changed automatically; review the current provider pricing and select the new preset if desired.
- [SiliconFlow Chat Completions](https://docs.siliconflow.cn/docs/api/chat-completions-post), [audio transcriptions](https://docs.siliconflow.cn/docs/api/audio-transcriptions-post)
- [Groq speech to text](https://console.groq.com/docs/speech-to-text)
- [DashScope real-time ASR](https://help.aliyun.com/zh/model-studio/fun-asr-realtime-websocket-api)

The program accepts a Base URL or a complete matching HTTP endpoint, not arbitrary API protocols. For realtime enter the complete WSS URL including required query parameters. A provider described as OpenAI-compatible may support only certain modalities, options, or event schemas. Custom audio requests send required fields only unless a documented provider language field is recognized; otherwise the provider chooses the language. No automatic paid retry or cross-provider fallback. Only official DeepSeek and MiMo preset families retain the bounded automatic prefix warming; generic models use minimal Chat Completions fields.

## Acceptance / 验收

Mock servers check protocol, multipart WAV, 16→24 kHz resampling, deltas and final transcription, and prevent mismatched item completion. Text/vision requests test the actual role. A mock pass does not verify individual commercial-provider availability, billing, credentials, or live audio quality. Windows and macOS native package gates must pass before release; do not merge or release solely on mocked protocol checks.
