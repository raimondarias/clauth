#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

fn main() {
    #[cfg(desktop)]
    if clauth_lib::run_as_native_host() {
        return;
    }
    clauth_lib::run();
}
