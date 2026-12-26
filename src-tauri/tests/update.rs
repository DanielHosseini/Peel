//! Newer versions: what counts as one, what is refused, and putting it in place. The key here is only for this test.
mod apart;
use peel_lib::update::{KEY, REPO, VERSION, genuine, newer, read, swap, unpack};
use std::fs;

const TEST: &str = "RWRgz3/4cYaIujiSAGs4c9KQ2Xk+uhWD/POHKQ86dcV/X/eSJE5o9JYB";
/// A release as `scripts/release.mjs` makes it: version 1.2.10, for Windows only.
const LATEST: &str = r##"{"release":"{\"version\":\"1.2.10\",\"files\":{\"Riftwise.exe\":\"untrusted comment: signature from tauri secret key\\nRURgz3/4cYaIuszTXSv4v01NLTTSBdYxgXcAOLSLi9BWFmNxcaI4IjAL227/f7dxIsNxyQHiEPvS3Av+3txvIuCf2twllPE0/Q8=\\ntrusted comment: timestamp:1798310217\\tfile:file\\nbycl9OIxulV0nfvOZRtu/dQKntXNFmp0+WWA2XZshv+0tkr0WsF4H7k/cBGCkT1s/BBYo8NJiw7syPP8UrcaCg==\\n\"}}","signature":"untrusted comment: signature from tauri secret key\nRURgz3/4cYaIukZXf2ZPO+bLvUWHZnEgHNjv6/aaAKhHv090RgC/uzBnEAmjot4wORDQZlGk0fxgmSePvY4vc8HiLL8IkYBuIgg=\ntrusted comment: timestamp:1798310217\tfile:release\nTq4WUKc9ogh9C3eUO2yuOiIHt6jUO1GaGLZsADZ3eI0jDctNZMGiemBzZvaG3ARPVipQo+wr9jS2WiNKPNnAAg==\n"}"##;

#[test]
fn only_a_higher_version_counts() {
    assert!(newer("0.2.0", "0.1.9") && newer("0.10.0", "0.9.9") && newer("1.0.0", "0.99.99"));
    for (new, old) in [("0.1.0", "0.1.0"), ("0.1.0", "0.2.0"), ("1.0", "0.1.0"), ("1.0.0.0", "0.1.0"), ("v1.0.0", "0.1.0"), ("1.0.+1", "0.1.0"), ("", "0.1.0"), ("1.0.0-beta", "0.1.0")] { assert!(!newer(new, old), "{new} after {old}"); }
    assert!(newer("9999.0.0", VERSION), "this version is three numbers itself");
}

#[test]
fn a_release_has_to_be_signed_by_us() {
    let (version, signature) = read(LATEST, "1.2.9", "Riftwise.exe", TEST).unwrap();
    assert_eq!(version, "1.2.10");
    assert!(genuine(b"the new program", &signature, TEST), "the file itself");
    assert!(!genuine(b"the new program!", &signature, TEST), "one letter more");
    assert!(!genuine(b"the new program", "", TEST) && !genuine(b"the new program", &signature, "") && !genuine(b"the new program", &signature, KEY), "no signature, no key, another key");
    assert_eq!(read(LATEST, "1.2.9", "Riftwise.exe", KEY), None, "signed by somebody else");
    assert_eq!(read(&LATEST.replace("1.2.10", "1.2.11"), "1.2.9", "Riftwise.exe", TEST), None, "the version was changed afterwards");
    assert_eq!(read(LATEST, "1.2.10", "Riftwise.exe", TEST), None, "we have it");
    assert_eq!(read(LATEST, "1.3.0", "Riftwise.exe", TEST), None, "an old release sent again");
    assert_eq!(read(LATEST, "1.2.9", "Riftwise.app.tar.gz", TEST), None, "nothing in it for a Mac");
    for odd in ["", "{}", "Not Found", r#"{"release":"{}","signature":""}"#] { assert_eq!(read(odd, "0.0.1", "Riftwise.exe", TEST), None); }
}

#[test]
fn the_place_is_an_address_on_github() { assert!(REPO.is_empty() || REPO.split('/').count() == 2 && REPO.chars().all(|c| c.is_ascii_alphanumeric() || "-_./".contains(c)), "{REPO}"); }

#[test]
fn the_new_one_takes_the_place_of_the_old_one() {
    let d = apart::empty("swap");
    let (app, new, old) = (d.join("Peel.exe"), d.join("Peel.new.exe"), d.join("Peel.old.exe"));
    let there = |p: &std::path::Path| fs::read_to_string(p).ok();
    for (p, text) in [(&app, "2"), (&new, "3"), (&old, "1")] { fs::write(p, text).unwrap(); }
    swap(&app, &new, &old).unwrap();
    assert_eq!((there(&app).as_deref(), there(&old).as_deref(), new.exists()), (Some("3"), Some("2"), false));
    // Without a new one, the old one goes back.
    assert!(swap(&app, &new, &old).is_err());
    assert_eq!(there(&app).as_deref(), Some("3"));
    // On a Mac it is a whole folder.
    let (app, work) = (d.join("Peel.app"), d.join("work"));
    let inside = "Contents/MacOS/peel";
    for (p, text) in [(&app, "old"), (&d.join("made/Peel.app"), "new")] { fs::create_dir_all(p.join("Contents/MacOS")).unwrap(); fs::write(p.join(inside), text).unwrap(); }
    let tar = if cfg!(windows) { "C:\\Windows\\System32\\tar.exe" } else { "tar" };
    assert!(std::process::Command::new(tar).args(["-czf", "a.tar.gz", "-C", "made", "Peel.app"]).current_dir(&d).status().unwrap().success());
    let made = unpack(&fs::read(d.join("a.tar.gz")).unwrap(), &work).unwrap();
    swap(&app, &made, &work.join("old.app")).unwrap();
    assert_eq!((there(&app.join(inside)).as_deref(), there(&work.join("old.app").join(inside)).as_deref()), (Some("new"), Some("old")));
    assert!(unpack(b"not an archive", &work).is_err());
    fs::remove_dir_all(&d).unwrap();
}

/// A program that runs can be renamed, and that is all an update needs.
#[cfg(windows)]
#[test]
fn a_running_program_can_be_replaced() {
    let d = apart::empty("running");
    let (app, new, old) = (d.join("app.exe"), d.join("app.new.exe"), d.join("app.old.exe"));
    fs::copy("C:\\Windows\\System32\\PING.EXE", &app).unwrap();
    let mut runs = std::process::Command::new(&app).args(["-n", "30", "127.0.0.1"]).stdout(std::process::Stdio::null()).spawn().unwrap();
    assert!(fs::write(&app, "new").is_err(), "it can't be written while it runs");
    fs::write(&new, "new").unwrap();
    swap(&app, &new, &old).unwrap();
    assert!(fs::read(&app).unwrap() == b"new" && runs.try_wait().unwrap().is_none(), "the old one still runs");
    runs.kill().unwrap(); runs.wait().unwrap();
    let _ = fs::remove_dir_all(&d);
}

/// A program with the hidden window that every one of ours has, to be closed by the test below.
#[cfg(windows)] #[test] #[ignore]
fn older_program() {
    use windows::{Win32::UI::WindowsAndMessaging::*, core::w};
    unsafe {
        unsafe extern "system" fn proc(h: windows::Win32::Foundation::HWND, m: u32, a: windows::Win32::Foundation::WPARAM, b: windows::Win32::Foundation::LPARAM) -> windows::Win32::Foundation::LRESULT { unsafe { DefWindowProcW(h, m, a, b) } }
        RegisterClassW(&WNDCLASSW { lpfnWndProc: Some(proc), lpszClassName: w!("gg.peelapp.older-sic"), ..Default::default() });
        CreateWindowExW(WINDOW_EX_STYLE::default(), w!("gg.peelapp.older-sic"), w!("gg.peelapp.older-siw"), WINDOW_STYLE::default(), 0, 0, 0, 0, None, None, None, None).unwrap();
    }
    std::thread::sleep(std::time::Duration::from_secs(30));
}
/// Two of them would both write to League, so the one from before the new name is closed.
#[cfg(windows)] #[test]
fn the_program_from_before_makes_way() {
    use windows::{Win32::UI::WindowsAndMessaging::FindWindowW, core::w};
    let open = || unsafe { FindWindowW(w!("gg.peelapp.older-sic"), None) }.is_ok();
    peel_lib::vision::retire("gg.peelapp.older");
    let mut old = std::process::Command::new(std::env::current_exe().unwrap()).args(["--exact", "older_program", "--ignored"]).stdout(std::process::Stdio::null()).spawn().unwrap();
    for _ in 0..100 { if open() { break; } std::thread::sleep(std::time::Duration::from_millis(50)); }
    assert!(open() && old.try_wait().unwrap().is_none());
    peel_lib::vision::retire("gg.peelapp.older");
    assert!(!open() && old.try_wait().unwrap().is_some());
}
