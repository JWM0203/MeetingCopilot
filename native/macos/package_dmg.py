"""Build a read-only drag installer on macOS and test a copy from the mounted volume."""

import filecmp
import platform
import plistlib
import subprocess
import sys
import tempfile
from pathlib import Path

import dmgbuild
from ds_store import DSStore

APP = "MeetingCopilot.app"
ICONS = {APP: (160, 178), "Applications": (480, 178)}
CPUS = {"arm64": ("arm64", "Apple silicon"), "x64": ("x86_64", "Intel")}


def run(*args):
    subprocess.run(args, check=True)


def verify_app(bundle, cpu):
    run("codesign", "--verify", "--strict", "--deep", bundle)
    for binary in ("MacOS/MeetingCopilot", "Frameworks/libMeetingBridge.dylib"):
        run("lipo", bundle / "Contents" / binary, "-verify_arch", cpu)


def build(app, destination, installed, arch):
    cpu, chip = CPUS[arch]
    if platform.machine() != cpu:
        raise ValueError(f"Run the {arch} installer check on {cpu}")
    info = plistlib.loads((app / "Contents/Info.plist").read_bytes())
    version = info["CFBundleShortVersionString"]
    if info["CFBundleIdentifier"] != "com.jwm0203.MeetingCopilotNative":
        raise ValueError("Unexpected bundle ID")
    if destination.name != f"MeetingCopilot-Native-{version}-macos-{arch}.dmg":
        raise ValueError("DMG name does not match the app version and CPU")
    if destination.exists() or installed.exists():
        raise FileExistsError("Use an empty staging directory")
    verify_app(app, cpu)

    with tempfile.TemporaryDirectory(prefix="mc-installer-") as temp:
        work = Path(temp)
        run("swift", Path(__file__).with_name("InstallerBackground.swift"), work,
            f"{version}   ·   {chip}")
        icon = app / "Contents/Resources/MeetingCopilot.icns"
        settings = {
            "format": "UDZO",
            "filesystem": "HFS+",
            "files": [str(app)],
            "symlinks": {"Applications": "/Applications"},
            "icon": str(icon),
            "background": str(work / "install.png"),
            "window_rect": ((140, 120), (640, 380)),
            "icon_locations": ICONS,
            "icon_size": 112,
            "text_size": 13,
        }
        dmgbuild.build_dmg(str(destination), f"MeetingCopilot {version} {chip}", settings=settings)
        run("hdiutil", "verify", destination)
        mount = work / "volume"
        mount.mkdir()
        run("hdiutil", "attach", "-readonly", "-nobrowse", "-mountpoint", mount, destination)
        try:
            if (mount / "Applications").readlink() != Path("/Applications"):
                raise ValueError("Missing Applications shortcut")
            if not filecmp.cmp(icon, mount / ".VolumeIcon.icns", shallow=False):
                raise ValueError("Unexpected volume icon")
            if not (mount / ".background.tiff").is_file():
                raise ValueError("Missing multi-resolution background")
            with DSStore.open(str(mount / ".DS_Store"), "r") as store:
                for name, location in ICONS.items():
                    if tuple(store[name]["Iloc"]) != location:
                        raise ValueError(f"Unexpected icon position for {name}")
            # Exercise drag-copy semantics without changing the runner's /Applications.
            installed.parent.mkdir(parents=True, exist_ok=True)
            run("ditto", mount / APP, installed)
        finally:
            run("hdiutil", "detach", mount)
        run("diff", "-qr", app, installed)
        verify_app(installed, cpu)
        print(f"Verified {arch} {version} disk image, layout and installed bundle.")


if __name__ == "__main__":
    source, output, copy_to, architecture = sys.argv[1:]
    build(Path(source).resolve(), Path(output).resolve(), Path(copy_to).resolve(), architecture)
