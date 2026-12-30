//! Every recommendation is made here, as plain functions over data, so each one can be tested.
use crate::{statics::{Augment, Champ, Item, Statics}, opgg::{Build, Lane, Rate, RuneStat}};
use serde::Serialize;
use std::{collections::{HashMap, HashSet}, sync::LazyLock};

/// Win rate pulled towards `prior` until there are enough games to trust it.
pub fn steady(wins: i64, games: i64, prior: f64, weight: f64) -> f64 { (wins as f64 + weight * prior) / (games as f64 + weight) }
fn pct(x: f64) -> String { format!("{:.0}%", x * 100.0) }

#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct Pick { pub champ: i64, pub rate: f64, pub games: i64, pub why: String, /** its letter in Mayhem or in your lane, ' ' elsewhere */ pub grade: char, /** in the Mayhem list, 0 elsewhere */ pub place: i64 }

/// How much more or less a team on the Rift wins by how many of its five champions deal magic damage, on top of how good those champions are.
/// Measured on 27 December 2026 in 48,121 ranked games of 2023, Silver to Diamond, with `magical` as it is here, and about the same in every rank. In the same games it made no difference
/// whether anyone can stand in front, how much crowd control there is, or whether carries have someone who heals them. No collection of ARAM games is large enough to tell. Only 11 teams had magic damage on all five, so the last number is a careful guess.
const MIX: [f64; 6] = [-0.038, -0.022, 0.007, 0.003, -0.045, -0.07];
/// What kind of damage your team on the Rift is short of, true for magic, and how much a champion who brings it is worth. `team` is the other four, each with their lane.
/// Those who haven't picked count by how often their lane goes to someone with magic damage. Nothing as long as it hardly matters.
pub fn short_of(team: &[(Option<&Champ>, &str)]) -> Option<(bool, f64)> {
    if team.len() != 4 { return None; }
    let mut odds = [1.0, 0.0, 0.0, 0.0, 0.0];
    for (c, lane) in team {
        let p = c.map_or(match *lane { "TOP" => 0.26, "JUNGLE" => 0.33, "MIDDLE" => 0.68, "BOTTOM" => 0.05, "UTILITY" => 0.88, _ => 0.44 }, |c| magical(c) as i64 as f64);
        for n in (0..5).rev() { odds[n] = odds[n] * (1.0 - p) + if n > 0 { odds[n - 1] * p } else { 0.0 }; }
    }
    let gain: f64 = odds.iter().enumerate().map(|(n, o)| o * (MIX[n + 1] - MIX[n])).sum();
    (gain.abs() >= 0.015).then_some((gain > 0.0, gain.abs()))
}

/// How much the tier list of a lane counts from its first place to its last, next to a win rate. Win rates alone put champions on top that hardly anyone plays there, such as Zac top, a C with 52.1%.
/// Our own number, tried on 12 real matchups of patch 26.24: a matchup is mostly worth some 2 points more or less, so a very good one makes up for about 25 places, and a slightly better one doesn't.
const LIST: f64 = 0.05;
/// Goes by the tier list, and moves a champion up or down for how it does against your lane opponent and for the damage your team is short of.
/// `foe` is that opponent, with how every champion in the lane did against them. `brings` is for a champion with the damage your team is short of: how much that is worth, and which kind.
pub fn picks(base: &[Rate], foe: Option<(&str, &[Rate])>, allowed: impl Fn(i64) -> bool, brings: impl Fn(i64) -> Option<(f64, &'static str)>, n: usize) -> Vec<Pick> {
    let total: i64 = base.iter().map(|r| r.games).sum();
    let floor = 100.max(total / 400);
    let last = base.iter().map(|r| r.place).max().unwrap_or(0).max(1) as f64;
    let mut out: Vec<(f64, Pick)> = base.iter().filter(|r| r.games >= floor && allowed(r.champ)).map(|r| {
        let own = steady(r.wins, r.games, 0.5, 400.0);
        let (mut score, mut rate) = (if r.tier.is_some() { LIST * (1.0 - r.place as f64 / last) } else { 0.0 }, own);
        let mut why: String = if r.picked < 0.01 { "Rarely picked".into() } else { format!("Picked in {} of games", pct(r.picked)) };
        if let Some((name, v)) = foe.and_then(|(n, rows)| Some((n, rows.iter().find(|v| v.champ == r.champ)?))) {
            let into = steady(v.wins, v.games, own, 400.0);
            // Only what this opponent changes. How good the champion is anyway is in its place already.
            score += into - own;
            rate = into;
            why = if into >= 0.515 { format!("Beats {name}") } else if into >= 0.495 { format!("Even into {name}") } else { format!("Struggles into {name}") };
            if let Some((_, kind)) = brings(r.champ) { why += &format!(", and your team needs {kind} damage"); }
        } else if let Some((_, kind)) = brings(r.champ) { why = format!("Your team needs {kind} damage"); }
        score += brings(r.champ).map_or(0.0, |b| b.0);
        (score, Pick { champ: r.champ, rate, games: r.games, why, grade: r.tier.map_or(' ', |t| grade(Some(t))), place: 0 })
    }).collect();
    out.sort_by(|a, b| b.0.total_cmp(&a.0).then(b.1.rate.total_cmp(&a.1.rate)));
    out.into_iter().take(n).map(|x| x.1).collect()
}

/// One line of the champion tier list. `role` is empty in ARAM and Mayhem. `main` marks the lane a champion is played in most.
#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct Placed { pub champ: i64, pub role: String, pub main: bool, pub grade: char, pub rate: f64, pub games: i64, pub picked: f64, pub banned: f64 }
fn grade(tier: Option<i64>) -> char { ['S', 'A', 'B', 'C', 'D'][(tier.unwrap_or(5).clamp(1, 5) - 1) as usize] }
/// Best first. The tiers come with the statistics, which weigh how often a champion is picked and banned too.
pub fn placed(t: &crate::opgg::Tiers) -> Vec<Placed> {
    let mut all: Vec<(&String, &Rate)> = t.iter().flat_map(|(l, v)| v.iter().filter(|r| r.tier.is_some()).map(move |r| (l, r))).collect();
    all.sort_by(|a, b| (a.1.tier, a.1.place, a.1.champ).cmp(&(b.1.tier, b.1.place, b.1.champ)).then(a.0.cmp(b.0)));
    let main = |c: i64| all.iter().filter(|x| x.1.champ == c).max_by_key(|x| x.1.games).map(|x| x.0);
    all.iter().map(|(l, r)| Placed { champ: r.champ, role: l.to_string(), main: main(r.champ) == Some(l), grade: grade(r.tier), rate: r.wins as f64 / r.games.max(1) as f64, games: r.games, picked: r.picked, banned: r.banned }).collect()
}
/// A whole tier list. `patch` is empty for the one that keeps itself up to date.
#[derive(Debug, Clone, Default, Serialize, PartialEq)]
pub struct Board { pub patch: String, pub champs: Vec<Placed> }
#[derive(serde::Deserialize)]
struct Page { patch: String, champs: Vec<Line> }
#[derive(serde::Deserialize)]
struct Line { name: String, grade: String, #[serde(default)] rate: f64 }
/// The ARAM and Mayhem lists the owner copied, best first. A grade of ' ' means that the page gave no letter. The pages don't say how many games.
pub fn copied(mode: &str, champs: &HashMap<i64, crate::statics::Champ>) -> Board {
    static PAGES: LazyLock<HashMap<String, Page>> = LazyLock::new(|| serde_json::from_str(include_str!("../data/champions.json")).expect("bundled champion lists"));
    let Some(p) = PAGES.get(mode) else { return Board::default() };
    let ids: HashMap<&str, i64> = champs.iter().map(|(id, c)| (c.name.as_str(), *id)).collect();
    Board { patch: p.patch.clone(), champs: p.champs.iter().filter_map(|l| Some(Placed { champ: *ids.get(l.name.as_str())?, role: String::new(), main: true, grade: l.grade.chars().next().unwrap_or(' '), rate: l.rate, games: 0, picked: 0.0, banned: 0.0 })).collect() }
}

/// The champions you can have in Mayhem, best first by the Mayhem list: augments change who is strong, so ARAM's win rates would mislead.
pub fn mayhem_picks(ids: &HashSet<i64>, list: &[Placed], you: impl Fn(i64) -> String) -> Vec<Pick> {
    list.iter().enumerate().filter(|(_, p)| ids.contains(&p.champ)).map(|(i, p)| {
        let you = you(p.champ);
        let why = if you.is_empty() { format!("Number {} of {}", i + 1, list.len()) } else { format!("Number {}, and {}{}", i + 1, you[..1].to_lowercase(), &you[1..]) };
        Pick { champ: p.champ, rate: p.rate, games: p.games, why, grade: p.grade, place: i as i64 + 1 }
    }).collect()
}

/// The champions you can have in ARAM, best first by win rate. `live` is what the stats say about one: win rate, games and why.
/// When the stats have no answer for one of them, everyone goes by the copied list. So nobody is left out, and the numbers can be compared.
pub fn aram_picks(ids: &HashSet<i64>, live: impl Fn(i64) -> Option<(f64, i64, String)>, waiting: bool, list: &[Placed], you: impl Fn(i64) -> String) -> Vec<Pick> {
    let pick = |champ, (rate, games, why)| Pick { champ, rate, games, why, grade: ' ', place: 0 };
    let mut all: Vec<Pick> = ids.iter().filter_map(|&c| Some(pick(c, live(c)?))).collect();
    if all.len() < ids.len() && !waiting {
        let old: Vec<Pick> = list.iter().filter(|p| ids.contains(&p.champ)).map(|p| pick(p.champ, (p.rate, p.games, you(p.champ)))).collect();
        if old.len() > all.len() { all = old; }
    }
    all.sort_by(|a, b| b.rate.total_cmp(&a.rate).then(a.champ.cmp(&b.champ)));
    all
}

/// The champion to mark as the best. In ARAM with a sentence about it and why.
#[derive(Debug, Clone, Default, Serialize, PartialEq)]
pub struct Best { pub champ: i64, pub text: String, pub why: String }
/// ARAM: the best of your cards (`offered`), or of the bench and the champion you have. There is always one, also when two are close.
pub fn best<'a>(bench: &[Pick], mine: i64, offered: bool, name: impl Fn(i64) -> &'a str) -> Option<Best> {
    let (first, yours) = (bench.first()?, bench.iter().find(|p| !offered && p.champ == mine));
    // One that is exactly as good as yours is no reason to swap.
    let top = yours.filter(|y| (y.place, y.rate) == (first.place, first.rate)).unwrap_or(first);
    let (n, ahead) = (name(top.champ), |p: &Pick| (p.place - top.place, top.rate - p.rate));
    let (text, why) = if offered {
        let close = bench.get(1).filter(|p| if top.place > 0 { ahead(p).0 < 5 } else { ahead(p).1 < 0.005 });
        (format!("Pick {n}"), close.map(|p| format!("{} is about as good.", name(p.champ))).unwrap_or_default())
    } else if let Some(y) = yours.filter(|y| y.champ != top.champ) {
        // Only call for a swap when the gap is real: 20 places in the Mayhem list, or 1.5 points over at least 60 games.
        // Without a number of games on either side both are from the copied ARAM list, which rests on plenty.
        let (far, few) = if top.place > 0 { (ahead(y).0 >= 20, false) } else { (ahead(y).1 >= 0.015, top.games.max(y.games) > 0 && top.games.min(y.games) < 60) };
        let rate = |p: &Pick| format!("{:.1}%", p.rate * 100.0);
        (match (far, few) { (true, false) => format!("{n} is worth the swap"), (true, true) => format!("{n} looks better than yours"), _ => format!("{n} is only slightly better than yours") },
            if far && few { "There are too few games to be sure.".into() } else if top.place > 0 { format!("It’s number {} in the tier list, and yours is number {}.", top.place, y.place) } else { format!("It wins {} of its games, and yours wins {}.", rate(top), rate(y)) })
    } else if yours.is_some() { ("You already have the best one".into(), String::new()) } else { (format!("{n} is the best one here"), String::new()) };
    Some(Best { champ: top.champ, text, why })
}

/// A champion worth banning. `role` is the lane it is strong in, `grade` its letter there, or ' ' without one.
#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct Ban { pub champ: i64, pub role: String, pub grade: char, pub rate: f64, pub games: i64, pub why: String }
/// Up to `n` bans for your own lane, and `n` more against the other lanes, for the whole team. Without a lane there is only the second list.
/// The best tier goes first, and within it what wins most while being picked often. In your lane, what beats the champion you have in mind goes before that.
pub fn bans(tiers: &crate::opgg::Tiers, role: &str, mine: Option<(&str, &[Rate])>, allowed: impl Fn(i64) -> bool, n: usize) -> [Vec<Ban>; 2] {
    let mut all: Vec<(f64, i64, f64, Ban)> = vec![];
    for (lane, rows) in tiers {
        let total = rows.iter().map(|r| r.games).sum::<i64>().max(1);
        for r in rows.iter().filter(|r| r.games >= 100.max(total / 400) && allowed(r.champ)) {
            let rate = steady(r.wins, r.games, 0.5, 400.0);
            let seen = (r.games as f64 * 2.0 / total as f64).min(1.0);
            let mut ban = Ban { champ: r.champ, role: lane.clone(), grade: r.tier.map_or(' ', |t| grade(Some(t))), rate, games: r.games, why: if seen < 0.01 { "Rarely picked".into() } else { format!("Picked in {} of games", pct(seen)) } };
            let mut threat = 0.0;
            if let Some((name, v)) = mine.filter(|_| lane == role).and_then(|(n, rows)| Some((n, rows.iter().find(|v| v.champ == r.champ)?))) {
                let beats = 1.0 - steady(v.wins, v.games, 0.5, 400.0);
                // What beats you matters most, but only if you are likely to meet it.
                if beats > 0.505 { threat = (beats - 0.5) * (0.5 + seen.sqrt()); ban.rate = beats; ban.games = v.games; ban.why = format!("Beats {name}"); }
            }
            all.push((threat, r.tier.unwrap_or(9), (rate - 0.5) * seen.sqrt(), ban));
        }
    }
    all.sort_by(|a, b| b.0.total_cmp(&a.0).then(a.1.cmp(&b.1)).then(b.2.total_cmp(&a.2)).then(a.3.champ.cmp(&b.3.champ)));
    let (lane, rest): (Vec<Ban>, Vec<Ban>) = all.into_iter().map(|x| x.3).partition(|b| b.role == role);
    let lane: Vec<Ban> = lane.into_iter().take(n).collect();
    let mut team: Vec<Ban> = vec![];
    // Some champions are strong in two lanes. One ban is enough for both.
    for b in rest { if team.len() < n && !lane.iter().chain(&team).any(|o| o.champ == b.champ) { team.push(b); } }
    [lane, team]
}

/// One page per keystone, best first. `lane` pages come from your exact matchup and need enough games to outrank the usual one.
pub fn runes(usual: Option<&RuneStat>, lane: &[RuneStat], n: usize) -> Vec<(RuneStat, bool)> {
    let mut all: Vec<(f64, RuneStat, bool)> = usual.into_iter().filter(|r| r.games >= 100).map(|r| (steady(r.wins, r.games, 0.5, 400.0), r.clone(), false))
        .chain(lane.iter().filter(|r| r.games >= 100).map(|r| (steady(r.wins, r.games, 0.5, 400.0), r.clone(), true))).collect();
    all.sort_by(|a, b| b.0.total_cmp(&a.0));
    let mut out: Vec<(RuneStat, bool)> = vec![];
    for (_, r, l) in all { if out.len() < n && !out.iter().any(|o| o.0.page.perks[0] == r.page.perks[0]) { out.push((r, l)); } }
    out
}

#[derive(Debug, Clone, Default)]
pub struct Fighter { pub champ: i64, pub items: Vec<i64>, pub level: i64, pub kills: i64, pub deaths: i64, pub gold: i64, /** nobody else in the team */ pub alone: bool }

#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct Buy { pub item: i64, pub gold: i64, pub why: String, pub boots: bool }
#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct Threat { pub champ: i64, pub ahead: bool, pub line: String }

const HEALERS: &[&str] = &["Aatrox", "Soraka", "Yuumi", "Sylas", "Vladimir", "Swain", "Warwick", "DrMundo", "Fiddlesticks", "Briar",
    "Samira", "Sona", "Nami", "Illaoi", "Olaf", "Nasus", "Fiora", "Irelia", "Trundle", "Seraphine", "Senna", "Zac", "Maokai", "Kayn", "Belveth", "Ambessa"];

/// Whether a champion deals magic damage. Riot's two scores are 0 and 0 for some champions and misleading for others, so clear words in the abilities beat them.
pub fn magical(c: &Champ) -> bool {
    let says = |w: &str| c.text.matches(w).count() + c.ult_text.matches(w).count();
    let (ad, ap) = (says("physical damage"), says("magic damage"));
    if ad > ap { false } else { ad == 0 && ap > 0 && c.attack < 8 || c.magic > c.attack }
}
/// Can stand in front. Zoe scores 7 for defence too, but nobody hides behind her.
fn front(c: &Champ) -> bool { c.tags.first().is_some_and(|t| t == "Tank") || c.defense >= 7 && c.range < 300.0 }

struct Enemy<'a> { c: &'a Champ, own: Vec<&'a Item>, gold: i64, /** part of their team's strength, 1 for a lone enemy */ share: f64, /** next to the strongest one, who has 1 */ near: f64, /** clearly ahead of everyone, so the one you need an answer to first */ fed: bool }
impl Enemy<'_> {
    fn has(&self, tag: &str) -> usize { self.own.iter().filter(|i| i.tags.iter().any(|t| t == tag)).count() }
    fn is(&self, class: &str) -> bool { self.c.tags.first().is_some_and(|t| t == class) }
    fn physical(&self) -> bool {
        let (ad, ap) = (self.has("Damage") + self.has("CriticalStrike"), self.has("SpellDamage"));
        if ad != ap { ad > ap } else { !magical(self.c) }
    }
    /// Hurts by hitting you, not only with abilities: Thornmail does nothing otherwise.
    fn attacks(&self) -> bool { self.physical() && (self.has("CriticalStrike") + self.has("AttackSpeed") > 0 || self.c.tags.iter().any(|t| t == "Marksman" || t == "Fighter")) }
    fn heals(&self) -> bool { self.has("LifeSteal") + self.has("SpellVamp") > 0 || HEALERS.contains(&self.c.key.as_str()) }
}
/// The number in front of a stat in an item's text: 55 for "55 magic resist".
fn amount(i: &Item, stat: &str) -> f64 { i.desc.split_once(stat).and_then(|x| x.0.split_whitespace().last()).and_then(|n| n.trim_end_matches('%').parse().ok()).unwrap_or(0.0) }

/// Items that share a passive, so only one of each group can be owned. Riot's item data names some of these passives, but not the rule.
const ONE_OF: [&[&str]; 8] = [
    &["Lord Dominik's Regards", "Mortal Reminder", "Serylda's Grudge", "Black Cleaver", "Terminus"],
    &["Void Staff", "Cryptbloom", "Bloodletter's Curse", "Terminus"],
    &["Sterak's Gage", "Maw of Malmortius", "Immortal Shieldbow", "Archangel's Staff", "Seraph's Embrace", "Protoplasm Harness"],
    &["Trinity Force", "Iceborn Gauntlet", "Lich Bane", "Dusk and Dawn", "Essence Reaver", "Bloodsong"],
    &["Ravenous Hydra", "Titanic Hydra", "Profane Hydra", "Stridebreaker"],
    &["Sunfire Aegis", "Hollow Radiance"],
    &["Banshee's Veil", "Edge of Night"],
    &["Manamune", "Muramana", "Archangel's Staff", "Seraph's Embrace", "Winter's Approach", "Fimbulwinter", "Whispering Circlet", "Diadem of Songs"],
];

/// The enemies by how strong they are, and whether the strongest is ahead of everyone.
fn size_up<'a>(s: &'a Statics, me: &Fighter, enemies: &[Fighter]) -> (Vec<Enemy<'a>>, bool) {
    let danger = |f: &Fighter| (f.gold as f64 * (1.0 + 0.04 * (f.kills - f.deaths) as f64).max(0.2) + 150.0 * f.level as f64).max(1.0);
    let known = || enemies.iter().filter_map(|f| Some((f, s.champs.get(&f.champ)?)));
    let (all, most) = known().map(|f| danger(f.0)).fold((0.0, 0.0), |a: (f64, f64), d| (a.0 + d, a.1.max(d)));
    let mut foes: Vec<Enemy> = known().map(|(f, c)| Enemy { c, own: f.items.iter().filter_map(|i| s.items.get(i)).collect(), gold: f.gold, share: danger(f) / all, near: danger(f) / most, fed: false }).collect();
    // You count too, or a lone enemy could never be ahead.
    let avg = (foes.iter().map(|f| f.gold).sum::<i64>() + me.gold) as f64 / (foes.len() + 1) as f64;
    let ahead = foes.iter().max_by(|a, b| a.near.total_cmp(&b.near)).is_some_and(|top| top.gold as f64 > avg * 1.2 && top.gold > 1500);
    for e in &mut foes { e.fed = ahead && e.near == 1.0; }
    (foes, ahead)
}
/// How many of `all` enemies deal this kind of damage, when no single name says it better.
fn many(n: usize, all: usize, kind: &str) -> String { match (n, all) { (2, 2) => format!("Both of them deal {kind} damage"), _ if n == all => format!("All of them deal {kind} damage"), _ => format!("{n} of them deal {kind} damage") } }
/// Takes a place for good. By price, as a grown Muramana can't be bought, and the support item keeps its slot for the whole game.
fn big(i: &Item) -> bool { i.gold >= if i.boots { 900 } else { 2000 } || ["GoldPer", "Lane"].iter().all(|t| i.tags.iter().any(|x| x == t)) }
/// Below this, a kind of damage is too rare to buy anything against.
const FEW: f64 = 0.25;

/// The boots you can buy, and what they do for you. Steelcaps and Mercury's Treads are about the enemies instead.
const BOOTS: [(i64, &str); 7] = [(3006, "You attack faster"), (3008, "You heal from the damage you deal"), (3009, "The fastest boots, and slows hold you less"), (3020, "More of your magic damage gets through"),
    (STEELCAPS, ""), (MERCURY, ""), (3158, "Your abilities and summoner spells are ready sooner")];
const STEELCAPS: i64 = 3047;
const MERCURY: i64 = 3111;
/// How often each class wears each of them, for the ones the statistics leave out. In ARAM they only name the most common pair.
/// Counted on 27 December 2026 in 21,000 ranked games from around patch 26.1. The second pair is newer than those, so it gets a little.
const WORN: [(&str, [f64; 7]); 6] = [("Fighter", [0.14, 0.02, 0.07, 0.08, 0.34, 0.26, 0.11]), ("Tank", [0.0, 0.0, 0.20, 0.04, 0.43, 0.28, 0.05]), ("Mage", [0.01, 0.0, 0.04, 0.69, 0.03, 0.06, 0.18]),
    ("Marksman", [0.57, 0.02, 0.19, 0.03, 0.06, 0.04, 0.11]), ("Assassin", [0.02, 0.0, 0.03, 0.46, 0.04, 0.11, 0.33]), ("Support", [0.01, 0.0, 0.29, 0.05, 0.04, 0.04, 0.57])];
/// She sits on her teammates: 96 of 100 finish without boots.
const YUUMI: i64 = 350;
/// The pair of boots to buy, and a second one when that is nearly as good. Nothing once you have a pair.
/// It starts from what players of your champion wear, against your lane opponent when `matchup` knows, and the kind of damage in this game moves that towards Steelcaps or Mercury's Treads.
/// How much was fitted on those games and tried on 29,000 others: where it differs from the usual pair, those who bought it won 1.5 points more (give or take 1.5).
/// With each enemy who deals magic damage, Mercury's Treads win some 3 points more next to Steelcaps. For attack speed and the like, the enemies made no difference that can be seen.
pub fn boots(s: &Statics, me: &Fighter, enemies: &[Fighter], usual: &HashMap<i64, f64>, matchup: Option<&HashMap<i64, f64>>, foe: i64, map: i64) -> Vec<Buy> {
    let Some(mine) = s.champs.get(&me.champ).filter(|c| c.id != YUUMI) else { return vec![] };
    let own: Vec<&Item> = me.items.iter().filter_map(|i| s.items.get(i)).collect();
    // Jarvan I's are all boots in one, for 300 gold. And whoever has four big items by now doesn't want any.
    if own.iter().any(|i| i.boots && (i.gold >= 900 || i.id == 1111)) || own.iter().filter(|i| big(i)).count() >= 4 { return vec![]; }
    let (foes, _) = size_up(s, me, enemies);
    if foes.is_empty() { return vec![]; }
    let matchup = matchup.filter(|u| BOOTS.iter().any(|b| u.contains_key(&b.0)));
    let used = matchup.unwrap_or(usual);
    // Your lane opponent counts double, unless the numbers are about them already. Then only the others are left to look at.
    let others = matchup.is_some() && foes.iter().any(|e| e.c.id != foe);
    let weight = |e: &Enemy| e.share * if e.c.id != foe { 1.0 } else if others { 0.0 } else { 2.0 };
    let part = |f: &dyn Fn(&Enemy) -> f64| foes.iter().map(|e| weight(e) * f(e)).sum::<f64>() / foes.iter().map(weight).sum::<f64>();
    // Next to a usual team: half of it deals magic damage, and 0.7 is the crowd control of a usual champion.
    let (magic, locks) = (part(&|e| if e.physical() { 0.0 } else { 1.0 }) - 0.49, part(&|e| e.c.locks) - 0.69);
    let pull = if others { 2.0 } else { 3.0 };

    let class = WORN.iter().find(|w| mine.tags.first().is_some_and(|t| t == w.0)).unwrap_or(&WORN[0]).1;
    let known: f64 = BOOTS.iter().filter_map(|b| used.get(&b.0)).sum();
    let left: f64 = BOOTS.iter().zip(class).filter(|(b, _)| !used.contains_key(&b.0)).map(|x| x.1).sum();
    let ap: f64 = foes.iter().filter(|e| !e.physical()).map(|e| e.share).sum();
    // Tenacity does nothing for someone who is knocked up.
    let holds = |e: &&Enemy| e.c.locks >= 0.8 && e.c.kit.iter().any(|k| { let t = k.text.to_lowercase(); ["stun", "root", "charm", "taunt", "fear", "asleep", "flee"].iter().any(|w| t.contains(w)) });
    let holder = foes.iter().filter(holds).max_by(|a, b| (a.near * a.c.locks).total_cmp(&(b.near * b.c.locks))).filter(|_| foes.iter().map(|e| e.share * e.c.locks).sum::<f64>() >= 0.7);
    let mut all: Vec<(f64, f64, usize)> = BOOTS.iter().enumerate().filter(|(_, b)| s.items.get(&b.0).is_some_and(|i| i.finished && i.maps.contains(&map))).filter_map(|(n, b)| {
        // When the numbers name every pair that the class wears, nothing is left for the others.
        let worn = used.get(&b.0).copied().unwrap_or_else(|| if left > 0.0 { class[n] / left * (1.0 - known).max(0.03) } else { 0.0 });
        // Against damage that hardly anyone deals, a pair does nothing, however popular it is.
        let push = match b.0 { STEELCAPS if 1.0 - ap < FEW => return None, MERCURY if ap < FEW && holder.is_none() => return None, STEELCAPS => -pull * magic, MERCURY => pull * (magic + 0.1 * locks), _ => 0.0 };
        Some((worn * push.exp(), worn, n))
    }).collect();
    all.sort_by(|a, b| b.0.total_cmp(&a.0).then(a.2.cmp(&b.2)));
    let best = all.first().map_or(0.0, |x| x.0);

    // Who deals it: one name when that one is ahead, is the only one, or is one of two in a larger team. Of two it's your lane opponent first. Otherwise only how many.
    let deals = |physical: bool| {
        let v: Vec<&Enemy> = foes.iter().filter(|e| e.physical() == physical).collect();
        let rank = |e: &Enemy| e.near + if e.fed { 2.0 } else if e.c.id == foe { 1.0 } else if !physical && holder.is_some_and(|h| h.c.id == e.c.id) { 0.5 } else { 0.0 };
        let top = v.iter().copied().max_by(|a, b| rank(a).total_cmp(&rank(b)));
        (top.filter(|e| e.fed || v.len() == 1 || v.len() == 2 && foes.len() > 2), v.len())
    };
    all.iter().take(2).filter(|x| x.0 >= best * 0.4).map(|&(_, worn, n)| {
        let (id, does) = BOOTS[n];
        let why = match id {
            STEELCAPS => match deals(true) { (Some(e), _) if e.attacks() => format!("Softens {}’s attacks", e.c.name), (Some(e), _) => format!("Armor against {}", e.c.name), (None, n) => many(n, foes.len(), "physical") },
            MERCURY => match (deals(false), holder.map(|h| &h.c.name)) {
                ((Some(e), _), Some(h)) if e.c.name == *h => format!("Magic resist and shorter crowd control against {h}"),
                // One name is enough.
                ((Some(e), _), _) => format!("Magic resist against {}", e.c.name),
                ((None, 0), Some(h)) => format!("{h} can’t hold you as long"),
                ((None, n), Some(h)) => format!("{}, and {h} can’t hold you as long", many(n, foes.len(), "magic")),
                ((None, n), None) => many(n, foes.len(), "magic"),
            },
            _ if worn >= 0.5 && used.contains_key(&id) => format!("{} of {} players buy them{}", pct(worn), mine.name, match s.champs.get(&foe) { Some(f) if matchup.is_some() => format!(" against {}", f.name), _ if map == 12 => " in ARAM".into(), _ => String::new() }),
            _ => does.into(),
        };
        Buy { item: id, gold: s.items[&id].gold, why, boots: true }
    }).collect()
}

/// Three different answers to the enemies in this very game, one or five of them, so the choice stays with the player.
/// Every answer does something against them. What players usually buy only decides between answers. Boots have their own advice, in `boots`.
pub fn counter_items(s: &Statics, me: &Fighter, enemies: &[Fighter], used_by: &HashMap<i64, f64>, map: i64) -> (Option<Threat>, Vec<Buy>) {
    let Some(mine) = s.champs.get(&me.champ) else { return (None, vec![]) };
    let (foes, ahead) = size_up(s, me, enemies);
    let Some(top) = foes.iter().max_by(|a, b| a.near.total_cmp(&b.near)) else { return (None, vec![]) };
    let type_of = if top.has("CriticalStrike") > 0 { "crit" } else if top.has("AttackSpeed") > 1 { "attack speed" }
        else if top.physical() { "attack damage" } else { "magic damage" };
    // Armour on a tank says nothing about the damage to come.
    let hurts = ["Damage", "CriticalStrike", "AttackSpeed", "SpellDamage"].iter().any(|t| top.has(t) > 0);
    let threat = Threat { champ: top.c.id, ahead, line: format!("{} {type_of}", if hurts { "They’re building" } else { "Expect" }) };

    let soft = |e: &Enemy| !front(e.c);
    let front = mine.tags.first().is_some_and(|t| t == "Tank") || (mine.defense >= 6 && mine.range < 300.0);
    let (caster, tank) = (magical(mine), mine.tags.first().is_some_and(|t| t == "Tank" || t == "Support" && mine.tags.iter().any(|t| t == "Tank")));
    let have: HashSet<&str> = me.items.iter().filter_map(|i| s.items.get(i)).map(|i| i.name.as_str()).collect();
    // Six big items leave no room for advice.
    if me.items.iter().filter_map(|i| s.items.get(i)).filter(|i| big(i)).count() >= 6 { return (Some(threat), vec![]); }
    // Cutting healing twice does nothing more. A component still has to be finished.
    let cuts = me.items.iter().filter_map(|i| s.items.get(i)).any(|i| i.finished && i.desc.contains("wounds"));
    let clash = |n: &str| ONE_OF.iter().any(|g| g.contains(&n) && g.iter().any(|x| have.contains(x)));

    // The strongest enemy something is true of. Someone who is ahead of everyone is who you need an answer to first.
    type Is<'a> = &'a dyn Fn(&Enemy) -> bool;
    let who = |p: Is| foes.iter().filter(|e| p(e)).max_by(|a, b| a.near.total_cmp(&b.near));
    let aim = |e: &Enemy| if e.fed { 1.3 } else { 1.0 };
    // How much of their team something is true of: by number or by strength, whichever is more. It counts for half when the one who is ahead isn't among them.
    let some = |p: Is, base: f64, more: f64, n: usize, one: &str, many: &str| {
        let v: Vec<&Enemy> = foes.iter().filter(|e| p(e)).collect();
        let part = (v.len() as f64 / foes.len() as f64).max(v.iter().map(|e| e.share).sum());
        let fed = v.iter().find(|e| e.fed);
        (part >= 0.3).then(|| ((base + more * part) * if fed.is_some() { 1.3 } else if ahead { 0.5 } else { 1.0 }, n,
            match (fed, &v[..]) { (Some(e), _) | (None, [e]) => format!("{} {one}", e.c.name), _ => format!("{} of them {many}", v.len()) }))
    };
    let ad: f64 = foes.iter().filter(|e| e.physical()).map(|e| e.share).sum();
    let locks: f64 = foes.iter().map(|e| e.share * e.c.locks).sum();

    // Without statistics any answer will do. A healer who is alone builds for themselves, so what healers usually buy says nothing.
    let any = used_by.is_empty() || me.alone && mine.mends;
    let crits = any || used_by.iter().any(|(i, u)| *u >= 0.02 && s.items.get(i).is_some_and(|i| i.tags.iter().any(|t| t == "CriticalStrike")));
    let mut ranked: Vec<(f64, &Item, Vec<(f64, usize, String)>)> = s.items.values()
        .filter(|i| i.finished && !i.boots && i.maps.contains(&map) && !have.contains(i.name.as_str()) && !clash(&i.name))
        // Nobody to shield or heal.
        .filter(|i| !me.alone || !i.desc.contains("heal and shield power") && !i.desc.split(|c: char| !c.is_alphabetic()).any(|w| w == "ally" || w == "allies"))
        .filter_map(|i| {
            let (tag, says) = (|t: &str| i.tags.iter().any(|x| x == t), |t: &str| i.desc.contains(t));
            let used = used_by.get(&i.id).copied().unwrap_or(0.0);
            // What players of this champion really buy, or an item that suits the role and answers something specific.
            let usual = used >= 0.02;
            let fits = usual || ({
                ((tank || front && !caster) && (tag("Armor") || tag("SpellBlock")) && !tag("SpellDamage")) || (!tank && caster && tag("SpellDamage")) || (!tank && !front && !caster && tag("Damage") && (crits || !tag("CriticalStrike"))) });
            if !fits { return None; }
            let mut hits: Vec<(f64, usize, String)> = vec![];
            if says("wounds") && !cuts { if let Some(e) = who(&|e| e.heals() && (!says("struck by an attack") || e.attacks())) { hits.push((0.55 * aim(e), 1, format!("Cuts {}’s healing", e.c.name))); } }
            // By what you get for the gold: Kaenic Rookern has twice the magic resist of Hollow Radiance. A tank is no reason to hurry.
            let resist = |stat: &str, part: f64, e: &Enemy| if e.is("Tank") { 0.6 } else { 1.0 } * (0.2 + 0.4 * part) * (amount(i, stat) / i.gold as f64 * 50.0).clamp(0.5, 1.3);
            if tag("Armor") && ad >= FEW { if let Some(e) = who(&|e| e.physical()) {
                let n = &e.c.name;
                hits.push((aim(e) * resist("armor", ad, e), 4, if says("damage from attacks") && e.attacks() { format!("Softens {n}’s attacks") } else { format!("Armor against {n}") })); } }
            if tag("SpellBlock") && 1.0 - ad >= FEW { if let Some(e) = who(&|e| !e.physical()) {
                let n = &e.c.name;
                hits.push((aim(e) * resist("magic resist", 1.0 - ad, e), 5, if says("magic shield") { format!("Shields you from {n}’s magic damage") }
                    else if says("heals and shields on you") && HEALERS.contains(&mine.key.as_str()) { format!("Magic resist against {n}, and you heal more") }
                    else if says("more magic damage") && caster { format!("Magic resist against {n}, and you hit harder") } else { format!("Magic resist against {n}") })); } }
            // The rest is worth less against a weaker enemy.
            let mut hit = |e: Option<&Enemy>, score: f64, n: usize, say: &dyn Fn(&str) -> String| if let Some(e) = e { hits.push((score * e.near * aim(e), n, say(&e.c.name))); };
            if says("less damage from critical") { hit(who(&|e| e.has("CriticalStrike") > 0), 0.85, 2, &|n| format!("{n}’s crits hit you softer")); }
            if says("attack speed of nearby") { hit(who(&|e| e.has("AttackSpeed") > 0), 0.8, 3, &|n| format!("Slows {n}’s attacks")); }
            if says("spell shield") { hit(who(&|e| !e.physical() || e.c.locks >= 1.0), 0.25, 6, &|n| format!("Blocks one of {n}’s spells")); }
            if says("enter stasis") { hit(who(&|e| e.is("Assassin") || e.fed && e.physical()), 0.35, 7, &|n| format!("Lets you wait out {n}")); }
            if says("below 30%") { hit(who(&|e| (e.is("Assassin") || e.fed) && !(says("taking magic damage") && e.physical())), 0.3, 13, &|n| format!("Keeps you alive when {n} bursts you")); }
            if says("upon taking lethal damage") { hit(who(&|e| e.is("Assassin") || e.fed), 0.35, 13, &|n| format!("Brings you back if {n} kills you")); }
            if tag("Tenacity") && locks >= 0.8 { hit(who(&|e| e.c.locks >= 1.0), (0.15 * locks).min(0.35), 11, &|n| if says("from an ally") { format!("Frees an ally from {n}’s crowd control") }
                else if says("removes all crowd control") { format!("Frees you from {n}’s crowd control") } else { format!("Shortens {n}’s crowd control") }); }
            if tag("Slow") && mine.range >= 400.0 { hit(who(&|e| e.c.range < 300.0), 0.25, 12, &|n| format!("Keeps {n} at a distance")); }
            for (pen, stat, block, name) in [("ArmorPenetration", "lethality", "Armor", "armor"), ("MagicPenetration", "magic penetration", "SpellBlock", "magic resist")] {
                if !tag(pen) { continue; }
                // A fixed amount is for soft targets, a percentage for those who stack it.
                if amount(i, stat) > 0.0 && !says("% magic penetration") {
                    hits.extend(some(&|e| e.has(block) == 0 && soft(e), 0.15, 0.25, 9, &format!("hasn’t bought any {name}"), &format!("haven’t bought any {name}")));
                } else { hits.extend(some(&|e| e.has(block) > 0, 0.2, 0.4, 8, &format!("is buying {name}"), &format!("are buying {name}")).or_else(|| some(&|e| e.is("Tank"), 0.1, 0.2, 8, "is tanky", "are tanky"))); }
            }
            if says("max health magic damage") || says("current health") || says("their bonus health") { hits.extend(some(&|e| e.is("Tank") || e.has("Health") >= 2, 0.3, 0.3, 10, "has a lot of health", "have a lot of health")); }
            // Something others don't buy needs a stronger reason. Resistance is one when nearly all of the damage is of that kind, and always for a tank.
            let sure = if tank { kind(i) == "Tank" && !tag("OnHit") } else { ad.max(1.0 - ad) >= 0.6 };
            if !usual && !hits.iter().any(|h| any || matches!(h.1, 1 | 2 | 3 | 7) || ahead && h.1 == 13 || caster && h.1 == 6 || sure && matches!(h.1, 4 | 5)) { return None; }
            // Nothing against these enemies: then it's no advice, however popular it is.
            if hits.is_empty() { return None; }
            hits.sort_by(|a, b| b.0.total_cmp(&a.0));
            // Part of the price is for a resistance that does nothing here.
            let wasted = tag("Armor") && !tag("SpellBlock") && ad < FEW || tag("SpellBlock") && !tag("Armor") && 1.0 - ad < FEW;
            let score = hits.iter().map(|h| h.0).sum::<f64>() + used * 0.6 - if usual { 0.0 } else { 0.15 } - if wasted { 0.2 } else { 0.0 };
            Some((score, i, hits))
        }).collect();
    ranked.sort_by(|a, b| b.0.total_cmp(&a.0).then(a.1.id.cmp(&b.1.id)));
    // Prefer three different reasons over three versions of the same answer. An item with two reasons gives the one that isn't there yet.
    let mut out: Vec<(usize, Buy)> = vec![];
    for again in [false, true] { for (_, i, hits) in &ranked {
        if out.len() == 3 || out.iter().any(|o| o.1.item == i.id) { continue; }
        if let Some(h) = hits.iter().find(|h| again || !out.iter().any(|o| o.0 == h.1)) { out.push((h.1, Buy { item: i.id, gold: i.gold, why: h.2.clone(), boots: false })); }
    } }
    (Some(threat), out.into_iter().map(|o| o.1).collect())
}

const UDYR: i64 = 77;
/// Their first rank of R is free, so it is not a point spent: Karma, Elise, Nidalee, Jayce.
const FREE_R: [i64; 4] = [43, 60, 76, 126];
/// The usual limits do not hold for these: Udyr, Aphelios, Jayce. Their order is followed as it is.
const OWN_RULES: [i64; 3] = [UDYR, 523, 126];

/// The two most common ways to play a champion with their win rates, the better one first, when both are common enough and the choice matters.
pub fn two_ways(styles: &[crate::opgg::Style]) -> Vec<(String, f64)> {
    let mut s: Vec<_> = styles.iter().filter(|s| s.games >= 500).take(2).map(|s| (s.name.to_lowercase(), s.wins as f64 / s.games as f64)).collect();
    s.sort_by(|a, b| b.1.total_cmp(&a.1));
    if s.len() == 2 && s[0].1 - s[1].1 >= 0.02 { s } else { vec![] }
}

/// Why an ARAM champion is or isn't for you, in a few words: the better way to play it, and your own record.
pub fn aram_why(styles: &[crate::opgg::Style], mine: Option<[i64; 2]>) -> String {
    let style = two_ways(styles).first().map(|s| format!("wins {} as {}", pct(s.1), s.0));
    let you = mine.filter(|m| m[1] >= 2).map(|m| format!("you won {} of {}", m[0], m[1]));
    let t = [style, you].into_iter().flatten().collect::<Vec<_>>().join(", and ");
    t.chars().take(1).flat_map(char::to_uppercase).chain(t.chars().skip(1)).collect()
}

/// How you fit with the champions already on your team, from what their abilities do. At most two sentences. On the Rift only what the results bear out counts as something your team lacks, see `MIX`.
pub fn team_fit(me: &Champ, team: &[&Champ], rift: bool) -> Vec<String> {
    let first = |c: &Champ, t: &str| c.tags.first().is_some_and(|x| x == t);
    let carry = |c: &Champ| first(c, "Marksman") || (c.attack >= 8 && c.magic <= 5);
    let burst = |c: &Champ| first(c, "Mage") || first(c, "Assassin");
    // Samira's text only says what she does to enemies someone else knocked up.
    let lifts = |c: &Champ| c.key != "Samira" && ["knocks up", "knocking up", "knock up", "airborne", "knocked up", "knocks them up"].iter().any(|w| c.text.contains(w) || c.ult_text.contains(w));
    let needs_lift = |c: &Champ| c.key == "Yasuo";
    let mut out: Vec<(f64, String)> = vec![];
    if let Some(y) = team.iter().find(|c| needs_lift(c)).filter(|_| lifts(me)) { out.push((3.0, format!("Your knock-ups let {} use their ultimate", y.name))); }
    if needs_lift(me) { match team.iter().find(|c| lifts(c)) { Some(c) => out.push((3.0, format!("{} knocks enemies up for your ultimate", c.name))), None => if team.len() >= 3 { out.push((2.0, "Nobody else knocks enemies up for your ultimate".into())) } } }
    if me.mends { if let Some(c) = team.iter().find(|c| carry(c)) { out.push((2.6, format!("Your heals and shields keep {} alive", c.name))); } }
    if carry(me) { if let Some(c) = team.iter().find(|c| c.mends) { out.push((2.5, format!("{} can keep you alive, so stay close", c.name))); } }
    if me.locks >= 0.8 { if let Some(c) = team.iter().filter(|c| burst(c) || carry(c)).max_by(|a, b| (a.magic + a.attack).cmp(&(b.magic + b.attack)).then(b.id.cmp(&a.id))) { out.push((2.2, format!("You lock enemies down and {} finishes them", c.name))); } }
    if (burst(me) || carry(me)) && me.locks < 0.8 { if let Some(c) = team.iter().filter(|c| c.locks >= 0.8).max_by(|a, b| a.locks.total_cmp(&b.locks)) { out.push((2.1, format!("Follow up when {} locks someone down", c.name))); } }
    // What the team lacks matters once most of it is known.
    if team.len() >= 3 {
        let all: Vec<&Champ> = team.iter().copied().chain([me]).collect();
        if !rift && !all.iter().any(|c| front(c)) { out.push((2.8, "Nobody can stand in front yet".into())); } else if front(me) && !team.iter().any(|c| front(c)) { out.push((2.7, "You’re the only one who can stand in front".into())); }
        if all.iter().all(|c| magical(c)) { out.push((if rift { 3.1 } else { 2.4 }, "Your team only deals magic damage, so magic resist is all they need".into())); }
        if !all.iter().any(|c| magical(c)) { out.push((if rift { 3.1 } else { 2.4 }, "Your team only deals physical damage, so armor is all they need".into())); }
        if rift && all.len() == 5 {
            let (magic, not): (Vec<&Champ>, Vec<&Champ>) = all.iter().copied().partition(|c| magical(c));
            let mut only = |v: &[&Champ], kind: &str, resist: &str| if let [c] = v { out.push((3.1, if c.id == me.id { format!("You’re the only one with {kind} damage, so {resist} works on everyone else") } else { format!("Only {} deals {kind} damage, so {resist} works on everyone else", c.name) })); };
            only(&magic, "magic", "armor"); only(&not, "physical", "magic resist");
        }
        if !rift && all.iter().map(|c| c.locks).sum::<f64>() < 0.8 { out.push((2.0, "Your team has very little crowd control".into())); }
    }
    out.sort_by(|a, b| b.0.total_cmp(&a.0));
    out.into_iter().take(2).map(|x| x.1).collect()
}

pub const FLASH: i64 = 4;
const SMITE: i64 = 11;
/// The spells you can choose yourself. Some modes fill in others, such as the ones for Ultimate Spellbook.
const CHOICE: [i64; 11] = [1, 3, FLASH, 6, 7, SMITE, 12, 13, 14, 21, 32];
/// Both are spells you can choose, and League has shown them already.
pub fn changeable(now: [i64; 2]) -> bool { now.iter().all(|s| CHOICE.contains(s)) }
/// The two summoner spells for a champion: what most players take, or else what the lane or ARAM usually takes, or else Flash and Ignite.
/// Smite goes to the jungle and nowhere else, whatever the numbers say. `may` is what League offers in this mode, and nothing else is taken:
/// ARAM numbers have Exhaust in them, which Mayhem doesn't have.
pub fn spells(aram: bool, lane: &str, usual: &[i64], may: Option<&HashSet<i64>>) -> Option<[i64; 2]> {
    let jungle = lane == "JUNGLE";
    let most = match *usual { [a, b] if a != b && [a, b].contains(&SMITE) == jungle => Some([a, b]), _ => None };
    let here = match lane { _ if aram => [FLASH, 32], "TOP" | "MIDDLE" => [FLASH, 12], "JUNGLE" => [FLASH, SMITE], "BOTTOM" => [FLASH, 21], _ => [FLASH, 14] };
    [most, Some(here), (!jungle).then_some([FLASH, 14])].into_iter().flatten().find(|two| two.iter().all(|s| may.is_none_or(|m| m.contains(s))))
}
/// The Flash key in Settings. None means that nobody chose one and no game has shown it yet.
pub fn flash_side(choice: &str) -> Option<bool> { match choice { "left" => Some(true), "right" => Some(false), _ => None } }
/// Puts two spells on the keys you are used to: what you already have stays where it is, and Flash goes to your Flash key.
/// `fixed` is the key chosen in Settings and beats both.
pub fn on_keys(want: [i64; 2], now: [i64; 2], flash_first: Option<bool>, fixed: Option<bool>) -> [i64; 2] {
    let turned = [want[1], want[0]];
    if want.contains(&FLASH) {
        let first = fixed.unwrap_or(match now { [FLASH, _] => true, [_, FLASH] => false, _ => flash_first.unwrap_or(false) });
        return if (want[0] == FLASH) == first { want } else { turned };
    }
    if now[0] == want[1] || now[1] == want[0] { turned } else { want }
}
/// Which key your Flash was on in most of your last games. None without any.
pub fn flash_key(history: &serde_json::Value) -> Option<bool> {
    let (mut first, mut second) = (0, 0);
    for g in history["games"]["games"].as_array()? { let p = &g["participants"][0]; if p["spell1Id"] == FLASH { first += 1; } else if p["spell2Id"] == FLASH { second += 1; } }
    (first + second > 0).then_some(first > second)
}
/// Remembers what Peel set, so a change you make yourself is noticed and left alone.
#[derive(Debug, Default, Clone)]
pub struct SpellHand { seen: Option<[i64; 2]>, set: Option<([i64; 2], f64)>, /** written, but League hasn't shown them yet */ news: bool, refused: u32, pub yours: bool, /** Peel came in the middle and can't tell whose they are, so they count as yours */ pub late: bool }
impl SpellHand {
    /// For a champion select that was already running. What Peel set there before a restart is still its own, and anything else may be your choice.
    pub fn join(yours: bool, set: Option<[i64; 2]>) -> Self { Self { yours: yours || set.is_none(), late: !yours && set.is_none(), seen: set, set: set.map(|s| (s, 0.0)), ..Default::default() } }
    /// You clicked Peel's own in the app, so what is there now is no longer your choice. When it's what Peel has just set, there is nothing to forget.
    pub fn ask(&mut self, now: [i64; 2]) { if self.yours || self.set.is_none_or(|s| s.0 != now) { *self = Self::default(); } }
    /// What League showed first, before anything else is asked. Zeros mean that it isn't ready yet.
    pub fn look(&mut self, now: [i64; 2]) { if !now.contains(&0) { self.seen.get_or_insert(now); } }
    /// League took them just now, and from here on it may be a moment behind. The answer itself can take long too.
    pub fn took(&mut self, at: f64) { if let Some(s) = &mut self.set { s.1 = at; } }
    /// The spells from before, once League shows ours. Only once for each change, to tell you about it.
    pub fn landed(&mut self, now: [i64; 2]) -> Option<[i64; 2]> { if self.set.is_some_and(|s| s.0 == now) && std::mem::take(&mut self.news) { self.seen } else { None } }
    /// While Peel has nothing to set or isn't allowed to: only notice when you change them.
    pub fn watch(&mut self, now: [i64; 2]) {
        if now.contains(&0) { return; }
        let before = *self.seen.get_or_insert(now);
        if now != self.set.map_or(before, |s| s.0) && !(self.news && now == before) { self.yours = true; }
    }
    /// What to set now, if anything. `now` is what League shows, `at` the time in seconds.
    pub fn step(&mut self, now: [i64; 2], want: [i64; 2], at: f64) -> Option<[i64; 2]> {
        if self.yours || self.refused >= 3 || !changeable(now) { return None; }
        let before = *self.seen.get_or_insert(now);
        match self.set {
            // League can show the old spells for a moment after a change. Once it has shown ours, the old ones are your doing.
            Some((s, t)) if now != s => { if now == before && self.news && at - t < 3.0 { return None; } self.yours = true; return None; }
            // Also when you picked just what Peel would have set, or set it yourself because League refused.
            None if now != before => { self.yours = true; return None; }
            _ => {}
        }
        if now == want { return None; }
        self.seen = Some(now);
        self.set = Some((want, at));
        self.news = true;
        Some(want)
    }
    /// League did not take them, so finding the old ones later is not your doing. Tried again a few times.
    pub fn refuse(&mut self) { self.set = None; self.news = false; self.refused += 1; }
}

/// One way to chain abilities. `keys` is empty when the source only names it, and then the video has to explain it.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Combo { pub kind: &'static str, pub keys: Vec<&'static str>, pub name: String, pub video: String }

/// "Q + E + W", "AEWA" or "Q2+AA+Flash" as single steps. None when a word is not a key.
pub fn combo_keys(name: &str) -> Option<Vec<&'static str>> {
    let mut keys = vec![];
    for word in name.to_uppercase().split(|c: char| c.is_whitespace() || "+,>-".contains(c)).filter(|w| !w.is_empty()) {
        match word {
            "FLASH" => keys.push("Flash"), "IGNITE" => keys.push("Ignite"), "TIAMAT" | "TIAMET" => keys.push("Tiamat"), "WARD" => keys.push("Ward"),
            "ULT" => keys.push("R"), "AA" => keys.push("A"),
            // Q2 is the second cast of Q.
            _ => match word.trim_end_matches(|c: char| c.is_ascii_digit()) {
                "" => return None,
                "AA" => keys.push("A"),
                w => for c in w.chars() { keys.push(match c { 'Q' => "Q", 'W' => "W", 'E' => "E", 'R' => "R", 'A' => "A", 'F' => "Flash", _ => return None }); }
            }
        }
    }
    (keys.len() >= 2).then_some(keys)
}
/// The most complete combo with the ultimate, without it and with Flash. Nobody publishes which one does the most damage,
/// so the one that uses the most abilities in the fewest steps wins. Combos that are only named fill up the three.
pub fn combos(all: &[(String, String)]) -> Vec<Combo> { some_combos(all, 3) }
/// The same three first, and then the others. Two with the same keys are one.
pub fn some_combos(all: &[(String, String)], n: usize) -> Vec<Combo> {
    let read: Vec<Combo> = all.iter().filter_map(|(name, video)| {
        let keys = combo_keys(name).filter(|k| k.len() <= 10)?;
        let kind = if keys.contains(&"Flash") { "With Flash" } else if keys.contains(&"R") { "With your ultimate" } else { "Basic" };
        Some(Combo { kind, keys, name: name.clone(), video: video.clone() })
    }).collect();
    let abilities = |c: &Combo| ["Q", "W", "E", "R"].iter().filter(|k| c.keys.contains(k)).count();
    let mut out: Vec<Combo> = ["With your ultimate", "Basic", "With Flash"].iter()
        .filter_map(|k| read.iter().filter(|c| c.kind == *k).min_by_key(|c| (4 - abilities(c), c.keys.len())).cloned()).collect();
    if n > 3 { for c in read { if out.len() < n && !out.iter().any(|o| o.keys == c.keys) { out.push(c); } } }
    for (name, video) in all.iter().filter(|c| !c.1.is_empty() && combo_keys(&c.0).is_none()) {
        if out.len() >= n { break; }
        let mut c = name.chars();
        out.push(Combo { kind: "", keys: vec![], name: c.next().into_iter().flat_map(char::to_uppercase).chain(c).collect(), video: video.clone() });
    }
    out
}

/// What an item is for, in the words players use for a build.
fn kind(i: &Item) -> &'static str {
    let tag = |t: &str| i.tags.iter().any(|x| x == t);
    let tough = tag("Health") || tag("Armor") || tag("SpellBlock");
    if i.boots { "" } else if i.desc.contains("lethality") { "Lethality" } else if tag("CriticalStrike") { "Crit" }
    else if i.desc.contains("heal and shield power") { "Enchanter" } else if tag("SpellDamage") { "AP" }
    else if tag("AttackSpeed") && !tough { "On-hit" } else if tag("Damage") { if tough { "Bruiser" } else { "AD" } } else if tough { "Tank" } else { "" }
}
/// The name of a build: what most of it is, or both halves when it is mixed.
fn style(s: &Statics, items: &[i64]) -> String {
    let mut n: Vec<(&str, usize)> = vec![];
    for k in items.iter().filter_map(|i| s.items.get(i)).map(kind).filter(|k| !k.is_empty()) { match n.iter_mut().find(|x| x.0 == k) { Some(x) => x.1 += 1, None => n.push((k, 1)) } }
    n.sort_by_key(|x| -(x.1 as i64));
    match n[..] { [a, b, ..] if b.1 >= 2 && b.1 + 1 >= a.1 => format!("{} / {}", a.0, b.0), [a, ..] => a.0.into(), _ => "Usual".into() }
}

/// The lanes where a champion's other styles are built, most played first, going by its ARAM games. Only styles that enough people play.
pub fn style_lanes(styles: &[crate::opgg::Style]) -> Vec<&'static str> {
    let all: i64 = styles.iter().map(|x| x.games).sum();
    let mut out = vec![];
    for x in styles.iter().filter(|x| x.games >= 1000 && x.games * 10 >= all) {
        let lane = match x.name.as_str() { "Mage" => "MIDDLE", "Marksman" => "BOTTOM", "Fighter" | "Tank" => "TOP", "Controller" => "UTILITY", _ => continue };
        if !out.contains(&lane) { out.push(lane); }
    }
    out
}

/// One way to build a champion, such as "Crit" or "AP / Tank". Each is a page in League's own shop.
#[derive(Debug, Clone, Default, Serialize, PartialEq)]
pub struct Way { pub name: String, /** in the order you buy them */ pub items: Vec<i64> }

/// The finished items players buy on the champion, most bought first. What this mode buys counts most.
fn popular(s: &Statics, builds: &[Build], map: i64) -> Vec<i64> {
    let mut used: HashMap<i64, f64> = HashMap::new();
    for (n, b) in builds.iter().enumerate() { for (i, u) in b.used.iter().filter(|u| s.items.get(u.0).is_some_and(|x| x.finished && x.maps.contains(&map)) && *u.1 >= 0.01) { let x = used.entry(*i).or_default(); *x = x.max(if n == 0 { *u } else { u * 0.5 }); } }
    let mut v: Vec<(i64, f64)> = used.into_iter().collect();
    v.sort_by(|a, b| b.1.total_cmp(&a.1).then(a.0.cmp(&b.0)));
    v.into_iter().map(|x| x.0).collect()
}

/// The ways to build a champion, the usual one first. The first of `builds` is that of this mode. The others are the same champion
/// in other lanes or modes. Every item is one that players really buy on the champion; where a style has at least three such items,
/// it is a way of its own. Up to four: other styles first, and then the same style with other items.
pub fn ways(s: &Statics, builds: &[Build], map: i64) -> Vec<Way> {
    let Some(main) = builds.first() else { return vec![] };
    let done = |i: &i64| s.items.get(i).is_some_and(|x| x.finished && x.maps.contains(&map));
    let clash = |a: i64, b: i64| a == b || (s.items[&a].boots && s.items[&b].boots) || ONE_OF.iter().any(|g| g.contains(&s.items[&a].name.as_str()) && g.contains(&s.items[&b].name.as_str()));
    let popular = popular(s, builds, map);
    let fill = |mut v: Vec<i64>, more: &[i64]| { for &i in more { if v.len() < 6 && !v.iter().any(|x| clash(*x, i)) { v.push(i); } } v };

    let core: Vec<i64> = main.items.iter().copied().filter(done).collect();
    if core.is_empty() { return vec![]; }
    let mut all: Vec<(String, Vec<i64>)> = vec![(style(s, &core), core.clone())];
    let mut same: Vec<(String, Vec<i64>)> = vec![];
    for b in &builds[1..] {
        let v: Vec<i64> = b.items.iter().copied().filter(done).collect();
        if b.games >= 200 && v.len() >= 4 { let x = (style(s, &v), fill(v, &core)); same.push(x.clone()); all.push(x); }
    }
    for k in ["Bruiser", "Lethality", "Crit", "On-hit", "AP", "Tank", "Enchanter"] {
        let own = fill(vec![], &popular.iter().copied().filter(|i| kind(&s.items[i]) == k || (k == "Crit" && s.items[i].tags.iter().any(|t| t == "CriticalStrike"))).collect::<Vec<_>>());
        if own.len() < 3 { continue; }
        // First item, boots, the rest: the order you buy them in.
        let mut v = vec![own[0]];
        v = fill(v, &core.iter().copied().filter(|i| s.items[i].boots).collect::<Vec<_>>());
        v = fill(v, &own[1..]);
        // With only three such items the rest of the build is the usual one, and the name says so.
        let usual = &all[0].0;
        let name = if own.len() > 3 || usual.contains('/') || usual == k { k.to_string() } else { format!("{k} / {usual}") };
        all.push((name, fill(v, &core)));
    }
    // The same six items under another name are no other build.
    let mut seen: Vec<(String, Vec<i64>)> = vec![];
    all.retain(|x| { let mut v = x.1.clone(); v.sort_unstable(); let new = !seen.iter().any(|y| y.0 == x.0 || y.1 == v); seen.push((x.0.clone(), v)); new });
    all.truncate(4);
    // Two ways to be a tank are two builds as well, when at least two big items differ. The first item that is new gives the name.
    for (name, items) in same {
        let big = |v: &[i64]| v.iter().copied().filter(|i| !s.items[i].boots).collect::<Vec<_>>();
        if all.len() >= 4 || all.iter().any(|a| big(&a.1).iter().filter(|i| items.contains(i)).count() > 3) { continue; }
        if let Some(new) = big(&items).into_iter().find(|i| !all.iter().any(|a| a.1.contains(i))) { all.push((format!("{} {name}", s.items[&new].name), items)); }
    }
    all.into_iter().map(|(name, items)| Way { name, items }).collect()
}

/// From so many games on, the items bought against one opponent say what players build. The stats count far fewer games for items than for the matchup itself:
/// 232 of the 2,961 between Sion and Darius on 27 December 2026.
const MET: i64 = 200;
/// Which way comes first, and why. `used` is what the champion usually buys, `lane` your opponent with what is bought against them, and `enemies` are those known so far, out of `team`.
///
/// It goes by the only two things that hold up. One is what players build against this very opponent. The other is whether the armor or magic resist in it
/// fits the enemies: in 140,000 builds with either of them, from ranked games around patch 26.1, magic resist instead of armor on one item won 1.1 points more for every
/// enemy with magic damage (give or take 0.4). Whether crit, lethality, AP or tank wins more didn't depend on the enemies there, so no reason ever says so.
pub fn best_way(s: &Statics, ways: &[Way], used: &HashMap<i64, f64>, lane: Option<(&Lane, &Champ)>, enemies: &[&Champ], team: usize) -> (usize, String) {
    let Some(usual) = ways.first() else { return (0, String::new()) };
    let lane = lane.filter(|l| l.0.games >= MET);
    let used = lane.map_or(used, |l| &l.0.used);
    // How often the items are bought that only the first of two ways has.
    let bought = |a: &Way, b: &Way| { let v: Vec<f64> = a.items.iter().filter(|i| !b.items.contains(i) && s.items.get(i).is_some_and(|i| !i.boots)).map(|i| used.get(i).copied().unwrap_or(0.0)).collect(); v.iter().sum::<f64>() / v.len().max(1) as f64 };
    // One that nobody is known to buy never goes first by itself, whoever the enemies are. And without an opponent the usual way is never the less popular one, whatever single items say.
    let liked = |w: &Way| { let x = bought(w, usual) / bought(usual, w).max(0.005); if lane.is_some() { x } else { x.min(1.0) } };
    // Nearly half of all champions deal magic damage, so that is what to expect from those who aren't known yet.
    // What is bought against your opponent already has their damage in it, so they don't count once more.
    let magic = enemies.iter().filter(|c| lane.is_none_or(|l| l.1.id != c.id)).map(|c| if magical(c) { 1.0 } else { 0.0 } - 0.46).sum::<f64>();
    let guard = |w: &Way| w.items.iter().filter_map(|i| s.items.get(i)).filter(|i| !i.boots).map(|i| { let has = |t: &str| i.tags.iter().any(|x| x == t) as i64 as f64; has("SpellBlock") - has("Armor") }).sum::<f64>();
    // One item from armor to magic resist changes `guard` by two, so with a push of 0.2 every enemy counts 0.4 for those 1.1 points. Boots get 1.2 for some 3 points.
    let score = |n: usize, push: f64| if n == 0 { 1.0 } else { liked(&ways[n]) * (push * magic * (guard(&ways[n]) - guard(usual))).exp() };
    // Our own margin, so that two that are about as good don't change places for nothing.
    let first = |push: f64| (1..ways.len()).fold(0, |a, n| if score(n, push) > score(a, push) * 1.05 { n } else { a });
    let (at, plain) = (first(0.2), first(0.0));
    let why = if at != plain {
        // The enemies decided it, and more of them deal this kind than usual.
        let v: Vec<&&Champ> = enemies.iter().filter(|c| magical(c) == (magic > 0.0)).collect();
        let deal = if magic > 0.0 { "magic" } else { "physical" };
        if let [one] = v[..] { format!("{} deals {deal} damage", one.name) } else { many(v.len(), team, deal) }
    } else if let Some((_, foe)) = lane { format!("The usual build against {}", foe.name) } else { "The usual build".into() };
    (at, why)
}

/// The ways as pages in League's own shop, with the one at `top` first. `builds` are those the ways came from.
pub fn item_sets(s: &Statics, champ: i64, ways: &[Way], top: usize, builds: &[Build], map: i64, mayhem: bool) -> Vec<serde_json::Value> {
    let (Some(c), Some(main)) = (s.champs.get(&champ), builds.first()) else { return vec![] };
    let ok = |i: &i64| s.items.get(i).is_some_and(|x| x.maps.contains(&map));
    let popular = popular(s, builds, map);
    let block = |name: &str, ids: Vec<i64>, stack: bool| {
        // Two potions are one square with a 2 on it.
        let mut items: Vec<(i64, i64)> = vec![];
        for i in ids { match items.iter_mut().find(|x| stack && x.0 == i) { Some(x) => x.1 += 1, None => items.push((i, 1)) } }
        (!items.is_empty()).then(|| serde_json::json!({ "type": name, "hideIfSummonerSpell": "", "showIfSummonerSpell": "", "items": items.iter().map(|(i, n)| serde_json::json!({ "id": i.to_string(), "count": n })).collect::<Vec<_>>() }))
    };
    let mut pages: Vec<usize> = (0..ways.len()).collect();
    pages.sort_by_key(|n| *n != top);
    pages.into_iter().enumerate().map(|(place, n)| {
        let Way { name, items } = ways[n].clone();
        // The first two big items and the boots, each after the parts it is made of.
        let order: Vec<i64> = items.iter().take(3).flat_map(|i| {
            let mut parts: Vec<i64> = s.items[i].from.iter().copied().filter(|p| ok(p)).collect();
            parts.sort_by_key(|p| -s.items[p].gold);
            parts.dedup();
            parts.into_iter().chain([*i])
        }).collect();
        // What suits this page comes first, or a tank page would offer the mage's items. One odd item, like Shurelya's on a tank, doesn't set the kind.
        let kinds: Vec<&str> = items.iter().map(|i| kind(&s.items[i])).collect();
        let mut other: Vec<i64> = popular.iter().copied().filter(|i| !s.items[i].boots && !items.contains(i)).collect();
        other.sort_by_key(|i| kinds.iter().filter(|k| **k == kind(&s.items[i])).count() < 2);
        other.truncate(8);
        // Weapon of Destiny strengthens the first big item you buy, so the ones with the most on them gain the most.
        let mut first: Vec<i64> = items.iter().copied().filter(|i| !s.items[i].boots).collect();
        first.sort_by_key(|i| -s.items[i].gold);
        first.truncate(if mayhem { 2 } else { 0 });
        // Another style in ARAM starts towards its own first item, with the 1400 gold you get there.
        let start: Vec<i64> = if n > 0 && map == 12 {
            let (mut gold, mut v) = (1400, vec![]);
            let mut parts: Vec<i64> = s.items[&items[0]].from.iter().copied().filter(|p| ok(p)).collect();
            parts.sort_by_key(|p| -s.items[p].gold);
            for p in parts { if s.items[&p].gold <= gold { gold -= s.items[&p].gold; v.push(p); } }
            v
        } else { main.start.iter().copied().filter(|i| ok(i)).collect() };
        let blocks: Vec<_> = [block("Starting Items", start, true), block("Core Build Order", order, false), block("Core Final Build", items, true),
            block("Situational Items", other, true), block("Weapon of Destiny Items", first, true)].into_iter().flatten().collect();
        serde_json::json!({ "title": format!("{}{name} {}", crate::lcu::OURS, c.name), "uid": format!("peel-{champ}-{n}"), "type": "custom", "map": "any", "mode": "any", "startedFrom": "blank",
            // The highest number comes first. League's client keeps nothing else about the order.
            "sortrank": ways.len() - place,
            "associatedChampions": [champ], "associatedMaps": [map], "preferredItemSlots": [], "blocks": blocks })
    }).collect()
}

/// Which ability to level next: what most winning games did at this point, if it is still possible.
pub fn next_skill(champ: i64, seqs: &[String], mut levels: [i64; 4], level: i64) -> Option<char> {
    if FREE_R.contains(&champ) { levels[3] = (levels[3] - 1).max(0); }
    let spent: i64 = levels.iter().sum();
    if seqs.is_empty() || spent >= level || spent >= 18 { return None; }
    let own = OWN_RULES.contains(&champ);
    let can = |k: usize| if own { levels[k] < 6 } else if k == 3 { levels[3] < 3 && level >= [6, 11, 16][levels[3] as usize] } else { levels[k] < 5 && levels[k] < (level + 1) / 2 };
    if !own && can(3) { return Some('R'); }
    let mut votes = [0.0f64; 4];
    for s in seqs {
        // Vote for the first point in this game that goes beyond what you already have.
        let mut seen = [0i64; 4];
        for ch in s.chars() { if let Some(k) = "QWER".find(ch).filter(|k| own || *k < 3) { seen[k] += 1; if seen[k] > levels[k] && can(k) { votes[k] += 1.0; break; } } }
    }
    if own && votes == [0.0; 4] { return None; }
    let k = (0..if own { 4 } else { 3 }).filter(|&k| can(k)).max_by(|&a, &b| votes[a].total_cmp(&votes[b]))?;
    Some(['Q', 'W', 'E', 'R'][k])
}

#[derive(Debug, Clone, Default, Serialize, PartialEq)]
pub struct SkillPlan { pub champ: i64, /** what to take at levels 1 to 3 */ pub start: Vec<char>, /** which to finish first */ pub max: Vec<char> }
/// The whole order in one glance: the first three points, then which ability to finish first, second and third.
pub fn skill_plan(champ: i64, seq: &str) -> Option<SkillPlan> {
    let keys: &[char] = if champ == UDYR { &['Q', 'W', 'E', 'R'] } else { &['Q', 'W', 'E'] };
    if seq.len() < 9 { return None; }
    // Finished first means the most points by level 9, and then the earliest to get there.
    let mut max: Vec<(usize, usize, char)> = keys.iter().map(|&k| {
        let early: Vec<usize> = seq.chars().take(9).enumerate().filter(|x| x.1 == k).map(|x| x.0).collect();
        (early.len(), early.last().copied().unwrap_or(99), k)
    }).collect();
    // The other two are told apart by the points that come after.
    let total = |k: char| seq.matches(k).count();
    max.sort_by(|a, b| b.0.cmp(&a.0).then(total(b.2).cmp(&total(a.2))).then(a.1.cmp(&b.1)));
    let first = max.remove(0);
    max.sort_by(|a, b| total(b.2).cmp(&total(a.2)).then(a.1.cmp(&b.1)));
    Some(SkillPlan { champ, start: seq.chars().take(3).collect(), max: [first].into_iter().chain(max).map(|x| x.2).take(3).collect() })
}

/// Something about to appear on the map.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Spawn { pub name: &'static str, /** seconds */ pub left: i64 }
/// Said a minute ahead, so there is time to walk there, and again for the last seconds. In between the map stays quiet.
fn worth_saying(name: &'static str, at: f64, now: f64) -> Option<Spawn> { let left = (at - now).ceil() as i64; ((1..=15).contains(&left) || (51..=60).contains(&left)).then_some(Spawn { name, left }) }
/// The next big monsters on Summoner's Rift. `kills` as in `live::Live`. Times from the game's files, and for the top side from its patch notes.
pub fn objectives(now: f64, kills: &[(&str, f64, Option<bool>)]) -> Vec<Spawn> {
    let last = |what: &str| kills.iter().filter(|k| k.0 == what).map(|k| k.1).fold(None, |a: Option<f64>, b| Some(a.map_or(b, |a| a.max(b))));
    // Four dragons for one team, and only Elder Dragons come from then on.
    let soul = [Some(true), Some(false)].iter().any(|t| kills.iter().filter(|k| k.0 == "Dragon" && k.2 == *t).count() >= 4);
    let dragon = match (last("Elder"), last("Dragon")) { (Some(t), _) => ("Elder Dragon", t + 360.0), (_, Some(t)) if soul => ("Elder Dragon", t + 360.0), (_, Some(t)) => ("Dragon", t + 300.0), _ => ("Dragon", 300.0) };
    let mut out: Vec<Spawn> = [dragon, ("Void Grubs", 480.0), ("Rift Herald", 900.0), ("Baron", last("Baron").map_or(1200.0, |t| t + 360.0))].into_iter().filter_map(|(n, t)| worth_saying(n, t, now)).collect();
    out.sort_by_key(|s| s.left);
    out
}

#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct AugmentTip { pub id: i64, pub name: String, pub grade: char, pub why: String, /** Peel's own estimate, for a card without a badge on this champion */ pub guess: bool, pub rarity: String, pub icon: String,
    /** the lower, the better, for two cards on the same champion */ #[serde(skip)] pub place: usize }

/// How good each Mayhem augment is on each champion, read from the stats site once a patch: six badges, best first, and the 15 champions whose badges are most like yours.
#[derive(serde::Deserialize)]
struct Badges { cards: Vec<String>, champs: HashMap<i64, Vec<Vec<usize>>>, alike: HashMap<i64, Vec<i64>> }
/// For each champion the badge of a card, from 0 to 5, and its place among all of them.
static BADGES: LazyLock<(HashMap<i64, HashMap<String, (usize, usize)>>, HashMap<i64, Vec<i64>>)> = LazyLock::new(|| {
    let b: Badges = serde_json::from_str(include_str!("../data/augments.json")).expect("bundled augment badges");
    let list = |t: &Vec<Vec<usize>>| t.iter().enumerate().flat_map(|(n, l)| l.iter().map(move |i| (n, *i))).enumerate().map(|(at, (n, i))| (card_key(&b.cards[i]), (n, at))).collect();
    (b.champs.iter().map(|(c, t)| (*c, list(t))).collect(), b.alike)
});
/// The same card is called "Quest: Sneakerhead" in one place and "Sneakerhead" in another, and "Get Excited!" loses its exclamation mark. One is only called "???".
pub fn card_key(name: &str) -> String {
    let key: String = name.strip_prefix("Quest: ").unwrap_or(name).to_lowercase().chars().filter(|c| c.is_alphanumeric()).collect();
    if key.is_empty() { name.into() } else { key }
}

/// The letter for a card on the champion you play. A card that has no badge there is one that hardly anyone takes on them. The champions most alike then say how good it is, and that is marked as a guess.
pub fn grade_augment(c: &Champ, a: &Augment) -> AugmentTip {
    let (key, (all, alike)) = (card_key(&a.name), &*BADGES);
    let tip = |badge: usize, at: usize, guess: bool, why: &str| AugmentTip { id: a.id, name: a.name.clone(), grade: ['S', 'A', 'B', 'C', 'D', 'D'][badge], why: why.into(), guess, rarity: a.rarity.clone(), icon: a.icon.clone(), place: badge * 1000 + at };
    if let Some((badge, at)) = all.get(&c.id).and_then(|l| l.get(&key)) { return tip(*badge, *at, false, ""); }
    let of = |l: &HashMap<String, (usize, usize)>| l.get(&key).map(|b| b.0);
    let near = alike.get(&c.id);
    let has: Vec<usize> = match near { Some(ids) => ids.iter().filter_map(|o| of(all.get(o)?)).collect(), None => all.values().filter_map(of).collect() };
    // Nobody at all has a badge for it, so it is new: then only its text can tell.
    if has.is_empty() && !all.values().any(|l| l.contains_key(&key)) { return rate_augment(c, a); }
    // Measured on patch 26.24: a card that champions like yours almost never take is weak on you too, however good it is on others.
    if has.len() < 3 { return tip(4, 999, true, "Champions like yours hardly ever take it"); }
    let badge = (has.iter().sum::<usize>() as f64 / has.len() as f64).round() as usize;
    let word = ["very strong", "strong", "decent", "weak", "weak", "weak"][badge];
    tip(badge, 500, true, &format!("It’s {word} on {}", if near.is_some() { "champions like yours" } else { "most champions" }))
}

/// Which of the offered cards to mark: the one that is highest on your champion's list. Two are marked only when nothing tells them apart, and none when that goes for all.
pub fn best_cards(places: &[usize]) -> Vec<bool> {
    let top = places.iter().min().filter(|p| **p < usize::MAX);
    let best: Vec<bool> = places.iter().map(|p| Some(p) == top).collect();
    if best.len() > 1 && best.iter().all(|b| *b) { vec![false; best.len()] } else { best }
}

/// How well an augment suits a champion's kit, for cards that are too new to have a badge on anyone. This is Peel's opinion from the rules text, not a win rate:
/// Riot does not allow augment win rates to be shown, and does not share Mayhem matches.
pub fn rate_augment(c: &Champ, a: &Augment) -> AugmentTip {
    let (front, caster) = (front(c), magical(c));
    let attacker = c.tags.iter().any(|t| t == "Marksman") || (c.attack >= 7 && c.magic <= 5);
    let melee = c.range < 300.0;
    let tip = |grade: char, why: &str| AugmentTip { id: a.id, name: a.name.clone(), grade, why: why.into(), guess: true, rarity: a.rarity.clone(), icon: a.icon.clone(), place: "SABCD".find(grade).map_or(usize::MAX, |n| n * 1000 + 900) };
    // A card built around one item is only as good as that item is on you. The name alone says enough.
    let card = format!("{} {}", a.name, a.desc).to_lowercase();
    for (words, fits, why) in [
        (&["rabadon", "stormsurge", "deathfire", "zhonya"][..], caster && !front, "Built around a mage item"),
        (&["sunfire", "bami", "heartsteel", "thornmail", "zz'rot"][..], front, "Built around a tank item"),
        (&["the collector", "cutlass", "berserker's", "infinity edge"][..], attacker, "Built around an attack item"),
        (&["black cleaver", "sundered sky", "death's dance", "hydra"][..], !caster && melee, "Built around a fighter item"),
        (&["hubris"][..], !caster && !front, "Built around a lethality item"),
        (&["mikael", "innervating locket"][..], c.mends, "Built around a support item"),
    ] { if words.iter().any(|w| card.contains(w)) { return if fits { tip('A', why) } else { tip('C', "Needs an item you don’t buy") }; } }
    if a.desc.is_empty() { return tip('?', "It’s new, so Peel can’t judge it yet"); }
    let d = a.desc.to_lowercase();
    let has = |w: &[&str]| w.iter().any(|w| d.contains(w));
    if has(&["headwear", "hats give"]) { return tip('C', "Only works if you buy hat items"); }
    let (locks, mends) = (c.locks, c.mends);
    let mut pts: Vec<(f64, &str)> = vec![];
    let mut on = |cond: bool, p: f64, why: &'static str| if cond { pts.push((p, why)); };

    let crit = has(&["crit"]);
    let attacks = has(&["your attacks", "basic attack", "attack speed", "on-hit", "next attack", "th attack", "x attacks", "attacks fired", "energized attack", "attacks grant", "attacks deal"]);
    // Haste on the Snowball does nothing for your own abilities.
    let spells = !has(&["snowball"]) && has(&["ability haste", "abilities", "ability damage", "ability power", "casting", "your next ability", "recast"]);
    let sturdy = has(&["max health", "x shield", "gain x shield", " health and", "gain x health", "armor", "magic resist", "damage reduction", "tenacity"]) && !has(&["target's max health", "x max health magic", "x max health true", "max health physical"]);
    on(crit && attacker, 1.6, "Your attacks make full use of crit");
    on(crit && !attacker, -1.4, "You rarely build crit");
    on(attacks && attacker, 1.2, "You attack all the time");
    on(attacks && !attacker, -1.0, "You don’t attack often enough");
    on(spells && caster, 1.1, "Your damage comes from abilities");
    on(spells && !caster && !attacker, 0.4, "Helps you cast more often");
    on(spells && caster && c.basic_cd < 8.5, 0.5, "You cast often enough to use it");
    let trigger = has(&["immobiliz", "grounding"]);
    on(trigger && locks >= 0.8, 1.6, "Your crowd control sets it off");
    on(trigger && (0.35..0.8).contains(&locks), 0.6, "You can set it off now and then");
    on(trigger && locks < 0.35, -1.6, "You don’t have much crowd control to set it off");
    on(has(&["on an ally", "an ally", "nearby allies", "allies"]) && has(&["heal", "shield"]) && mends, 2.0, "You already protect your allies");
    on(has(&["on an ally", "shielding an ally", "healing or shielding"]) && !mends, -1.8, "You can’t heal or shield allies");
    on(sturdy && front, 1.3, "You fight in front, so toughness pays off");
    on(sturdy && !front && melee, 0.6, "Helps you survive going in");
    on(sturdy && !front && !melee, -0.3, "You’d rather stay out of reach");
    on(has(&["ultimate"]) && c.ult_cd.first().is_some_and(|x| *x <= 100.0), 0.9, "Your ultimate comes back fast");
    on(has(&["ultimate"]) && c.ult_cd.first().is_some_and(|x| *x > 100.0), 0.4, "Works with your ultimate");
    on(has(&["become large"]), 0.8, "The extra size and stats suit you");
    on(has(&["mana"]) && !c.mana, -2.0, "You don’t use mana");
    on(has(&["become melee"]) && melee, -2.0, "You’re already melee");
    on(has(&["random"]) && has(&["augment", "dragon soul"]), 0.7, "Strong whatever you roll");
    on(has(&["true damage", "max health magic", "max health true"]), 0.5, "Good into tanky teams");
    on(has(&["snowball"]) && melee, 0.7, "Gets you into the fight");
    on(has(&["snowball"]) && !melee, -0.6, "You don’t want to land in the middle");

    let fighter = !caster && !front;
    on(has(&["attack range"]) && attacker && !melee, 2.1, "More range is your best stat");
    on(has(&["attack range"]) && !attacker, -0.8, "You rarely rely on attacks");
    on(has(&["attack damage"]) && !has(&["ability power"]) && caster, -1.3, "You don’t build attack damage");
    on(has(&["attack damage"]) && !caster, 1.0, "Attack damage is what you build");
    on(has(&["lethality"]) && fighter, 1.0, "Lethality fits your damage");
    on(has(&["lethality"]) && !fighter, -0.9, "You don’t build lethality");
    on(has(&["omnivamp"]) && !caster, 1.2, "Long fights heal you back up");
    on(has(&["omnivamp"]) && caster, 0.4, "You heal a bit from your damage");
    on(has(&["heal and shield power"]) && mends, 1.9, "Your heals and shields get stronger");
    on(has(&["heal and shield power"]) && !mends, -1.4, "You can’t heal or shield allies");
    let close = has(&["nearby enem", "around you", "orbit you", "circular"]);
    on(close && front, 1.2, "Hits everyone you stand next to");
    on(close && melee && !front, 0.7, "Works while you’re up close");
    on(close && !melee, -0.5, "You rarely stand that close");
    on(!close && has(&["autocast", "automatically cast", "periodically"]), 0.6, "Works by itself");
    on(has(&["on death", "when you die"]) && front, 0.5, "You’re often the first one in");
    on(has(&["on death,", "when you die"]) && !front, -0.7, "Only helps once you’re dead");
    on(has(&["movement speed", "move speed"]) && melee, 0.6, "Helps you reach them");
    on(has(&["movement speed", "move speed"]) && !melee, 0.3, "Helps you keep your distance");
    on(has(&["stat anvil"]), 1.1, "Plain stats suit anyone");
    on(has(&["adaptive force"]), 0.6, "Adds damage to any build");
    on(has(&["gain x gold", "receive x gold", "to gain x gold"]), 0.4, "You get your items sooner");
    on(has(&["invulnerable"]), 1.2, "Invulnerability is strong on anyone");
    on(has(&["cooldown reduction"]), if caster { 1.4 } else { 0.7 }, "You can cast more often");
    on(has(&["health regen", "missing health", "restores x health", "restore x health"]), if front { 1.0 } else { 0.4 }, "Keeps you in the fight");
    on(has(&["become tiny"]), if front { -1.2 } else { 1.2 }, "How good it is depends on your size");
    on(has(&["your summons"]), if ["Annie", "Malzahar", "Yorick", "Heimerdinger", "Zyra", "Elise", "Ivern", "Naafiri", "Shaco"].contains(&c.key.as_str()) { 2.1 } else { -2.0 }, "Only matters if you have summons");
    on(has(&["from over x units"]), if melee { -1.6 } else { 1.3 }, "You get more out of it from far away");
    on(has(&["spell shield", "mountain soul"]), 0.6, "A free block now and then");
    on(has(&["your flash", "second flash"]), 0.7, "You can Flash more often");

    if pts.is_empty() { return tip('?', "Its text doesn’t say enough to judge it"); }
    let score = pts.iter().map(|p| p.0).sum::<f64>();
    let grade = match score { s if s >= 2.0 => 'S', s if s >= 1.0 => 'A', s if s >= -0.5 => 'B', _ => 'C' };
    let lead = pts.iter().filter(|p| (p.0 > 0.0) == (score >= 0.0) || pts.len() == 1).max_by(|a, b| a.0.abs().total_cmp(&b.0.abs()));
    let why = lead.map_or("Fine on anyone", |p| p.1);
    tip(grade, why)
}

/// Lower ids are the Arena versions, some with another rarity.
const MAYHEM: i64 = 1000;
/// The cards that people take on this champion, best first within each rarity, since every choice offers one rarity. For a champion too new for that, every card, as a guess.
pub fn tier_list(c: &Champ, all: &[Augment]) -> Vec<AugmentTip> {
    let has = |k: String| match BADGES.0.get(&c.id) { Some(l) => l.contains_key(&k), None => BADGES.0.values().any(|l| l.contains_key(&k)) };
    ["silver", "gold", "prismatic"].iter().flat_map(|r| {
        let mut v: Vec<AugmentTip> = all.iter().filter(|a| a.rarity == *r && a.id >= MAYHEM && has(card_key(&a.name))).map(|a| grade_augment(c, a)).collect();
        v.sort_by_key(|t| (t.place, t.name.clone()));
        let mut seen = HashSet::new();
        v.retain(|t| seen.insert(t.name.clone()));
        v
    }).collect()
}
