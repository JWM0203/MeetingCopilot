#!/bin/bash
# Reproduce the dyld issue with the exact public release, then replace only the
# bridge in an isolated copy. No real microphone, system audio, or credentials.
set -euo pipefail
cd "$(git rev-parse --show-toplevel)"
root="$PWD"
out="$root/sonoma-compat-results"
mkdir -p "$out"
export MACOSX_DEPLOYMENT_TARGET=14.2
{
  uname -m
  sw_vers
  xcodebuild -version
} | tee "$out/environment.txt"
[[ "$(uname -m)" == "arm64" ]]
[[ "$(sw_vers -productVersion)" == 14.* ]] || { echo "Expected macOS 14; not a valid Sonoma test"; exit 2; }
work="$(mktemp -d)"
trap 'rm -rf "$work"' EXIT
base=https://github.com/JWM0203/MeetingCopilot/releases/download/native-v0.3.0
name=MeetingCopilot-Native-0.3.0-macos-arm64.dmg
curl -fsSL --retry 2 "$base/$name" -o "$work/release.dmg"
printf '%s  %s\n' 9b267135fb9adb95c06b9c719398b3a4573064a1a2ae292bc02a550337da46aa "$work/release.dmg" | shasum -a 256 -c -
hdiutil verify "$work/release.dmg"
mkdir "$work/volume" "$work/original" "$work/candidate"
hdiutil attach -readonly -nobrowse -mountpoint "$work/volume" "$work/release.dmg"
trap 'hdiutil detach "$work/volume" || true; rm -rf "$work"' EXIT
ditto "$work/volume/MeetingCopilot.app" "$work/original/MeetingCopilot.app"
hdiutil detach "$work/volume"
trap 'rm -rf "$work"' EXIT
original="$work/original/MeetingCopilot.app"
candidate="$work/candidate/MeetingCopilot.app"
bridge=Contents/Frameworks/libMeetingBridge.dylib
codesign --verify --strict --deep "$original"
ditto "$original" "$candidate"
nm -u "$original/$bridge" > "$out/original-symbols.txt"
grep -F 'CATapDescriptionC9CoreAudioE18excludingProcesses9deviceUID6stream' "$out/original-symbols.txt"
# A fresh executable launch loads the same dynamic libraries as Finder.
run_demo() {
  python3 - "$1" "$2" <<'PY'
import pathlib, subprocess, sys, struct, json
app=pathlib.Path(sys.argv[1])
out=pathlib.Path(sys.argv[2])
out.mkdir()
frames=out/'frames'
frames.mkdir()
args=[str(app/'Contents/MacOS/MeetingCopilot'), '--demo', '--record', str(frames)]
try:
    with (out/'launch.log').open('wb') as log:
        p=subprocess.run(args, stdout=log, stderr=subprocess.STDOUT, timeout=120)
    code=p.returncode
except subprocess.TimeoutExpired:
    code=124
valid=0
for i in range(48):
    f=frames/f'{i:02}.png'
    if f.exists():
        data=f.read_bytes()
        if len(data)>=24 and data[:8]==b'\x89PNG\r\n\x1a\n' and all(a>=b for a,b in zip(struct.unpack('>II',data[16:24]),(600,360))):
            valid+=1
result={'return_code':code,'valid_frames':valid}
(out/'result.json').write_text(json.dumps(result)+'\n')
print(out.name,result)
if code!=0 or valid!=48:
    print((out/'launch.log').read_text(errors='replace')[-8000:])
    sys.exit(1)
PY
}
run_demo "$original" "$out/original" || echo "Baseline launch failed; retaining full log"
# Compile the same bridge sources and Objective-C object used by cargo build.rs.
cd "$root/native"
xcrun clang -fobjc-arc -arch arm64 -mmacosx-version-min=14.2 -c macos/TapDescription.m -o "$work/TapDescription.o"
xcrun clang -fobjc-arc -arch arm64 -mmacosx-version-min=14.2 -framework Foundation -framework CoreAudio \
  macos/TapDescription.m tests/macos/tap_description_check.m -o "$work/descriptor-check"
"$work/descriptor-check" 2>&1 | tee "$out/descriptor-check.log"
xcrun swiftc -swift-version 5 -O -emit-library -module-name MeetingBridge \
  -import-objc-header macos/TapDescription.h -target arm64-apple-macosx14.2 \
  -Xlinker -install_name -Xlinker @rpath/libMeetingBridge.dylib \
  macos/Bridge.swift macos/Audio.swift macos/Protection.swift "$work/TapDescription.o" -o "$candidate/$bridge"
nm -u "$candidate/$bridge" > "$out/candidate-symbols.txt"
if grep -F 'CATapDescriptionC9CoreAudioE18excludingProcesses9deviceUID6stream' "$out/candidate-symbols.txt"; then
  echo "Regression: incompatible initializer is still imported"; exit 3
fi
codesign --force -s - --timestamp=none "$candidate/$bridge"
codesign --force -s - --timestamp=none "$candidate"
codesign --verify --strict --deep "$candidate"
run_demo "$candidate" "$out/candidate"
