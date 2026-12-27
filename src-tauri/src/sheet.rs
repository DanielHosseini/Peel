//! Everything about one champion, put together for its page. Plain functions over data; the engine fetches what is missing.
use crate::{advise::{self, AugmentTip, Combo, Placed, SkillPlan, steady}, opgg::{Build, LANES, Lane, Patch, Rate, RuneStat, Tiers}, statics::{Champ, Skill, Statics}};
use serde::Serialize;
use std::collections::HashMap;

/// One way to play it: a lane, "aram" or "mayhem". `place` counts from 1, in a list of `of` champions.
#[derive(Debug, Clone, Default, Serialize, PartialEq)]
pub struct Spot { pub id: String, pub grade: char, pub rate: f64, pub games: i64, pub picked: f64, pub banned: f64, pub place: usize, pub of: usize }
/// Someone to play against or with. `rate` is this champion's, pulled towards its usual one when there are few games.
#[derive(Debug, Clone, Default, Serialize, PartialEq)]
pub struct Other { pub champ: i64, /** the lane of a teammate */ pub role: String, pub rate: f64, pub games: i64, /** from -2, hard, to 2, easy */ pub feel: i8 }
#[derive(Debug, Clone, Default, Serialize, PartialEq)]
pub struct Plan { pub runes: Option<RuneStat>, pub start: Vec<i64>, /** six, in the order you buy them */ pub items: Vec<i64>, /** what else is bought, most common first */ pub more: Vec<i64>,
    pub spells: Vec<i64>, /** "QWEQQR...", one letter a level */ pub skills: String, pub order: Option<SkillPlan>, /** two ways to play it that really differ, the better one first, or nothing */ pub styles: Vec<(String, f64)> }
#[derive(Debug, Clone, Default, Serialize, PartialEq)]
pub struct Matchup { /** empty when nobody wrote one */ pub tip: String, /** what wins most against this one, when enough games say so */ pub runes: Option<RuneStat>, pub waiting: bool }
#[derive(Debug, Clone, Default, Serialize, PartialEq)]
pub struct Sheet {
    pub champ: i64, pub title: String, /** what kind of champion it is, in a sentence or two */ pub line: String, pub kit: Vec<Skill>, pub combos: Vec<Combo>,
    /// Every way it is played, most common first, and the one the rest is about. Empty without any statistics.
    pub spots: Vec<Spot>, pub spot: String,
    pub plan: Option<Plan>, /** hardest first */ pub against: Vec<Other>, /** best first */ pub with: Vec<Other>, /** the opponent that `matchup` is about */ pub foe: i64, pub matchup: Matchup,
    pub trend: Vec<Patch>, pub lengths: Vec<(i64, i64, f64)>, pub augments: Vec<AugmentTip>, /** an answer is still on its way */ pub waiting: bool, /** there is no answer about the lane, and that is not because it is rare */ pub failed: bool,
}

/// How a champion does where you are about to play it. `at` is your lane, "mayhem", or "" in ARAM, and only Mayhem has a letter.
/// On the Rift the build has the numbers of all lanes together, so it's the tier list that counts there, and a champion too rare for it gets none.
pub fn standing(champ: i64, at: &str, b: &Build, tiers: &Tiers, champs: &HashMap<i64, Champ>) -> Spot {
    let none = Spot { grade: ' ', ..Default::default() };
    match spots(champ, tiers, champs).into_iter().find(|x| x.id == at) {
        Some(x) => Spot { grade: if at == "mayhem" { x.grade } else { ' ' }, ..x },
        None if LANES.iter().any(|l| l.0 == at) => none,
        None => Spot { rate: b.rate, games: b.games, place: b.rank as usize, of: champs.len(), ..none },
    }
}
pub fn spots(champ: i64, tiers: &Tiers, champs: &HashMap<i64, Champ>) -> Vec<Spot> {
    let find = |id: &str, list: &[Placed]| list.iter().position(|p| p.champ == champ).map(|i| { let p = &list[i]; Spot { id: id.into(), grade: p.grade, rate: p.rate, games: p.games, picked: p.picked, banned: p.banned, place: i + 1, of: list.len() } });
    let all = advise::placed(tiers);
    let mut out: Vec<Spot> = LANES.iter().filter_map(|l| find(l.0, &all.iter().filter(|p| p.role == l.0).cloned().collect::<Vec<_>>())).collect();
    out.sort_by_key(|s| -s.games);
    out.extend(["aram", "mayhem"].iter().filter_map(|m| find(m, &advise::copied(m, champs).champs)));
    out
}

/// "A ranged mage and assassin. Deals magic damage."
pub fn line(c: &Champ, damage: &str) -> String {
    let kinds = c.tags.iter().map(|t| t.to_lowercase()).collect::<Vec<_>>().join(" and ");
    let deals = match damage { "AP" => " Deals mostly magic damage.", "AD" => " Deals mostly physical damage.", "BOTH" => " Deals both physical and magic damage.", _ => "" };
    if kinds.is_empty() { deals.trim().into() } else { format!("A {} {kinds}.{deals}", if c.range >= 300.0 { "ranged" } else { "melee" }) }
}

/// How a win rate feels. Half a point around even goes either way, and past two points you notice it.
fn feel(rate: f64) -> i8 { match rate { r if r < 0.48 => -2, r if r < 0.495 => -1, r if r <= 0.505 => 0, r if r <= 0.52 => 1, _ => 2 } }
fn other(champ: i64, role: &str, wins: i64, games: i64, own: f64) -> Other { let rate = steady(wins, games, own, 400.0); Other { champ, role: role.into(), rate, games, feel: feel(rate) } }

/// With under 40 games against someone there is nothing to say. `own` is the champion's usual win rate.
pub fn against(counters: &[Rate], own: f64) -> Vec<Other> {
    let mut out: Vec<Other> = counters.iter().filter(|r| r.games >= 40).map(|r| other(r.champ, "", r.wins, r.games, own)).collect();
    out.sort_by(|a, b| a.rate.total_cmp(&b.rate).then(a.champ.cmp(&b.champ)));
    out
}

fn plan(s: &Statics, b: &Build, champ: i64, map: i64) -> Plan {
    let mut more: Vec<(i64, f64)> = b.used.iter().map(|(i, x)| (*i, *x)).filter(|(i, x)| *x >= 0.03 && !b.items.contains(i) && s.items.get(i).is_some_and(|i| i.finished && !i.boots && i.maps.contains(&map))).collect();
    more.sort_by(|a, b| b.1.total_cmp(&a.1).then(a.0.cmp(&b.0)));
    // Each part of the build has its own share, so they give an order but no honest percentage.
    let more = more.into_iter().take(6).map(|x| x.0).collect();
    Plan { runes: b.runes.clone().filter(|r| r.games >= 100), start: b.start.clone(), items: b.items.clone(), more, spells: b.spells.clone(), skills: b.skills.clone(), order: advise::skill_plan(champ, &b.skills), styles: advise::two_ways(&b.styles) }
}
pub fn matchup(l: &Lane) -> Matchup {
    Matchup { tip: l.tip.clone(), runes: advise::runes(None, &l.runes, 1).pop().map(|r| r.0), waiting: false }
}

/// `lane` is the opponent that was asked about, and the answer. The numbers against everyone else come with it.
pub fn put(s: &Statics, c: &Champ, spots: Vec<Spot>, spot: &str, build: Option<Build>, lane: Option<(i64, Lane)>, augments: Vec<AugmentTip>) -> Sheet {
    let own = spots.iter().find(|x| x.id == spot).map_or(0.5, |x| x.rate);
    let b = build.unwrap_or_default();
    let mut with: Vec<Other> = b.with.iter().filter(|m| m.games >= 100).map(|m| other(m.champ, &m.role, m.wins, m.games, own)).collect();
    with.sort_by(|a, b| b.rate.total_cmp(&a.rate).then(a.champ.cmp(&b.champ)));
    let (foe, l) = lane.unwrap_or_default();
    Sheet {
        champ: c.id, title: c.title.clone(), line: line(c, &b.damage), kit: c.kit.clone(), combos: advise::some_combos(&b.combos, 6), spot: spot.into(), spots,
        plan: (b.games > 0).then(|| plan(s, &b, c.id, if matches!(spot, "aram" | "mayhem") { 12 } else { 11 })), against: against(&l.counters, own), with, foe, matchup: matchup(&l), trend: l.trend, lengths: l.lengths, augments, waiting: false, failed: false,
    }
}
