//! Starting together with the computer. On Windows that is the list that Task Manager shows, on a Mac a file that macOS looks for when you sign in.

/// Added to the program when the computer starts it, so it waits without a window.
pub const QUIET: &str = "--quiet";

#[cfg(windows)]
mod win {
    use windows::{Win32::System::Registry::*, core::{HSTRING, w}};
    const LIST: windows::core::PCWSTR = w!("Software\\Microsoft\\Windows\\CurrentVersion\\Run");
    /// Where Task Manager notes that you turned a program off. An odd first byte means off.
    const OFF: windows::core::PCWSTR = w!("Software\\Microsoft\\Windows\\CurrentVersion\\Explorer\\StartupApproved\\Run");

    /// The command Windows runs under this name, if it is on.
    pub fn command(name: &str) -> Option<String> {
        let (name, mut text, mut size, mut flag, mut len) = (HSTRING::from(name), [0u16; 1024], 2048u32, [0u8; 16], 16u32);
        unsafe {
            if RegGetValueW(HKEY_CURRENT_USER, LIST, &name, RRF_RT_REG_SZ, None, Some(text.as_mut_ptr() as _), Some(&mut size)).is_err() { return None; }
            if RegGetValueW(HKEY_CURRENT_USER, OFF, &name, RRF_RT_REG_BINARY, None, Some(flag.as_mut_ptr() as _), Some(&mut len)).is_ok() && flag[0] % 2 == 1 { return None; }
        }
        Some(String::from_utf16_lossy(&text[..(size as usize / 2).saturating_sub(1)]))
    }
    pub fn set(name: &str, command: Option<&str>) -> Result<(), String> {
        let name = HSTRING::from(name);
        let done = unsafe {
            let _ = RegDeleteKeyValueW(HKEY_CURRENT_USER, OFF, &name);
            match command {
                Some(c) => { let c: Vec<u16> = c.encode_utf16().chain([0]).collect(); RegSetKeyValueW(HKEY_CURRENT_USER, LIST, &name, REG_SZ.0, Some(c.as_ptr() as _), c.len() as u32 * 2) }
                None => { let _ = RegDeleteKeyValueW(HKEY_CURRENT_USER, LIST, &name); return Ok(()); }
            }
        };
        done.ok().map_err(|_| "Windows wouldn’t let Peel change this.".into())
    }
}
#[cfg(not(windows))]
mod win {
    fn file(name: &str) -> std::path::PathBuf { std::path::Path::new(&std::env::var_os("HOME").unwrap_or_default()).join("Library/LaunchAgents").join(format!("{}.plist", super::label(name))) }
    pub fn command(name: &str) -> Option<String> { std::fs::read_to_string(file(name)).ok() }
    pub fn set(name: &str, command: Option<&str>) -> Result<(), String> {
        let at = file(name);
        let done = match command {
            Some(c) => at.parent().map_or(Ok(()), std::fs::create_dir_all).and_then(|_| std::fs::write(&at, c)),
            None => if at.exists() { std::fs::remove_file(&at) } else { Ok(()) },
        };
        done.map_err(|_| "macOS wouldn’t let Peel change this.".into())
    }
}
pub use win::{command, set};

fn label(name: &str) -> String { format!("gg.peelapp.{}", name.to_lowercase().replace(' ', "-")) }
/// What macOS wants to know. Without `Interactive` it would hold the program back, as something that only works in the background.
pub fn agent(name: &str, program: &str) -> String {
    let program = program.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;");
    format!(r#"<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
  <key>Label</key><string>{}</string>
  <key>AssociatedBundleIdentifiers</key><string>gg.peelapp</string>
  <key>ProgramArguments</key><array><string>{program}</string><string>{QUIET}</string></array>
  <key>ProcessType</key><string>Interactive</string>
  <key>RunAtLoad</key><true/>
</dict>
</plist>
"#, label(name))
}
fn ours() -> String {
    let me = std::env::current_exe().unwrap_or_default();
    if cfg!(windows) { format!("\"{}\" {QUIET}", me.display()) } else { agent("Peel", &me.to_string_lossy()) }
}
/// True only for this very file, so after moving Peel the switch shows off instead of lying.
pub fn on() -> bool { command("Peel").is_some_and(|c| c.eq_ignore_ascii_case(&ours())) }
/// The app was called Riftwise until 26 December 2026. If that one started with the computer, this one does now.
pub fn take_over() { if command("Riftwise").is_some() && turn(true).is_ok() { let _ = set("Riftwise", None); } }
/// Looks afterwards whether it worked, or the switch could say something else than Windows does.
pub fn turn(to: bool) -> Result<(), String> { set("Peel", to.then(ours).as_deref())?; if on() == to { Ok(()) } else { Err(format!("{} wouldn’t let Peel change this.", if cfg!(windows) { "Windows" } else { "macOS" })) } }
