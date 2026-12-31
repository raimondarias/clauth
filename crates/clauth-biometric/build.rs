//! On macOS, compiles the Swift Secure Enclave shim into a static library.

use std::env;
use std::path::PathBuf;
use std::process::Command;

fn output(program: &str, args: &[&str]) -> String {
    let out = Command::new(program)
        .args(args)
        .output()
        .unwrap_or_else(|e| panic!("could not run {program}: {e}"));
    assert!(out.status.success(), "{program} {args:?} failed");
    String::from_utf8_lossy(&out.stdout).trim().to_string()
}

fn main() {
    println!("cargo:rerun-if-changed=swift/enclave.swift");
    if env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("macos") {
        return;
    }
    let out_dir = PathBuf::from(env::var("OUT_DIR").expect("OUT_DIR"));
    let arch = match env::var("CARGO_CFG_TARGET_ARCH").as_deref() {
        Ok("aarch64") => "arm64",
        _ => "x86_64",
    };
    let sdk = output("xcrun", &["--sdk", "macosx", "--show-sdk-path"]);
    let swiftc = output("xcrun", &["--find", "swiftc"]);

    let status = Command::new(&swiftc)
        .args(["-emit-library", "-static", "-O", "-parse-as-library"])
        .args(["-module-name", "ClauthEnclave", "-sdk", &sdk])
        .args(["-target", &format!("{arch}-apple-macos11.0")])
        .arg("swift/enclave.swift")
        .arg("-o")
        .arg(out_dir.join("libclauth_enclave.a"))
        .status()
        .expect("could not run swiftc");
    assert!(status.success(), "swiftc failed");

    println!("cargo:rustc-link-search=native={}", out_dir.display());
    println!("cargo:rustc-link-lib=static=clauth_enclave");
    // The Swift runtime ships with macOS; only its link stubs come from the SDK.
    println!("cargo:rustc-link-search=native={sdk}/usr/lib/swift");
    if let Some(toolchain) = PathBuf::from(&swiftc).parent().and_then(|p| p.parent()) {
        println!(
            "cargo:rustc-link-search=native={}",
            toolchain.join("lib/swift/macosx").display()
        );
    }
    println!("cargo:rustc-link-lib=framework=CryptoKit");
    println!("cargo:rustc-link-lib=framework=LocalAuthentication");
    println!("cargo:rustc-link-lib=framework=Security");
    println!("cargo:rustc-link-arg=-Wl,-rpath,/usr/lib/swift");
}
