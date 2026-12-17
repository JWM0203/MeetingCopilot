# Native Windows preview validation

Local Windows 11 x64 checks, 2026-12-17. The native client is developed on `codex/windows-native`. The Electron baseline is `8989e0e`, followed by the input and package fixes in `78f4b97`. The release channel still serves the existing client.

## What ran

| Area | Evidence | Limits |
|---|---|---|
| Rust | 53 default library tests and 32 desktop tests passed with the checked-in lock file. Formatting and Clippy passed with warnings denied. | Eight opt-in tests cover Windows composition, real devices and model files. The local inference results below come from the earlier model checks. |
| Windows | All 11 platform tests passed, including three opt-in tests. Covered display-affinity readback, glass changes, rectangle selection and cancellation, in-memory JPEG crop, shortcut validation, event wake-up, DPAPI rejection of malformed input and startup command quoting. | No sign-in registry edits. Real hotkey conflicts, mixed-DPI region drags and tray clicks still require a human test. |
| Input and speech | Twenty-three default ASR tests passed. Local HTTP and WebSocket fixtures checked headers, task framing, end-of-stream flush, silence and error handling. Independent stop flags, resampling, startup failure and speech detection were exercised. | Physical device results are below. No paid provider requests were made. |
| Local speech inference | One opt-in test was run with each of four cached models. The bundled 1.38-second Chinese utterance was queued before the model loaded. The synthetic input ended and the production decoder drained the queue. All four returned “测试” with optional punctuation. | Paraformer also returned a partial. Paraformer, Fun-ASR-Nano and MOSS used CUDA. Whisper used a cached **large-v3** override with CPU INT8. The default **large-v3-turbo** checkpoint remains unverified. This is a smoke test, not an accuracy benchmark. |
| Models and files | All 18 AI tests passed including one opt-in inference protocol check. Covered streaming, cancellation, proxy separation, provider errors, prompts, memo, prewarm, PDF/DOCX/text, scoped retrieval and index invalidation. | Provider tests used local fixtures. A synthetic ONNX model tested the embedding interface and normalization. E5 relevance remains unmeasured. |
| Sessions | Tests cover optional legacy fields, malformed input, speaker separation, delayed results, cancellation, switching meetings, delete/undo, changing ASR providers before saving and retaining protection warnings. | Legacy credentials are entered again. Use a copy of the old sessions file. A new profile can coexist with the old app. |
| Controls and setup | Tested slider dragging and release, all four presets with English and Chinese labels, the independent blur toggle, setup progress across restarts, saved test results, key changes, the 200-answer limit and cancellation of automatic translation changes. A catalog test compares all nine built-in role/endpoint/model triples with the original TypeScript directory. | A connection verdict only covers the tested settings. A saved timestamp is historical. No UI interactions sent paid traffic. |
| Automatic language | Three Python tests covered confidence thresholds, missing evidence and explicit language. One Rust test covered stream independence, interim speech and the 1,200 ms threshold. An additional offline large-v3 test switched from “Test” to “测试” within one model process. | This is a two-clip check. Code-switching accuracy in live conversations and the default checkpoint remain open. |
| Existing desktop | `npm run verify` passed with 567 tests, type checks and build. `npm run test:python` passed with eight tests. | These cover the Electron client and shared helpers. |
| Packaging | The unsigned preview was installed twice in an isolated path containing spaces and Chinese characters. All nine payload files matched the ZIP. The installed program launched on a temporary profile. Uninstall preserved an unrelated file. | The `/SMOKE` mode skips Start menu and uninstall registry integration. Reinstalling the same build does not certify upgrades from another version. |

## Local build measurements

The x64 preview installer measured 3,741,919 bytes (3.57 MiB), the portable ZIP 4,956,493 bytes (4.73 MiB), and the application executable 10,841,088 bytes (10.34 MiB). Both distribution SHA-256 values were recalculated against the generated manifest. These sizes exclude model weights and Python runtimes.

One normal-mode launch used an empty isolated profile with setup completed, protection enabled and global shortcuts disabled. A visible window was detected after 273 ms. Three four-second idle samples showed a 138.9 MiB working set, 170.1 MiB private bytes and no child processes. A visible window does not establish readiness for input or model inference. These observations do not establish a performance improvement over the legacy client.

The Windows preview workflow covers formatting, Clippy, Python language selection, default Rust tests and the portable payload. Its hosted run is outstanding. Local installation and composition tests require an interactive Windows session.

## Appearance and setup

The packaged application ran on Windows 11 with a 1,175 × 700 client area at 125% scaling. The normal-mode test used a disposable encrypted profile. It switched blur off and back on, then selected 15%, 80%, 100% and 55%. Each step read the persisted alpha and blur flag. Windows returned backdrop type 3 (transient) when enabled and 1 (none) when disabled or opaque. On this system every attribute read succeeded. The setting was preserved at 100%. This verifies compositor selection on this machine. Perceived blur depends on Windows configuration. The three offline demo scenes use local backgrounds rendered from the HTML prototype without any HTML controls.

The fixture also started a fresh setup, navigated from Plan to Models and saved progress. A new process resumed at Models, continued through Audio and Review, and finished with all four credential fields empty. The device meter was left off. The smoke profile disabled global shortcut registration.

The [side-by-side comparison](comparison.png) pairs the approved HTML prototype on the left with a native framebuffer on the right at matched size. The [feature audit in Chinese](PARITY.zh-CN.md) lists remaining differences and release checks by task.

## Microphone signal path

The microphone now uses [Sonora 0.3.0](https://docs.rs/crate/sonora/0.3.0) in the Rust capture worker. Both the meter and recognition receive the same processed 10 ms, 16 kHz mono blocks. A private WASAPI reference from the default render endpoint feeds the echo canceller even with system transcription off. The processor bounds queued reference audio to 100 ms. Reference loss drains the partial block, keeps noise suppression and adaptive digital gain active and changes the status in Audio. The reference has no transcription destination. Stop and reopen the mic after restoring the playback device. This path leaves the system input and playback levels unchanged.

| Check | Measurement and boundary |
|---|---|
| Physical microphone preview | The default mic ran for three seconds, reported 298 frames and 28 meter updates, enabled the reference and stopped. The test uses an invalid recognition backend so it cannot rely on a working ASR service. |
| One physical speaker test | The Realtek array and default playback reference ran for 10.20 s and 10.21 s. A 9.825 s low-level English/Chinese fixture played once. The same captured samples went to both processors. After a three-second adaptation interval, the measured playback-correlated component was −52.82 dBFS raw, −46.41 dBFS with noise suppression and digital gain, and −77.92 dBFS with echo cancellation added. The last two differ by **31.50 dB** before rounding. This estimates coherent leakage in one room. It does not establish voice quality, intelligibility or performance on other devices. Only numeric results were retained. |
| Repeatable offline fixtures | Steady noise fell by 9.56 dB and quiet speech rose by 8.77 dB in separate synthetic inputs. A two-tap echo simulation measured 60.22 dB additional attenuation against the same noise/gain control. Near speech remained present during double talk. These figures are specific to the fixtures. |
| Failure and shutdown | Tests exercise unavailable references, stale and future packets, capture overflow, pending partial frames, independent stop, reopening, resource release and absence of playback-only samples in the mic path. |

The room test is ignored by default and requires `MC_PLAY_TEST_SIGNAL=1` in addition to explicitly selecting `asr::input::room_test::real_room_echo`. Run only with permission to use the microphone and play sound. `MC_ROOM_MIC` optionally names the endpoint. Use the standard offline test suite for silent verification.

## The shield and screen sharing

The top bar has a single shield icon. The preference in the popover takes effect after a full exit. A dot marks a pending change. Windows readback determines the current state independently. The HTML and Rust demos cannot verify protection.

The Windows test starts the built app with an isolated profile and disabled global shortcuts. It posts pointer events to that window alone, toggles the shield and relaunches. The three affinity readings were 17, 0 and 17. The setting survived each restart. The app window kept its original value immediately after each toggle.

The opt-in compositor check waits for hover, opens the shield popup and compares visible top-level windows with the startup set. The only additional baseline window is winit's untitled thread event target. No new top-level window appeared. Two system-color patches were placed behind the test surface in turn. The GDI probe read one pixel each under the menu and main panel. Both locations followed the underlying patch with protection enabled. Neither followed it with protection disabled. No captured frames or user pixels were saved. This covers one local Windows capture path.

### Receiver and recording results

The initial monitor test reproduced a solid black rectangle after hide and restore despite display affinity 17. Protected hide now uses DWM cloaking and disables keyboard input on the hidden surface. The tray and hotkey event windows remain active. The regression uses two pairs of targeted F24 hotkey messages to the test process and checks local hit testing, input state, receiver video and the decoded recordings after each transition. It does not press a physical key or change the live shortcut settings.

The packaged normal app ran with a temporary profile on one Windows 11 display at 2560 × 1600 and 125% scaling. The sender used the browser’s monitor capture API. Only a guarded 1304 × 828 area containing the app, a blue backing and a moving white marker was passed to the local WebRTC peer. An independent browser recorded the received stream as VP8. FFmpeg recorded the same test area separately via DXGI Desktop Duplication to H.264. There was no audio track. No conferencing account, remote computer or external participant was used.

| Sender → receiver | Protection off | Protection on | Independent desktop recording, protection on |
|---|---|---|---|
| Chrome 158.0.8127.108 → Edge 142.0.3595.53 | App visible, 226 decoded frames | 225 frames, no app pixels detected | 186 frames, no app pixels detected |
| Edge 142.0.3595.53 → Chrome 158.0.8127.108 | App visible, 225 decoded frames | 225 frames, no app pixels detected | 186 frames, no app pixels detected |

The recordings contained all 17 marker positions covering the main window, hovering, shield, opacity and frost controls, settings, ASR dropdown, keyboard navigation and two hide/restore cycles. The detector compares the central panel against the backing with a per-channel compression tolerance of 36. Even a single outlying pixel fails the monitor check. A pointer appeared in one earlier trial and triggered the detector. The fixture now tries to position the panel away from the pointer. The tests leave the user's mouse settings unchanged.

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

Close the demo before running the interactive checks. The smoke harness needs Python with pywin32. The recording script needs FFmpeg and ffprobe. It replaces the README assets from 41 application-rendered frames.

```powershell
$python = 'C:/ProgramData/miniconda3/python.exe'
./native/test-package.ps1 -PackageDirectory $package.FullName -Python $python
& $python ./native/test-window.py $exe --check-compositor
./native/record-demo.ps1 -Executable $exe
```

The local video check needs installed Chrome and Edge, Playwright, pywin32, NumPy, OpenCV and an FFmpeg build with `ddagrab` and libx264. Use an isolated single-display test session without personal content or notifications. It opens a browser with automatic source selection, creates temporary application profiles, registers F24 for the monitor test and stores recordings locally. Close other overlays and leave the pointer outside the test area. Check the protection-off control, every receiver replay and the paired desktop recording. A direct app-window run intentionally reports any backing exposure separately from content leaks.

```powershell
$checks = Join-Path $package.FullName 'screen-checks'
& $python -B ./native/tests/test-share.py $exe $checks
& $python -B ./native/tests/test-share.py $exe $checks --edge
& $python -B ./native/tests/test-share.py $exe $checks --appearance
& $python -B ./native/tests/test-share.py $exe $checks --document
& $python -B ./native/tests/test-share.py $exe $checks --window
```

## Optional model runtimes

Use **Audio → Python** to select the interpreter for the selected ASR model. Leave it blank to use separate interpreter overrides. A manually managed compatible local streaming server on loopback port 10097 takes precedence for realtime models. Confirm its model and owner before use. App-managed services use an ephemeral loopback port.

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
cargo test --locked --manifest-path native/Cargo.toml --lib asr::tests::cached_whisper_auto -- --ignored
cargo test --locked --manifest-path native/Cargo.toml --lib ai::embed::tests::offline_embedding_protocol -- --ignored
```

## Remaining release checks

- Run a long call with a browser and a native meeting client. Test independent microphone and loopback stop, restart, starvation, unplugging, Bluetooth route changes, permissions and the final sentence on exit.
- Check both live cloud speech routes, real provider streaming, screenshots, cancellation, translation, proxy settings, E5 quality and the default Whisper model using non-sensitive fixtures. Verify network destinations and charges before enabling real services.
- Validate receiver-side capture as described above. Check a clean install, upgrade, rollback, uninstall, login startup and unsigned installer warnings on a separate profile. Record sustained memory, CPU and latency on the same workload before making performance claims.
- Keep the original release and macOS implementation in place until these checks pass.
