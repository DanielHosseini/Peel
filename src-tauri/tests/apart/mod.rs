//! Keeps the tests away from the player's real data folder. `mod apart;` in a test file is all it takes: this runs before the first test
//! and before any thread, so no test can forget it. Each test program has its own folder
//! and starts with it empty, or changes to how answers are read would be tested on what an older version kept.
use std::{path::PathBuf, process::Command};

extern "C" fn apart() {
    if std::env::var_os("PEEL_DATA").is_some() { return; }
    let name = std::env::current_exe().ok().and_then(|e| Some(e.file_stem()?.to_string_lossy().into_owned())).unwrap_or("tests".into());
    let dir = std::env::temp_dir().join("peel-tests").join(name);
    let _ = std::fs::remove_dir_all(&dir);
    unsafe { std::env::set_var("PEEL_DATA", dir) };
}
#[used]
#[cfg_attr(windows, unsafe(link_section = ".CRT$XCU"))]
#[cfg_attr(target_os = "macos", unsafe(link_section = "__DATA,__mod_init_func"))]
#[cfg_attr(target_os = "linux", unsafe(link_section = ".init_array"))]
static FIRST: extern "C" fn() = apart;

#[allow(dead_code)]
pub fn empty(name: &str) -> PathBuf { let d = std::env::temp_dir().join(format!("peel-{name}-{}", std::process::id())); let _ = std::fs::remove_dir_all(&d); std::fs::create_dir_all(&d).unwrap(); d }
/// Runs one of the tests that are marked `ignore`, in a program and data folder of its own, without a connection when asked.
#[allow(dead_code)]
pub fn alone(test: &str, dir: &PathBuf, online: bool) {
    let mut c = Command::new(std::env::current_exe().unwrap());
    c.args(["--exact", test, "--ignored", "--nocapture"]).env("PEEL_DATA", dir);
    // Nobody listens there, so every request fails.
    if !online { c.env("HTTPS_PROXY", "http://127.0.0.1:9").env_remove("NO_PROXY").env_remove("no_proxy"); }
    let out = c.output().unwrap();
    assert!(out.status.success() && String::from_utf8_lossy(&out.stdout).contains("1 passed"), "{}{}", String::from_utf8_lossy(&out.stdout), String::from_utf8_lossy(&out.stderr));
}
