//! The real engine against a pretend League client, without a window. Each part runs in a program of its own, because the app learns
//! from the environment where League is, and so all of them run at once. Nothing goes over the internet: what OP.GG would say is put on disk first.
mod apart;
use apart::{alone, empty};
use futures_util::{SinkExt, StreamExt};
use peel_lib::{engine::{Engine, State, toggle_overlay}, lcu, opgg, report, statics::*, store::{SETTINGS, store}};
use serde_json::{Value, json};
use std::{sync::{Arc, Mutex}, time::{Duration, Instant}};
use tauri::test::MockRuntime;
use tokio::{io::{AsyncReadExt, AsyncWriteExt}, net::{TcpListener, TcpStream}, sync::broadcast};

macro_rules! parts { ($($name:ident => $part:ident),*) => { $(#[test] fn $name() { alone(stringify!($part), &empty(stringify!($part)), false); let _ = std::fs::remove_dir_all(std::env::temp_dir().join(format!("peel-{}-{}", stringify!($part), std::process::id()))); })* } }
parts!(a_lost_connection_keeps_what_you_changed_and_a_dodge_does_not => reconnect, a_refused_page_is_not_your_change => refused, a_slow_client_is_not_your_change => slow, every_rune_page_is_in_leagues_own_menu => menu, few_rune_pages_hold_the_best_one => room, a_rune_page_you_edit_is_yours => edited, a_refusal_is_shown_once => once, a_page_you_pick_while_ours_are_written_stays => grab,
    classic_writes_nothing => classic, an_empty_list_is_asked_for_twice => sets, the_client_knows_the_patch => patch, a_banned_champion_makes_room_for_the_next => bans, flash_starts_on_the_key_you_play_it_on => flash, mayhem_ranks_by_its_own_list => mayhem, the_graphs_join_the_result => after, another_account_is_not_compared_with_the_last => accounts, a_new_level_shows_at_once => level, the_overlay_stays_hidden_for_one_game => hidden, everyone_is_looked_up_in_every_mode => modes, every_mode_gets_its_spells => spells, your_spells_are_never_overwritten => hands, a_click_takes_the_champion => take,
    boots_make_room_for_another_item => shoes, the_build_you_pick_goes_on_top => way, the_matchup_picks_the_build => matchup, shop_pages_stand_above_those_of_others => shelf, a_click_before_the_first_look_is_yours => first, your_choice_outlives_both_programs => crash, a_slow_switch_is_still_ours => slowly, old_spells_put_back_at_once_are_yours => revert, a_choice_made_while_it_is_off_stays => away, a_click_puts_our_spells_in_anyway => press, the_numbers_are_those_of_your_lane => numbers, a_rune_page_picked_before_the_champion_is_yours => early, runes_chosen_before_the_queue_stay => swift, a_slow_list_of_spells_is_asked_for_again => late_list);
parts!(camp_timers_change_nothing_else => timers, all_your_older_games_are_read => older, twenty_games_can_be_all_there_are => twenty);
// Only Windows asks League for its window mode. On a Mac the overlay lies over the game in every one.
#[cfg(windows)]
parts!(borderless_changes_nothing_else => borderless);

/// A question, though League wants it as a POST.
const SCOUT: &str = "/lol-champion-mastery/v1/scouting";
const USUAL: [i64; 9] = [8351, 8306, 8345, 8347, 8234, 8275, 5007, 5001, 5001];
const LANE: [i64; 9] = [8439, 8463, 8473, 8242, 8345, 8347, 5007, 5001, 5001];

/// Leona has the same first rune, so also a page of the same name.
const LEONA: [i64; 9] = [8439, 8446, 8429, 8451, 8345, 8347, 5007, 5001, 5001];

/// The pretend client. You are Blitzcrank (53), a support.
struct World { /** League takes this many milliseconds for these */ slow: Vec<(&'static str, u64)>, /** in the running game, which only answers from level 1 */ level: i64, /** what you have bought there */ bag: Vec<i64>, phase: &'static str, id: i64, queue: i64, champ: i64, /** selected, but not locked in */ hover: i64, /** the champions League lets you play. Without any it doesn't say */ owned: Vec<i64>, foe: i64, /** your lane, as League says it */ role: &'static str, spells: [i64; 2], /** you click these right before Peel writes, and its event comes later */ quick: Option<[i64; 2]>, /** which ones there are in each mode */ offer: Value, /** this many questions about the mode go unanswered */ deaf: u8, /** everything was chosen before the queue */ skip: bool, pages: Vec<Value>, current: i64, sets: Value, version: Value, writes: Vec<String>,
    /// Refuse rune pages, or only those with a name longer than this. How many you can have, your own among them. Keep showing the old page for this long after a new one. Hand out this many empty lists of item sets first.
    refuse: bool, longest: usize, places: usize, /** you pick your own page the moment this many of ours are there */ grab: usize, /** how often you were without a rune page */ bare: usize, lag: Duration, before: (i64, Instant), /** show your own page again for this long, after the new one was seen */ relapse: Duration, seen: Option<Instant>, blank: u8, /** you still have to ban */ banning: bool, banned: Vec<i64>, bench: Vec<i64>, /** ARAM: the champions on your cards */ cards: Vec<i64>, /** how far champion select is, as League calls it */ timer: &'static str, /** a teammate takes this one from the bench right before you do */ quicker: i64, /** League answers, but does nothing */ asleep: bool, kind: &'static str, /** your last games */ games: Value, /** everyone else's, and which of them were asked for */ theirs: Vec<Value>, /** the first answer about each, and for how long League gives it again */ told: std::collections::HashMap<String, (Instant, Value)>, memory: Duration, asked: Vec<String>, /** League's own settings, and whether it takes new ones */ settings: Value, stubborn: bool, /** the game that just ended, and its timeline, which League can have later */ ended: Value, line: Value, /** your number, empty while nobody is signed in */ me: &'static str }
impl World {
    fn draft(&self) -> Value {
        json!({ "gameId": self.id, "skipChampionSelect": self.skip, "localPlayerCellId": 4, "benchEnabled": !self.bench.is_empty(), "benchChampions": self.bench.iter().map(|c| json!({ "championId": c })).collect::<Vec<_>>(), "timer": { "adjustedTimeLeftInPhase": 25000, "phase": self.timer }, "bans": { "myTeamBans": self.banned, "theirTeamBans": [] },
            "actions": [[{ "id": 1, "actorCellId": 4, "type": "ban", "championId": 0, "completed": !self.banning, "isInProgress": self.banning }], [{ "id": 6, "actorCellId": 3, "type": "pick", "championId": 0, "completed": false, "isInProgress": true }, { "id": 7, "actorCellId": 4, "type": "pick", "championId": self.champ.max(self.hover), "completed": self.champ > 0, "isInProgress": self.champ == 0 && !self.banning }]],
            "myTeam": [{ "cellId": 4, "championId": self.champ, "assignedPosition": self.role, "spell1Id": self.spells[0], "spell2Id": self.spells[1] }], "theirTeam": [{ "cellId": 5, "championId": self.foe }] })
    }
    fn answer(&mut self, how: &str, path: &str, body: Value) -> Option<Value> {
        let (path, query) = path.split_once('?').unwrap_or((path, ""));
        if how != "GET" && path != SCOUT { self.writes.push(format!("{how} {path}")); }
        // The client names a position in every mode. You queued with the last one.
        let half = if self.kind == "CHERRY" { 9 } else { 5 };
        let team = |n: i64| (n * half..(n + 1) * half).map(|i| json!({ "puuid": format!("p{i}"), "championId": if i == 4 { 53 } else { 200 + i }, "selectedPosition": (["TOP", "JUNGLE", "MIDDLE", "BOTTOM", "UTILITY"][i as usize % 5]), "teamParticipantId": if i == 4 || i == 17 { 40 } else { i } })).collect::<Vec<_>>();
        // One point, in Q.
        let you = || json!({ "riotId": "me#1", "level": self.level, "abilities": { "Q": { "abilityLevel": 1 }, "W": { "abilityLevel": 0 }, "E": { "abilityLevel": 0 }, "R": { "abilityLevel": 0 } } });
        let one = |id: &str, team: &str, champ: &str| json!({ "riotId": id, "rawChampionName": format!("game_character_displayname_{champ}"), "team": team, "level": self.level, "isDead": false, "items": if id == "me#1" { self.bag.iter().map(|i| json!({ "itemID": i, "count": 1 })).collect() } else { vec![] }, "scores": {}, "position": "UTILITY" });
        Some(match (how, path) {
            ("GET", "/liveclientdata/activeplayer") if self.level > 0 => you(),
            ("GET", "/liveclientdata/allgamedata") if self.level > 0 => json!({ "activePlayer": you(), "allPlayers": [one("me#1", "ORDER", "Blitzcrank"), one("foe#1", "CHAOS", "Leona")], "gameData": { "gameMode": "CLASSIC", "gameTime": 300.0 }, "events": { "Events": [] } }),
            ("GET", "/lol-gameflow/v1/gameflow-phase") => json!(self.phase),
            ("GET", "/lol-gameflow/v1/session") if self.deaf > 0 => { self.deaf -= 1; return None; }
            ("GET", "/lol-gameflow/v1/session") => json!({ "gameData": { "gameId": self.id, "queue": { "id": self.queue, "gameMode": self.kind }, "teamOne": team(0), "teamTwo": team(1) } }),
            ("GET", "/lol-champ-select/v1/session") if self.phase == "ChampSelect" => { if self.champ > 0 { if let Some(two) = self.quick.take() { self.spells = two; } } self.draft() }
            ("GET", "/lol-champ-select/v1/pickable-champion-ids") if !self.owned.is_empty() => json!(self.owned),
            ("GET", "/lol-lobby-team-builder/champ-select/v1/subset-champion-list") if self.phase == "ChampSelect" => json!(self.cards),
            ("GET", "/lol-summoner/v1/current-summoner") if !self.me.is_empty() => json!({ "puuid": self.me, "summonerId": 9, "gameName": format!("Player {}", self.me), "tagLine": "EUW", "profileIconId": 29 }),
            // Your other account, while you are signed in to the second one.
            ("GET", "/lol-summoner/v2/summoners/puuid/p4") if self.me == "p5" => json!({ "profileIconId": 588 }),
            ("GET", "/lol-patch/v1/game-version") if !self.version.is_null() => self.version.clone(),
            ("GET", p) if p.starts_with("/lol-match-history/v1/products/lol/p") => {
                let (who, count) = (p.split('/').nth(5)?, query.strip_prefix("begIndex=0&endIndex=")?.parse::<usize>().ok()? + 1);
                self.asked.push(format!("{who} {count}"));
                // An answer of another shape must not keep anyone waiting.
                if self.kind == "CHERRY" && who == "p6" { return Some(json!({ "games": [] })); }
                // As League does it: whoever asks first decides how many there are, until it has forgotten that.
                if let Some((_, old)) = self.told.get(who).filter(|t| t.0.elapsed() < self.memory) { return Some(old.clone()); }
                let all = if who == self.me && !self.games.is_null() { self.games["games"]["games"].as_array()? } else if self.theirs.is_empty() { return None } else { &self.theirs };
                let v = json!({ "games": { "games": all.iter().take(count).collect::<Vec<_>>() } });
                self.told.insert(who.into(), (Instant::now(), v.clone()));
                v
            }
            ("POST", SCOUT) => { self.asked.push(format!("{} ranked", body[0].as_str()?)); json!([{ "puuid": body[0], "topSeasonChampions": [{ "championId": 205, "winCount": 31, "gameCount": 50 }, { "championId": 53, "winCount": 8, "gameCount": 10 }, { "championId": 201, "winCount": 0, "gameCount": 0 }] }]) }
            ("GET", p) if p.starts_with("/lol-champion-mastery/v1/") => json!([{ "championId": 205, "championPoints": 412_000 }]),
            ("GET", p) if p.starts_with("/lol-match-history/v1/games/") && !self.ended.is_null() => self.ended.clone(),
            ("GET", p) if p.starts_with("/lol-match-history/v1/game-timelines/") && !self.line.is_null() => self.line.clone(),
            ("GET", "/lol-game-data/assets/v1/summoner-spells.json") if !self.offer.is_null() => self.offer.clone(),
            ("GET", "/lol-perks/v1/pages") => self.pages.iter().map(|p| { let mut p = p.clone(); p["current"] = json!(p["id"] == self.current); p }).collect(),
            ("GET", "/lol-perks/v1/currentpage") => {
                let id = match self.seen { _ if self.before.1.elapsed() < self.lag => self.before.0, Some(t) if t.elapsed() < self.relapse => 1, _ => { self.seen.get_or_insert_with(Instant::now); self.current } };
                self.pages.iter().find(|p| p["id"] == id)?.clone()
            }
            ("POST", "/lol-perks/v1/pages") => {
                if self.refuse || self.pages.len() >= self.places || body["name"].as_str()?.len() > self.longest { return None; }
                let mut page = body;
                page["id"] = json!(self.writes.len() + 10);
                // As League does it: the page is in use at once, whatever was asked.
                self.before = (self.current, Instant::now()); self.seen = None; self.current = page["id"].as_i64()?; self.pages.push(page.clone());
                if self.pages.len() == self.grab + 1 { self.current = 1; }
                page
            }
            ("PUT", "/lol-perks/v1/currentpage") => { let id = body.as_i64()?; if self.refuse || !self.pages.iter().any(|p| p["id"] == id) { return None; } self.before = (self.current, Instant::now()); self.seen = None; self.current = id; json!({}) }
            ("GET", "/lol-perks/v1/inventory") => json!({ "canAddCustomPage": self.pages.len() < self.places }),
            ("DELETE", p) => { let id: i64 = p.rsplit('/').next()?.parse().ok()?; self.pages.retain(|p| p["id"] != id); /* then none is in use */ if self.current == id { self.current = 0; self.bare += 1; } json!({}) }
            ("GET", "/lol-game-settings/v1/game-settings") => self.settings.clone(),
            // The harshest way to take them: whatever is not sent is gone.
            ("PATCH", "/lol-game-settings/v1/game-settings") => { if !self.stubborn { self.settings = body; } json!({}) }
            ("POST", "/lol-game-settings/v1/save") => json!(true),
            // As League does it: with `completed` the champion is yours, and without it you only point at it. Your other cards go to the bench.
            ("PATCH", "/lol-champ-select/v1/session/actions/7") if self.champ == 0 && !self.banning => {
                let champ = body["championId"].as_i64()?;
                if self.asleep {} else if body["completed"] == true { self.champ = champ; self.bench.extend(self.cards.iter().filter(|c| **c != champ)); } else { self.hover = champ; }
                json!({})
            }
            ("POST", p) if p.starts_with("/lol-champ-select/v1/session/bench/swap/") => {
                let champ: i64 = p.rsplit('/').next()?.parse().ok()?;
                if self.quicker == champ { let at = self.bench.iter().position(|c| *c == champ)?; self.bench[at] = 777; }
                let at = self.bench.iter().position(|c| *c == champ)?;
                if !self.asleep { self.bench[at] = std::mem::replace(&mut self.champ, champ); }
                json!({})
            }
            ("PATCH", "/lol-champ-select/v1/session/my-selection") if !self.refuse => { self.spells = [body["spell1Id"].as_i64()?, body["spell2Id"].as_i64()?]; json!({}) }
            ("GET", "/lol-item-sets/v1/item-sets/9/sets") => if self.blank > 0 { self.blank -= 1; json!({ "itemSets": [] }) } else { self.sets.clone() },
            ("PUT", _) => { self.sets = body; json!({}) }
            _ => return None,
        })
    }
    /// The first rune of the page in use, and what it is called.
    fn page(&self) -> (i64, String) { self.pages.iter().find(|p| p["id"] == self.current).map(|p| (p["selectedPerkIds"][0].as_i64().unwrap(), p["name"].as_str().unwrap().into())).unwrap_or_default() }
}

struct Client { world: Mutex<World>, /** what goes over every open websocket. Nothing at all means: hang up */ wire: broadcast::Sender<String> }
impl Client {
    /// Starts it, and tells this program where it is.
    async fn open() -> Arc<Self> {
        let l = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let (port, lock) = (l.local_addr().unwrap().port(), data_dir().join("lockfile"));
        std::fs::write(&lock, format!("LeagueClient:1:{port}:pw:http")).unwrap();
        unsafe { std::env::set_var("PEEL_LOCKFILE", lock); std::env::set_var("PEEL_LIVE", format!("http://127.0.0.1:{port}")); }
        let own = json!({ "id": 1, "name": "Mine", "selectedPerkIds": [8005, 9111, 9104, 8014, 8304, 8345, 5005, 5008, 5001] });
        let c = Arc::new(Self { wire: broadcast::channel(64).0, world: Mutex::new(World { slow: vec![], level: 0, bag: vec![], phase: "None", id: 70, queue: 420, champ: 0, hover: 0, foe: 0, role: "utility", spells: [4, 3], quick: None, offer: Value::Null, deaf: 0, skip: false, pages: vec![own], current: 1, sets: json!({ "itemSets": [{ "title": "My own" }] }), version: Value::Null, writes: vec![],
            owned: vec![], refuse: false, longest: 30, places: 9, grab: 0, bare: 0, lag: Duration::ZERO, before: (1, Instant::now()), relapse: Duration::ZERO, seen: None, blank: 0, banning: false, banned: vec![], bench: vec![], cards: vec![], timer: "BAN_PICK", quicker: 0, asleep: false, kind: "CLASSIC", games: Value::Null, theirs: vec![], told: Default::default(), memory: Duration::ZERO, asked: vec![], settings: json!({ "General": { "WindowMode": 0, "Width": 3840 }, "HUD": { "MinimapScale": 1.5 } }), stubborn: false, ended: Value::Null, line: Value::Null, me: "p4" }) });
        let me = c.clone();
        tokio::spawn(async move { while let Ok((s, _)) = l.accept().await { tokio::spawn(me.clone().serve(s)); } });
        c
    }
    async fn serve(self: Arc<Self>, mut s: TcpStream) -> Option<()> {
        let mut head = [0; 4096];
        let n = s.peek(&mut head).await.ok()?;
        if String::from_utf8_lossy(&head[..n]).to_lowercase().contains("upgrade: websocket") {
            let (mut wire, mut ws) = (self.wire.subscribe(), tokio_tungstenite::accept_async(s).await.ok()?);
            loop { tokio::select! { t = wire.recv() => { let t = t.ok()?; if t.is_empty() { return None; } ws.send(tokio_tungstenite::tungstenite::Message::text(t)).await.ok()?; }, m = ws.next() => { m?.ok()?; } } }
        }
        let mut all = vec![];
        let (head, body) = loop {
            let n = s.read(&mut head).await.ok().filter(|n| *n > 0)?;
            all.extend_from_slice(&head[..n]);
            let text = String::from_utf8_lossy(&all).into_owned();
            let Some((h, b)) = text.split_once("\r\n\r\n") else { continue };
            let size = h.to_lowercase().split("content-length: ").nth(1).and_then(|n| n.lines().next()?.parse().ok()).unwrap_or(0);
            if b.len() >= size { break (h.to_string(), b.to_string()); }
        };
        let wait = self.world.lock().unwrap().slow.iter().find(|s| head.starts_with(&format!("{} ", s.0))).map_or(0, |s| s.1);
        nap(wait).await;
        let mut first = head.split(' ');
        // League tells about every change of the rune page in use, also about one that Peel made.
        let got = { let mut w = self.world.lock().unwrap(); let old = w.current; let got = w.answer(first.next()?, first.next()?, serde_json::from_str(&body).unwrap_or_default()); if w.current != old { self.tell_page(&w); } got };
        let (code, text) = got.map_or((404, "{}".into()), |v| (200, v.to_string()));
        s.write_all(format!("HTTP/1.1 {code} X\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{text}", text.len()).as_bytes()).await.ok()
    }
    /// Something changes in League, and its events tell.
    fn now(&self, f: impl FnOnce(&mut World)) {
        let mut w = self.world.lock().unwrap();
        f(&mut w);
        let tell = |uri: &str, data: Value| { let _ = self.wire.send(json!([8, "x", { "uri": uri, "eventType": "Update", "data": data }]).to_string()); };
        tell("/lol-gameflow/v1/gameflow-phase", json!(w.phase));
        if w.phase == "ChampSelect" { tell("/lol-champ-select/v1/session", w.draft()); }
    }
    /// You pick a rune page in League's own menu, by its first rune. Nothing in the draft changes with it.
    fn pick(&self, rune: i64) {
        let mut w = self.world.lock().unwrap();
        let page = w.pages.iter().find(|p| p["selectedPerkIds"][0] == rune).unwrap().clone();
        w.current = page["id"].as_i64().unwrap();
        self.tell_page(&w);
    }
    fn tell_page(&self, w: &World) { if let Some(p) = w.pages.iter().find(|p| p["id"] == w.current) { let _ = self.wire.send(json!([8, "x", { "uri": "/lol-perks/v1/currentpage", "eventType": "Update", "data": p }]).to_string()); } }
    fn look<T>(&self, f: impl Fn(&World) -> T) -> T { f(&self.world.lock().unwrap()) }
}

/// The engine as in the app, with small game data and numbers for Blitzcrank as a support against Leona (89). It has found the client when this is done.
async fn engine(c: &Client) -> (tauri::App<MockRuntime>, Arc<Engine<MockRuntime>>) { engine_with(c, &[]).await }
/// The same with these items as the build of an answer, by its key.
async fn engine_with(c: &Client, items: &[(&str, &[i64])]) -> (tauri::App<MockRuntime>, Arc<Engine<MockRuntime>>) {
    let page = |p: [i64; 9], games: i64, wins: i64| json!({ "page": { "primary": p[0] / 100 * 100, "sub": 8200, "perks": p }, "games": games, "wins": wins });
    let build = json!({ "Build": { "games": 9000, "rate": 0.52, "runes": page(USUAL, 9000, 4700), "items": [1, 2, 3, 4, 5, 6], "used": {}, "skills": "QEWQQRQEQEREEWW", "spells": [4, 14] } });
    let tiers: serde_json::Map<_, _> = opgg::LANES.iter().enumerate().map(|(i, l)| (l.0.into(), json!([{ "champ": if i == 4 { 89 } else { 300 + i }, "games": 900, "wins": 450, "role": 1.0, "tier": 2 }]))).collect();
    let kept = [("tiers", json!({ "Tiers": tiers })), ("b0UTILITY53", build.clone()), ("b0UTILITY89", { let mut b = build.clone(); b["Build"]["runes"] = page(LEONA, 9000, 4700); b }), ("b153", { let mut b = build; b["Build"]["spells"] = json!([4, 3]); b }), ("lUTILITY53v89", json!({ "Lane": { "counters": [], "runes": [page(LANE, 5000, 3000)], "used": {}, "tip": "" } }))];
    let kept: Vec<_> = kept.into_iter().map(|(k, mut d)| { if let Some(i) = items.iter().find(|i| i.0 == k) { if k.starts_with('l') { d["Lane"]["games"] = json!(300); d["Lane"]["used"] = i.1.iter().map(|i| (i.to_string(), json!(0.6))).collect::<serde_json::Map<_, _>>().into(); } else { d["Build"]["items"] = json!(i.1); } } (k.into(), json!({ "at": now_ms(), "data": d }).to_string()) }).chain([(String::new(), json!({ "patch": "16.24", "since": now_ms() }).to_string())]).collect();
    assert!(store().put_all(opgg::KIND, &kept, true));
    let champ = |(id, name): (i64, &str)| (id, Champ { id, key: name.into(), name: name.into(), tags: vec!["Tank".into()], ..Default::default() });
    let item = |id: i64| (id, Item { id, name: format!("Item {id}"), gold: 3000, maps: vec![11, 12], finished: true, ..Default::default() });
    let app = tauri::test::mock_app();
    let e = Engine::new(app.handle().clone(), Statics { version: "16.24.1".into(), champs: [(53, "Blitzcrank"), (89, "Leona")].map(champ).into(), items: (1..=6).map(item).chain((7..=9).map(|id| (id, Item { tags: vec!["Armor".into()], desc: "80 armor".into(), ..item(id).1 })))
        .chain([(1001, 300), (3047, 1200), (3111, 1250)].map(|(id, gold)| (id, Item { gold, boots: true, finished: gold > 300, ..item(id).1 }))).collect(), runes: [(8351, "Glacial Augment"), (8439, "Aftershock")].map(|(id, n)| (id, Rune { name: n.into(), ..Default::default() })).into(), ..Default::default() });
    e.start();
    until(&e, c, "the client", |s, _| s.phase != "offline").await;
    (app, e)
}
async fn nap(ms: u64) { tokio::time::sleep(Duration::from_millis(ms)).await }
/// Waits for something to happen, and says what was there instead when it does not.
async fn until(e: &Engine<MockRuntime>, c: &Client, what: &str, f: impl Fn(&State, &World) -> bool) {
    for _ in 0..300 { if f(&e.state.lock().unwrap(), &c.world.lock().unwrap()) { return; } nap(50).await; }
    panic!("not seen: {what}\n{}\n{:?}", serde_json::to_string(&*e.state.lock().unwrap()).unwrap(), c.look(|w| (w.writes.clone(), w.page(), w.spells)));
}
/// Whether a rune page looks as if League uses it.
fn marked(s: &State) -> bool { s.select.as_ref().is_some_and(|x| x.rune_on) }
fn runes(s: &State) -> &str { s.select.as_ref().map_or("", |x| &x.rune_state) }
fn all_saved(s: &State, w: &World) -> bool { runes(s) == "saved" && s.select.as_ref().is_some_and(|x| x.spell_state == "set" && x.shop == "saved") && w.page().1.starts_with("Peel: ") && w.spells == [4, 14] && w.sets["itemSets"][0]["title"].as_str().unwrap().starts_with("Peel: ") }
fn yours(s: &State, w: &World) -> bool { runes(s) == "yours" && s.select.as_ref().unwrap().spell_state == "yours" && w.page() == (8005, "Mine".into()) && w.spells == [4, 3] }

#[tokio::test(flavor = "multi_thread")] #[ignore]
async fn reconnect() {
    let c = Client::open().await;
    let (_app, e) = engine(&c).await;
    c.now(|w| { w.phase = "ChampSelect"; w.champ = 53; });
    until(&e, &c, "all set", all_saved).await;
    // Right after a change League may still show the old one, so a change of yours counts from three seconds on.
    nap(3100).await;
    c.now(|w| { w.current = 1; w.spells = [4, 3]; });
    until(&e, &c, "yours", yours).await;
    let hang_up = || { let _ = c.wire.send(String::new()); };
    hang_up();
    until(&e, &c, "offline", |s, _| s.phase == "offline").await;
    until(&e, &c, "back", |s, _| s.phase == "select" && s.select.as_ref().is_some_and(|x| x.shop == "saved")).await;
    nap(1000).await;
    until(&e, &c, "still yours", yours).await;
    // Peel itself restarts in the middle of it.
    let (_app2, new) = engine(&c).await;
    until(&new, &c, "yours after a restart too", yours).await;
    nap(1000).await;
    assert_eq!(c.look(|w| (w.page().0, w.spells)), (8005, [4, 3]));
    drop(_app2);
    new.settings.write().unwrap().auto_runes = false; new.settings.write().unwrap().spells = false; new.settings.write().unwrap().item_sets = false;
    // A picture from the last time is there without a connection, also an old one.
    let ward = std::fs::read(format!("{}/tests/hud/3340.png", env!("CARGO_MANIFEST_DIR"))).unwrap();
    for (name, days) in [("item/3340.png", 1), ("item/3363.png", 60)] {
        assert!(store().put_picture(name, now_ms() - days * 86_400_000, &ward));
        until(&e, &c, name, |_, _| e.icon(name.into()).is_some()).await;
    }
    // A dodge, and the next champion select.
    c.now(|w| w.phase = "Lobby");
    until(&e, &c, "dodged", |s, _| s.phase == "idle" && s.select.is_none()).await;
    c.now(|w| { w.phase = "ChampSelect"; w.id += 1; });
    until(&e, &c, "all set again", all_saved).await;
    // Without a number nobody can tell, so that counts as a new one.
    c.now(|w| { w.id = 0; w.current = 1; });
    nap(300).await;
    hang_up();
    until(&e, &c, "offline", |s, _| s.phase == "offline").await;
    until(&e, &c, "the runes once more, but whose spells these are nobody knows", |s, w| runes(s) == "saved" && w.page().1.starts_with("Peel: ") && joined(s)).await;
}

/// Peel found a champion select that was already running.
fn joined(s: &State) -> bool { s.select.as_ref().is_some_and(|x| x.spell_state == "joined") }
fn note(s: &State) -> Option<([i64; 2], bool)> { s.select.as_ref()?.spell_note.as_ref().map(|n| (n.spells, n.moved)) }

fn state(s: &State) -> &str { s.select.as_ref().map_or("", |x| &x.spell_state) }
fn wrote(c: &Client) -> usize { c.look(|w| w.writes.iter().filter(|x| x.contains("my-selection")).count()) }
/// You change something in Settings.
fn set(e: &Arc<Engine<MockRuntime>>, f: impl FnOnce(&mut peel_lib::engine::Settings)) { let old = e.settings.read().unwrap().clone(); f(&mut e.settings.write().unwrap()); e.settings_changed(&old); }

/// Champion select has just opened, and Peel still waits for a slow client when you pick others.
#[tokio::test(flavor = "multi_thread")] #[ignore]
async fn first() {
    let c = Client::open().await;
    let (_app, e) = engine(&c).await;
    c.now(|w| { w.slow = vec![("GET /lol-gameflow/v1/session", 2000)]; w.phase = "ChampSelect"; w.champ = 53; });
    nap(1000).await;
    c.now(|w| w.spells = [6, 3]);
    until(&e, &c, "yours", |s, _| state(s) == "yours").await;
    nap(300).await;
    assert_eq!((wrote(&c), c.look(|w| w.spells)), (0, [6, 3]));
}

/// The computer restarts in the middle of it. League comes back with "None", and only then with the same champion select.
#[tokio::test(flavor = "multi_thread")] #[ignore]
async fn crash() {
    let c = Client::open().await;
    let (_app, e) = engine(&c).await;
    c.now(|w| { w.phase = "ChampSelect"; w.champ = 53; });
    until(&e, &c, "written", |_, w| w.spells == [4, 14]).await;
    c.now(|_| {});
    until(&e, &c, "the note", |s, _| note(s).is_some()).await;
    c.now(|w| w.spells = [6, 4]);
    until(&e, &c, "yours", |s, _| state(s) == "yours").await;
    set(&e, |s| (s.spells, s.auto_runes, s.item_sets) = (false, false, false));
    c.now(|w| w.phase = "None");
    until(&e, &c, "gone", |s, _| s.phase == "idle").await;
    let (_app2, new) = engine(&c).await;
    until(&new, &c, "nothing yet", |s, _| s.phase == "idle").await;
    let n = wrote(&c);
    c.now(|w| w.phase = "ChampSelect");
    until(&new, &c, "still yours", |s, _| state(s) == "yours").await;
    nap(300).await;
    assert_eq!((wrote(&c), c.look(|w| w.spells)), (n, [6, 4]));
}

/// League takes more than three seconds for a switch. What it told before that is still waiting then, and is no choice of yours.
#[tokio::test(flavor = "multi_thread")] #[ignore]
async fn slowly() {
    let c = Client::open().await;
    let (_app, e) = engine(&c).await;
    c.now(|w| { w.phase = "ChampSelect"; w.spells = [4, 14]; });
    until(&e, &c, "nothing to do yet", |s, _| state(s) == "set").await;
    c.now(|w| w.slow = vec![("GET /lol-champ-select/v1/session", 1700), ("PATCH /lol-champ-select/v1/session/my-selection", 1700)]);
    set(&e, |s| s.flash = "right".into());
    for i in 0..5 { nap(500).await; c.now(|w| w.foe = if i % 2 == 0 { 89 } else { 0 }); }
    until(&e, &c, "written", |_, w| w.spells == [14, 4]).await;
    c.now(|w| w.slow = vec![]);
    until(&e, &c, "the note", |s, _| note(s) == Some(([14, 4], true))).await;
    assert_eq!(state(&e.state.lock().unwrap()), "set");
}

/// You see the note and put your old ones back at once. When you leave them, the note goes after ten seconds.
#[tokio::test(flavor = "multi_thread")] #[ignore]
async fn revert() {
    let c = Client::open().await;
    let (_app, e) = engine(&c).await;
    for back in [true, false] {
        c.now(|w| { w.phase = "ChampSelect"; w.id += 1; (w.champ, w.spells) = (53, [4, 3]); });
        until(&e, &c, "written", |_, w| w.spells == [4, 14]).await;
        c.now(|_| {});
        until(&e, &c, "the note", |s, _| note(s).is_some()).await;
        let at = Instant::now();
        if back { c.now(|w| w.spells = [4, 3]); }
        until(&e, &c, "no note", |s, _| note(s).is_none()).await;
        assert!(if back { at.elapsed().as_secs() < 2 } else { (9..12).contains(&at.elapsed().as_secs()) }, "{:?}", at.elapsed());
        assert_eq!(state(&e.state.lock().unwrap()), if back { "yours" } else { "set" });
        c.now(|w| w.phase = "Lobby");
        until(&e, &c, "left", |s, _| s.phase == "idle").await;
    }
}

/// Setting them is off for a while. You try others and then take the very ones Peel had set, so these are yours now.
#[tokio::test(flavor = "multi_thread")] #[ignore]
async fn away() {
    let c = Client::open().await;
    let (_app, e) = engine(&c).await;
    c.now(|w| { (w.queue, w.kind, w.role) = (450, "ARAM", ""); w.phase = "ChampSelect"; w.champ = 53; w.spells = [4, 14]; });
    until(&e, &c, "written", |_, w| w.spells == [4, 3]).await;
    set(&e, |s| s.spells = false);
    c.now(|_| {});
    until(&e, &c, "the note, as it was switched before that", |s, _| note(s).is_some()).await;
    c.now(|w| w.spells = [6, 4]);
    until(&e, &c, "no note any more", |s, _| note(s).is_none() && state(s) == "yours").await;
    c.now(|w| w.spells = [4, 3]);
    set(&e, |s| s.spells = true);
    let n = wrote(&c);
    c.now(|w| w.champ = 89);
    until(&e, &c, "the next champion", |s, _| s.select.as_ref().is_some_and(|x| x.champ == 89)).await;
    nap(1000).await;
    assert_eq!((wrote(&c), c.look(|w| w.spells)), (n, [4, 3]));
}

/// Peel came too late, or you picked others, or setting them is off: a click on Peel's own puts them in all the same.
#[tokio::test(flavor = "multi_thread")] #[ignore]
async fn press() {
    let c = Client::open().await;
    c.now(|w| { w.phase = "ChampSelect"; w.champ = 53; w.spells = [6, 3]; });
    let (_app, e) = engine(&c).await;
    let best = |s: &State| s.select.as_ref().and_then(|x| x.best_spells);
    until(&e, &c, "left alone, with ours beside them", |s, _| joined(s) && best(s) == Some([14, 4])).await;
    e.choose_spells(89).await;
    assert_eq!(wrote(&c), 0, "that was for another champion");
    e.choose_spells(53).await;
    until(&e, &c, "clicked", |s, w| state(s) == "set" && w.spells == [14, 4]).await;
    // From here on they are Peel's again, so it may move Flash.
    c.now(|_| {});
    until(&e, &c, "shown by League", |s, _| note(s).is_some()).await;
    set(&e, |s| s.flash = "left".into());
    until(&e, &c, "looked after again", |_, w| w.spells == [4, 14]).await;
    c.now(|_| {});
    // You pick others, and then want ours after all. Kept too, or they would be yours again after a restart.
    let yours = |s: &State, _: &World| state(s) == "yours" && best(s) == Some([4, 14]);
    c.now(|w| w.spells = [6, 3]);
    until(&e, &c, "yours", yours).await;
    assert_eq!(store().get::<Value>("draft", "").unwrap()["spells"], true);
    e.choose_spells(53).await;
    until(&e, &c, "clicked again", |s, w| state(s) == "set" && w.spells == [4, 14]).await;
    assert_eq!(store().get::<Value>("draft", "").unwrap()["spells"], false);
    c.now(|_| {});
    // Clicking what is there already counts too, or it would be yours again after a restart.
    c.now(|w| w.spells = [6, 3]);
    until(&e, &c, "yours once more", yours).await;
    c.now(|w| w.spells = [4, 14]);
    until(&e, &c, "the very same ones, but yours", |s, _| state(s) == "yours" && s.select.as_ref().unwrap().spells == [4, 14]).await;
    let n = wrote(&c);
    e.choose_spells(53).await;
    until(&e, &c, "ours without a change", |s, _| state(s) == "set").await;
    let kept = store().get::<Value>("draft", "").unwrap();
    assert_eq!((wrote(&c), &kept["spells"], &kept["set"]), (n, &json!(false), &json!([4, 14])));
    // Peel may not set them by itself, but you can.
    set(&e, |s| s.spells = false);
    c.now(|w| w.spells = [6, 3]);
    until(&e, &c, "yours with the setting off", yours).await;
    e.choose_spells(53).await;
    until(&e, &c, "clicked with the setting off", |s, w| state(s) == "set" && w.spells == [4, 14]).await;
    c.now(|_| {});
    until(&e, &c, "shown by League, with the note", |s, _| note(s).is_some()).await;
    // League says no, and you hear about it.
    c.now(|w| { w.spells = [6, 3]; w.refuse = true; });
    until(&e, &c, "yours before the refusal", yours).await;
    e.choose_spells(53).await;
    until(&e, &c, "refused", |s, w| state(s).starts_with("League didn’t accept") && w.spells == [6, 3]).await;
    c.now(|w| w.refuse = false);
    // League filled one in itself, so there is nothing to choose.
    c.now(|w| w.spells = [4, 55]);
    until(&e, &c, "nothing to click", |s, _| s.select.is_some() && best(s).is_none()).await;
    c.now(|w| w.spells = [6, 3]);
    until(&e, &c, "there again", |s, _| best(s).is_some()).await;
    let n = wrote(&c);
    c.now(|w| w.phase = "GameStart");
    until(&e, &c, "loading", |s, _| s.phase == "loading").await;
    e.choose_spells(53).await;
    assert!(wrote(&c) == n && state(&e.state.lock().unwrap()).starts_with("Champion select is over"));
}

/// The build comes with the numbers of all lanes together. In the tier list Leona is in yours, and Blitzcrank isn't.
#[tokio::test(flavor = "multi_thread")] #[ignore]
async fn numbers() {
    let c = Client::open().await;
    let (_app, e) = engine(&c).await;
    let about = |s: &State| s.select.as_ref().and_then(|x| x.about.as_ref()).map(|a| (a.champ, a.rate, a.games, a.rank, a.of));
    c.now(|w| { w.phase = "ChampSelect"; w.champ = 89; });
    until(&e, &c, "Leona in your lane", |s, _| about(s) == Some((89, 0.5, 900, 1, 1))).await;
    c.now(|w| w.champ = 53);
    until(&e, &c, "too rare there for a number", |s, _| about(s) == Some((53, 0.0, 0, 0, 0))).await;
    c.now(|w| w.phase = "Lobby");
    until(&e, &c, "left", |s, _| s.phase == "idle" && s.select.is_none()).await;
    c.now(|w| { (w.queue, w.kind, w.role) = (450, "ARAM", ""); w.id += 1; w.phase = "ChampSelect"; });
    until(&e, &c, "ARAM has no lanes", |s, _| about(s).is_some_and(|a| (a.0, a.1, a.2) == (53, 0.52, 9000))).await;
}

/// You hear of every switch, and what you chose yourself is never overwritten.
#[tokio::test(flavor = "multi_thread")] #[ignore]
async fn hands() {
    let c = Client::open().await;
    // Peel is opened in the middle of it, so these two can be your choice.
    c.now(|w| { w.phase = "ChampSelect"; w.champ = 53; w.spells = [6, 3]; });
    let (_app, e) = engine(&c).await;
    until(&e, &c, "left alone", |s, w| joined(s) && runes(s) == "saved" && w.spells == [6, 3]).await;
    c.now(|w| w.champ = 89);
    nap(700).await;
    assert!(wrote(&c) == 0 && note(&e.state.lock().unwrap()).is_none());
    let next = async |e: &Engine<MockRuntime>, champ: i64, has: [i64; 2]| {
        c.now(|w| w.phase = "Lobby");
        until(e, &c, "left", |s, _| s.phase == "idle" && s.select.is_none()).await;
        c.now(|w| { w.phase = "ChampSelect"; w.id += 1; (w.champ, w.spells) = (champ, has); w.writes.clear(); });
    };
    // Switched, and both windows say so once League shows them.
    next(&e, 53, [4, 3]).await;
    until(&e, &c, "written", |_, w| w.spells == [4, 14]).await;
    nap(300).await;
    assert_eq!(note(&e.state.lock().unwrap()), None, "League hasn't shown them yet");
    c.now(|_| {});
    until(&e, &c, "the note", |s, _| note(s) == Some(([4, 14], false))).await;
    c.now(|_| {});
    nap(300).await;
    assert!(note(&e.state.lock().unwrap()).is_some(), "it stays while the draft goes on");
    // Peel restarts: those are still its own, so it may move Flash, and says that nothing else changed.
    // The old one goes on in the background, and two of them would take each other's spells for yours.
    { let mut s = e.settings.write().unwrap(); (s.spells, s.auto_runes, s.item_sets) = (false, false, false); }
    let (_app2, new) = engine(&c).await;
    until(&new, &c, "still ours", |s, _| s.select.as_ref().is_some_and(|x| x.spell_state == "set") && note(s).is_none()).await;
    let old = new.settings.read().unwrap().clone();
    new.settings.write().unwrap().flash = "right".into();
    new.settings_changed(&old);
    until(&new, &c, "Flash on the other key", |_, w| w.spells == [14, 4]).await;
    c.now(|_| {});
    until(&new, &c, "only moved", |s, _| note(s) == Some(([14, 4], true))).await;
    // Changed by you: the note goes at once.
    c.now(|w| w.spells = [6, 4]);
    until(&new, &c, "yours", |s, _| s.select.as_ref().unwrap().spell_state == "yours" && note(s).is_none()).await;
    // Nothing to switch, nothing to say.
    next(&new, 53, [14, 4]).await;
    until(&new, &c, "already right", |s, _| s.select.as_ref().is_some_and(|x| x.spell_state == "set")).await;
    nap(300).await;
    assert!(wrote(&c) == 0 && note(&new.state.lock().unwrap()).is_none());
    // You click in the very moment in which Peel is about to write.
    next(&new, 0, [6, 3]).await;
    until(&new, &c, "ours for the lane", |_, w| w.spells == [14, 4]).await;
    c.now(|_| {});
    until(&new, &c, "known", |s, _| note(s).is_some()).await;
    let n = wrote(&c);
    let old = new.settings.read().unwrap().clone();
    c.now(|w| { w.champ = 53; w.quick = Some([3, 6]); });
    new.settings.write().unwrap().flash = "left".into();
    new.settings_changed(&old);
    until(&new, &c, "yours, though no event told", |s, w| s.select.as_ref().unwrap().spell_state == "yours" && w.spells == [3, 6]).await;
    nap(500).await;
    assert_eq!((wrote(&c), c.look(|w| w.spells)), (n, [3, 6]));
}

#[tokio::test(flavor = "multi_thread")] #[ignore]
async fn refused() {
    let c = Client::open().await;
    let (_app, e) = engine(&c).await;
    c.now(|w| { w.phase = "ChampSelect"; w.champ = 53; w.foe = 89; });
    until(&e, &c, "all set, for this lane", |s, w| all_saved(s, w) && w.page().0 == LANE[0]).await;
    c.now(|w| w.refuse = true);
    e.choose_rune(1).await;
    assert_eq!(runes(&e.state.lock().unwrap()), "League didn’t accept the rune page (404)");
    assert!(!marked(&e.state.lock().unwrap()), "a refused page isn't in use");
    nap(1500).await;
    c.now(|w| w.refuse = false);
    nap(1000).await;
    assert_ne!(runes(&e.state.lock().unwrap()), "yours", "League refused, nobody changed it");
    e.choose_rune(1).await;
    until(&e, &c, "taken now", |s, w| all_saved(s, w) && w.page().0 == USUAL[0]).await;
    c.now(|w| w.phase = "GameStart");
    until(&e, &c, "loading", |s, _| s.phase == "loading").await;
    e.choose_rune(0).await;
    assert!(runes(&e.state.lock().unwrap()).starts_with("Champion select is over") && c.look(|w| w.page().0) == USUAL[0]);
}

/// The names of all rune pages in League, yours first.
fn names(w: &World) -> Vec<&str> { w.pages.iter().map(|p| p["name"].as_str().unwrap()).collect() }
/// This page is in use, in League and in the app.
fn uses(s: &State, w: &World, rune: i64) -> bool { runes(s) == "saved" && marked(s) && w.page().0 == rune && s.select.as_ref().is_some_and(|x| x.runes[x.rune].page.perks[0] == rune) }

#[tokio::test(flavor = "multi_thread")] #[ignore]
async fn menu() {
    let c = Client::open().await;
    // From when the app was called Riftwise, also from before its pages had names of their own. The runes are the very ones we want, but not under that name.
    c.now(|w| { w.pages.push(json!({ "id": 2, "name": "Riftwise", "selectedPerkIds": USUAL })); w.pages.push(json!({ "id": 3, "name": "Riftwise: Aftershock", "selectedPerkIds": LANE })); w.current = 3; });
    let (_app, e) = engine(&c).await;
    c.now(|w| { w.phase = "ChampSelect"; w.champ = 53; w.foe = 89; });
    let both = ["Mine", "Peel: Aftershock", "Peel: Glacial Augment"];
    until(&e, &c, "both pages, the best one in use", |s, w| all_saved(s, w) && uses(s, w, LANE[0]) && names(w) == both).await;
    let since = |n: usize| c.look(|w| w.writes[n..].to_vec());
    let n = since(0).len();
    e.choose_rune(1).await;
    assert!(uses(&e.state.lock().unwrap(), &c.world.lock().unwrap(), USUAL[0]));
    assert_eq!(since(n), ["PUT /lol-perks/v1/currentpage"], "a switch writes no page");
    // In League's own menu, right after that. The app goes along, and nothing puts it back.
    c.pick(LANE[0]);
    until(&e, &c, "the app goes along", |s, w| uses(s, w, LANE[0])).await;
    c.pick(USUAL[0]);
    until(&e, &c, "and back, though it is not the best one", |s, w| uses(s, w, USUAL[0])).await;
    c.now(|_| {});
    nap(500).await;
    assert!(uses(&e.state.lock().unwrap(), &c.world.lock().unwrap(), USUAL[0]) && since(n).len() == 1);
    // A page of your own is your decision, until you pick one of ours again.
    c.pick(8005);
    until(&e, &c, "yours", |s, _| runes(s) == "yours").await;
    c.pick(LANE[0]);
    until(&e, &c, "ours again", |s, w| uses(s, w, LANE[0])).await;
    c.pick(USUAL[0]);
    until(&e, &c, "the other one", |s, w| uses(s, w, USUAL[0])).await;
    assert_eq!(since(n).len(), 1);
    // Another champion gets its own pages in their place, and starts on its best one. The old ones go only then, or no page would be in use for a moment.
    let n = since(0).len();
    c.now(|w| { w.champ = 89; w.foe = 0; });
    until(&e, &c, "Leona's page", |s, w| uses(s, w, LEONA[0]) && names(w) == ["Mine", "Peel: Aftershock"] && w.pages[1]["selectedPerkIds"] == json!(LEONA)).await;
    assert!(since(n).iter().find(|w| w.contains("/lol-perks/")).unwrap().starts_with("POST"));
    // Back on the first one, and there the page you picked still counts. Going back and forth in between leaves nothing half done.
    for champ in [53, 89] { c.now(|w| w.champ = champ); nap(20).await; }
    c.now(|w| { w.champ = 53; w.foe = 89; });
    // Leona's page has the same name as the one for this lane, so go by its runes.
    until(&e, &c, "the one you picked", |s, w| uses(s, w, USUAL[0]) && names(w).len() == 3 && w.pages.iter().any(|p| p["selectedPerkIds"] == json!(LANE))).await;
    let (n, both) = (since(0).len(), ["Mine", "Peel: Glacial Augment", "Peel: Aftershock"]);
    // The next champion select starts on the best one, and the pages are still there.
    let again = |c: &Client| { c.now(|w| w.phase = "Lobby"); };
    again(&c);
    until(&e, &c, "dodged", |s, _| s.phase == "idle").await;
    c.now(|w| { w.phase = "ChampSelect"; w.id += 1; });
    until(&e, &c, "the best one by itself", |s, w| all_saved(s, w) && uses(s, w, LANE[0])).await;
    assert!(!since(n).iter().any(|w| w.contains("/pages")) && c.look(|w| names(w) == both), "{:?}", since(n));
    // Turned off, nothing is written until you click one. Then the app still goes along with League.
    again(&c);
    until(&e, &c, "dodged again", |s, _| s.phase == "idle").await;
    e.settings.write().unwrap().auto_runes = false;
    c.now(|w| { w.phase = "ChampSelect"; w.id += 1; w.current = 1; w.pages.truncate(1); });
    until(&e, &c, "off", |s, _| runes(s) == "off" && s.select.as_ref().is_some_and(|x| x.runes.len() == 2)).await;
    nap(500).await;
    assert_eq!(c.look(|w| w.page().0), 8005);
    assert!(!marked(&e.state.lock().unwrap()), "none of ours is in use, so none looks like it");
    e.choose_rune(1).await;
    until(&e, &c, "clicked", |s, w| uses(s, w, USUAL[0]) && names(w).len() == 3).await;
    c.pick(LANE[0]);
    until(&e, &c, "still goes along", |s, w| uses(s, w, LANE[0])).await;
    c.pick(USUAL[0]);
    until(&e, &c, "and back", |s, w| uses(s, w, USUAL[0])).await;
    // The next game on the same champion: the page from before is still in use, so it is marked, and nothing is written.
    again(&c);
    until(&e, &c, "dodged once more", |s, _| s.phase == "idle").await;
    let n = c.look(|w| w.writes.len());
    c.now(|w| { w.phase = "ChampSelect"; w.id += 1; });
    until(&e, &c, "still in use", |s, w| uses(s, w, USUAL[0])).await;
    c.look(|w| assert!(!w.writes[n..].iter().any(|w| w.contains("/lol-perks/")), "{:?}", &w.writes[n..]));
    // Then you take one of your own.
    c.pick(8005);
    until(&e, &c, "your own", |s, _| runes(s) == "yours" && !marked(s)).await;
}

#[tokio::test(flavor = "multi_thread")] #[ignore]
async fn room() {
    let c = Client::open().await;
    // Three pages and room for two: the one to use is always there, and yours stays.
    c.now(|w| w.places = 3);
    let l = lcu::Lcu::new(lcu::find_lock().unwrap());
    let three = [1, 2, 3].map(|k| (format!("Peel: {k}"), opgg::RunePage { primary: 8000, sub: 8100, perks: vec![k, 11, 12, 13, 14, 15, 16, 17, 18] }));
    for (at, there) in [(0, ["Mine", "Peel: 1", "Peel: 2"]), (2, ["Mine", "Peel: 1", "Peel: 3"]), (1, ["Mine", "Peel: 1", "Peel: 2"])] {
        let id = l.use_runes(&three, at).await.unwrap();
        assert_eq!(l.add_runes(&three, at, id, || true).await, (2, true));
        c.look(|w| assert!(names(w) == there && w.page().0 == at as i64 + 1, "{at}: {:?} {:?}", names(w), w.page()));
    }
    // A refused one doesn't stop the next, and after a swap none is added any more.
    c.now(|w| { w.places = 9; w.pages.truncate(1); w.longest = 7; });
    let mut odd = three.clone();
    odd[1].0 += "-too-long";
    let id = l.use_runes(&odd, 0).await.unwrap();
    assert_eq!(l.add_runes(&odd, 0, id, || false).await, (1, false));
    assert_eq!(l.add_runes(&odd, 0, id, || true).await, (2, false));
    c.look(|w| assert!(names(w) == ["Mine", "Peel: 1", "Peel: 3"] && w.page().0 == 1));
    c.now(|w| { w.places = 2; w.longest = 16; w.pages.truncate(1); w.current = 1; });
    let (_app, e) = engine(&c).await;
    c.now(|w| { w.phase = "ChampSelect"; w.champ = 53; w.foe = 89; });
    until(&e, &c, "the best one", |s, w| runes(s).contains("room for 1 of these 2") && w.page() == (LANE[0], "Peel: Aftershock".into())).await;
    e.choose_rune(1).await;
    assert!(runes(&e.state.lock().unwrap()).contains("room for 1 of these 2"));
    assert!(c.look(|w| w.page().0 == USUAL[0] && names(w) == ["Mine", "Peel: Glacial"]), "it takes the place of ours, and a refused name gets shorter");
    // Three places, one of them yours. After a swap the page in use goes last, so you are never without one.
    c.now(|w| w.places = 3);
    e.choose_rune(1).await;
    until(&e, &c, "both fit now", |s, w| uses(s, w, USUAL[0]) && names(w).len() == 3).await;
    let bare = c.look(|w| w.bare);
    c.now(|w| { w.champ = 89; w.foe = 0; });
    until(&e, &c, "Leona's page", |s, w| uses(s, w, LEONA[0]) && names(w) == ["Mine", "Peel: Aftershock"]).await;
    assert_eq!(c.look(|w| w.bare), bare);
    c.now(|w| { w.champ = 53; w.foe = 89; });
    until(&e, &c, "both again", |s, w| uses(s, w, USUAL[0]) && names(w).len() == 3).await;
    // No place at all.
    c.now(|w| { w.places = 1; w.pages.truncate(1); w.current = 1; });
    e.choose_rune(0).await;
    assert!(runes(&e.state.lock().unwrap()).starts_with("You have no free rune page") && c.look(|w| names(w) == ["Mine"]));
}

#[tokio::test(flavor = "multi_thread")] #[ignore]
async fn slow() {
    let c = Client::open().await;
    c.now(|w| w.lag = Duration::from_millis(900));
    let (_app, e) = engine(&c).await;
    c.now(|w| { w.phase = "ChampSelect"; w.champ = 53; });
    until(&e, &c, "the usual page", |_, w| w.page().0 == USUAL[0]).await;
    c.now(|w| w.foe = 89);
    until(&e, &c, "a better one for this lane", |s, w| all_saved(s, w) && w.page().0 == LANE[0]).await;
    // Creating the second page put that one in use, and League said so late.
    nap(3300).await;
    assert!(uses(&e.state.lock().unwrap(), &c.world.lock().unwrap(), LANE[0]));
    // The old page comes back for a moment, after League had already shown the new one.
    c.now(|w| w.relapse = Duration::from_millis(1500));
    e.choose_rune(1).await;
    for _ in 0..4 { nap(300).await; c.now(|_| {}); }
    nap(2500).await;
    assert!(uses(&e.state.lock().unwrap(), &c.world.lock().unwrap(), USUAL[0]));
}

#[tokio::test(flavor = "multi_thread")] #[ignore]
async fn edited() {
    let c = Client::open().await;
    let (_app, e) = engine(&c).await;
    c.now(|w| { w.phase = "ChampSelect"; w.champ = 53; w.foe = 89; });
    until(&e, &c, "both", |s, w| all_saved(s, w) && uses(s, w, LANE[0]) && names(w).len() == 3).await;
    nap(3100).await;
    let mine = |w: &World| w.pages[1]["selectedPerkIds"][3] == 8451;
    c.now(|w| w.pages[1]["selectedPerkIds"][3] = json!(8451));
    until(&e, &c, "yours", |s, _| runes(s) == "yours").await;
    c.now(|_| {});
    nap(500).await;
    assert!(runes(&e.state.lock().unwrap()) == "yours" && c.look(mine), "your change stays");
    // Peel restarts, and you pick another one of ours in League.
    let (_app2, new) = engine(&c).await;
    until(&new, &c, "yours after a restart", |s, _| runes(s) == "yours").await;
    drop(_app); drop(e);
    c.pick(USUAL[0]);
    until(&new, &c, "goes along after a restart", |s, w| uses(s, w, USUAL[0])).await;
    new.choose_rune(0).await;
    until(&new, &c, "ours is back once you click it", |s, w| uses(s, w, LANE[0]) && names(w).len() == 3 && !w.pages.iter().any(|p| p["selectedPerkIds"][3] == 8451)).await;
}

#[tokio::test(flavor = "multi_thread")] #[ignore]
async fn grab() {
    let c = Client::open().await;
    c.now(|w| w.grab = 2);
    let (_app, e) = engine(&c).await;
    c.now(|w| { w.phase = "ChampSelect"; w.champ = 53; w.foe = 89; });
    until(&e, &c, "your own page, picked while ours were being written", |s, w| runes(s) == "yours" && w.page() == (8005, "Mine".into()) && names(w).len() == 3).await;
}

#[tokio::test(flavor = "multi_thread")] #[ignore]
async fn once() {
    let c = Client::open().await;
    c.now(|w| w.refuse = true);
    let (_app, e) = engine(&c).await;
    c.now(|w| { w.phase = "ChampSelect"; w.champ = 53; w.foe = 89; });
    until(&e, &c, "the refusal", |s, _| runes(s).contains("accept the rune page")).await;
    let tried = || c.look(|w| w.writes.iter().filter(|w| w.contains("/lol-perks/")).count());
    let n = tried();
    c.now(|w| w.refuse = false);
    for _ in 0..4 { nap(200).await; c.now(|_| {}); }
    nap(300).await;
    assert!(tried() == n && runes(&e.state.lock().unwrap()).contains("accept the rune page") && c.look(|w| w.page().0) == 8005);
    e.choose_rune(0).await;
    until(&e, &c, "taken once you click it", |s, w| uses(s, w, LANE[0]) && names(w).len() == 3).await;
}

#[tokio::test(flavor = "multi_thread")] #[ignore]
async fn classic() {
    let c = Client::open().await;
    // Under the name of the normal mode: the queue has to be enough.
    c.now(|w| w.queue = 4300);
    let (_app, e) = engine(&c).await;
    c.now(|w| { w.phase = "ChampSelect"; w.foe = 89; });
    until(&e, &c, "a draft", |s, _| s.phase == "select" && s.mode == "classic" && s.select.is_some()).await;
    c.now(|w| w.champ = 53);
    until(&e, &c, "locked in", |s, _| s.select.as_ref().is_some_and(|x| x.champ == 53)).await;
    nap(2500).await;
    { let s = e.state.lock().unwrap(); let x = s.select.as_ref().unwrap(); assert!(x.runes.is_empty() && x.ways.is_empty() && x.picks.is_empty() && x.bans.is_empty() && x.team_bans.is_empty() && x.about.is_none() && !x.waiting, "{x:?}"); }
    c.now(|w| { w.phase = "GameStart"; w.id += 1; });
    until(&e, &c, "both teams", |s, _| s.lobby.as_ref().is_some_and(|l| l.people.len() == 10)).await;
    assert_eq!(c.look(|w| w.writes.clone()), Vec::<String>::new());
}

/// The loading screen says in each mode what counts there.
#[tokio::test(flavor = "multi_thread")] #[ignore]
async fn modes() {
    let c = Client::open().await;
    let game = |id: i64, queue: i64, mode: &str| json!({ "gameId": id, "queueId": queue, "gameMode": mode, "gameDuration": 1200, "participants": [{ "championId": 205, "stats": { "win": id % 2 == 0, "subteamPlacement": 1 + id % 6, "deaths": 5, "totalDamageDealtToChampions": 20_000, "magicDamageDealtToChampions": 19_000, "physicalDamageDealtToChampions": 1_000, "totalDamageTaken": 20_000 } }] });
    // Every seventh of their games is Mayhem: two in the first twenty, and eight in sixty. None is Arena until number 41.
    peel_lib::engine::MEMORY.store(1500, std::sync::atomic::Ordering::SeqCst);
    c.now(|w| w.memory = Duration::from_millis(1200));
    c.now(|w| { w.theirs = (1..=60).map(|i| if i % 7 == 0 { game(i, 2400, "KIWI") } else if i > 40 { game(i, 1750, "CHERRY") } else { game(i, 420, "CLASSIC") }).collect(); (w.queue, w.kind) = (2400, "KIWI"); });
    let (_app, e) = engine(&c).await;
    let play = |phase: &'static str| c.now(|w| { w.phase = phase; w.id += 1; w.asked.clear(); });
    let ready = |s: &State, n: usize| s.lobby.as_ref().is_some_and(|l| l.people.len() == n && l.people.iter().all(|p| p.waiting == 0));
    play("GameStart");
    until(&e, &c, "everyone in Mayhem", |s, _| s.mode == "mayhem" && ready(s, 10)).await;
    let foe = |e: &Engine<MockRuntime>| e.state.lock().unwrap().lobby.as_ref().unwrap().people.iter().find(|p| p.champ == 205).unwrap().clone();
    let p = foe(&e);
    assert_eq!((p.role.as_str(), p.recent, p.alike, p.ranked, p.points), ("", Some([10, 20]), false, false, Some(412_000)), "no lanes, and all modes together as long as there are only two: {p:?}");
    { let s = e.state.lock().unwrap(); let t = &s.lobby.as_ref().unwrap().teams; assert!(t.len() == 2 && t[0].ours && !t[1].ours && t.iter().all(|t| !t.tip.is_empty()), "{t:?}"); }
    let learned = store().all::<std::collections::HashMap<i64, peel_lib::damage::Hits>>(peel_lib::damage::KIND);
    assert!(learned.iter().any(|(m, of)| m == "mayhem" && of.keys().eq([&205]) && of[&205].kinds[1] > of[&205].kinds[0]), "their games taught it what this champion does: {learned:?}");
    let hits = || { store().all::<std::collections::HashMap<i64, peel_lib::damage::Hits>>(peel_lib::damage::KIND).into_iter().find(|m| m.0 == "mayhem").map_or(0.0, |m| m.1[&205].games) };
    assert_eq!(hits(), 10.0, "two games of each of the five enemies");
    c.now(|w| { assert!(!w.asked.iter().any(|a| a.starts_with("p5") && a != "p5 20" || a.ends_with("ranked")), "quick at first, and no ranked records: {:?}", w.asked); w.phase = "InProgress"; });
    until(&e, &c, "further back during the game", |s, _| s.phase == "game" && s.lobby.as_ref().is_some_and(|l| l.people.iter().filter(|p| !p.me).all(|p| p.recent == Some([4, 8]) && p.alike && p.waiting == 0))).await;
    c.look(|w| assert!(w.asked.iter().filter(|a| a.starts_with("p5")).eq(["p5 20", "p5 60"]), "one more look, and no third: {:?}", w.asked));
    until(&e, &c, "what the older ones taught", |_, _| hits() == 40.0).await;

    c.now(|w| w.phase = "None");
    until(&e, &c, "no game", |s, _| s.phase == "idle" && s.lobby.is_none()).await;
    c.now(|w| (w.queue, w.kind) = (1750, "CHERRY"));
    play("GameStart");
    until(&e, &c, "everyone in Arena", |s, _| s.mode == "arena" && ready(s, 18) && s.lobby.as_ref().unwrap().teams.is_empty()).await;
    { let s = e.state.lock().unwrap(); let l = s.lobby.as_ref().unwrap(); assert_eq!(l.people.iter().filter(|p| p.ours).map(|p| (p.champ, p.me)).collect::<Vec<_>>(), [(53, true), (217, false)]); }
    let p = foe(&e);
    assert_eq!((p.role.as_str(), p.recent, p.alike), ("", Some([10, 20]), false), "never plays Arena, so every mode counts: {p:?}");
    assert!(p.chips.iter().any(|c| c.text == "Rarely plays Arena"), "{:?}", p.chips);
    nap(2000).await;
    c.look(|w| assert!(w.asked.iter().all(|a| a.ends_with(" 20")), "no looking back for what isn't there: {:?}", w.asked));

    c.now(|w| w.phase = "None");
    until(&e, &c, "no game", |s, _| s.phase == "idle" && s.lobby.is_none()).await;
    // One after the other, ten of these would take five seconds.
    c.now(|w| { (w.queue, w.kind) = (420, "CLASSIC"); w.slow = vec![("POST /lol-champion-mastery/v1/scouting", 500)]; });
    let t = Instant::now();
    play("GameStart");
    until(&e, &c, "everyone on the Rift", |s, _| s.mode == "rift" && ready(s, 10)).await;
    assert!(t.elapsed() < Duration::from_secs(3), "everyone is looked up at once: {:?}", t.elapsed());
    { let s = e.state.lock().unwrap(); let on = |c: i64| s.lobby.as_ref().unwrap().people.iter().find(|p| p.champ == c).map(|p| (p.on, p.ranked)).unwrap(); assert_eq!([205, 53, 201].map(on), [(Some([31, 50]), true), (Some([8, 10]), true), (None, false)], "ranked records, yours too"); }
    let p = foe(&e);
    assert_eq!((p.role.as_str(), p.recent, p.alike), ("TOP", Some([9, 18]), true), "{p:?}");
    assert_eq!(c.look(|w| w.writes.clone()), Vec::<String>::new());
}

/// All of your games are read, also when League remembers only the newest twenty at first.
#[tokio::test(flavor = "multi_thread")] #[ignore]
async fn older() {
    let c = Client::open().await;
    let games = |last: i64| json!({ "games": { "games": (1..=last).rev().map(|i| json!({ "gameId": i, "gameCreation": i, "gameMode": "KIWI", "queueId": 2400, "gameDuration": 600, "participants": [{ "championId": 53, "stats": { "win": true } }] })).collect::<Vec<_>>() } });
    peel_lib::engine::MEMORY.store(1000, std::sync::atomic::Ordering::SeqCst);
    // You looked at your profile in League before Peel was open.
    c.now(|w| { w.games = games(57); w.memory = Duration::from_millis(700); let mut few = games(57); few["games"]["games"].as_array_mut().unwrap().truncate(20); w.told.insert("p4".into(), (Instant::now() + Duration::from_millis(500), few)); });
    let (_app, e) = engine(&c).await;
    let mine = |e: &Engine<MockRuntime>| e.book.read().unwrap().all.get("p4").map_or((0, false), |m| (m.games.len(), m.whole));
    until(&e, &c, "the newest twenty", |_, _| mine(&e) == (20, false)).await;
    until(&e, &c, "all of them, once League has forgotten the twenty", |_, _| mine(&e) == (57, true)).await;
    assert_eq!((e.book.read().unwrap().all["p4"].games.len(), store().book(99).all["p4"].games.len(), store().book(99).all["p4"].whole), (57, 57, true));
    // After a game there is one more, and nothing older is asked for again.
    let again = |last: i64| c.now(|w| { w.games = games(last); w.told.clear(); w.asked.clear(); w.phase = "Matchmaking"; });
    again(58);
    until(&e, &c, "one more", |_, _| mine(&e) == (58, true)).await;
    nap(1500).await;
    c.look(|w| assert!(w.asked == ["p4 20"], "{:?}", w.asked));
    // Thirty games without Peel: the newest twenty don't reach the others, so all are asked for.
    c.now(|w| w.phase = "None");
    until(&e, &c, "idle", |s, _| s.phase == "idle").await;
    again(88);
    until(&e, &c, "not yet", |_, _| mine(&e) == (78, false)).await;
    until(&e, &c, "no hole", |_, _| mine(&e) == (88, true)).await;
    assert!(e.book.read().unwrap().all["p4"].games.windows(2).all(|g| g[0].id == g[1].id + 1));
    c.look(|w| assert!(w.asked == ["p4 20", "p4 200"], "{:?}", w.asked));
}

/// Someone with exactly twenty games has no others, and isn't kept waiting for them forever.
#[tokio::test(flavor = "multi_thread")] #[ignore]
async fn twenty() {
    let c = Client::open().await;
    peel_lib::engine::MEMORY.store(300, std::sync::atomic::Ordering::SeqCst);
    c.now(|w| w.games = json!({ "games": { "games": (1..=20).rev().map(|i| json!({ "gameId": i, "gameCreation": i, "gameMode": "KIWI", "queueId": 2400, "gameDuration": 600, "participants": [{ "championId": 53, "stats": { "win": true } }] })).collect::<Vec<_>>() } }));
    let (_app, e) = engine(&c).await;
    until(&e, &c, "read to the end", |_, _| e.book.read().unwrap().all.get("p4").is_some_and(|m| m.games.len() == 20 && m.whole)).await;
    let asked = c.look(|w| w.asked.len());
    nap(1000).await;
    assert_eq!(c.look(|w| w.asked.len()), asked, "and not asked for again");
}

#[tokio::test(flavor = "multi_thread")] #[ignore]
async fn sets() {
    let c = Client::open().await;
    let (l, ours) = (lcu::Lcu::new(lcu::find_lock().unwrap()), [json!({ "title": "Peel: Vi" })]);
    let titles = || c.look(|w| w.sets["itemSets"].as_array().unwrap().iter().map(|s| s["title"].as_str().unwrap().to_string()).collect::<Vec<_>>());
    l.put_items(&ours).await.unwrap();
    c.now(|w| w.blank = 1);
    l.put_items(&ours).await.unwrap();
    assert_eq!(titles(), ["Peel: Vi", "My own"], "League was only late");
    c.now(|w| w.sets = json!({ "itemSets": [] }));
    let t = Instant::now();
    l.put_items(&ours).await.unwrap();
    assert!(titles() == ["Peel: Vi"] && t.elapsed() < Duration::from_secs(2), "believed after that, and never brought back");
}

#[tokio::test(flavor = "multi_thread")] #[ignore]
async fn patch() {
    let c = Client::open().await;
    let (_app, e) = engine(&c).await;
    let hang_up = async |v: Value| { until(&e, &c, "a connection", |s, _| s.phase == "idle").await; c.now(|w| w.version = v); let _ = c.wire.send(String::new()); until(&e, &c, "offline", |s, _| s.phase == "offline").await; until(&e, &c, "back", |s, _| s.phase == "idle").await; nap(300).await; };
    // No answer, and answers that are no version.
    for v in [Value::Null, json!("latest"), json!({ "a": 1 })] { hang_up(v.clone()).await; assert!(e.stats.patch() == Some((16, 24)) && !e.stats.tiers().is_empty(), "{v}"); }
    // The client is ahead of Data Dragon.
    hang_up(json!("16.25.7001234+branch.releases-16-25.content.release")).await;
    assert!(e.stats.patch() == Some((16, 25)) && e.stats.tiers().is_empty() && e.s().version == "16.24.1");
}

#[tokio::test(flavor = "multi_thread")] #[ignore]
async fn flash() {
    let c = Client::open().await;
    c.now(|w| w.games = json!({ "games": { "games": [{ "gameId": 1, "participants": [{ "spell1Id": 4, "spell2Id": 14 }] }] } }));
    let (_app, e) = engine(&c).await;
    let side = || e.settings.read().unwrap().flash.clone();
    until(&e, &c, "the left key", |_, _| side() == "left").await;
    assert_eq!(store().get::<Value>(SETTINGS, "").unwrap()["flash"], "left", "kept for next time");
    // Your own choice stands, whatever your games say.
    e.settings.write().unwrap().flash = "right".into();
    let _ = c.wire.send(String::new());
    until(&e, &c, "offline", |s, _| s.phase == "offline").await;
    until(&e, &c, "back", |s, _| s.phase == "idle").await;
    nap(1500).await;
    assert_eq!(side(), "right");
}

#[tokio::test(flavor = "multi_thread")] #[ignore]
async fn spells() {
    let c = Client::open().await;
    let (_app, e) = engine(&c).await;
    { let mut s = e.settings.write().unwrap(); (s.auto_runes, s.item_sets, s.flash) = (false, false, "left".into()); }
    let modes = json!([{ "id": 3, "gameModes": ["CLASSIC", "ARAM", "URF"] }, { "id": 4, "gameModes": ["CLASSIC", "ARAM", "KIWI", "URF", "ULTBOOK", "PRACTICETOOL"] }, { "id": 11, "gameModes": ["CLASSIC", "URF", "PRACTICETOOL"] },
        { "id": 12, "gameModes": ["CLASSIC", "ULTBOOK", "PRACTICETOOL"] }, { "id": 14, "gameModes": ["CLASSIC", "ARAM", "KIWI", "URF", "ULTBOOK", "PRACTICETOOL"] }, { "id": 32, "gameModes": ["ARAM", "KIWI"] }, { "id": 55, "gameModes": ["ULTBOOK"] }]);
    c.now(|w| w.offer = modes.clone());
    let leave = async || { c.now(|w| w.phase = "Lobby"); until(&e, &c, "left", |s, _| s.phase == "idle" && s.select.is_none()).await; };
    let start = async |queue: i64, kind: &'static str, role: &'static str, champ: i64, has: [i64; 2]| { leave().await; c.now(|w| { (w.queue, w.kind, w.role, w.champ, w.spells) = (queue, kind, role, champ, has); w.phase = "ChampSelect"; w.id += 1; w.writes.clear(); }); };
    // 301 is a jungler without numbers, and OP.GG can't be asked about them.
    for (what, queue, kind, role, champ, has, want) in [
        ("jungle, before there is a champion", 420, "CLASSIC", "jungle", 0, [4, 14], [4, 11]),
        ("jungle, though there are no numbers", 420, "CLASSIC", "jungle", 301, [4, 14], [4, 11]),
        ("no lane: by the one Leona is played in", 430, "CLASSIC", "", 89, [4, 12], [4, 14]),
        ("no lane, and a jungler", 3140, "PRACTICETOOL", "", 301, [4, 12], [4, 11]),
        ("ARAM", 450, "ARAM", "", 53, [4, 14], [4, 3]),
        ("Mayhem has no Exhaust", 2400, "KIWI", "", 53, [4, 14], [4, 32]),
        ("no jungle in URF", 900, "URF", "", 301, [4, 3], [4, 14]),
    ] {
        start(queue, kind, role, champ, has).await;
        until(&e, &c, what, |_, w| w.spells == want).await;
        // League tells about every change, also ours.
        c.now(|_| {});
        until(&e, &c, what, |s, _| s.select.as_ref().is_some_and(|x| x.spell_state == "set" && x.spells == want)).await;
        nap(100).await;
        assert_eq!(c.look(|w| w.writes.len()), 1, "{what}: once");
    }
    // The key for Flash, changed in the middle of it.
    let old = e.settings.read().unwrap().clone();
    e.settings.write().unwrap().flash = "right".into();
    e.settings_changed(&old);
    until(&e, &c, "Flash on the other key", |_, w| w.spells == [14, 4]).await;
    // Nobody knows where Blitzcrank is played here, so only Flash moves to its key.
    start(3140, "PRACTICETOOL", "", 53, [4, 12]).await;
    until(&e, &c, "your own two, with Flash on the right", |_, w| w.spells == [12, 4]).await;
    // League doesn't say at first which mode this is. The last one was ARAM, and those spells must not end up in a ranked game.
    start(450, "ARAM", "", 53, [4, 14]).await;
    until(&e, &c, "ARAM again", |_, w| w.spells == [3, 4]).await;
    leave().await;
    c.now(|w| w.deaf = 3);
    start(420, "CLASSIC", "jungle", 0, [12, 4]).await;
    until(&e, &c, "all three unanswered", |_, w| w.deaf == 0).await;
    nap(300).await;
    assert!(c.look(|w| w.writes.is_empty()), "nothing until the mode is known");
    c.now(|_| {});
    until(&e, &c, "Smite once it is", |s, w| s.mode == "rift" && w.spells == [11, 4]).await;
    // League doesn't say which spells there are. The ARAM numbers have Exhaust, so Mayhem can't go by them then.
    c.now(|w| w.offer = Value::Null);
    start(2400, "KIWI", "", 53, [14, 4]).await;
    until(&e, &c, "no Exhaust in Mayhem", |_, w| w.spells == [32, 4]).await;
    c.now(|w| w.offer = modes.clone());
    // Left alone: League's own spell, a mode nobody told us about, what you chose before the queue, and everything once it is turned off.
    let quiet = async |what: &str| { until(&e, &c, what, |s, _| s.select.as_ref().is_some_and(|x| x.champ > 0)).await; nap(700).await; assert_eq!(c.look(|w| w.writes.clone()), Vec::<String>::new(), "{what}"); };
    // Leona has numbers and a usual lane, so only the mode can hold it back.
    start(1400, "ULTBOOK", "", 89, [14, 55]).await; quiet("Ultimate Spellbook").await;
    start(9999, "NEWMODE", "", 89, [14, 12]).await; quiet("a new mode").await;
    c.now(|w| w.skip = true);
    start(480, "SWIFTPLAY", "utility", 53, [4, 3]).await; quiet("Swiftplay").await;
    c.now(|w| w.skip = false);
    e.settings.write().unwrap().spells = false;
    start(450, "ARAM", "", 53, [14, 12]).await; quiet("turned off").await;
    let old = e.settings.read().unwrap().clone();
    e.settings.write().unwrap().spells = true;
    e.settings_changed(&old);
    until(&e, &c, "turned on in the middle of it", |_, w| w.spells == [3, 4]).await;
    c.now(|_| {});
    // A change of yours stays, also with another champion from the bench.
    nap(3100).await;
    c.now(|w| w.spells = [6, 4]);
    until(&e, &c, "yours", |s, _| s.select.as_ref().unwrap().spell_state == "yours").await;
    c.now(|w| w.champ = 89);
    nap(700).await;
    assert_eq!(c.look(|w| w.spells), [6, 4]);
    // Changed while the champion cards are still there: noticed too.
    start(450, "ARAM", "", 0, [14, 4]).await;
    until(&e, &c, "no champion yet", |s, _| s.select.as_ref().is_some_and(|x| x.champ == 0)).await;
    c.now(|w| w.spells = [6, 4]);
    nap(300).await;
    c.now(|w| w.champ = 53);
    until(&e, &c, "yours before", |s, _| s.select.as_ref().unwrap().spell_state == "yours").await;
    assert_eq!(c.look(|w| w.spells), [6, 4]);
}

#[tokio::test(flavor = "multi_thread")] #[ignore]
async fn bans() {
    let c = Client::open().await;
    let (_app, e) = engine(&c).await;
    let shown = |s: &State| s.select.as_ref().map(|x| (x.step.clone(), x.bans.iter().map(|b| b.champ).collect::<Vec<_>>(), x.team_bans.iter().map(|b| b.champ).collect::<Vec<_>>()));
    c.now(|w| { w.phase = "ChampSelect"; w.banning = true; });
    until(&e, &c, "bans for your lane and your team", |s, _| shown(s) == Some(("ban".into(), vec![89], vec![300, 301, 302]))).await;
    c.now(|w| w.banned = vec![301]);
    until(&e, &c, "the next one instead", |s, _| shown(s) == Some(("ban".into(), vec![89], vec![300, 302, 303]))).await;
    c.now(|w| { w.banned.push(89); w.banning = false; });
    until(&e, &c, "your turn to pick", |s, _| shown(s) == Some(("pick".into(), vec![], vec![]))).await;
    assert!(c.look(|w| w.writes.iter().all(|x| x.contains("my-selection"))), "only ever suggested");
}

#[tokio::test(flavor = "multi_thread")] #[ignore]
async fn timers() {
    let c = Client::open().await;
    let (_app, e) = engine(&c).await;
    let shown = || e.state.lock().unwrap().camp_timers;
    let hud = |on: bool, camps: bool| json!({ "General": { "WindowMode": 2, "Width": 3840 }, "HUD": { "MinimapScale": 1.5, "MinimapEnableAllTimers": on, "ShowNeutralCamps": camps } });
    until(&e, &c, "the client", |s, _| s.phase == "idle").await;
    assert!(shown().is_none() && e.set_camp_timers(true).await.unwrap_err().starts_with("League didn’t say"), "a League without this setting");
    c.now(|w| w.settings = hud(false, true));
    until(&e, &c, "off", |s, _| s.camp_timers == Some(false)).await;
    c.now(|w| w.stubborn = true);
    assert!(e.set_camp_timers(true).await.unwrap_err().starts_with("League kept it") && shown() == Some(false));
    c.now(|w| { w.stubborn = false; w.phase = "InProgress"; w.writes.clear(); });
    until(&e, &c, "a game", |s, _| s.phase == "game").await;
    assert!(e.set_camp_timers(true).await.unwrap_err().contains("already open") && c.look(|w| w.writes.is_empty() && w.settings == hud(false, true)), "never during a game");
    c.now(|w| w.phase = "None");
    until(&e, &c, "no game", |s, _| s.phase == "idle").await;
    assert!(c.look(|w| w.writes.is_empty()), "never without a click");
    e.set_camp_timers(true).await.unwrap();
    assert!(shown() == Some(true) && c.look(|w| w.settings == hud(true, true)), "known at once, and nothing else changed");
    let writes = c.look(|w| w.writes.len());
    e.set_camp_timers(true).await.unwrap();
    assert_eq!(c.look(|w| w.writes.len()), writes, "it was on already");
    e.set_camp_timers(false).await.unwrap();
    assert!(shown() == Some(false) && c.look(|w| w.settings == hud(false, true)), "the camps stay on the map");
    // You hid the camps, so there is nothing to see until they are back.
    c.now(|w| w.settings = hud(true, false));
    e.set_camp_timers(true).await.unwrap();
    assert!(shown() == Some(true) && c.look(|w| w.settings == hud(true, true)));
    // Changed in League itself.
    c.now(|w| w.settings = hud(false, true));
    until(&e, &c, "off again", |s, _| s.camp_timers == Some(false)).await;
    // And in champion select, where the switch still works.
    c.now(|w| { w.phase = "ChampSelect"; w.settings = hud(true, true); });
    until(&e, &c, "on, in champion select", |s, _| s.phase == "select" && s.camp_timers == Some(true)).await;
    // The game opens while a slow client still answers your click.
    c.now(|w| { w.writes.clear(); w.slow = vec![("GET /lol-game-settings/v1/game-settings", 2500)]; });
    let (late, _) = tokio::join!(e.set_camp_timers(false), async { tokio::time::sleep(Duration::from_millis(300)).await; c.now(|w| w.phase = "GameStart"); });
    assert!(late.unwrap_err().contains("already open") && e.state.lock().unwrap().phase == "loading" && c.look(|w| w.settings == hud(true, true) && !w.writes.iter().any(|x| x.contains("game-settings"))), "not once the game is loading");
    c.now(|w| { w.phase = "None"; w.slow.clear(); });
    until(&e, &c, "no game again", |s, _| s.phase == "idle").await;
    e.client.write().unwrap().take();
    assert!(e.set_camp_timers(true).await.unwrap_err().starts_with("Open League"));
    let _ = c.wire.send(String::new());
    until(&e, &c, "nothing known without League", |s, _| s.phase == "offline" && s.camp_timers.is_none()).await;
}

#[tokio::test(flavor = "multi_thread")] #[ignore]
async fn borderless() {
    let c = Client::open().await;
    let (_app, e) = engine(&c).await;
    until(&e, &c, "Fullscreen", |s, _| s.fullscreen == Some(true)).await;
    assert_eq!(c.look(|w| w.writes.clone()), Vec::<String>::new(), "looking changes nothing");
    c.now(|w| w.stubborn = true);
    assert!(e.go_borderless().await.unwrap_err().starts_with("League kept Fullscreen") && e.state.lock().unwrap().fullscreen == Some(true));
    c.now(|w| { w.stubborn = false; w.phase = "InProgress"; w.writes.clear(); });
    until(&e, &c, "a game", |s, _| s.phase == "game").await;
    assert!(e.go_borderless().await.unwrap_err().contains("already open") && c.look(|w| w.writes.is_empty()), "never during a game");
    c.now(|w| w.phase = "None");
    until(&e, &c, "no game", |s, _| s.phase == "idle").await;
    e.go_borderless().await.unwrap();
    assert_eq!(e.state.lock().unwrap().fullscreen, Some(false), "known at once");
    assert_eq!(c.look(|w| w.settings.clone()), json!({ "General": { "WindowMode": 2, "Width": 3840 }, "HUD": { "MinimapScale": 1.5 } }), "only the window mode");
    let writes = c.look(|w| w.writes.len());
    // Windowed is fine too, so that stays.
    c.now(|w| w.settings["General"]["WindowMode"] = json!(1));
    e.go_borderless().await.unwrap();
    assert!(c.look(|w| w.writes.len() == writes && w.settings["General"]["WindowMode"] == 1));
}

#[tokio::test(flavor = "multi_thread")] #[ignore]
async fn mayhem() {
    let c = Client::open().await;
    let (_app, e) = engine(&c).await;
    let ranked = |s: &State| s.select.as_ref().map(|x| x.bench.iter().map(|p| (p.champ, p.grade)).collect::<Vec<_>>());
    let list = peel_lib::advise::copied("mayhem", &e.s().champs).champs.iter().map(|p| (p.champ, p.grade)).collect::<Vec<_>>();
    assert_eq!(list.len(), 2);
    // There are no numbers for Leona here, and the Mayhem list needs none.
    c.now(|w| { w.queue = 2400; w.kind = "KIWI"; w.phase = "ChampSelect"; w.champ = 53; w.bench = vec![89]; });
    until(&e, &c, "both by the Mayhem list", |s, _| s.mode == "mayhem" && ranked(s).as_ref() == Some(&list)).await;
    let blitz = list.iter().find(|p| p.0 == 53).unwrap().1;
    until(&e, &c, "your champion's letter", |s, _| s.select.as_ref().and_then(|x| x.about.as_ref()).is_some_and(|a| a.champ == 53 && a.grade == blitz && a.rate != 0.52)).await;
    // Hiding the marks is for this champion select only.
    peel_lib::engine::toggle_overlay(&e);
    assert!(e.state.lock().unwrap().hidden);
    c.now(|w| w.phase = "GameStart");
    until(&e, &c, "loading, with the overlay showing", |s, _| s.phase == "loading" && !s.hidden).await;
    // Normal ARAM keeps its own win rates.
    c.now(|w| { w.phase = "Lobby"; w.queue = 450; w.kind = "ARAM"; });
    until(&e, &c, "left", |s, _| s.select.is_none() && !s.hidden).await;
    c.now(|w| { w.phase = "ChampSelect"; w.id += 1; w.bench = vec![]; w.cards = vec![53]; w.champ = 0; });
    until(&e, &c, "one card", |s, _| s.mode == "aram" && ranked(s) == Some(vec![(53, ' ')]) && s.select.as_ref().is_some_and(|x| x.offered && x.bench[0].rate == 0.52)).await;
    // There are no numbers for Leona here, so both go by the copied list instead of leaving Leona out.
    // League puts a random champion's card last, wherever it is in the list.
    c.now(|w| w.cards = vec![89, -3, 53]);
    until(&e, &c, "both cards", |s, _| s.select.as_ref().is_some_and(|x| x.offered && x.shown == [89, 53, -3] && x.bench.len() == 2 && x.best.as_ref().is_some_and(|b| b.champ == x.bench[0].champ && b.text.starts_with("Pick ")) && x.bench[0].rate >= x.bench[1].rate && x.bench.iter().all(|p| p.rate != 0.52 && p.games == 0))).await;
    // Picked, while League still lists the cards: the other one is on the bench now.
    c.now(|w| { w.champ = 89; w.bench = vec![53]; });
    until(&e, &c, "the bench", |s, _| s.select.as_ref().is_some_and(|x| !x.offered && x.shown == [53] && x.champ == 89 && x.bench.len() == 2 && x.best.is_some())).await;
    // The last seconds before the game: League takes the bench away, and the marks go with it.
    c.now(|w| w.timer = "GAME_STARTING");
    until(&e, &c, "no bench", |s, _| s.phase == "select" && !s.choosing() && s.select.as_ref().is_some_and(|x| x.champ == 89 && x.shown.is_empty())).await;
    // Another mode with a bench gets no advice made for ARAM.
    c.now(|w| { w.phase = "Lobby"; w.timer = "BAN_PICK"; });
    until(&e, &c, "left again", |s, _| s.select.is_none()).await;
    c.now(|w| { w.phase = "ChampSelect"; w.queue = 900; w.kind = "URF"; w.id += 1; w.cards = vec![]; w.champ = 53; w.bench = vec![89]; });
    until(&e, &c, "another mode", |s, _| s.mode == "other" && !s.choosing() && s.select.as_ref().is_some_and(|x| x.has_bench && x.champ == 53 && x.bench.is_empty() && x.best.is_none())).await;
}

#[tokio::test(flavor = "multi_thread")] #[ignore]
async fn take() {
    let c = Client::open().await;
    let (_app, e) = engine(&c).await;
    // Only what this is about counts as written.
    { let mut s = e.settings.write().unwrap(); (s.auto_runes, s.item_sets, s.spells) = (false, false, false); }
    let free = |s: &State| s.select.as_ref().map(|x| { let mut f = x.free.clone(); f.sort(); f }).unwrap_or_default();
    let writes = || c.look(|w| w.writes.clone());
    assert!(e.take(53).await.is_err() && writes().is_empty(), "nothing to choose from");
    // Your cards: one click picks, as in League.
    let dealt = Instant::now();
    c.now(|w| { w.queue = 450; w.kind = "ARAM"; w.role = ""; w.phase = "ChampSelect"; w.cards = vec![89, 53, -3]; });
    until(&e, &c, "the cards", |s, _| s.select.as_ref().is_some_and(|x| x.offered && x.bench.len() == 2)).await;
    assert!(free(&e.state.lock().unwrap()).is_empty() && e.take(89).await.is_err() && writes().is_empty(), "League is still turning them over");
    until(&e, &c, "both cards can be clicked", |s, _| s.select.as_ref().is_some_and(|x| x.offered) && free(s) == [53, 89]).await;
    assert!(dealt.elapsed() > Duration::from_millis(4000));
    assert!(e.take(301).await.is_err() && e.take(-3).await.is_err() && writes().is_empty(), "only what is on screen");
    c.now(|w| w.asleep = true);
    assert!(e.take(89).await.unwrap_err().starts_with("League kept your champion"));
    c.now(|w| { w.asleep = false; w.writes.clear(); });
    e.take(89).await.unwrap();
    // League hasn't sent an event yet, so this is what a quick second click finds.
    assert!(e.take(89).await.is_err() && e.take(53).await.is_err(), "one card, and no swap without a pause");
    assert_eq!((c.look(|w| w.champ), writes()), (89, vec!["PATCH /lol-champ-select/v1/session/actions/7".to_string()]));
    // The others are still choosing. Your own other card can be had back, though only after League's pause, and a teammate's not yet.
    let picked = Instant::now();
    c.now(|w| { w.bench = vec![53, 301]; w.writes.clear(); });
    until(&e, &c, "the bench", |s, _| s.select.as_ref().is_some_and(|x| !x.offered && x.champ == 89 && x.bench.len() >= 2)).await;
    assert!(free(&e.state.lock().unwrap()).is_empty() && e.take(53).await.is_err() && writes().is_empty(), "not faster than League itself");
    until(&e, &c, "your other card", |s, _| free(s) == [53]).await;
    assert!(picked.elapsed() > Duration::from_millis(2900));
    c.now(|w| w.timer = "FINALIZATION");
    until(&e, &c, "everyone has picked", |s, _| free(s) == [53, 301]).await;
    e.take(53).await.unwrap();
    assert!(e.take(301).await.is_err(), "not at once after a swap either");
    assert_eq!(c.look(|w| (w.champ, w.bench.clone(), w.writes.clone())), (53, vec![89, 301], vec!["POST /lol-champ-select/v1/session/bench/swap/53".to_string()]));
    // Every swap starts the pause again.
    c.now(|_| {});
    until(&e, &c, "swapped", |s, _| s.select.as_ref().is_some_and(|x| x.champ == 53) && free(s).is_empty()).await;
    until(&e, &c, "the pause is over", |s, _| free(s) == [89, 301]).await;
    // A teammate can leave one that you can't play. Peel doesn't even ask for it.
    c.now(|w| { w.owned = vec![53, 89]; w.writes.clear(); });
    assert!(e.take(301).await.unwrap_err().starts_with("League doesn’t let you play") && writes().is_empty());
    c.now(|w| w.quicker = 89);
    assert_eq!(e.take(89).await.unwrap_err(), "Someone on your team was faster.");
    assert!(free(&e.state.lock().unwrap()).is_empty(), "League shuts the bench then too");
    until(&e, &c, "the rest of the bench", |s, _| free(s).contains(&301)).await;
    // The last seconds: League has closed the bench.
    c.now(|w| w.timer = "GAME_STARTING");
    until(&e, &c, "closed", |s, _| free(s).is_empty()).await;
    assert_eq!(c.look(|w| w.champ), 53);
    // Peel comes in after your pick, while the others still choose: your own other card is known all the same.
    c.now(|w| w.phase = "Lobby");
    until(&e, &c, "gone", |s, _| s.select.is_none()).await;
    c.now(|w| { w.phase = "ChampSelect"; w.id += 1; (w.champ, w.timer) = (53, "BAN_PICK"); w.bench = vec![89, 301]; });
    until(&e, &c, "your other card again", |s, _| free(s) == [89]).await;
    // On the Rift a click only selects. Never while you ban, and never a lock.
    c.now(|w| w.phase = "Lobby");
    until(&e, &c, "left", |s, _| s.select.is_none()).await;
    c.now(|w| { w.queue = 420; w.kind = "CLASSIC"; w.role = "utility"; w.phase = "ChampSelect"; w.id += 1; (w.champ, w.timer) = (0, "BAN_PICK"); w.bench = vec![]; w.cards = vec![]; w.owned = vec![]; w.banning = true; });
    until(&e, &c, "a ban first", |s, _| s.mode == "rift" && s.select.as_ref().is_some_and(|x| x.step == "ban" && !x.picks.is_empty()) && free(s).is_empty()).await;
    c.now(|w| { w.banning = false; w.writes.clear(); });
    until(&e, &c, "the suggested pick", |s, _| free(s) == [89]).await;
    e.take(89).await.unwrap();
    assert_eq!((c.look(|w| (w.champ, w.hover)), writes()), ((0, 89), vec!["PATCH /lol-champ-select/v1/session/actions/7".to_string()]));
    e.take(89).await.unwrap();
    assert_eq!(writes().len(), 1, "already selected");
}

#[tokio::test(flavor = "multi_thread")] #[ignore]
async fn after() {
    let c = Client::open().await;
    let (_app, e) = engine(&c).await;
    let stats = |i: i64| json!({ "win": i < 5, "kills": 2, "deaths": 3, "assists": 4, "totalDamageDealtToChampions": 1000 + i });
    let game = json!({ "gameId": 70, "gameCreation": now_ms(), "gameMode": "KIWI", "queueId": 2400, "mapId": 12, "gameDuration": 900, "participantIdentities": (0..10).map(|i| json!({ "participantId": i + 1, "player": { "puuid": format!("p{i}"), "gameName": format!("Name {i}") } })).collect::<Vec<_>>(),
        "participants": (0..10).map(|i| json!({ "participantId": i + 1, "teamId": if i < 5 { 100 } else { 200 }, "championId": if i == 4 { 53 } else { 200 + i }, "stats": stats(i) })).collect::<Vec<_>>() });
    let mut own = game.clone();
    own["participants"] = json!([game["participants"][4]]);
    c.now(|w| { (w.queue, w.kind) = (2400, "KIWI"); w.phase = "InProgress"; });
    until(&e, &c, "a game", |s, _| s.phase == "game").await;
    c.now(|w| { w.ended = game; w.games = json!({ "games": { "games": [own] } }); w.phase = "EndOfGame"; });
    let report = |s: &State| s.after.as_ref().and_then(|a| a.report.clone());
    until(&e, &c, "the result, without waiting for the graphs", |s, _| report(s).is_some_and(|r| r.won && r.story.is_none())).await;
    // Reading your games waits while one is being played, so this can take a moment.
    let game = || e.book.read().unwrap().me().and_then(|m| m.games.first().cloned());
    until(&e, &c, "the game in your list", |_, _| game().is_some()).await;
    nap(300).await;
    assert!(game().unwrap().seen.is_none(), "too early to say how you played");
    c.now(|w| w.line = json!({ "frames": (0..16).map(|m| json!({ "timestamp": m * 60_000, "participantFrames": { "1": { "participantId": 5, "totalGold": 500 * m } }, "events": [{ "type": "CHAMPION_KILL", "timestamp": m * 60_000, "killerId": 5, "victimId": 6, "position": { "x": 6000, "y": 6000 } }] })).collect::<Vec<_>>() }));
    until(&e, &c, "the graphs", |s, _| report(s).and_then(|r| r.story).is_some_and(|s| s.gold.len() == 16 && s.kills.len() == 16)).await;
    until(&e, &c, "how you played", |_, _| game().unwrap().seen.is_some()).await;
    nap(200).await;
    let called = |r: &Value| r["players"].as_array().unwrap().iter().map(|p| p["name"].as_str().unwrap().to_string()).collect::<Vec<_>>();
    let all = [4, 3, 2, 1, 0, 9, 8, 7, 6, 5].map(|i| format!("Name {i}"));
    // An older Peel saved this game without names. They come when it is read again.
    let mut old = report(&e.state.lock().unwrap()).unwrap();
    for p in &mut old.players { p.name.clear(); }
    assert!(store().put_report("p4", 70, &old, false) && called(&store().report("p4", 70).unwrap().0).concat().is_empty());
    assert_eq!(called(&e.game("p4", 70).await.unwrap()), all);
    // League is closed: the whole game still opens, with its graphs and everyone's name. Another one says what to do.
    let there = e.client.write().unwrap().take();
    let kept = e.game("p4", 70).await.unwrap();
    assert_eq!(called(&kept), all);
    assert!(kept["story"]["kills"].as_array().unwrap().len() == 16 && kept["players"].as_array().unwrap().len() == 10 && !kept.to_string().contains("p4"));
    assert!(e.game("p4", 12345).await.unwrap_err().contains("Open League once"));
    *e.client.write().unwrap() = there;
    assert!(store().unread("p4", 100).is_empty() && store().book(10).me().unwrap().games[0].seen.is_some(), "kept for how you play");
    // Closed before the graphs came: it doesn't open again.
    c.now(|w| { w.id = 71; w.line = Value::Null; w.ended["gameId"] = json!(71); w.phase = "InProgress"; });
    until(&e, &c, "the next game", |s, _| s.phase == "game").await;
    e.update(|s| s.after = None);
    c.now(|w| w.phase = "EndOfGame");
    until(&e, &c, "the next result", |s, _| report(s).is_some()).await;
    e.update(|s| s.after = None);
    c.now(|w| w.line = json!({ "frames": [{ "timestamp": 0, "participantFrames": {}, "events": [] }, { "timestamp": 60_000, "participantFrames": {}, "events": [] }] }));
    nap(3500).await;
    assert!(report(&e.state.lock().unwrap()).is_none(), "a result you closed stays closed");
}

#[tokio::test(flavor = "multi_thread")] #[ignore]
async fn accounts() {
    let c = Client::open().await;
    // Six older games with 1000 damage a minute for the first account, and 4000 for the second. The game to open has 2000 for both.
    let games = |damage: i64| json!({ "games": { "games": (1..7).map(|i| json!({ "gameId": i, "gameCreation": i, "gameMode": "KIWI", "queueId": 2400, "gameDuration": 600, "participants": [{ "championId": 53, "stats": { "win": true, "totalDamageDealtToChampions": damage * 10 } }] })).collect::<Vec<_>>() } });
    c.now(|w| { w.games = games(1000); w.ended = json!({ "gameId": 70, "gameMode": "KIWI", "queueId": 2400, "mapId": 12, "gameDuration": 600, "participantIdentities": [{ "participantId": 1, "player": { "puuid": "p4" } }, { "participantId": 2, "player": { "puuid": "p5" } }],
        "participants": (1..3).map(|i| json!({ "participantId": i, "teamId": i * 100, "championId": 53, "stats": { "win": true, "totalDamageDealtToChampions": 20_000 } })).collect::<Vec<_>>() });
        // League takes its time with the whole games from the list, so the first account's are still on their way when the second one signs in.
        w.line = json!({ "frames": [{ "timestamp": 0, "participantFrames": {}, "events": [] }, { "timestamp": 60_000, "participantFrames": {}, "events": [] }] });
        w.slow = ["GET /lol-match-history/v1/games/1", "GET /lol-match-history/v1/games/2", "GET /lol-match-history/v1/games/3", "GET /lol-match-history/v1/games/4", "GET /lol-match-history/v1/games/5", "GET /lol-match-history/v1/games/6"].map(|g| (g, 700)).into(); });
    let (_app, e) = engine(&c).await;
    let form = async |who: &str| e.game(who, 70).await.ok().and_then(|r| r["form"].as_f64());
    let soon = async |who: &str, want: f64| { for _ in 0..200 { if form(who).await.is_some_and(|f| (f - want).abs() < 0.01) { return true; } nap(50).await; } false };
    assert!(soon("p4", 1.0).await, "twice as much as the first account usually does");
    // Kept a moment later than they are used. Signing out before the list is complete would end the reading there.
    until(&e, &c, "the first account's games kept", |_, _| e.book.read().unwrap().all.get("p4").is_some_and(|m| m.games.len() == 6 && m.whole)).await;
    // An older Peel didn't keep the picture.
    let icon = |who: &str| (e.book.read().unwrap().all[who].icon, store().book(9).all[who].icon);
    assert_eq!(icon("p4"), (Some(29), Some(29)));
    e.book.write().unwrap().all.get_mut("p4").unwrap().icon = None;
    // Signed out, and League answers for a while before the next account is there.
    c.now(|w| w.me = "");
    let _ = c.wire.send(String::new());
    until(&e, &c, "offline", |s, _| s.phase == "offline").await;
    until(&e, &c, "back", |s, _| s.phase == "idle").await;
    nap(500).await;
    c.now(|w| { w.me = "p5"; w.games = Value::Null; });
    for _ in 0..10 { assert_eq!(form("p5").await, None, "the last account's games say nothing about this one"); nap(50).await; }
    c.now(|w| w.games = games(4000));
    // A champion select reads them again, in case the list was not there in time.
    c.now(|w| w.phase = "ChampSelect");
    assert!(soon("p5", -0.5).await, "half of what this account usually does");
    // The start pages wait until champion select is over.
    c.now(|w| w.phase = "None");
    until(&e, &c, "both accounts, each with its own games", |_, _| { let b = e.book.read().unwrap(); b.last == "p5" && b.all.len() == 2 && ["p4", "p5"].iter().all(|who| b.all[*who].games.len() == 6 && b.all[*who].whole) }).await;
    // From the list that the champion select read again, as League has none now.
    let list = c.world.lock().unwrap().games.take();
    assert!(soon("p5", -0.5).await, "still known without asking League");
    // The first account's whole games were still being read when the second one signed in. That mustn't bring it back, here or at the next start.
    until(&e, &c, "how the first account played", |_, _| e.book.read().unwrap().all["p4"].games.iter().all(|g| g.seen.is_some())).await;
    nap(200).await;
    assert_eq!((e.book.read().unwrap().last.as_str(), store().book(9).last.as_str()), ("p5", "p5"));
    // All of them were compared with the first account's own games, also those that were read after the change.
    let kept = |id: i64| store().report("p4", id).map(|(r, whole)| (r["form"].as_f64(), whole));
    for id in 1..7 { assert_eq!(kept(id), Some((Some(1.0), true)), "game {id}"); }
    // League tells the other account's picture without signing in to it.
    assert_eq!([icon("p4"), icon("p5")], [(Some(588), Some(588)), (Some(29), Some(29))]);
    // You can look at either of them, and the one signed in comes first.
    let page = |who: &str| e.book.read().unwrap().page(who).unwrap();
    assert_eq!(["", "p5", "p4", "stranger"].map(|who| page(who)["id"].as_str().unwrap().to_string()), ["p5", "p5", "p4", "p5"]);
    let p4 = page("p4");
    assert_eq!((p4["last"].as_str(), p4["games"].as_array().unwrap().len(), p4["looks"]["all"]["games"].as_i64()), (Some("p5"), 6, Some(6)));
    assert_eq!(p4["accounts"].as_array().unwrap().iter().map(|a| (a["id"].as_str().unwrap(), a["name"].as_str().unwrap(), a["games"].as_i64().unwrap(), a["champ"].as_i64().unwrap())).collect::<Vec<_>>(), [("p5", "Player p5#EUW", 6, 53), ("p4", "Player p4#EUW", 6, 53)]);
    // A game of the other one that wasn't read yet comes from League too, and belongs to that account. When League doesn't give that account's list,
    // nothing is known about its usual damage. The game opens, but it isn't finished, and what was saved about that stays.
    for form in [Some(0.5), None] {
        assert!(store().put_report("p4", 3, &report::Report { form, ..Default::default() }, false));
        let r = e.game("p4", 3).await.unwrap();
        assert!(r["players"].as_array().unwrap().iter().any(|p| p["me"] == true && p["ours"] == true) && r["won"] == true && r["form"].is_null());
        assert_eq!(kept(3), Some((form, false)));
    }
    // With the list it is compared with that account's own games, and not with those of the one signed in.
    c.now(|w| w.theirs = games(1000)["games"]["games"].as_array().unwrap().clone());
    assert_eq!((e.game("p4", 3).await.unwrap()["form"].as_f64(), kept(3)), (Some(1.0), Some((Some(1.0), true))));
    c.now(|w| w.games = list);
    // With League closed both still open. One that was never read says what to do, which is something else for each.
    e.client.write().unwrap().take();
    for (who, how) in [("p4", "Sign in to this account"), ("p5", "Open League once")] {
        until(&e, &c, "its games", |_, _| store().unread(who, 9).is_empty()).await;
        assert!(e.game(who, 5).await.is_ok() && e.game(who, 99).await.is_err_and(|t| t.contains(how)));
    }
}

#[tokio::test(flavor = "multi_thread")] #[ignore]
async fn hidden() {
    let c = Client::open().await;
    let (_app, e) = engine(&c).await;
    let gone = || e.state.lock().unwrap().hidden;
    c.now(|w| { w.phase = "GameStart"; w.champ = 53; });
    until(&e, &c, "loading", |s, _| s.phase == "loading").await;
    toggle_overlay(&e);
    assert!(gone());
    c.now(|w| { w.phase = "InProgress"; w.level = 1; });
    until(&e, &c, "the game", |s, _| s.game.as_ref().is_some_and(|g| !g.allies.is_empty())).await;
    nap(1500).await;
    assert!(gone(), "hidden while loading stays hidden in the game");
    toggle_overlay(&e);
    assert!(!gone());
    toggle_overlay(&e);
    c.now(|w| { w.phase = "EndOfGame"; w.level = 0; });
    until(&e, &c, "back for the next game", |s, _| s.game.is_none() && !s.hidden).await;
    toggle_overlay(&e);
    assert!(!gone(), "a stray press after the game");
}

/// The game is asked for everything once a second, but a point to spend can't wait that long.
#[tokio::test(flavor = "multi_thread")] #[ignore]
async fn level() {
    let c = Client::open().await;
    let (_app, e) = engine(&c).await;
    c.now(|w| { w.phase = "InProgress"; w.champ = 53; w.level = 1; });
    let skill = |s: &State| s.game.as_ref().map(|g| (g.skill, g.next));
    until(&e, &c, "the game", |s, _| skill(s) == Some((None, Some('E')))).await;
    let mut took = vec![];
    for i in 0..8 {
        // At another moment of the second each time.
        nap(700 + i * 130).await;
        let (up, t) = (i % 2 == 0, Instant::now());
        c.now(|w| w.level = if up { 2 } else { 1 });
        while skill(&e.state.lock().unwrap()).unwrap().0.is_some() != up { assert!(t.elapsed() < Duration::from_secs(5), "never seen"); nap(4).await; }
        took.push(t.elapsed().as_millis());
    }
    println!("milliseconds until a new level shows: {took:?}");
    assert!(took.iter().all(|t| *t < 450), "{took:?}");
}

/// Boots stand first until you have a pair, and then their place goes to another item.
#[tokio::test(flavor = "multi_thread")] #[ignore]
async fn shoes() {
    let c = Client::open().await;
    let (_app, e) = engine(&c).await;
    c.now(|w| { w.phase = "InProgress"; w.champ = 53; w.level = 1; w.bag = vec![1001]; });
    let seen = |s: &State| s.game.as_ref().map(|g| g.buys.iter().map(|b| b.boots).collect::<Vec<_>>()).unwrap_or_default();
    until(&e, &c, "boots first", |s, _| { let v = seen(s); v == [true, false, false] }).await;
    c.now(|w| w.bag = vec![3047]);
    until(&e, &c, "three items", |s, _| seen(s) == [false; 3]).await;
    // Sold again.
    c.now(|w| w.bag.clear());
    until(&e, &c, "boots again", |s, _| seen(s).first() == Some(&true)).await;
}

/// In ARAM Blitzcrank is built as a tank here, which makes that a second way to build it as a support.
#[tokio::test(flavor = "multi_thread")] #[ignore]
async fn way() {
    let c = Client::open().await;
    let (_app, e) = engine_with(&c, &[("b153", &[7, 3111, 8, 9])]).await;
    let titles = |w: &World| w.sets["itemSets"].as_array().unwrap().iter().map(|s| s["title"].as_str().unwrap().to_string()).collect::<Vec<_>>();
    let (usual, tank) = (["Peel: Usual Blitzcrank", "Peel: Tank Blitzcrank", "My own"], ["Peel: Tank Blitzcrank", "Peel: Usual Blitzcrank", "My own"]);
    let shows = |s: &State, name: &str, why: &str| s.select.as_ref().is_some_and(|x| x.shop == "saved" && x.ways.get(x.way).is_some_and(|w| w.name == name) && x.way_why == why);
    c.now(|w| { w.phase = "ChampSelect"; w.champ = 53; w.foe = 89; });
    until(&e, &c, "the usual one by itself", |s, w| shows(s, "Usual", "The usual build") && titles(w) == usual).await;
    // Meant for another champion, or for a build that is gone.
    for (champ, name) in [(89, "Tank"), (53, "Lethality")] { e.choose_way(champ, name).await; }
    assert!(e.state.lock().unwrap().select.as_ref().is_some_and(|x| x.way == 0 && x.way_why == "The usual build"));
    e.choose_way(53, "Tank").await;
    until(&e, &c, "yours on top", |s, w| shows(s, "Tank", "") && titles(w) == tank).await;
    // Another opponent, and another champion in between, change nothing about it.
    c.now(|w| w.foe = 0);
    until(&e, &c, "no opponent", |s, _| s.select.as_ref().is_some_and(|x| x.foe == 0)).await;
    until(&e, &c, "yours all the same", |s, w| shows(s, "Tank", "") && titles(w) == tank).await;
    c.now(|w| w.champ = 89);
    until(&e, &c, "someone else's build", |_, w| titles(w)[0].ends_with("Leona")).await;
    c.now(|w| { w.champ = 53; w.foe = 89; });
    until(&e, &c, "still yours", |s, w| shows(s, "Tank", "") && titles(w) == tank).await;
    // Another app brings back an older list, with the same pages in another order.
    c.now(|w| { let l = w.sets["itemSets"].as_array_mut().unwrap(); l.swap(0, 1); (l[0]["sortrank"], l[1]["sortrank"]) = (json!(2), json!(1)); });
    until(&e, &c, "put back", |_, w| titles(w) == tank).await;
    // Too late, and it says so.
    c.now(|w| w.phase = "GameStart");
    until(&e, &c, "loading", |s, _| s.phase == "loading").await;
    e.choose_way(53, "Usual").await;
    nap(300).await;
    let said = e.state.lock().unwrap().select.as_ref().map(|x| x.shop.clone());
    assert!(c.look(|w| titles(w)) == tank && said.as_ref().is_none_or(|x| x.starts_with("Champion select is over")), "{said:?} {:?}", c.look(|w| titles(w)));
    // The next champion select starts with Peel's own choice again.
    c.now(|w| w.phase = "Lobby");
    until(&e, &c, "left", |s, _| s.phase == "idle" && s.select.is_none()).await;
    c.now(|w| { w.phase = "ChampSelect"; w.id += 1; });
    until(&e, &c, "the usual one again", |s, w| shows(s, "Usual", "The usual build") && titles(w) == usual).await;
    // With the setting off there is nothing to choose.
    let old = e.settings.read().unwrap().clone();
    e.settings.write().unwrap().item_sets = false;
    e.settings_changed(&old);
    until(&e, &c, "only the usual one", |s, _| s.select.as_ref().is_some_and(|x| x.ways.len() == 1)).await;
    e.choose_way(53, "Tank").await;
    nap(300).await;
    assert_eq!(c.look(|w| titles(w)), usual);
}

/// What players buy against your opponent decides, all the way from the stats to League's shop.
#[tokio::test(flavor = "multi_thread")] #[ignore]
async fn matchup() {
    let c = Client::open().await;
    let (_app, e) = engine_with(&c, &[("b153", &[7, 3111, 8, 9]), ("lUTILITY53v89", &[7, 8, 9])]).await;
    let first = |w: &World| w.sets["itemSets"][0]["title"].as_str().unwrap().to_string();
    let shows = |s: &State, name: &str, why: &str| s.select.as_ref().is_some_and(|x| x.shop == "saved" && x.ways.get(x.way).is_some_and(|w| w.name == name) && x.way_why == why);
    c.now(|w| { w.phase = "ChampSelect"; w.champ = 53; });
    until(&e, &c, "nobody to go by", |s, w| shows(s, "Usual", "The usual build") && first(w) == "Peel: Usual Blitzcrank").await;
    c.now(|w| w.foe = 89);
    until(&e, &c, "what works against Leona", |s, w| shows(s, "Tank", "The usual build against Leona") && first(w) == "Peel: Tank Blitzcrank").await;
}

/// On Windows the pages are files in League's own folder, above those of Blitz, and they are gone after the game.
#[tokio::test(flavor = "multi_thread")] #[ignore]
async fn shelf() {
    // A Mac guards that folder, so the client's list is used there.
    if !cfg!(windows) { return; }
    let dir = data_dir().join("Config/Global/Recommended");
    std::fs::create_dir_all(&dir).unwrap();
    // Left behind by a Peel that was closed in the middle of a game, and a page of Blitz.
    let blitz = json!({ "title": "Blitz: Crit Smolder", "priority": true, "sortrank": 1_000_000_000 }).to_string();
    for (name, text) in [("peel-0.json", r#"{"title":"Peel: AP Vel'Koz"}"#), ("peel-3.json", "{}"), ("!!!blitz-0.json", &blitz)] { std::fs::write(dir.join(name), text).unwrap(); }
    // As the shop shows them: by the names of the files.
    let shop = || {
        let mut v: Vec<(String, String)> = std::fs::read_dir(&dir).unwrap().filter_map(|f| { let p = f.ok()?.path(); let v: Value = serde_json::from_str(&std::fs::read_to_string(&p).ok()?).ok()?; Some((p.file_name()?.to_str()?.to_uppercase(), v["title"].as_str().unwrap_or("").to_string())) }).collect();
        v.sort(); v.into_iter().map(|x| x.1).collect::<Vec<_>>()
    };
    let list = |w: &World| w.sets["itemSets"].as_array().unwrap().iter().map(|s| s["title"].as_str().unwrap().to_string()).collect::<Vec<_>>();
    let c = Client::open().await;
    // An older Peel put its pages in the client's list.
    c.now(|w| { w.phase = "Matchmaking"; w.sets["itemSets"].as_array_mut().unwrap().insert(0, json!({ "title": "Peel: Vi", "sortrank": 1 })); });
    let (_app, e) = engine_with(&c, &[("b153", &[7, 3111, 8, 9])]).await;
    until(&e, &c, "nothing left behind", |_, _| shop() == ["Blitz: Crit Smolder"]).await;
    let (usual, tank) = (["Peel: Usual Blitzcrank", "Peel: Tank Blitzcrank", "Blitz: Crit Smolder"], ["Peel: Tank Blitzcrank", "Peel: Usual Blitzcrank", "Blitz: Crit Smolder"]);
    let saved = |s: &State| s.select.as_ref().is_some_and(|x| x.shop == "saved");
    c.now(|w| { w.phase = "ChampSelect"; w.champ = 53; w.foe = 89; });
    until(&e, &c, "above Blitz, and nowhere twice", |s, w| saved(s) && shop() == usual && list(w) == ["My own"]).await;
    e.choose_way(53, "Tank").await;
    until(&e, &c, "yours on top", |s, _| saved(s) && shop() == tank).await;
    // Another champion has its own pages only.
    c.now(|w| w.champ = 89);
    until(&e, &c, "Leona's", |s, _| saved(s) && { let v = shop(); v[0].ends_with("Leona") && !v.iter().any(|t| t.ends_with("Blitzcrank")) }).await;
    c.now(|w| w.champ = 53);
    until(&e, &c, "yours again", |s, _| saved(s) && shop() == tank).await;
    // One that nothing is known about gets none, not those of the champion before.
    c.now(|w| w.champ = 300);
    until(&e, &c, "nobody else's", |_, _| shop() == ["Blitz: Crit Smolder"]).await;
    nap(2500).await;
    assert_eq!(shop(), ["Blitz: Crit Smolder"], "and they don't come back");
    c.now(|w| w.champ = 53);
    until(&e, &c, "yours once more", |s, _| saved(s) && shop() == tank).await;
    // Turned off, they go at once. Turned on again, they are back.
    let on = |yes: bool| { let old = e.settings.read().unwrap().clone(); e.settings.write().unwrap().item_sets = yes; e.settings_changed(&old); };
    on(false);
    until(&e, &c, "turned off", |_, _| shop() == ["Blitz: Crit Smolder"]).await;
    on(true);
    until(&e, &c, "turned on again", |s, _| saved(s) && shop() == tank).await;
    // Another app clears the folder and brings back an older list.
    std::fs::remove_file(dir.join("!!!!!!0-peel-0.json")).unwrap();
    c.now(|w| w.sets["itemSets"].as_array_mut().unwrap().insert(0, json!({ "title": "Peel: Vi" })));
    until(&e, &c, "put back", |_, w| shop() == tank && list(w) == ["My own"]).await;
    // They stay for the whole game, also when you have to reconnect.
    for phase in ["GameStart", "InProgress", "Reconnect"] { c.now(|w| w.phase = phase); nap(900).await; assert_eq!(shop(), tank, "{phase}"); }
    // And when League itself has crashed. Then it starts with nothing to say, before it takes you back into the game.
    c.world.lock().unwrap().phase = "None";
    let _ = c.wire.send(String::new());
    until(&e, &c, "offline", |s, _| s.phase == "offline").await;
    until(&e, &c, "back", |s, _| s.phase == "idle").await;
    nap(300).await;
    assert_eq!(shop(), tank, "League started again");
    c.now(|w| w.phase = "Reconnect");
    until(&e, &c, "in the game again", |s, _| s.phase == "game").await;
    assert_eq!(shop(), tank);
    c.now(|w| w.phase = "WaitingForStats");
    until(&e, &c, "gone after the game", |_, _| shop() == ["Blitz: Crit Smolder"]).await;
    assert_eq!(std::fs::read_to_string(dir.join("!!!blitz-0.json")).unwrap(), blitz);
    // After a dodge too. And the next champion select starts with Peel's own choice.
    c.now(|w| { w.phase = "ChampSelect"; w.id += 1; });
    until(&e, &c, "the usual one", |s, _| saved(s) && shop() == usual).await;
    c.now(|w| w.phase = "Matchmaking");
    until(&e, &c, "gone after a dodge", |_, _| shop() == ["Blitz: Crit Smolder"]).await;
    // Peel closed in the middle of an earlier game, and this champion select gets no pages that would take the place of the old ones.
    c.now(|w| w.phase = "InProgress");
    until(&e, &c, "a game", |s, _| s.phase == "game").await;
    e.settings.write().unwrap().item_sets = false;
    std::fs::write(dir.join("!!!!!!0-peel-2.json"), r#"{"title":"Peel: AP Vel'Koz"}"#).unwrap();
    c.now(|w| { w.phase = "ChampSelect"; w.id += 1; });
    until(&e, &c, "no old ones", |s, _| s.phase == "select" && shop() == ["Blitz: Crit Smolder"]).await;
    on(true);
    until(&e, &c, "your own", |s, _| saved(s) && shop() == usual).await;
    // Quitting in champion select: the client's list keeps them to your champion.
    e.leave().await;
    assert_eq!((shop(), c.look(list)), (vec!["Blitz: Crit Smolder".to_string()], ["Peel: Usual Blitzcrank", "Peel: Tank Blitzcrank", "My own"].map(String::from).to_vec()));
    c.now(|w| w.phase = "Matchmaking");
    until(&e, &c, "left", |s, _| s.phase == "queue").await;
    // A folder that can't be written to: then the client's list, as before.
    std::fs::create_dir(dir.join("!!!!!!0-peel-0.json")).unwrap();
    c.now(|w| { w.phase = "ChampSelect"; w.id += 1; w.sets["itemSets"].as_array_mut().unwrap().retain(|s| s["title"] == "My own"); });
    until(&e, &c, "in the list instead", |s, w| saved(s) && list(w) == ["Peel: Usual Blitzcrank", "Peel: Tank Blitzcrank", "My own"]).await;
    assert_eq!(shop(), ["Blitz: Crit Smolder"], "and nowhere twice");
}

#[tokio::test(flavor = "multi_thread")] #[ignore]
async fn early() {
    let c = Client::open().await;
    let other = json!({ "id": 2, "name": "Also mine", "selectedPerkIds": [8112, 8126, 8138, 8135, 8304, 8345, 5005, 5008, 5001] });
    c.now(|w| w.pages.push(other));
    let (_app, e) = engine(&c).await;
    let start = async || {
        c.now(|w| w.phase = "Lobby");
        until(&e, &c, "left", |s, _| s.phase == "idle" && s.select.is_none()).await;
        c.now(|w| { w.phase = "ChampSelect"; w.id += 1; (w.champ, w.hover, w.current) = (0, 53, 1); });
        until(&e, &c, "no champion yet", |s, _| s.select.as_ref().is_some_and(|x| x.champ == 0)).await;
        nap(300).await;
    };
    let lock = || c.now(|w| w.champ = 53);
    // Nothing touched, though League tells about the page once more.
    start().await;
    c.look(|w| c.tell_page(w));
    nap(300).await;
    lock();
    until(&e, &c, "ours", |s, w| all_saved(s, w) && uses(s, w, USUAL[0])).await;
    // Another page of yours, picked before you had a champion.
    start().await;
    c.pick(8112);
    nap(300).await;
    lock();
    until(&e, &c, "the page you picked", |s, _| runes(s) == "yours").await;
    nap(500).await;
    assert_eq!(c.look(|w| w.page().0), 8112);
    // The same page, with another rune in it.
    start().await;
    c.now(|w| w.pages[0]["selectedPerkIds"][3] = json!(8017));
    c.look(|w| c.tell_page(w));
    nap(300).await;
    lock();
    until(&e, &c, "the page you changed", |s, _| runes(s) == "yours").await;
    assert_eq!(c.look(|w| w.page().0), 8005);
    // One of ours is no such change, also after one of yours.
    start().await;
    c.pick(8112);
    nap(300).await;
    c.pick(USUAL[0]);
    nap(300).await;
    lock();
    until(&e, &c, "ours again", |s, w| uses(s, w, USUAL[0])).await;
    // League can make a page for the champion by itself, so that one isn't your choice.
    c.now(|w| w.pages.push(json!({ "id": 3, "name": "Recommended", "selectedPerkIds": [8010, 9111, 9104, 8014, 8304, 8345, 5005, 5008, 5001], "recommendationChampionId": 53 })));
    start().await;
    c.pick(8010);
    nap(300).await;
    lock();
    until(&e, &c, "ours after League's own", |s, w| uses(s, w, USUAL[0])).await;
    // Another app writes its own page the moment you lock in. As before, the last one to write decides.
    start().await;
    c.now(|w| { w.champ = 53; w.current = 2; });
    until(&e, &c, "ours after the other app's", |s, w| uses(s, w, USUAL[0])).await;
}

#[tokio::test(flavor = "multi_thread")] #[ignore]
async fn swift() {
    let c = Client::open().await;
    let (_app, e) = engine(&c).await;
    c.now(|w| { (w.queue, w.kind, w.skip, w.champ) = (480, "SWIFTPLAY", true, 53); w.phase = "ChampSelect"; });
    until(&e, &c, "a champion with runes", |s, _| s.select.as_ref().is_some_and(|x| x.champ == 53 && !x.runes.is_empty())).await;
    nap(700).await;
    assert_eq!((runes(&e.state.lock().unwrap()), c.look(|w| w.writes.iter().filter(|w| w.contains("/lol-perks/")).count())), ("off".into(), 0));
    e.choose_rune(0).await;
    until(&e, &c, "taken once you click it", |s, w| uses(s, w, USUAL[0])).await;
}

#[tokio::test(flavor = "multi_thread")] #[ignore]
async fn late_list() {
    let c = Client::open().await;
    let (_app, e) = engine(&c).await;
    c.now(|w| { w.offer = json!([{ "id": 4, "gameModes": ["URF"] }, { "id": 14, "gameModes": ["URF"] }, { "id": 3, "gameModes": ["URF"] }]); w.slow = vec![("GET /lol-game-data/assets/v1/summoner-spells.json", 1500)]; (w.queue, w.kind, w.role, w.champ, w.spells) = (900, "URF", "", 89, [4, 3]); w.phase = "ChampSelect"; });
    until(&e, &c, "a champion", |s, _| s.select.as_ref().is_some_and(|x| x.champ == 89)).await;
    c.now(|w| w.slow.clear());
    until(&e, &c, "set after all", |_, w| w.spells == [4, 14]).await;
}
