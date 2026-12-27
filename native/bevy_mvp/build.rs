//! Configure the Windows executable and embed its desktop resources.
#[cfg(windows)]
fn main() {
    use std::{env, path::PathBuf, process::Command};

    let target = env::var("TARGET").unwrap();
    if !target.ends_with("windows-msvc") {
        return;
    }
    // Loading a level from the menu nests stage preparation inside the running
    // Bevy app. The default 1 MiB MSVC reserve overflows on unoptimized builds.
    // Reserve address space for that path without increasing the initial commit.
    println!("cargo::rustc-link-arg-bin=remaster=/STACK:8388608");
    println!("cargo::rerun-if-changed=art/afterglow.ico");
    println!("cargo::rerun-if-changed=art/afterglow.rc");
    // A normal Cargo shell need not have the Windows SDK on PATH.
    let arch = env::var("CARGO_CFG_TARGET_ARCH").unwrap();
    let compiler = find_msvc_tools::find_windows_sdk(&arch)
        .and_then(|sdk| sdk.path().map(|bin| bin.join("rc.exe")).find(|p| p.is_file()))
        .unwrap_or_else(|| PathBuf::from("rc.exe"));
    let output = PathBuf::from(env::var_os("OUT_DIR").unwrap()).join("afterglow.res");
    let status = Command::new(&compiler)
        .current_dir("art")
        .args(["/nologo", "/fo"])
        .arg(&output)
        .arg("afterglow.rc")
        .status()
        .unwrap_or_else(|error| panic!("Cannot run {}: {error}", compiler.display()));
    assert!(status.success(), "Windows resource compiler failed: {status}");
    println!("cargo::rustc-link-arg-bin=remaster={}", output.display());
}

#[cfg(not(windows))]
fn main() {
    println!("cargo::rerun-if-changed=build.rs");
}
