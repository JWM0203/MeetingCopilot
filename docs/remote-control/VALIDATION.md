# Remote Control engineering notes

## Native 0.3.0

Windows and macOS share the Rust modules and embedded browser assets under `native/src/remote`. The remote feature remains opt-in and experimental. See the [user guide](README.md) or [中文指南](README.zh-CN.md).

| Check | Result and scope |
| --- | --- |
| Windows x64 | 137 Rust tests passed, 10 ignored. Formatting and Clippy with warnings denied passed. The installer test covered initial install, reinstall, persisted capture-protection state in both directions and uninstall with a preserved sentinel. |
| Invitations | Two isolated launches produced different QR invitation values after ignoring their loopback ports. The waiting panel displays the exact URL encoded in its QR. An isolated egui input test on the copy control emitted one matching clipboard command per click in both languages. The test did not access the system clipboard. |
| Browser lifecycle | Packaged Windows app with Chromium and an isolated profile. Invalid Host and Origin, reused invitations and commands without permission were rejected. Rejection and unused-invite expiry closed the listener. Separate grants, heartbeat timeout, resync, meeting changes and revocation were exercised without a live microphone. |
| Internet pairing | Two read-only runs on wired Ethernet and WLAN reached the service notice, paired, reconnected and cleared the browser on revoke. Recovery took 5.77 s in the first run and 3.20 s in the final Windows distribution after compiler path remapping. These are individual samples. Two adapters with the same private prefix and gateway address needed destination-specific routing in the test harness. Merely binding the test clients to those addresses did not consistently reach the relay. The temporary routes were removed. |
| macOS | [Intel and Apple silicon jobs](https://github.com/JWM0203/MeetingCopilot/actions/runs/50225402038) built the same Rust source on each target CPU. Each passed 131 tests with 6 ignored, extracted the archive, verified the ad hoc signature and CPU type of both executable and bridge, launched the app and checked 48 offline demo frames. These jobs did not test a user's Keychain, microphone, real sharing or a cloud session hosted on macOS. |
| Scope | [Repository CI](https://github.com/JWM0203/MeetingCopilot/actions/runs/50225402257) also passed on Windows, Linux and both Mac architectures. The paid synthetic speech tests below used the Windows preview before version metadata, installer naming and a copy-link control changed. No cloud credentials are required for the offline package tests. |

The GIF uses the embedded page with scripted meeting data in two separate viewport sizes. It shows the layouts available to one paired tab. Both documentation QR images contain public GitHub guide URLs.

## Internet preview on Windows, 2026-12-18

These observations are from a Windows-hosted preview. LAN and loopback modes operate independently of the internet relay.

- The opt-in WAN button launches a pinned, noninteractive OpenSSH reverse forward to [tunnl.gg](https://tunnl.gg/docs). Its destination is one random IPv4 loopback listener. There is no permanent service. The public URL contains a five-minute one-use invitation, not a meeting or a decryption key. A connected browser must be confirmed separately on desktop. A visitor may see the provider's normal first-visit notice.
- The provider terminates HTTPS and serves the web code, so the user must trust it for script integrity. Signaling metadata and the initial URL are visible to it. The WebSocket uses an additional layer of encryption for audio, commands and meeting data. The clients derive separate AES-GCM keys and a comparison code from a fresh P-256 exchange via HKDF. Check all six digits. Reconnect proofs are HMACs bound to the new public keys. The original browser capability remains in memory. This is an experimental protocol, not an independently audited secure messenger.
- A localhost.run trial was abandoned after observing long page loads and stalled PCM. Only tunnl.gg is in the current WAN implementation. Free service availability, domains, warning pages, traffic limits and client compatibility can change. If the reverse tunnel exits, start a new pairing. The verified reconnect scenario is an interruption of the browser connection while that tunnel remains alive.
- The two physical Windows adapters used the same private prefix with separate gateways. Independent, source-bound HTTPS checks returned different public egress addresses. We verified the child SSH socket on USB Ethernet and browser HTTPS and WSS on WLAN. Only the test runner used short-lived destination-specific host routes to disambiguate egress. These were removed. The product never changes system routes.
- Chromium followed the standard service notice in a fresh profile with default certificate verification. Read-only pairing, reconnect and revocation passed. Two paid synthetic tests then passed. The second used the local preview executable, with a simulated microphone, Aliyun streaming ASR and DeepSeek. Recognition and translation of the full question about the blue sky were checked after restarting capture. The answer referenced scattering or wavelength. Recovery after connectivity was restored took 3.30 seconds for capture and 3.20 seconds for the answer in that run. Three sends of the same request resulted in one saved turn. The browser cleared on revocation. The automated runs did not cover mobile hardware or carrier handoffs during a call.
- For a controlled Windows rerun set MC_RELAY_SOURCE_IPV4 to the desktop adapter address, MC_TEST_BROWSER_IP and MC_TEST_BROWSER_IFINDEX to the other adapter and MC_TEST_WAN_DIR to an empty scratch directory. Run python native/test-remote.py EXE --wan for a dry run or add --cloud for a billable synthetic test. The runner writes the public hostname to host.txt. Supply one of its routable IPv4 addresses in edge.txt within 25 seconds. Both that address and the provider notice site must route through the browser adapter. The runner restricts CONNECT to these two HTTPS origins and verifies the bound adapter and remote peer. No invitation URL is logged. Windows tests passed 137 with 10 ignored, plus Clippy with warnings denied.

## LAN data path

- `native/src/remote/panel.rs` contains the desktop approval and capability controls. `lan.rs` lists candidate private addresses on demand. The selected IP gets a single-use signing key and a separate in-memory TLS server key. The public certificate can be exported to a test device. Neither a trust store nor a firewall is modified.
- `remote/net.rs` serves the embedded files and one WSS endpoint. It checks Host and Origin, bounds connection count, frame size, rate and queues, and does not have access to the user profile. An invitation in a URL fragment is removed from the address bar, expires after 60 seconds and is consumed once. A separate in-memory resume secret survives short outages in that tab.
- `remote/web/frames.js` encodes 20 ms of mono signed PCM16 per binary message. The header is ASCII MCR1 followed by four little-endian u32 fields for stream ID, sequence number, sample rate and first sample index. At 48 kHz this is 97,000 bytes/s including the header, before WebSocket, TLS and IP overhead. Control and audio share an ordered connection. Congestion or discontinuous input stops capture.
- `native/src/asr/browser.rs` validates the frame and sample clocks. The existing `dsp::Mono` converts audio to 16 kHz. The same ASR engine, `Desk::forward_audio`, translation and selected-segment reply code handle local and remote input. The microphone slot tracks its originating meeting while the engine drains. A transcript deletion invalidates late input.
- `remote/mod.rs` runs on the desktop event loop. It sends bounded snapshots of up to 60 recent utterances and the latest eligible reply. Snapshots coalesce for slow readers. Request IDs deduplicate replies. Disconnect stops the stream and the browser tracks. The current tab retries for roughly 85 seconds and the host permits a short reconnect for 90 seconds after detecting loss. No audio replay or unattended microphone restart.
- API settings remain in desktop storage. The website does not receive service URLs or credentials. Matching credentials in local test artifacts would fail the separate local preflight. Never publish an operator's private configuration, TLS files, recordings or join links.

## Reproduce

From the repository root on Windows with Rust, the Windows SDK, PowerShell 7 and a visible desktop, run the following commands. The test script needs Python 3.10 or newer, pywin32, psutil, numpy, Pillow with window capture, zxing-cpp, cryptography and Playwright Chromium. Keep the isolated test window unobstructed.

```powershell
cargo test --locked --manifest-path native/Cargo.toml
cargo clippy --locked --manifest-path native/Cargo.toml --all-targets -- -D warnings
./native/build-windows.ps1 -PortableOnly
$exe = (Resolve-Path native/target/release/meeting-copilot-native.exe).Path
python native/test-remote.py $exe
python native/test-remote.py $exe --reject
python native/test-remote.py $exe --expiry
```

Use the Cargo target directory reported by Cargo if a custom target directory is in use. The dry checks use a fresh empty profile. The cloud test is a separate opt-in command, `python native/test-remote.py $exe --cloud`. It checks the original encrypted profile's hash, copies only the existing Aliyun streaming and DeepSeek text provider slots into a temporary encrypted test profile, and uses a synthetic Microsoft Huihui voice through Chromium's fake capture device. It incurs provider charges. It does not open hardware input or play sound through the speakers. The loopback test browser pins its temporary leaf key. Its connection fault injector only forwards TLS to this test process.

On macOS, use Apple Command Line Tools, Rust and the relevant installed Rust targets. The build script checks both the executable and the Swift bridge and applies an ad hoc signature.

```bash
cargo test --release --locked --manifest-path native/Cargo.toml
MC_MAC_ARCH=x86_64 bash native/build-macos.sh
MC_MAC_ARCH=arm64 bash native/build-macos.sh
```

## Evidence from the earlier local trial

| Check | Observed result |
| --- | --- |
| Rust tests | Windows x64 passed 130, ignored 10. Intel macOS 15.4 passed 124, ignored 6. No failures in either suite. |
| Browser input and cloud services | Chromium, a synthetic Chinese question, the configured Aliyun streaming service and DeepSeek translation and answer. Browser text and translation matched the desktop session. The brief answer matched the start of the stored response. |
| Interrupted capture and generation | In the final LAN run, a Windows browser used an isolated SSH forward through the Intel Mac back to the selected Windows Wi-Fi address. Dropping this path during capture and again during generation resulted in observed resync times of 1.25 s and 1.24 s after restoring connectivity. These are individual measurements. Interrupted speech can produce a partial utterance. Manual restart produced the full question. Three sends of one request ID yielded one persisted answer. |
| Network interfaces | The Mac directly verified the exported certificate, HTTPS, WSS, approval, read-only capabilities, ping and leave on Wi-Fi. Direct access to the USB network failed. A temporary UU SSH relay passed for that interface. The relay is a test tool only. Tests used explicit process-local trust with OpenSSL 3 and macOS Security verification. The system Python linked against LibreSSL 2.8.3 rejected IP name constraints. The app kept those constraints. |
| Control and privacy | Wrong Host and Origin returned 403. Invite replay, unapproved commands and denied audio were rejected. Tests covered expiry, rejection, a stalled connection, permission changes, meeting switch, listener teardown and desktop revocation. WebKit on Windows tested layout, pairing, reconnect and leave. That build lacks microphone APIs and its mic action was disabled. |
| Mac | The Intel build produced 48 application-rendered demo frames after installation. An isolated service harness used synthetic PCM and mock providers on the Mac. The Intel and arm64 bundles passed local signature, architecture and archive checks. The arm64 package was cross-compiled. |
| Remaining hardware tests | iPhone Safari and Android Chrome trust, audio, interruptions, lock behavior and sustained use. The newer release jobs above exercised Apple silicon directly. A fresh Mac login-Keychain cloud run and a full device matrix are outside the automated checks. |

## Dependencies and rollback

Direct additions or expanded features use Axum, Hyper, hyper-util and Tokio under MIT, tokio-rustls, rcgen, qrcode, time and uuid under MIT or Apache-2.0, if-addrs under MIT or BSD-3-Clause, and ring under Apache-2.0 and ISC. See `native/Cargo.lock` for versions.

To stop sharing, revoke in the desktop panel. If you installed a test LAN certificate, invalidate it on the computer and remove it from the receiving device as well. For a full rollback, quit the application, restore the previous executable or app bundle from the private machine backup, and leave the existing user profile in place. Switching source branches has no effect on an installed executable.
