# Connect a phone to MeetingCopilot

[简体中文](README.zh-CN.md) · [Download the native app](https://github.com/JWM0203/MeetingCopilot/releases/tag/native-v0.3.0) · [Project](../../README.md)

Use your phone to follow captions, check translations or ask for a reply. You can also use it as a microphone. Keep MeetingCopilot running on Windows or macOS. Choose speech recognition in **Settings → Audio** and check your translation and answer models. Cloud providers may charge for use.

![One example conversation shown in wide and narrow browser layouts](remote.gif)

The two layouts show the same scripted example. Each session pairs one browser tab. The web controls currently use Chinese.

## Pair over mobile data or another Wi-Fi network

1. Open a meeting on the desktop. Pause desktop capture if you plan to use the browser microphone. Open **Settings → More → Connect browser · Experimental → Internet**. Read the relay notice, then select **Start internet pairing**. You need the OpenSSH client and outbound access to the relay.
2. Scan the QR code within five minutes, or select **Copy link** and open it in a browser you control. An internet link looks like `https://<temporary-host>.tunnl.gg/pair/<one-time-invite>`. On first visit, check the hostname against the desktop before choosing **Continue to site** on the provider's notice. Stop on certificate errors. No certificate installation or API key entry is required.
3. Match all six digits and click **Confirm** on the computer. If the numbers differ or someone else connected first, reject the request and start again. The browser starts in read-only mode.
4. Enable **Allow browser microphone**, **Allow questions** and **Translate new speech** individually as needed. On the phone tap **网页麦克风** and review the audio destination. Grant microphone access and wait for **收音中**. Keep the tab in the foreground. This captures your microphone, not the internal call audio of another app.
5. Tap a transcript line and **回答选中句** to get a reply. Switch tabs at the top on a small screen. Select **Revoke** on the computer to end the session.

Each pairing generates a fresh invitation. The QR and text link contain the same address. Copying it again does not extend its life. It disappears from the panel after redemption. Keep it out of screenshots, group chats and shared clipboard histories.

## Pick the right connection

| Mode | When to use it | One-use invitation |
| --- | --- | --- |
| Internet | Mobile data or another network, via a temporary third-party relay | 5 minutes |
| LAN · Phone | Direct private network with a trusted certificate | 60 seconds |
| Local test | Development on the desktop's loopback interface | 60 seconds |

**Internet** uses an outbound OpenSSH tunnel to [tunnl.gg](https://tunnl.gg/docs) only when requested. The relay serves the page and its scripts. It sees the invitation URL and connection metadata. Audio, commands and meeting data use an additional layer of encryption. Use this experimental option only if you trust the relay to deliver the web app. Availability and service limits can change.

**LAN** requires a reachable adapter and a certificate that the phone trusts for that IP address. Prefer an existing trusted certificate. For controlled testing, export only the public `.cer` to your own device and verify the SHA-256 fingerprint directly against the desktop. Installing a root certificate changes device trust. If you cannot verify it, stop. Never bypass certificate warnings. Start pairing, scan and compare the six digits as above. Revoke when done, invalidate the temporary identity and remove any test certificate or profile from the phone. Quitting or expiry does not remove an installed trust entry.

For an existing LAN certificate, set `MC_REMOTE_BIND` to the exact private IPv4 address, `MC_REMOTE_CERT` to the PEM chain with a matching IP SAN and `MC_REMOTE_KEY` to the private key path. Keep the key on the desktop. Run `python native/tests/rc_tls_check.py` from the repository root with Python 3.9+ and cryptography 42+ before starting the app. Choose **Start pairing**. This offline check cannot confirm phone trust or network reachability.

## After a connection drops

![Synthetic speech interrupted and then restarted, with translation and a reply](browser.png)

The first line was cut short by a test outage. After reconnecting, the tester restarted the microphone and repeated the full question. No audio from the gap was replayed.

- Keep the original tab open. It retries for about 85 seconds. The desktop allows about 90 seconds after detecting the drop. It restores permissions, up to 60 recent utterances and the current eligible reply. Tap the microphone again to resume.
- If the tunnel exits, the tab reloads, the meeting changes or the reconnect period ends, start a new pairing. Backgrounding the page can stop capture.
- The desktop keeps provider credentials and meeting records. Cloud speech receives audio and the selected models receive the text and context they need. Get the participants' consent. Desktop capture protection does not cover a browser tab shared on another screen.

[Engineering and validation notes](VALIDATION.md)
