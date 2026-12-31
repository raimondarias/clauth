fn main() {
    // clauth-biometric links Swift on macOS. The runtime ships with the OS,
    // and the final binary has to say where to find it.
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("macos") {
        println!("cargo:rustc-link-arg=-Wl,-rpath,/usr/lib/swift");
    }
    tauri_build::build()
}
