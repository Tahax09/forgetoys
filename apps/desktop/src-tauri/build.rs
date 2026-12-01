// SPDX-License-Identifier: MIT
use std::{env, path::PathBuf, process::Command};

fn main() {
    tauri_build::try_build(tauri_build::Attributes::new().app_manifest(
        tauri_build::AppManifest::new().commands(&[
            "dashboard_snapshot",
            "set_utility_enabled",
            "set_appearance",
            "set_menu_bar",
            "shell_route",
            "text_transform",
            "set_drop_target",
            "file_selection",
            "clear_selection",
            "choose_files",
            "rename_preview",
            "rename_execute",
            "rename_cancel",
            "rename_pending",
            "rename_recover",
            "resize_start",
            "resize_status",
            "resize_cancel",
            "quick_preview_status",
            "quick_preview_pixels",
            "ocr_capabilities",
            "ocr_status",
            "ocr_start",
            "ocr_cancel",
            "ocr_copy",
            "locksmith_start",
            "locksmith_status",
            "locksmith_cancel",
            "ruler_scope",
            "ruler_start",
            "ruler_status",
            "ruler_cancel",
            "ruler_copy",
            "accent_open",
            "accent_close",
            "accent_group",
            "set_shortcut",
            "palette_open",
            "take_route",
            "awake_set",
            "awake_status",
            "color_convert",
            "color_contrast",
            "color_sample",
            "color_copy",
            "color_history",
            "palette_query",
            "palette_run",
            "palette_hide",
        ]),
    ))
    .expect("generate desktop build metadata");

    if env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("macos") {
        build_native_shell();
    }
}

/// Compiles the native macOS window chrome (native/Shell.swift) into a static library with the
/// Xcode toolchain and links the system Swift runtime (present on macOS 14+).
fn build_native_shell() {
    println!("cargo:rerun-if-changed=native/Shell.swift");
    println!("cargo:rerun-if-changed=native/Utilities.swift");
    println!("cargo:rerun-if-changed=native/VisionText.swift");
    println!("cargo:rerun-if-changed=native/ScreenRuler.swift");
    println!("cargo:rerun-if-changed=native/QuickAccent.swift");
    println!("cargo:rerun-if-env-changed=DEVELOPER_DIR");
    println!("cargo:rerun-if-env-changed=TOOLCHAINS");
    let out = PathBuf::from(env::var("OUT_DIR").expect("OUT_DIR"));
    let arch = match env::var("CARGO_CFG_TARGET_ARCH").as_deref() {
        Ok("aarch64") => "arm64",
        Ok("x86_64") => "x86_64",
        other => panic!("unsupported macOS architecture {other:?}"),
    };
    let sdk_version = output(Command::new("xcrun").args(["--sdk", "macosx", "--show-sdk-version"]));
    let sdk_major = sdk_version
        .split('.')
        .next()
        .and_then(|major| major.parse::<u32>().ok());
    assert!(
        sdk_major.is_some_and(|major| major >= 26),
        "ForgeToys needs the macOS 26 SDK or later to compile the native shell (selected SDK: {sdk_version}). Set DEVELOPER_DIR to a compatible Xcode installation."
    );
    let sdk = output(Command::new("xcrun").args(["--sdk", "macosx", "--show-sdk-path"]));
    let status = Command::new("xcrun")
        .args([
            "--sdk",
            "macosx",
            "swiftc",
            "-parse-as-library",
            "-emit-library",
            "-static",
            "-O",
        ])
        .args(["-module-name", "ForgeToysShell", "-target"])
        .arg(format!("{arch}-apple-macosx14.0"))
        .arg("-module-cache-path")
        .arg(out.join("swift-module-cache"))
        .args([
            "-sdk",
            &sdk,
            "native/Shell.swift",
            "native/Utilities.swift",
            "native/VisionText.swift",
            "native/ScreenRuler.swift",
            "native/QuickAccent.swift",
            "-o",
        ])
        .arg(out.join("libForgeToysShell.a"))
        .status()
        .expect("run swiftc");
    assert!(status.success(), "swiftc failed");
    let swiftc = output(Command::new("xcrun").args(["--sdk", "macosx", "--find", "swiftc"]));
    let toolchain_lib = PathBuf::from(swiftc)
        .parent()
        .and_then(|bin| bin.parent())
        .map(|usr| usr.join("lib/swift/macosx"))
        .expect("toolchain swift lib");
    println!("cargo:rustc-link-lib=framework=IOKit");
    println!("cargo:rustc-link-search=native={}", out.display());
    println!("cargo:rustc-link-search=native={}", toolchain_lib.display());
    println!("cargo:rustc-link-search=native={sdk}/usr/lib/swift");
    println!("cargo:rustc-link-lib=static=ForgeToysShell");
    for framework in [
        "AppKit",
        "Carbon",
        "SwiftUI",
        "WebKit",
        "ScreenCaptureKit",
        "Vision",
        "CoreML",
    ] {
        println!("cargo:rustc-link-lib=framework={framework}");
    }
    println!("cargo:rustc-link-arg=-Wl,-rpath,/usr/lib/swift");
}

fn output(command: &mut Command) -> String {
    let result = command.output().expect("run xcrun");
    assert!(result.status.success(), "xcrun failed");
    String::from_utf8(result.stdout)
        .expect("utf-8")
        .trim()
        .to_owned()
}
