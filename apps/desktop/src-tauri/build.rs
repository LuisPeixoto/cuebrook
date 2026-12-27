fn main() {
    // The sound of the computer is heard with functions that macOS has since 14.2. Without this, the app would not even open in macOS 13.
    if std::env::var("CARGO_CFG_TARGET_OS").is_ok_and(|system| system == "macos") {
        println!("cargo:rustc-link-arg=-Wl,-weak_framework,CoreAudio");
    }
    tauri_build::build()
}
