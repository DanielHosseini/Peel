fn main() {
    // Windows looks for DLLs beside the program first, so one left in a downloads folder would run inside Peel. 0x800: only from System32.
    if std::env::var("CARGO_CFG_TARGET_ENV").is_ok_and(|e| e == "msvc") { println!("cargo:rustc-link-arg-bins=/DEPENDENTLOADFLAG:0x800"); }
    tauri_build::build()
}
