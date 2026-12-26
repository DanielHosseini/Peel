//! What professional players build, from Leaguepedia's public API. Its contents are free to use when it is named (CC BY-SA 3.0), so the page says where they are from.
use crate::{opgg::{HALF_DAY, in_shop}, statics::{Item, Statics, now_ms}, store::store};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::{collections::HashMap, time::Duration};

const URL: &str = "https://lol.fandom.com/api.php";
pub const KIND: &str = "pros-1";

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Game { /** "2026-11-08" */ pub day: String, pub player: String, pub team: String, pub foe: String, pub event: String, pub won: bool, pub kda: [i64; 3], pub keystone: i64, /** what was finished by the end */ pub items: Vec<i64> }
/// `items` and `keystones` are the most common ones, with the number of games.
#[derive(Debug, Clone, Default, PartialEq, Serialize)]
pub struct Pros { pub games: Vec<Game>, pub won: usize, pub items: Vec<(i64, usize)>, pub keystones: Vec<(i64, usize)> }
#[derive(Serialize, Deserialize)]
struct Kept { at: i64, games: Vec<Game> }

/// "Zeka (Kim Geon-woo)" is just Zeka on stage.
fn short(name: &str) -> String { name.split(" (").next().unwrap_or(name).trim().into() }
/// Items by their name. Other modes have copies of the same item under higher numbers.
fn by_name(s: &Statics) -> HashMap<&str, i64> {
    let mut out: HashMap<&str, i64> = HashMap::new();
    for i in s.items.values().filter(|i: &&Item| i.id < 100_000 && i.maps.contains(&11)) { let o = out.entry(&i.name).or_insert(i.id); *o = i.id.min(*o); }
    out
}
pub fn read(v: &Value, s: &Statics) -> Option<Vec<Game>> {
    let (items, runes): (_, HashMap<&str, i64>) = (by_name(s), s.runes.iter().map(|(id, r)| (r.name.as_str(), *id)).collect());
    Some(v["cargoquery"].as_array()?.iter().filter_map(|r| {
        let t = &r["title"];
        let (text, n) = (|k: &str| t[k].as_str().unwrap_or("").trim(), |k: &str| t[k].as_str().and_then(|x| x.parse().ok()).unwrap_or(0));
        let mut done: Vec<i64> = vec![];
        for i in text("Items").split(';').filter_map(|n| items.get(n.trim())).map(|i| in_shop(*i)).filter(|i| s.items.get(i).is_some_and(|i| i.finished)) { if !done.contains(&i) { done.push(i); } }
        // Boots last, so that the big items of all games stand below each other.
        done.sort_by_key(|i| s.items[i].boots);
        Some(Game { day: text("Date").get(..10)?.into(), player: Some(short(text("Player"))).filter(|p| !p.is_empty())?, team: short(text("Team")), foe: short(text("TeamVs")), event: text("Event").into(), won: text("Won") == "Yes",
            kda: [n("Kills"), n("Deaths"), n("Assists")], keystone: runes.get(text("KeystoneRune")).copied().unwrap_or(0), items: done })
    }).collect())
}
fn count(all: impl Iterator<Item = i64>) -> Vec<(i64, usize)> {
    let mut n: HashMap<i64, usize> = HashMap::new();
    for i in all.filter(|i| *i > 0) { *n.entry(i).or_default() += 1; }
    let mut v: Vec<_> = n.into_iter().collect();
    v.sort_by_key(|x| (std::cmp::Reverse(x.1), x.0));
    v
}
/// The six most common items, with one pair of boots at most, as in a real inventory. What is finished in fewer than one in ten games says nothing.
pub fn sum(games: Vec<Game>, boots: impl Fn(i64) -> bool) -> Pros {
    let mut feet = 0;
    let items = count(games.iter().flat_map(|g| g.items.iter().copied())).into_iter().filter(|x| x.1 * 10 >= games.len() && (!boots(x.0) || { feet += 1; feet == 1 })).take(6).collect();
    Pros { won: games.iter().filter(|g| g.won).count(), items, keystones: count(games.iter().map(|g| g.keystone)).into_iter().take(3).collect(), games }
}

/// The newest games in the big leagues and at Worlds. Asked for only when you open the pro games of a champion, and at most once a day for each.
pub async fn games(s: &Statics, champ: i64) -> Result<Pros, String> {
    // One at a time: whoever comes back while the site is still answering finds that answer in the database.
    static ONE: tokio::sync::Mutex<()> = tokio::sync::Mutex::const_new(());
    let _one = ONE.lock().await;
    let c = s.champs.get(&champ).ok_or("Peel doesn’t know that champion yet.")?;
    let (id, old) = (champ.to_string(), store().get::<Kept>(KIND, &champ.to_string()));
    let done = |g: Vec<Game>| Ok(sum(g, |i| s.items.get(&i).is_some_and(|i| i.boots)));
    if let Some(k) = &old { if (0..2 * HALF_DAY).contains(&(now_ms() - k.at)) { return done(k.games.clone()); } }
    match ask(s, &c.name).await {
        Ok(g) => { store().put(KIND, &id, &Kept { at: now_ms(), games: g.clone() }); done(g) }
        Err(e) => old.map_or(Err(e), |k| done(k.games)),
    }
}
async fn ask(s: &Statics, name: &str) -> Result<Vec<Game>, String> {
    let late = |_| "Couldn’t load pro games. Check your internet connection and try again.".to_string();
    // The site turns away programs that say nothing about themselves. This says no more than that it is one.
    let http = reqwest::Client::builder().https_only(true).redirect(reqwest::redirect::Policy::none()).user_agent("Mozilla/5.0 (compatible; lol-companion)").timeout(Duration::from_secs(20)).build().unwrap();
    let r = http.get(URL).query(&[("action", "cargoquery"), ("format", "json"), ("limit", "50"), ("tables", "ScoreboardPlayers=P,Tournaments=T"), ("join_on", "P.OverviewPage=T.OverviewPage"),
        ("fields", "P.Link=Player,P.Items,P.KeystoneRune,P.PlayerWin=Won,P.Team,P.TeamVs,P.Kills,P.Deaths,P.Assists,P.DateTime_UTC=Date,T.StandardName=Event"),
        ("where", &format!("P.Champion=\"{}\" AND T.TournamentLevel=\"Primary\"", name.replace('"', ""))), ("order_by", "P.DateTime_UTC DESC")]).send().await.map_err(late)?;
    let v: Value = r.json().await.map_err(late)?;
    if v["error"]["code"] == "ratelimited" { return Err("Leaguepedia is busy right now. Try again in a minute.".into()); }
    read(&v, s).ok_or_else(|| "Couldn’t load pro games right now. Try again in a minute.".into())
}
