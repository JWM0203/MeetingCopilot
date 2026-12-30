<div align="center">

# MeetingCopilot

**Real-time meeting & interview copilot for Windows and macOS**

Live transcription of the other side · first-person teleprompter answers · capture protection

<a href="https://github.com/JWM0203/MeetingCopilot/stargazers"><img src="https://img.shields.io/github/stars/JWM0203/MeetingCopilot?style=flat-square&logo=github&color=2a6df4" alt="GitHub stars"></a>
<a href="LICENSE"><img src="https://img.shields.io/badge/license-Apache%202.0-3da639?style=flat-square" alt="license"></a>
<a href="https://github.com/JWM0203/MeetingCopilot"><img src="https://img.shields.io/badge/GitHub-repo-181717?style=flat-square&logo=github" alt="GitHub repo"></a>
<a href="https://gitee.com/jwm0302/MeetingCopilot"><img src="https://img.shields.io/badge/Gitee-China%20mirror-C71D23?style=flat-square&logo=gitee" alt="Gitee mirror"></a>
<a href="https://xhslink.com/o/8Go8euGvpQv"><img src="https://img.shields.io/badge/小红书-视频效果-ff2442?style=flat-square&logo=xiaohongshu&logoColor=white" alt="小红书视频效果"></a>
<a href="https://www.xiaohongshu.com/discovery/item/6a50ddc800000000080027a6?source=webshare&xhsshare=pc_web&xsec_token=YBsteWYkixo34xXwfYeNXKL1SFbiOeg7mxQAZyq7wQIc4=&xsec_source=pc_share"><img src="https://img.shields.io/badge/小红书-开源推文-ff2442?style=flat-square&logo=xiaohongshu&logoColor=white" alt="小红书开源推文"></a>

[简体中文](README.zh-CN.md) · [Packages](#choose-a-package) · [Remote Control](#remote-control) · [Performance](#architecture-and-performance) · [Build from source](#build-the-native-app-from-source) · [Shortcuts](#record-a-keyboard-shortcut) · [macOS](#native-macos-app) · [Windows](#native-windows-app) · [Legacy downloads](#download) · [License](#license)

</div>

## Native desktop 0.3.2 · Stable

[Pair your phone](#remote-control) for microphone input and live captions. On the desktop, follow the transcript and translation on the left. Select a line to get a suggested reply on the right. Both platforms share a Rust interface. Cloud transcription runs without Electron, a browser engine or Python.

0.3.2 adds a macOS Core Audio startup compatibility fix, the top-right heart with offline author-support QR codes, and optional Beta update notices (stable only by default; download manually). All native installation packages are the same lightweight edition, with local ASR installed on demand.

[![Download the 48-second English demo of live captions, translation and suggested replies on desktop and mobile](docs/media/film-0.3.0-en.jpg)](https://github.com/JWM0203/MeetingCopilot/releases/download/native-v0.3.0/MeetingCopilot-0.3.0-en.mp4)

[English demo · 48 s · MP4 · 51.5 MB](https://github.com/JWM0203/MeetingCopilot/releases/download/native-v0.3.0/MeetingCopilot-0.3.0-en.mp4) · [中文演示](https://github.com/JWM0203/MeetingCopilot/releases/download/native-v0.3.0/MeetingCopilot-0.3.0-zh-CN.mp4) · [Desktop screenshot](docs/windows/native/meeting-en.png)

*The film and screenshot are historical 0.3.0 demonstrations of a sample meeting. Phone controls are translated for the demo. The browser in 0.3.0 uses Chinese labels.*

### Choose a package

[0.3.2 release notes](https://github.com/JWM0203/MeetingCopilot/releases/tag/native-v0.3.2) · [SHA-256 checksums](https://github.com/JWM0203/MeetingCopilot/releases/download/native-v0.3.2/SHA256SUMS.txt) · [Legacy Electron downloads](#download)

Previous versions: [0.3.0 stable](https://github.com/JWM0203/MeetingCopilot/releases/tag/native-v0.3.0) · [0.3.1 prerelease](https://github.com/JWM0203/MeetingCopilot/releases/tag/native-v0.3.1)

| Computer | Download | Checks and setup |
| --- | --- | --- |
| Windows x64 | [EXE installer](https://github.com/JWM0203/MeetingCopilot/releases/download/native-v0.3.2/MeetingCopilot-Native-0.3.2-win-x64-setup.exe) · 4.42 MiB | Creates desktop and Start menu shortcuts with the app logo. Run the installer again to restore them. |
| Windows x64 | [Portable ZIP](https://github.com/JWM0203/MeetingCopilot/releases/download/native-v0.3.2/MeetingCopilot-Native-0.3.2-win-x64.zip) · 5.87 MiB | Extract the folder and run `MeetingCopilot.exe` with its supporting files |
| Apple silicon Mac | **[DMG installer](https://github.com/JWM0203/MeetingCopilot/releases/download/native-v0.3.2/MeetingCopilot-Native-0.3.2-macos-arm64.dmg)** · 7.05 MiB · [ZIP](https://github.com/JWM0203/MeetingCopilot/releases/download/native-v0.3.2/MeetingCopilot-Native-0.3.2-macos-arm64.zip) · 6.14 MiB | Choose arm64 if **About This Mac** lists an Apple M-series chip. |
| Intel Mac | **[DMG installer](https://github.com/JWM0203/MeetingCopilot/releases/download/native-v0.3.2/MeetingCopilot-Native-0.3.2-macos-x64.dmg)** · 7.24 MiB · [ZIP](https://github.com/JWM0203/MeetingCopilot/releases/download/native-v0.3.2/MeetingCopilot-Native-0.3.2-macos-x64.zip) · 6.32 MiB | Choose x64 if **About This Mac** lists an Intel processor. |

**Install on macOS 14.2 or later.** Open the DMG and drag MeetingCopilot to **Applications**. Eject the disk image, then launch the app from **Applications**. For the ZIP, extract `MeetingCopilot.app` and drag it to **Applications**.

The 0.3.2 candidate packages passed DMG mount, copy, architecture, signature and 52-frame offline demo checks on macOS 15 ([Apple silicon](https://github.com/JWM0203/MeetingCopilot/actions/runs/52729752459/job/163205468046) · [Intel](https://github.com/JWM0203/MeetingCopilot/actions/runs/52729752459/job/163195989476)). [Windows](https://github.com/JWM0203/MeetingCopilot/actions/runs/52729818163/job/163196205616) passed installer, shortcuts and 52-frame demo checks using test-only software rendering (not shipped). The older macOS startup fix was verified at source level; this integrated package has not been retested on the older OS. Mac apps are ad hoc signed, not notarized; Windows packages are unsigned. Check SHA-256 above and build from source if blocked. Physical meeting audio, screen sharing and cross-network cloud services were outside this acceptance run.

### One-click local ASR (optional)

In **Settings → Audio → Speech recognition**, select a local model (Fun-ASR-Nano recommended; Paraformer for Chinese streaming) and click **Install and verify (allow downloads)**. The app reuses a working runtime or installs isolated Python, inference dependencies and weights, then verifies by decoding built-in speech offline. ModelScope is the default; you may explicitly choose the publisher’s official Hugging Face mirror. Cloud-only use downloads none of these components. Nano’s model files are about 2.15 GB; dependencies are extra. Reserve about 10 GB for CPU/Mac or 20 GB for Windows CUDA. Intel Macs support one-click Whisper; other local models retain manual setup. FunASR MPS on Apple silicon and official mirror CPU on Windows were tested; Windows default ModelScope verification is pending, actual CUDA and MOSS are untested. [Installation and platform guide](native/LOCAL-ASR-INSTALL.md)

### Remote Control

Use your phone as a microphone, read bilingual captions or select a line for a suggested reply. Keep the desktop app running. It manages the models and API keys. Your phone only needs a browser.

![Remote Control showing the transcript and reply side by side on a wide screen and in tabs on a phone](docs/remote-control/remote.gif)

*Two layouts of one scripted meeting. Each session pairs one browser tab. The web controls currently use Chinese.*

1. Select speech recognition in **Settings → Audio** and check translation and replies in **Models**. Pause desktop capture if you want to use your phone's microphone.
2. Open **Settings → More → Connect browser · Experimental → Internet**. Review the relay notice and click **Start internet pairing**. Scan the QR or use **Copy link**. Match the six digits on both screens before confirming on the desktop.
3. The browser starts read-only. Enable **Allow browser microphone**, **Allow questions** and **Translate new speech** as needed. Tap **网页麦克风** on the phone and grant access. Wait for **收音中**, speak, select a transcript line and tap **回答选中句** for a reply.
4. Keep the tab open after a brief outage. Restart the microphone manually once it reconnects. Select **Revoke** on the computer to end the session.

**Internet** works over mobile data or another Wi-Fi network without installing a certificate. It requires OpenSSH and a temporary third-party relay at tunnl.gg. The relay delivers the web app and sees the temporary URL and connection metadata. Only use it if you trust that service. **LAN** uses a direct connection and a trusted certificate. Get participants' consent. Cloud fees may apply. Desktop capture protection does not cover the web page.

Each pairing generates a one-use link. It expires after 5 minutes for Internet or 60 seconds for LAN. The QR and **Copy link** contain the same address, in the form `https://<temporary-host>.tunnl.gg/pair/<one-time-invite>` for Internet. Keep yours private.

<a href="docs/remote-control/README.md"><img src="docs/remote-control/guide-en.png" alt="Scan to read the Remote Control guide" width="135"></a>

This QR opens the [Remote Control guide](docs/remote-control/README.md). To pair, scan the code in your own desktop app.

### Architecture and performance

**The Windows x64 installer shrank 97.7%, from 190.53 MiB in [Electron 0.2.0-beta.2](https://github.com/JWM0203/MeetingCopilot/releases/tag/v0.2.0-beta.2) to 4.42 MiB in 0.3.2.** The native packages omit Chromium and Node.js. Optional Python environments and local model weights require additional storage.

| Component | Electron desktop | Native desktop |
| --- | --- | --- |
| Window and controls | Chromium renders React, with IPC to the main process | Rust and egui draw the workspace, settings and hints. Background workers handle slower operations. |
| Audio | Browser media capture and Web Audio | WASAPI loopback on Windows and Core Audio on Mac. The microphone runs independently with echo cancellation, noise suppression and automatic gain control. |
| Speech and replies | Electron coordinates a speech worker and local model processes | Rust handles cloud speech, translation, replies, retrieval and meetings. A Swift bridge connects macOS services. Optional local speech and embedding inference use Python. |

The historical benchmark below compares a size-optimized local Electron 0.2.0-beta.3 build with Rust 0.3.0-rc.1 before Remote Control. It does not measure 0.3.0 memory or startup time with Remote Control enabled.

| Same Windows 11 x64 PC | Electron beta.3 | Rust RC1 | Change |
| --- | ---: | ---: | ---: |
| Installer | 152.07 MiB | 3.63 MiB | 97.6% smaller |
| Unpacked app folder | 634.40 MiB | 10.68 MiB | 98.3% smaller |
| Idle processes | 5 | 1 | 4 fewer |
| Unique resident memory at idle (USS) | 155.79 MiB | 122.97 MiB | 21.1% lower |
| Private bytes at idle | 317.93 MiB | 170.03 MiB | 46.5% lower |
| Sum of process working sets at idle | 411.27 MiB | 139.25 MiB | 66.1% lower |
| Launch to visible window | 263 ms | 283 ms | 20 ms longer |

Each build ran once to warm up, then five times in alternating order. Values are medians with capture protection on, audio off and no models loaded. Summed working sets can double-count shared pages. Use USS to compare exclusive physical memory. The main gains were smaller downloads and lower idle memory. The window appeared slightly later. This test did not measure long meetings, provider latency or Mac performance. [Per-run results and method](docs/windows/native/VALIDATION.md#rc1-benchmark) · [Architecture and audio paths in Chinese](native/ARCHITECTURE.zh-CN.md)

### Build the native app from source

These commands check out the 0.3.2 tag. See [Development](#development) for the legacy Electron npm commands. Run one platform block from a new working directory. If already at the root of the same revision, skip `git clone` and `cd`. The first build downloads Rust dependencies. Quit any other native instance before launching. Cloud use requires no npm, Node.js or Python.

#### Windows x64 · PowerShell 7

Install Git, [Rustup](https://rustup.rs/) and Visual Studio 2022 Build Tools with **Desktop development with C++** and the Windows SDK. The script runs tests, builds the portable package and starts it.

```powershell
git --version
rustup toolchain install 1.95.0-x86_64-pc-windows-msvc --profile minimal
$env:RUSTUP_TOOLCHAIN = '1.95.0-x86_64-pc-windows-msvc'
rustc --version
git clone --depth 1 --branch native-v0.3.2 https://github.com/JWM0203/MeetingCopilot.git MeetingCopilot-0.3.2
cd MeetingCopilot-0.3.2
$dist = ./native/build-windows.ps1 -PortableOnly | Select-Object -Last 1
& (Join-Path $dist 'portable/MeetingCopilot.exe')
```

For later launches, run `release/native/<timestamp>/portable/MeetingCopilot.exe` and keep the adjacent `tools` folder. For an installer, install NSIS, put `makensis.exe` on PATH and run `./native/build-windows.ps1`.

#### macOS 14.2 or later · Terminal

Install [Rustup](https://rustup.rs/) and compatible Apple Command Line Tools. If the developer tools are missing, run `xcode-select --install` and finish installation first. These commands target the current Mac, compile the Swift bridge and open the resulting app.

```bash
git --version
xcrun swiftc --version
rustup toolchain install 1.95.0 --profile minimal
export RUSTUP_TOOLCHAIN=1.95.0
export MACOSX_DEPLOYMENT_TARGET=14.2
export CARGO_BUILD_JOBS=2
export RUST_MIN_STACK=33554432
git clone --depth 1 --branch native-v0.3.2 https://github.com/JWM0203/MeetingCopilot.git MeetingCopilot-0.3.2
cd MeetingCopilot-0.3.2
set -o pipefail
log=$(mktemp)
cargo test --release --locked --manifest-path native/Cargo.toml && \
  MC_OUTPUT="$PWD/release/native" bash native/build-macos.sh | tee "$log" && \
  open "$(tail -n 1 "$log")/MeetingCopilot.app"
```

For later launches, open `release/native/<build folder>/MeetingCopilot.app`. Microphone and system audio permissions are separate. See the [Mac guide](docs/macos/native/README.md) for cross-compilation and Keychain details.

**First launch.** Set up speech with your own key in **Settings → Audio → Speech recognition**. Choose a text provider in **Models** for translation and answers. Keep keys out of source code, shell commands and commits. To preview the interface, run `cargo run --locked --manifest-path native/Cargo.toml -- --demo` at the repository root. The demo uses fictional data without capturing audio or reading your settings.

### Record a keyboard shortcut

Go to **Settings → More → Shortcuts and startup**. Click the current shortcut next to **Show / hide** or **Region capture**, press your combination, then select **Save**. Press `Esc` to cancel recording or Backspace to clear a binding. Plain letters stay available for typing. Choose a different combination if the two actions conflict or the OS rejects a shortcut.

| Action | Windows default | Mac default |
| --- | --- | --- |
| Show or hide the window | `Ctrl+B` | `Ctrl+Option+B` |
| Capture a region | `Ctrl+Shift+S` | `Ctrl+Option+S` |

![Recording a global keyboard shortcut on Windows](docs/windows/native/shortcuts.gif)

[Watch shortcut recording on Mac](docs/macos/native/shortcuts.gif) · [Release notes](CHANGELOG.md)

## Native macOS app

A Swift bridge connects the menu bar, Keychain and Core Audio. If the meeting is invisible over remote desktop, stop other screen shares, click the Dock icon or menu bar waveform and choose **Disable protection and show**. **Show window** preserves protection.

![Native Mac meeting view, audio settings, shortcuts and English replies](docs/macos/native/meeting.gif)

The animation uses a fictional meeting. Toggle the shield in the toolbar to change capture protection immediately. Press `Control + Option + B` to hide or restore the window on your own desktop. **Recording and sharing apps vary. Check the receiving screen with harmless content and share only the intended window.**

Under **Settings → Audio → Inputs**, set **On start** to **System audio** to transcribe playback with the microphone off. Notifications and other apps on the same output may also be captured. **Before starting cloud transcription, check that the provider may receive that audio.** Configure Bailian in **Audio → Speech recognition** and your text service in **Models**. Use the translation icon by the live transcript for bilingual text. Click a finalized line for a suggested reply.

[Build, test and audio setup](docs/macos/native/README.md) · [中文](docs/macos/native/README.zh-CN.md)

## Native Windows app

The installer and portable client use the same native profile. Quit the running native app before switching. Electron keeps its own profile and can stay installed for rollback.

![The Rust desktop switches between transcription, focus mode, light theme and an English answer](docs/windows/native/meeting.gif)

These animations come from the Rust app's offline demo. It uses a fictional meeting, scripted answers and a rendered backdrop. It leaves the microphone, saved meetings, model services and screen capture protection off. See the [full-size window](docs/windows/native/meeting.png) or save the [interactive HTML prototype](docs/prototypes/meeting-desk/index.html) locally to explore the layout.

[HTML and native side by side](docs/windows/native/comparison.png) · [Feature audit and open items in Chinese](docs/windows/native/PARITY.zh-CN.md) · [Full-size ASR controls](docs/windows/native/speech.png)

<details>
<summary>Set up providers, check audio and resume later</summary>

![Native setup moves from plan to models, audio and review](docs/windows/native/setup.gif)

On first launch choose a plan, configure models, check audio and review your choices. Start with Bailian plus DeepSeek, MiMo, transcription only, local speech or custom settings. **Save for later** resumes at the same step on the next launch. **Settings → More** lets you run setup again.

In normal mode, **Test locally** shows input levels and active microphone processing without sending speech to ASR. Connection tests use sample requests and cloud providers may charge for them. Save to keep the latest result, timing and troubleshooting tips for each service. Copied diagnostics omit keys, request IDs and raw provider responses. Changing a service address clears its key field. When both MiMo slots use the official endpoint, you can explicitly copy the speech key into an empty text key field.

</details>

### If the transcript is blank

1. **Prefs → Audio → Speech recognition → Test speech** runs the selected recognizer on a bundled voice saying “测试” or “Test”. The result appears only in settings. No input device opens. Cloud engines receive the sample and may charge for it. Use the endpoint and key for the same Bailian workspace.
2. **Prefs → Audio → Inputs → Test locally** checks the input meters on this computer. Play meeting audio and check the system meter, then speak and check the microphone meter. If the meeting uses headphones or external speakers, select the same output device here.

**On start** defaults to **System audio**. Other apps using that output may also appear under **Them**. Choose **Mic only** for an in-person conversation or **System + mic** for both speakers. Save, then use Play or Space to start and pause. The mic icon and `M` independently toggle your voice, labeled **Me**. A cloud ASR engine receives audio from the enabled inputs.

The transcript pane reports loading, connection and signal status. Local models may require an initial download. Pausing releases the devices. Already captured words may appear later. Open Audio from the status control to diagnose a silent or failed input.

### During a meeting

1. Open the gear and choose an engine under **Audio → Speech recognition**. Audio contains input, speech and bilingual transcript settings. Models covers answers, translation and vision. For transcription alone, leave the answer model blank. Choose the inputs you need and save. Saving a new microphone while recording attempts a device switch. Restart the affected input yourself after disconnection, a capture failure or a change of ASR route.
2. Select an utterance or drag across lines to ask about a passage. The answer starts with a short lead. Choose **Full** for the rest. Press `F` to focus, `T` to translate or `/` to ask a follow-up. You can cancel a response during generation.
3. Use the plus button to add a résumé or job description, or ask about a screen region. **Files** lets you select a library folder and narrow its scope for this meeting. Use the meeting menu to switch, rename, export, delete or undo deletion.
4. The **shield between opacity and the gear** stays visible. A check means Windows reports protection on, a slash means off and a question mark means unconfirmed. Click once to toggle and remember your choice immediately. **Settings → More** reflects the same state. Canceling other edits leaves this choice in effect. **Turning protection off can expose the window immediately.**
5. Drag the settings header or the exposed part of the main panel to move the whole window. Click the exposed area to return to the meeting. Right-click the system tray icon for a compact [four-item menu](docs/windows/native/tray-en.png) beside the pointer. Show or hide the main window, open Settings or Audio, or quit. Press Esc or click outside to dismiss the menu. The main window stays hidden if you hid it. Left-click to restore the app.
6. Use **Settings → More → Feedback** for GitHub Issues or the RedNote project post. The app only opens the link. Remove credentials and meeting content before posting.
7. In **Settings → More → [Software updates](docs/windows/native/updates-en.png)**, select **Check for updates** to query GitHub. To check once per launch, turn on **Check on startup** and save. This option defaults to off. A dot beside the gear indicates a newer compatible native build for Windows or macOS. **Include Beta releases** is off by default; enable it to see clearly labeled prerelease offers. Choose **View release** to download it yourself. The app never installs or restarts automatically. The check requests public release metadata without sending keys, audio or meeting history.

**Translation and answers.** Configure a text provider under Models. Hover over a line and click its translation icon, or press `T` to translate the latest and subsequent lines. Chinese goes to English and English goes to Simplified Chinese. Mixed speech follows the main language of the sentence. Duplicate translations from older sessions are hidden. Click the translation icon to retry a line. Click the original line to request an answer. Translation disables thinking on supported official DeepSeek and MiMo models. Answers keep their usual reasoning settings. See [a packaged run with sample sentences in both languages](docs/windows/native/translation.png).

**Switch the current answer.** Click `EN` or `ZH` below the answer. On first use, only the current reply goes to the text model for translation. The original remains available and switching back uses the saved version. The choice also sets the language for future answers. Copy and export use the displayed version.

**Microphone processing** starts with capture. Echo cancellation uses a local reference from the selected output device even when system transcription is off. It uses the Windows default if no output was selected. The reference is kept out of the recognition stream. Noise reduction and adaptive digital gain affect the microphone only and leave system volume unchanged. If the reference is unavailable, **Settings → Audio** shows the two remaining effects. Reopen the microphone after restoring the device.

**Share only the document window you intend to show.** In our same-PC test the recipient saw only the chosen document. Directly sharing MeetingCopilot briefly exposed the background before the image went black. System dialogs, input methods, tray items and other apps’ overlays may appear separately. Check the recipient’s view and a recording with harmless content before a meeting.

`Ctrl+B` controls visibility. The toolbar, settings and hover hints share a single window. The separate tray menu applies capture protection before it becomes visible. These frames come from a desktop share between two browsers on one Windows PC. The left frame shows protection disabled. The right frame shows it enabled. The blue backdrop and moving white marker verify that video is updating.

![Receiver view with the ASR menu visible on the left and just the test backdrop on the right](docs/windows/native/share-check.png)

<details>
<summary>Watch opacity and theme changes</summary>

![Adjusting the panel opacity and theme in the native app](docs/windows/native/appearance.gif)

[Click the percentage](docs/windows/native/quick-appearance.png) to adjust opacity, switch background blur or pick Clear (15%), Default (55%), Dense (80%) or Solid (100%). Text stays opaque. Solid suspends blur until the panel is translucent again. The three demo scenes simulate different backgrounds. Normal use shows your windows through the panel with blur where supported by Windows. Settings also include system theme, type size and UI language.

</details>

### Local and cloud speech recognition

![The four speech recognition options in Audio and the library](docs/windows/native/models.gif)

| Route | Model or provider | Requirements |
|---|---|---|
| Local realtime | Fun-ASR-Nano, streaming Chinese Paraformer, experimental MOSS-Transcribe-Diarize | One-click install and verification on Windows x64 and Apple silicon; manual runtime on Intel Mac |
| Local Whisper | large-v3-turbo by default, or an existing directory via `MC_WHISPER_MODEL` | One-click install and verification on all three platforms; CPU fallback |
| Cloud realtime | DashScope fun-asr-realtime, paraformer-realtime-v2 or compatible service | WebSocket endpoint and a dedicated key |
| Cloud segments | MiMo mimo-v2.5-asr or compatible service | HTTPS endpoint and a dedicated key for audio segments |

Rust handles the UI, WASAPI inputs, network requests, sessions, retrieval and Windows integration. Cloud use needs no Python, Electron, Node.js or WebView. Python is used for optional local inference. Whisper now uses faster-whisper and requires compatible weights in addition to any old ONNX cache. Keyword retrieval is built in, with optional local E5 embeddings.

With local transcription selected, answers, translation, memory summaries, prompt warming, screenshots and retrieved excerpts can still send content to configured providers. Connection tests may incur charges. Windows DPAPI protects settings and the search index. The local `sessions.json` file contains readable transcripts, imported material and summaries. TXT export includes the meeting name, transcript, translations and Q&A.

### Import meetings or roll back

The native profile lives under `%APPDATA%\MeetingCopilotNative`. Choose **Settings → Files → Import a sessions.json copy**, then select the old client's sessions file. Re-enter keys and select the library folder and meeting scope again. To roll back, quit the native client and launch the existing one. New conversations do not sync between profiles.

See the [validation record and model setup](docs/windows/native/VALIDATION.md) and [architecture comparison in Chinese](native/ARCHITECTURE.zh-CN.md). Local tests covered physical speaker leakage, same-PC WebRTC sharing and a separate desktop recording. Short live samples passed with Bailian for speech, DeepSeek for translation and answers, and MiMo for vision. Cross-device meetings, sustained dual-input capture and live MiMo segment transcription still need validation.

## Electron 0.2.0-beta.2 — released November 2, 2026

- **Added:** optional multi-document RAG with per-session document scope (OFF by default), session-deletion undo and TXT export.
- **Improved:** neutral light/dark glass UI, panel-only transparency with readable text, directly visible Translate/Answer controls and in-window hover hints.
- **Fixed:** stale selection popups on session changes/clearing, popup clipping at window edges, recovered ASR warnings, audio start/stop cleanup, cross-session async results and provider compatibility. RAG integration includes index integrity, per-file error isolation, scope-before-ranking, worker recovery and real outside-root symlink regression coverage.
- **Changed:** capture-protection preferences apply on the next launch; current state is shown separately. New/missing preferences default to ON; explicit OFF choices are preserved.

[0.2.0-beta.2 is available as a prerelease](https://github.com/JWM0203/MeetingCopilot/releases/tag/v0.2.0-beta.2), with unsigned Windows x64 installer and portable builds plus SHA256 checksums. No macOS installer is provided. See the [bilingual changelog](CHANGELOG.md) for changes, contribution attribution and limitations, and [UI details](docs/user/UI_UPDATE.md).

## Contributor acknowledgments

Thanks to [@Lupine666](https://github.com/Lupine666) for the local multi-document RAG, index management, per-session scope and answer references contributed in [PR #3](https://github.com/JWM0203/MeetingCopilot/pull/3). This release is based on that contribution with review, fixes and integration, not a direct merge of the original PR. Thanks also to [@rcdfrd](https://github.com/rcdfrd) for the DeepSeek thinking-control and model-migration compatibility fixes proposed in [PR #4](https://github.com/JWM0203/MeetingCopilot/pull/4), which informed this update; that PR was not directly merged.

## The released Electron client still applies protection changes on next launch

Capture protection defaults to **ON for new profiles or a missing preference**; an existing explicit OFF choice is preserved. The toolbar separates **current runtime state** from **next-launch preference**. Changing the preference only saves it: it does not change protection now, restart the app, or rebuild the window. After saving, finish your current work, choose **Quit** (not Hide/minimize to tray), then reopen the app to apply it. Until then, the current state is unchanged.

Protection is best-effort, not guaranteed invisibility. Confirm the current state and test your actual sharing/recording app with harmless content before sharing sensitive notes. See [update details and verification limits](docs/user/FEEDBACK_FIXES.md).

## Download

> The downloads, setup, features and development instructions below cover the legacy Electron client. See [native packages](#choose-a-package) for the new client.

**Just want to use it?** Download the installer — no Node.js, no Python, no commands.
**Want to hack on it?** Skip to [Development](#development) and run from source.

**[⬇ Download 0.2.0-beta.2 (prerelease)](https://github.com/JWM0203/MeetingCopilot/releases/tag/v0.2.0-beta.2)**

| File | Type | Best for |
|---|---|---|
| `MeetingCopilot-<version>-win-x64.exe` | Installer (NSIS, per-user) | Normal use — Start-menu and desktop shortcuts, upgrades in place |
| `MeetingCopilot-<version>-win-x64-portable.exe` | Portable | Not installing anything; note that settings still live in `%APPDATA%` |

**Requirements:** Windows 10 / 11 (x64), no administrator rights, plus your own API key(s) — MeetingCopilot is bring-your-own-key and collects no fee.

> ⚠️ **This beta is not code-signed yet**, so Windows SmartScreen will warn you. Confirm the file came from the official release page, then *More info → Run anyway*. Each `.exe` ships a matching `.exe.sha256` with the hash CI computed — verify it with `Get-FileHash .\MeetingCopilot-<version>-win-x64.exe -Algorithm SHA256`.

> 🍎 **macOS:** no packaged build in this release. macOS is supported when run from source — see [INSTALL_MACOS.en.md](docs/user/INSTALL_MACOS.en.md).

**User guides:** [Quick start](docs/user/QUICK_START.en.md) · [API keys](docs/user/API_KEYS.en.md) · [Troubleshooting](docs/user/TROUBLESHOOTING.en.md) · [Windows install & data locations](docs/user/INSTALL_WINDOWS.en.md)

---

![Live demo: real-time transcription + auto answer](docs/demo.gif)

*Real capture, no mockup: the interviewer's voice is transcribed while they are still speaking (left, live gray subtitle), and a read-aloud answer grounded in your resume streams in automatically (right).*

### 🎬 3-minute real-world walkthrough

[![Watch the demo video](docs/video-poster.jpg)](docs/MeetingCopilot-demo.mp4)

*Click to watch (with sound): using an English podcast and a Chinese vlog as the "other side" — live transcription of both languages, inline translation, auto answers in Chinese and English, 0.94 s end-to-end latency on screen.*

## 5-minute setup

The first launch opens a setup wizard — a normal, screen-shareable window, so someone can walk you through it remotely. Five steps:

1. **Welcome** — what bring-your-own-key means, what an API key is, and exactly what leaves your machine. Pick 中文 / English here; that becomes the app's language.
2. **Plan** — *Low latency* (Alibaba Cloud realtime ASR + DeepSeek answers, 2 keys), *Minimal* (MiMo for both, 1 key, Beta), *Transcription only* (1 key), or *Advanced / local* (change nothing, configure it yourself).
3. **Services** — the provider tutorial is inline: open the key page, paste, "Save and test connection". Keys are encrypted with the OS credential store before they touch disk.
4. **Connection test** — a live level meter proves the app can hear your computer, plus the optional microphone channel and a checklist of what is still missing.
5. **Done** — the whole plan is written as one settings update and the main window opens.

![Setup wizard, step 2: choosing a plan](docs/setup-wizard-en.png)

*Step 2 "Plan": each card states plainly how many platforms you have to sign up for and how many keys it needs; "Low latency" is preselected. Local backends stay out of the way behind the "Advanced setup and local modes" link.*

![Setup wizard, step 3: pasting the API keys](docs/setup-keys-en.png)

*Step 3 "Services": one card per service, with the official key page, the official docs and a step-by-step guide right inside it — no hunting through a browser. Paste, press "Save and test connection", and the key is encrypted by the OS credential store before it touches disk.*

Then: play some speech, hit **▶ Start**, click **⚡Ans** on any line. Full walkthrough in [QUICK_START.en.md](docs/user/QUICK_START.en.md).

You can reopen the wizard any time from *⚙ Settings → Run the setup wizard again*, and the in-app **Help & guides** (tray menu or Settings) has the same content offline.

![settings panel, English UI](docs/settings-en.png)

## Features

- 🎧 **Hears the other side directly — no meeting bot.** Windows captures system loopback audio. macOS uses a selectable audio input (choose a virtual device such as BlackHole for meeting/system audio). An independent microphone channel transcribes your own voice separately.
- ⚡ **Four switchable ASR backend families** — local sidecars (FunASR by default; experimental MOSS-Transcribe 0.9B), local Whisper turbo (offline fallback, DirectML GPU), Alibaba Cloud `fun-asr-realtime`, and MiMo per-segment. FunASR provides live partials; MOSS emits a finalized utterance after a pause.
- 🌍 **Bilingual (zh / en) out of the box** — the ASR detects Chinese↔English switches automatically mid-meeting, with no settings to touch; one click on the answer-language toggle (`A:EN`) and the teleprompter output flips to English too. Built for English interviews and code-switching conversations.
- 🌐 **Fully English or Chinese interface** — every label, tooltip, dialog and status message is available in both languages. Switch under *Settings → Appearance → UI Language*; first launch follows your OS language automatically. UI language and answer language are independent, so you can run an English UI while reading Chinese answers, or vice versa.
- 🧠 **First-person teleprompter answers** — bring your own key, any OpenAI-compatible LLM (DeepSeek recommended). Answers are written to be read aloud verbatim: conclusion first, then 2-3 short points; STAR for behavioral questions; idea → key points → complexity for technical ones. Never invents experience beyond your resume.
- 📄 **Per-session resume + JD slots** — import `.md/.txt/.docx/.pdf`; parsing happens locally; material included in an answer request is sent to your configured model provider. Question-type detection (behavioral / technical / smalltalk) appends a zero-latency answering hint.
- 🔁 **Rolling interview memo** — a structured summary (questions asked / facts you claimed / interviewer focus) updates asynchronously after each answer, so a 60-minute interview stays self-consistent while per-request tokens stay flat.
- 🚀 **Prefix-cache prewarm** — pressing ▶ fires a 1-token request that pre-builds the LLM provider's KV prefix cache, so the first real answer prefills from cache (verified via DeepSeek `prompt_cache_hit_tokens`); kept warm automatically during capture.
- 🖼️ **Region-screenshot Q&A** — drag-select a screen region and ask your configured vision model about it. Capture protection is best-effort: a known one-frame/taskbar exposure around region selection remains a limitation; test the actual recording route before use.
- 🥷 **Capture protection** — next-launch content-protection preference plus a global hide/show hotkey; the preference does not toggle protection during the current run. Windows excludes the window from supported captures; macOS cannot guarantee invisibility against modern ScreenCaptureKit clients.
- 🩺 **Connection tests, service status and local diagnostics** — one click tells you whether a key, the network or the account is at fault (14 normalized error codes), and the diagnostics report is built locally with no keys, transcripts or resume text in it.
- 🔔 **System tray** — show/hide, start/stop transcription, new session, settings, service status, help and quit, all without a taskbar button. Optional start-at-login, off by default.
- 🌗 **Dark / light / follow-system themes**, 3-step answer font size, latency HUD, inline translation, multi-session with fully isolated transcript + chat + material per meeting.

| Dark | Light |
|---|---|
| ![dark theme, English UI](docs/main-dark-en.png) | ![light theme, English UI](docs/main-light-en.png) |

### One click between the English and Chinese UI

![Switching the UI language from Chinese to English](docs/language-switch.gif)

*Settings → Appearance → UI Language: the whole interface — title bar, panels, tooltips, dialogs — flips instantly. The screenshots above show the English UI; the Chinese one is in [README.zh-CN.md](README.zh-CN.md).*

### Bilingual in one session

![Bilingual demo: automatic zh/en switching](docs/demo-bilingual.gif)

*A Chinese question, then an English one — same session, nothing reconfigured. The local ASR picks up the language switch automatically (both at ~1.6 s), and after one click on `答:EN` the answer streams out in English, still grounded in the same resume.*

![bilingual answer](docs/bilingual.png)

## ASR Backends

| Backend | Latency | Cost | Privacy | Notes |
|---|---|---|---|---|
| Aliyun `fun-asr-realtime` *(recommended for packaged users)* | best | pay-per-use | cloud | word-by-word streaming, server-side punctuation, nothing to install |
| MiMo per-segment | ~1 s/seg | pay-per-use | cloud | simple per-utterance cloud ASR; one key can also serve the answers |
| **Local FunASR streaming** *(default when running from source)* | ~1.2–1.8 s | free | ✅ fully local | `Fun-ASR-Nano` (zh+en, punctuation) or `paraformer` true streaming (zh-only, snappier subtitles) |
| MOSS-Transcribe-Diarize 0.9B *(experimental)* | finalized after a pause | free | ✅ fully local | 50+ languages, hotwords, long-form diarization; live mode consumes transcript text only |
| Local Whisper turbo | ~2 s on supported Windows GPUs | free | ✅ fully local | DirectML on Windows; CPU fallback elsewhere |

**Which one should you pick?** If you installed the packaged build, use a **cloud** backend: it needs one API key and nothing else. The **local** backends are an advanced option — free and fully private, but you have to bring your own Python environment and let the model weights download, and the installer ships neither.

## Local ASR & advanced setup

### Requirements per backend

| Component | Requirement |
|---|---|
| OS | Windows 10 / 11, or Apple-silicon macOS 14+ |
| Cloud ASR *(recommended)* | Alibaba Cloud DashScope API key, or a MiMo key |
| LLM | Any OpenAI-compatible API key — DeepSeek recommended (fast, cheap, prefix caching) |
| Local streaming ASR | Python 3.10/3.11 with `funasr` + `torch`; CUDA, Apple MPS, or CPU fallback |
| Experimental MOSS ASR | isolated Python 3.12 env; NVIDIA CUDA BF16 first, automatic CPU fallback |
| Local Whisper *(offline fallback)* | `whisper-large-v3-turbo` ONNX weights; DirectML on Windows, CPU elsewhere |
| Running from source | Node.js ≥ 20 and npm |

Audio capture, Python setup, stealth behavior and hotkeys differ per platform — each OS has its own guide:

| Platform | Audio capture | Stealth | Guide |
|---|---|---|---|
| 🪟 **Windows 10 / 11** | system loopback — zero config | window excluded from captures | **[docs/windows/SETUP.md](docs/windows/SETUP.md)** |
| 🍎 **macOS 14+ (Apple silicon)** | input device + [BlackHole](https://github.com/ExistentialAudio/BlackHole) routing | best-effort (ScreenCaptureKit may capture) | **[docs/macos/SETUP.md](docs/macos/SETUP.md)** |

### Local streaming FunASR

One-time Python environment, then the app **auto-spawns and reaps** the sidecar
(`tools/funasr_stream_server.py`, `ws://127.0.0.1:10097`) — selecting the preset
in Settings is all you do. The selected model downloads automatically from
ModelScope on first run (~880 MB for paraformer, ~1.7 GB for Nano). `--device
auto` picks CUDA / Apple MPS / CPU with automatic CPU fallback.

- **Windows** (conda env, NVIDIA GPU): see [docs/windows/SETUP.md](docs/windows/SETUP.md#local-streaming-funasr-default-asr-backend)
- **macOS** (project `.venv`, Apple MPS): see [docs/macos/SETUP.md](docs/macos/SETUP.md#local-streaming-funasr-default-asr-backend)

If your Python lives elsewhere, set `MC_FUNASR_PYTHON` to its full path.

### MOSS-Transcribe-Diarize 0.9B (experimental)

MOSS is a one-shot generative model, not native streaming ASR. MeetingCopilot invokes the isolated `tools/moss_asr_server.py` sidecar after an utterance ends instead of repeatedly decoding a growing buffer. CUDA BF16 is attempted first and initialization failures fall back to CPU; the existing FunASR environment and default remain unchanged.

- **Windows:** see [docs/windows/SETUP.md](docs/windows/SETUP.md#experimental-moss-transcribe-diarize-09b)
- Custom interpreter: set `MC_MOSS_PYTHON`; force a device with `MC_MOSS_DEVICE=cuda:0` or `cpu`.

### Local Whisper turbo

Place [`onnx-community/whisper-large-v3-turbo-ONNX`](https://huggingface.co/onnx-community/whisper-large-v3-turbo-ONNX) under `<userData>/models/onnx-community/whisper-large-v3-turbo-ONNX/` — `%APPDATA%/MeetingCopilot/` on Windows, `~/Library/Application Support/MeetingCopilot/` on macOS (`encoder_model_fp16.onnx`, `decoder_model_merged_quantized.onnx`, plus config/tokenizer files). The encoder uses DirectML on Windows and CPU elsewhere.

### Cloud endpoints

- **Aliyun DashScope**: endpoint `wss://dashscope.aliyuncs.com/api-ws/v1/inference`, model `fun-asr-realtime` or `paraformer-realtime-v2`.
- **MiMo**: `https://api.xiaomimimo.com/v1`, model `mimo-v2.5-asr`.

## Privacy

- API keys are encrypted at rest with Electron `safeStorage` (Windows DPAPI / macOS Keychain) and never reach the renderer process.
- All data (settings / sessions / materials) lives under Electron's per-user `userData` directory (`%APPDATA%/MeetingCopilot/` on Windows and `~/Library/Application Support/MeetingCopilot/` on macOS). No telemetry, no accounts, no server.
- With the local ASR backends, audio never leaves your machine; with BYOK LLMs, transcripts go only to the provider you configured.
- The diagnostics report is built locally and contains no keys, transcripts or resume text — it is safe to paste into a public issue.

## Development

The npm commands below target the legacy Electron app. For Rust, follow [Build the native app from source](#build-the-native-app-from-source).

```bash
git clone https://github.com/JWM0203/MeetingCopilot.git
cd MeetingCopilot
npm install        # postinstall applies patches/ (transformers.js patch — do not remove)
npm run build      # builds main + preload + renderer into out/
npm start          # cross-platform; Windows can also use start.bat
```

Running from source starts the same first-run wizard as the packaged build. Set `MC_DEV_DEFAULT_LOCAL_ASR=1` to skip it and go straight to the overlay with the local FunASR defaults.

```bash
npm test            # unit tests (prompt building / VAD / stores / doc parsing / ASR protocol / tray / links)
npm run typecheck   # dual tsconfig (main + renderer)
npm run dev         # vite HMR dev mode
npm run verify      # typecheck + tests + build, the pre-commit gate
npm run dist:dir    # unpacked build into release/win-unpacked
npm run dist:win    # nsis + portable installers
npm run smoke:packaged        # boots the packaged exe and asserts both startup paths
node tools/rt-asr-smoke.mjs   # streaming-ASR protocol smoke (set MC_RT_URL / MC_RT_KEY)
```

Platform setup for developers (python envs, audio routing, stealth): [docs/windows/SETUP.md](docs/windows/SETUP.md) · [docs/macos/SETUP.md](docs/macos/SETUP.md).

> 🇨🇳 If npm / Electron downloads are slow in China, create a `.npmrc` containing
> `registry=https://registry.npmmirror.com` and
> `electron_mirror=https://npmmirror.com/mirrors/electron/`.

Architecture in one line: Electron main process (window / stealth / tray / IPC / LLM routing / ASR host) → ASR engines inside a **utilityProcess** (never the main process — DirectML inference wedges there) → React renderer (transcript pane + answer session pane); all state lives in plain JSON files, never DOM storage.

## Disclaimer

This tool is intended for personal learning and assistive use. Whether and how real-time assistance may be used in meetings or interviews depends on your local laws and the policies of the other party — you are solely responsible for how you use this software.

## License

**[Apache License 2.0](LICENSE)** — free to use, modify and redistribute, including commercially, under the terms of the license.

## 支持作者

开源不易，好用可以请作者喝杯奶茶！

| 支付宝（Alipay） | 微信支付（WeChat Pay） |
| :---: | :---: |
| <img src="docs/media/author-support-qr.jpg" alt="支付宝打赏二维码" width="200"> | <img src="docs/media/author-support-wechat-qr.jpg" alt="微信支付打赏二维码" width="200"> |
