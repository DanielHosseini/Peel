pub mod advise;
pub mod damage;
pub mod engine;
pub mod hud;
pub mod lcu;
pub mod live;
pub mod lobby;
pub mod mac;
pub mod mine;
pub mod opgg;
pub mod patch;
pub mod pro;
pub mod report;
pub mod sheet;
pub mod startup;
pub mod statics;
pub mod store;
pub mod update;
pub mod vision;

use engine::{Engine, Settings, State};
use serde_json::{Value, json};
use std::sync::{Arc, OnceLock};
use tauri::{Emitter, Manager, menu::{Menu, MenuItem}, tray::{MouseButton, TrayIconBuilder, TrayIconEvent}};
use tauri_plugin_global_shortcut::{GlobalShortcutExt, Shortcut, ShortcutState};

static ENGINE: OnceLock<Arc<Engine>> = OnceLock::new();

fn engine() -> Result<&'static Arc<Engine>, String> { ENGINE.get().ok_or("Peel is still starting.".into()) }

#[tauri::command]
fn get_state() -> Option<State> { ENGINE.get().map(|e| e.state.lock().unwrap().clone()) }

/// Names and picture paths. A new patch changes them, and then `ready` says so.
#[tauri::command]
fn get_statics() -> Option<Value> {
    let s = ENGINE.get()?.s();
    Some(json!({
        "version": s.version,
        "champs": s.champs.iter().map(|(k, c)| (k.to_string(), json!([c.name, c.key, c.kit.iter().skip(1).map(|k| (&k.name, &k.icon)).collect::<Vec<_>>()]))).collect::<serde_json::Map<_, _>>(),
        "items": s.items.iter().map(|(k, i)| (k.to_string(), json!(i.name))).collect::<serde_json::Map<_, _>>(),
        "augments": s.augments.iter().map(|a| (a.id.to_string(), json!([a.name, a.icon]))).collect::<serde_json::Map<_, _>>(),
        "runes": s.runes.iter().map(|(k, r)| (k.to_string(), json!([r.name, r.icon]))).collect::<serde_json::Map<_, _>>(),
    }))
}
#[tauri::command]
async fn choose_rune(index: usize) { if let Some(e) = ENGINE.get() { e.choose_rune(index).await } }
#[tauri::command]
async fn choose_way(champ: i64, name: String) { if let Some(e) = ENGINE.get() { e.choose_way(champ, &name).await } }
#[tauri::command]
async fn choose_spells(champ: i64) { if let Some(e) = ENGINE.get() { e.choose_spells(champ).await } }
/// You clicked a champion in ARAM or among the suggested picks.
#[tauri::command]
async fn take_champion(champ: i64) -> Result<(), String> { engine()?.take(champ).await }
#[tauri::command]
async fn go_borderless() -> Result<(), String> { engine()?.go_borderless().await }
#[tauri::command]
async fn set_camp_timers(on: bool) -> Result<(), String> { engine()?.set_camp_timers(on).await }
#[tauri::command]
fn close_report() { if let Some(e) = ENGINE.get() { e.update(|s| s.after = None); } }
/// Your own games, rank and mastery, as far as Peel knows them. `account` is one of yours, or "" for the one signed in last.
#[tauri::command(async)]
fn get_mine(account: String) -> Option<Value> { ENGINE.get()?.book.read().unwrap().page(&account) }
#[tauri::command]
async fn get_game(account: String, id: i64) -> Result<Value, String> { engine()?.game(&account, id).await }
#[tauri::command(async)]
fn get_tiers(mode: String) -> advise::Board { ENGINE.get().map(|e| e.tiers(&mode)).unwrap_or_default() }
/// Everything about one champion. More comes in after the first time, and `sheet` says when to ask again.
#[tauri::command(async)]
fn get_sheet(champ: i64, spot: String) -> Option<sheet::Sheet> { ENGINE.get()?.sheet(champ, &spot) }
#[tauri::command(async)]
fn get_matchup(champ: i64, spot: String, foe: i64) -> Option<sheet::Matchup> { ENGINE.get()?.matchup(champ, &spot, foe) }
#[tauri::command]
async fn get_pros(champ: i64) -> Result<pro::Pros, String> { pro::games(&engine()?.s(), champ).await }
#[tauri::command]
async fn get_patches() -> Result<Vec<patch::Card>, String> { patch::list_for(ENGINE.get().and_then(|e| e.stats.patch())).await }
#[tauri::command]
async fn get_patch(id: String) -> Result<patch::Notes, String> { patch::notes(&id).await }
/// Whether to start with Windows is read from Windows itself, as Task Manager can change it too.
#[tauri::command]
fn get_settings() -> Settings { Settings { start_with_windows: startup::on(), ..settings() } }
/// Before the engine is up, which needs patch data, what was kept is all there is.
fn settings() -> Settings { ENGINE.get().map(|e| e.settings.read().unwrap().clone()).unwrap_or_else(Settings::load) }
/// Takes only what you changed. A window can hold old values of the rest, and those must not come back.
#[tauri::command]
fn save_settings(app: tauri::AppHandle, change: serde_json::Map<String, Value>) -> Result<(), String> {
    let old = get_settings();
    let settings = old.with(change).ok_or("Peel doesn’t know that setting.")?;
    if settings.start_with_windows != old.start_with_windows { startup::turn(settings.start_with_windows)?; }
    if settings.shortcut != old.shortcut {
        if let Err(e) = listen_for(&app, &settings.shortcut) { let _ = listen_for(&app, &old.shortcut); return Err(e); }
    }
    // Not saved means the old keys stand, so listen for those again.
    if !store::store().put(store::SETTINGS, "", &settings) { let _ = listen_for(&app, &old.shortcut); return Err("Couldn’t save that. Your disk may be full, or another program is holding Peel’s data. Restart Peel and try again.".into()); }
    if let Some(e) = ENGINE.get() { *e.settings.write().unwrap() = settings.clone(); e.settings_changed(&old); }
    let _ = app.emit("settings", &settings);
    Ok(())
}
/// While you choose new keys the old ones must reach the window instead of the overlay. Listening again says so when another program has them.
#[tauri::command]
fn pause_shortcut(app: tauri::AppHandle, pause: bool) -> Result<(), String> { if pause { let _ = app.global_shortcut().unregister_all(); Ok(()) } else { listen_for(&app, &settings().shortcut) } }
/// Only these keys from now on.
fn listen_for(app: &tauri::AppHandle, keys: &str) -> Result<(), String> {
    let keys: Shortcut = keys.parse().map_err(|_| "Those keys won’t work. Try other ones.".to_string())?;
    let _ = app.global_shortcut().unregister_all();
    app.global_shortcut().register(keys).map_err(|_| "Another program already uses those keys. Try other ones.".to_string())
}
/// Opens a combo's video in your browser. Only a YouTube video id gets through, never an address.
#[tauri::command]
fn watch(id: String) {
    if opgg::is_video(&id) { browse(&format!("https://www.youtube.com/watch?v={id}")); }
}
/// Opens patch notes on Riot's own site. Again only an id gets through.
#[tauri::command]
fn read_online(id: String) { if patch::is_id(&id) { browse(&patch::address(&id)); } }
/// Closes Peel and opens it again, for a newer version. A Mac also needs that for a new permission, which counts from the next start on.
#[tauri::command]
fn reopen(app: tauri::AppHandle) { restart(&app, true); }
/// The same, with the window or without it.
pub fn restart<R: tauri::Runtime>(app: &tauri::AppHandle<R>, show: bool) {
    #[cfg(target_os = "macos")]
    if mac::reopen(show) { app.exit(0); return; }
    unsafe { std::env::set_var("PEEL_SHOW", if show { "1" } else { "0" }) };
    app.request_restart();
}
/// The version that runs, and whether a newer one waits for a restart.
#[tauri::command]
fn get_update() -> Option<update::Status> { update::status() }
/// What keeps Peel from seeing the game. Nothing on Windows, but macOS wants your permission first, and `ask` asks for it.
#[tauri::command]
fn sight(ask: bool) -> &'static str {
    #[cfg(target_os = "macos")]
    { if ask { mac::ask(); browse("x-apple.systempreferences:com.apple.settings.PrivacySecurity.extension?Privacy_ScreenCapture"); } mac::sight() }
    #[cfg(not(target_os = "macos"))]
    { let _ = ask; "" }
}
fn browse(url: &str) {
    // By its full path. By name alone, Windows would first run a file called that from Peel's own folder.
    #[cfg(windows)]
    let _ = std::process::Command::new(std::path::Path::new(&std::env::var_os("SystemRoot").unwrap_or("C:\\Windows".into())).join("System32\\rundll32.exe")).args(["url.dll,FileProtocolHandler", url]).spawn();
    #[cfg(not(windows))]
    let _ = std::process::Command::new("open").arg(url).spawn();
}
/// The program file and when it was made, noted at the start.
pub fn made(path: &std::path::Path) -> Option<std::time::SystemTime> { std::fs::metadata(path).ok()?.modified().ok() }
/// True when another version has taken this program's place since it started. A missing file is not a new version.
pub fn replaced(path: &std::path::Path, then: Option<std::time::SystemTime>) -> bool { matches!((then, made(path)), (Some(a), Some(b)) if a != b) }

/// For good. A restart doesn't come by here, as the next Peel looks after what this one has put into League's folder.
fn quit(app: &tauri::AppHandle) { if let Some(e) = ENGINE.get() { tauri::async_runtime::block_on(e.leave()); } app.exit(0); }
fn show_main(app: &tauri::AppHandle) { if let Some(w) = app.get_webview_window("main") { let _ = w.unminimize(); let _ = w.show(); let _ = w.set_focus(); } }

pub fn run() {
    let me = std::env::current_exe().unwrap_or_default();
    let then = made(&me);
    // Not for a test copy, which has a data folder of its own and must leave the player's program alone.
    if statics::chosen_dir().is_none() {
        // The app was called Riftwise until 26 December 2026. If that one is still open, both would write to League, so it makes way as every older version does.
        #[cfg(windows)]
        vision::retire("gg.riftwise.app");
        startup::take_over();
    }
    // Started by Windows. A restart into a new version keeps the same arguments, so PEEL_SHOW says whether it shows itself.
    let quiet = std::env::var("PEEL_SHOW").map_or_else(|_| std::env::args().any(|a| a == startup::QUIET), |s| s != "1");
    tauri::Builder::default()
        .plugin(tauri_plugin_single_instance::init(move |app, args, _| {
            // Only one copy runs at a time. If the one just opened is a new version, make way for it.
            if replaced(&me, then) { restart(app, true); } else if !args.iter().any(|a| a == startup::QUIET) { show_main(app); }
        }))
        .plugin(tauri_plugin_global_shortcut::Builder::new().with_handler(|_, _, ev| {
            if ev.state() == ShortcutState::Pressed { if let Some(e) = ENGINE.get() { e.press(); } }
        }).build())
        .invoke_handler(tauri::generate_handler![get_state, get_statics, choose_rune, choose_way, choose_spells, take_champion, go_borderless, set_camp_timers, close_report, get_settings, save_settings, pause_shortcut, watch, get_mine, get_game, get_tiers, get_sheet, get_matchup, get_pros, get_patches, get_patch, read_online, sight, reopen, get_update])
        .on_window_event(|w, ev| if let tauri::WindowEvent::CloseRequested { api, .. } = ev { api.prevent_close(); if w.label() == "main" && !settings().close_to_tray { quit(w.app_handle()); return; } let _ = w.hide(); #[cfg(windows)] if let Ok(h) = w.hwnd() { vision::hide(h.0 as _); } })
        .setup(move |app| {
            #[cfg(target_os = "macos")]
            mac::stay_awake();
            // When another program has the keys, Settings says so.
            let _ = listen_for(app.handle(), &settings().shortcut);
            // Just after a crash Windows can report the browser folder as in use for a moment, so try again before giving up.
            for mut conf in app.config().app.windows.clone() {
                if quiet { conf.visible = false; }
                let mut tries = 0;
                while let Err(e) = tauri::WebviewWindowBuilder::from_config(app.handle(), &conf).and_then(|b| b.build()) {
                    tries += 1;
                    // Without WebView2 every try brings up the same message.
                    if tries == 12 || tauri::webview_version().is_err() { return Err(e.into()); }
                    std::thread::sleep(std::time::Duration::from_millis(500));
                }
            }
            let menu = Menu::with_items(app, &[&MenuItem::with_id(app, "open", "Open Peel", true, None::<&str>)?, &MenuItem::with_id(app, "quit", "Quit", true, None::<&str>)?])?;
            TrayIconBuilder::new().icon(app.default_window_icon().unwrap().clone()).tooltip("Peel").menu(&menu).show_menu_on_left_click(false)
                .on_menu_event(|app, e| match e.id.as_ref() { "open" => show_main(app), "quit" => quit(app), _ => {} })
                .on_tray_icon_event(|t, e| if let TrayIconEvent::Click { button: MouseButton::Left, .. } = e { show_main(t.app_handle()) })
                .build(app)?;
            let h = app.handle().clone();
            tauri::async_runtime::spawn(async move {
                loop {
                    // From the database when it is there. The engine looks for a newer patch while everything already works.
                    match match statics::Statics::kept() { Some(s) => Ok(s), None => statics::Statics::load().await } {
                        Ok(s) => { let e = Engine::new(h.clone(), s); let _ = ENGINE.set(e.clone()); e.start(); let _ = h.emit("ready", ()); return; }
                        Err(_) => tokio::time::sleep(std::time::Duration::from_secs(5)).await,
                    }
                }
            });
            Ok(())
        })
        .build(tauri::generate_context!())
        .expect("Peel could not start")
        .run(|_app, _ev| {
            // On a Mac the X only hides the window, and a click on the Dock icon has to bring it back.
            #[cfg(target_os = "macos")]
            if let tauri::RunEvent::Reopen { .. } = _ev { show_main(_app); }
        });
}
