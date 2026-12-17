# Native Windows preview validation

Local Windows 11 x64 checks, 2026-12-17. The native client is developed on `codex/windows-native`. The Electron baseline is `8989e0e`, followed by the input and package fixes in `78f4b97`. The release channel still serves the existing client.

## What ran

| Area | Evidence | Limits |
|---|---|---|
| Rust | 44 default library tests and 23 desktop tests passed with the checked-in lock file. Formatting and Clippy passed with warnings denied. | Six additional tests need desktop composition or model files. They were exercised separately as described below. |
| Windows | All 11 platform tests passed, including three opt-in tests. Covered display-affinity readback, glass changes, rectangle selection and cancellation, in-memory JPEG crop, shortcut validation, event wake-up, DPAPI rejection of malformed input and startup command quoting. | No sign-in registry edits. Real hotkey conflicts, mixed-DPI region drags and tray clicks still require a human test. |
| Input and speech | Fourteen default ASR tests passed. Local HTTP and WebSocket fixtures checked headers, task framing, end-of-stream flush, silence and error handling. Independent stop flags, resampling, startup failure and speech detection were exercised. | No physical microphone, output device or paid cloud request was used. |
| Local speech inference | One opt-in test was run with each of four cached models. The bundled 1.38-second Chinese utterance was queued before the model loaded. The synthetic input ended and the production decoder drained the queue. All four returned “测试” with optional punctuation. | Paraformer also returned a partial. Paraformer, Fun-ASR-Nano and MOSS used CUDA. Whisper used a cached **large-v3** override with CPU INT8. The default **large-v3-turbo** checkpoint remains unverified. This is a smoke test, not an accuracy benchmark. |
| Models and files | All 18 AI tests passed including one opt-in inference protocol check. Covered streaming, cancellation, proxy separation, provider errors, prompts, memo, prewarm, PDF/DOCX/text, scoped retrieval and index invalidation. | Provider tests used local fixtures. A synthetic ONNX model tested the embedding interface and normalization. E5 relevance remains unmeasured. |
| Sessions | Tests cover optional legacy fields, malformed input, speaker separation, delayed results, cancellation, switching meetings, delete/undo, changing ASR providers before saving and retaining protection warnings. | Legacy credentials are entered again. Use a copy of the old sessions file. A new profile can coexist with the old app. |
| Controls and setup | Tested slider dragging and release, all four presets with English and Chinese labels, the independent blur toggle, setup progress across restarts, saved test results, key changes, the 200-answer limit and cancellation of automatic translation changes. A catalog test compares all nine built-in role/endpoint/model triples with the original TypeScript directory. | A connection verdict only covers the tested settings. A saved timestamp is historical. No UI interactions sent paid traffic. |
| Automatic language | Three Python tests covered confidence thresholds, missing evidence and explicit language. One Rust test covered stream independence, interim speech and the 1,200 ms threshold. An additional offline large-v3 test switched from “Test” to “测试” within one model process. | This is a two-clip check. Code-switching accuracy in live conversations and the default checkpoint remain open. |
| Existing desktop | `npm run verify` passed with 567 tests, type checks and build. `npm run test:python` passed with eight tests. | These cover the Electron client and shared helpers. |
| Packaging | The unsigned preview was installed twice in an isolated path containing spaces and Chinese characters. All eight payload files matched the ZIP. The installed program launched on a temporary profile. Uninstall preserved an unrelated file. | The `/SMOKE` mode skips Start menu and uninstall registry integration. Reinstalling the same build does not certify upgrades from another version. |

## Local build measurements

The x64 preview installer measured 3,584,344 bytes (3.42 MiB), the portable ZIP 4,743,993 bytes (4.52 MiB), and the application executable 10,384,384 bytes (9.90 MiB). Both distribution SHA-256 values were recalculated against the generated manifest. These sizes exclude model weights and Python runtimes.

One normal-mode launch used an empty isolated profile with setup completed, protection enabled and global shortcuts disabled. A visible window was detected after 427 ms. Three four-second idle samples showed a 138.9–139.4 MiB working set, 169.1–169.6 MiB private bytes and no child processes. A visible window does not establish readiness for input or model inference. These observations do not establish a performance improvement over the legacy client.

The Windows preview workflow covers formatting, Clippy, Python language selection, default Rust tests and the portable payload. Its hosted run is outstanding. Local installation and composition tests require an interactive Windows session.

## Appearance and setup

The packaged application ran on Windows 11 with a 1,175 × 700 client area at 125% scaling. The normal-mode test used a disposable encrypted profile. It switched blur off and back on, then selected 15%, 80%, 100% and 55%. Each step read the persisted alpha and blur flag. Windows returned backdrop type 3 (transient) when enabled and 1 (none) when disabled or opaque. On this system every attribute read succeeded. The setting was preserved at 100%. This verifies compositor selection on this machine. Perceived blur depends on Windows configuration. The three offline demo scenes use local backgrounds rendered from the HTML prototype without any HTML controls.

The fixture also started a fresh setup, navigated from Plan to Models and saved progress. A new process resumed at Models, continued through Audio and Review, and finished with all four credential fields empty. The device meter was left off. The smoke profile disabled global shortcut registration.

The [side-by-side comparison](comparison.png) pairs the approved HTML prototype on the left with a native framebuffer on the right at matched size. The [feature audit in Chinese](PARITY.zh-CN.md) lists remaining differences and release checks by task.

## The shield and screen sharing

The top bar has a single shield icon. The preference in the popover takes effect after a full exit. A dot marks a pending change. Windows readback determines the current state independently. The HTML and Rust demos cannot verify protection.

The Windows test starts the built app with an isolated profile and disabled global shortcuts. It posts pointer events to that window alone, toggles the shield and relaunches. The three affinity readings were 17, 0 and 17. The setting survived each restart. The app window kept its original value immediately after each toggle.

The opt-in compositor check waits for hover, opens the shield popup and compares visible top-level windows with the startup set. The only additional baseline window is winit's untitled thread event target. No new top-level window appeared. Two system-color patches were placed behind the test surface in turn. The GDI probe read one pixel each under the menu and main panel. Both locations followed the underlying patch with protection enabled. Neither followed it with protection disabled. No captured frames or user pixels were saved. This covers one local Windows capture path.

Before releasing, repeat with a second machine receiving a meeting share and with a recorded replay. Start with protection off and verify the receiver can see a harmless test marker. Reopen with protection on and check hover, keyboard focus, dropdowns, settings, region selection, hide/restore, multiple monitors and DPI changes. Test entire-display and individual-window sharing. Check system dialogs and input methods separately.

## Reproduce from the repository root

Use PowerShell 7, Rust MSVC x64 with the C++ Build Tools and Windows SDK, plus NSIS for the installer. The scripts create local outputs under `release/native/<timestamp>`. The ZIP contains the native binary, license, two requirements files and four local ASR service files. No Python runtime or weights are bundled.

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
