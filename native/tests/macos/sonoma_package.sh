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
} | tee "$out/environment.txt"
[[ "$(uname -m)" == arm64 && "$(sw_vers -productVersion)" == 14.* ]]
# Older Codemagic images do not preinstall Rust. Install the official native
# rustup binary after checking its published checksum, without root or shell
# profile changes. Keep the project toolchain pinned to the existing version.
export PATH="$HOME/.cargo/bin:$PATH"
if ! command -v rustup >/dev/null 2>&1; then
  setup="$(mktemp -d)"
  rustup_url=https://static.rust-lang.org/rustup/dist/aarch64-apple-darwin/rustup-init
  curl -fsSL --retry 2 "$rustup_url" -o "$setup/rustup-init"
  curl -fsSL --retry 2 "$rustup_url.sha256" -o "$setup/rustup-init.sha256"
  expected="$(awk 'NR==1 {print $1}' "$setup/rustup-init.sha256")"
  [[ "$expected" =~ ^[a-fA-F0-9]{64}$ ]]
  printf '%s  %s\n' "$expected" "$setup/rustup-init" | shasum -a 256 -c -
  chmod 700 "$setup/rustup-init"
  "$setup/rustup-init" -y --no-modify-path --profile minimal --default-toolchain none
  rm -rf "$setup"
fi
rustup --version
rustup toolchain install "$RUSTUP_TOOLCHAIN" --profile minimal
rustc --version
cargo --version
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
