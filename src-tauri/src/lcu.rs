//! The League client's own local interface. Reads champion select, and writes by itself three things only: your summoner spells,
//! and rune pages and shop pages whose names start with "Peel: ". Anything you made yourself is never touched.
//! On Windows the shop pages are files in League's own folder, and they go again when the game is over.
//! Your champion, the window mode and the camp timers are changed only by your own click.
use crate::{opgg::RunePage, store::{SETS, store}};
use base64::{Engine, prelude::BASE64_STANDARD};
use serde_json::{Value, json};
use reqwest::Method;
use std::{collections::HashSet, path::{Path, PathBuf}, sync::{Arc, atomic::{AtomicBool, Ordering::SeqCst}}, time::Duration};

/// Rune pages and item sets whose name starts like this are ours. All others belong to the player.
pub const OURS: &str = "Peel: ";
/// The app was called Riftwise until 26 December 2026. What it made under that name is ours too, and makes room for the new ones.
const BEFORE: &str = "Riftwise: ";
/// The one rune page that it had until 25 December 2026.
const OLD_PAGE: &str = "Riftwise";
const SILENT: &str = "The League client didn’t answer";
/// Champion select, as League describes it.
pub const SESSION: &str = "/lol-champ-select/v1/session";
const PAGES: &str = "/lol-perks/v1/pages";
/// What you set in League's own options.
pub const GAME_SETTINGS: &str = "/lol-game-settings/v1/game-settings";
pub const PAGE_IN_USE: &str = "/lol-perks/v1/currentpage";
/// Whether Peel made it, by its name or title.
fn ours(name: &Value) -> bool { name.as_str().is_some_and(|n| n.starts_with(OURS) || n.starts_with(BEFORE)) }

#[derive(Debug, Clone, PartialEq)]
pub struct Lock { pub port: u16, pub password: String, pub scheme: String }

pub fn parse_lock(t: &str) -> Option<Lock> {
    let p: Vec<&str> = t.trim().split(':').collect();
    (p.len() == 5).then(|| Some(Lock { port: p[2].parse().ok()?, password: p[3].into(), scheme: p[4].into() }))?
}

fn lock_paths() -> Vec<PathBuf> {
    if let Some(p) = std::env::var_os("PEEL_LOCKFILE") { return vec![p.into()]; }
    let (usual, riot) = if cfg!(windows) { ("C:/Riot Games/League of Legends", "C:/ProgramData/Riot Games") } else { ("/Applications/League of Legends.app/Contents/LoL", "/Users/Shared/Riot Games") };
    let mut v = vec![PathBuf::from(usual).join("lockfile")];
    // Riot's own list of where its games are, for a League that was put somewhere else.
    let known = std::fs::read_to_string(PathBuf::from(riot).join("RiotClientInstalls.json")).ok()
        .and_then(|t| serde_json::from_str::<Value>(&t).ok());
    for (dir, _) in known.iter().filter_map(|k| k["associated_client"].as_object()).flatten() {
        let dir = PathBuf::from(dir);
        // On a Mac it can name the app, and League's files are inside that.
        if !cfg!(windows) { v.push(dir.join("Contents/LoL/lockfile")); }
        v.push(dir.join("lockfile"));
    }
    v
}
fn found() -> Option<(PathBuf, Lock)> { lock_paths().into_iter().find_map(|p| { let l = parse_lock(&std::fs::read_to_string(&p).ok()?)?; Some((p, l)) }) }
pub fn find_lock() -> Option<Lock> { Some(found()?.1) }

/// The game lists the pages in League's folder by the names of their files. Blitz's `!!!blitz-0.json` stood above our `peel-0.json`, though ours had the higher number (seen on 27 December 2026).
/// `!` comes before all letters and digits, and the 0 comes before Blitz's b in case signs don't count.
const FRONT: &str = "!!!!!!0-";
/// What the first page counts. By Riot's old guide the highest number comes first, and Blitz gives its own up to 1,000,000,000. The game doesn't seem to go by it, but it does no harm.
const TOP: i64 = 2_000_000_000;
/// Puts these pages into League's folder, the first one on top, and takes away the ones that aren't wanted any more. Without any, all of ours go.
/// Only what differs is written, and nobody else's files are touched. What is in them follows Riot's old guide for developers (hextechdocs.dev/item-sets).
pub fn fill(dir: &Path, sets: &[Value]) -> std::io::Result<()> {
    let pages: Vec<(String, String)> = sets.iter().enumerate().map(|(n, s)| (format!("{FRONT}peel-{n}.json"),
        json!({ "title": s["title"], "type": "custom", "map": "any", "mode": "any", "priority": true, "sortrank": TOP - n as i64, "blocks": s["blocks"] }).to_string())).collect();
    let mut done = Ok(());
    for f in std::fs::read_dir(dir).into_iter().flatten().flatten() {
        let name = f.file_name().to_string_lossy().into_owned();
        let ours = name.strip_prefix(FRONT).unwrap_or(&name).strip_prefix("peel-").and_then(|n| n.strip_suffix(".json")).is_some_and(|n| n.parse::<u8>().is_ok());
        // One that another program has open doesn't keep the others there.
        if ours && !pages.iter().any(|p| p.0 == name) { done = done.and(std::fs::remove_file(f.path())); }
    }
    done?;
    if !pages.is_empty() { std::fs::create_dir_all(dir)?; }
    for (name, text) in pages { let p = dir.join(name); if std::fs::read_to_string(&p).ok().as_ref() != Some(&text) { std::fs::write(p, text)?; } }
    Ok(())
}

/// For the client and the game. Both use Riot's self-signed certificate. This only ever talks to 127.0.0.1, so it follows no redirect either.
pub fn local(secs: u64) -> reqwest::Client { reqwest::Client::builder().danger_accept_invalid_certs(true).no_proxy().redirect(reqwest::redirect::Policy::none()).timeout(Duration::from_secs(secs)).build().unwrap() }

#[derive(Clone)]
pub struct Lcu { http: reqwest::Client, pub lock: Lock, /** League's own folder. Kept, as another League may be opened later */ home: Option<PathBuf>, /** an empty list of item sets was asked for twice */ sure: Arc<AtomicBool> }

impl Lcu {
    pub fn new(lock: Lock) -> Self { let home = found().filter(|f| f.1 == lock).and_then(|f| Some(f.0.parent()?.into())); Self { http: local(5), lock, home, sure: Default::default() } }
    fn url(&self, p: &str) -> String { format!("{}://127.0.0.1:{}{p}", self.lock.scheme, self.lock.port) }
    pub fn auth(&self) -> String { format!("Basic {}", BASE64_STANDARD.encode(format!("riot:{}", self.lock.password))) }

    pub async fn get(&self, p: &str) -> Option<Value> { self.ask(p, 5).await }
    /// Match history of other players can take several seconds.
    pub async fn get_slow(&self, p: &str) -> Option<Value> { self.ask(p, 15).await }
    /// Two hundred games took up to 19 seconds.
    pub async fn get_long(&self, p: &str) -> Option<Value> { self.ask(p, 60).await }
    /// Someone's most played ranked champions this season, which League looks up for Clash. It only reads, though it is a POST.
    /// One player at a time: asked for ten at once, the client gave four (patch 16.24).
    pub async fn scout(&self, puuid: &str) -> Option<Value> { self.send(Method::POST, "/lol-champion-mastery/v1/scouting", &json!([puuid]), "lookup").await.ok() }
    async fn ask(&self, p: &str, secs: u64) -> Option<Value> {
        let r = self.http.get(self.url(p)).header("Authorization", self.auth()).timeout(Duration::from_secs(secs)).send().await.ok()?;
        if !r.status().is_success() { return None; }
        r.json().await.ok()
    }
    pub async fn alive(&self) -> bool {
        self.http.get(self.url("/lol-gameflow/v1/gameflow-phase")).header("Authorization", self.auth()).send().await.is_ok_and(|r| r.status().is_success())
    }

    async fn send(&self, how: Method, p: &str, body: &Value, what: &str) -> Result<Value, String> {
        let r = self.http.request(how, self.url(p)).header("Authorization", self.auth()).json(body).send().await.map_err(|_| SILENT)?;
        if r.status().is_success() { Ok(r.json().await.unwrap_or_default()) } else { Err(format!("League didn’t accept the {what} ({})", r.status().as_u16())) }
    }

    /// Which of these pages of ours League uses now. Some(None) is any other page, and None means that the client does not say.
    pub async fn in_use<'a>(&self, mut pages: impl Iterator<Item = &'a RunePage>) -> Option<Option<usize>> {
        let v = self.get(PAGE_IN_USE).await?;
        v["name"].as_str()?;
        Some(pages.position(|p| holds(&v, p)))
    }

    /// Use the rune page at `at`, and give back its number. One that is in League's own menu already stays as it is, so a switch only tells League which one to use.
    /// Our old pages stay until this one is in use, so you are never without one.
    pub async fn use_runes(&self, pages: &[(String, RunePage)], at: usize) -> Result<i64, String> {
        let old = self.our_pages().await?;
        let id = if let Some((id, _)) = old.iter().find(|(_, v)| holds(v, &pages[at].1)) { *id } else {
            if self.full().await {
                // It takes the place of another one of ours, never of one of yours: one that isn't needed any more, or the weakest. The one in use goes last.
                let worth = |v: &Value| (pages.iter().position(|p| holds(v, &p.1)).unwrap_or(usize::MAX), v["current"] != true);
                let Some((id, _)) = old.iter().max_by_key(|(_, v)| worth(v)) else { return Err("You have no free rune page. Delete one in League, then pick again".into()) };
                self.delete_page(*id).await;
            }
            self.add_page(&pages[at], true).await?
        };
        if self.get(PAGE_IN_USE).await.is_none_or(|v| v["id"] != id) { self.switch(id).await?; }
        Ok(id)
    }
    /// Then put the other pages into League's menu too, as far as there is room, in place of our old ones. `id` is the one in use, and stays that.
    /// Ends early when `still` says no, as after a champion swap. Gives back how many of the pages are there, and whether the others had no room.
    pub async fn add_runes(&self, pages: &[(String, RunePage)], at: usize, id: i64, still: impl Fn() -> bool) -> (usize, bool) {
        let old = self.our_pages().await.unwrap_or_default();
        let mut ids: Vec<Option<i64>> = pages.iter().map(|(_, p)| old.iter().find(|(_, v)| holds(v, p)).map(|o| o.0)).collect();
        ids[at] = Some(id);
        // Places we know are free, as League may still count a page that was only just deleted.
        let (mut free, mut full) = (0, false);
        for (old, _) in &old { if still() && !ids.contains(&Some(*old)) && self.delete_page(*old).await { free += 1; } }
        for i in 0..pages.len() {
            if ids[i].is_some() { continue; }
            if !still() { break; }
            if free > 0 { free -= 1; } else if self.full().await { full = true; break; }
            let Ok(new) = self.add_page(&pages[i], false).await else { continue };
            ids[i] = Some(new);
            // League puts every new page in use, so go back at once. If it is on a page of your own, you picked that meanwhile.
            if self.get(PAGE_IN_USE).await.is_some_and(|v| v["name"].is_string() && !ours(&v["name"])) { break; }
            let _ = self.switch(id).await;
        }
        (ids.iter().flatten().count(), full)
    }
    /// The rune pages in League's menu that Peel made, with their numbers.
    async fn our_pages(&self) -> Result<Vec<(i64, Value)>, String> {
        let all = self.get(PAGES).await.ok_or(SILENT)?;
        Ok(all.as_array().into_iter().flatten().filter(|v| ours(&v["name"]) || v["name"] == OLD_PAGE).filter_map(|v| Some((v["id"].as_i64()?, v.clone()))).collect())
    }
    /// No room for another rune page.
    async fn full(&self) -> bool { self.get("/lol-perks/v1/inventory").await.is_some_and(|v| v["canAddCustomPage"] == false) }
    /// A new page in League's own menu. Gives back its number.
    async fn add_page(&self, (name, page): &(String, RunePage), current: bool) -> Result<i64, String> {
        let add = async |name: &str| self.send(Method::POST, PAGES, &json!({ "name": name, "primaryStyleId": page.primary, "subStyleId": page.sub, "selectedPerkIds": page.perks, "current": current }), "rune page").await;
        // League took 29 characters, but nobody documents the limit. So a refused "Peel: Grasp of the Undying" is tried as "Peel: Grasp".
        let short = name.split(' ').take(2).collect::<Vec<_>>().join(" ");
        let new = match add(name).await { Err(_) if short != *name => add(&short).await?, r => r? };
        new["id"].as_i64().ok_or("League didn’t accept the rune page".into())
    }
    /// Switch League to this page, and wait until it says so itself. It can show the one from before for a moment, and that must not look like a change of yours.
    async fn switch(&self, id: i64) -> Result<(), String> {
        self.send(Method::PUT, PAGE_IN_USE, &json!(id), "rune page").await?;
        for _ in 0..8 { if self.get(PAGE_IN_USE).await.is_none_or(|v| v["id"] == id) { return Ok(()); } tokio::time::sleep(Duration::from_millis(200)).await; }
        Err("League stayed on another rune page. Pick this one again".into())
    }
    async fn delete_page(&self, id: i64) -> bool {
        self.http.delete(self.url(&format!("{PAGES}/{id}"))).header("Authorization", self.auth()).send().await.is_ok_and(|r| r.status().is_success())
    }

    /// The summoner spells League offers in a mode, by its own name for it. None when it doesn't say.
    pub async fn spells_in(&self, kind: &str) -> Option<HashSet<i64>> {
        let all = self.get("/lol-game-data/assets/v1/summoner-spells.json").await?;
        let may: HashSet<i64> = all.as_array()?.iter().filter(|s| s["gameModes"].as_array().into_iter().flatten().any(|m| m == kind)).filter_map(|s| s["id"].as_i64()).collect();
        (!may.is_empty()).then_some(may)
    }
    pub async fn put_spells(&self, two: [i64; 2]) -> Result<(), String> {
        self.send(Method::PATCH, &format!("{SESSION}/my-selection"), &json!({ "spell1Id": two[0], "spell2Id": two[1] }), "spells").await.map(drop)
    }
    /// What a click on a champion does in League itself: a `card` of yours in ARAM is picked at once, one on the bench is swapped with yours, and on the Rift it's only selected, as you lock in yourself.
    pub async fn take(&self, champ: i64, card: bool) -> Result<(), String> {
        let got = |d: &Draft| d.mind() == champ && (d.picked || !card);
        // Asked again, as what you clicked can be a moment old.
        let now = parse_draft(&self.get(SESSION).await.ok_or(SILENT)?);
        if got(&now) { return Ok(()); }
        // A card you clicked can be on the bench by now, but then League's pause has only just begun.
        let swap = !card && now.bench.contains(&champ);
        let sent = if swap { self.send(Method::POST, &format!("{SESSION}/bench/swap/{champ}"), &json!({}), "swap").await }
            else if let Some(id) = now.pick { self.send(Method::PATCH, &format!("{SESSION}/actions/{id}"), &json!({ "championId": champ, "completed": card }), "champion").await }
            else { return Err("That champion isn’t available any more".into()) };
        // Believed only once League says so itself.
        for _ in 0..8 {
            let Some(v) = self.get(SESSION).await else { break };
            let d = parse_draft(&v);
            if got(&d) { return Ok(()); }
            if swap && !d.bench.is_empty() && !d.bench.contains(&champ) { return Err("Someone on your team was faster".into()); }
            if sent.is_err() { break; }
            tokio::time::sleep(Duration::from_millis(200)).await;
        }
        sent.and(Err("League kept your champion as it was. Try it in League instead".into()))
    }
    /// The champions League lets you play now.
    pub async fn pickable(&self) -> Option<HashSet<i64>> { serde_json::from_value(self.get("/lol-champ-select/v1/pickable-champion-ids").await?).ok() }
    /// 0 is Fullscreen, 1 Windowed, 2 Borderless.
    pub fn window_mode(settings: &Value) -> Option<i64> { settings["General"]["WindowMode"].as_i64() }
    /// Whether League counts down every jungle camp on its minimap, its own "Enable All Minimap Timers". Without the camps on the map there is nothing to count down.
    pub fn camp_timers(settings: &Value) -> Option<bool> { let hud = &settings["HUD"]; Some(hud["MinimapEnableAllTimers"].as_bool()? && hud["ShowNeutralCamps"].as_bool().unwrap_or(true)) }
    /// All settings go back exactly as they came, apart from what you asked for, so none can get lost whichever way League takes them. False when League kept its own. `free` is asked right before, as a game can open while a slow client still answers.
    async fn put_settings(&self, all: &Value, what: &str, free: impl Fn() -> Result<(), String>, done: impl Fn(&Value) -> bool) -> Result<bool, String> {
        free()?;
        self.send(Method::PATCH, GAME_SETTINGS, all, what).await?;
        self.send(Method::POST, "/lol-game-settings/v1/save", &json!({}), what).await?;
        // Believed only once League says so itself.
        for _ in 0..8 { if self.get(GAME_SETTINGS).await.is_some_and(|v| done(&v)) { return Ok(true); } tokio::time::sleep(Duration::from_millis(200)).await; }
        Ok(false)
    }
    /// Only when you click it.
    pub async fn set_camp_timers(&self, on: bool, free: impl Fn() -> Result<(), String>) -> Result<(), String> {
        let mut all = self.get(GAME_SETTINGS).await.ok_or(SILENT)?;
        match Self::camp_timers(&all) { Some(now) if now == on => return Ok(()), Some(_) => {} None => return Err("League didn’t say how this is set. Change it in a game instead, under Interface.".into()) }
        all["HUD"]["MinimapEnableAllTimers"] = json!(on);
        if on && all["HUD"]["ShowNeutralCamps"] == false { all["HUD"]["ShowNeutralCamps"] = json!(true); }
        if self.put_settings(&all, "minimap timers", free, |v| Self::camp_timers(v) == Some(on)).await? { Ok(()) } else { Err("League kept it as it was. Change it in a game instead, under Interface.".into()) }
    }
    /// Only when you ask for it.
    pub async fn go_borderless(&self, free: impl Fn() -> Result<(), String>) -> Result<(), String> {
        let mut all = self.get(GAME_SETTINGS).await.ok_or(SILENT)?;
        match Self::window_mode(&all) { Some(0) => {} Some(_) => return Ok(()), None => return Err("League didn’t say which window mode it uses. Change it in a game instead.".into()) }
        all["General"]["WindowMode"] = json!(2);
        if self.put_settings(&all, "window mode", free, |v| Self::window_mode(v) == Some(2)).await? { Ok(()) } else { Err("League kept Fullscreen. Change it in a game instead.".into()) }
    }
    /// True when exactly these pages of ours are in the client's list, in this order. None when League did not say.
    pub async fn has_items(&self, sets: &[Value]) -> Option<bool> {
        let me = self.get("/lol-summoner/v1/current-summoner").await?["summonerId"].as_i64()?;
        let v = self.get(&format!("/lol-item-sets/v1/item-sets/{me}/sets")).await?;
        let pages = |l: &[Value]| { let mut t: Vec<(i64, String)> = l.iter().filter(|s| ours(&s["title"])).filter_map(|s| Some((s["sortrank"].as_i64().unwrap_or(0), s["title"].as_str()?.into()))).collect(); t.sort(); t };
        Some(pages(v["itemSets"].as_array()?) == pages(sets))
    }
    /// Where the game looks for shop pages that aren't in the client's list. Only there a page can say how far up it goes: the client gives all of its pages the same low number,
    /// so those of Blitz stood above ours. Not on a Mac, where the folder is inside League's app and macOS guards that against other programs.
    fn shelf(&self) -> Option<PathBuf> {
        if !cfg!(windows) { return None; }
        let config = self.home.as_ref()?.join("Config");
        config.is_dir().then(|| config.join("Global/Recommended"))
    }
    /// True when the pages are in League's folder now. Otherwise as many as possible are taken out of it.
    fn shelve(&self, sets: &[Value]) -> bool {
        let Some(dir) = self.shelf() else { return false };
        let done = fill(&dir, sets).is_ok();
        if !done { let _ = fill(&dir, &[]); }
        done
    }
    /// Puts the Peel pages on top of the shop: into League's folder, or into the client's list where that doesn't work. Never both, or every page would be there twice.
    pub async fn show_items(&self, sets: &[Value]) -> Result<(), String> {
        if !self.shelve(sets) { return self.put_items(sets).await; }
        if self.has_items(&[]).await == Some(false) { let _ = self.put_items(&[]).await; }
        Ok(())
    }
    /// Puts them back when another app has changed something. None when there was nothing to do in the client's list.
    pub async fn mend_items(&self, sets: &[Value]) -> Option<Result<(), String>> {
        let list = if self.shelve(sets) { &[] } else { sets };
        if self.has_items(list).await? { None } else { Some(self.put_items(list).await) }
    }
    /// The pages in League's folder show for every champion, so they go after the game. The ones in the client's list are only for the champion you played.
    /// True when that worked, so false where the client's list is used.
    pub fn clear_items(&self) -> bool { self.shelve(&[]) }
    /// Replace the Peel pages in the client's list. League stores all item sets as one list, so the player's own go back exactly as they came.
    pub async fn put_items(&self, sets: &[Value]) -> Result<(), String> {
        let me = self.get("/lol-summoner/v1/current-summoner").await.and_then(|v| v["summonerId"].as_i64()).ok_or(SILENT)?;
        let path = format!("/lol-item-sets/v1/item-sets/{me}/sets");
        // Without the current list there is nothing safe to write.
        let list = async || self.get(&path).await.ok_or("League didn’t share your item sets");
        let (mut now, id) = (list().await?, me.to_string());
        // Your own sets were there before. League may still be loading them, so ask once more before believing they are gone.
        let had = || store().get(SETS, &id).is_some_and(|v| has_own_sets(&v));
        if !has_own_sets(&now) && had() && !self.sure.swap(true, SeqCst) { tokio::time::sleep(Duration::from_secs(3)).await; now = list().await?; }
        // A copy of your own sets, in case League ever hands out an empty list. A list without any of your sets never replaces the copy.
        if has_own_sets(&now) { store().put(SETS, &id, &now); }
        let body = merge_sets(now, sets).ok_or("League didn’t share your item sets")?;
        self.send(Method::PUT, &path, &body, "shop page").await.map(drop)
    }

    /// Riot's own suggestions, to fill up to three choices.
    pub async fn riot_runes(&self, champ: i64, role: &str, map: i64) -> Option<Vec<RunePage>> {
        let role = if role.is_empty() { "NONE" } else { role };
        let v = self.get(&format!("/lol-perks/v1/recommended-pages/champion/{champ}/position/{role}/map/{map}")).await?;
        Some(v.as_array()?.iter().filter_map(|p| {
            let perks: Vec<i64> = p["perks"].as_array()?.iter().filter_map(|x| x["id"].as_i64()).collect();
            (perks.len() == 9).then(|| Some(RunePage { primary: p["primaryPerkStyleId"].as_i64()?, sub: p["secondaryPerkStyleId"].as_i64()?, perks }))?
        }).collect())
    }
}

/// Whether the runes in use became your choice between these two looks, before Peel set any. None when nobody did anything. It doesn't count when League made
/// the page from what it recommends for a champion, as it may do that by itself, and a page of ours that you switch to is like a click in the app.
pub fn by_hand(was: &Value, now: &Value) -> Option<bool> {
    let id = |v: &Value| v["id"].as_i64().filter(|i| *i > 0);
    if now["recommendationChampionId"].as_i64().is_some_and(|c| c > 0) { return None; }
    if id(was)? == id(now)? { (was["selectedPerkIds"] != now["selectedPerkIds"]).then_some(true) } else { Some(!ours(&now["name"])) }
}
/// Whether this is a page of ours with exactly these runes, and not one with our old name. League may keep them in another order.
fn holds(v: &Value, page: &RunePage) -> bool {
    let sorted = |mut p: Vec<i64>| { p.sort_unstable(); p };
    v["name"].as_str().is_some_and(|n| n.starts_with(OURS)) && sorted(v["selectedPerkIds"].as_array().into_iter().flatten().filter_map(Value::as_i64).collect()) == sorted(page.perks.clone())
}
/// Whether the list holds a set that Peel did not make.
pub fn has_own_sets(all: &Value) -> bool { all["itemSets"].as_array().is_some_and(|l| l.iter().any(|s| !ours(&s["title"]))) }
/// The list with our old sets swapped for the new ones. None when it does not look like a list of item sets.
pub fn merge_sets(mut all: Value, sets: &[Value]) -> Option<Value> {
    let list = all.get_mut("itemSets")?.as_array_mut()?;
    list.retain(|s| !ours(&s["title"]));
    list.splice(0..0, sets.iter().cloned());
    Some(all)
}

#[derive(Debug, Clone, Default, PartialEq, serde::Serialize)]
pub struct Seat { pub champ: i64, pub locked: bool, pub role: String, pub me: bool }

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Draft {
    pub allies: Vec<Seat>, pub enemies: Vec<Seat>, pub banned: Vec<i64>, pub bench: Vec<i64>, pub has_bench: bool, /** everyone has picked, so the whole bench can be used */ pub open: bool, /** you have a champion. Until then League shows your ARAM cards */ pub picked: bool,
    /// The number of your own pick while it is open. None while you ban, as Peel never does that for you.
    pub pick: Option<i64>,
    pub my_champ: i64, pub my_role: String, pub hover: i64, /** the summoner spells you have now */ pub my_spells: [i64; 2],
    /// ban, pick, wait or done
    pub step: String, pub ms_left: i64,
    /// Everything was chosen in the lobby, as for Swiftplay.
    pub skipped: bool,
}
impl Draft {
    /// The champion you have, or the one you are considering. After a swap the hover still names the one you gave away.
    pub fn mind(&self) -> i64 { if self.my_champ > 0 { self.my_champ } else { self.hover } }
}

/// League's own pause: a champion that has just come to the bench can't be taken for three seconds, and after you got another one none of them can.
/// It is kept here too, so that a click in Peel is never faster than one in League.
#[derive(Debug, Default)]
pub struct Pause { mine: i64, since: Vec<(i64, f64)> }
impl Pause {
    /// Which of the champions that are `there` you can take at `now`, once they have been there for `wait`, in seconds, and when to look again.
    pub fn over(&mut self, mine: i64, there: &[i64], wait: f64, now: f64) -> (Vec<i64>, Option<f64>) {
        if self.mine != mine { *self = Self { mine, since: vec![] }; }
        self.since.retain(|s| there.contains(&s.0));
        for c in there { if !self.since.iter().any(|s| s.0 == *c) { self.since.push((*c, now)); } }
        let left = |s: &(i64, f64)| s.1 + wait - now;
        (self.since.iter().filter(|s| left(s) <= 0.0).map(|s| s.0).collect(), self.since.iter().map(left).filter(|l| *l > 0.0).reduce(f64::min))
    }
}

pub fn parse_draft(v: &Value) -> Draft {
    let me = v["localPlayerCellId"].as_i64().unwrap_or(-1);
    let empty = vec![];
    let actions: Vec<&Value> = v["actions"].as_array().unwrap_or(&empty).iter().flat_map(|g| g.as_array().into_iter().flatten()).collect();
    let done = |cell: i64| actions.iter().any(|a| a["actorCellId"].as_i64() == Some(cell) && a["type"] == "pick" && a["completed"] == true);
    let has_bench = v["benchEnabled"].as_bool().unwrap_or(false);
    let has_picks = actions.iter().any(|a| a["type"] == "pick");
    let seats = |k: &str| -> Vec<Seat> {
        v[k].as_array().unwrap_or(&empty).iter().map(|p| {
            let cell = p["cellId"].as_i64().unwrap_or(-2);
            let (c, hover) = (p["championId"].as_i64().unwrap_or(0), p["championPickIntent"].as_i64().unwrap_or(0));
            Seat { champ: if c > 0 { c } else { hover.max(0) }, locked: c > 0 && (k == "theirTeam" || !has_picks || done(cell)),
                role: p["assignedPosition"].as_str().unwrap_or("").to_uppercase(), me: cell == me }
        }).collect()
    };
    let (allies, enemies) = (seats("myTeam"), seats("theirTeam"));
    let mut banned: Vec<i64> = actions.iter().filter(|a| a["type"] == "ban" && a["completed"] == true).filter_map(|a| a["championId"].as_i64()).filter(|c| *c > 0).collect();
    for side in ["myTeamBans", "theirTeamBans"] {
        for b in v["bans"][side].as_array().into_iter().flatten().filter_map(Value::as_i64).filter(|c| *c > 0) { if !banned.contains(&b) { banned.push(b); } }
    }
    let mine = allies.iter().find(|s| s.me).cloned().unwrap_or_default();
    let my = v["myTeam"].as_array().into_iter().flatten().find(|p| p["cellId"].as_i64() == Some(me));
    let my_spells = my.map(|p| ["spell1Id", "spell2Id"].map(|k| p[k].as_i64().unwrap_or(0))).unwrap_or_default();
    let active = |t: &str| actions.iter().any(|a| a["actorCellId"].as_i64() == Some(me) && a["type"] == t && a["isInProgress"] == true && a["completed"] != true);
    let hovering = actions.iter().find(|a| a["actorCellId"].as_i64() == Some(me) && a["type"] == "pick").and_then(|a| a["championId"].as_i64()).unwrap_or(0);
    let step = if has_bench || mine.locked { "done" } else if active("ban") { "ban" } else if active("pick") { "pick" } else { "wait" };
    Draft {
        skipped: v["skipChampionSelect"] == true,
        // League takes the bench away for the last seconds before the game starts.
        bench: v["benchChampions"].as_array().into_iter().flatten().filter(|_| v["timer"]["phase"] != "GAME_STARTING").filter_map(|b| b["championId"].as_i64()).collect(), has_bench, open: v["timer"]["phase"] != "BAN_PICK", 
        pick: if active("ban") { None } else { actions.iter().find(|a| a["actorCellId"].as_i64() == Some(me) && a["type"] == "pick" && a["completed"] != true).and_then(|a| a["id"].as_i64()) },
        picked: my.is_some_and(|p| p["championId"].as_i64().unwrap_or(0) > 0),
        my_champ: if mine.locked || has_bench { mine.champ } else { 0 }, my_role: mine.role.clone(),
        my_spells, hover: if hovering > 0 { hovering } else { mine.champ }, step: step.into(),
        // A draft without a time limit reports an enormous number instead.
        ms_left: v["timer"]["adjustedTimeLeftInPhase"].as_i64().filter(|ms| (0..3_600_000).contains(ms)).unwrap_or(0), allies, enemies, banned,
    }
}
