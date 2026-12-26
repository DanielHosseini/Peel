//! Newer versions of Peel, from GitHub. `watch_updates` in `engine.rs` says when to look, and this does the rest.
//! Nothing is put in place that wasn't signed with our own key. So somebody who gets into the GitHub account still can't give anyone another program.
use crate::{statics::now_ms, store::store};
use minisign_verify::{PublicKey, Signature};
use serde::{Deserialize, Serialize};
use std::{collections::HashMap, fs, io, path::{Path, PathBuf}, sync::Mutex, time::Duration};

/// Owner and name of the place on GitHub with the releases. While it is empty, Peel doesn't look anywhere. `scripts/release.mjs` reads it too.
pub const REPO: &str = "DanielHosseini/Peel";
/// The public half of the key. The other half is only on the computer that publishes releases, never on GitHub.
pub const KEY: &str = "RWSMZNypUAXA7xeN8djIql9Y9ktWTB33qr/owWcvyckVZnQYEi9ugmhI";
pub const VERSION: &str = env!("CARGO_PKG_VERSION");
/// What this computer needs from a release.
pub const FILE: &str = if cfg!(windows) { "Peel.exe" } else { "Peel.app.tar.gz" };
const KIND: &str = "update-1";

/// What there is to say about updates: the version that runs, the newer one that is in place, and why that didn't work.
#[derive(Debug, Clone, Default, Serialize, PartialEq)]
pub struct Status { pub version: &'static str, pub ready: String, pub trouble: String }
static STATUS: Mutex<Status> = Mutex::new(Status { version: VERSION, ready: String::new(), trouble: String::new() });
/// None when there is no place to look.
pub fn status() -> Option<Status> { source().map(|_| STATUS.lock().unwrap().clone()) }
pub fn say(change: impl FnOnce(&mut Status)) { change(&mut STATUS.lock().unwrap()); }

/// The newest release as it is published: `release` is the text that was signed, and holds the version and the signature of every file.
#[derive(Deserialize)]
struct Latest { release: String, signature: String }
#[derive(Deserialize)]
struct Release { version: String, files: HashMap<String, String> }
/// When we last looked, so that opening Peel again and again doesn't ask again and again.
#[derive(Serialize, Deserialize)]
struct Asked { at: i64 }

/// Three numbers, and nothing else counts as a version.
fn numbers(v: &str) -> Option<[u32; 3]> { let n: Vec<u32> = v.split('.').map(|x| if x.bytes().all(|b| b.is_ascii_digit()) { x.parse().ok() } else { None }).collect::<Option<_>>()?; n.try_into().ok() }
pub fn newer(new: &str, than: &str) -> bool { matches!((numbers(new), numbers(than)), (Some(a), Some(b)) if a > b) }
/// Whether exactly this was signed with the key.
pub fn genuine(what: &[u8], signature: &str, key: &str) -> bool { matches!((PublicKey::from_base64(key), Signature::decode(signature)), (Ok(k), Ok(s)) if k.verify(what, &s, false).is_ok()) }
/// The version and the signature of our file, when the text is really ours and newer than `than`. An old release sent again is not newer.
pub fn read(latest: &str, than: &str, file: &str, key: &str) -> Option<(String, String)> {
    let l: Latest = serde_json::from_str(latest).ok()?;
    if !genuine(l.release.as_bytes(), &l.signature, key) { return None; }
    let mut r: Release = serde_json::from_str(&l.release).ok()?;
    // A release can be there for one system only.
    if !newer(&r.version, than) { return None; }
    Some((r.version, r.files.remove(file)?))
}

/// Tests have a place of their own. What comes from there needs the signature too.
fn source() -> Option<String> {
    if let Ok(s) = std::env::var("PEEL_UPDATES") { return Some(s); }
    // One that is being worked on must not replace itself.
    if REPO.is_empty() || cfg!(debug_assertions) { return None; }
    Some(format!("https://github.com/{REPO}/releases"))
}
async fn get(path: &str, most: usize) -> Option<Vec<u8>> {
    let from = source()?;
    let http = reqwest::Client::builder().https_only(from.starts_with("https:")).connect_timeout(Duration::from_secs(15)).read_timeout(Duration::from_secs(30)).build().ok()?;
    let mut r = http.get(format!("{from}/{path}")).send().await.ok()?.error_for_status().ok()?;
    let mut out = vec![];
    while let Some(part) = r.chunk().await.ok()? { if out.len() + part.len() > most { return None; } out.extend_from_slice(&part); }
    Some(out)
}
/// Looks for a newer version, but not twice within ten minutes.
pub async fn look() -> Option<(String, String)> {
    source()?;
    if store().get::<Asked>(KIND, "").is_some_and(|a| (0..600_000).contains(&(now_ms() - a.at))) { return None; }
    let found = read(&String::from_utf8(get("latest/download/latest.json", 65_536).await?).ok()?, VERSION, FILE, KEY);
    if found.is_none() { store().put(KIND, "", &Asked { at: now_ms() }); }
    found
}
/// The new program, once it is here in full and really ours.
pub async fn fetch((version, signature): &(String, String)) -> Option<Vec<u8>> {
    let new = get(&format!("download/v{version}/{FILE}"), 200 << 20).await?;
    genuine(&new, signature, KEY).then_some(new)
}

/// What has to be replaced: the program file, and on a Mac the whole app around it.
fn whole(me: &Path) -> Option<PathBuf> { if cfg!(windows) { Some(me.into()) } else { me.ancestors().nth(3).filter(|a| a.extension().is_some_and(|e| e == "app")).map(Into::into) } }
fn gone(at: &Path) -> io::Result<()> { match if at.is_dir() { fs::remove_dir_all(at) } else { fs::remove_file(at) } { Err(e) if e.kind() != io::ErrorKind::NotFound => Err(e), _ => Ok(()) } }
/// A program that runs can't be overwritten, but it can be renamed. It keeps running, and the next start is the new one. When that fails halfway, the old one goes back.
pub fn swap(app: &Path, new: &Path, old: &Path) -> io::Result<()> {
    gone(old)?;
    fs::rename(app, old)?;
    // A virus scanner can hold a new file for a moment.
    let mut done = fs::rename(new, app);
    for _ in 0..10 { if done.is_ok() { break; } std::thread::sleep(Duration::from_millis(300)); done = fs::rename(new, app); }
    if done.is_err() { fs::rename(old, app)?; }
    done
}
/// Puts the new version where this one is, so shortcuts and "Start with Windows" still find it.
pub fn place(new: &[u8]) -> io::Result<()> {
    let me = std::env::current_exe()?;
    let app = whole(&me).ok_or(io::ErrorKind::NotFound)?;
    if cfg!(windows) {
        let made = app.with_extension("new.exe");
        let done = fs::File::create(&made).and_then(|mut f| { io::Write::write_all(&mut f, new)?; f.sync_all() }).and_then(|_| swap(&app, &made, &app.with_extension("old.exe")));
        if done.is_err() { let _ = gone(&made); }
        return done;
    }
    // Beside the app, as something can only be renamed on the same disk.
    let work = app.with_file_name(".peel-update");
    let done = unpack(new, &work).and_then(|made| swap(&app, &made, &work.join("old.app")));
    let _ = gone(&work);
    done
}
/// The app from the archive.
pub fn unpack(archive: &[u8], work: &Path) -> io::Result<PathBuf> {
    gone(work)?;
    fs::create_dir(work)?;
    fs::write(work.join("app.tar.gz"), archive)?;
    let tar = if cfg!(windows) { "C:\\Windows\\System32\\tar.exe" } else { "/usr/bin/tar" };
    let ok = std::process::Command::new(tar).args(["-xzf", "app.tar.gz"]).current_dir(work).status()?.success();
    let app = work.join("Peel.app");
    if ok && app.join("Contents/MacOS/peel").is_file() { Ok(app) } else { Err(io::ErrorKind::InvalidData.into()) }
}
/// The version before this one can go once this one works.
pub fn clean() { if cfg!(windows) { if let Ok(me) = std::env::current_exe() { let _ = gone(&me.with_extension("old.exe")); } } }
