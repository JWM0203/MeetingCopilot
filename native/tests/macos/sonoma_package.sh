#!/bin/bash
# Full native build, drag-installer packaging and offline launch on real Sonoma.
set -euo pipefail
cd "$(git rev-parse --show-toplevel)"
root="$PWD"
export MACOSX_DEPLOYMENT_TARGET=14.2
export RUSTUP_TOOLCHAIN=1.95.0
out="$root/sonoma-package-results"
mkdir -p "$out"
{
  uname -m
  sw_vers
  xcodebuild -version
  rustup --version
} | tee "$out/environment.txt"
[[ "$(uname -m)" == arm64 && "$(sw_vers -productVersion)" == 14.* ]]
rustup toolchain install "$RUSTUP_TOOLCHAIN" --profile minimal
cargo test --release --locked --manifest-path native/Cargo.toml 2>&1 | tee "$out/rust-tests.log"
MC_OUTPUT="$out/packages" bash native/build-macos.sh
archive=("$out"/packages/*/*-macos-arm64.zip)
[[ ${#archive[@]} == 1 && -f "${archive[0]}" ]]
work="$(mktemp -d)"
trap 'rm -rf "$work"' EXIT
ditto -x -k "${archive[0]}" "$work/extracted"
python3 -m venv "$work/venv"
"$work/venv/bin/python" -m pip install --only-binary=:all: --require-hashes -r native/macos/dmg-requirements.txt
image="$out/$(basename "${archive[0]}" .zip).dmg"
cp "${archive[0]}" "$out/"
"$work/venv/bin/python" native/macos/package_dmg.py "$work/extracted/MeetingCopilot.app" "$image" "$work/Applications/MeetingCopilot.app" arm64
app="$work/Applications/MeetingCopilot.app"
codesign --verify --strict --deep "$app"
nm -u "$app/Contents/Frameworks/libMeetingBridge.dylib" > "$out/symbols.txt"
if grep -F 'CATapDescriptionC9CoreAudioE18excludingProcesses9deviceUID6stream' "$out/symbols.txt"; then
  echo "Regression: incompatible initializer imported"; exit 3
fi
export APP="$app" FRAMES="$work/frames"
mkdir "$FRAMES"
python3 - <<'PY' | tee "$out/launch-result.txt"
import os, pathlib, subprocess, struct
app=pathlib.Path(os.environ['APP'])
frames=pathlib.Path(os.environ['FRAMES'])
subprocess.run(['open','-n','-W',str(app),'--args','--demo','--record',str(frames)],check=True,timeout=120)
for i in range(48):
    data=(frames/f'{i:02}.png').read_bytes()
    assert data[:8]==b'\x89PNG\r\n\x1a\n'
    w,h=struct.unpack('>II',data[16:24])
    assert w>=600 and h>=360
assert (frames/'43.png').read_bytes()!=(frames/'45.png').read_bytes()
print('Installed full candidate: 48/48 verified frames.')
PY
(cd "$out" && shasum -a 256 *.zip *.dmg > SHA256SUMS.txt)
