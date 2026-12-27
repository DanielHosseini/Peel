//! Champion statistics from OP.GG's public data service. Only the champions in your current draft and the one whose page
//! you open are asked for, and answers are kept in the database so the next time starts with them.
use crate::{statics::{Champ, Statics, now_ms, patch_of, plain}, store::store};
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value, json};
use std::{collections::{HashMap, HashSet}, sync::{Mutex, RwLock, }, time::{Duration, Instant}};

const URL: &str = "https://mcp-api.op.gg/mcp";
pub const KIND: &str = "opgg-12";
pub const HALF_DAY: i64 = 12 * 3600 * 1000;
/// An answer stays good for as long as the patch had been out when it was given, and for at least half a day. The first days rest on few games,
/// and later the numbers hardly move. An answer from the future means the clock was wrong, so it is asked for again.
pub fn good(at: i64, since: i64, now: i64) -> bool { (0..(at - since).max(HALF_DAY)).contains(&(now - at)) }
/// Pause before asking again: 5 seconds, then twice as long each time, up to 3 minutes.
fn pause(tries: u32) -> Duration { Duration::from_secs((5u64 << tries.min(6).saturating_sub(1)).min(180)) }
/// The client's name for each lane, and OP.GG's.
pub const LANES: [(&str, &str); 5] = [("TOP", "top"), ("JUNGLE", "jungle"), ("MIDDLE", "mid"), ("BOTTOM", "adc"), ("UTILITY", "support")];
fn lane_name(role: &str) -> Result<&'static str, String> { LANES.iter().find(|l| l.0 == role).map(|l| l.1).ok_or_else(|| "no lane".into()) }

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
pub struct RunePage { pub primary: i64, pub sub: i64, pub perks: Vec<i64> }
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
pub struct RuneStat { pub page: RunePage, pub games: i64, pub wins: i64 }
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
pub struct Rate { pub champ: i64, pub games: i64, pub wins: i64, /** share of this champion's games in this lane */ #[serde(default)] pub role: f64,
    /** how strong it is: 0 stands out, 1 is great, 5 is weak. `place` orders champions of one tier */ #[serde(default)] pub tier: Option<i64>, #[serde(default)] pub place: i64, #[serde(default)] pub picked: f64, #[serde(default)] pub banned: f64 }

/// How one champion is played: in one lane on the Rift, or in ARAM.
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
pub struct Build { pub games: i64, pub rate: f64, pub runes: Option<RuneStat>, pub items: Vec<i64>, pub used: HashMap<i64, f64>, pub skills: String, /** what most players buy first */ #[serde(default)] pub start: Vec<i64>,
    /// Place among all champions, 1 is best. 0 is unknown.
    #[serde(default)] pub rank: i64, /** ways to play it, most common first */ #[serde(default)] pub styles: Vec<Style>,
    /** the two summoner spells most players take, when enough of them do */ #[serde(default)] pub spells: Vec<i64>,
    /** ability combos: the name and the YouTube video that shows it */ #[serde(default)] pub combos: Vec<(String, String)>,
    /** the teammates it wins most with, a few for each lane. None in ARAM */ #[serde(default)] pub with: Vec<Mate>, /** "AP", "AD" or "BOTH" */ #[serde(default)] pub damage: String }
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
pub struct Mate { pub role: String, pub champ: i64, pub games: i64, pub wins: i64 }
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
pub struct Style { pub name: String, pub games: i64, pub wins: i64 }
/// One champion in one lane against one opponent. `counters` covers every opponent, seen from the champion's side.
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
pub struct Lane { pub counters: Vec<Rate>, pub runes: Vec<RuneStat>, pub used: HashMap<i64, f64>, /** how many games the items in `used` are from */ #[serde(default)] pub games: i64, pub tip: String,
    /** the champion in this lane over the last patches, oldest first */ #[serde(default)] pub trend: Vec<Patch>, /** from and until which minute, 0 for no end, and how many of the games that end then are won */ #[serde(default)] pub lengths: Vec<(i64, i64, f64)> }
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
pub struct Patch { /** "26.24", as players say it */ pub name: String, pub rate: f64, pub picked: f64, pub banned: f64 }
pub type Tiers = HashMap<String, Vec<Rate>>;

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum Want { Tiers, /** what the cards offered to this champion say */ Cards(i64), Build { aram: bool, role: String, champ: i64 }, Lane { role: String, champ: i64, foe: i64 } }
impl Want {
    pub fn build(aram: bool, role: &str, champ: i64) -> Self { Want::Build { aram, role: if aram { String::new() } else { role.into() }, champ } }
    pub fn lane(role: &str, champ: i64, foe: i64) -> Self { Want::Lane { role: role.into(), champ, foe } }
    fn key(&self) -> String { match self { Want::Tiers => "tiers".into(), Want::Cards(c) => format!("c{c}"), Want::Build { aram, role, champ } => format!("b{}{role}{champ}", *aram as u8), Want::Lane { role, champ, foe } => format!("l{role}{champ}v{foe}") } }
}

#[derive(Clone, Serialize, Deserialize)]
enum Data { Tiers(Tiers), Cards(HashMap<i64, String>), Build(Build), Lane(Lane) }
#[derive(Clone, Serialize, Deserialize)]
struct Kept { at: i64, data: Data }
/// `patch` is like "16.24", and `since` is when Peel first saw it. In the database every answer has its own row, and this has the one without a name.
#[derive(Default, Serialize, Deserialize)]
struct Disk { patch: String, since: i64, #[serde(skip)] kept: HashMap<String, Kept> }
fn blank(patch: String) -> Disk { Disk { patch, since: now_ms(), ..Default::default() } }

pub struct Opgg { http: reqwest::Client, kept: RwLock<Disk>, busy: Mutex<HashSet<String>>, failed: Mutex<HashMap<String, (Instant, u32)>>,
    /// Which answers still have to go to the database. An empty name stands for a new patch, so all of it. And a lock so that only one writer runs at a time.
    unsaved: Mutex<HashSet<String>>, saving: Mutex<()> }

impl Opgg {
    /// `version` is Data Dragon's, which can be days behind the game. What was kept knows better when the client has told a newer patch.
    pub fn new(version: &str) -> Self {
        let (now, patch) = (patch_of(version), patch_of(version).map_or(version.into(), |p| format!("{}.{}", p.0, p.1)));
        let disk = store().get::<Disk>(KIND, "").filter(|d| d.patch == patch || now.is_some() && patch_of(&d.patch) > now).map(|d| Disk { kept: store().all(KIND).into_iter().collect(), ..d });
        let unsaved = Mutex::new(if disk.is_none() { [String::new()].into() } else { HashSet::new() });
        let http = reqwest::Client::builder().https_only(true).redirect(reqwest::redirect::Policy::none()).timeout(Duration::from_secs(8)).pool_idle_timeout(Duration::from_secs(300)).build().unwrap();
        Self { http, kept: RwLock::new(disk.unwrap_or_else(|| blank(patch))), busy: Default::default(), failed: Default::default(), unsaved, saving: Default::default() }
    }
    pub fn patch(&self) -> Option<(u32, u32)> { patch_of(&self.kept.read().unwrap().patch) }
    /// Takes in which patch it is, from the League client or from Data Dragon. If that is a new one, the old numbers are dropped and this returns true.
    /// The client is always right, even when it goes back a patch, as it does after the test server. Data Dragon only counts when it is ahead.
    /// Anything that isn't a version, or is a very different one, changes nothing.
    pub fn on_patch(&self, version: &str, client: bool) -> bool {
        let (Some(new), mut d) = (patch_of(version), self.kept.write().unwrap()) else { return false };
        let Some(old) = patch_of(&d.patch) else { return false };
        if new == old || new.0.abs_diff(old.0) > 1 || !(1..=40).contains(&new.1) || !client && new < old { return false; }
        *d = blank(format!("{}.{}", new.0, new.1));
        self.unsaved.lock().unwrap().insert(String::new());
        true
    }
    pub fn tiers(&self) -> Tiers { match self.kept.read().unwrap().kept.get("tiers") { Some(Kept { data: Data::Tiers(t), .. }) => t.clone(), _ => Tiers::new() } }
    pub fn build(&self, w: &Want) -> Option<Build> { match self.kept.read().unwrap().kept.get(&w.key())?.data { Data::Build(ref b) => Some(b.clone()), _ => None } }
    pub fn lane(&self, w: &Want) -> Option<Lane> { match self.kept.read().unwrap().kept.get(&w.key())?.data { Data::Lane(ref b) => Some(b.clone()), _ => None } }

    pub fn cards(&self, champ: i64) -> HashMap<i64, String> { match self.kept.read().unwrap().kept.get(&Want::Cards(champ).key()) { Some(Kept { data: Data::Cards(t), .. }) => t.clone(), _ => HashMap::new() } }

    fn resting(&self, key: &str) -> bool { self.failed.lock().unwrap().get(key).is_some_and(|t| t.0.elapsed() < pause(t.1)) }
    /// How long to wait before a failed question may be asked again.
    pub fn retry_in(&self, w: &Want) -> Option<Duration> { self.failed.lock().unwrap().get(&w.key()).map(|t| pause(t.1)) }
    /// Nothing to show yet, and an answer is still on its way.
    pub fn waiting(&self, w: &Want) -> bool { let k = w.key(); !self.kept.read().unwrap().kept.contains_key(&k) && !self.failed.lock().unwrap().contains_key(&k) }
    /// Claim what has to be fetched, so the same thing is never asked for twice at once. Old answers stay usable meanwhile.
    /// Without a lane there is no question for the Rift yet, and that is not OP.GG failing to answer.
    pub fn claim(&self, wants: Vec<Want>) -> Vec<Want> {
        let (kept, mut busy, now) = (self.kept.read().unwrap(), self.busy.lock().unwrap(), now_ms());
        wants.into_iter().filter(|w| !matches!(w, Want::Build { aram: false, role, .. } | Want::Lane { role, .. } if role.is_empty())).filter(|w| { let k = w.key(); kept.kept.get(&k).is_none_or(|x| !good(x.at, kept.since, now)) && !self.resting(&k) && busy.insert(k) }).collect()
    }
    /// Fetch one claimed thing. False means OP.GG could not be reached or did not understand.
    pub async fn fetch(&self, s: &Statics, w: &Want) -> bool {
        let got = self.ask(s, w).await;
        let k = w.key();
        let ok = got.is_ok();
        match got {
            Ok(data) => { self.failed.lock().unwrap().remove(&k); self.kept.write().unwrap().kept.insert(k.clone(), Kept { at: now_ms(), data }); self.unsaved.lock().unwrap().insert(k.clone()); }
            Err(_) => { let mut f = self.failed.lock().unwrap(); let n = f.get(&k).map_or(0, |t| t.1); f.insert(k.clone(), (Instant::now(), n + 1)); }
        }
        self.busy.lock().unwrap().remove(&k);
        ok
    }
    /// Called after every answer, but only the last of a batch writes, and only what is new. One at a time, so an older answer never comes last.
    pub fn save(&self) {
        let _one = self.saving.lock().unwrap();
        if !self.busy.lock().unwrap().is_empty() { return; }
        let new = std::mem::take(&mut *self.unsaved.lock().unwrap());
        if new.is_empty() { return; }
        let all = new.contains("");
        let rows: Vec<(String, String)> = { let d = self.kept.read().unwrap(); d.kept.iter().filter(|(k, _)| all || new.contains(*k)).map(|(k, v)| (k.clone(), serde_json::to_string(v).unwrap())).chain(all.then(|| (String::new(), serde_json::to_string(&*d).unwrap()))).collect() };
        if !store().put_all(KIND, &rows, all) { self.unsaved.lock().unwrap().extend(new); }
    }

    async fn ask(&self, s: &Statics, w: &Want) -> Result<Data, String> {
        let name = |c: i64| s.champs.get(&c).map(slug).ok_or("unknown champion");
        Ok(match w {
            Want::Tiers => {
                let f: Vec<String> = LANES.iter().map(|l| format!("data.positions.{}[].{{champion,play,win,role_rate,tier,rank,pick_rate,ban_rate}}", l.1)).collect();
                let t = read_tiers(&parse(&self.call("lol_list_lane_meta_champions", json!({ "position": "all", "desired_output_fields": f })).await?)?, s);
                if t.len() < 5 { return Err("incomplete tier list".into()); }
                Data::Tiers(t)
            }
            // Only the wording is used. OP.GG leaves its best augments out of this list, so its scores would mislead.
            Want::Cards(champ) => {
                let v = parse(&self.call("lol_list_aram_augments", json!({ "champion_id": champ, "desired_output_fields": ["data.augments[].{id,desc}"] })).await?)?;
                let t: HashMap<i64, String> = list(&v["data"]["augments"]).filter_map(|a| Some((a["id"].as_i64()?, plain(a["desc"].as_str()?).replace('?', "X")))).collect();
                if t.is_empty() { return Err("no cards".into()); }
                Data::Cards(t)
            }
            Want::Build { aram, role, champ } => {
                let f = ["data.summary.average_stats.{play,win_rate,rank}", "data.summary.roles",
                    "data.runes.{primary_page_id,primary_rune_ids[],secondary_page_id,secondary_rune_ids[],stat_mod_ids[],play,win}",
                    "data.summoner_spells.{ids[],play}", "data.starter_items.{ids[],play}", "data.core_items.{ids[],play}", "data.boots.{ids[],play,pick_rate}", "data.fourth_items[].{ids[],pick_rate,play}", "data.fifth_items[].{ids[],pick_rate,play}",
                    "data.sixth_items[].{ids[],pick_rate,play}", "data.last_items[].{ids[],pick_rate,play}", "data.skills.{order[],play}", "data.skill_combos[].{name,video_url}", "data.damage_type"];
                // Only the Rift has lanes to win with. It says nothing about your own, so that one is left out.
                let with = LANES.iter().filter(|l| !*aram && l.0 != role).map(|l| format!("data.synergies.{}[].{{synergy_champion_id,play,win}}", l.1));
                let f: Vec<String> = f.iter().map(|x| x.to_string()).chain(with).collect();
                let a = json!({ "game_mode": if *aram { "aram" } else { "ranked" }, "champion": name(*champ)?, "position": if *aram { "mid" } else { lane_name(role)? }, "desired_output_fields": f });
                let b = read_build(&parse(&self.call("lol_get_champion_analysis", a).await?)?).ok_or("no build")?;
                if hollow(&b) { return Err("incomplete".into()); }
                Data::Build(b)
            }
            Want::Lane { role, champ, foe } => {
                let a = json!({ "position": lane_name(role)?, "my_champion": name(*champ)?, "opponent_champion": name(*foe)? });
                let t = self.call("lol_get_lane_matchup_guide", a).await?;
                let v: Value = serde_json::from_str(&t[..t.rfind('}').ok_or("no answer")? + 1]).map_err(|e| e.to_string())?;
                // A rare matchup has empty lists and is an answer too. Without this there is none.
                if v["data"]["summary"].is_null() { return Err("no matchup".into()); }
                Data::Lane(read_lane(&v["data"]))
            }
        })
    }
    /// One player's most played ranked champions this season. Never kept, not even without their name: anyone could test whether a name they know is in there.
    pub async fn player(&self, name: &str, tag: &str, region: &str) -> Result<Value, String> {
        let f = ["data.summoner.most_champions.champion_stats[].{id,play,win}"];
        parse(&self.call("lol_get_summoner_profile", json!({ "game_name": name, "tag_line": tag, "region": region, "desired_output_fields": f })).await?)
    }
    async fn call(&self, tool: &str, args: Value) -> Result<String, String> {
        let body = json!({ "jsonrpc": "2.0", "id": 1, "method": "tools/call", "params": { "name": tool, "arguments": args } });
        let r = self.http.post(URL).header("Accept", "application/json, text/event-stream").json(&body).send().await.map_err(|e| e.to_string())?;
        if !r.status().is_success() { return Err(format!("status {}", r.status())); }
        let v: Value = r.json().await.map_err(|e| e.to_string())?;
        if v["result"]["isError"] == true { return Err("refused".into()); }
        v["result"]["content"][0]["text"].as_str().map(String::from).ok_or_else(|| v["error"]["message"].as_str().unwrap_or("no answer").into())
    }
}

pub fn slug(c: &Champ) -> String {
    let t: String = c.name.to_uppercase().chars().filter(|c| !matches!(c, '\'' | '.' | '’')).map(|c| if c.is_ascii_alphanumeric() { c } else { ' ' }).collect();
    t.split_whitespace().collect::<Vec<_>>().join("_")
}

fn ids(v: &Value) -> Vec<i64> { v.as_array().into_iter().flatten().filter_map(Value::as_i64).collect() }
/// Items nobody can buy, and the one in the shop that turns into them: the four that grow from a Tear, and boots from a quest.
const GROWN: [(i64, i64); 11] = [(3040, 3003), (3042, 3004), (3121, 3119), (2530, 2526), (3168, 3008), (3170, 3009), (3171, 3158), (3172, 3006), (3173, 3111), (3174, 3047), (3175, 3020)];
pub fn in_shop(i: i64) -> i64 { GROWN.iter().find(|g| g.0 == i).map_or(i, |g| g.1) }
fn bought(v: &Value) -> Vec<i64> { ids(v).into_iter().map(in_shop).collect() }
fn list(v: &Value) -> impl Iterator<Item = &Value> { v.as_array().into_iter().flatten() }

pub fn read_tiers(v: &Value, s: &Statics) -> Tiers {
    let by_name: HashMap<&str, i64> = s.champs.values().map(|c| (c.name.as_str(), c.id)).collect();
    LANES.iter().filter_map(|(role, lane)| {
        let rows: Vec<Rate> = list(&v["data"]["positions"][*lane]).filter_map(|r| Some(Rate { champ: *by_name.get(r["champion"].as_str()?)?, games: r["play"].as_i64()?, wins: r["win"].as_i64()?, role: r["role_rate"].as_f64().unwrap_or(0.0),
            tier: r["tier"].as_i64(), place: r["rank"].as_i64().unwrap_or(0), picked: r["pick_rate"].as_f64().unwrap_or(0.0), banned: r["ban_rate"].as_f64().unwrap_or(0.0) })).collect();
        (!rows.is_empty()).then(|| (role.to_string(), rows))
    }).collect()
}
fn read_runes(r: &Value) -> Option<RuneStat> {
    let perks = [ids(&r["primary_rune_ids"]), ids(&r["secondary_rune_ids"]), ids(&r["stat_mod_ids"])].concat();
    (perks.len() == 9).then(|| Some(RuneStat { page: RunePage { primary: r["primary_page_id"].as_i64()?, sub: r["secondary_page_id"].as_i64()?, perks }, games: r["play"].as_i64()?, wins: r["win"].as_i64()? }))?
}
/// The video's id from a YouTube address, or nothing. Only ids are kept, so nothing else can ever be opened.
fn video(url: &str) -> String { url.split_once("youtube.com/watch?v=").map(|x| x.1.split('&').next().unwrap_or("")).filter(|id| is_video(id)).unwrap_or("").into() }
pub fn is_video(id: &str) -> bool { id.len() == 11 && id.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_') }
/// Many games, but no runes or nothing to buy: the answer has a new shape. Then the one from before stays, which would otherwise be gone for days.
pub fn hollow(b: &Build) -> bool { b.games >= 1000 && (b.items.is_empty() || b.runes.is_none()) }
pub fn read_build(v: &Value) -> Option<Build> {
    let d = &v["data"];
    let avg = &d["summary"]["average_stats"];
    let games = avg["play"].as_i64()?;
    let later = ["fourth_items", "fifth_items", "sixth_items"];
    // In a rare lane, half of the players can be one person.
    let rows = |k: &str| list(&d[k]).filter(|r| r["play"].as_i64().is_none_or(|n| n >= 3));
    let boots = bought(&d["boots"]["ids"]);
    // The core is one exact set of three. In ARAM that can rest on a dozen games, and then the items players
    // most often finish with say more.
    let mut core = bought(&d["core_items"]["ids"]);
    if d["core_items"]["play"].as_i64().unwrap_or(0) < 300 { core = rows("last_items").flat_map(|r| bought(&r["ids"])).filter(|i| !boots.contains(i)).take(3).collect(); }
    // In the order you buy them: first item, boots, the rest of the core, then the most common later items.
    let mut items: Vec<i64> = vec![];
    let mut add = |i: i64| if items.len() < 6 && !items.contains(&i) { items.push(i) };
    core.first().into_iter().chain(&boots).chain(core.iter().skip(1)).for_each(|i| add(*i));
    // One from each later slot first, then whatever is left, so the row is always full.
    let mut picked = core.clone();
    for k in later { if let Some(i) = rows(k).flat_map(|r| bought(&r["ids"])).find(|i| !picked.contains(i)) { picked.push(i); add(i); } }
    for i in later.iter().flat_map(|k| rows(k)).flat_map(|r| bought(&r["ids"])) { add(i); }
    let mut used: HashMap<i64, f64> = HashMap::new();
    for r in later.iter().chain(&["last_items"]).flat_map(|k| rows(k)) { for i in bought(&r["ids"]) { let u = used.entry(i).or_default(); *u = u.max(r["pick_rate"].as_f64().unwrap_or(0.0)); } }
    for i in core.iter() { let u = used.entry(*i).or_default(); *u = u.max(0.3); }
    // How many take the usual pair says how much of a choice there is. A few dozen games don't.
    let worn = d["boots"]["pick_rate"].as_f64().filter(|_| d["boots"]["play"].as_i64() >= Some(100)).unwrap_or(0.3);
    for i in &boots { used.insert(*i, worn); }
    // The average is rounded to whole percents. The split by play style carries the exact counts.
    let (n, w) = list(&d["summary"]["roles"]).fold((0, 0), |a, r| (a.0 + r["stats"]["play"].as_i64().unwrap_or(0), a.1 + r["stats"]["win"].as_i64().unwrap_or(0)));
    let rate = if n * 2 > games { w as f64 / n as f64 } else { avg["win_rate"].as_f64().unwrap_or(0.5) };
    let word = |t: &str| t.chars().take(1).chain(t.to_lowercase().chars().skip(1)).map(|c| if c == '_' { ' ' } else { c }).collect::<String>();
    let mut styles: Vec<Style> = list(&d["summary"]["roles"]).filter_map(|r| Some(Style { name: word(r["name"].as_str()?), games: r["stats"]["play"].as_i64()?, wins: r["stats"]["win"].as_i64()? })).collect();
    styles.sort_by_key(|s| -s.games);
    let spells = if d["summoner_spells"]["play"].as_i64().unwrap_or(0) >= 100 { ids(&d["summoner_spells"]["ids"]) } else { vec![] };
    let combos = list(&d["skill_combos"]).filter_map(|c| Some((c["name"].as_str()?.trim().to_string(), video(c["video_url"].as_str().unwrap_or(""))))).filter(|c| !c.0.is_empty()).collect();
    let with = LANES.iter().flat_map(|l| list(&d["synergies"][l.1]).filter_map(|r| Some(Mate { role: l.0.into(), champ: r["synergy_champion_id"].as_i64()?, games: r["play"].as_i64()?, wins: r["win"].as_i64()? }))).collect();
    Some(Build { with, damage: d["damage_type"].as_str().unwrap_or("").into(), combos, spells, rank: avg["rank"].as_i64().unwrap_or(0), styles, start: ids(&d["starter_items"]["ids"]), games, rate, runes: read_runes(&d["runes"]), items, used,
        skills: list(&d["skills"]["order"]).filter_map(Value::as_str).collect() })
}
pub fn read_lane(d: &Value) -> Lane {
    let mut used = HashMap::new();
    // Too few games against this opponent say nothing about boots. Then the usual ones count.
    let worn = list(&d["boots"]).map(|r| r["play"].as_i64().unwrap_or(100)).sum::<i64>() >= 100;
    for r in list(&d["last_items"]).chain(list(&d["boots"]).filter(|_| worn)) { for i in bought(&r["ids"]) { let u: &mut f64 = used.entry(i).or_default(); *u = u.max(r["pick_rate"].as_f64().unwrap_or(0.0)); } }
    let games = list(&d["last_items"]).filter_map(|r| Some(r["play"].as_f64()? / r["pick_rate"].as_f64().filter(|p| *p > 0.0)?)).fold(0.0, f64::max).round() as i64;
    // No games of some length is not a win rate of 0%. It still says where the length before it ends.
    let ends: Vec<(i64, f64)> = list(&d["game_lengths"]).filter_map(|r| Some((r["game_length"].as_i64()?, r["rate"].as_f64().unwrap_or(0.0)))).collect();
    // Newest first, and win, pick and ban each on their own.
    let rate = |k: &str, v: &str| list(&d["trends"][k]).find(|r| r["version"] == v).and_then(|r| r["rate"].as_f64()).unwrap_or(0.0);
    let mut trend: Vec<Patch> = list(&d["trends"]["win"]).filter_map(|r| { let v = r["version"].as_str()?; let n = patch_of(v)?; Some(Patch { name: format!("{}.{}", n.0 + 10, n.1), rate: r["rate"].as_f64()?, picked: rate("pick", v), banned: rate("ban", v) }) }).collect();
    trend.reverse();
    Lane {
        trend, lengths: ends.iter().enumerate().filter(|(_, x)| x.1 > 0.0).map(|(i, x)| (x.0, ends.get(i + 1).map_or(0, |n| n.0), x.1)).collect(),
        counters: list(&d["counters"]).filter_map(|c| Some(Rate { champ: c["champion_id"].as_i64()?, games: c["play"].as_i64()?, wins: c["win"].as_i64()?, ..Default::default() })).collect(),
        runes: list(&d["runes"]).filter_map(read_runes).collect(), used, games, tip: d["opponent_champion_tip"].as_str().unwrap_or("").trim().into(),
    }
}

/// OP.GG answers in a compact form: `class A: x,y` lines, then `A(1,B("t",[2]))`. This turns it into JSON.
pub fn parse(t: &str) -> Result<Value, String> {
    let (mut classes, mut at): (HashMap<&str, Vec<&str>>, usize) = (HashMap::new(), 0);
    for line in t.split_inclusive('\n') {
        let l = line.trim();
        if let Some((name, fields)) = l.strip_prefix("class ").and_then(|l| l.split_once(':')) { classes.insert(name.trim(), fields.split(',').map(str::trim).collect()); }
        else if !l.is_empty() { break; }
        at += line.len();
    }
    let mut p = Reader { b: t.as_bytes(), t, i: at, classes: &classes, depth: 0 };
    p.value()
}
struct Reader<'a> { b: &'a [u8], t: &'a str, i: usize, classes: &'a HashMap<&'a str, Vec<&'a str>>, depth: usize }
impl Reader<'_> {
    fn space(&mut self) { while self.b.get(self.i).is_some_and(|c| c.is_ascii_whitespace()) { self.i += 1; } }
    fn many(&mut self, end: u8) -> Result<Vec<Value>, String> {
        self.i += 1; self.depth += 1;
        if self.depth > 40 { return Err("nested too deep".into()); }
        let mut out = vec![];
        loop {
            self.space();
            match self.b.get(self.i) { None => return Err("cut off".into()), Some(c) if *c == end => { self.i += 1; self.depth -= 1; return Ok(out); } Some(b',') => self.i += 1, _ => out.push(self.value()?) }
        }
    }
    fn value(&mut self) -> Result<Value, String> {
        self.space();
        let start = self.i;
        match self.b.get(self.i).ok_or("cut off")? {
            b'[' => Ok(Value::Array(self.many(b']')?)),
            b'"' => {
                self.i += 1;
                while *self.b.get(self.i).ok_or("cut off")? != b'"' { self.i += if self.b[self.i] == b'\\' { 2 } else { 1 }; }
                self.i += 1;
                serde_json::from_str(&self.t[start..self.i]).map_err(|e| e.to_string())
            }
            _ => {
                while self.b.get(self.i).is_some_and(|c| c.is_ascii_alphanumeric() || matches!(c, b'_' | b'-' | b'.' | b'+')) { self.i += 1; }
                let word = &self.t[start..self.i];
                if self.b.get(self.i) == Some(&b'(') {
                    let fields = self.classes.get(word).ok_or_else(|| format!("unknown shape {word}"))?;
                    let vals = self.many(b')')?;
                    return Ok(Value::Object(fields.iter().map(|f| f.to_string()).zip(vals).collect::<Map<_, _>>()));
                }
                if word.is_empty() { return Err(format!("unexpected text at {start}")); }
                serde_json::from_str(word).map_err(|_| format!("unexpected {word}"))
            }
        }
    }
}

/// Which lane each champion is in. The client never says for enemies, and its labels can be wrong, so this
/// weighs every way of placing them together: Ahri and Yasuo can't both be mid.
pub fn lanes(team: &[i64], t: &Tiers) -> Vec<&'static str> {
    let share: Vec<[f64; 5]> = team.iter().map(|c| std::array::from_fn(|l| t.get(LANES[l].0).and_then(|r| r.iter().find(|r| r.champ == *c)).map_or(0.004, |r| r.role.max(0.004)).ln())).collect();
    fn go(i: usize, share: &[[f64; 5]], used: u8, sum: f64, now: &mut Vec<usize>, best: &mut (f64, Vec<usize>)) {
        if i == share.len() { if sum > best.0 { *best = (sum, now.clone()); } return; }
        for l in 0..5 { if used & (1 << l) == 0 { now.push(l); go(i + 1, share, used | (1 << l), sum + share[i][l], now, best); now.pop(); } }
    }
    let mut best = (f64::MIN, vec![]);
    if team.len() <= 5 { go(0, &share, 0, 0.0, &mut vec![], &mut best); }
    if best.1.is_empty() { return vec![""; team.len()]; }
    best.1.into_iter().map(|l| LANES[l].0).collect()
}
pub fn main_lane(champ: i64, t: &Tiers) -> &'static str { if !t.values().flatten().any(|r| r.champ == champ) { return ""; } lanes(&[champ], t).first().copied().unwrap_or("") }
