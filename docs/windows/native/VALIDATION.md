# Native Windows validation

## 0.3.0-rc.1 on 2026-12-18

The Windows package was built from `00f72b1` on top of the tested Windows snapshot `3f0e5aa`. The combined source tree was also tested separately. The native app uses the existing Windows profile location.

- 123 tests passed and 10 were skipped on the packaging branch. The combined branch passed 124 tests with 10 skipped on Windows. The extra test covers meeting prompt behavior. Formatting and Clippy passed.
- The two settings buttons were exercised with pointer and key events. Cases include a chord, duplicate aliases, a plain letter, a function key, Esc, Backspace, losing focus and an already registered action. In an isolated packaged window, the test posted F8 to the focused binding, verified the saved setting and OS registration, then dispatched the corresponding hotkey messages to that process and checked window hide and restore. This is a software-driven check.
- With the test chords free, run `cargo run --locked --manifest-path native/Cargo.toml --example check_shortcuts` to register, swap, clear and re-register bindings against the OS. This briefly uses Ctrl+Alt+Shift+J and Ctrl+Alt+Shift+K on Windows.
- The NSIS smoke test installed and reinstalled in an isolated directory, matched the portable payload, checked display affinity in both directions and after relaunch, then uninstalled while preserving a user-created sentinel. The packaged app exported 48 offline frames. See the [keyboard recording](shortcuts.gif) and [bilingual view](meeting.png).
- Previous device, sharing and provider tests below refer to their respective earlier builds. This pass did not reopen live devices or send a new request to a model provider.

## RC1 benchmark

The [public Electron beta.2](https://github.com/JWM0203/MeetingCopilot/releases/tag/v0.2.0-beta.2) Windows x64 setup file was 199,782,351 bytes. The RC1 setup file is 3,803,063 bytes, a 98.1% smaller download. The separate same-machine comparison below uses an already trimmed **local Electron beta.3 build** (`78f4b97`) and the packaged Windows RC1 (`00f72b1`). Their installers were 159,452,506 and 3,803,063 bytes. The unpacked application directories contained 665,221,796 and 11,201,347 bytes respectively. User data, Python environments and model weights are excluded.

### Procedure

1. Run each app separately on the same Windows 11 Pro x64 machine (build 22631) in a fresh test profile. Complete onboarding, disable shortcut bindings and leave capture protection on. Both windows measured 1175 × 700 at 55% opacity. No audio capture or local inference was running.
2. Discard one warm-up per app, then run five pairs, alternating which app runs first. Start the timer before launching the process. Poll approximately every 8 ms for a visible top-level window owned by its PID and measuring at least 625 × 365. This measures window visibility, not readiness for input.
3. Wait five seconds, then sample the process and recursive children ten times at 500 ms intervals using psutil. Sum each metric across the tree per sample. Take the median within each run and then the median across five runs per app. MiB means 1,048,576 bytes.

| Pair | Client | Processes | USS (MiB) | Private bytes (MiB) | Working set (MiB) | Window visible (ms) |
| --- | --- | ---: | ---: | ---: | ---: | ---: |
| 1 | Rust | 1 | 127.18 | 173.44 | 143.43 | 303 |
| 1 | Electron | 5 | 152.44 | 317.93 | 412.62 | 276 |
| 2 | Electron | 5 | 155.79 | 327.28 | 411.27 | 265 |
| 2 | Rust | 1 | 123.12 | 170.76 | 139.40 | 271 |
| 3 | Rust | 1 | 122.94 | 169.39 | 139.21 | 311 |
| 3 | Electron | 5 | 152.93 | 311.07 | 410.08 | 263 |
| 4 | Electron | 5 | 158.65 | 315.32 | 409.55 | 258 |
| 4 | Rust | 1 | 122.88 | 170.03 | 139.14 | 261 |
| 5 | Rust | 1 | 122.97 | 169.26 | 139.25 | 283 |
| 5 | Electron | 5 | 156.24 | 319.06 | 415.72 | 251 |
| **Median** | Electron | 5 | 155.79 | 317.93 | 411.27 | 263 |
| **Median** | Rust | 1 | 122.97 | 170.03 | 139.25 | 283 |

USS measures private resident memory. The median fell by 32.82 MiB (21.1%). Private bytes measure committed private memory, which can include nonresident pages. Summed working sets may count shared pages more than once. The native window appeared 20 ms later at the median. These measurements do not predict sustained meeting load, transcription latency or performance on macOS.

## Earlier Windows checks

Local Windows 11 x64 checks, 2026-12-17. The native client is developed on `codex/windows-native`. The Electron baseline is `8989e0e`, followed by the input and package fixes in `78f4b97`. The release channel still serves the existing client.

## What ran

| Area | Evidence | Limits |
|---|---|---|
| Rust | 74 default library tests and 44 desktop tests passed with the checked-in lock file. Formatting and Clippy passed with warnings denied. | Ten opt-in tests cover Windows composition, real devices, model files and a public release lookup. The table combines checks from this preview series. |
| Windows | All 14 platform tests passed, including three opt-in tests. Covered display-affinity readback, glass changes, rectangle selection and cancellation, in-memory JPEG crop, shortcut validation, event wake-up, DPAPI rejection of malformed input and startup command quoting. | No sign-in registry edits. Real hotkey conflicts and mixed-DPI region drags remain unverified. |
| Input and speech | Thirty-four default ASR tests passed. Local HTTP and WebSocket fixtures checked headers, task framing, end-of-stream flush, silence and error handling. Independent stop flags, resampling, startup failure and speech detection were exercised. | See the device and paid Bailian sample checks below. MiMo requests were tested against a loopback fixture. |
| Local speech inference | One opt-in test was run with each of four cached models. The bundled 1.38-second Chinese utterance was queued before the model loaded. The synthetic input ended and the production decoder drained the queue. All four returned “测试” with optional punctuation. | Paraformer also returned a partial. Paraformer, Fun-ASR-Nano and MOSS used CUDA. Whisper used a cached **large-v3** override with CPU INT8. The default **large-v3-turbo** checkpoint remains unverified. This is a smoke test, not an accuracy benchmark. |
| Models and files | 22 default AI tests passed. An earlier opt-in run covered the embedding protocol. Covered streaming, cancellation, proxy separation, provider errors, prompts, memo, prewarm, PDF/DOCX/text, scoped retrieval and index invalidation. | The automated provider tests use local fixtures. See the short live checks below. A synthetic ONNX model tested the embedding interface and normalization. E5 relevance remains unmeasured. |
| Sessions | Tests cover optional legacy fields, malformed input, speaker separation, delayed results, cancellation, switching meetings, delete/undo, changing ASR providers before saving and retaining protection warnings. | Legacy credentials are entered again. Use a copy of the old sessions file. A new profile can coexist with the old app. |
| Controls and setup | Tested slider dragging and release, all four presets with English and Chinese labels, the independent blur toggle, setup progress across restarts, saved test results, key changes, the 200-answer limit and cancellation of automatic translation changes. A catalog test compares the nine presets to the TypeScript catalog, accounting for the new MiMo 2.6 text and vision models. | A connection verdict only covers the tested settings. A saved timestamp is historical. The explicit cloud speech sample may incur charges. |
| Automatic language | Six Python tests covered language and cache selection. Three additional tests covered partial buffers, silence and adjacent utterances. One Rust test covered stream independence, interim speech and the 1,200 ms threshold. An additional offline large-v3 test switched from “Test” to “测试” within one model process. | This is a two-clip check. Code-switching accuracy in live conversations and the default checkpoint remain open. |
| Existing desktop | `npm run verify` passed with 567 tests, type checks and build. `npm run test:python` passed with ten tests. | These cover the Electron client and shared helpers. |
| Packaging | The unsigned preview was installed twice in an isolated path containing spaces and Chinese characters. All nine payload files matched the ZIP. The installed program launched on a temporary profile. Uninstall preserved an unrelated file. | The `/SMOKE` mode skips Start menu and uninstall registry integration. Reinstalling the same build does not certify upgrades from another version. |

## Local build measurements

The x64 preview installer measured 3,797,242 bytes (3.62 MiB), the portable ZIP 5,069,586 bytes (4.83 MiB), and the application executable 11,145,728 bytes (10.63 MiB). Both distribution SHA-256 values were recalculated against the generated manifest. These sizes exclude model weights and Python runtimes.

An earlier normal-mode launch used an empty isolated profile with setup completed, protection enabled and global shortcuts disabled. A visible window was detected after 273 ms. Three four-second idle samples showed a 138.9 MiB working set, 170.1 MiB private bytes and no child processes. A visible window does not establish readiness for input or model inference. These observations do not establish a performance improvement over the legacy client.

The Windows preview workflow covers formatting, Clippy, Python language selection, default Rust tests and the portable payload. Its hosted run is outstanding. Local installation and composition tests require an interactive Windows session.

## Appearance and setup

The packaged application ran on Windows 11 with a 1,175 × 700 client area at 125% scaling. The normal-mode test used a disposable encrypted profile. It switched blur off and back on, then selected 15%, 80%, 100% and 55%. Each step read the persisted alpha and blur flag. Windows returned backdrop type 3 (transient) when enabled and 1 (none) when disabled or opaque. On this system every attribute read succeeded. The setting was preserved at 100%. This verifies compositor selection on this machine. Perceived blur depends on Windows configuration. The three offline demo scenes use local backgrounds rendered from the HTML prototype without any HTML controls.

The fixture also started a fresh setup, navigated from Plan to Models and saved progress. A new process resumed at Models, continued through Audio and Review, and finished with all four credential fields empty. The device meter was left off. The smoke profile disabled global shortcut registration.

The [side-by-side comparison](comparison.png) pairs the approved HTML prototype on the left with a native framebuffer on the right at matched size. The [feature audit in Chinese](PARITY.zh-CN.md) lists remaining differences and release checks by task.

## Transcription in the packaged application

All live input tests used local inference, isolated profiles, disabled cloud credentials and short bundled speech. No real input was sent to a cloud provider. These checks were performed across local preview builds on the same machine.

| Check | Observed outcome |
|---|---|
| System audio | Low-level playback through the Windows default output reached WASAPI loopback, the cached Paraformer model, the visible transcript and the meeting history as “对方 · 测试” before pause. After pause and restart a second short phrase survived an immediate pause during cold startup. |
| English | On the English UI with the cached Whisper large-v3 override, playback of the English clip appeared as “Them · Test”. The new-meeting title remained in English after the first result. |
| Mic only and combined | In Mic only mode the physical mic meter responded with the system switch off. With both streams open, one playback produced only the system result. A later dual cold-start run returned the system phrase plus one unrelated microphone result. Its source is unknown. No microphone audio was retained. This needs a controlled near-end and far-end test before release. A separate injected near-end fixture passed through the production microphone processor with a silent reference, then the cached decoder, returning “测试” tagged as the local speaker after immediate pause. This does not establish live near-end voice quality. |
| Local sample | Test speech returned the expected Chinese words for Paraformer, Fun-ASR-Nano, MOSS and Whisper large-v3. No trial created a sessions file. On this machine a cold Nano trial took roughly 48 s. |
| Cloud sample | Real Bailian fun-asr-realtime returned “测试” with optional punctuation using a matching workspace endpoint and key. Verified both the decoder and the packaged Test speech control. Only the bundled sample was sent. No credentials, endpoint identifiers or meeting content are included in this report. |
| Stream and HTTP fixtures | Delayed final messages were consumed while input was stalled. Silent streams stayed closed. Tests covered idle closure, reopening, failed handshakes, language selection, segment WAV payloads and empty replies. The MiMo service itself was not called. |

## Microphone signal path

The microphone now uses [Sonora 0.3.0](https://docs.rs/crate/sonora/0.3.0) in the Rust capture worker. Both the meter and recognition receive the same processed 10 ms, 16 kHz mono blocks. A private WASAPI reference from the selected render endpoint (Windows default when unspecified) feeds the echo canceller even with system transcription off. The processor bounds queued reference audio to 100 ms. Reference loss drains the partial block, keeps noise suppression and adaptive digital gain active and changes the status in Audio. The reference has no transcription destination. Stop and reopen the mic after restoring the playback device. This path leaves the system input and playback levels unchanged.

| Check | Measurement and boundary |
|---|---|
| Physical microphone preview | The default mic ran for three seconds, reported 298 frames and 28 meter updates, enabled the reference and stopped. The test uses an invalid recognition backend so it cannot rely on a working ASR service. |
| One physical speaker test | The Realtek array and default playback reference ran for 10.20 s and 10.21 s. A 9.825 s low-level English/Chinese fixture played once. The same captured samples went to both processors. After a three-second adaptation interval, the measured playback-correlated component was −52.82 dBFS raw, −46.41 dBFS with noise suppression and digital gain, and −77.92 dBFS with echo cancellation added. The last two differ by **31.50 dB** before rounding. This estimates coherent leakage in one room. It does not establish voice quality, intelligibility or performance on other devices. Only numeric results were retained. |
| Repeatable offline fixtures | Steady noise fell by 9.56 dB and quiet speech rose by 8.77 dB in separate synthetic inputs. A two-tap echo simulation measured 60.22 dB additional attenuation against the same noise/gain control. Near speech remained present during double talk. These figures are specific to the fixtures. |
| Failure and shutdown | Tests exercise unavailable references, stale and future packets, capture overflow, pending partial frames, independent stop, reopening, resource release and absence of playback-only samples in the mic path. |

The room test is ignored by default and requires `MC_PLAY_TEST_SIGNAL=1` in addition to explicitly selecting `asr::input::room_test::real_room_echo`. Run only with permission to use the microphone and play sound. `MC_ROOM_MIC` optionally names the endpoint. Use the standard offline test suite for silent verification.

## Short live model checks

[The packaged UI](translation.png) translated “你好，你好。” as “Hello, hello.” in bilingual mode and “What is the capital of France?” as “法国的首都是什么？” via the single-line shortcut. A mixed Chinese sentence with “API” came back in English with the acronym intact. The isolated inputs deliberately included incorrect language tags and an old duplicate translation. The duplicate was hidden without rewriting or sending stored meetings.

Clicking EN on the test reply “我们下午三点开会。” produced “We're having a meeting at three this afternoon.” A separate keyless profile with this reply and translation switched back and forth without adding a turn. The rendered button moved down when the English paragraph wrapped. The first automated return click missed that row. The keyless test used its second-line position. A second live run translated “是巴黎。” to “It's Paris.” and verified English → original → English within the same reply and process. The original and translation are retained for each reply. The chosen language also applies to future answers. Unit tests exercise failure, echo suppression, export and reload.

An earlier isolated packaged session contained a single synthetic question, “What is the capital of France?” The translation appeared in Chinese as “法国的首都是什么？” Clicking the original line returned an answer identifying Paris. Both requests used the configured official DeepSeek V4 Flash route. The request tests check that translation explicitly disables thinking and retains streaming. The answer policy stays independent. Custom service URLs do not inherit provider-specific thinking flags.

A separate native client request sent a generated solid blue 256 × 256 image to MiMo V2.6 Flash. The model identified blue. The test did not capture the desktop. No meeting content or device audio was used. These short checks do not cover a full screen selection through a live vision provider, long sessions, network failure or billing accuracy.

## The shield and screen sharing

The top bar has a single shield icon. Clicking it changes the existing window immediately and persists the preference. The switch under More shares this action. The icon reflects Windows readback. The HTML and Rust demos cannot verify protection.

The Windows test starts the built app with an isolated profile and disabled global shortcuts. It posts pointer events to that window alone, toggles the shield and relaunches. The three affinity readings were 17, 0 and 17. The setting survived each restart. The same window also switched immediately on both clicks. An extra packaged test posts right-button messages directly to the app’s tray callback window. It opened Settings, toggled protection in More, canceled the draft, hid the window, opened the separate menu with the main window still hidden, dismissed it, restored directly to Audio, then quit normally from hidden. It passed starting with each protection setting. A separate mouse test covers Explorer hit testing. Checked the [English](tray-en.png) and [Chinese](tray.png) tray menus and the Audio, Models and More pages. The GitHub issue link reached sign-in. The public RedNote URL matched the README but redirected to a 404 page in the signed-out HTTP check. No feedback was sent.

The opt-in compositor check waits for hover, clicks the shield and compares visible top-level windows with the startup set. The only additional baseline window is winit's untitled thread event target. No new top-level window appeared. Two system-color patches were placed behind the test surface in turn. The GDI probe read one pixel each at two positions in the main panel. Both locations followed the underlying patch with protection enabled. Neither followed it with protection disabled. No captured frames or user pixels were saved. This covers one local Windows capture path.

The old build passed region checks but still showed a square of acrylic around the rounded client. The new window requests a rounded DWM backdrop with no system border and matches the painted outline and Win32 region to its curve. The opt-in compositor test samples the desktop over a solid patch at all four corners before and after resizing. It checks that adjacent pixels on either side of the corner differ by no more than six intensity levels per channel and that an inside control is visibly different. A separate visual check covered 55% opacity with frost on and off, plus 100% opacity. The lower-right resize target remains available without painted grip lines. The toolbar draws the same four-corner and split-panel shapes as the HTML reference.

### Release checks

The preview queried the public GitHub Releases feed in isolated Chinese and English profiles. The manual check and a fresh launch with the saved preference both reported no newer native build. The feed contained two older Electron prereleases. No native upgrade was available for a live positive check. Local HTTP fixtures exercised pagination, malformed replies, rate limits and HTTP failures. A synthetic update in the egui settings panel emitted the expected release-page URL on click in both languages. No browser was opened by that test.

The application only checks on explicit request or once at launch after opt-in. A stable build skips prereleases. A preview can also find a later prerelease. A matching uploaded Windows x64 native ZIP or setup executable is required. Publish a new semantic version and use the matching tag and asset version for each update. Repacking a local build under the same version does not trigger an update.

### Compact tray menu

The popup measures 160 × 140 logical pixels and 200 × 175 at 125% scaling. Explorer callbacks and the popup run on a separate message loop. The menu opens on button release. Losing focus queues dismissal so Windows can finish transferring focus first.

A guarded mouse test located the isolated app's icon in Explorer's overflow area and selected all four rows. It verified hide and restore, opened the Appearance and Audio panels, and exited cleanly. Direct clicks on the main shield with the popup open switched capture affinity to 17 and back to 0 on the first click each time. Repeated right-clicks followed by an outside click or Escape also allowed a subsequent shield click. One earlier run lost focus while a menu was open. The action checks require an undisturbed desktop. An earlier build missed a shield click after repeated tray input. A permanent hang was not reliably reproducible, and no blocked thread dump was obtained.

### Live toggles, settings drag and tray menu

The compact-menu build, before adding the update check, passed two local, video-only monitor shares with real browser peers, each with 31 numbered stages. The shield went off → on → off → on in the same process. Both tests moved the settings header 30 physical pixels right and 15 down with the mouse. They also covered hover, the standalone native tray menu, the ASR dropdown, keyboard navigation and two hide/restore cycles.

| Sender → receiver | Decoded WebM frames | Independent desktop MP4 frames | Protected content detected |
|---|---:|---:|---|
| Chrome 158 → Edge 142 | 424 | 353 | None |
| Edge 142 → Chrome 158 | 426 | 354 | None |

A synthetic blue backing and a moving white marker identify each stage in both recordings. The test checks every protected frame, including the drag path. Both backends can record a software cursor. The detector separately counts a small cursor-shaped change only at the six known drag positions and the tray anchor, with a two-pixel edge tolerance. Earlier attempts stopped on overlaid windows or unexpected pixels during hover and drag. The harness can raise its own test surfaces once for a recognized cursor or recording overlay and then checks the full stack again. The two passing runs needed no cursor exclusions. All 1,316 protected frames passed, including 123 with the tray menu open or hovered. The default test without a drag still rejects any unexpected pixel. The unprotected control was visible each time. The tray check signals the app's callback directly. A separate 200 × 175 popup was positioned eight pixels above the controlled cursor. Its display affinity was 17 in both runs. The popup and its Settings hover were checked in both recordings. It does not hide Explorer's icon, a system pointer or external links.

Earlier test attempts stopped on a GPU overlay and ambiguous stage changes. The final harness raises only its own fixture and rechecks overlap. It draws the marker in a single blit and waits for the off marker to be committed before clicking the shield. Both runs above used that harness.

### Earlier receiver and recording results

The initial monitor test reproduced a solid black rectangle after hide and restore despite display affinity 17. Both protection modes now use DWM cloaking and disable keyboard input on the hidden surface. The tray and hotkey event windows remain active. The regression uses two pairs of targeted F24 hotkey messages to the test process and checks local hit testing, input state, receiver video and the decoded recordings after each transition. It does not press a physical key or change the live shortcut settings.

The packaged normal app ran with a temporary profile on one Windows 11 display at 2560 × 1600 and 125% scaling. The sender used the browser’s monitor capture API. Only a guarded 1304 × 828 area containing the app, a blue backing and a moving white marker was passed to the local WebRTC peer. An independent browser recorded the received stream as VP8. FFmpeg recorded the same test area separately via DXGI Desktop Duplication to H.264. There was no audio track. No conferencing account, remote computer or external participant was used.

| Sender → receiver | Protection off | Protection on | Independent desktop recording, protection on |
|---|---|---|---|
| Chrome 158.0.8127.108 → Edge 142.0.3595.53 | App visible, 226 decoded frames | 225 frames, no app pixels detected | 186 frames, no app pixels detected |
| Edge 142.0.3595.53 → Chrome 158.0.8127.108 | App visible, 225 decoded frames | 225 frames, no app pixels detected | 186 frames, no app pixels detected |

The earlier recordings contained all 17 marker positions covering the main window, hovering, shield, opacity and frost controls, settings, ASR dropdown, keyboard navigation and two hide/restore cycles. The detector compares the central panel against the backing with a per-channel compression tolerance of 36. Even a single outlying pixel fails the monitor check. A pointer appeared in one earlier trial and triggered the detector. The fixture now tries to position the panel away from the pointer. The tests leave the user's mouse settings unchanged.

A separate Chrome-to-Edge monitor test began at the application's default 55% with blur active. It switched blur off and back on, then selected 15%, 80%, 100% and 55%. Each step checked the saved settings. All 23 markers were present in the final protected recordings. All 292 receiver frames and 242 desktop frames passed. An earlier click did not change the saved blur value, so that attempt was discarded. Another attempt detected the tip of the mouse arrow in one receiver frame. Both conditions remain test failures.

![Edge to Chrome receiver frames with protection off on the left and on on the right](share-check.png)

Selecting the underlying test document as the window source produced **226 document-only frames with protection off and 226 with it on**. The moving marker verified all 17 stages. The independent desktop recordings had 186 frames per run and showed the overlay with protection off only. One earlier attempt timed out waiting for local hit testing on restore. Two subsequent protected document runs completed both restore cycles. A separate 30-cycle local stress check used the same protected app, targeted F24 events, window hit testing and GDI sampling. All 60 visibility changes completed in under 38 ms on that run. The earlier timeout is still worth retesting on an independent client. An earlier replay also caught the Windows busy pointer. These are reasons to retest in an actual meeting and check external overlays separately.

**Do not select the protected app as the window to share.** When Chrome captured MeetingCopilot itself, the receiver saw the backing in 32 frames and black in 140 frames. No panel text appeared. This can expose a document underneath. The app and both READMEs warn about this behavior. [Microsoft documents the scope of display affinity](https://learn.microsoft.com/en-us/windows/win32/api/winuser/nf-winuser-setwindowdisplayaffinity). The finding above is specific to this setup.

Before releasing, repeat with a second machine receiving a meeting share and with a recorded replay. Start with protection off and verify the receiver can see a harmless test marker. Reopen with protection on and check hover, keyboard focus, dropdowns, settings, region selection, hide/restore, multiple monitors and DPI changes. Test entire-display and individual-window sharing. Check system dialogs and input methods separately.

## Reproduce from the repository root

Use PowerShell 7, Rust MSVC x64 with the C++ Build Tools and Windows SDK, plus NSIS for the installer. The scripts create local outputs under `release/native/<timestamp>`. The ZIP contains the native binary, project and Sonora licenses, two requirements files and four local ASR service files. No Python runtime or weights are bundled.

```powershell
cargo fmt --manifest-path native/Cargo.toml -- --check
cargo clippy --locked --all-targets --manifest-path native/Cargo.toml -- -D warnings
cargo test --locked --manifest-path native/Cargo.toml
cargo test --locked --manifest-path native/Cargo.toml platform:: -- --include-ignored
./native/build-windows.ps1
$package = Get-ChildItem ./release/native -Directory | Sort-Object Name -Descending | Select-Object -First 1
$exe = Join-Path $package.FullName 'portable/MeetingCopilot.exe'
& $exe --demo
```

Close the demo before running the interactive checks. The smoke harness needs Python with pywin32. On an unattended test desktop, pass `--position-pointer` to the window test or `-PositionPointer` to the package test if synthetic clicks miss. This temporarily moves the mouse over each verified test control and restores its prior position unless it moved again. These options were used to verify the persisted shield setting and compositor on this build. The recording script needs FFmpeg and ffprobe. It replaces the README assets from 41 application-rendered frames.

```powershell
$python = 'C:/ProgramData/miniconda3/python.exe'
./native/test-package.ps1 -PackageDirectory $package.FullName -Python $python
& $python ./native/test-window.py $exe --check-compositor --check-tray --position-pointer
./native/record-demo.ps1 -Executable $exe
```

For an additional packaged decoder check, install psutil and cache Chinese Paraformer in the configured FunASR environment. Stop any manually managed streaming server on port 10097 first. Run `& $python ./native/test-window.py $exe --check-local-asr --position-pointer` on a dedicated desktop. The extra step opens Audio → Speech recognition, runs the bundled utterance, checks the saved verdict and ensures no meeting history was created. It uses no audio device.

The local video check needs installed Chrome and Edge, Playwright, pywin32, NumPy, OpenCV and an FFmpeg build with `ddagrab` and libx264. Use an isolated single-display test session without personal content or notifications. It opens a browser with automatic source selection, creates temporary application profiles, registers F24 for the monitor test and stores recordings locally. Close other overlays and leave the pointer outside the test area. Use a fresh output folder for each `--live` run. This option moves the physical pointer to drag the test window and releases the mouse button in a cleanup block. Run it only on an unattended test desktop. Check the protection-off control, every receiver replay and the paired desktop recording. A direct app-window run intentionally reports any backing exposure separately from content leaks.

```powershell
$checks = Join-Path $package.FullName 'screen-checks'
& $python -B ./native/tests/test-share.py $exe $checks
& $python -B ./native/tests/test-share.py $exe $checks --edge
& $python -B ./native/tests/test-share.py $exe (Join-Path $checks 'live-chrome') --live
& $python -B ./native/tests/test-share.py $exe (Join-Path $checks 'live-edge') --live --edge
& $python -B ./native/tests/test-share.py $exe $checks --appearance
& $python -B ./native/tests/test-share.py $exe $checks --document
& $python -B ./native/tests/test-share.py $exe $checks --window
```

## Optional model runtimes

Use **Audio → Speech recognition → Python** to select the interpreter for the selected ASR model. Leave it blank to use separate interpreter overrides. A manually managed compatible local streaming server on loopback port 10097 takes precedence for realtime models. Confirm its model and owner before use. App-managed services use an ephemeral loopback port.

| Task | Environment variable | Dependencies |
|---|---|---|
| Fun-ASR-Nano and Paraformer | `MC_FUNASR_PYTHON` | [FunASR requirements](../../../requirements-funasr.txt) |
| MOSS | `MC_MOSS_PYTHON` | [MOSS requirements](../../../requirements-moss.txt) |
| Whisper | `MC_WHISPER_PYTHON` | faster-whisper, NumPy and compatible CTranslate2 weights. Set `MC_WHISPER_MODEL` to an existing model directory to avoid downloading the default. |
| Embeddings | `MC_E5_PYTHON` | NumPy, tokenizers and onnxruntime. Set `MC_E5_DIR` to an absolute directory containing `tokenizer.json` and `onnx/model_quantized.onnx` from Xenova/multilingual-e5-small. The default directory is `%APPDATA%\MeetingCopilotNative\models\rag`. |

With local runtimes and populated caches, repeat the opt-in ASR check per model. The test wrapper restricts Python socket connections to loopback and requests cached model files. The app itself may download missing ASR weights on first use. E5 is optional and is never downloaded by the app.

```powershell
foreach ($model in 'paraformer-zh-streaming','fun-asr-nano','moss-transcribe-diarize','whisper') {
    $env:MC_TEST_LOCAL_MODEL = $model
    cargo test --locked --manifest-path native/Cargo.toml --lib asr::tests::cached_local_model -- --ignored
    if ($LASTEXITCODE) { throw "Failed local check for $model" }
}
& 'C:/ProgramData/miniconda3/python.exe' -B native/src/asr/test_whisper_language.py
& 'C:/ProgramData/miniconda3/python.exe' -B native/src/asr/test_local_sidecar.py
cargo test --locked --manifest-path native/Cargo.toml --lib cached_near_end_speech -- --ignored
cargo test --locked --manifest-path native/Cargo.toml --lib asr::tests::cached_whisper_auto -- --ignored
cargo test --locked --manifest-path native/Cargo.toml --lib ai::embed::tests::offline_embedding_protocol -- --ignored
```

## Remaining release checks

- Run a long call with a browser and a native meeting client. Test independent microphone and loopback stop, restart, starvation, unplugging, Bluetooth route changes, permissions and the final sentence on exit.
- Check long-running Bailian streaming, live MiMo segments, screenshots, cancellation, translation, proxy settings, E5 quality and the default Whisper model using non-sensitive fixtures. Verify network destinations and charges before enabling real services.
- Validate receiver-side capture as described above. Check a clean install, upgrade, rollback, uninstall, login startup and unsigned installer warnings on a separate profile. Record sustained memory, CPU and latency on the same workload before making performance claims.
- Keep the original release and macOS implementation in place until these checks pass.
