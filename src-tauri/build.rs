fn main() {
    // clauth-biometric links Swift on macOS. The runtime ships with the OS,
    // and the final binary has to say where to find it.
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("macos") {
        println!("cargo:rustc-link-arg=-Wl,-rpath,/usr/lib/swift");
    }
    google_credentials();
    tauri_build::build()
}

/// Passes the OAuth client of Google Drive backups to the compiler, from the
/// environment or the repository's `.env`. Without them the feature is hidden.
fn google_credentials() {
    let dotenv = std::fs::read_to_string("../.env").unwrap_or_default();
    if !dotenv.is_empty() {
        println!("cargo:rerun-if-changed=../.env");
    }
    for key in ["CLAUTH_GOOGLE_CLIENT_ID", "CLAUTH_GOOGLE_CLIENT_SECRET"] {
        println!("cargo:rerun-if-env-changed={key}");
        let value = std::env::var(key).ok().or_else(|| {
            dotenv
                .lines()
                .filter_map(|line| line.split_once('='))
                .find(|(name, _)| name.trim() == key)
                .map(|(_, value)| value.trim().trim_matches('"').to_string())
        });
        if let Some(value) = value.filter(|v| !v.is_empty()) {
            println!("cargo:rustc-env={key}={value}");
        }
    }
}
