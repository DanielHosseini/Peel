//! Your own games, kept on this computer. The client only remembers so many, so what it once told stays here and your record grows.
use crate::{report::{self, Look, Seen}, store::store};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::HashMap;

/// How far back to ask the client, and how many to show. The database keeps the older ones too.
pub const ASK: usize = 200;
const KEEP: usize = 2000;
/// How many of the newest games say how you play. Longer ago says little about today.
const STUDY: usize = 60;

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Past { pub id: i64, /** when it started, in ms */ pub at: i64, /** see `kind` */ pub mode: String, pub champ: i64, pub won: bool, /** ended too early to count for anyone */ pub remake: bool,
    pub kda: [i64; 3], pub secs: i64, pub damage: i64, pub cs: i64, pub items: Vec<i64>, /** from the whole game, read once and later */ pub seen: Option<Seen> }

impl Past {
    /// Says something about how you play: long enough, two teams, and you were there.
    fn fair(&self) -> bool { !self.remake && self.damage > 0 && !matches!(self.mode.as_str(), "arena" | "other") }
}

/// What a player calls the mode: solo, flex, normal, classic, aram, mayhem, arena, or other for bots, customs and short events.
pub fn kind(queue: i64, game_mode: &str) -> &'static str {
    match queue {
        420 => "solo", 440 => "flex", 0 | 830..=899 | 3140 | 4311..=4399 => "other",
        _ => match crate::engine::mode_of(queue, game_mode).0 { "rift" => "normal", m => m },
    }
}

/// The client's list holds only your own numbers of each game.
pub fn read(v: &Value) -> Vec<Past> {
    v["games"]["games"].as_array().into_iter().flatten().filter_map(|g| {
        let p = &g["participants"][0];
        let n = |k: &str| p["stats"][k].as_i64().unwrap_or(0);
        let secs = g["gameDuration"].as_i64()?;
        Some(Past { id: g["gameId"].as_i64()?, at: g["gameCreation"].as_i64()?, mode: kind(g["queueId"].as_i64().unwrap_or(0), g["gameMode"].as_str().unwrap_or("")).into(), champ: p["championId"].as_i64()?,
            won: p["stats"]["win"].as_bool()?, remake: p["stats"]["gameEndedInEarlySurrender"] == true || secs < 300, kda: [n("kills"), n("deaths"), n("assists")], secs,
            damage: n("totalDamageDealtToChampions"), cs: n("totalMinionsKilled") + n("neutralMinionsKilled"), items: (0..6).map(|i| n(&format!("item{i}"))).filter(|i| *i > 0).collect(), seen: None })
    }).collect()
}

/// One account. Peel shows the one that was last logged in.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Me { /** newest first */ pub games: Vec<Past>, /** everything the client had was read once */ pub whole: bool, pub points: HashMap<i64, i64>, pub rank: String }
impl Me {
    /// Won and played on a champion, remakes left out. ARAM and Mayhem count together, and apart from Summoner's Rift.
    pub fn record(&self, champ: i64, aram: bool) -> Option<[i64; 2]> {
        let kinds: &[&str] = if aram { &["aram", "mayhem"] } else { &["solo", "flex", "normal"] };
        let r = self.games.iter().filter(|g| g.champ == champ && !g.remake && kinds.contains(&g.mode.as_str())).fold([0, 0], |r, g| [r[0] + g.won as i64, r[1] + 1]);
        (r[1] > 0).then_some(r)
    }
    /// How you play in each mode, in all of them together, and in all with lanes (`rift`), which is what champion select goes by. Arena has other teams, so it is left out.
    pub fn looks(&self) -> HashMap<&str, Look> {
        let mut kinds: Vec<&str> = self.games.iter().map(|g| g.mode.as_str()).collect();
        kinds.extend(["all", "rift"]); kinds.sort_unstable(); kinds.dedup();
        kinds.into_iter().map(|k| (k, report::look(&self.games.iter().filter(|g| (k == "all" || g.mode == k || k == "rift" && matches!(g.mode.as_str(), "solo" | "flex" | "normal")) && g.fair()).take(STUDY).filter_map(|g| Some((g.seen.as_ref()?, g.kda[1], !matches!(g.mode.as_str(), "aram" | "mayhem")))).collect::<Vec<_>>()))).collect()
    }
    /// Add what is new. True when something was.
    pub fn add(&mut self, new: Vec<Past>) -> bool {
        let before = self.games.len();
        for g in new { if !self.games.iter().any(|o| o.id == g.id) { self.games.push(g); } }
        self.games.sort_by_key(|g| -g.at);
        let more = self.games.len() > before;
        self.games.truncate(KEEP);
        more
    }
    /// One page of the client's list, which starts at game number `from`. True when there is nothing more to read.
    /// `before` is the first game of the previous page, `known` whether everything had been read before this round.
    pub fn take(&mut self, page: Vec<Past>, from: usize, before: i64, known: bool) -> bool {
        // Past the end the client gives nothing, or the same page again.
        let end = page.is_empty() || page[0].id == before;
        let new = self.add(page);
        // Only whole again once the pages meet, or a round that was cut short would leave a hole.
        self.whole = end || from + 20 >= ASK || known && !new;
        self.whole
    }
}
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Book { pub last: String, pub all: HashMap<String, Me> }
impl Book {
    pub fn load() -> Self { store().book(KEEP) }
    pub fn me(&self) -> Option<&Me> { self.all.get(&self.last) }
}
