use std::env;
use std::path::PathBuf;
use std::process::Command;

fn main() {
    println!("cargo:rerun-if-changed=macos/Bridge.swift");
    println!("cargo:rerun-if-changed=macos/Audio.swift");
    println!("cargo:rerun-if-changed=macos/TapDescription.h");
    println!("cargo:rerun-if-changed=macos/TapDescription.m");
    println!("cargo:rerun-if-changed=macos/Protection.swift");
    if env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("macos") {
        return;
    }
    let dir = PathBuf::from(env::var_os("OUT_DIR").unwrap());
    let arch = match env::var("CARGO_CFG_TARGET_ARCH").unwrap().as_str() {
        "aarch64" => "arm64",
        "x86_64" => "x86_64",
        other => panic!("Unsupported macOS target {other}"),
    };
    let lib = dir.join("libMeetingBridge.dylib");
    let tap = dir.join("TapDescription.o");
    let tap_built = Command::new("xcrun")
        .args([
            "clang",
            "-fobjc-arc",
            "-arch",
            arch,
            "-mmacosx-version-min=14.2",
            "-c",
            "macos/TapDescription.m",
            "-o",
        ])
        .arg(&tap)
        .status()
        .expect("Install Apple Command Line Tools");
    assert!(
        tap_built.success(),
        "macOS tap description compilation failed"
    );
    let built = Command::new("xcrun")
        .args([
            "swiftc",
            "-swift-version",
            "5",
            "-O",
            "-emit-library",
            "-module-name",
            "MeetingBridge",
            "-import-objc-header",
            "macos/TapDescription.h",
            "-target",
            &format!("{arch}-apple-macosx14.2"),
            "-Xlinker",
            "-install_name",
            "-Xlinker",
            "@rpath/libMeetingBridge.dylib",
            "macos/Bridge.swift",
            "macos/Audio.swift",
            "macos/Protection.swift",
        ])
        .arg(&tap)
        .arg("-o")
        .arg(&lib)
        .status()
        .expect("Install Apple Command Line Tools");
    assert!(built.success(), "macOS bridge compilation failed");
    println!("cargo:rustc-link-search=native={}", dir.display());
    println!("cargo:rustc-link-lib=dylib=MeetingBridge");
    println!("cargo:rustc-link-arg=-Wl,-rpath,@executable_path/../Frameworks");
    println!("cargo:rustc-link-arg=-Wl,-rpath,@executable_path");
    std::fs::copy(
        &lib,
        dir.ancestors()
            .nth(3)
            .unwrap()
            .join("libMeetingBridge.dylib"),
    )
    .unwrap();
}
