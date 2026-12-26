# Native macOS 0.3.0

**[Apple silicon DMG](https://github.com/JWM0203/MeetingCopilot/releases/download/native-v0.3.0/MeetingCopilot-Native-0.3.0-macos-arm64.dmg)** · **[Intel DMG](https://github.com/JWM0203/MeetingCopilot/releases/download/native-v0.3.0/MeetingCopilot-Native-0.3.0-macos-x64.dmg)** · [SHA-256 checksums](https://github.com/JWM0203/MeetingCopilot/releases/download/native-v0.3.0/SHA256SUMS.txt)

Open **About This Mac** from the Apple menu. Choose arm64 for an Apple M-series chip or x64 for an Intel processor. ZIP downloads are also available for [Apple silicon](https://github.com/JWM0203/MeetingCopilot/releases/download/native-v0.3.0/MeetingCopilot-Native-0.3.0-macos-arm64.zip) and [Intel](https://github.com/JWM0203/MeetingCopilot/releases/download/native-v0.3.0/MeetingCopilot-Native-0.3.0-macos-x64.zip).

**Install on macOS 14.2 or later.** Open the DMG and drag MeetingCopilot to **Applications**. Eject the disk image, then launch the app from **Applications**. For the ZIP, extract `MeetingCopilot.app` and drag it to **Applications**. The app is ad hoc signed and has not been notarized by Apple.

Each DMG contains the original 0.3.0 app, [tested on its native CPU with 48 offline demo frames on macOS 15](https://github.com/JWM0203/MeetingCopilot/actions/runs/50225402038). Both [Apple silicon](https://github.com/JWM0203/MeetingCopilot/actions/runs/51964591379) and [Intel](https://github.com/JWM0203/MeetingCopilot/actions/runs/51962890670/job/160659973604) images passed mount, copy, architecture and signature checks.

MeetingCopilot can run alongside the existing Electron app. The native client opens a setup wizard and uses its own settings and meeting directory. The bundle includes no API keys, Python runtime or model weights.

![Mac meeting view, speech recognition settings and language switch](meeting.gif)

The Mac app rendered this animation using fictional dialogue, scripted answers and a built-in backdrop. It demonstrates the layout and controls.

## First run

1. Open MeetingCopilot.app and select devices under **Settings → Audio → Inputs**. System audio comes from the selected playback device. Your voice comes from the selected microphone. Restart the input after switching the default headset. **System audio** includes other applications and notifications routed to that output. Check what can be sent to your provider before cloud capture.
2. Opening Audio and refreshing the device lists only query device names and directions. **Test locally** shows a meter for the selected channel without uploading audio. Play a short clip and speak to check the two meters. macOS may ask separately for microphone and system audio access. Echo cancellation also uses playback as a reference. Check **Microphone** and **Screen & System Audio Recording** in **System Settings → Privacy & Security**. Start the meters again after granting access. Reopen the app if macOS requests it.
3. Choose streaming or segmented transcription in **Audio → Speech recognition**. Both support cloud and local options. For cloud services, enter the provider key. For local recognition, install the chosen model dependencies and enter the absolute path to the Python interpreter. Try the bundled speech sample before starting live capture. A cloud test sends the sample to the selected service and may incur charges.
4. Choose text and vision providers in **Models**. Translation and replies share the text provider. DeepSeek translations disable thinking. Use the icon beside the live transcript for bilingual text. Select a finalized line for a suggested reply or enable continuous answers. Enable translation and continuous answers again after relaunch. The app does not automatically read Windows credentials or meetings.
5. Use the menu bar waveform to show or hide the window, open settings or audio, or quit. The default global shortcuts are `Control + Option + B` for visibility and `Control + Option + S` for area selection. Press `Command + ,` in the app for settings.

## Record a shortcut

In **Settings → More → Shortcuts and startup**, click the current binding and press Command and B together. The button shows `Cmd+B`. Choose **Save** to apply it globally. Press Esc to cancel or Backspace to clear the binding. If the OS rejects the new combination, the previous one stays active. Function keys also work on their own. Some keyboards require holding Fn.

![Changing the visibility shortcut to Cmd+J](shortcuts.gif)

[Meeting view](meeting-en.png) · [Speech recognition](speech.png) · [Shortcut settings](shortcuts.png)

## Recover the window on a remote desktop

Protection can make a running app invisible to remote viewers. Click the Dock icon again or use the waveform in the menu bar. After stopping other screen shares, choose **Disable protection and show**. The regular **Show window** action preserves protection. At the Mac itself, use the shield in the toolbar.

Open `MeetingCopilot.app` for meetings. If macOS lists `MeetingCopilotAudioTest` in privacy settings, that entry belongs to a separate developer tool. Its permissions do not carry over to the main app.

## Sharing and storage

Toggle the shield in the toolbar or go to **Settings → More → Capture protection**. A check indicates the protected layer is active. A slash indicates it is off. While active, the app suspends background blur and window shadows. If the layer fails, the app clears the ordinary surface and shows only a recovery action. Stop sharing before restoring the meeting. The menu bar, system dialogs and input method windows may remain visible.

Use the visibility shortcut to hide the window locally too. Test the receiver and a recording with harmless content before each meeting. Prefer sharing a specific window. See Apple’s [protected video layer](https://developer.apple.com/documentation/avfoundation/avsamplebufferdisplaylayer), [legacy window sharing API](https://developer.apple.com/documentation/appkit/nswindow/sharingtype-swift.enum/none) and [system audio permission guide](https://developer.apple.com/documentation/coreaudio/capturing-system-audio-with-core-audio-taps).

Data lives in `~/Library/Application Support/MeetingCopilotNative/`. The settings and document index use AES-GCM with a key in the login Keychain. Meeting history is stored locally in plain text in `sessions.json`. Keep this directory private. A change of ad hoc signature can cause macOS to ask for the login Keychain password again. Enter it only in the macOS dialog.

## Build locally

Use macOS 14.2 or later, Apple Command Line Tools with a compatible SDK and Rust. The tested Intel machine ran macOS 15.4 with SDK 15.5 and Rust 1.95.0. From the repository root, run the following commands.

```bash
cd native
export MACOSX_DEPLOYMENT_TARGET=14.2
cargo test -j 2 --release --locked
bash build-macos.sh
```

To cross-compile on Intel, run `rustup target add aarch64-apple-darwin` followed by `MC_MAC_ARCH=arm64 bash build-macos.sh`. The script verifies the architecture of both the executable and Swift bridge.

Each build writes an app for the selected architecture, a ZIP and its SHA-256 into a new directory under `release/native/`. Run `codesign --verify --deep --strict MeetingCopilot.app` in that directory to verify the local build. This preview is ad hoc signed. Developer ID signing and Apple notarization are pending. If macOS blocks a downloaded copy, build locally and leave platform protections enabled.

## Reproduce the interface checks

From `native` in an interactive Mac login, run the following commands. The test briefly creates an empty window and a menu bar item without reading meetings or device audio. Appending the test to the bridge gives it access to the private view and menu state.

```bash
work="$(mktemp -d)"
cat macos/Bridge.swift tests/mac-surface.swift > "$work/main.swift"
xcrun swiftc -swift-version 5 -target "$(uname -m)-apple-macosx14.2" "$work/main.swift" macos/Audio.swift macos/Protection.swift -o "$work/test-ui"
"$work/test-ui"
```

For an app in the user Applications folder, run `open -n -W ~/Applications/MeetingCopilot.app --args --demo --record "$work/frames"` to save 48 offline interface frames. Use the Audio page for real device checks. When using remote desktop, confirm the chosen Mac input can hear you. The remote computer may not forward its microphone.

### Recheck capture protection and speech

From `native`, use cached Rust dependencies and the macOS Tingting voice. The build synthesizes a short phrase. The default run checks six frames using a fictional meeting without playing sound, recording audio or contacting a provider.

```bash
out="$(mktemp -d)"
bash tests/macos/build.sh "$out"
bash tests/macos/run.sh "$out"
```

The separate test app requires both `MC_QA_PAID=fixture-only` and `--paid-audio` for paid tests. Supply a provider pair through a private pipe. `player` takes the synthetic player’s own mix. `device` and `mixdown` capture only that process with Core Audio. They never switch to the mixer on failure. All modes disable the microphone. The test app needs its own system audio authorization. On first launch, the runner waits up to 120 seconds for the device to open before it starts the 11-second capture timer. Keep keys out of command lines, screenshots and the repository.

## Verification

0.3.0 passed Rust tests on both CPU families on macOS 15. Each extracted package passed signature verification, launched and rendered 48 demo frames. These runs did not use a personal Keychain, live microphone, cloud relay session or screen sharing. [Remote Control guide](../../remote-control/README.md)

### Earlier tests

- On Intel, RC1 passed 118 automated tests with 6 skipped. Simulated clicks and key events exercised both shortcut controls. A separate check registered, swapped, cleared and re-registered keys with the macOS global shortcut manager and verified duplicate rejection. The extracted Intel package produced 48 offline frames.
- The [Apple silicon test](https://github.com/JWM0203/MeetingCopilot/actions/runs/50115009416) downloaded the public ZIP on macOS 15.8.3, checked the SHA-256 digest, ad hoc signature and architecture of the app and Swift bridge, then launched the app and verified 48 offline frames including a change during shortcut recording.
- The following hardware, provider and sharing results come from the previous native preview. The shortcut update used an offline demo without access to meeting history or keys.
- In a separate check with microphone authorization undetermined, the device list found one input and one output without changing microphone authorization. After granting system audio access to the installed app, its local meter detected a synthesized question played by an external player while the output was muted and its microphone was off. Selecting **Cloud realtime → Test speech** in that installation returned “测试。” from Bailian using the saved configuration. This action sent only the bundled sample. After the upgrade, the installation retained the previous meeting history, transcribed the same sample through Bailian again and passed the DeepSeek connection test under text and translation settings.
- A separate AppKit check covered hiding and restoring the window, corners, rapid blur toggles, 19 system symbols and eight combinations of menu language, visibility and capture protection. With protection on, clicking the installed app in the Dock opened the recovery menu on the UU receiver without exposing the meeting.
- A single 1.38-second low-volume fixture yielded 477 system packets and 641 microphone packets with an echo reference. After the blur fix a second check without playback yielded 642 mic packets and no system packets. Both mic levels were below the meter activity threshold. Both meters started and stopped in the installed app. These meter checks did not save, upload or transcribe audio.
- Three extra tests used bundled speech with Whisper Base in an isolated runtime. The processed microphone fixture produced “測試”, the system fixture produced “测试”, and automatic language selection produced “Test” and “測試”. Selecting **Local Whisper → Test speech** in the installed app displayed “测试”. The ZIP omits the test model and Python environment.
- In simulation, steady noise fell by 9.56 dB, quiet speech rose by 8.77 dB, and adding echo cancellation to noise suppression and gain control reduced simulated echo by a further 60.22 dB. These numbers describe fixed fixtures. Real room performance still needs validation.
- The Rust 1.95 compiler crashed intermittently during builds. Reducing parallelism allowed the build to finish. The Python resource tracker warned about semaphore cleanup on exit in some standalone model tests.
- In two UU receiver checks with a fictional meeting, the meeting window and settings drawer disappeared under protection and returned afterward. Each of the three protected frames had zero colored pixels in the ordinary framebuffer. After the live test, enabling the shield in the installed app also removed the transcript, translation and answer from the UU receiver. System dialogs remained visible. This result is specific to the tested UU environment.
- The installed preview was tested before the device-list and reply instruction changes. It used the default system audio output while an external player played a synthetic English question about release risks. The main window displayed the streaming Bailian transcript followed by a Chinese translation. Selecting the finalized line after pausing produced a Chinese reply. The microphone stayed off. The first reply asserted unverified project details. After revising the instructions for manual and automatic meeting replies, a text-only replay of the same question through DeepSeek asked for confirmation of dependencies, testing and rollback readiness. This single check cannot establish factual accuracy. Verify suggestions before using them.
- After the device, prompt and Dock changes, we replayed the same English question through the default output in a new meeting in the installed app. Only meeting audio and live translation were enabled. The final Bailian transcript matched the question exactly. The Chinese translation preserved both “next Friday” and “top three risks”. Selecting the line after pausing produced a DeepSeek reply that recommended checking test blockers, documentation and customer communication, and rollback and on-call plans. We verified the transcript, translation and answer in local meeting history. The microphone stayed off.
- With system audio access granted, the isolated test app captured only its own Mandarin speech from the actual playback device. It received 1,029 packets in 11 seconds with a peak of 0.023923. Bailian transcribed a question about a project meeting at 3 PM the next day. DeepSeek returned an English translation and an automatic Chinese answer. The microphone stayed off. Two earlier command-line runs without usable speech were excluded from the passes.
- Audio devices, online transcription and sharing protection on Apple silicon, along with long meetings, live speech, other sharing and recording clients, login items and distribution installs still need separate validation.
