//! One of your games, from the League client's own record of it, and what your last ones have in common.
use crate::{live, opgg};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::HashMap;

#[derive(Debug, Clone, Default, PartialEq, Serialize)]
pub struct Line { pub champ: i64, pub ours: bool, pub me: bool, pub kda: [i64; 3], pub damage: i64, pub taken: i64, pub gold: i64, pub heal: i64, pub cc: i64, pub cs: i64, pub vision: i64 }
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
pub struct Seen { /** damage, damage taken, crowd control, healing, gold, deaths and vision, where 1 is an even share of your team's */ pub parts: [f64; 7], pub kill_share: f64, /** deaths where nobody on their team died in return */ pub free: i64, /** gold ahead of your lane opponent after ten minutes */ pub lane: Option<i64> }
/// Raise this when `read` learns something new, or when `damage` has to learn from everyone in them again. Games that were read before are then read again, as long as League still has them.
pub const MADE: i64 = 2;
#[derive(Debug, Clone, Default, PartialEq, Serialize)]
pub struct Report {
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
fn swing(s: &Story, ours: bool) -> Option<(i64, i64, i64)> {
    let g = &s.gold;
    (0..g.len()).flat_map(|i| (i + 1..g.len().min(i + 4)).map(move |j| (g[i][0], g[j][0], g[j][1] - g[i][1]))).map(|(a, b, x)| (a, b, if ours { x } else { -x })).min_by_key(|x| (-x.2, x.1 - x.0)).filter(|x| x.2 >= 2000)
}
/// Part of your team's kills that most players reach. ARAM is one long fight, so everyone is part of more there.
fn usual_kills(rift: bool) -> f64 { if rift { 0.49 } else { 0.70 } }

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

/// `game` holds everyone, `line` its timeline or null, `history` your own last games. `tiers` tells who shares your lane.
pub fn read(game: &Value, line: &Value, history: &Value, puuid: &str, tiers: &opgg::Tiers) -> Option<Report> {
    let id = game["participantIdentities"].as_array()?.iter().find(|p| p["player"]["puuid"].as_str() == Some(puuid))?["participantId"].as_i64()?;
    let all = game["participants"].as_array()?;
    let mine = all.iter().find(|p| p["participantId"].as_i64() == Some(id))?;
    // Arena has more than two teams.
    let side = |p: &Value| (p["teamId"].as_i64(), n(p, "playerSubteamId"));
    let team = side(mine);
    team.0?;
    let secs = game["gameDuration"].as_i64()?.max(1);
    let row = |p: &Value| Line {
        champ: p["championId"].as_i64().unwrap_or(0), ours: side(p) == team, me: p["participantId"].as_i64() == Some(id),
        kda: [n(p, "kills"), n(p, "deaths"), n(p, "assists")], damage: n(p, "totalDamageDealtToChampions"), taken: n(p, "totalDamageTaken"), gold: n(p, "goldEarned"),
        heal: n(p, "totalHeal"), cc: n(p, "timeCCingOthers"), cs: n(p, "totalMinionsKilled") + n(p, "neutralMinionsKilled"), vision: n(p, "visionScore"),
    };
    let mut players: Vec<Line> = all.iter().map(row).collect();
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

    players.sort_by(|a, b| b.ours.cmp(&a.ours).then(b.damage.cmp(&a.damage)));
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
    let usual = past.iter().sum::<f64>() / past.len().max(1) as f64;
    let form = (!remake && past.len() >= 5 && usual > 0.0).then(|| per_min(me.damage, secs) / usual - 1.0);

    let deaths: Vec<i64> = story.iter().flat_map(|s| &s.kills).filter(|k| k.part == "death").map(|k| k.at).collect();
    let free = deaths.iter().filter(|at| !story.iter().flat_map(|s| &s.kills).any(|k| k.ours && (k.at - **at).abs() <= TRADE)).count() as i64;
    let after = |minute: i64| story.as_ref().filter(|_| foe.is_some()).and_then(|s| s.gold.iter().find(|g| g[0] >= minute * 60 - 5 && g[0] <= minute * 60 + 30)).map(|g| g[2]);
    let equal = |of: fn(&Line) -> i64| share(of) * ours.len() as f64;
    let seen = Seen { parts: [equal(|p| p.damage), equal(|p| p.taken), equal(|p| p.cc), equal(|p| p.heal), equal(|p| p.gold), equal(|p| p.kda[1]), equal(|p| p.vision)], kill_share, free, lane: after(10) };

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
    let mates = ours.iter().filter(|p| !p.me).map(|p| p.kda[1]).sum::<i64>() as f64 / (ours.len().max(2) - 1) as f64;
    if n(mine, "largestMultiKill") >= 3 { good.push((2, Note { head: match n(mine, "largestMultiKill") { 3 => "A triple kill", 4 => "A quadra kill", _ => "A pentakill" }.into(), why: "All in one fight.".into() })); }
    if let (Some(g), Some(r)) = (after(15).filter(|g| *g >= 700), &rival) { good.push((2, Note { head: "You won your lane".into(), why: format!("{} gold ahead after 15 minutes, against {{{}}}.", gold(g), r.champ) })); }
    let normal = usual_kills(!aram(game));
    if kill_share >= normal + 0.1 && kills >= 10 { good.push((1, Note { head: format!("You were part of {:.0}% of your team’s kills", kill_share * 100.0), why: format!("About {:.0}% is usual.", normal * 100.0) })); }
    let between = |(from, to, _): (i64, i64, i64), death: bool| story.iter().flat_map(|s| &s.kills).filter(|k| k.at > from && k.at <= to && if death { k.part == "death" } else { matches!(k.part, "kill" | "assist") }).count();
    let stretch = |(from, to, _): (i64, i64, i64)| format!("inute {} to {}", (from + 30) / 60, (to + 30) / 60);
    if let Some((x, had)) = story.as_ref().and_then(|s| swing(s, true)).map(|x| (x, between(x, false))).filter(|x| x.1 >= 3) { good.push((1, Note { head: format!("Strong from m{}", stretch(x)), why: format!("Your team gained {} gold on them, and you were part of {had} kills.", gold(x.2)) })); }
    if me.kda[1] <= 3 && secs > 900 { good.push((1, Note { head: match me.kda[1] { 0 => "You didn’t die once".into(), 1 => "Only 1 death".into(), n => format!("Only {n} deaths") }, why: format!("Your teammates averaged {mates:.0}.") })); }
    good.sort_by_key(|g| -g.0);

    // What to work on, only when it stands out, and what to do about it. The marks are set by 140 players in the owner's own games: a third of all deaths get nothing back.
    let mut work: Vec<Note> = vec![];
    let mut fix = |on: bool, head: String, why: String| if on { work.push(Note { head, why }) };
    let (d, late) = (me.kda[1], deaths.iter().filter(|at| **at > secs - 180).count());
    let again = deaths.windows(2).filter(|w| w[1] - w[0] < 60).count();
    fix(d >= 6 && d as f64 >= mates * 1.25, format!("{d} deaths, your teammates averaged {mates:.0}"), "Back off once your health or your escape is gone. Each death gives them gold, and time without you.".into());
    fix(free >= 4 && free * 2 >= d, format!("{free} of your {d} deaths got nothing back"), format!("Nobody on their team died within {TRADE} seconds of those. Go in when your team can follow you."));
    if let Some((x, died)) = story.as_ref().and_then(|s| swing(s, false)).map(|x| (x, between(x, true))).filter(|x| x.1 > 0) {
        fix(true, format!("M{} cost you the most", stretch(x)), format!("They gained {} gold on your team, and you died {}. That’s the part to watch in the replay.", gold(x.2), match died { 1 => "once".into(), 2 => "twice".into(), n => format!("{n} times") }));
    }
    if let Some(r) = &rival {
        let behind = r.cs - me.cs;
        fix(foe.is_some_and(|f| f.1 != "UTILITY" && f.1 != "JUNGLE") && behind >= 30 && behind * 5 >= r.cs, format!("{behind} minions behind {{{}}}", r.champ), format!("That’s about {} gold. Pick up the waves nobody is standing in before you join a fight.", gold(behind * 20)));
        fix(secs > 900 && r.vision >= me.vision * 2 && r.vision - me.vision >= 10, format!("Your vision score was {}, {{{}}} had {}", me.vision, r.champ, r.vision), "Use your trinket whenever it’s ready, and buy a Control Ward when you’re back in base.".into());
    }
    fix(again >= 3, format!("You died again within a minute {again} times"), "Wait for your team before you walk back in.".into());
    fix(kill_share < normal - 0.12 && kills >= 10, format!("You were part of only {:.0}% of your team’s kills", kill_share * 100.0), format!("About {:.0}% is usual. Stay closer to your team, since even one hit counts as an assist.", normal * 100.0));
    fix(late >= 3, format!("{late} deaths in the last 3 minutes"), "You wait longest to come back at the end, so that’s when a death costs the most.".into());
    if let Some(f) = form.filter(|f| *f <= -0.25) { fix(true, format!("{:.0}% less damage a minute than usual", -f * 100.0), format!("You did {} a minute here, and {} in your last games.", gold(per_min(me.damage, secs) as i64), gold(usual as i64))); }
    // Without any damage you weren't really there.
    if remake || me.damage == 0 { good.clear(); work.clear(); }
    work.truncate(3);
    Some(Report { won: mine["stats"]["win"].as_bool()?, remake, minutes: (secs + 30) / 60, damage_share, kill_share, form, work, good: good.into_iter().take(3).map(|g| g.1).collect(),
        augments: (1..=6).map(|i| n(mine, &format!("playerAugment{i}"))).filter(|a| *a > 0).collect(), players, seen, story })
}

/// What your last games of one kind have in common.
#[derive(Debug, Clone, Default, PartialEq, Serialize)]
pub struct Look { pub games: i64, /** as in `Seen` */ pub parts: [f64; 7], pub kill_share: f64, pub good: Vec<Note>, pub work: Vec<Note> }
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
    let normal = mean(&|g| usual_kills(g.2));
    let there = (l.kill_share - normal) / 0.13;
    good.push((there, "You’re there for the fights", format!("You’re part of {:.0}% of your team’s kills. About {:.0}% is usual.", l.kill_share * 100.0, normal * 100.0)));
    let (deaths, free) = (games.iter().map(|g| g.1).sum::<i64>(), games.iter().map(|g| g.0.free).sum::<i64>());
    let nothing = free as f64 / deaths.max(1) as f64;
    let mut work: Vec<(f64, &str, String)> = vec![
        (far(5, 0.25), "You die more than your teammates", format!("Your deaths are {} above an even share of your team’s. Back off once your health or your escape is gone.", off(5))),
        (-there, "You miss some of the fights", format!("You’re part of {:.0}% of your team’s kills, and about {:.0}% is usual. Stay closer to your team.", l.kill_share * 100.0, normal * 100.0)),
        (if deaths >= 15 { (nothing - 0.34) / 0.12 } else { 0.0 }, "Your deaths get too little back", format!("For {:.0}% of them, nobody on their team died in return. A third is normal. Go in when your team can follow.", nothing * 100.0)),
    ];
    if rift.len() >= ENOUGH {
        let vision = l.parts[6];
        work.push(((0.8 - vision) / 0.3, "Your team wards more than you do", format!("Your vision score is {:.0}% below an even share of your team’s. Use your trinket whenever it’s ready.", (1.0 - vision) * 100.0)));
        let lanes: Vec<i64> = rift.iter().filter_map(|g| g.0.lane).collect();
        if lanes.len() >= ENOUGH {
            let ahead = lanes.iter().sum::<i64>() / lanes.len() as i64;
            good.push((ahead as f64 / 400.0, "You win your lane", format!("After 10 minutes you’re {} gold ahead on average.", gold(ahead.abs()))));
            work.push((-ahead as f64 / 400.0, "You fall behind in lane", format!("After 10 minutes you’re {} gold behind on average. Last hits are worth more than a risky fight there.", gold(ahead.abs()))));
        }
    }
    let best = |mut v: Vec<(f64, &str, String)>| { v.retain(|x| x.0 >= 0.25); v.sort_by(|a, b| b.0.total_cmp(&a.0)); v.into_iter().take(2).map(|x| Note { head: x.1.into(), why: x.2 }).collect() };
    (l.good, l.work) = (best(good), best(work));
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
