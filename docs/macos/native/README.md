# Native macOS preview

This local preview of MeetingCopilot can run alongside the existing Electron app. The native client opens a setup wizard and uses its own settings and meeting directory. The bundle includes no API keys, Python runtime or model weights.

![Mac meeting view, speech recognition settings and language switch](meeting.gif)

The Mac app rendered this animation using fictional dialogue, scripted answers and a built-in backdrop. It demonstrates the layout and controls.

## First run

1. Open MeetingCopilot.app and select devices under **Settings → Audio → Input devices**. System audio comes from the selected playback device. Your voice comes from the selected microphone. Restart the input after switching the default headset.
2. Play a short clip and speak to check the two meters. macOS may ask separately for microphone and system audio access. Echo cancellation also uses playback as a reference. Check **Microphone** and **Screen & System Audio Recording** in **System Settings → Privacy & Security**. Start the meters again after granting access. Reopen the app if macOS requests it.
3. Choose streaming or segmented transcription in **Audio → Speech recognition**. Both support cloud and local options. For cloud services, enter the provider key. For local recognition, install the chosen model dependencies and enter the absolute path to the Python interpreter. Try the bundled speech sample before starting live capture. A cloud test sends the sample to the selected service and may incur charges.
4. Configure text answers, translation and vision in **Models**. The app does not copy keys or meetings from Windows. Startup update checks are off by default. Checks look for native packages matching the current Mac architecture.
5. Use the menu bar waveform to show or hide the window, open settings or audio, or quit. The default global shortcuts are `Control + Option + B` for visibility and `Control + Option + S` for area selection. Press `Command + ,` in the app for settings.

## Sharing and storage

The eye icon hides the whole window, including your own view. A visible Mac window may appear in recordings and screen shares. Share only the intended window and check the receiver’s view. See Apple’s [window sharing note](https://developer.apple.com/documentation/appkit/nswindow/sharingtype-swift.enum/none) and [system audio permission guide](https://developer.apple.com/documentation/coreaudio/capturing-system-audio-with-core-audio-taps).

Data lives in `~/Library/Application Support/MeetingCopilotNative/`. The settings and document index use AES-GCM with a key in the login Keychain. Meeting history is stored locally in plain text in `sessions.json`. Keep this directory private.

## Build locally

Use macOS 14.2 or later, Apple Command Line Tools with a compatible SDK and Rust. The tested Intel machine ran macOS 15.4 with SDK 15.5 and Rust 1.95.0. From the repository root, run the following commands.

```bash
cd native
export MACOSX_DEPLOYMENT_TARGET=14.2
cargo test -j 2 --release --locked
bash build-macos.sh
```

Each build writes an app for the current architecture, a ZIP and its SHA-256 into a new directory under `release/native/`. Run `codesign --verify --deep --strict MeetingCopilot.app` in that directory to verify the local build. This preview is ad hoc signed. Developer ID signing and Apple notarization are pending. If macOS blocks a downloaded copy, build locally and leave platform protections enabled.

## Reproduce the interface checks

From `native` in an interactive Mac login, run the following commands. The test briefly creates an empty window and a menu bar item without reading meetings or device audio. Appending the test to the bridge gives it access to the private view and menu state.

```bash
work="$(mktemp -d)"
cat macos/Bridge.swift tests/mac-surface.swift > "$work/main.swift"
xcrun swiftc -swift-version 5 -target "$(uname -m)-apple-macosx14.2" "$work/main.swift" macos/Audio.swift -o "$work/test-ui"
"$work/test-ui"
```

For an app in the user Applications folder, run `open -n -W ~/Applications/MeetingCopilot.app --args --demo --record "$work/frames"` to save 41 offline interface frames. Use the Audio page for real device checks. When using remote desktop, confirm the chosen Mac input can hear you. The remote computer may not forward its microphone.

## Verification

- On Intel Mac, 109 automated tests passed and 6 were skipped. The ZIP was extracted and verified. The installed app launched with a main window and menu bar item and rendered all 41 offline demo frames. On Windows, 118 regression tests passed and 10 were skipped.
- A separate AppKit check covered hiding and restoring the window, corners, rapid blur toggles, menu actions in both languages and 19 system symbols.
- A single 1.38-second low-volume fixture yielded 477 system packets and 641 microphone packets with an echo reference. After the blur fix a second check without playback yielded 642 mic packets and no system packets. Both mic levels were below the meter activity threshold. Both meters started and stopped in the installed app. No device audio was saved, uploaded or sent to a recognizer.
- Three extra tests used bundled speech with Whisper Base in an isolated runtime. The processed microphone fixture produced “測試”, the system fixture produced “测试”, and automatic language selection produced “Test” and “測試”. Selecting **Local Whisper → Test speech** in the installed app displayed “测试”. The ZIP omits the test model and Python environment.
- In simulation, steady noise fell by 9.56 dB, quiet speech rose by 8.77 dB, and adding echo cancellation to noise suppression and gain control reduced simulated echo by a further 60.22 dB. These numbers describe fixed fixtures. Real room performance still needs validation.
- The Rust 1.95 compiler crashed intermittently during builds. Reducing parallelism allowed the build to finish. The Python resource tracker warned about semaphore cleanup on exit in some standalone model tests.
- Apple Silicon, long meetings, live speech through to on-screen text, cloud recognition, receiver-side sharing, login items and distribution installs still need separate validation.
