#!/bin/bash
# Developer-only harness. The test dylib cannot record the desktop or microphone.
set -euo pipefail
cd "$(dirname "$0")/../.."
out="$1"
[[ "$out" == /* && ! -e "$out/libMeetingBridge.dylib" ]] || exit 2
mkdir -p "$out"
export MACOSX_DEPLOYMENT_TARGET=14.2
export CARGO_MANIFEST_DIR="$PWD"
export CARGO_PKG_VERSION="$(awk -F'"' '/^version = / {print $2;exit}' Cargo.toml)"
cargo build -j 3 --offline --release --locked --message-format=json > "$out/artifacts.json"
python3 - "$out/artifacts.json" <<'PY'
import json,sys
names=set("meeting_copilot_native eframe raw_window_handle serde_json image semver regex rfd reqwest serde uuid base64 unicode_normalization".split())
libs={}
for line in open(sys.argv[1],encoding="utf8"):
    rec=json.loads(line)
    if rec["reason"]!="compiler-artifact":continue
    name=rec["target"]["name"]
    if name in names:
        for f in rec["filenames"]:
            if f.endswith(".rlib"):libs[name]=f
assert names<=libs.keys(),names-libs.keys()
with open(sys.argv[1]+".args","w",encoding="utf8") as f:
    for key,path in libs.items():print("--extern",key+"="+path,sep="\n",file=f)
PY
xcrun swiftc -swift-version 5 -target "$(uname -m)-apple-macosx14.2" -module-name TestPlayback -emit-library \
    -Xlinker -install_name -Xlinker @rpath/libMeetingBridge.dylib \
    -D MC_FIXTURE macos/Audio.swift macos/Bridge.swift macos/Protection.swift tests/macos/Fixture.swift -o "$out/libMeetingBridge.dylib"
target="${CARGO_TARGET_DIR:-target}/release"
rustc --edition=2021 --crate-name meeting_audio_qa tests/macos/flow.rs \
  -L "dependency=$target/deps" -L "native=$out" -l dylib=MeetingBridge \
  -C lto=thin -C opt-level=s -C codegen-units=8 -C link-arg=-Wl,-rpath,@executable_path -C strip=symbols \
  @"$out/artifacts.json.args" -o "$out/meeting-audio-qa"
nm -gU "$out/libMeetingBridge.dylib" | grep ' _mc_fixture_only$'
/usr/bin/say -v Tingting -r 168 -o "$out/question.aiff" '明天下午三点开项目会，请问我需要提前准备哪些材料？'
afinfo "$out/question.aiff" | grep -i 'duration'
# Run device tests in their own identified app with an explicit audio purpose.
# The release app and this harness do not share permission grants.
bundle="$out/MeetingCopilotAudioTest.app"
mkdir -p "$bundle/Contents/MacOS" "$bundle/Contents/Resources"
cp "$out/meeting-audio-qa" "$out/libMeetingBridge.dylib" "$bundle/Contents/MacOS/"
cp "$out/question.aiff" "$bundle/Contents/Resources/"
cat > "$bundle/Contents/Info.plist" <<'PLIST'
<?xml version="1.0" encoding="UTF-8"?>
<plist version="1.0"><dict>
<key>CFBundleIdentifier</key><string>com.jwm0203.MeetingCopilotAudioTest</string>
<key>CFBundleExecutable</key><string>meeting-audio-qa</string>
<key>CFBundleName</key><string>MeetingCopilot Audio Test</string>
<key>CFBundleVersion</key><string>1</string>
<key>CFBundlePackageType</key><string>APPL</string>
<key>NSAudioCaptureUsageDescription</key><string>Capture only the synthetic speech played by this test for a transcription check.</string>
</dict></plist>
PLIST
plutil -lint "$bundle/Contents/Info.plist"
codesign -s - --timestamp=none --force "$bundle/Contents/MacOS/libMeetingBridge.dylib"
codesign -s - --timestamp=none --force "$bundle"
codesign --verify --strict --deep "$bundle"
