//! One of your games, from the League client's own record of it, and what your last ones have in common.
use crate::{live, opgg};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::HashMap;

#[derive(Debug, Clone, Default, PartialEq, Serialize)]
pub struct Line { pub champ: i64, pub ours: bool, pub me: bool, pub kda: [i64; 3], pub damage: i64, pub taken: i64, pub gold: i64, pub heal: i64, pub cc: i64, pub cs: i64, pub vision: i64, /** damage to turrets */ pub turrets: i64 }
/// Something you did well or can work on, with the numbers behind it.
#[derive(Debug, Clone, Default, PartialEq, Serialize)]
pub struct Note { pub head: String, pub why: String }
/// `x` and `y` are parts of the map from its top left. `part` is yours in it: kill, assist, death or nothing.
#[derive(Debug, Clone, Default, PartialEq, Serialize)]
pub struct Kill { /** in seconds */ pub at: i64, pub x: f64, pub y: f64, pub ours: bool, pub part: &'static str, /** a champion, 0 for a turret or minions */ pub killer: i64, pub victim: i64 }
/// A turret or a big monster.
#[derive(Debug, Clone, Default, PartialEq, Serialize)]
pub struct Mark { pub at: i64, pub ours: bool, pub what: &'static str }
/// How the game went, minute by minute.
#[derive(Debug, Clone, Default, PartialEq, Serialize)]
pub struct Story {
    /// The picture of the map, as `mapPicture` knows it. Empty when there is none.
    pub map: &'static str, /** your lane opponent, 0 for the average enemy */ pub foe: i64,
    /// Seconds, your team's lead in gold, and yours on `foe`.
    pub gold: Vec<[i64; 3]>, pub kills: Vec<Kill>, pub marks: Vec<Mark>, /** the lead in one sentence */ pub tale: String,
}
/// What one game says about how you play. Your own numbers only, as this is kept.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Seen { /** damage, damage taken, crowd control, healing, gold, deaths and vision, where 1 is an even share of your team's */ pub parts: [f64; 7], pub kill_share: f64, /** deaths where nobody on their team died in return */ pub free: i64, /** gold ahead of your lane opponent after ten minutes */ pub lane: Option<i64>,
    /// What was usual in this very game, as `usual` gives it. Zero in games read before Peel knew that.
    pub usual: [f64; 2], /** fights in which you were the first of your team to fall, and all fights. Zero when falling first was your job */ pub first: [i64; 2], /** minions a minute, where 1 is usual in your lane */ pub farm: Option<f64> }
/// Raise this when `read` learns something new. Games that were read before are then read again, as long as League still has them.
pub const MADE: i64 = 3;
#[derive(Debug, Clone, Default, PartialEq, Serialize)]
pub struct Report {
    /// League's number of the game, to ask it for the names. They aren't in here, because this is saved.
    pub id: i64,
    pub won: bool, /** ended too early to count, so nothing is judged */ pub remake: bool, pub minutes: i64, /** most damage first, your team before theirs */ pub players: Vec<Line>,
    /// Part of your team's damage and kills, 0 to 1.
    pub damage_share: f64, pub kill_share: f64,
    /// Damage per minute against your own recent games of this kind: 0.2 is 20% above.
    pub form: Option<f64>,
    pub good: Vec<Note>, /** the most telling first */ pub work: Vec<Note>, pub augments: Vec<i64>,
    pub seen: Seen, /** None when the client has no timeline of it, or when there are more than two teams */ pub story: Option<Story>,
}

fn n(v: &Value, k: &str) -> i64 { v["stats"][k].as_i64().unwrap_or(0) }
/// ARAM or Mayhem, by the same rule as everywhere else.
pub fn aram(g: &Value) -> bool { crate::engine::mode_of(0, g["gameMode"].as_str().unwrap_or("")).1 }
/// 1200 as "1.2k".
fn gold(x: i64) -> String { if x >= 1000 { format!("{:.1}k", x as f64 / 1000.0) } else { x.to_string() } }
/// If nobody on their team dies within this many seconds of your death, before or after, it wasn't a trade.
const TRADE: i64 = 10;

/// The map and its corners. Howling Abyss has several looks, and the game names the one it had.
fn map_of(game: &Value) -> Option<(&'static str, [f64; 4])> {
    match game["mapId"].as_i64()? {
        11 => Some(("rift", [-120.0, -120.0, 14870.0, 14980.0])),
        12 => {
            let look = |w: &str| game["gameModeMutators"].as_array().into_iter().flatten().filter_map(Value::as_str).any(|m| m.contains(w));
            Some((if look("bloom") { "bloom" } else if look("bilgewater") { "bilgewater" } else if look("crepe") { "crepe" } else { "abyss" }, [-28.0, -19.0, 12849.0, 12858.0]))
        }
        _ => None,
    }
}

/// `teams` holds the champion and whether it is yours, by the player's number in this game.
fn tell(game: &Value, line: &Value, teams: &HashMap<i64, (i64, bool)>, me: i64, foe: Option<i64>) -> Option<Story> {
    let frames = line["frames"].as_array().filter(|f| f.len() > 1)?;
    let (map, [left, low, right, high]) = map_of(game)?;
    let theirs = teams.values().filter(|t| !t.1).count().max(1) as i64;
    let mut s = Story { map, foe: foe.map_or(0, |f| teams[&f].0), ..Default::default() };
    for f in frames {
        let of = |id: &i64| f["participantFrames"].as_object().into_iter().flatten().map(|p| p.1).find(|p| p["participantId"].as_i64() == Some(*id)).and_then(|p| p["totalGold"].as_i64()).unwrap_or(0);
        let (ours, all) = teams.iter().fold((0, 0), |(o, a), (id, t)| { let g = of(id); (o + if t.1 { g } else { 0 }, a + g) });
        s.gold.push([f["timestamp"].as_i64()? / 1000, ours - (all - ours), of(&me) - foe.map_or((all - ours) / theirs, |f| of(&f))]);
        for e in f["events"].as_array().into_iter().flatten() {
            let (at, who) = (e["timestamp"].as_i64().unwrap_or(0) / 1000, e["killerId"].as_i64().unwrap_or(0));
            match e["type"].as_str().unwrap_or("") {
                "CHAMPION_KILL" => {
                    let victim = e["victimId"].as_i64().unwrap_or(0);
                    let Some(&(dead, mine)) = teams.get(&victim) else { continue };
                    let place = |k: &str, a: f64, b: f64| ((e["position"][k].as_f64().unwrap_or(0.0) - a) / (b - a)).clamp(0.0, 1.0);
                    let part = if victim == me { "death" } else if who == me { "kill" } else if e["assistingParticipantIds"].as_array().into_iter().flatten().any(|a| a.as_i64() == Some(me)) { "assist" } else { "" };
                    s.kills.push(Kill { at, x: place("x", left, right), y: 1.0 - place("y", low, high), ours: !mine, part, killer: teams.get(&who).map_or(0, |t| t.0), victim: dead });
                }
                // This is the team that lost it. Minions can destroy one too, and then no player gets the credit.
                "BUILDING_KILL" => if let Some(us) = team_of(game, me) { s.marks.push(Mark { at, ours: e["teamId"].as_i64() != Some(us), what: if e["buildingType"] == "INHIBITOR_BUILDING" { "Inhibitor" } else { "Turret" } }); },
                "ELITE_MONSTER_KILL" => if let Some(t) = teams.get(&who) {
                    let what = match e["monsterType"].as_str().unwrap_or("") { "DRAGON" if e["monsterSubType"] == "ELDER_DRAGON" => "Elder Dragon", "DRAGON" => "Dragon", "HORDE" => "Void Grubs", "RIFTHERALD" => "Rift Herald", "BARON_NASHOR" => "Baron", _ => continue };
                    s.marks.push(Mark { at, ours: t.1, what });
                },
                _ => {}
            }
        }
    }
    s.tale = tale(&s.gold.iter().map(|g| (g[0], g[1])).collect::<Vec<_>>());
    Some(s)
}
fn team_of(game: &Value, id: i64) -> Option<i64> { game["participants"].as_array()?.iter().find(|p| p["participantId"].as_i64() == Some(id))?["teamId"].as_i64() }

/// The minutes, three at most, in which the lead moved most, for you or against you: from, to, and by how much gold.
fn swing(s: &Story, ours: bool, least: i64) -> Option<(i64, i64, i64)> {
    let g = &s.gold;
    (0..g.len()).flat_map(|i| (i + 1..g.len().min(i + 4)).map(move |j| (g[i][0], g[j][0], g[j][1] - g[i][1]))).map(|(a, b, x)| (a, b, if ours { x } else { -x })).min_by_key(|x| (-x.2, x.1 - x.0)).filter(|x| x.2 >= least)
}
/// Part of your team's kills that most players reach, and part of their deaths that get nothing back. ARAM is one long fight, so everyone is part of more there, and in a small team too.
/// Measured on 27 December 2026. The Rift: public collections of some 51,000 games from Silver to Challenger, 48,000 of them of 2023 and 3,200 newer ones, which count more here. The lane matters far more than the rank.
/// What gets nothing back comes from the 1,750 of 2026 that say when everyone died.
/// ARAM: 150 players in the owner's Mayhem games, and 1,580 in older ARAM games. Smaller teams: only some 30 players each.
fn usual(rift: bool, lane: &str, team: usize) -> [f64; 2] {
    match (team, rift) {
        (0..=1, _) => [1.0, 1.0], (2, _) => [0.88, 0.63], (3, _) => [0.79, 0.47], (4, _) => [0.73, 0.37], (_, false) => [0.67, 0.27],
        _ => [match lane { "TOP" => 0.37, "JUNGLE" => 0.52, "MIDDLE" => 0.45, "BOTTOM" => 0.48, "UTILITY" => 0.55, _ => 0.47 }, 0.53],
    }
}
/// Minions and monsters a minute that are usual in a lane, and what someone there is called. From the same games, those in Emerald. Supports leave them to others.
fn usual_farm(lane: &str) -> Option<(f64, &'static str)> { Some(match lane { "TOP" => (6.8, "in the top lane"), "JUNGLE" => (6.2, "in the jungle"), "MIDDLE" => (6.8, "in the mid lane"), "BOTTOM" => (7.0, "in the bot lane"), _ => return None }) }
/// "a turret, a dragon and Baron", each once.
fn listed(marks: &[&str]) -> String {
    let mut all: Vec<&str> = vec![];
    for m in marks { let m = match *m { "Turret" => "a turret", "Inhibitor" => "an inhibitor", "Dragon" => "a dragon", "Elder Dragon" => "the Elder Dragon", "Rift Herald" => "the Rift Herald", m => m }; if !all.contains(&m) { all.push(m); } }
    match all.split_last() { Some((last, rest)) if !rest.is_empty() => format!("{} and {last}", rest.join(", ")), _ => all.concat() }
}
/// Fights of at least three deaths, each within 15 seconds of the one before, in which someone of your team died: how often that was you first, and how many there were.
fn fell_first(kills: &[Kill]) -> [i64; 2] {
    let fights = kills.chunk_by(|a, b| b.at - a.at <= 15).filter(|f| f.len() >= 3).filter_map(|f| f.iter().find(|k| !k.ours));
    fights.fold([0, 0], |[n, all], k| [n + (k.part == "death") as i64, all + 1])
}

/// Who led, and since when: seconds, and your team's lead in gold.
pub fn tale(lead: &[(i64, i64)]) -> String {
    let Some(&(end, last)) = lead.last() else { return String::new() };
    let most = |ours: bool| lead.iter().map(|l| if ours { l.1 } else { -l.1 }).max().unwrap_or(0);
    if most(true).max(most(false)) < 1500 { return "Close from start to finish.".into(); }
    let up = last > 0;
    // The first minutes go back and forth over a single kill.
    let since = lead.iter().rposition(|l| (l.1 > 0) != up).map_or(0, |i| lead[(i + 1).min(lead.len() - 1)].0);
    let (who, minute, other) = (if up { "Your team" } else { "They" }, (since + 30) / 60, most(!up));
    if since <= 240 { return format!("{who} led in gold {}.", if since < 90 { "from start to finish".into() } else { format!("from minute {minute} on") }); }
    let had = if other >= 1000 { format!("{} were {} ahead before that.", if up { "They" } else { "You" }, gold(other)) } else { String::new() };
    if end - since < 90 { return format!("{who} only got ahead at the very end. {had}").trim_end().into(); }
    format!("{who} took the lead for good at minute {minute}. {had}").trim_end().into()
}

/// Which team someone is in. Arena has more than two.
fn side(p: &Value) -> (Option<i64>, i64) { (p["teamId"].as_i64(), n(p, "playerSubteamId")) }
/// Your number in the game, and everyone in the order they are shown: your team before theirs, most damage first.
/// Raise `MADE` when this order changes: games saved before keep the old one, and would lose their names.
fn seats<'a>(game: &'a Value, puuid: &str) -> Option<(i64, Vec<&'a Value>)> {
    let id = game["participantIdentities"].as_array()?.iter().find(|p| p["player"]["puuid"].as_str() == Some(puuid))?["participantId"].as_i64()?;
    let mut all: Vec<&Value> = game["participants"].as_array()?.iter().collect();
    let team = side(all.iter().find(|p| p["participantId"].as_i64() == Some(id))?);
    all.sort_by_key(|p| (side(p) != team, -n(p, "totalDamageDealtToChampions")));
    Some((id, all))
}
/// Everyone's champion and name, in the order of a report's `players`. Bots have no name. Never save these: other players' names stay with League.
pub fn names(game: &Value, puuid: &str) -> Option<Vec<(i64, String)>> {
    let who = game["participantIdentities"].as_array()?;
    let called = |p: &Value| who.iter().find(|w| w["participantId"] == p["participantId"])?["player"]["gameName"].as_str();
    Some(seats(game, puuid)?.1.into_iter().map(|p| (p["championId"].as_i64().unwrap_or(0), called(p).unwrap_or_default().to_string())).collect())
}

/// `game` holds everyone, `line` its timeline or null, `history` your own last games. `tiers` tells who shares your lane.
pub fn read(game: &Value, line: &Value, history: &Value, puuid: &str, tiers: &opgg::Tiers) -> Option<Report> {
    let (id, seats) = seats(game, puuid)?;
    let all = game["participants"].as_array()?;
    let mine = all.iter().find(|p| p["participantId"].as_i64() == Some(id))?;
    let team = side(mine);
    team.0?;
    let secs = game["gameDuration"].as_i64()?.max(1);
    let row = |p: &Value| Line {
        champ: p["championId"].as_i64().unwrap_or(0), ours: side(p) == team, me: p["participantId"].as_i64() == Some(id),
        kda: [n(p, "kills"), n(p, "deaths"), n(p, "assists")], damage: n(p, "totalDamageDealtToChampions"), taken: n(p, "totalDamageTaken"), gold: n(p, "goldEarned"),
        heal: n(p, "totalHeal"), cc: n(p, "timeCCingOthers"), cs: n(p, "totalMinionsKilled") + n(p, "neutralMinionsKilled"), vision: n(p, "visionScore"), turrets: n(p, "damageDealtToTurrets"),
    };
    let players: Vec<Line> = seats.into_iter().map(row).collect();
    let mode = crate::engine::mode_of(game["queueId"].as_i64().unwrap_or(0), game["gameMode"].as_str().unwrap_or("")).0;
    // Your lane opponent, only on the Rift with two full teams.
    let foe = (mode == "rift" && !tiers.is_empty()).then(|| {
        let lanes = |ours: bool| { let t: Vec<(i64, i64)> = all.iter().filter(|p| (side(p) == team) == ours).filter_map(|p| Some((p["participantId"].as_i64()?, p["championId"].as_i64()?))).collect();
            let l = opgg::lanes(&t.iter().map(|x| x.1).collect::<Vec<_>>(), tiers); (t.len() == 5).then(|| t.into_iter().map(|x| x.0).zip(l).collect::<Vec<_>>()) };
        let lane = lanes(true)?.into_iter().find(|x| x.0 == id)?.1;
        lanes(false)?.into_iter().find(|x| x.1 == lane).map(|x| (x.0, lane))
    }).flatten();
    let teams: HashMap<i64, (i64, bool)> = all.iter().filter_map(|p| Some((p["participantId"].as_i64()?, (p["championId"].as_i64()?, side(p) == team)))).collect();
    let remake = mine["stats"]["gameEndedInEarlySurrender"] == true || secs < 300;
    let story = (mode != "arena" && !remake).then(|| tell(game, line, &teams, id, foe.map(|f| f.0))).flatten();
    let rival = foe.and_then(|f| all.iter().find(|p| p["participantId"].as_i64() == Some(f.0))).map(row);

    let me = players.iter().find(|p| p.me)?.clone();
    let ours: Vec<&Line> = players.iter().filter(|p| p.ours).collect();
    let part = |mine: i64, all: i64| if all > 0 { mine as f64 / all as f64 } else { 0.0 };
    let share = |of: fn(&Line) -> i64| part(of(&me), ours.iter().map(|p| of(p)).sum());
    let kills = ours.iter().map(|p| p.kda[0]).sum::<i64>();
    let (damage_share, kill_share) = (share(|p| p.damage), part(me.kda[0] + me.kda[2], kills).min(1.0));

    let per_min = |d: i64, s: i64| d as f64 * 60.0 / s as f64;
    let past: Vec<f64> = history["games"]["games"].as_array().into_iter().flatten()
        .filter(|g| g["gameId"] != game["gameId"] && (aram(g) && aram(game) || g["gameMode"] == game["gameMode"]) && g["gameDuration"].as_i64().unwrap_or(0) >= 300)
        .map(|g| per_min(n(&g["participants"][0], "totalDamageDealtToChampions"), g["gameDuration"].as_i64().unwrap_or(1))).collect();
    let usual_damage = past.iter().sum::<f64>() / past.len().max(1) as f64;
    let form = (!remake && past.len() >= 5 && usual_damage > 0.0).then(|| per_min(me.damage, secs) / usual_damage - 1.0);

    let deaths: Vec<i64> = story.iter().flat_map(|s| &s.kills).filter(|k| k.part == "death").map(|k| k.at).collect();
    let alone = |at: i64| !story.iter().flat_map(|s| &s.kills).any(|k| k.ours && (k.at - at).abs() <= TRADE);
    let free = deaths.iter().filter(|at| alone(**at)).count() as i64;
    let after = |minute: i64| story.as_ref().filter(|_| foe.is_some()).and_then(|s| s.gold.iter().find(|g| g[0] >= minute * 60 - 5 && g[0] <= minute * 60 + 30)).map(|g| g[2]);
    let equal = |of: fn(&Line) -> i64| share(of) * ours.len() as f64;
    let (rift, lane) = (!aram(game), foe.map_or("", |f| f.1));
    // Three good minutes on the Rift move far more gold than in ARAM.
    let much = if rift { 4500 } else { 2000 };
    let [normal, wasted] = usual(rift, lane, ours.len());
    // Whoever takes the hits for the team goes in first and falls first, and that is right.
    let front = ours.iter().all(|p| p.taken <= me.taken);
    let first = story.as_ref().filter(|_| ours.len() == 5 && !front).map_or([0, 0], |s| fell_first(&s.kills));
    let farm = usual_farm(lane).map(|(most, place)| (per_min(me.cs, secs), most, place));
    let seen = Seen { usual: [normal, wasted], first, farm: farm.map(|f| f.0 / f.1), parts: [equal(|p| p.damage), equal(|p| p.taken), equal(|p| p.cc), equal(|p| p.heal), equal(|p| p.gold), equal(|p| p.kda[1]), equal(|p| p.vision)], kill_share, free, lane: after(10) };

    // What you did best comes first. Being top of ten beats being top of five.
    let mut good: Vec<(i64, Note)> = vec![];
    let mut top = |value: &dyn Fn(&Line) -> i64, game_wide: &str, team_wide: &str, unit: &str| {
        let v = value(&me);
        if v <= 0 { return; }
        let next = |ours_only: bool| players.iter().filter(|p| !p.me && (p.ours || !ours_only)).max_by_key(|p| value(p)).filter(|p| value(p) < v).map(|p| value(p));
        let Some((worth, head, next)) = next(false).map(|x| (2, game_wide, x)).or_else(|| next(true).map(|x| (1, team_wide, x))) else { return };
        good.push((worth, Note { head: head.into(), why: format!("{}{unit}. The next best had {}{unit}.", gold(v), gold(next)) }));
    };
    top(&|p| p.damage, "Most damage in the game", "Most damage on your team", "");
    top(&|p| p.taken, "Soaked up the most damage in the game", "Soaked up the most damage for your team", "");
    top(&|p| p.cc, "Most crowd control in the game", "Most crowd control on your team", " seconds");
    top(&|p| p.heal, "Most healing in the game", "Most healing on your team", "");
    top(&|p| p.gold, "Richest player in the game", "Most gold on your team", "");
    top(&|p| p.turrets, "Most damage to turrets in the game", "Most damage to turrets on your team", "");
    let mates = ours.iter().filter(|p| !p.me).map(|p| p.kda[1]).sum::<i64>() as f64 / (ours.len().max(2) - 1) as f64;
    if n(mine, "largestMultiKill") >= 3 { good.push((2, Note { head: match n(mine, "largestMultiKill") { 3 => "A triple kill", 4 => "A quadra kill", _ => "A pentakill" }.into(), why: "All in one fight.".into() })); }
    if let (Some(g), Some(r)) = (after(15).filter(|g| *g >= 700), &rival) { good.push((2, Note { head: "You won your lane".into(), why: format!("{} gold ahead after 15 minutes, against {{{}}}.", gold(g), r.champ) })); }
    // Far behind or far ahead at some point: when, and by how much. Where the game ended the other way, that says more than the result.
    let far = |sign: i64| story.iter().flat_map(|s| &s.gold).map(|g| (g[1] * sign, g[0])).max_by_key(|x| x.0).filter(|x| x.0 >= 3000);
    let won = mine["stats"]["win"] == true;
    if let Some((by, at)) = far(-1).filter(|_| won) {
        let (had, all) = story.iter().flat_map(|s| &s.kills).filter(|k| k.ours && k.at > at).fold((0, 0), |(h, a), k| (h + !k.part.is_empty() as i64, a + 1));
        if had > 0 { good.push((2, Note { head: format!("You came back from {} gold behind", gold(by)), why: format!("That was at minute {}. After that, you were part of {had} of your team’s {all} kills.", (at + 30) / 60) })); }
    }
    if kill_share >= normal + 0.1 && kills >= 10 { good.push((1, Note { head: format!("You were part of {:.0}% of your team’s kills", kill_share * 100.0), why: format!("About {:.0}% is usual.", normal * 100.0) })); }
    let between = |(from, to, _): (i64, i64, i64), death: bool| story.iter().flat_map(|s| &s.kills).filter(|k| k.at > from && k.at <= to && if death { k.part == "death" } else { matches!(k.part, "kill" | "assist") }).count();
    let stretch = |(from, to, _): (i64, i64, i64)| format!("inute {} to {}", (from + 30) / 60, (to + 30) / 60);
    if let Some((x, had)) = story.as_ref().and_then(|s| swing(s, true, much)).map(|x| (x, between(x, false))).filter(|x| x.1 >= 3) { good.push((1, Note { head: format!("Strong from m{}", stretch(x)), why: format!("Your team gained {} gold on them, and you were part of {had} kills.", gold(x.2)) })); }
    if me.kda[1] <= 3 && secs > 900 { good.push((1, Note { head: match me.kda[1] { 0 => "You didn’t die once".into(), 1 => "Only 1 death".into(), n => format!("Only {n} deaths") }, why: format!("Your teammates averaged {mates:.0}.") })); }
    let mut also = |on: bool, head: String, why: String| if on { good.push((1, Note { head, why })) };
    also(story.is_some() && me.kda[1] >= 5 && free as f64 <= me.kda[1] as f64 * wasted / 2.0, "Your deaths weren’t for nothing".into(), format!("You died {} times, and {} of those times someone on their team went down within {TRADE} seconds too.", me.kda[1], me.kda[1] - free));
    if let Some(r) = &rival {
        let ahead = me.cs - r.cs;
        also(farm.is_some() && ahead >= 30 && ahead * 5 >= me.cs, format!("{ahead} minions ahead of {{{}}}", r.champ), format!("That’s about {} gold.", gold(ahead * 20)));
        also(secs > 900 && me.vision * 2 >= r.vision * 3 && me.vision - r.vision >= 10, format!("Your vision score was {}, {{{}}} had {}", me.vision, r.champ, r.vision), "Your team could see a lot more of the map than they could.".into());
    }
    if let Some((mine, most, place)) = farm { also(secs > 900 && mine >= most * 1.17, format!("{mine:.1} minions a minute"), format!("About {most:.1} is usual {place}.")); }
    also(n(mine, "largestKillingSpree") >= 6, format!("{} kills in a row without dying", n(mine, "largestKillingSpree")), "That was your longest streak of the game.".into());
    if let Some(f) = form.filter(|f| *f >= 0.25) { also(true, format!("{:.0}% more damage a minute than usual", f * 100.0), format!("You did {} a minute here, and {} in your last games.", gold(per_min(me.damage, secs) as i64), gold(usual_damage as i64))); }
    good.sort_by_key(|g| -g.0);

    // What to work on, only when it stands out, and what to do about it. The marks are set by real games, see `usual`: each of these is said in about one of ten games, the first two more often.
    let mut work: Vec<Note> = vec![];
    let mut fix = |on: bool, head: String, why: String| if on { work.push(Note { head, why }) };
    let (d, late) = (me.kda[1], deaths.iter().filter(|at| **at > secs - 180).count());
    let again = deaths.windows(2).filter(|w| w[1] - w[0] < 60).count();
    fix(d >= 6 && d as f64 >= mates * 1.25, format!("{d} deaths, your teammates averaged {mates:.0}"), "Back off once your health or your escape is gone. Each death gives them gold, and time without you.".into());
    fix(free >= 4 && free as f64 >= d as f64 * (wasted + 0.22), format!("{free} of your {d} deaths got nothing back"), format!("Nobody on their team died within {TRADE} seconds of those. Go in when your team can follow you."));
    // Right after you died for nothing, they took something that stays taken.
    let cost: Vec<&str> = deaths.iter().filter(|at| alone(**at)).filter_map(|at| story.as_ref()?.marks.iter().find(|m| !m.ours && (0..=30).contains(&(m.at - at)))).map(|m| m.what).collect();
    fix(cost.len() >= if rift { 3 } else { 2 }, format!("{} of your deaths cost an objective", cost.len()), format!("They took {} within 30 seconds of you dying. Play it safe when one of those is up next.", listed(&cost)));
    fix(first[0] >= 4 && first[0] * 5 >= first[1] * 2, format!("You fell first in {} of {} fights", first[0], first[1]), "Let someone tougher go in first, and follow a moment later.".into());
    let mut told = false;
    if let Some(r) = &rival {
        let behind = r.cs - me.cs;
        told = lane != "UTILITY" && lane != "JUNGLE" && behind >= 30 && behind * 5 >= r.cs;
        fix(told, format!("{behind} minions behind {{{}}}", r.champ), format!("That’s about {} gold. Pick up the waves nobody is standing in before you join a fight.", gold(behind * 20)));
        fix(secs > 900 && r.vision >= me.vision * 2 && r.vision - me.vision >= 10, format!("Your vision score was {}, {{{}}} had {}", me.vision, r.champ, r.vision), "Use your trinket whenever it’s ready, and buy a Control Ward when you’re back in base.".into());
    }
    fix(again >= 3, format!("You died again within a minute {again} times"), "Wait for your team before you walk back in.".into());
    fix(kill_share < normal - 0.12 && kills >= 10, format!("You were part of only {:.0}% of your team’s kills", kill_share * 100.0), format!("About {:.0}% is usual. Stay closer to your team, since even one hit counts as an assist.", normal * 100.0));
    if let Some((by, at)) = far(1).filter(|_| !won) {
        let after = deaths.iter().filter(|d| **d > at).count();
        fix(after >= 3, format!("Your team was {} gold ahead at minute {}", gold(by), (at + 30) / 60), format!("You died {after} times after that. When you’re ahead, wait for your whole team before you fight."));
    }
    fix(late >= 3, format!("{late} deaths in the last 3 minutes"), "You wait longest to come back at the end, so that’s when a death costs the most.".into());
    if rift && ours.len() == 5 {
        let early = deaths.iter().filter(|at| **at < 600).count();
        fix(early >= 3, format!("{early} deaths in the first 10 minutes"), "Early deaths cost you minions and levels. Play it safer until your first item is done.".into());
        // Only when you had it just before you died. Any longer ago, you may have been back to buy.
        let purse = deaths.iter().filter_map(|at| { let f = line["frames"].as_array()?.iter().rev().find(|f| (0..=40).contains(&(at - f["timestamp"].as_i64().unwrap_or(i64::MAX / 2) / 1000)))?; f["participantFrames"].as_object()?.values().find(|p| p["participantId"].as_i64() == Some(id))?["currentGold"].as_i64() }).max().unwrap_or(0);
        fix(purse >= 2000, format!("You died with {} gold to spend", gold(purse)), "That’s most of an item. Go back and buy it before the next fight.".into());
        if let Some((mine, most, place)) = farm { fix(!told && secs > 900 && mine <= most * 0.8, format!("{mine:.1} minions a minute"), format!("About {most:.1} is usual {place}. {}", if lane == "JUNGLE" { "Clear your camps between fights." } else { "Pick up the waves nobody is standing in." })); }
        fix(lane == "UTILITY" && secs > 1200 && mine["stats"]["visionWardsBoughtInGame"] == 0, "You didn’t buy a Control Ward".into(), "Nearly every support buys at least one. Put it where they have to walk past.".into());
    }
    if let Some(f) = form.filter(|f| *f <= -0.25) { fix(true, format!("{:.0}% less damage a minute than usual", -f * 100.0), format!("You did {} a minute here, and {} in your last games.", gold(per_min(me.damage, secs) as i64), gold(usual_damage as i64))); }
    // Last, as nearly every game has such a stretch, and the others say more about what to do.
    if let Some((x, died)) = story.as_ref().and_then(|s| swing(s, false, much)).map(|x| (x, between(x, true))).filter(|x| x.1 > 0) {
        fix(true, format!("M{} cost you the most", stretch(x)), format!("They gained {} gold on your team, and you died {}. That’s the part to watch in the replay.", gold(x.2), match died { 1 => "once".into(), 2 => "twice".into(), n => format!("{n} times") }));
    }
    // Without any damage you weren't really there.
    if remake || me.damage == 0 { good.clear(); work.clear(); }
    work.truncate(3);
    Some(Report { id: game["gameId"].as_i64().unwrap_or(0), won: mine["stats"]["win"].as_bool()?, remake, minutes: (secs + 30) / 60, damage_share, kill_share, form, work, good: good.into_iter().take(3).map(|g| g.1).collect(),
        augments: (1..=6).map(|i| n(mine, &format!("playerAugment{i}"))).filter(|a| *a > 0).collect(), players, seen, story })
}

/// What your last games of one kind have in common.
#[derive(Debug, Clone, Default, PartialEq, Serialize)]
pub struct Look { pub games: i64, /** as in `Seen` */ pub parts: [f64; 7], pub kill_share: f64, pub good: Vec<Note>, pub work: Vec<Note>, /** the weakest spot in one line, to keep in mind before the next game. Empty when nothing is weak */ pub mind: String }
/// How many games it looks at, and how many it needs before it says something.
pub const LAST: usize = 20;
const ENOUGH: usize = 5;

/// `games` newest first: what was seen in each, your deaths, and whether it was on the Rift.
pub fn look(games: &[(&Seen, i64, bool)]) -> Look {
    let games = &games[..games.len().min(LAST)];
    let count = games.len().max(1) as f64;
    let mean = |f: &dyn Fn(&(&Seen, i64, bool)) -> f64| games.iter().map(f).sum::<f64>() / count;
    let mut l = Look { games: games.len() as i64, parts: std::array::from_fn(|i| mean(&|g| g.0.parts[i])), kill_share: mean(&|g| g.0.kill_share), ..Default::default() };
    // Vision counts on the Rift only, so ARAM games must not pull it down.
    let rift: Vec<_> = games.iter().filter(|g| g.2).collect();
    l.parts[6] = rift.iter().map(|g| g.0.parts[6]).sum::<f64>() / rift.len().max(1) as f64;
    if games.len() < ENOUGH { return l; }
    // Games read by an older Peel don't say what was usual in them.
    let normal_in = |g: &(&Seen, i64, bool)| if g.0.usual[0] > 0.0 { g.0.usual } else { usual(g.2, "", 5) };
    let off = |i: usize| format!("{:.0}%", (l.parts[i] - 1.0).abs() * 100.0);
    // Each with how unusual it is: healing differs a lot between players, gold hardly. Measured over the same 140 players.
    let far = |i: usize, spread: f64| (l.parts[i] - 1.0) / spread;
    let mut good: Vec<(f64, &str, String)> = vec![
        (far(0, 0.35), "You deal more than your share", format!("You deal {} more than an even share of your team’s damage.", off(0))),
        (far(1, 0.4), "You take the hits for your team", format!("You soak up {} more than an even share of the damage your team takes.", off(1))),
        (far(2, 0.6), "You lock enemies down", format!("You do {} more than an even share of your team’s crowd control.", off(2))),
        (far(3, 0.8), "You keep the fight going", format!("You do {} more than an even share of your team’s healing.", off(3))),
        (far(4, 0.09), "You earn well", format!("You earn {} more than an even share of your team’s gold.", off(4))),
        (-far(5, 0.25), "You stay alive", format!("Your deaths are {} below an even share of your team’s.", off(5))),
    ];
    let normal = mean(&|g| normal_in(g)[0]);
    let there = (l.kill_share - normal) / 0.13;
    good.push((there, "You’re there for the fights", format!("You’re part of {:.0}% of your team’s kills. About {:.0}% is usual.", l.kill_share * 100.0, normal * 100.0)));
    let (deaths, free) = (games.iter().map(|g| g.1).sum::<i64>(), games.iter().map(|g| g.0.free).sum::<i64>());
    let (nothing, wasted) = (free as f64 / deaths.max(1) as f64, games.iter().map(|g| g.1 as f64 * normal_in(g)[1]).sum::<f64>() / deaths.max(1) as f64);
    if deaths >= 15 { good.push(((wasted - nothing) / 0.12, "Your deaths pay off", format!("In {:.0}% of them, someone on their team died too. About {:.0}% is usual.", (1.0 - nothing) * 100.0, (1.0 - wasted) * 100.0))); }
    let mut work: Vec<(f64, &str, String)> = vec![
        (far(5, 0.25), "You die more than your teammates", format!("Your deaths are {} above an even share of your team’s. Back off once your health or your escape is gone.", off(5))),
        (-there, "You miss some of the fights", format!("You’re part of {:.0}% of your team’s kills, and about {:.0}% is usual. Stay closer to your team.", l.kill_share * 100.0, normal * 100.0)),
        (if deaths >= 15 { (nothing - wasted) / 0.12 } else { 0.0 }, "Your deaths get too little back", format!("In {:.0}% of your deaths, nobody on their team died in return. About {:.0}% is usual. Go in when your team can follow.", nothing * 100.0, wasted * 100.0)),
    ];
    let first = games.iter().fold([0, 0], |a, g| [a[0] + g.0.first[0], a[1] + g.0.first[1]]);
    if first[1] >= 20 { let part = first[0] as f64 / first[1] as f64; work.push(((part - 0.2) / 0.08, "You’re often the first to fall", format!("You die first in {:.0}% of your team’s fights, and 20% would be an even share. Let someone tougher go in before you.", part * 100.0))); }
    if rift.len() >= ENOUGH {
        let vision = l.parts[6];
        work.push(((0.8 - vision) / 0.3, "Your team wards more than you do", format!("Your vision score is {:.0}% below an even share of your team’s. Use your trinket whenever it’s ready.", (1.0 - vision) * 100.0)));
        let farm: Vec<f64> = rift.iter().filter_map(|g| g.0.farm).collect();
        if farm.len() >= ENOUGH {
            let part = farm.iter().sum::<f64>() / farm.len() as f64 - 1.0;
            good.push((part / 0.12, "You farm well", format!("You get {:.0}% more minions than is usual in your lane.", part * 100.0)));
            work.push((-part / 0.12, "You leave minions behind", format!("You get {:.0}% fewer minions than is usual in your lane. Pick up the waves nobody is standing in.", -part * 100.0)));
        }
        let lanes: Vec<i64> = rift.iter().filter_map(|g| g.0.lane).collect();
        if lanes.len() >= ENOUGH {
            let ahead = lanes.iter().sum::<i64>() / lanes.len() as i64;
            good.push((ahead as f64 / 400.0, "You win your lane", format!("After 10 minutes you’re {} gold ahead on average.", gold(ahead.abs()))));
            work.push((-ahead as f64 / 400.0, "You fall behind in lane", format!("After 10 minutes you’re {} gold behind on average. Last hits are worth more than a risky fight there.", gold(ahead.abs()))));
        }
    }
    let best = |mut v: Vec<(f64, &str, String)>| { v.retain(|x| x.0 >= 0.25); v.sort_by(|a, b| b.0.total_cmp(&a.0)); v.into_iter().take(3).map(|x| Note { head: x.1.into(), why: x.2 }).collect() };
    (l.good, l.work) = (best(good), best(work));
    l.mind = l.work.first().map(|n| n.why.clone()).unwrap_or_default();
    // There is always a next step, also when nothing is weak.
    let each = |x: i64| x as f64 / count;
    if l.work.is_empty() && each(free) >= 1.5 { l.work.push(Note { head: "Get more out of your deaths".into(), why: format!("{:.0} of your {:.0} deaths a game get nothing back. That’s normal, so fewer would put you ahead of most.", each(free), each(deaths)) }); }
    l
}

/// One number of yours next to theirs, in the game being played.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Bench { pub name: &'static str, pub mine: i64, pub theirs: i64, /** you are ahead, or level */ pub good: bool }

/// Everyone's item gold through the game: when, yours, and each enemy's. All enemies are kept, because your lane opponent can turn out to be someone else.
#[derive(Debug, Default)]
pub struct Trend(Vec<(f64, i64, Vec<(i64, i64)>)>);
impl Trend {
    /// Kept every 15 seconds. The clock can go back in the Practice Tool, and then what came later is gone.
    pub fn step(&mut self, time: f64, me: &live::Player, foes: &[&live::Player]) {
        self.0.retain(|p| p.0 <= time);
        if self.0.last().is_none_or(|p| time - p.0 >= 15.0) { self.0.push((time, me.gold, foes.iter().map(|p| (p.champ, p.gold)).collect())); }
    }
    /// How far you were ahead of the average of these champions, from the start until now.
    pub fn lead(&self, rivals: &[i64]) -> Vec<i64> {
        self.0.iter().filter_map(|(_, mine, foes)| {
            let g: Vec<i64> = foes.iter().filter(|f| rivals.contains(&f.0)).map(|f| f.1).collect();
            (!g.is_empty()).then(|| mine - (g.iter().sum::<i64>() as f64 / g.len() as f64).round() as i64)
        }).collect()
    }
}

/// Seconds into the game before the comparison means anything.
const EARLY: f64 = 180.0;
/// How long until the comparison starts, in whole seconds. 0 once it runs, or when there is nobody to compare with.
pub fn bench_in(foes: usize, time: f64) -> i64 { if foes == 0 { 0 } else { (EARLY - time).ceil().max(0.0) as i64 } }

/// You against your lane opponent, or against the average enemy when nobody shares your lane. The first minutes say little, so they are left out.
/// Everything here is on the scoreboard, except that gold counts the items only.
pub fn bench(me: &live::Player, foes: &[&live::Player], in_aram: bool, time: f64) -> Vec<Bench> {
    if foes.is_empty() || time < EARLY { return vec![]; }
    // Minions matter in lane, and dying often is what loses an ARAM.
    let which: [(&'static str, fn(&live::Player) -> i64); 3] = [if in_aram { ("Deaths", |p| p.deaths) } else { ("Minions", |p| p.cs) }, ("Kills and assists", |p| p.kills + p.assists), ("Item gold", |p| p.gold)];
    which.into_iter().map(|(name, of)| {
        let (mine, theirs) = (of(me), (foes.iter().map(|p| of(p)).sum::<i64>() as f64 / foes.len() as f64).round() as i64);
        Bench { name, mine, theirs, good: if name == "Deaths" { mine <= theirs } else { mine >= theirs } }
    }).collect()
}
