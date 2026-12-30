//! What each team brings: what its damage is made of, how much to expect, and its average rank.
//! The numbers per champion are learned from games that Peel reads anyway. Only sums for each champion are kept, and nothing about who played it.
use crate::{advise::magical, lobby::{self, Now, Person}, statics::Champ};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::HashMap;

/// Raise the number when `Hits` changes meaning.
pub const KIND: &str = "damage-1";
/// Your own games that were read with this `report::MADE` or a later one are in the sums already, and must not be counted twice. Set it to the newest when `KIND` changes and everything is counted anew.
pub const SINCE: i64 = 2;
/// Damage to champions over some games: physical, magic and true.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Hits { pub kinds: [f64; 3], pub minutes: f64, pub games: f64 }
impl Hits {
    fn add(&mut self, o: &Hits, times: f64) { for i in 0..3 { self.kinds[i] += o.kinds[i] * times; } self.minutes += o.minutes * times; self.games += o.games * times; }
    fn all(&self) -> f64 { self.kinds.iter().sum() }
    fn a_minute(&self) -> f64 { self.all() / self.minutes.max(1.0) }
}
/// By mode, then by champion.
pub type Learned = HashMap<String, HashMap<i64, Hits>>;
/// With this many games of a champion the older half fades, so that a patch shows after a while.
const FULL: f64 = 60.0;

/// Everyone in a game with their champion: one player in a list of games, all ten in a whole one. Nothing for remakes and for someone who did no damage.
fn read(g: &Value) -> Vec<(i64, Hits)> {
    if !lobby::real(g) { return vec![]; }
    let minutes = g["gameDuration"].as_f64().unwrap_or(0.0) / 60.0;
    g["participants"].as_array().into_iter().flatten().filter_map(|p| {
        let kinds = ["physical", "magic", "true"].map(|k| p["stats"][format!("{k}DamageDealtToChampions")].as_f64().unwrap_or(0.0));
        Some((p["championId"].as_i64()?, Hits { kinds, minutes, games: 1.0 })).filter(|x| x.1.all() > 0.0)
    }).collect()
}
pub fn learn(all: &mut Learned, games: &[Value]) {
    for g in games {
        let mode = lobby::played(g);
        // Damage to practice dummies says nothing.
        if !matches!(mode, "rift" | "classic" | "aram" | "mayhem") || g["gameMode"] == "PRACTICETOOL" { continue; }
        let of = all.entry(mode.into()).or_default();
        for (champ, h) in read(g) {
            let x = of.entry(champ).or_default();
            if x.games >= FULL { *x = Hits { kinds: x.kinds.map(|k| k / 2.0), minutes: x.minutes / 2.0, games: x.games / 2.0 }; }
            x.add(&h, 1.0);
        }
    }
}
/// Someone's own last games on their champion in this mode. They tell an AP build from an AD one.
pub fn own(games: &[Value], champ: i64, now: &Now) -> Hits {
    let mut out = Hits::default();
    for (c, h) in games.iter().filter(|g| now.like(g)).flat_map(read) { if c == champ { out.add(&h, 1.0); } }
    out
}

/// What to expect of a champion nobody has played yet, from Riot's own description: the three kinds as parts of 1, and how much next to the average champion.
/// The numbers are what 126 players did in 15 of the owner's games. With them, the physical part of a team was off by 6 points on average.
pub fn guess(c: Option<&Champ>) -> ([f64; 3], f64) {
    let Some(c) = c else { return ([0.5, 0.44, 0.06], 1.0) };
    let much = match c.tags.first().map(String::as_str).unwrap_or("") { "Tank" => 0.75, "Support" => 0.65, "Mage" | "Marksman" => 1.1, _ => 1.05 };
    (if magical(c) { [0.14, 0.79, 0.07] } else { [0.78, 0.15, 0.07] }, much)
}
/// The same for a player in this game. Every game counts, one in another kind of mode less, and their own on this champion more.
fn expect(p: &Person, now: &Now, c: Option<&Champ>, known: &Learned) -> ([f64; 3], f64) {
    let (kinds, much) = guess(c);
    let near = |mode: &str| match now.mode.as_str() { "aram" | "mayhem" => matches!(mode, "aram" | "mayhem"), "rift" | "classic" => matches!(mode, "rift" | "classic"), _ => true };
    let (mut parts, mut sum, mut weight) = (kinds.map(|k| k * 2.0), much * 4.0, 4.0);
    let mut count = |h: &Hits, w: f64| for i in 0..3 { parts[i] += h.kinds[i] / h.all().max(1.0) * w; };
    for (mode, of) in known {
        let Some(h) = of.get(&p.champ) else { continue };
        let w = h.games * if near(mode) { 1.0 } else { 0.25 };
        count(h, w);
        // Next to everyone in the same mode, as Mayhem has a third more damage than ARAM.
        let (damage, minutes) = of.values().fold((0.0, 0.0), |a, x| (a.0 + x.all(), a.1 + x.minutes));
        sum += h.a_minute() / (damage / minutes.max(1.0)).max(1.0) * w;
        weight += w;
    }
    if let Some(h) = &p.hits { count(h, h.games * 3.0); }
    let whole = parts.iter().sum::<f64>();
    (parts.map(|x| x / whole), sum / weight)
}

/// One team, for the loading screen.
#[derive(Debug, Clone, Default, PartialEq, Serialize)]
pub struct Side {
    pub ours: bool, /** physical, magic and true, as parts of 1 */ pub kinds: [f64; 3], /** how much its champions usually do, from 1 to 10. Most teams are between 4 and 7 */ pub damage: i64, pub tip: &'static str,
    /// The average of those who have a rank, and how many that are out of how many players. Empty until all ranks are in.
    pub rank: String, pub ranked: i64, pub of: i64,
}
/// From this part on, one resist does most of the work.
const MOSTLY: f64 = 0.6;
/// How far one step of the ten is, in damage next to the average team.
const STEP: f64 = 0.05;

/// Both teams, yours first. Arena has more than two and doesn't say who is in which, so it has none.
pub fn sides(people: &[Person], now: &Now, champs: &HashMap<i64, Champ>, known: &Learned) -> Vec<Side> {
    if now.mode == "arena" { return vec![]; }
    [true, false].into_iter().filter_map(|ours| {
        let team: Vec<&Person> = people.iter().filter(|p| p.ours == ours).collect();
        if team.is_empty() { return None; }
        let (mut kinds, mut all) = ([0.0; 3], 0.0);
        for (k, much) in team.iter().map(|p| expect(p, now, champs.get(&p.champ), known)) { for i in 0..3 { kinds[i] += k[i] * much; } all += much; }
        let kinds = kinds.map(|k| k / all);
        let tip = match (ours, kinds[0] >= MOSTLY, kinds[1] >= MOSTLY) {
            (false, true, _) => "Armor goes a long way against them.", (false, _, true) => "Magic resist goes a long way against them.", (false, ..) => "Armor or magic resist alone won’t be enough.",
            (true, true, _) => "Expect them to buy armor.", (true, _, true) => "Expect them to buy magic resist.", (true, ..) => "They can’t stop you with just one resist.",
        };
        // Three lookups to go means that the rank is still on its way.
        let (rank, ranked) = if team.iter().any(|p| p.waiting >= 2) { Default::default() } else { Some(lobby::average(team.iter().map(|p| p.rank.as_str()))).filter(|r| r.1 > 0).unwrap_or(("Unranked".into(), 0)) };
        Some(Side { ours, kinds, damage: (5.5 + (all / team.len() as f64 - 1.0) / STEP).round().clamp(1.0, 10.0) as i64, tip, rank, ranked, of: team.len() as i64 })
    }).collect()
}
