//! Riot's Live Client Data API: what the running game chooses to share on 127.0.0.1:2999.
use crate::statics::Statics;
use serde_json::Value;

#[derive(Debug, Clone, Default)]
pub struct Player { pub champ: i64, pub ours: bool, pub me: bool, pub level: i64, pub dead: bool, pub items: Vec<i64>, pub gold: i64, pub kills: i64, pub deaths: i64, pub assists: i64, pub cs: i64, pub role: String, /** the keystone and the second tree */ pub runes: Vec<i64> }
#[derive(Debug, Clone, Default)]
pub struct Live { pub mode: String, pub time: f64, pub players: Vec<Player>, pub skills: [i64; 4], pub level: i64, /** known only in the last seconds */ pub won: Option<bool>, /** the Magical Footwear rune brings your first boots at minute 12 or a little sooner, and until then you can't buy any */ pub barefoot: bool,
    /// Dragons, Barons and the like that were killed: what, when, and whether by your team. None when a minion or tower got it.
    pub kills: Vec<(&'static str, f64, Option<bool>)>,
    /// Inhibitors that are down: which one, by its number in `hud::INHIBS`, and when it fell.
    pub inhibs: Vec<(usize, f64)> }

impl Live {
    /// The game can answer while it is still loading. Its clock only runs once everyone is in.
    pub fn started(&self) -> bool { self.time >= 1.0 }
}

pub fn base() -> String { std::env::var("PEEL_LIVE").unwrap_or_else(|_| "https://127.0.0.1:2999".into()) }

/// Which inhibitor it is, as in `hud::INHIBS`. The game calls them `Inhib_TOrder_L2_P1_2669080337`, with L0 for the bottom lane, and one recording has `T200` for the red side. In Riot's own description it is still the older `Barracks_T1_L1`, with R, C and L for bottom, middle and top.
fn inhib(name: &str) -> Option<usize> {
    let mut p = name.split('_');
    let (kind, side) = (p.next()?, match p.next()? { "TOrder" | "T100" | "T1" => 0, "TChaos" | "T200" | "T2" => 3, _ => return None });
    Some(side + match (kind, p.next()?) { ("Inhib", "L0") | ("Barracks", "R1") => 0, ("Inhib", "L1") | ("Barracks", "C1") => 1, ("Inhib", "L2") | ("Barracks", "L1") => 2, _ => return None })
}

/// Your level and the points in each ability.
pub fn points(ap: &Value) -> (i64, [i64; 4]) { (ap["level"].as_i64().unwrap_or(1), ["Q", "W", "E", "R"].map(|k| ap["abilities"][k]["abilityLevel"].as_i64().unwrap_or(0).max(0))) }

pub fn parse(v: &Value, s: &Statics) -> Option<Live> {
    let ap = &v["activePlayer"];
    let me = ap["riotId"].as_str().or(ap["summonerName"].as_str())?;
    let all = v["allPlayers"].as_array()?;
    let is_me = |p: &Value| p["riotId"].as_str() == Some(me) || p["summonerName"].as_str() == Some(me);
    let team = all.iter().find(|p| is_me(p))?["team"].as_str()?;
    let players: Vec<Player> = all.iter().map(|p| {
        let raw = p["rawChampionName"].as_str().unwrap_or("").rsplit('_').next().unwrap_or("");
        let champ = s.champ_by_key(raw).or_else(|| s.champs.values().find(|c| Some(c.name.as_str()) == p["championName"].as_str())).map(|c| c.id).unwrap_or(0);
        let own = p["items"].as_array().cloned().unwrap_or_default();
        let gold = own.iter().map(|i| {
            let id = i["itemID"].as_i64().unwrap_or(0);
            s.items.get(&id).map(|x| x.gold).unwrap_or_else(|| i["price"].as_i64().unwrap_or(0)) * i["count"].as_i64().unwrap_or(1)
        }).sum();
        let n = |k: &str| p["scores"][k].as_i64().unwrap_or(0);
        Player { champ, ours: p["team"].as_str() == Some(team), me: is_me(p), level: p["level"].as_i64().unwrap_or(1), dead: p["isDead"].as_bool().unwrap_or(false),
            items: own.iter().filter_map(|i| i["itemID"].as_i64()).collect(), gold, kills: n("kills"), deaths: n("deaths"), assists: n("assists"), cs: n("creepScore"),
            role: p["position"].as_str().unwrap_or("").to_uppercase(),
            runes: ["keystone", "secondaryRuneTree"].iter().filter_map(|k| p["runes"][*k]["id"].as_i64()).filter(|r| *r > 0).collect() }
    }).collect();
    let ours = |name: &Value| { let n = name.as_str()?; let p = all.iter().find(|p| ["riotIdGameName", "summonerName", "riotId"].iter().any(|k| p[*k].as_str() == Some(n)))?; Some(p["team"].as_str() == Some(team)) };
    let kills = v["events"]["Events"].as_array().into_iter().flatten().filter_map(|e| {
        let what = match e["EventName"].as_str()? { "DragonKill" if e["DragonType"] == "Elder" => "Elder", "DragonKill" => "Dragon", "BaronKill" => "Baron", _ => return None };
        Some((what, e["EventTime"].as_f64()?, ours(&e["KillerName"]).or_else(|| ours(&e["Assisters"][0]))))
    }).collect();
    let mut inhibs: Vec<(usize, f64)> = vec![];
    for e in v["events"]["Events"].as_array().into_iter().flatten() {
        let (Some(i), Some(at)) = (e["InhibKilled"].as_str().or(e["InhibRespawned"].as_str()).and_then(inhib), e["EventTime"].as_f64()) else { continue };
        inhibs.retain(|x| x.0 != i);
        if e["EventName"] == "InhibKilled" { inhibs.push((i, at)); }
    }
    let (level, skills) = points(ap);
    let time = v["gameData"]["gameTime"].as_f64().unwrap_or(0.0);
    let barefoot = time < 720.0 && ap["fullRunes"]["generalRunes"].as_array().into_iter().flatten().any(|r| r["id"] == 8304) && !players.iter().any(|p| p.me && p.items.iter().any(|i| s.items.get(i).is_some_and(|i| i.boots)));
    Some(Live { barefoot, kills, inhibs, mode: v["gameData"]["gameMode"].as_str().unwrap_or("").into(),
        time, players, skills, level,
        won: v["events"]["Events"].as_array().into_iter().flatten().find(|e| e["EventName"] == "GameEnd").and_then(|e| e["Result"].as_str()).map(|r| r == "Win") })
}
