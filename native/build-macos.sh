#!/bin/bash
# Build a side-by-side local preview, without downloads at launch or profile migration.
set -euo pipefail
cd "$(dirname "$0")"
export MACOSX_DEPLOYMENT_TARGET=14.2
host="$(uname -m)"
cpu="${MC_MAC_ARCH:-$host}"
case "$cpu" in
  x86_64) arch=x64; triple=x86_64-apple-darwin ;;
  arm64) arch=arm64; triple=aarch64-apple-darwin ;;
  *) echo "Unsupported architecture" >&2; exit 1 ;;
esac
base="${CARGO_TARGET_DIR:-target}"
if [[ "$cpu" == "$host" ]]; then
  cargo build --release --locked
  target="$base/release"
else
  cargo build --release --locked --target "$triple"
  target="$base/$triple/release"
fi
version="$(awk -F'"' '/^version = / {print $2;exit}' Cargo.toml)"
numeric="$(echo "$version" | cut -d- -f1)"
cargo build --release --locked
output="${MC_OUTPUT:-../release/native}"
mkdir -p "$output"
stage="$(mktemp -d "$output/$(date +%Y%m%d-%H%M%S)-macos-$arch-XXXXXX")"
bundle="$stage/MeetingCopilot.app"
contents="$bundle/Contents"
resources="$contents/Resources"
mkdir -p "$contents/MacOS" "$contents/Frameworks" "$resources/tools" "$resources/en.lproj" "$resources/zh-Hans.lproj"
install -m 755 "$target/meeting-copilot-native" "$contents/MacOS/MeetingCopilot"
install -m 755 "$target/libMeetingBridge.dylib" "$contents/Frameworks/"
for file in "$contents/MacOS/MeetingCopilot" "$contents/Frameworks/libMeetingBridge.dylib"; do
  lipo -verify_arch "$cpu" "$file"
done
cp ../LICENSE LICENSE-Sonora.txt ../requirements-funasr.txt ../requirements-moss.txt "$resources/"
cp ../tools/{funasr_stream_server,funasr_device,moss_asr_server,moss_asr_utils}.py "$resources/tools/"
cp macos/InfoPlist.zh.strings "$resources/zh-Hans.lproj/InfoPlist.strings"
cp macos/InfoPlist.en.strings "$resources/en.lproj/InfoPlist.strings"
icons="$stage/MeetingCopilot.iconset"
mkdir "$icons"
for size in 16 32 128 256 512; do
  sips -z "$size" "$size" ../build/icon.png --out "$icons/icon_${size}x$size.png" >/dev/null
  sips -z "$((2*size))" "$((2*size))" ../build/icon.png --out "$icons/icon_${size}x$size@2x.png" >/dev/null
done
iconutil -c icns "$icons" -o "$resources/MeetingCopilot.icns"
sed "s/__VERSION__/$numeric/g" macos/Info.plist > "$contents/Info.plist"
plutil -lint "$contents/Info.plist" "$resources/"*.lproj/InfoPlist.strings
codesign -s - --timestamp=none --force "$contents/Frameworks/libMeetingBridge.dylib"
codesign -s - --timestamp=none --force "$bundle"
codesign --verify --strict --deep "$bundle"
archive="MeetingCopilot-Native-$version-macos-$arch.zip"
ditto -c -k --norsrc --keepParent "$bundle" "$stage/$archive"
(cd "$stage" && shasum -a 256 "$archive" | tee "$archive.sha256")
echo "$stage"
