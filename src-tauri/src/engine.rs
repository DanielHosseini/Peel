//! Watches the League client and the running game, and keeps one state that both windows draw.
use crate::{advise::{self, *}, damage, lcu::{self, Lcu, Seat}, live, lobby::{self, Lobby, Record}, mine::{self, Book}, report::{self, Report}, sheet::{self, Matchup, Sheet}, opgg::{self, LANES, Opgg, RunePage, Want}, hud, startup, statics::{Augment, Champ, Statics, now_ms}, store::{DRAFT, SETTINGS, store}, update, vision};
use futures_util::{SinkExt, StreamExt};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::{collections::{HashMap, HashSet}, sync::{Arc, Mutex, RwLock, atomic::{AtomicI64, AtomicU64, Ordering::SeqCst}}, time::{Duration, Instant}};
use tauri::{AppHandle, Emitter, Manager, PhysicalPosition, PhysicalSize, Runtime, WebviewWindow, Wry};
use tokio_tungstenite::tungstenite::{Message, client::IntoClientRequest};

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Settings { pub auto_runes: bool, pub pop_up: bool, pub augments: bool, pub players: bool, pub second_screen: bool, pub item_sets: bool, pub bench: bool, pub spells: bool, /** marks the best champion in League's own window, in ARAM */ pub best_pick: bool,
    /// Flash on the left or right key: auto, left or right
    pub flash: String, /** draw over the game at all, and which parts */ pub overlay: bool, pub objectives: bool, pub relics: bool, pub inhibs: bool, pub trinket: bool, pub items: bool, pub skill: bool, pub details: bool, /** hides and shows the whole overlay */ pub shortcut: String,
    /// The X button hides the window and Peel keeps running. Off means it quits.
    pub close_to_tray: bool, /** kept by Windows, see `startup` */ pub start_with_windows: bool, /** still has to explain why Borderless is better */ pub window_tip: bool, /** gets newer versions by itself */ pub updates: bool }
impl Default for Settings { fn default() -> Self { Self { auto_runes: true, pop_up: true, augments: true, players: true, second_screen: true, item_sets: true, bench: true, spells: true, best_pick: true, flash: "auto".into(), overlay: true, objectives: true, relics: true, inhibs: true, trinket: true, items: true, skill: true, details: true, shortcut: "Ctrl+Shift+X".into(), close_to_tray: true, start_with_windows: false, window_tip: true, updates: true } } }
impl Settings {
    pub fn load() -> Self { store().get(SETTINGS, "").unwrap_or_default() }
    /// These settings with only the given ones changed. None when that makes no sense.
    pub fn with(&self, change: serde_json::Map<String, Value>) -> Option<Self> { let mut v = serde_json::to_value(self).ok()?; v.as_object_mut()?.extend(change); serde_json::from_value(v).ok() }
}

#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct RuneChoice { pub page: RunePage, pub games: i64, pub rate: f64, /** usual, lane or riot */ pub source: &'static str }

/// Peel has just switched your summoner spells: the ones you have now, and whether only Flash went to the other key.
#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct SpellNote { pub spells: [i64; 2], pub moved: bool }

#[derive(Debug, Clone, Default, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Select {
    pub allies: Vec<Seat>, pub enemies: Vec<Seat>, pub banned: Vec<i64>, pub bench: Vec<Pick>, pub has_bench: bool,
    /// `bench` holds the cards you may pick from at the start of ARAM.
    pub offered: bool, /** ARAM: the cards or the bench from left to right, as League has them */ pub shown: Vec<i64>,
    /// The one to mark in `bench` or `picks`. None while its numbers are still coming in, because then another one can turn out to be the best.
    pub best: Option<advise::Best>,
    /// The champions in `bench` or `picks` that a click gets you now.
    pub free: Vec<i64>,
    pub step: String, pub ends_at: i64, pub role: String, pub champ: i64,
    pub picks: Vec<Pick>, /** for your lane */ pub bans: Vec<Ban>, /** against the other lanes */ pub team_bans: Vec<Ban>, pub runes: Vec<RuneChoice>, pub rune: usize,
    /// saving, saved, off, yours, nothing, or a sentence when there is more to say
    pub rune_state: String, /** League uses the page at `rune`, or does in a moment. Without it that one is only the best one, and must not look as if it were in use */ pub rune_on: bool,
    /// The ways to build your champion, the one on top of League's shop, and why it is that one. Without a reason it was your choice.
    pub ways: Vec<Way>, pub way: usize, pub way_why: String,
    /// They are pages in League's shop: empty, saved, or a sentence saying what went wrong.
    pub shop: String,
    /// Your summoner spells, and who chose them: set, yours, or a sentence saying what went wrong.
    pub spells: [i64; 2], pub spell_state: String, /** for a moment after Peel switched them */ pub spell_note: Option<SpellNote>, /** the two Peel would take, on your keys, for the button that puts them in League */ pub best_spells: Option<[i64; 2]>,
    /// The enemy in your lane, and one line on how to play it.
    pub foe: i64, pub tip: String,
    /// For the champion you have or are considering.
    pub combos: Vec<Combo>, pub skills: Option<SkillPlan>, pub about: Option<About>,
    /// Mayhem only: what to hope for. Mayhem has no runes.
    pub augments: Vec<AugmentTip>,
    /// An answer is still on its way.
    pub waiting: bool,
}
impl Select {
    fn page(&self) -> Option<&RunePage> { self.runes.get(self.rune).map(|r| &r.page) }
    /// A page you picked stays yours, in the list and in League, whatever is learned later.
    fn keep(&mut self, mine: RuneChoice) {
        self.rune = self.runes.iter().position(|r| r.page.perks[0] == mine.page.perks[0]).unwrap_or_else(|| { self.runes.truncate(2); self.runes.push(mine.clone()); self.runes.len() - 1 });
        self.runes[self.rune] = mine;
    }
    /// The same for the build you picked.
    fn keep_way(&mut self, mine: Way) {
        // A name can go by what else is in the list, so the same items are the same build too.
        let same = |w: &Way| w.items == mine.items || w.name == mine.name;
        let at = self.ways.iter().position(same);
        self.ways.retain(|w| !same(w));
        self.ways.truncate(3);
        self.way = at.unwrap_or(3).min(self.ways.len());
        self.ways.insert(self.way, mine);
        self.way_why.clear();
    }
}
/// The rune pages that Peel put into League, the one in use, and what was said about it.
#[derive(Clone)]
struct Put { champ: i64, runes: Vec<RuneChoice>, at: usize, said: String, when: Instant }
impl Put { fn fits(&self, s: &Select) -> bool { self.champ == s.champ && self.runes == s.runes && self.at == s.rune } }
#[derive(Debug, Clone, Default, Serialize, PartialEq)]
pub struct Row { pub champ: i64, pub gold: i64, pub level: i64, pub kda: [i64; 3], pub me: bool, pub dead: bool }
/// The champion you have or are considering: how it does, how you do on it, how it fits your team.
#[derive(Debug, Clone, Default, Serialize, PartialEq)]
pub struct About { pub champ: i64, /** in the Mayhem list, or ' ' */ pub grade: char, /** 0 when it's too rare in your lane for any numbers */ pub rate: f64, pub games: i64, pub rank: i64, pub of: usize, pub styles: Vec<opgg::Style>, pub mine: Option<Record>, pub points: i64, pub fit: Vec<String> }
/// What is left to show when the game is over.
#[derive(Debug, Clone, Default, Serialize, PartialEq)]
pub struct After { pub won: Option<bool>, pub champ: i64, pub kda: [i64; 3], pub gold: i64, /** compared with your lane opponent */ pub foe: i64, pub lead: i64, /** everything about the game, a moment later */ pub report: Option<Report> }
#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct OfferTip { pub x: f64, pub y: f64, pub best: bool, /** every card was read and understood */ pub sure: bool, pub tip: AugmentTip }
#[derive(Debug, Clone, Default, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Game {
    pub allies: Vec<Row>, pub enemies: Vec<Row>, pub threat: Option<Threat>, pub buys: Vec<Buy>, /** a point to spend now */ pub skill: Option<char>, /** where the next point goes */ pub next: Option<char>, /** how you are doing against your opponent, who is 0 when that is the average enemy */ pub bench: Vec<report::Bench>, pub rival: i64, /** your lead in item gold so far, every 15 seconds */ pub trend: Vec<i64>, /** seconds until all that starts */ pub bench_in: i64, /** about to appear on the map */ pub spawns: Vec<advise::Spawn>, pub combos: Vec<Combo>,
    pub dead: bool, /** health relics that are away, on the minimap */ pub relics: Vec<hud::Relic>, /** inhibitors that are down, there too */ pub inhibs: Vec<hud::Relic>, /** where your trinket is, while it can be used: middle and size */ pub trinket: Option<[f64; 3]>, /** which trinket you have */ pub ward: i64, pub offers: Vec<OfferTip>,
}
#[derive(Debug, Clone, Default, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct State {
    /// offline, idle, queue, found, select, loading, game, after
    pub phase: String,
    /// rift, aram, mayhem, arena, classic, other
    pub mode: String,
    pub select: Option<Select>, pub game: Option<Game>, pub after: Option<After>, pub lobby: Option<Lobby>,
    /// OP.GG did not answer the last question.
    pub no_stats: bool,
    /// League has the screen to itself, so nothing can be drawn over it. None until something has told us.
    pub fullscreen: Option<bool>,
    /// League's own timers for every camp on the minimap. None while League hasn't said.
    pub camp_timers: Option<bool>,
    /// You hid the whole overlay with the shortcut. It comes back when you press that again, and when champion select or the game is over.
    pub hidden: bool, /** you hid the loading screen cards with Space, which says nothing about the game after it */ pub away: bool,
}
impl State {
    /// ARAM's cards or bench are on screen, so there is something to mark in League's window.
    pub fn choosing(&self) -> bool { self.phase == "select" && self.game.is_none() && self.select.as_ref().is_some_and(|s| !s.shown.is_empty()) }
    /// The shortcut: everything goes, or whatever is hidden comes back. When there is nothing to hide a stray press does nothing, or the next game would start without its overlay.
    pub fn hide(&mut self) { if matches!(self.phase.as_str(), "loading" | "game") || self.choosing() { (self.hidden, self.away) = (!self.hidden && !self.away, false); } }
    /// Space: the same, but only for the cards on the loading screen.
    pub fn put_away(&mut self) { if self.game.is_none() && self.lobby.is_some() { (self.hidden, self.away) = (false, !self.hidden && !self.away); } }
    fn show_all(&mut self) { (self.hidden, self.away) = (false, false); }
}

/// Puts together what the client says about Fullscreen and what a running game shows.
#[derive(Debug, Default)]
pub struct Screen { pub full: Option<bool>, said: Option<bool>, free: u8 }
impl Screen {
    /// A client that just started: its first answer counts, whatever was seen before.
    pub fn restart(&mut self) { self.said = None; }
    /// The client can lag behind a change made during a game, so only a new answer counts.
    pub fn hear(&mut self, full: bool) { if self.said.replace(full) != Some(full) { self.full = Some(full); } }
    /// Called twice a second while the game is in front. When the game opens or closes, it loses the screen for a moment, so that is only believed after three seconds.
    pub fn see(&mut self, full: bool) { self.free = if full { 0 } else { (self.free + 1).min(6) }; if full || self.free == 6 { self.full = Some(full); } }
    pub fn over(&mut self) { self.free = 0; }
}

/// `R` is the real window system. The tests in `flow.rs` run it on a pretend one, without any window.
pub struct Engine<R: Runtime = Wry> {
    pub app: AppHandle<R>, /** changes when a new patch comes out, so take a copy with `s()` and use that one to the end */ now: RwLock<Arc<Statics>>, pub stats: Opgg,
    /// The client just connected, so look for a new patch.
    look: tokio::sync::Notify,
    pub state: Mutex<State>, screen: Mutex<Screen>, pub settings: RwLock<Settings>, pub client: RwLock<Option<Lcu>>,
    queue: Mutex<i64>, /** League's own name for the mode, None until it said so */ kind: Mutex<Option<String>>, /** the spells it offers there, None when it doesn't say */ offered: Mutex<Option<HashSet<i64>>>, /** whose last games these are, and the games as the client lists them */ history: RwLock<(String, Value)>, game_id: Mutex<i64>, /** the last game seen being played, before this champion select */ last_game: AtomicI64, /** the number of this champion select, 0 when the client gave none */ drafting: AtomicI64, /** ARAM: the champions on your cards, also after you picked one */ cards: RwLock<Vec<i64>>, pause: Mutex<lcu::Pause>, /** goes up with every look at it, as only the last one has to be followed by another */ pause_run: AtomicU64, pickable: RwLock<HashSet<i64>>, draft: Mutex<Option<lcu::Draft>>,
    /// The page you picked for a champion, here or in League, the pages now in League, Riot's own suggestions, and the page in use when champion select began.
    chosen: Mutex<HashMap<i64, RuneChoice>>, /** the build you picked for a champion */ built: Mutex<HashMap<i64, Way>>, put: Mutex<Option<Put>>, suggested: Mutex<HashMap<(i64, String, i64), Vec<RunePage>>>, start: Mutex<Value>,
    /// You took over the runes yourself in League, for this champion select.
    yours: Mutex<bool>, saving: tokio::sync::Mutex<()>,
    spells: tokio::sync::Mutex<advise::SpellHand>,
    /// The champion, the pages of ours that belong in the shop, and how putting them there went.
    shop: tokio::sync::Mutex<Option<(i64, Vec<Value>, String)>>, /** pictures to recognise things on screen by. None while one is on its way */ icons: Mutex<HashMap<String, Option<Arc<vision::Shot>>>>,
    /// What the League client last said, as the running game can outlive it by a moment.
    told: Mutex<String>,
    /// When the game's own clock stood at zero.
    began: Mutex<Option<Instant>>, /** inhibitors that are down, and when they fell */ fell: Mutex<Vec<(usize, f64)>>, /** when the shortcut was last pressed */ pressed: Mutex<Option<Instant>>,
    composing: tokio::sync::Mutex<()>,
    /// Goes up with every game, so lookups for an old one stop.
    lobby_run: AtomicU64, /** the same for reading your list */ read_run: AtomicU64, shop_run: AtomicU64, /** goes up with every note about your spells, so an old one doesn't take a new one away */ note_run: AtomicU64,
    /// Your own games and champions, for the start pages. The locks keep two readers from asking the client at once: for the list, and for whole games, which can take minutes the first time.
    pub book: RwLock<Book>, /** what each champion's damage is made of */ hits: RwLock<damage::Learned>, reading: tokio::sync::Mutex<()>, studying: tokio::sync::Mutex<()>,
}

/// The mode, whether ARAM statistics fit it, and the map. Mayhem borrows ARAM's, as Mayhem games are not shared.
pub fn mode_of(queue: i64, game_mode: &str) -> (&'static str, bool, i64) {
    match game_mode {
        // First, by its queue: whatever the client calls it, today's runes and items don't fit League Classic.
        m if m == "JADE" || matches!(queue, 3260..=3269 | 4300..=4310) => ("classic", false, 11),
        m if m.starts_with("KIWI") => ("mayhem", true, 12),
        "ARAM" => ("aram", true, 12),
        "CHERRY" => ("arena", false, 30),
        "CLASSIC" | "SWIFTPLAY" | "PRACTICETOOL" => ("rift", false, 11),
        _ => match queue { 2400..=2410 | 2450 | 3240 | 3270 | 3280 => ("mayhem", true, 12), 450 | 720 => ("aram", true, 12), 1700..=1799 => ("arena", false, 30), 400..=490 | 700 | 710 | 3140 => ("rift", false, 11), _ => ("other", false, 11) },
    }
}

/// Nothing Peel knows fits these modes: no advice, and nothing is written to League.
fn silent(mode: &str) -> bool { matches!(mode, "arena" | "classic") }
const LATE: &str = "Champion select is over, so your runes stay as they are";
/// How long both windows say that Peel switched your spells.
const NOTED: Duration = Duration::from_secs(10);
/// For this long after a change League may still show the old rune page.
const SETTLE: Duration = Duration::from_secs(3);
/// How long League's client gives its first answer about someone's games again, whatever it is asked, in milliseconds. That is 300 seconds at most (patch 16.24), and a little more to be sure. The tests make it short.
pub static MEMORY: AtomicU64 = AtomicU64::new(330_000);

/// Nothing more will come for this game. No timeline yet means it's too early, but a game older than a day won't get one any more.
fn settled(game: &Value, line: &Value) -> bool { !line.is_null() || game["gameCreation"].as_i64().is_some_and(|t| now_ms() as i64 - t > 86_400_000) }
fn place(role: &str) -> usize { LANES.iter().position(|r| r.0 == role).unwrap_or(9) }
/// A team from top to support, everyone with their lane. The lanes given are used only when they make sense: five players, five lanes.
/// Otherwise the most likely ones, or none without `tiers`.
fn in_lanes<T>(team: Vec<T>, tiers: &opgg::Tiers, of: impl Fn(&T) -> (i64, String)) -> Vec<(T, String)> {
    let (champs, mut roles): (Vec<i64>, Vec<String>) = team.iter().map(of).unzip();
    if roles.iter().map(|r| place(r)).filter(|p| *p < 9).collect::<HashSet<_>>().len() != team.len() { roles = if tiers.is_empty() { vec![String::new(); team.len()] } else { opgg::lanes(&champs, tiers).into_iter().map(String::from).collect() }; }
    let mut v: Vec<_> = team.into_iter().zip(roles).collect();
    v.sort_by_key(|x| place(&x.1));
    v
}

impl<R: Runtime> Engine<R> {
    pub fn new(app: AppHandle<R>, s: Statics) -> Arc<Self> {
        let state = State { phase: "offline".into(), mode: "other".into(), ..Default::default() };
        let stats = Opgg::new(&s.version);
        Arc::new(Self {
            app, now: RwLock::new(Arc::new(s)), look: Default::default(), stats, state: Mutex::new(state), screen: Default::default(), settings: RwLock::new(Settings::load()), client: RwLock::new(None), queue: Mutex::new(0), began: Default::default(), fell: Default::default(), pressed: Default::default(), kind: Default::default(), offered: Default::default(),
            history: Default::default(), game_id: Default::default(), last_game: Default::default(), drafting: Default::default(), cards: Default::default(), pause: Default::default(), pause_run: Default::default(), pickable: Default::default(), draft: Default::default(), chosen: Default::default(), built: Default::default(), put: Default::default(),
            suggested: Default::default(), start: Default::default(), yours: Default::default(), saving: Default::default(), told: Default::default(), shop: Default::default(), spells: Default::default(), icons: Default::default(), composing: Default::default(), lobby_run: Default::default(), read_run: Default::default(), shop_run: Default::default(), note_run: Default::default(), book: RwLock::new(Book::load()), hits: RwLock::new(store().all(damage::KIND).into_iter().collect()), reading: Default::default(), studying: Default::default(),
        })
    }
    pub fn s(&self) -> Arc<Statics> { self.now.read().unwrap().clone() }
    /// Change the state and tell the windows, but only if something really changed.
    pub fn update(&self, f: impl FnOnce(&mut State)) {
        let mut st = self.state.lock().unwrap();
        let before = st.clone();
        f(&mut st);
        if *st != before { let _ = self.app.emit("state", &*st); }
    }
    /// The augment list, with OP.GG's wording for cards that came without any.
    fn cards(&self, champ: i64) -> Vec<Augment> {
        let text = self.stats.cards(champ);
        self.s().augments.iter().map(|a| { let mut a = a.clone(); if a.desc.is_empty() { if let Some(t) = text.get(&a.id) { a.desc = t.clone(); } } a }).collect()
    }
    fn stats_mode(&self) -> (String, bool, i64) {
        let mode = self.state.lock().unwrap().mode.clone();
        match mode.as_str() { "mayhem" | "aram" => (mode, true, 12), "arena" => (mode, false, 30), _ => (mode, false, 11) }
    }
    /// Switches work at once, also in the middle of a draft or a game. Most are read where they matter; these need a push.
    pub fn settings_changed(self: &Arc<Self>, old: &Settings) {
        let players = self.settings.read().unwrap().players;
        if old.players && !players { self.lobby_run.fetch_add(1, SeqCst); self.update(|s| s.lobby = None); }
        let on = matches!(self.told.lock().unwrap().as_str(), "loading" | "game");
        // Turned on means that you want to see it, also when you hid it before.
        let (overlay, marks) = { let s = self.settings.read().unwrap(); (!old.overlay && s.overlay, !old.best_pick && s.best_pick) };
        self.update(|s| if overlay || marks && s.phase == "select" { s.show_all(); });
        if !old.players && players && on { let c = self.client.read().unwrap().clone(); if let Some(c) = c { self.meet(&c); } }
        let off = old.item_sets && !self.settings.read().unwrap().item_sets && *self.told.lock().unwrap() == "select";
        // Runes, builds and spells are set while the draft is drawn. Without a draft this does nothing.
        let e = self.clone(); tauri::async_runtime::spawn(async move {
            // Nobody would change the pages in League's folder after a swap, and you can't delete them in League.
            if off { let c = e.client.read().unwrap().clone(); if let Some(c) = c { e.clear_shop(&c).await; } }
            e.compose().await
        });
    }
    /// Fetch what is missing without holding anything up. The draft is drawn again as each answer lands.
    fn want(self: &Arc<Self>, wants: Vec<Want>) {
        for w in self.stats.claim(wants) {
            let e = self.clone();
            tauri::async_runtime::spawn(async move {
                let ok = e.stats.fetch(&e.s(), &w).await;
                // A champion's page says itself what it couldn't load. In a draft or game this would then still be there.
                if !matches!(w, Want::Cards(_)) { let tiers = matches!(w, Want::Tiers); e.update(|s| if ok || tiers || s.select.is_some() || s.game.is_some() { s.no_stats = !ok }); }
                // Also when this one failed: it can be the last of a batch.
                e.stats.save();
                let _ = if matches!(w, Want::Tiers) { if ok { e.app.emit("tiers", ()) } else { Ok(()) } } else { e.app.emit("sheet", ()) };
                e.compose().await;
                // Drawing the draft again asks for whatever is still missing.
                if let Some(t) = e.stats.retry_in(&w).filter(|_| !ok) { tokio::time::sleep(t + Duration::from_millis(100)).await; e.compose().await; let _ = e.app.emit("sheet", ()); }
            });
        }
    }

    pub fn start(self: &Arc<Self>) {
        self.glance();
        self.want(vec![Want::Tiers]);
        let e = self.clone(); tauri::async_runtime::spawn(async move { e.watch_client().await });
        let e = self.clone(); tauri::async_runtime::spawn(async move { e.watch_game().await });
        let e = self.clone(); tauri::async_runtime::spawn(async move { e.watch_patch().await });
        let e = self.clone(); tauri::async_runtime::spawn(async move { e.watch_keys().await });
        let e = self.clone(); tauri::async_runtime::spawn(async move { e.watch_updates().await });
        let e = self.clone(); std::thread::spawn(move || e.watch_screen());
        let e = self.clone(); std::thread::spawn(move || e.watch_augments());
    }

    /// macOS can ask again whether Peel may see the screen. It should do that now and not in a game.
    fn glance(&self) {
        #[cfg(target_os = "macos")]
        if { let s = self.settings.read().unwrap(); s.augments || s.overlay && (s.relics || s.inhibs || s.trinket) } { crate::mac::glance(); }
    }

    // ---- New patches ----

    /// Nobody is drafting, loading or playing, so names and pictures may change.
    fn calm(&self) -> bool { !matches!(self.told.lock().unwrap().as_str(), "select" | "loading" | "game") && self.state.lock().unwrap().game.is_none() }
    /// Looks at the start, when the client connects and every three hours. Riot can publish the data days after the patch itself.
    async fn watch_patch(self: Arc<Self>) {
        loop {
            while !self.calm() { tokio::time::sleep(Duration::from_secs(20)).await; }
            if let Ok(Some(new)) = Statics::newer(Some(&self.s())).await {
                // A draft can have started meanwhile.
                while !self.calm() { tokio::time::sleep(Duration::from_secs(20)).await; }
                self.stats.on_patch(&new.version, false);
                *self.now.write().unwrap() = Arc::new(new);
                self.icons.lock().unwrap().clear();
                // Both windows load everything again.
                let _ = self.app.emit("ready", ());
                self.want(vec![Want::Tiers]);
            }
            // Not twice within ten minutes, or a client that keeps coming and going would mean constant asking.
            let wait = |s| tokio::time::sleep(Duration::from_secs(s));
            tokio::select! { _ = wait(3 * 3600) => {}, _ = async { wait(600).await; self.look.notified().await } => {} }
        }
    }

    /// Looks for a newer Peel at the start and every three hours, and puts it in place. Never during a draft or a game.
    async fn watch_updates(self: Arc<Self>) {
        let wait = |s| tokio::time::sleep(Duration::from_secs(s));
        let may = || self.calm() && self.settings.read().unwrap().updates;
        wait(30).await;
        // By now this version works, so the one before it can go.
        update::clean();
        loop {
            while !may() { wait(20).await; }
            let mut hours = 3;
            if let Some(found) = update::look().await && let Some(new) = update::fetch(&found).await {
                while !may() { wait(20).await; }
                let done = tauri::async_runtime::spawn_blocking(move || update::place(&new)).await.is_ok_and(|r| r.is_ok());
                update::say(|s| if done { (s.ready, s.trouble) = (found.0, String::new()) } else { s.trouble = format!("Peel {} is out, but {}", found.0, if cfg!(windows) { "it can’t replace itself in this folder. Move Peel.exe to another one, such as Documents, and open it there." } else { "macOS wouldn’t let it replace itself. Install it again the way you did the first time." }) });
                let _ = self.app.emit("update", ());
                if done { break; }
                hours = 24;
            }
            wait(hours * 3600).await;
        }
        // The new version takes over by itself only when nobody can notice: the window is closed and League isn't up to anything. Otherwise the title bar has a button for it.
        loop {
            wait(20).await;
            if matches!(self.told.lock().unwrap().as_str(), "" | "offline" | "idle") && self.calm() && self.app.get_webview_window("main").is_some_and(|w| w.is_visible().is_ok_and(|v| !v)) { return crate::restart(&self.app, false); }
        }
    }

    /// The client knows the patch before anyone else. Anything that isn't a version counts as no answer.
    fn learn_patch(self: &Arc<Self>, c: &Lcu) {
        let (e, c) = (self.clone(), c.clone());
        tauri::async_runtime::spawn(async move {
            if let Some(v) = c.get("/lol-patch/v1/game-version").await { if e.stats.on_patch(v.as_str().unwrap_or(""), true) { let _ = e.app.emit("tiers", ()); e.want(vec![Want::Tiers]); } }
            e.look.notify_one();
        });
    }

    // ---- League client ----

    async fn watch_client(self: Arc<Self>) {
        loop {
            let lcu = lcu::find_lock().map(Lcu::new);
            if let Some(c) = lcu { if c.alive().await {
                *self.client.write().unwrap() = Some(c.clone());
                self.screen.lock().unwrap().restart();
                self.glance();
                self.learn_patch(&c);
                self.learn_about_me(&c);
                self.read_games(&c);
                tokio::select! { _ = self.follow(&c) => {}, _ = self.watch_options(&c) => {} }
                *self.client.write().unwrap() = None;
            } }
            self.told.lock().unwrap().clear();
            *self.draft.lock().unwrap() = None;
            // League can close its client while the game loads, and the players on the loading screen are already known.
            let loading = vision::game_open();
            self.update(|s| s.camp_timers = None);
            self.update(|s| if s.game.is_none() && !(loading && s.lobby.is_some()) { s.phase = "offline".into(); s.select = None; s.lobby = None; s.show_all(); });
            tokio::time::sleep(Duration::from_secs(2)).await;
        }
    }

    /// Asks for League's window mode and camp timers for as long as the client is followed, so a change shows up here by itself. During a game `watch_screen` sees the window mode.
    async fn watch_options(&self, c: &Lcu) {
        loop {
            let busy = matches!(self.told.lock().unwrap().as_str(), "loading" | "game");
            if !busy || self.state.lock().unwrap().camp_timers.is_none() || (cfg!(windows) && self.screen.lock().unwrap().full.is_none()) {
                if let Some(v) = c.get(lcu::GAME_SETTINGS).await {
                    self.update(|s| s.camp_timers = Lcu::camp_timers(&v));
                    // On a Mac the overlay lies over the game in every window mode.
                    if let Some(m) = Lcu::window_mode(&v).filter(|_| cfg!(windows)) {
                        let full = { let mut s = self.screen.lock().unwrap(); s.hear(m == 0); s.full };
                        self.update(|s| s.fullscreen = full);
                    }
                }
            }
            tokio::time::sleep(Duration::from_secs(5)).await;
        }
    }

    /// A running game writes its own settings when it ends, and would undo a change made here. The client has other names for a replay or a game you only watch, so the game itself is looked for too, unless a pretend one is used.
    fn no_game(&self, tab: &str) -> Result<(), String> {
        let open = matches!(self.told.lock().unwrap().as_str(), "loading" | "game") || (std::env::var_os("PEEL_LIVE").is_none() && vision::game_open());
        if open { Err(format!("A game is already open, so change it there under {tab}.")) } else { Ok(()) }
    }

    /// The button in the guide.
    pub async fn go_borderless(&self) -> Result<(), String> {
        self.no_game("Video")?;
        let c = self.client.read().unwrap().clone().ok_or("Open League first, then try again.")?;
        c.go_borderless(|| self.no_game("Video")).await?;
        let full = { let mut s = self.screen.lock().unwrap(); s.restart(); s.hear(false); s.full };
        self.update(|s| s.fullscreen = full);
        Ok(())
    }

    /// The switch for League's own camp timers, in Settings.
    pub async fn set_camp_timers(&self, on: bool) -> Result<(), String> {
        self.no_game("Interface")?;
        let c = self.client.read().unwrap().clone().ok_or("Open League first, then try again.")?;
        c.set_camp_timers(on, || self.no_game("Interface")).await?;
        self.update(|s| s.camp_timers = Some(on));
        Ok(())
    }

    /// Settings only knows left and right. Until you choose, it starts with the key your last games were played on.
    fn learn_flash(&self) {
        let Some(left) = advise::flash_key(&self.history.read().unwrap().1) else { return };
        let new = { let mut s = self.settings.write().unwrap(); if advise::flash_side(&s.flash).is_some() { return; } s.flash = if left { "left" } else { "right" }.into(); s.clone() };
        store().put(SETTINGS, "", &new);
        let _ = self.app.emit("settings", Settings { start_with_windows: startup::on(), ..new });
    }
    /// In the background: the client can take seconds to list your games, and the draft must not wait for that.
    fn learn_about_me(self: &Arc<Self>, c: &Lcu) {
        let (e, c) = (self.clone(), c.clone());
        tauri::async_runtime::spawn(async move {
            if let Some((id, ..)) = signed_in(&c).await {
                // Another account plays in its own way, so nothing of the last one may be left.
                { let mut h = e.history.write().unwrap(); if h.0 != id { *h = (id.clone(), Value::Null); } }
                if let Some(h) = e.my_games(&c, &id, 20).await { *e.history.write().unwrap() = (id, newest(h)); }
            }
            e.learn_flash();
            e.compose().await;
        });
    }

    /// Your own list, for everything that needs it. While older games are missing each question is for all of them, because the first one decides what the others get.
    async fn my_games(&self, c: &Lcu, id: &str, count: usize) -> Option<Value> {
        let whole = self.book.read().unwrap().all.get(id).is_some_and(|m| m.whole);
        c.get_long(&history_of(id, if whole { count } else { mine::ASK })).await
    }
    /// Your games for the start pages: the first time as far back as the client goes, later only what is new.
    fn read_games(self: &Arc<Self>, c: &Lcu) {
        let run = self.read_run.fetch_add(1, SeqCst) + 1;
        let (e, c) = (self.clone(), c.clone());
        tauri::async_runtime::spawn(async move { for again in 0.. {
            let one = e.reading.lock().await;
            let Some((id, name, icon)) = signed_in(&c).await else { return };
            let (rank, points) = (format!("/lol-ranked/v1/ranked-stats/{id}"), "/lol-champion-mastery/v1/local-player/champion-mastery");
            let (rank, points) = tokio::join!(c.get(&rank), c.get(points));
            e.write_book(&id, |m| {
                let old = (m.name.clone(), m.icon, m.rank.clone(), m.points.clone());
                if !name.is_empty() { m.name = name; }
                m.icon = icon.or(m.icon);
                if let Some(r) = &rank { m.rank = lobby::read_rank(r).0; }
                if let Some(Value::Array(p)) = &points { m.points = p.iter().filter_map(|x| Some((x["championId"].as_i64()?, x["championPoints"].as_i64()?))).collect(); }
                old != (m.name.clone(), m.icon, m.rank.clone(), m.points.clone())
            });
            // A draft that started before this was known.
            e.compose().await;
            e.till_quiet().await;
            let known = e.book.read().unwrap().me().is_some_and(|m| m.whole);
            let Some(v) = e.my_games(&c, &id, 20).await else { return };
            // The same twenty again and again: then there are no others.
            let (page, mut done) = (mine::read(&v), false);
            e.write_book(&id, |m| { let look = |m: &mine::Me| (m.games.len(), m.games.first().map(|g| g.id), m.whole); let old = look(m); done = m.take(page, known || again == 3); old != look(m) });
            drop(one);
            e.find_icons(&c).await;
            e.study(&c, &id).await;
            if done { return; }
            // Something else asked League for only twenty, such as your profile there. Until it forgets that, it says nothing else.
            tokio::time::sleep(Duration::from_millis(MEMORY.load(SeqCst))).await;
            if e.read_run.load(SeqCst) != run { return; }
        } });
    }
    /// The pictures of accounts that haven't signed in since Peel keeps them. League tells those too.
    async fn find_icons(&self, c: &Lcu) {
        let bare: Vec<String> = self.book.read().unwrap().all.iter().filter(|(_, m)| m.icon.is_none()).map(|(id, _)| id.clone()).collect();
        for id in bare {
            let Some(icon) = c.get(&format!("/lol-summoner/v2/summoners/puuid/{id}")).await.and_then(|v| v["profileIconId"].as_i64()) else { continue };
            if let Some(m) = self.book.write().unwrap().all.get_mut(&id) { m.icon = Some(icon); }
            store().put_icon(&id, icon);
            let _ = self.app.emit("mine", ());
        }
    }
    /// The client answers for games slowly and one by one. A draft or a loading screen needs it more.
    /// The client already counts most of the loading screen as the game.
    async fn till_quiet(&self) {
        while { let told = self.told.lock().unwrap().clone(); matches!(told.as_str(), "select" | "loading") || told == "game" && self.state.lock().unwrap().game.is_none() } { tokio::time::sleep(Duration::from_secs(5)).await; }
    }
    /// Read your games in full, each only once, so that you can open them without League, and for how you play. Each is kept at once,
    /// but the page hears of them in one go, so that its numbers don't keep moving.
    async fn study(self: &Arc<Self>, c: &Lcu, id: &str) {
        let _one = self.studying.lock().await;
        let ids = store().unread(id, mine::ASK);
        if ids.is_empty() { return; }
        // Taken now, as another account may be signed in before the last game is read.
        let mut past = self.usual(c, id).await;
        // Who your lane opponent was can only be told with the tier list, and on the very first start that is still on its way.
        self.want(vec![Want::Tiers]);
        for _ in 0..20 { if !self.stats.waiting(&Want::Tiers) { break; } tokio::time::sleep(Duration::from_millis(500)).await; }
        let tiers = self.stats.tiers();
        let (mut seen, mut missed) = (HashMap::new(), 0);
        for g in ids {
            self.till_quiet().await;
            if past.is_null() { past = self.usual(c, id).await; }
            let r = self.whole(c, g).await.filter(|(game, line)| settled(game, line)).and_then(|(game, line)| self.keep(id, g, &game, &line, &past, &tiers));
            // A few that League has lost must not stop the rest, but when nothing comes any more it isn't answering.
            if let Some(r) = r { seen.insert(g, r.seen); missed = 0; } else { missed += 1; }
            if missed == 10 { break; }
            tokio::time::sleep(Duration::from_millis(150)).await;
        }
        // It is saved already. This can take minutes, so another account may be signed in by now, and that one stays `last`.
        if seen.is_empty() { return; }
        if let Some(m) = self.book.write().unwrap().all.get_mut(id) { for g in &mut m.games { if let Some(s) = seen.remove(&g.id) { g.seen = Some(s); } } }
        let _ = self.app.emit("mine", ());
    }
    /// Reads one of your games, and saves it once League has everything about it. `past` is what `usual` gave. Without it nothing can be said
    /// about your usual damage, so the game is read again later, and one that is saved with it stays.
    fn keep(&self, me: &str, id: i64, game: &Value, line: &Value, past: &Value, tiers: &opgg::Tiers) -> Option<Report> {
        let r = report::read(game, line, past, me, tiers)?;
        if settled(game, line) && (!past.is_null() || store().report(me, id).is_none_or(|r| r.0["form"].is_null())) {
            let whole = !past.is_null() && (!tiers.is_empty() || report::aram(game));
            let new = store().made(me, id) < damage::SINCE;
            store().put_report(me, id, &r, whole);
            if whole && new { self.learn(std::slice::from_ref(game)); }
        }
        Some(r)
    }
    /// What each champion's damage is made of. The games are read for something else anyway, and only sums per champion are kept.
    fn learn(&self, games: &[Value]) {
        let rows: Vec<(String, String)> = { let mut h = self.hits.write().unwrap(); damage::learn(&mut h, games); h.iter().filter_map(|(mode, of)| Some((mode.clone(), serde_json::to_string(of).ok()?))).collect() };
        store().put_all(damage::KIND, &rows, false);
    }
    /// A game with everyone in it, and its timeline or null.
    async fn whole(&self, c: &Lcu, id: i64) -> Option<(Value, Value)> {
        let (game, line) = (format!("/lol-match-history/v1/games/{id}"), format!("/lol-match-history/v1/game-timelines/{id}"));
        let (game, line) = tokio::join!(c.get_slow(&game), c.get(&line));
        Some((game?, line.unwrap_or(Value::Null)))
    }
    /// Only for the account that is signed in now. `f` says whether it changed anything. Saved after the lock for writing is gone, so nobody waits for the database.
    fn write_book(&self, id: &str, f: impl FnOnce(&mut mine::Me) -> bool) {
        {
            let mut b = self.book.write().unwrap();
            let other = std::mem::replace(&mut b.last, id.into()) != id;
            if !f(b.all.entry(id.into()).or_default()) && !other { return; }
        }
        if let Some(m) = self.book.read().unwrap().all.get(id) { store().put_me(id, m); }
        let _ = self.app.emit("mine", ());
    }
    /// Your last games, but only when they are this account's.
    fn games_of(&self, id: &str) -> Value { let h = self.history.read().unwrap(); if h.0 == id { h.1.clone() } else { Value::Null } }
    /// The last games of any account, for what is usual there. League also knows those of accounts that aren't signed in. Null when it doesn't answer.
    async fn usual(&self, c: &Lcu, id: &str) -> Value { let h = self.games_of(id); if h.is_null() { self.my_games(c, id, 20).await.map(newest).unwrap_or_default() } else { h } }
    /// One of an account's games in full, as after a game. Mostly from the database, and only otherwise from League, which also knows the games of accounts that aren't signed in.
    pub async fn game(&self, me: &str, id: i64) -> Result<Value, String> {
        let kept = store().report(me, id);
        if let Some((r, true)) = kept { return Ok(r); }
        let c = self.client.read().unwrap().clone();
        let Some(c) = c else {
            let how = if self.book.read().unwrap().last == me { "Open League once and Peel will keep it." } else { "Sign in to this account in League to keep it." };
            return kept.map(|k| k.0).ok_or(format!("This game isn’t saved yet. {how}"));
        };
        let (new, past) = tokio::join!(self.whole(&c, id), self.usual(&c, me));
        let new = new.and_then(|(g, line)| serde_json::to_value(self.keep(me, id, &g, &line, &past, &self.stats.tiers())?).ok());
        new.or(kept.map(|k| k.0)).ok_or("League couldn’t find that game. Try again in a moment.".into())
    }
    /// The champion tier list. Asking also fetches it again when it is half a day old.
    pub fn tiers(self: &Arc<Self>, mode: &str) -> Board {
        if mode != "solo" { return advise::copied(mode, &self.s().champs); }
        self.want(vec![Want::Tiers]);
        Board { champs: advise::placed(&self.stats.tiers()), ..Default::default() }
    }

    /// Everything about one champion, for its page. Outside a draft only this and `matchup` ask for statistics about champions:
    /// about this one, and only because someone opened it (rule 9). `spot` is a lane, "aram" or "mayhem". One it isn't played in means its usual one.
    pub fn sheet(self: &Arc<Self>, champ: i64, spot: &str) -> Option<Sheet> {
        let (s, tiers) = (self.s(), self.stats.tiers());
        let c = s.champs.get(&champ)?;
        let spots = sheet::spots(champ, &tiers, &s.champs);
        // Until the lanes are known, as after a new patch, it stays on the lane that was asked for. ARAM would show for a moment otherwise.
        let early = self.stats.waiting(&Want::Tiers) && !matches!(spot, "aram" | "mayhem");
        let at = if early { spot.to_string() } else { spots.iter().find(|x| x.id == spot).or(spots.first()).map(|x| x.id.clone()).unwrap_or_default() };
        let (aram, foe) = (matches!(at.as_str(), "aram" | "mayhem"), self.any_foe(&tiers, &at, champ));
        let (build, lane) = (Want::build(aram, &at, champ), Want::lane(if aram { "" } else { &at }, champ, foe));
        self.want(if early { vec![Want::Tiers] } else { [Want::Tiers, build.clone(), lane.clone()].into_iter().chain((at == "mayhem").then_some(Want::Cards(champ))).collect() });
        let cards = if at == "mayhem" { advise::tier_list(c, &self.cards(champ)) } else { vec![] };
        let waiting = early || !at.is_empty() && (self.stats.waiting(&build) || !aram && self.stats.waiting(&lane));
        let known = self.stats.lane(&lane);
        Some(Sheet { waiting, failed: !aram && !waiting && known.is_none(), ..sheet::put(&s, c, spots, &at, self.stats.build(&build), known.map(|l| (foe, l)), cards) })
    }
    /// One opponent on that page, once you click it.
    pub fn matchup(self: &Arc<Self>, champ: i64, role: &str, foe: i64) -> Option<Matchup> {
        let s = self.s();
        if !s.champs.contains_key(&champ) || !s.champs.contains_key(&foe) || champ == foe || !LANES.iter().any(|l| l.0 == role) { return None; }
        let w = Want::lane(role, champ, foe);
        self.want(vec![w.clone()]);
        Some(Matchup { waiting: self.stats.waiting(&w), ..self.stats.lane(&w).map(|l| sheet::matchup(&l)).unwrap_or_default() })
    }

    /// Live events over the client's websocket. If that fails, ask once a second instead.
    async fn follow(self: &Arc<Self>, c: &Lcu) {
        let mut phase = String::new();
        if let Some(mut ws) = connect(c).await {
            for ev in ["OnJsonApiEvent_lol-gameflow_v1_gameflow-phase", "OnJsonApiEvent_lol-champ-select_v1_session", "OnJsonApiEvent_lol-perks_v1_currentpage"] {
                let _ = ws.send(Message::text(json!([5, ev]).to_string())).await;
            }
            // Asked after subscribing, so no change can fall in between.
            self.on_phase(c, &mut phase, c.get("/lol-gameflow/v1/gameflow-phase").await).await;
            loop {
                match tokio::time::timeout(Duration::from_secs(20), ws.next()).await {
                    Ok(Some(Ok(Message::Text(t)))) => {
                        let Ok(v) = serde_json::from_str::<Value>(&t) else { continue };
                        let (uri, data) = (v[2]["uri"].as_str().unwrap_or(""), v[2]["data"].clone());
                        if uri == "/lol-gameflow/v1/gameflow-phase" { self.on_phase(c, &mut phase, Some(data)).await; }
                        // One can still arrive just before or after champion select, and would bring back the old draft.
                        else if uri == lcu::SESSION && v[2]["eventType"] != "Delete" && phase == "ChampSelect" { self.on_draft(c, &data).await; }
                        else if uri == lcu::PAGE_IN_USE && phase == "ChampSelect" {
                            self.early_runes(&data);
                            let e = self.clone();
                            // You may have picked a page in League itself. When Peel is still writing, that counts as the last change.
                            tauri::async_runtime::spawn(async move {
                                drop(e.saving.lock().await);
                                let wait = e.put.lock().unwrap().as_ref().map_or(Duration::ZERO, |l| SETTLE.saturating_sub(l.when.elapsed()));
                                tokio::time::sleep(wait).await;
                                e.save_runes(false).await;
                            });
                        }
                    }
                    Ok(Some(Ok(_))) => {}
                    Ok(_) => return,
                    // Quiet for a while. Asking again also catches up when the very first question went unanswered.
                    Err(_) => match c.get("/lol-gameflow/v1/gameflow-phase").await { None => if !c.alive().await { return }, p => self.on_phase(c, &mut phase, p).await },
                }
            }
        }
        while c.alive().await {
            let p = c.get("/lol-gameflow/v1/gameflow-phase").await;
            self.on_phase(c, &mut phase, p).await;
            if phase == "ChampSelect" { if let Some(d) = c.get(lcu::SESSION).await { self.on_draft(c, &d).await; } }
            tokio::time::sleep(Duration::from_millis(700)).await;
        }
    }

    async fn on_phase(self: &Arc<Self>, c: &Lcu, last: &mut String, v: Option<Value>) {
        let Some(p) = v.as_ref().and_then(Value::as_str) else { return };
        if p == last { return; }
        // Nothing was heard before, so whatever is going on now started without Peel.
        let late = last.is_empty();
        *last = p.to_string();
        let phase = match p { "Matchmaking" => "queue", "ReadyCheck" => "found", "ChampSelect" => "select", "GameStart" => "loading",
            "InProgress" | "Reconnect" => "game", "WaitingForStats" | "PreEndOfGame" | "EndOfGame" => "after", _ => "idle" };
        // First of all, because everything that runs in the background goes by it.
        *self.told.lock().unwrap() = phase.into();
        // The spells you start with. Everything below takes time, and what you change meanwhile is your choice already.
        let mut first = if phase == "select" { c.get(lcu::SESSION).await.unwrap_or_default() } else { Value::Null };
        // League may not answer, and the last game's mode says nothing about this one.
        *self.kind.lock().unwrap() = None;
        if let Some(g) = self.learn_mode(c).await {
            // In champion select the client still names the previous game.
            if matches!(phase, "loading" | "game" | "after") { if let Some(id) = g["gameData"]["gameId"].as_i64().filter(|i| *i > 0) { *self.game_id.lock().unwrap() = id; } }
        }
        // Once: the end of a game comes in several steps, and a result you closed must stay closed.
        if phase == "after" && self.state.lock().unwrap().phase != "after" { self.look_back(c); }
        if phase == "select" {
            // Only a game seen being played counts. The number the client gives now may already be the next one.
            self.last_game.store(*self.game_id.lock().unwrap(), SeqCst);
            // After a lost connection it can still be the same champion select, and then what you chose yourself still stands.
            let number = |d: &Value| d["gameId"].as_i64().unwrap_or(0);
            let mut id = number(&first);
            // League can be late with the whole answer or only with the number.
            if id == 0 && let Some(d) = c.get(lcu::SESSION).await { id = number(&d); if first.is_null() { first = d; } }
            if self.drafting.swap(id, SeqCst) != id || id == 0 {
                *self.put.lock().unwrap() = None;
                *self.start.lock().unwrap() = c.get(lcu::PAGE_IN_USE).await.unwrap_or_default();
                // Also what was left behind when Peel closed in the middle of a game, as Arena and League Classic get no pages that would take its place.
                self.clear_shop(c).await;
                // Peel may have been restarted in the middle of it, and League too. Then it says something else first, but what was kept still counts.
                let own = store().get::<Value>(DRAFT, "").filter(|d| id != 0 && d["id"] == id).unwrap_or_default();
                let mut hand = if late || !own.is_null() { SpellHand::join(own["spells"] == true, serde_json::from_value(own["set"].clone()).ok()) } else { Default::default() };
                hand.look(lcu::parse_draft(&first).my_spells);
                *self.spells.lock().await = hand;
                *self.yours.lock().unwrap() = own["runes"] == true;
                self.chosen.lock().unwrap().clear();
                self.built.lock().unwrap().clear();
            }
            self.want(vec![Want::Tiers]);
            self.guard_shop(c);
            if let Some(ids) = c.pickable().await { *self.pickable.write().unwrap() = ids; }
            self.cards.write().unwrap().clear();
            *self.pause.lock().unwrap() = Default::default();
            if self.stats_mode().1 { self.watch_cards(c); }
            self.learn_about_me(c);
        }
        // In case the list was not up to date yet right after the last game.
        if phase == "queue" { self.read_games(c); }
        if !matches!(phase, "loading" | "game") { self.lobby_run.fetch_add(1, SeqCst); }
        else { self.meet(c); }
        if !matches!(phase, "select" | "loading") { *self.draft.lock().unwrap() = None; }
        self.update(|s| {
            s.no_stats = false;
            // Hidden in champion select says nothing about the game after it.
            if s.phase == "select" { s.show_all(); }
            s.phase = phase.into();
            if let Some(x) = &mut s.select { x.spell_note = None; }
            // The result stays until the next match is found, so there is time to read it.
            if matches!(phase, "found" | "select" | "loading") { s.after = None; }
            if !matches!(phase, "select" | "loading" | "game") { s.select = None; }
            if !matches!(phase, "loading" | "game") { s.game = None; s.lobby = None; s.show_all(); }
        });
        // With the game still open, only League's client has started again. And its first word after a crash is "None", though you may get back into that game.
        if !matches!(phase, "select" | "loading" | "game") && (phase != "idle" || !(late && p == "None") && !vision::game_open()) { self.clear_shop(c).await; }
        if phase == "select" {
            if let Some(w) = self.app.get_webview_window("main") {
                let (pop, second) = { let s = self.settings.read().unwrap(); (s.pop_up, s.second_screen) };
                if pop { let _ = w.unminimize(); }
                // Without the pop-up it still moves, but stays hidden, minimised or behind other windows if it was.
                if second && (pop || !w.is_minimized().unwrap_or(false)) { to_second_screen(&w); }
                if pop { let _ = w.show(); let _ = w.set_focus(); }
            }
            if let Some(d) = c.get(lcu::SESSION).await { self.on_draft(c, &d).await; }
        }
    }

    /// ARAM starts with a choice between a few champion cards. They are not part of the draft, so ask for them until you have picked one.
    fn watch_cards(self: &Arc<Self>, c: &Lcu) {
        let (e, c) = (self.clone(), c.clone());
        tauri::async_runtime::spawn(async move {
            loop {
                tokio::time::sleep(Duration::from_millis(500)).await;
                let picked = e.draft.lock().unwrap().as_ref().is_some_and(|d| d.picked);
                if *e.told.lock().unwrap() != "select" || picked && !e.cards.read().unwrap().is_empty() { break; }
                // No answer says nothing about the cards, so the ones on screen stay.
                if let Some(now) = c.get("/lol-lobby-team-builder/champ-select/v1/subset-champion-list").await.and_then(|v| serde_json::from_value::<Vec<i64>>(v).ok()) {
                    let changed = *e.cards.read().unwrap() != now;
                    if changed { *e.cards.write().unwrap() = now; e.compose().await; }
                }
                // Asked once also when Peel came in after your pick, as you can still go back to your other cards.
                if picked { break; }
            }
        });
    }

    /// Asks which mode this is, and in champion select also which spells it has.
    async fn learn_mode(&self, c: &Lcu) -> Option<Value> {
        let g = c.get("/lol-gameflow/v1/session").await?;
        let now = lobby::Now::of(&g);
        // The spells are a file on this computer, so a client that is slow with it isn't waited for.
        let may = if *self.told.lock().unwrap() != "select" { None } else { tokio::time::timeout(Duration::from_secs(1), c.spells_in(&now.kind)).await.ok().flatten() };
        *self.offered.lock().unwrap() = may;
        *self.queue.lock().unwrap() = now.queue;
        self.update(|s| s.mode = now.mode);
        *self.kind.lock().unwrap() = Some(now.kind);
        Some(g)
    }

    async fn on_draft(self: &Arc<Self>, c: &Lcu, v: &Value) {
        let mut d = lcu::parse_draft(v);
        // League didn't answer when champion select started, or was slow with its spells. A mode like URF gets none without those.
        if self.kind.lock().unwrap().is_none() || self.offered.lock().unwrap().is_none() && self.stats_mode().0 == "other" { self.learn_mode(c).await; }
        // It can come later than champion select itself.
        if let Some(id) = v["gameId"].as_i64() { self.drafting.store(id, SeqCst); }
        let (mode, aram, map) = self.stats_mode();
        if mode == "rift" {
            // Both teams read top to support, so the two lane opponents sit in the same place.
            let guess = opgg::lanes(&d.enemies.iter().map(|s| s.champ).filter(|c| *c > 0).collect::<Vec<_>>(), &self.stats.tiers());
            let mut g = guess.into_iter();
            for s in &mut d.enemies { if s.champ > 0 { s.role = g.next().unwrap_or("").into(); } }
            d.allies.sort_by_key(|s| place(&s.role));
        }
        // Riot's suggestions fill up the rune choices. They come from this computer, so this takes a moment only.
        let champ = d.mind();
        let key = (champ, if aram { String::new() } else { d.my_role.clone() }, map);
        if champ > 0 && !silent(&mode) && mode != "mayhem" && !self.suggested.lock().unwrap().contains_key(&key) {
            if let Some(pages) = c.riot_runes(champ, &key.1, map).await { self.suggested.lock().unwrap().insert(key, pages); }
        }
        d.ms_left += now_ms();
        *self.draft.lock().unwrap() = Some(d);
        self.compose().await;
    }

    /// Someone strong to compare with, when the real opponent is not known. Only used for data that does not depend on the opponent.
    fn any_foe(&self, tiers: &opgg::Tiers, role: &str, champ: i64) -> i64 {
        tiers.get(role).and_then(|r| r.iter().filter(|r| r.champ != champ).max_by_key(|r| r.games)).map(|r| r.champ).unwrap_or(if champ == 103 { 99 } else { 103 })
    }

    /// Draws the draft again when League's pause is over. A function of its own, as `compose` can't start itself in the background.
    fn compose_in(self: &Arc<Self>, t: Duration) {
        let (e, run) = (self.clone(), self.pause_run.fetch_add(1, SeqCst) + 1);
        tauri::async_runtime::spawn(async move { tokio::time::sleep(t).await; if e.pause_run.load(SeqCst) == run { e.compose().await; } });
    }
    /// You clicked a champion in Peel. Only ever called for a click, and only for one that is on screen and free.
    pub async fn take(self: &Arc<Self>, champ: i64) -> Result<(), String> {
        let card = { let s = self.state.lock().unwrap(); s.select.as_ref().filter(|x| s.phase == "select" && x.free.contains(&champ)).map(|x| x.offered) }.ok_or("You can’t take that champion right now.")?;
        let c = self.client.read().unwrap().clone().ok_or("Open League first, then try again.")?;
        // A teammate can leave one that you don't have. League's own window doesn't take a click on it either.
        if !card && c.pickable().await.is_some_and(|p| !p.is_empty() && !p.contains(&champ)) { return Err("League doesn’t let you play that champion. You may not own it.".into()); }
        let done = c.take(champ, card).await;
        // League shuts the bench after every swap, also after one that didn't work. Drawn before you can click again, as League's own event can still be on its way.
        if !card || done.is_ok() { *self.pause.lock().unwrap() = Default::default(); }
        self.compose().await;
        done.map_err(|e| e + ".")
    }

    /// Turn the draft and everything known so far into what the window shows.
    async fn compose(self: &Arc<Self>) {
        let _one = self.composing.lock().await;
        let Some(d) = self.draft.lock().unwrap().clone() else { return };
        let (mode, aram, map) = self.stats_mode();
        let quiet = silent(&mode);
        let ends = self.state.lock().unwrap().select.as_ref().map_or(0, |s| s.ends_at);
        let (st, tiers, s) = (&self.stats, self.stats.tiers(), self.s());
        let name = |c: i64| s.champs.get(&c).map(|c| c.name.as_str()).unwrap_or("");
        let (champ, mind) = (d.my_champ.max(0), d.mind());
        let role = if aram || quiet { String::new() } else if !d.my_role.is_empty() { d.my_role.clone() } else { opgg::main_lane(mind, &tiers).into() };
        let foe = d.enemies.iter().find(|s| !role.is_empty() && s.champ > 0 && s.role == role).map(|s| s.champ).unwrap_or(0);
        let taken: HashSet<i64> = d.allies.iter().chain(&d.enemies).filter(|s| !s.me).map(|s| s.champ).chain(d.banned.iter().copied()).filter(|c| *c > 0).collect();
        let mut sel = Select { banned: d.banned.clone(), has_bench: d.has_bench, step: d.step.clone(), role: role.clone(), champ, foe, ends_at: d.ms_left, allies: d.allies.clone(), enemies: d.enemies.clone(), ..Default::default() };
        if (sel.ends_at - ends).abs() < 1500 { sel.ends_at = ends; }
        // `need` must arrive before the screen is complete. `soon` is fetched early so the next step opens instantly.
        let (mut need, mut soon) = (vec![], vec![]);
        // What you are good at: enough mastery to know the champion, and your own games on it.
        let own = |c: i64| self.book.read().unwrap().me().and_then(|m| m.record(c, aram));

        // League can go on listing the cards after you have picked one of them.
        let cards = if aram && !d.picked { self.cards.read().unwrap().clone() } else { vec![] };
        // Other modes can have a bench too, but ARAM's numbers say nothing about them.
        if aram && (d.has_bench || !cards.is_empty()) {
            sel.offered = !cards.is_empty();
            sel.shown = if sel.offered { cards.clone() } else { d.bench.clone() };
            // League puts a card for a random champion last.
            sel.shown.sort_by_key(|c| *c <= 0);
            let ids: HashSet<i64> = if sel.offered { cards.into_iter().filter(|c| *c > 0).collect() } else { d.bench.iter().copied().chain([champ]).filter(|c| *c > 0).collect() };
            // The Mayhem list is in the app, so nothing has to arrive first. The builds are fetched for after a swap.
            for &c in &ids { if mode == "mayhem" { &mut soon } else { &mut need }.push(Want::build(true, "", c)); }
            let coming = need.iter().any(|w| st.waiting(w));
            let why = |styles: &[opgg::Style], c: i64| advise::aram_why(styles, own(c));
            sel.bench = if mode == "mayhem" { advise::mayhem_picks(&ids, &advise::copied("mayhem", &s.champs).champs, |c| why(&[], c)) }
                else { advise::aram_picks(&ids, |c| { let b = st.build(&Want::build(true, "", c))?; Some((b.rate, b.games, why(&b.styles, c))) }, coming, &advise::copied("aram", &s.champs).champs, |c| why(&[], c)) };
            if !coming { sel.best = advise::best(&sel.bench, champ, sel.offered, name); }
            // Until everyone has picked, League only lets you swap to one of your own other cards.
            let dealt = self.cards.read().unwrap().clone();
            let can: Vec<i64> = sel.shown.iter().copied().filter(|c| *c > 0 && if sel.offered { d.pick.is_some() } else { d.picked && (d.open || dealt.contains(c)) }).collect();
            // League's own cards can only be clicked once they have turned over, which takes longer with three.
            let wait = if !sel.offered { 3.0 } else if sel.shown.len() == 3 { 4.1 } else { 3.2 };
            let (free, left) = self.pause.lock().unwrap().over(if d.picked { champ } else { 0 }, &can, wait, now_ms() as f64 / 1000.0);
            sel.free = free;
            // A little later, as the clock leaves out parts of a millisecond.
            if let Some(t) = left { self.compose_in(Duration::from_secs_f64(t + 0.02)); }
        } else if champ == 0 && !quiet && !d.has_bench {
            need.push(Want::Tiers);
            // Without a lane there is no telling what is good for you. Your champion or your role settles it.
            let base = tiers.get(&role).cloned().unwrap_or_default();
            // The opponent's own record against everyone, turned around.
            let mut against = vec![];
            if foe > 0 {
                let w = Want::lane(&role, foe, self.any_foe(&tiers, &role, foe));
                if let Some(l) = st.lane(&w) { against = l.counters.into_iter().map(|r| opgg::Rate { wins: r.games - r.wins, ..r }).collect(); }
                need.push(w);
            }
            let can = self.pickable.read().unwrap().clone();
            let short = advise::short_of(&d.allies.iter().filter(|x| !x.me).map(|x| (s.champs.get(&x.champ), x.role.as_str())).collect::<Vec<_>>());
            sel.picks = advise::picks(&base, (foe > 0).then(|| (name(foe), against.as_slice())), |c| !taken.contains(&c) && (can.is_empty() || can.contains(&c)),
                |c| short.filter(|x| s.champs.get(&c).is_some_and(|c| advise::magical(c) == x.0)).map(|x| (x.1, if x.0 { "magic" } else { "physical" })), 3);
            if d.pick.is_some() { sel.free = sel.picks.iter().map(|p| p.champ).collect(); }
            if !need.iter().any(|w| st.waiting(w)) { sel.best = sel.picks.first().map(|p| advise::Best { champ: p.champ, ..Default::default() }); }
            if d.step != "pick" {
                let mut mine = vec![];
                if d.hover > 0 && !role.is_empty() {
                    let w = Want::lane(&role, d.hover, self.any_foe(&tiers, &role, d.hover));
                    if let Some(l) = st.lane(&w) { mine = l.counters; }
                    need.push(w);
                }
                [sel.bans, sel.team_bans] = advise::bans(&tiers, &role, (!mine.is_empty()).then(|| (name(d.hover), mine.as_slice())), |c| !taken.contains(&c) && c != d.hover, 3);
            }
            if d.hover > 0 { soon.push(Want::build(aram, &role, d.hover)); if foe > 0 { soon.push(Want::lane(&role, d.hover, foe)); } }
        }

        if champ > 0 && !quiet && !aram && role.is_empty() { need.push(Want::Tiers); }
        else if champ > 0 && !quiet {
            let (wb, wl) = (Want::build(aram, &role, champ), Want::lane(&role, champ, foe));
            let b = st.build(&wb);
            need.push(wb.clone());
            let lane = if foe > 0 { need.push(wl.clone()); st.lane(&wl) } else { None };
            if let Some(b) = &b {
                let shop = self.settings.read().unwrap().item_sets;
                sel.ways = advise::ways(&s, &self.builds(&wb, champ), map);
                let enemies: Vec<&Champ> = d.enemies.iter().filter_map(|x| s.champs.get(&x.champ)).collect();
                (sel.way, sel.way_why) = advise::best_way(&s, &sel.ways, &b.used, lane.as_ref().zip(s.champs.get(&foe)), &enemies, d.enemies.len());
                // Until the numbers about a new opponent are in, what was first stays first, or the shop would be turned over twice.
                if foe > 0 && st.waiting(&wl) && let Some(o) = &self.state.lock().unwrap().select && o.champ == champ
                    && let Some(at) = o.ways.get(o.way).and_then(|o| sel.ways.iter().position(|w| w.name == o.name)) { (sel.way, sel.way_why) = (at, o.way_why.clone()); }
                // Without pages in the shop there is nothing to choose.
                if !shop && !sel.ways.is_empty() { sel.ways = vec![sel.ways.swap_remove(sel.way)]; sel.way = 0; }
                if let Some(mine) = self.built.lock().unwrap().get(&champ).filter(|_| shop) { sel.keep_way(mine.clone()); }
            }

            sel.tip = lane.as_ref().map(|l| l.tip.clone()).unwrap_or_default();
            // Hold the rune page back until the statistics are in, so it is not set twice.
            if mode != "mayhem" && (b.is_some() || !st.waiting(&wb)) {
                sel.runes = advise::runes(b.as_ref().and_then(|b| b.runes.as_ref()), lane.as_ref().map(|l| l.runes.as_slice()).unwrap_or(&[]), 3).into_iter()
                    .map(|(r, l)| RuneChoice { rate: r.wins as f64 / r.games.max(1) as f64, page: r.page, games: r.games, source: if l { "lane" } else { "usual" } }).collect();
                for page in self.suggested.lock().unwrap().get(&(champ, if aram { String::new() } else { d.my_role.clone() }, map)).into_iter().flatten() {
                    if sel.runes.len() < 3 && !sel.runes.iter().any(|r| r.page.perks[0] == page.perks[0]) { sel.runes.push(RuneChoice { page: page.clone(), games: 0, rate: 0.0, source: "riot" }); }
                }
            }
            if let Some(mine) = self.chosen.lock().unwrap().get(&champ).filter(|_| mode != "mayhem") { sel.keep(mine.clone()); }
            sel.rune_state = if sel.runes.is_empty() { "nothing".into() } else if *self.yours.lock().unwrap() { "yours".into() } else if self.settings.read().unwrap().auto_runes && !d.skipped { "saving".into() } else { "off".into() };
            sel.rune_on = sel.rune_state == "saving";
        }
        if let (Some(b), Some(c)) = (st.build(&Want::build(aram, &role, mind)).filter(|_| !quiet), s.champs.get(&mind)) {
            sel.combos = advise::combos(&b.combos);
            sel.skills = advise::skill_plan(mind, &b.skills);
            let team: Vec<&Champ> = d.allies.iter().filter(|x| !x.me && x.champ > 0).filter_map(|x| s.champs.get(&x.champ)).collect();
            // Asked for again if it failed before, or the numbers of your lane would stay away.
            if !aram { soon.push(Want::Tiers); }
            let x = sheet::standing(mind, if mode == "mayhem" { &mode } else { &role }, &b, &tiers, &s.champs);
            sel.about = Some(About { champ: mind, grade: x.grade, rate: x.rate, games: x.games, rank: x.place as i64, of: x.of, styles: b.styles, mine: own(mind), points: self.book.read().unwrap().me().and_then(|m| m.points.get(&mind).copied()).unwrap_or(0), fit: advise::team_fit(c, &team, mode == "rift") });
        }
        if mode == "mayhem" { if let Some(c) = s.champs.get(&champ) { need.push(Want::Cards(champ)); sel.augments = advise::tier_list(c, &self.cards(champ)); } }
        sel.waiting = need.iter().any(|w| st.waiting(w));
        if champ > 0 && self.settings.read().unwrap().item_sets && !quiet { soon.extend(self.other_builds(&Want::build(aram, &role, champ), champ)); }
        need.extend(soon);
        self.want(need);
        sel.spells = d.my_spells;
        // Also with the setting off or when they are yours, as a click puts them in anyway.
        let two = if quiet { None } else { self.usual_spells(&d, &mode, aram, &role) };
        sel.best_spells = two.filter(|_| champ > 0 && (aram || !role.is_empty()) && advise::changeable(d.my_spells)).map(|t| self.on_my_keys(t, d.my_spells));
        // Saved in the meantime? Then keep that, not what was known when this started.
        self.update(|s| if s.phase == "select" || s.phase == "loading" {
            if let Some(o) = &s.select {
                (sel.spell_state, sel.spell_note) = (o.spell_state.clone(), o.spell_note.clone());
                // That was about the two from before.
                if sel.spell_state == "set" && sel.best_spells != o.best_spells { sel.spell_state.clear(); }
                if o.champ == champ { sel.shop = o.shop.clone(); if sel.page().is_some() && sel.page() == o.page() && sel.rune_state != "yours" { (sel.rune_state, sel.rune_on) = (o.rune_state.clone(), o.rune_on); } }
            }
            s.select = Some(sel)
        });
        if !quiet && *self.told.lock().unwrap() == "select" {
            match two.filter(|_| self.settings.read().unwrap().spells) {
                Some(two) => self.save_spells(two, false).await,
                // Turned off, or nothing to set yet: only remember whether you change them, so that your choice is left alone later.
                None => {
                    let mut hand = self.spells.lock().await;
                    // Those of this moment, as League may have shown others since this started.
                    let now = self.draft.lock().unwrap().as_ref().map(|d| d.my_spells);
                    if let Some(now) = now { hand.watch(now); let said = (hand.yours && !hand.late).then(|| "yours".into()); self.say_spells(&mut hand, now, said); }
                }
            }
        }
        if champ > 0 && self.settings.read().unwrap().item_sets && !quiet {
            let e = self.clone();
            let w = Want::build(aram, &role, champ);
            tauri::async_runtime::spawn(async move { e.save_shop(champ, w, map).await });
        }
        // Not waited for: League can take its time, and the draft goes on.
        if champ > 0 { let e = self.clone(); tauri::async_runtime::spawn(async move { e.save_runes(false).await }); }
    }

    /// Keeps whether you changed your runes or spells yourself in this champion select, and which spells Peel `set`, so that a restart of Peel doesn't undo your choice.
    fn own(&self, what: &str, now: impl Into<Value>) {
        let (id, now) = (self.drafting.load(SeqCst), now.into());
        let mut d = store().get::<Value>(DRAFT, "").filter(|d| d["id"] == id).unwrap_or(json!({ "id": id }));
        if id == 0 || d[what] == now || d[what].is_null() && now == false { return; }
        d[what] = now;
        store().put(DRAFT, "", &d);
    }
    /// The spells to set now. Your lane decides at first, for Smite in the jungle, and your champion can change it once it is locked in.
    /// Without a lane your champion decides alone: by the lane it is played in most, or by its ARAM games.
    fn usual_spells(&self, d: &lcu::Draft, mode: &str, aram: bool, role: &str) -> Option<[i64; 2]> {
        let (champ, given) = (d.my_champ.max(0), !d.my_role.is_empty());
        // Until League says which mode this is, the last game's could still be there. And in Swiftplay you chose them before the queue.
        if self.kind.lock().unwrap().is_none() || d.skipped || !given && champ == 0 { return None; }
        // Nothing is known about a mode like URF, so there only what League offers.
        let may = self.offered.lock().unwrap().clone();
        if mode == "other" && may.is_none() { return None; }
        // No lane and not in the tier list either, as for a brand new champion: you keep what you have, with Flash on its key.
        if !aram && role.is_empty() { return (!self.stats.waiting(&Want::Tiers)).then_some(d.my_spells); }
        let w = Want::build(aram, role, champ);
        // Without an answer yet, wait for it instead of setting two different pairs.
        if champ > 0 && self.stats.waiting(&w) { return None; }
        // The numbers for Mayhem are those of ARAM, so they are only safe to use when League says what Mayhem has.
        let usual = if mode == "mayhem" && may.is_none() { vec![] } else { self.stats.build(&w).map(|b| b.spells).unwrap_or_default() };
        // Nobody goes jungle in URF just because their champion usually does.
        advise::spells(aram, if given || mode == "rift" { role } else { "" }, &usual, may.as_ref())
    }
    fn on_my_keys(&self, two: [i64; 2], now: [i64; 2]) -> [i64; 2] { advise::on_keys(two, now, advise::flash_key(&self.history.read().unwrap().1), advise::flash_side(&self.settings.read().unwrap().flash)) }
    /// `asked` when you clicked them in the app. Then they replace whatever you have, and from there on Peel looks after them as if it had set them itself.
    async fn save_spells(self: &Arc<Self>, two: [i64; 2], asked: bool) {
        let mut hand = self.spells.lock().await;
        let Some(mut now) = self.draft.lock().unwrap().as_ref().map(|d| d.my_spells) else { return };
        let Some(c) = self.client.read().unwrap().clone() else { return };
        let at = || now_ms() as f64 / 1000.0;
        // What League last told can be older than your last click, so it is asked again right before writing. Without an answer nothing is written, unless you asked for it.
        let write = hand.clone().step(now, self.on_my_keys(two, now), at()).is_some();
        if write { hand.look(now); }
        if write || asked { match c.get(lcu::SESSION).await { Some(v) => now = lcu::parse_draft(&v).my_spells, None if !asked => return, None => {} } }
        // Both settings are read now, as you can change them at any moment.
        if asked { hand.ask(now); self.own("spells", false); } else if !self.settings.read().unwrap().spells { return; }
        let want = self.on_my_keys(two, now);
        let todo = hand.step(now, want, at());
        let said = match (todo, hand.yours) {
            (_, true) => if hand.late { "joined" } else { "yours" }.into(),
            (None, _) => if now == want { if asked { self.own("set", json!(now)); } "set".into() } else { return },
            (Some(two), _) => match c.put_spells(two).await { Ok(()) => { hand.took(at()); self.own("set", json!(two)); "set".into() } Err(e) => { hand.refuse(); e } },
        };
        self.say_spells(&mut hand, now, Some(said));
    }
    /// Shows whose spells these are, and the note about a switch. You hear of it once League shows them itself, and no longer when you have changed them since.
    fn say_spells(self: &Arc<Self>, hand: &mut SpellHand, now: [i64; 2], said: Option<String>) {
        if hand.yours && !hand.late { self.own("spells", true); }
        let note = hand.landed(now).map(|old| SpellNote { spells: now, moved: old == [now[1], now[0]] });
        let new = note.is_some();
        self.update(|s| if let Some(x) = &mut s.select { if let Some(t) = said { x.spell_state = t; } if new || hand.yours { x.spell_note = note; } });
        if new {
            let (e, run) = (self.clone(), self.note_run.fetch_add(1, SeqCst) + 1);
            tauri::async_runtime::spawn(async move { tokio::time::sleep(NOTED).await; if e.note_run.load(SeqCst) == run { e.update(|s| if let Some(x) = &mut s.select { x.spell_note = None; }); } });
        }
    }

    /// The same champion elsewhere, for more than one way to build it: up to three lanes, and ARAM when you are on the Rift.
    /// The tier list leaves out rare lanes, such as Blitzcrank mid, but that is where the ability power build of such a champion is.
    /// So up to two more lanes are asked for, when enough ARAM players build the champion in the style of that lane.
    fn other_builds(&self, main: &Want, champ: i64) -> Vec<Want> {
        let tiers = self.stats.tiers();
        let mut lanes: Vec<(i64, &str)> = LANES.iter().filter_map(|l| Some((tiers.get(l.0)?.iter().find(|r| r.champ == champ)?.games, l.0))).collect();
        lanes.sort_by_key(|l| -l.0);
        lanes.truncate(3);
        let rare: Vec<_> = self.stats.build(&Want::build(true, "", champ)).map(|b| advise::style_lanes(&b.styles)).unwrap_or_default().into_iter().filter(|r| lanes.iter().all(|l| l.1 != *r)).take(2).collect();
        lanes.extend(rare.into_iter().map(|r| (0, r)));
        lanes.iter().map(|l| Want::build(false, l.1, champ)).chain([Want::build(true, "", champ)]).filter(|w| w != main).collect()
    }

    /// What is known of these so far, the usual one first.
    fn builds(&self, main: &Want, champ: i64) -> Vec<opgg::Build> {
        let Some(b) = self.stats.build(main) else { return vec![] };
        [b].into_iter().chain(self.other_builds(main, champ).iter().filter_map(|w| self.stats.build(w))).collect()
    }

    /// Put the builds into League's shop, again only when they change or another one goes first.
    async fn save_shop(&self, champ: i64, w: Want, map: i64) {
        let mut done = self.shop.lock().await;
        // A swap or another click may have happened while waiting for the turn, or you turned the pages off.
        if !self.settings.read().unwrap().item_sets { return; }
        let Some((ways, way)) = self.state.lock().unwrap().select.as_ref().filter(|s| s.champ == champ).map(|s| (s.ways.clone(), s.way)) else { return };
        let Some(c) = self.client.read().unwrap().clone() else { return };
        let sets = advise::item_sets(&self.s(), champ, &ways, way, &self.builds(&w, champ), map, self.stats_mode().0 == "mayhem");
        // Nothing is known for this champion yet. In League's folder the pages of the one before would show for it too.
        if sets.is_empty() { if done.as_ref().is_some_and(|d| d.0 != champ) { *done = None; c.clear_items(); } return; }
        // Remembered either way: a refusal is shown and not repeated on every change in the draft.
        if !done.as_ref().is_some_and(|d| d.0 == champ && d.1 == sets) { let r = c.show_items(&sets).await; *done = Some((champ, sets, r.err().unwrap_or("saved".into()))); }
        self.tell_shop(&done);
    }

    async fn clear_shop(&self, c: &Lcu) { let mut done = self.shop.lock().await; *done = None; c.clear_items(); }
    /// Peel closes, and nobody would take the pages out of League's folder any more, where they show for every champion.
    /// In champion select they move to the client's list, which keeps them to yours. On the loading screen the game may still have to read them, so there they stay until Peel runs again.
    pub async fn leave(&self) {
        let Some(c) = self.client.read().unwrap().clone() else { return };
        let phase = self.told.lock().unwrap().clone();
        if phase == "loading" || phase == "game" && self.state.lock().unwrap().game.is_none() { return; }
        // League may not answer, and you want to be done.
        let _ = tokio::time::timeout(Duration::from_secs(3), async {
            let mut done = self.shop.lock().await;
            if c.clear_items() && phase == "select" && let Some((_, sets, _)) = done.take() { let _ = c.put_items(&sets).await; }
        }).await;
    }

    /// After champion select it doesn't replace a word about a click that came too late.
    fn tell_shop(&self, done: &Option<(i64, Vec<Value>, String)>) { if let Some((champ, _, said)) = done { self.update(|s| if let Some(x) = &mut s.select { if x.champ == *champ && (s.phase == "select" || x.shop.is_empty()) { x.shop = said.clone(); } }); } }

    /// Other apps rewrite the same list and can bring back an older one, with our pages for a champion you no longer have.
    /// So look now and then until the game runs, and put ours back.
    fn guard_shop(self: &Arc<Self>, c: &Lcu) {
        let (e, c, run) = (self.clone(), c.clone(), self.shop_run.fetch_add(1, SeqCst) + 1);
        tauri::async_runtime::spawn(async move {
            let mut fixes = 0;
            // Twenty minutes: a full Rift draft and a slow loading screen can pass seven.
            for _ in 0..600 {
                tokio::time::sleep(Duration::from_secs(2)).await;
                if e.shop_run.load(SeqCst) != run || fixes >= 10 || !matches!(e.told.lock().unwrap().as_str(), "select" | "loading" | "game") || e.state.lock().unwrap().game.is_some() { return; }
                // Turned off meanwhile: then what is in the client's list is up to you.
                if !e.settings.read().unwrap().item_sets { continue; }
                let mut done = e.shop.lock().await;
                let Some((_, sets, said)) = done.as_mut() else { continue };
                if let Some(r) = c.mend_items(sets).await {
                    fixes += 1;
                    if r.is_ok() { *said = "saved".into(); e.tell_shop(&done); }
                }
            }
        });
    }

    /// You changed your runes before you had a champion. That counts too, though nothing of ours is in use yet.
    fn early_runes(&self, now: &Value) {
        if self.put.lock().unwrap().is_some() || self.state.lock().unwrap().select.as_ref().is_none_or(|s| s.champ > 0) { return; }
        let Some(yours) = lcu::by_hand(&self.start.lock().unwrap(), now) else { return };
        *self.yours.lock().unwrap() = yours;
        self.own("runes", yours);
    }
    /// What you did in League's own rune menu since Peel set the pages. One of ours counts as if you had clicked it here, and any other page means that you took over.
    async fn heed(&self, c: &Lcu) {
        let sel = { let s = self.state.lock().unwrap(); s.select.clone().filter(|_| s.phase == "select") };
        let (Some(sel), last, yours) = (sel, self.put.lock().unwrap().clone(), *self.yours.lock().unwrap()) else { return };
        // Nothing of ours is in League, and you didn't take over either.
        if last.is_none() && !yours { return; }
        // Right after a change League may still show the old page. A new list for the same champion can't wait, as writing it would undo what you just picked.
        if last.as_ref().is_some_and(|l| l.when.elapsed() < SETTLE && (l.champ != sel.champ || l.fits(&sel))) { return; }
        // After a restart only the list on screen is left to go by.
        let (champ, runes, at, said) = last.map_or((sel.champ, sel.runes, None, "saved".into()), |l| (l.champ, l.runes, Some(l.at), l.said));
        let Some(now) = c.in_use(runes.iter().map(|r| &r.page)).await else { return };
        if now.is_none() != yours { *self.yours.lock().unwrap() = now.is_none(); self.own("runes", now.is_none()); }
        let Some(i) = now.filter(|i| champ == sel.champ && (yours || at != Some(*i))) else { return };
        // Not in the middle of drawing the draft, which would put the old choice back.
        let _draw = self.composing.lock().await;
        self.chosen.lock().unwrap().insert(champ, runes[i].clone());
        if let Some(l) = &mut *self.put.lock().unwrap() { l.at = i; }
        self.update(|s| if let Some(x) = s.select.as_mut().filter(|x| x.champ == champ) { x.keep(runes[i].clone()); (x.rune_state, x.rune_on) = (said, true); });
    }

    /// Put all rune pages into League and use the selected one. `asked` is true when you clicked a page here. Otherwise it first looks at what you did
    /// in League's own menu, then writes only what is new, and nothing while the setting is off.
    pub async fn save_runes(&self, asked: bool) {
        // One at a time, or a click could cross an automatic save.
        let _one = self.saving.lock().await;
        let Some(c) = self.client.read().unwrap().clone() else { return };
        if !asked { self.heed(&c).await; }
        let (phase, Some(sel)) = ({ let s = self.state.lock().unwrap(); (s.phase.clone(), s.select.clone()) }) else { return };
        let Some(page) = sel.page() else { return };
        let tell = |t: String, on: bool| self.update(|s| if let Some(x) = &mut s.select { if x.champ == sel.champ && x.page() == Some(page) { (x.rune_state, x.rune_on) = (t, on); } });
        // Locked in at the last moment, or only the statistics were late.
        if phase != "select" { if sel.rune_state == "saving" { tell(LATE.into(), false); } return; }
        if !asked {
            // You changed runes in League: that decision stands, also for another champion.
            if *self.yours.lock().unwrap() { return tell("yours".into(), false); }
            let last = self.put.lock().unwrap().clone();
            if let Some(l) = last.as_ref().filter(|l| l.fits(&sel)) { return tell(l.said.clone(), true); }
            // A refusal is shown once. Trying again on every change in the draft would not make room for a page.
            // In Swiftplay you chose them before the queue.
            let skipped = self.draft.lock().unwrap().as_ref().is_some_and(|d| d.skipped);
            if skipped || !self.settings.read().unwrap().auto_runes { return self.still_in_use(&c, &sel).await; }
            if last.is_none() && !matches!(sel.rune_state.as_str(), "saving" | "saved" | "off") { return; }
        }
        let s = self.s();
        let pages: Vec<_> = sel.runes.iter().map(|r| (format!("{}{}", lcu::OURS, s.runes.get(&r.page.perks[0]).map_or("Runes", |x| &x.name)), r.page.clone())).collect();
        // A swap or another click can't wait for this one.
        let still = || { let s = self.state.lock().unwrap(); s.phase == "select" && s.select.as_ref().is_some_and(|x| x.champ == sel.champ && x.page() == Some(page)) };
        let mut done = Err(String::new());
        for wait in [0, 600, 1500] {
            tokio::time::sleep(Duration::from_millis(wait)).await;
            done = c.use_runes(&pages, sel.rune).await;
            if done.is_ok() || !still() { break; }
        }
        // Nobody can tell whether the game still took it.
        if self.state.lock().unwrap().phase != "select" { return tell(LATE.into(), false); }
        let done = match done { Err(e) => Err(e), Ok(id) => {
            let (n, full) = c.add_runes(&pages, sel.rune, id, still).await;
            Ok(match pages.len() { all if n == all => "saved".into(), all if full => format!("League has room for {n} of these {all}. Pick another one here to swap it in"), all => format!("Set in League, but it refused {} of these {all}", all - n) })
        } };
        // Refused: nothing of this list is in use. Ended early: then the list belongs to no champion, and is gone through again if you come back to it.
        *self.put.lock().unwrap() = done.as_ref().ok().map(|said: &String| Put { champ: if still() { sel.champ } else { 0 }, runes: sel.runes.clone(), at: sel.rune, said: said.clone(), when: Instant::now() });
        if done.is_ok() { *self.yours.lock().unwrap() = false; self.own("runes", false); }
        let on = done.is_ok();
        tell(done.unwrap_or_else(|e| e), on);
    }
    /// Peel sets no runes by itself here, but League can still use one of these pages, as after your last game on this champion. Then the app marks that one.
    async fn still_in_use(&self, c: &Lcu, sel: &Select) {
        let Some(Some(i)) = c.in_use(sel.runes.iter().map(|r| &r.page)).await else { return };
        // Not in the middle of drawing the draft or of a click, which counts more.
        let _draw = self.composing.lock().await;
        let mut marked = false;
        self.update(|s| if let Some(x) = s.select.as_mut().filter(|x| x.champ == sel.champ && x.rune_state == "off") { x.keep(sel.runes[i].clone()); (x.rune_state, x.rune_on) = ("saved".into(), true); marked = true; });
        if !marked { return; }
        self.chosen.lock().unwrap().insert(sel.champ, sel.runes[i].clone());
        *self.put.lock().unwrap() = Some(Put { champ: sel.champ, runes: sel.runes.clone(), at: i, said: "saved".into(), when: Instant::now() });
    }
    pub async fn choose_rune(&self, i: usize) {
        let mut key = None;
        // Not in the middle of drawing the draft, which would put the old choice back.
        let one = self.composing.lock().await;
        self.update(|s| if let Some(x) = &mut s.select { if s.phase != "select" { (x.rune_state, x.rune_on) = (LATE.into(), false); } else if let Some(r) = x.runes.get(i) { key = Some((x.champ, r.clone())); x.rune = i; (x.rune_state, x.rune_on) = ("saving".into(), true); } });
        let Some((champ, page)) = key else { return };
        self.chosen.lock().unwrap().insert(champ, page);
        drop(one);
        self.save_runes(true).await;
    }

    /// You picked one of the builds: it goes on top of League's shop and stays there, whoever the enemies are.
    /// By champion and name, as another build or champion may stand in that place by the time the click is here.
    pub async fn choose_way(self: &Arc<Self>, champ: i64, name: &str) {
        let one = self.composing.lock().await;
        let mut mine = None;
        self.update(|s| if let Some(x) = s.select.as_mut().filter(|x| x.champ == champ) {
            if s.phase != "select" { x.shop = "Champion select is over, so your shop stays as it is".into(); }
            else if let Some(w) = x.ways.iter().find(|w| w.name == name).cloned() { mine = Some(w.clone()); x.keep_way(w); x.shop.clear(); }
        });
        let Some(way) = mine else { return };
        self.built.lock().unwrap().insert(champ, way);
        drop(one);
        self.compose().await;
    }

    /// You clicked Peel's summoner spells, so they go in, also when Peel came too late to set them or you had picked others.
    /// By champion, as another one may have come by the time the click is here.
    pub async fn choose_spells(self: &Arc<Self>, champ: i64) {
        let mut two = None;
        self.update(|s| if let Some(x) = s.select.as_mut().filter(|x| x.champ == champ) {
            if s.phase != "select" { x.spell_state = "Champion select is over, so your spells stay as they are".into(); } else { two = x.best_spells; }
        });
        if let Some(two) = two { self.save_spells(two, true).await; }
    }

    // ---- After the game ----

    /// The client writes the game down shortly after it ends.
    fn look_back(self: &Arc<Self>, c: &Lcu) {
        let (e, c, id) = (self.clone(), c.clone(), *self.game_id.lock().unwrap());
        if id == 0 || e.state.lock().unwrap().after.as_ref().is_some_and(|a| a.report.is_some()) { return; }
        tauri::async_runtime::spawn(async move {
            let Some(me) = my_id(&c).await else { return };
            // The timeline can come later than the rest. The result doesn't wait for it, and the graphs join once it is there.
            let (mut shown, mut again) = (false, 0);
            for _ in 0..80 {
                if let Some((g, line)) = e.whole(&c, id).await {
                    let r = report::read(&g, &line, &e.games_of(&me), &me, &e.stats.tiers());
                    // One that you closed stays closed.
                    let closed = shown && e.state.lock().unwrap().after.as_ref().is_none_or(|a| a.report.is_none());
                    if let Some(r) = r {
                        let whole = !line.is_null();
                        if whole || !shown { e.read_games(&c); }
                        // Only if nothing newer has started meanwhile.
                        if !closed && (whole || !shown) && *e.game_id.lock().unwrap() == id { e.update(|s| if matches!(s.phase.as_str(), "after" | "idle" | "queue") { let a = s.after.get_or_insert_default(); a.won = Some(r.won); if let Some(p) = r.players.iter().find(|p| p.me) { a.champ = p.champ; a.kda = p.kda; } a.report = Some(r); }); }
                        again += 1;
                        if whole || again == 20 { return; }
                        shown = true;
                    }
                }
                tokio::time::sleep(Duration::from_millis(1500)).await;
            }
        });
    }

    // ---- The loading screen ----

    /// Look up everyone in this game. Each answer is shown the moment it arrives.
    fn meet(self: &Arc<Self>, c: &Lcu) {
        if !self.settings.read().unwrap().players || self.state.lock().unwrap().lobby.is_some() { return; }
        let run = self.lobby_run.fetch_add(1, SeqCst) + 1;
        let (e, c) = (self.clone(), c.clone());
        tauri::async_runtime::spawn(async move {
            let here = |e: &Self| e.lobby_run.load(SeqCst) == run;
            let mine = my_id(&c).await.unwrap_or_default();
            let picked = e.state.lock().unwrap().select.as_ref().map_or(0, |s| s.champ);
            // The client can need a moment before it knows both teams.
            let (mut team, mut now) = (vec![], lobby::Now::default());
            for i in 0..60 {
                if !here(&e) { return; }
                if let Some(v) = c.get("/lol-gameflow/v1/session").await {
                    (team, now) = (lobby::people(&v, &mine), lobby::Now::of(&v));
                    if i < 15 && lobby::is_old(&v, e.last_game.load(SeqCst), &team, picked) { team.clear(); }
                }
                if !team.is_empty() { break; }
                tokio::time::sleep(Duration::from_secs(1)).await;
            }
            if team.is_empty() || !here(&e) { return; }
            let tiers = if now.mode == "rift" { e.stats.tiers() } else { Default::default() };
            // Whatever the client calls a position there, it isn't a lane.
            if !now.rift() { for p in &mut team { p.role.clear(); } }
            let (ours, theirs) = team.into_iter().partition(|p| p.ours);
            team = [ours, theirs].into_iter().flat_map(|t: Vec<lobby::Person>| in_lanes(t, &tiers, |p| (p.champ, p.role.clone()))).map(|(p, role)| lobby::Person { role, ..p }).collect();
            for p in &mut team { p.waiting = if p.bot { 0 } else { 2 }; p.note = lobby::note(p); }
            // The mode goes with the players, or the window could draw them as those of another one.
            e.update(|s| { s.mode = now.mode.clone(); s.lobby = Some(Lobby { people: team.clone(), teams: damage::sides(&team, &now, &e.s().champs, &e.hits.read().unwrap()), ..Default::default() }); });
            // The client works through match history one player at a time, some three seconds each. More at once isn't faster, and the last ones would run out of time.
            // Two keep it busy, your lane opponent first.
            let role = team.iter().find(|p| p.me).map(|p| p.role.clone()).unwrap_or_default();
            team.sort_by_key(|p| if p.bot { 9 } else if !p.ours && !role.is_empty() && p.role == role { 0 } else if !p.ours { 1 } else if !p.me { 2 } else { 3 });
            let slow = Arc::new(tokio::sync::Semaphore::new(2));
            for p in team.into_iter().filter(|p| !p.bot) {
                let (e, c, slow, now) = (e.clone(), c.clone(), slow.clone(), now.clone());
                tauri::async_runtime::spawn(async move {
                    // `done` lookups are no longer waited for.
                    let show = |done: u8, f: &dyn Fn(&mut lobby::Person)| {
                        if e.lobby_run.load(SeqCst) != run { return; }
                        e.update(|s| if let Some(l) = &mut s.lobby {
                            if let Some(x) = l.people.iter_mut().find(|x| x.puuid == p.puuid) { f(x); x.waiting = x.waiting.saturating_sub(done); x.note = lobby::note(x); }
                            let name = |c: i64| e.s().champs.get(&c).map(|c| c.name.clone()).unwrap_or_default();
                            l.lines = lobby::lines(&l.people, &now, name);
                            let chips = lobby::chips(&l.people, &now, name);
                            for (x, c) in l.people.iter_mut().zip(chips) { x.chips = c; }
                            l.teams = damage::sides(&l.people, &now, &e.s().champs, &e.hits.read().unwrap());
                        });
                    };
                    let (rank, points, who) = (format!("/lol-ranked/v1/ranked-stats/{}", p.puuid), format!("/lol-champion-mastery/v1/{}/champion-mastery", p.puuid), format!("/lol-summoner/v2/summoners/puuid/{}", p.puuid));
                    // All of it at the same moment, and for every player: the client then has everyone's within two seconds. Waits longer for `who`: it says whose profile is private.
                    let season = async { if now.ranked() { c.scout(&p.puuid).await } else { None } };
                    let (rank, points, who, season) = tokio::join!(c.get(&rank), c.get(&points), c.get_slow(&who), season);
                    let (rank, points) = (rank.as_ref().map(lobby::read_rank).unwrap_or_default(), points.as_ref().and_then(|v| lobby::read_mastery(v, p.champ)));
                    let on = season.and_then(|v| lobby::read_season(&v, p.champ));
                    let called = who.as_ref().and_then(|w| w["gameName"].as_str()).unwrap_or_default().to_string();
                    // Someone who set their profile to private keeps it private here. Their last games aren't asked for.
                    if !p.me && who.as_ref().is_some_and(|w| w["privacy"] == "PRIVATE") { show(2, &|x| { x.private = true; x.name = called.clone(); }); return; }
                    show(1, &|x| { (x.rank, x.tier) = rank.clone(); x.points = points; x.name = called.clone(); if on.is_some() { (x.on, x.ranked) = (on, true); } });
                    // Further back only for someone who plays this now and then. Asking everyone for more at once would take twice as long, and until the client has forgotten
                    // the first twenty it gives no others. So that comes during the game, where the same facts stay in view, and nobody waits for it.
                    let mut had = 0;
                    for (first, count) in [(true, 20), (false, 60)] {
                        if !first { tokio::time::sleep(Duration::from_millis(MEMORY.load(SeqCst))).await; }
                        let _one = slow.acquire().await;
                        // Not when it was turned off meanwhile, or the game is over.
                        if e.lobby_run.load(SeqCst) != run { return; }
                        let list = if p.me { e.my_games(&c, &p.puuid, count).await } else { c.get_slow(&history_of(&p.puuid, count)).await };
                        let mut games = match list.and_then(|mut v| v.pointer_mut("/games/games").map(Value::take)) { Some(Value::Array(g)) => g, _ => vec![] };
                        games.truncate(count);
                        if games.len() <= had { if first { show(1, &|_| {}); } break; }
                        let (habits, r) = (lobby::read_habits(&games, p.champ, &now), lobby::read_recent(&games, p.champ, &now));
                        let hits = damage::own(&games, p.champ, &now);
                        show(first as u8, &|x| { x.hits = Some(hits.clone()); if let Some(r) = &r { x.learn(r, habits.clone(), &now); } });
                        // Only from the other team: friends you queue with every day would count again in every game.
                        if !p.ours { e.learn(&games[had..]); }
                        if !lobby::more(&games, &now) { break; }
                        had = games.len();
                    }
                });
            }
        });
    }

    // ---- The running game ----

    async fn watch_game(self: Arc<Self>) {
        let http = lcu::local(3);
        let (url, own) = (format!("{}/liveclientdata/allgamedata", live::base()), format!("{}/liveclientdata/activeplayer", live::base()));
        let (mut misses, mut trend) = (0u32, report::Trend::default());
        loop {
            let v = match http.get(&url).send().await { Ok(r) if r.status().is_success() => r.json::<Value>().await.ok(), _ => None };
            let Some(l) = v.as_ref().and_then(|v| live::parse(v, &self.s())) else {
                misses += 1;
                if misses == 4 { trend = Default::default(); self.update(|s| { s.game = None; if s.phase == "game" && self.client.read().unwrap().is_none() { s.phase = "offline".into(); s.select = None; s.lobby = None; s.show_all(); } }); }
                tokio::time::sleep(Duration::from_secs(2)).await; continue;
            };
            // Until then the loading screen stays: no abilities to level and nothing to buy yet.
            if !l.started() {
                misses = 0;
                // The game already shares everyone's runes, as its own loading screen does.
                // Mayhem and Arena have none, whatever the game says.
                let bare = matches!(mode_of(*self.queue.lock().unwrap(), &l.mode).0, "mayhem" | "arena");
                if !bare { self.update(|s| if let Some(b) = &mut s.lobby { for x in &mut b.people { if let Some(p) = l.players.iter().find(|p| p.champ == x.champ && p.ours == x.ours) { x.runes = p.runes.clone(); } } }); }
                // Often, because Mayhem's first augment cards come up right after this.
                tokio::time::sleep(Duration::from_millis(200)).await; continue; }
            misses = 0;
            // The answer takes a moment, a little more or less each time. That is no reason to move a countdown.
            if let Some(t) = Duration::try_from_secs_f64(l.time).ok().and_then(|t| Instant::now().checked_sub(t)) { let mut b = self.began.lock().unwrap(); if b.is_none_or(|b| b.max(t) - b.min(t) > Duration::from_millis(400)) { *b = Some(t); } }
            let (mode, aram, map) = mode_of(*self.queue.lock().unwrap(), &l.mode);
            if let Some(me) = l.players.iter().find(|p| p.me) {
                let tiers = if mode == "rift" { self.stats.tiers() } else { Default::default() };
                let side = |ours: bool| in_lanes(l.players.iter().filter(|p| p.ours == ours).collect(), &tiers, |p| (p.champ, p.role.clone()));
                let (ours, theirs, quiet): (Vec<(&live::Player, String)>, _, _) = (side(true), side(false), silent(mode));
                let role = if mode == "other" { opgg::main_lane(me.champ, &self.stats.tiers()).to_string() } else { ours.iter().find(|p| p.0.me).map(|p| p.1.clone()).unwrap_or_default() };
                let foe = theirs.iter().find(|p| !role.is_empty() && p.1 == role).map(|p| p.0);
                let wb = Want::build(aram, &role, me.champ);
                let wl = foe.map(|f| Want::lane(&role, me.champ, f.champ));
                if !aram && role.is_empty() { if !quiet { self.want(vec![Want::Tiers]); } }
                else if !quiet && me.champ > 0 { self.want([Some(wb.clone()), wl.clone()].into_iter().flatten().collect()); }
                if mode == "mayhem" && me.champ > 0 { self.want(vec![Want::Cards(me.champ)]); }
                let build = self.stats.build(&wb).filter(|_| !quiet).unwrap_or_default();
                let lane = wl.and_then(|w| self.stats.lane(&w)).map(|l| l.used).filter(|u| u.len() >= 20);
                let f = |p: &live::Player| Fighter { champ: p.champ, items: p.items.clone(), level: p.level, kills: p.kills, deaths: p.deaths, gold: p.gold, alone: p.me && ours.len() == 1 };
                let foes: Vec<Fighter> = l.players.iter().filter(|p| !p.ours).map(f).collect();
                // The build you picked counts as what you buy, whatever most players do.
                let mut used = lane.clone().unwrap_or(build.used.clone());
                if let Some(w) = self.built.lock().unwrap().get(&me.champ) { for i in &w.items { let u = used.entry(*i).or_default(); *u = u.max(0.5); } }
                let (threat, mut buys) = if quiet { (None, vec![]) } else { advise::counter_items(&self.s(), &f(me), &foes, &used, map) };
                // Boots come first, as you buy them early. Once you have a pair, their places go to other items.
                // Mayhem has no runes, whatever the game says.
                let shoes = if quiet || l.barefoot && mode != "mayhem" { vec![] } else { advise::boots(&self.s(), &f(me), &foes, &build.used, lane.as_ref(), foe.map_or(0, |f| f.champ), map) };
                buys.truncate(3 - shoes.len()); buys.splice(0..0, shoes);
                let in_aram = matches!(mode, "aram" | "mayhem");
                let set = self.settings.read().unwrap().clone();
                let rivals: Vec<&live::Player> = match foe { Some(f) => vec![f], None => theirs.iter().map(|p| p.0).collect() };
                let (bench, bench_in) = if set.bench && matches!(mode, "aram" | "mayhem" | "rift") { (report::bench(me, &rivals, in_aram, l.time), report::bench_in(rivals.len(), l.time)) } else { (vec![], 0) };
                trend.step(l.time, me, &theirs.iter().map(|p| p.0).collect::<Vec<_>>());
                let lead = if bench.is_empty() { vec![] } else { trend.lead(&rivals.iter().map(|p| p.champ).collect::<Vec<_>>()) };
                // Swiftplay has its own times, which are not known for sure. No reminder is better than a wrong one.
                let swift = l.mode == "SWIFTPLAY" || *self.queue.lock().unwrap() == 480;
                *self.fell.lock().unwrap() = if in_aram || mode == "rift" && !swift { l.inhibs.clone() } else { vec![] };
                let spawns = if set.objectives && mode == "rift" && !swift { advise::objectives(l.time, &l.kills) } else { vec![] };
                let ward = hud::TRINKETS.into_iter().find(|t| me.items.contains(t)).unwrap_or(0);
                let combos = advise::combos(&build.combos);
                let skill = if build.skills.is_empty() { None } else { advise::next_skill(me.champ, std::slice::from_ref(&build.skills), l.skills, l.level) };
                let next = skill.or_else(|| if build.skills.is_empty() { None } else { advise::next_skill(me.champ, std::slice::from_ref(&build.skills), l.skills, l.level + 1) });
                let row = |p: &(&live::Player, String)| Row { champ: p.0.champ, gold: p.0.gold, level: p.0.level, kda: [p.0.kills, p.0.deaths, p.0.assists], me: p.0.me, dead: p.0.dead };
                let after = After { won: l.won, champ: me.champ, kda: [me.kills, me.deaths, me.assists], gold: me.gold, foe: foe.map(|f| f.champ).unwrap_or(0), lead: foe.map(|f| me.gold - f.gold).unwrap_or(0), report: None };
                // The game can still answer while the client already shows the result.
                let playing = self.client.read().unwrap().is_none() || matches!(self.told.lock().unwrap().as_str(), "" | "loading" | "game");
                if !playing { self.update(|s| if s.phase == "after" { if s.after.as_ref().is_none_or(|a| a.report.is_none()) { s.after = Some(after); } s.game = None; }); tokio::time::sleep(Duration::from_secs(1)).await; continue; }
                self.update(|s| {
                    s.phase = "game".into(); s.mode = mode.into(); s.after = Some(after); s.away = false;
                    if let Some(l) = &mut s.lobby { l.over = true; }
                    // The long card list is for champion select. The state is sent every second now, so it goes.
                    if let Some(x) = &mut s.select { x.augments.clear(); }
                    let g = s.game.get_or_insert_default();
                    g.allies = ours.iter().map(row).collect(); g.enemies = theirs.iter().map(row).collect(); g.threat = threat; g.buys = buys; g.skill = skill; g.next = next; g.bench = bench; g.trend = lead; g.bench_in = bench_in; g.rival = foe.map_or(0, |f| f.champ); g.spawns = spawns; g.ward = ward; g.combos = combos; g.dead = me.dead;
                });
            }
            // Everything once a second is enough, except for a point to spend: that is a small question, asked in between.
            // As soon as your level or your points change, the rest is read again right away.
            let (next, quick) = (Instant::now() + Duration::from_secs(1), self.settings.read().unwrap().skill && !silent(mode));
            while let Some(left) = next.checked_duration_since(Instant::now()).filter(|d| !d.is_zero()) {
                tokio::time::sleep(if quick { left.min(Duration::from_millis(200)) } else { left }).await;
                if !quick || Instant::now() >= next { break; }
                let Ok(r) = http.get(&own).timeout(Duration::from_millis(500)).send().await else { continue };
                if r.status().is_success() && r.json::<Value>().await.is_ok_and(|v| v["abilities"].is_object() && live::points(&v) != (l.level, l.skills)) { break; }
            }
        }
    }

    /// Space hides the cards on the loading screen and brings them back. Not a shortcut in Windows, as that would take Space from the game too:
    /// the key is only looked at, while the cards are up and the game is in front. The shortcut is looked at as well, all game long,
    /// because Windows tells only one program about it, and the owner's did nothing in a real game on 26 December 2026.
    async fn watch_keys(self: Arc<Self>) {
        let (mut was, mut held) = (true, true);
        loop {
            if !matches!(self.state.lock().unwrap().phase.as_str(), "loading" | "game") { (was, held) = (true, true); tokio::time::sleep(Duration::from_millis(500)).await; continue; }
            let now = vision::keys_down(&self.settings.read().unwrap().shortcut);
            if now && !held && vision::game_window().is_some_and(|g| g.1) { self.press(); }
            held = now;
            let up = { let s = self.state.lock().unwrap(); s.game.is_none() && s.lobby.as_ref().is_some_and(|l| !l.over) };
            let down = vision::space_down();
            if up && down && !was && vision::game_window().is_some_and(|g| g.1) { self.update(State::put_away); }
            was = down || !up;
            tokio::time::sleep(Duration::from_millis(30)).await;
        }
    }

    /// The shortcut was pressed. Windows says so and `watch_keys` sees it, a moment apart, and that must not hide the overlay and bring it straight back.
    pub fn press(&self) {
        let mut last = self.pressed.lock().unwrap();
        if last.is_some_and(|t| t.elapsed() < Duration::from_millis(250)) { return; }
        *last = Some(Instant::now());
        toggle_overlay(self);
    }

    /// In Fullscreen the overlay can stay hidden, so show the same advice on the other screen. League keeps the focus.
    fn show_beside(&self, game: vision::Rect) { if let Some(w) = self.app.get_webview_window("main") { move_beside(w, game, true); } }

    /// A picture to compare the screen with, such as "item/3340.png". Fetched once.
    pub fn icon(self: &Arc<Self>, name: String) -> Option<Arc<vision::Shot>> {
        let mut all = self.icons.lock().unwrap();
        if let Some(i) = all.get(&name) { return i.clone(); }
        all.insert(name.clone(), None);
        let e = self.clone();
        tauri::async_runtime::spawn(async move {
            let (old, now) = (store().picture(&name), now_ms() as i64);
            // An item can get a new picture, so a kept one is looked up again after two weeks. Until then, and without an answer, the old one will do.
            let mut right = old.as_ref().is_some_and(|o| (0..14 * 86_400_000).contains(&(now - o.0)));
            let mut found = old.map(|o| o.1);
            if !right {
                let http = reqwest::Client::builder().https_only(true).timeout(Duration::from_secs(10)).build().unwrap();
                let get = async || http.get(format!("https://ddragon.leagueoflegends.com/cdn/{}/img/{name}", e.s().version)).send().await.ok()?.error_for_status().ok()?.bytes().await.ok().map(|b| b.to_vec()).filter(|b| vision::decode(b).is_ok());
                if let Some(b) = get().await { store().put_picture(&name, now, &b); (found, right) = (Some(b), true); }
            }
            let shot = found.and_then(|b| vision::decode(&b).ok()).map(Arc::new);
            let wait = match (&shot, right) { (Some(_), true) => None, (Some(_), false) => Some(600), (None, _) => Some(20) };
            if shot.is_some() { e.icons.lock().unwrap().insert(name.clone(), shot); }
            // An old one, or none at all: asked again after a while.
            if let Some(s) = wait { tokio::time::sleep(Duration::from_secs(s)).await; e.icons.lock().unwrap().remove(&name); }
        });
        None
    }

    /// Reads the augment cards. On its own, because the letters have to be there as soon as the cards are, and the rest of the screen takes longer to read.
    fn watch_augments(self: Arc<Self>) {
        let (mut hand, mut shown, clock) = (vision::Hand::default(), vec![], Instant::now());
        let (mut level, mut soon, mut round, mut wide, mut took, mut seen_at) = (0i64, 0.0f64, 0u32, false, Duration::ZERO, 0.0f64);
        loop {
            // On Windows one look takes some 10 ms. Where it takes longer, half of the time stays free. Cards come at the start, with a new level, or when you die after one. They can also come back later, as League lets you hide them.
            std::thread::sleep(Duration::from_millis(if clock.elapsed().as_secs_f64() < soon { 70 } else { 250 }).max(std::mem::take(&mut took)));
            let now = clock.elapsed().as_secs_f64();
            let me = { let s = self.state.lock().unwrap(); s.game.as_ref().filter(|_| s.mode == "mayhem").and_then(|g| Some((g.allies.iter().find(|a| a.me)?, g.dead))).map(|(a, dead)| (a.champ, a.level, dead)) };
            let Some((champ, lvl, dead)) = me else { (hand, shown, level, soon, wide) = (Default::default(), vec![], 0, 0.0, false); continue };
            let (on, data) = (self.settings.read().unwrap().augments, self.s());
            let (Some(c), true) = (data.champs.get(&champ), on) else {
                if !shown.is_empty() { (hand, shown) = (Default::default(), vec![]); self.update(|s| if let Some(g) = &mut s.game { g.offers.clear(); }); }
                continue;
            };
            if lvl != level || dead || !hand.is_empty() { soon = soon.max(now + if level == 0 { 90.0 } else { 20.0 }); level = lvl; }
            let Some((r, true)) = vision::game_window() else { continue };
            let look = Instant::now();
            let found = vision::look_for_cards(if wide { vision::cards_area(r) } else { vision::names_area(r) }, r, &data.augments);
            took = look.elapsed();
            // One look without a picture says nothing about the cards. After a second nobody knows whether they are still there.
            if found.is_some() { seen_at = now; } else if now - seen_at < 1.0 { continue; }
            let found = found.filter(|f| !vision::is_shop(f, |id| data.sold(id))).unwrap_or_default();
            // Nothing where the names should be: then the whole middle is read once, in case League has moved them. Without any cards that is only now and then.
            round += 1;
            wide = !wide && found.is_empty() && (!hand.is_empty() || round % 12 == 0);
            let seen = hand.step(found, now);
            let cards = if seen.is_empty() { vec![] } else { self.cards(champ) };
            let top = vision::card_top(&seen) / vision::UNITS;
            let mut tips: Vec<OfferTip> = seen.iter().filter_map(|o| Some(OfferTip { x: 0.5 + o.x / vision::UNITS * r.h as f64 / r.w as f64, y: top, best: false, sure: false, tip: grade_augment(c, cards.iter().find(|a| a.id == o.id)?) })).collect();
            let best = advise::best_cards(&tips.iter().map(|t| t.tip.place).collect::<Vec<_>>());
            let sure = tips.len() >= 3 && tips.iter().all(|t| t.tip.grade != '?');
            for (t, b) in tips.iter_mut().zip(best) { t.sure = sure; t.best = b; }
            if tips != shown { shown = tips.clone(); self.update(|s| if let Some(g) = &mut s.game { g.offers = tips; }); }
        }
    }

    /// Keeps the overlay over the game, or over League's own window while you choose a champion in ARAM, finds the minimap for the health relics and inhibitors, and reads your trinket.
    fn watch_screen(self: Arc<Self>) {
        let (mut shown, mut placed) = (false, vision::Rect::default());
        let (mut relics, mut rift, mut trinket, clock) = (hud::Relics::default(), hud::Place::default(), hud::Trinket::default(), Instant::now());
        // Shown on the second screen once per game, so closing it there is respected.
        let mut beside = false;
        // League's own window can be dragged around, and what lies over it has to stay on it.
        let mut client = None;
        // Where the game is, how sharp its screen is and when it began, while there are health relics to follow.
        let mut field: Option<(vision::Rect, i32, Instant)> = None;
        loop {
            // Often nobody has the scoreboard open for longer than a moment. So its small piece of the screen is looked at four times as often as the rest.
            let (wait, looks) = if field.is_some() { (125, 4) } else if client.is_some() { (60, 1) } else { (500, 1) };
            for _ in 0..looks {
                std::thread::sleep(Duration::from_millis(wait));
                let Some((r, sharp, began)) = field else { continue };
                let (area, now) = (vision::board_area(r), began.elapsed().as_secs_f64());
                if let Some(told) = vision::grab(area, area.w * sharp).and_then(|s| hud::board(&s, (r.h * sharp) as f64, now)) { relics.hear(told, now); }
            }
            #[cfg(target_os = "macos")]
            crate::mac::rest();
            field = None;
            let (game, mode, meeting, choosing, offered, noted) = { let s = self.state.lock().unwrap(); (s.game.clone(), s.mode.clone(), s.lobby.as_ref().is_some_and(|l| !l.over), s.choosing(), s.select.as_ref().is_some_and(|x| x.offered), s.select.as_ref().is_some_and(|x| x.spell_note.is_some())) };
            let win = if game.is_some() || meeting { vision::game_window() } else { None };
            let show = win.is_some_and(|w| w.1);
            if meeting { relics.restart(); }
            if game.is_none() && !meeting { beside = false; self.screen.lock().unwrap().over(); }
            let full = show && vision::exclusive();
            if show {
                let seen = { let mut s = self.screen.lock().unwrap(); s.see(full); s.full };
                self.update(|s| s.fullscreen = seen);
                if full && !beside && self.settings.read().unwrap().second_screen { beside = true; self.show_beside(win.map(|w| w.0).unwrap_or_default()); }
            }
            // The best champion in ARAM, and for a moment the note about your spells. All of it has to be in sight.
            let (marks, note) = (choosing && self.settings.read().unwrap().best_pick, noted && game.is_none());
            let places: Vec<_> = marks.then_some(vision::marks(offered)).into_iter().chain(note.then_some(vision::NOTE)).flatten().collect();
            client = if meeting || places.is_empty() { None } else { vision::client_window(&places) };
            // The game's window, or League's own while you choose.
            let (place, over) = (win.or(client), show && self.settings.read().unwrap().overlay || client.is_some_and(|c| c.1));
            #[cfg(target_os = "macos")]
            if let Some(o) = self.app.get_webview_window("overlay") {
                if let Some((r, _)) = place.filter(|p| over && (!shown || p.0 != placed)) {
                    let w = o.clone();
                    let _ = o.run_on_main_thread(move || if let Ok(n) = w.ns_window() { crate::mac::lay_over(n, r) });
                    (placed, shown) = (r, true);
                }
                if shown && !over { let _ = o.hide(); shown = false; }
            }
            #[cfg(not(target_os = "macos"))]
            if let Some(o) = self.app.get_webview_window("overlay") {
                if let Some((r, _)) = place.filter(|p| over && p.0 != placed) {
                    let size = PhysicalSize::new(r.w as u32, r.h as u32);
                    let _ = o.set_position(PhysicalPosition::new(r.x, r.y)); let _ = o.set_size(size);
                    // Windows changes the size of a window that arrives at a screen with another scale. Then the next round does it again.
                    placed = if o.outer_size().is_ok_and(|s| s == size) { r } else { Default::default() };
                }
                #[cfg(windows)]
                if over && shown { if let Ok(h) = o.hwnd() { vision::keep_on_top(h.0 as _); } }
                if over != shown { let _ = if over { o.show() } else { o.hide() }; if over { let _ = o.set_always_on_top(true); let _ = o.set_ignore_cursor_events(true); } shown = over; }
            }
            let set = self.settings.read().unwrap().clone();
            // Only the overlay shows these, so without it there is nothing to look for.
            let (drawn, aram) = (over && !full, matches!(mode.as_str(), "aram" | "mayhem"));
            let fell = if drawn && set.inhibs { self.fell.lock().unwrap().clone() } else { vec![] };
            let (heal, ward) = (drawn && set.relics && aram, if drawn && set.trinket { game.as_ref().map_or(0, |g| g.ward) } else { 0 });
            let now = clock.elapsed().as_secs_f64();
            // Each change of the state goes to both windows as a whole, so everything seen in one look goes in together.
            let tell = |relics: Vec<hud::Relic>, inhibs: Vec<hud::Relic>, trinket: Option<[f64; 3]>| self.update(|s| if let Some(g) = &mut s.game { g.relics = relics; g.inhibs = inhibs; g.trinket = trinket; });
            // Another window is in front, so there is nothing to see.
            if game.is_some() && !show { tell(vec![], vec![], None); }
            let (Some(_), Some((r, true))) = (game, win) else { if self.state.lock().unwrap().game.is_none() { trinket = Default::default(); } continue };
            let (mut taken, mut down, mut ready) = (vec![], vec![], None);
            // Where things are goes to the window as a part of the game's size, rounded so that a trembling pixel changes nothing.
            let part = |v: f64, from: f64, all: i32| ((from + v / all as f64) * 1000.0).round() / 1000.0;
            let began = *self.began.lock().unwrap();
            let screen = vision::sharpness(r);
            let ((near, sizes), sharp) = (vision::closeness(r.h, screen), screen.ceil() as i32);
            if let (true, Some(t)) = (heal || !fell.is_empty(), began) {
                if heal { field = Some((r, sharp, t)); }
                // The minimap is in the lower right.
                let area = vision::Rect { x: r.x + r.w * 62 / 100, y: r.y + r.h * 45 / 100, w: r.w * 38 / 100, h: r.h * 55 / 100 };
                if let Some(shot) = vision::grab(area, area.w * near) {
                    let (h, at) = ((r.h * near) as f64, t.elapsed().as_secs_f64());
                    let map = if aram { let seen = relics.step(&shot, h, &sizes, at); if heal { taken = seen; } relics.place.map } else { rift.step(&shot, h, true, now); rift.map };
                    down = map.map(|m| hud::inhibs(&m, &fell, at)).unwrap_or_default();
                    for x in taken.iter_mut().chain(&mut down) { x.left = x.left.ceil(); (x.x, x.y, x.size) = (part(x.x, 0.62, r.w * near), part(x.y, 0.45, r.h * near), part(x.size, 0.0, r.h * near)); }
                }
            }
            if ward > 0 { if let Some(icon) = self.icon(format!("item/{ward}.png")) {
                let area = vision::Rect { x: r.x + r.w / 2, y: r.y + r.h * 84 / 100, w: r.w * 27 / 100, h: r.h * 16 / 100 };
                if let Some(shot) = vision::grab(area, area.w * sharp) {
                    ready = trinket.step(&shot, (r.h * sharp) as f64, &icon, now).map(|(x, y, size)| [part(x, 0.5, r.w * sharp), part(y, 0.84, r.h * sharp), part(size, 0.0, r.h * sharp)]);
                }
            } }
            tell(taken, down, ready);
        }
    }
}

async fn my_id(c: &Lcu) -> Option<String> { Some(who(c).await?.0) }
/// Your id, and your name as "Name#TAG", or nothing when League doesn't say it.
async fn who(c: &Lcu) -> Option<(String, String, Option<i64>)> {
    let v = c.get("/lol-summoner/v1/current-summoner").await?;
    let name = [&v["gameName"], &v["tagLine"]].map(|t| t.as_str().unwrap_or("")).join("#");
    Some((v["puuid"].as_str()?.into(), if name.starts_with('#') { String::new() } else { name.trim_end_matches('#').into() }, v["profileIconId"].as_i64()))
}
/// The client can answer before you are signed in, so this waits for that, at most two minutes.
async fn signed_in(c: &Lcu) -> Option<(String, String, Option<i64>)> {
    for _ in 0..60 { if let Some(me) = who(c).await { return Some(me); } if !c.alive().await { return None; } tokio::time::sleep(Duration::from_secs(2)).await; }
    None
}
/// Someone's newest games. Always from the first one on, and never page by page: the client gives its first answer again for every other page, until it forgets it (`MEMORY`).
fn history_of(puuid: &str, count: usize) -> String { format!("/lol-match-history/v1/products/lol/{puuid}/matches?begIndex=0&endIndex={}", count - 1) }
/// The client can give more than it was asked for, when an earlier question was for more.
fn newest(mut v: Value) -> Value { if let Some(Value::Array(g)) = v.pointer_mut("/games/games") { g.truncate(20); } v }

/// League keeps the main screen, so Peel moves to the other one when there is one.
fn to_second_screen<R: Runtime>(w: &WebviewWindow<R>) {
    let (Ok(Some(now)), Ok(Some(first))) = (w.current_monitor(), w.primary_monitor()) else { return };
    if now.position() != first.position() { return; }
    move_beside(w.clone(), rect(first.position(), first.size(), first.scale_factor()), false);
}
/// In pixels, or in points on a Mac: there every screen has its own size of pixel, and only points fit together.
fn rect(p: &PhysicalPosition<i32>, s: &PhysicalSize<u32>, scale: f64) -> vision::Rect {
    let v = |x: f64| if cfg!(windows) { x as i32 } else { (x / scale).round() as i32 };
    vision::Rect { x: v(p.x as f64), y: v(p.y as f64), w: v(s.width as f64), h: v(s.height as f64) }
}
/// To the middle of another screen when it is in the way of the game, and with `show` also visible there.
fn move_beside<R: Runtime>(w: WebviewWindow<R>, game: vision::Rect, show: bool) {
    let _ = w.clone().run_on_main_thread(move || {
        let (Ok(all), Ok(scale)) = (w.available_monitors(), w.scale_factor()) else { return };
        let screens: Vec<vision::Monitor> = all.iter().map(|m| vision::Monitor { all: rect(m.position(), m.size(), m.scale_factor()), free: rect(&m.work_area().position, &m.work_area().size, m.scale_factor()), scale: if cfg!(windows) { m.scale_factor() } else { 1.0 } }).collect();
        if !show && screens.len() > 1 && w.is_maximized().unwrap_or(false) { let _ = w.unmaximize(); }
        #[cfg(windows)]
        if let Ok(h) = w.hwnd() { vision::move_beside(h.0 as _, scale, game, &screens, show); }
        #[cfg(not(windows))]
        if let (false, Ok(p), Ok(s)) = (show, w.outer_position(), w.outer_size()) { if let Some([_, r]) = vision::beside(rect(&p, &s, scale), 1.0, game, &screens) { let _ = w.set_position(tauri::LogicalPosition::new(r.x, r.y)); } }
    });
}

type Ws = tokio_tungstenite::WebSocketStream<tokio_tungstenite::MaybeTlsStream<tokio::net::TcpStream>>;
async fn connect(c: &Lcu) -> Option<Ws> {
    let scheme = if c.lock.scheme == "https" { "wss" } else { "ws" };
    let mut req = format!("{scheme}://127.0.0.1:{}/", c.lock.port).into_client_request().ok()?;
    req.headers_mut().insert("Authorization", c.auth().parse().ok()?);
    let tls = native_tls::TlsConnector::builder().danger_accept_invalid_certs(true).danger_accept_invalid_hostnames(true).build().ok()?;
    tokio_tungstenite::connect_async_tls_with_config(req, None, false, Some(tokio_tungstenite::Connector::NativeTls(tls))).await.ok().map(|x| x.0)
}

/// The shortcut.
pub fn toggle_overlay<R: Runtime>(e: &Engine<R>) { e.update(State::hide); }
