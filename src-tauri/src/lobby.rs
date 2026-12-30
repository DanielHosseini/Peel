//! Who is in the game: rank, record on their champion, recent form. Only looked up once the game is loading,
//! when names are public. In champion select Riot hides them on purpose, so Peel leaves them hidden too.
use crate::{advise::steady, damage::{Hits, Side}, engine::mode_of};
use serde::Serialize;
use serde_json::Value;

/// Wins out of games.
pub type Record = [i64; 2];

/// The mode being played. It decides which facts say something here, and which of someone's earlier games count.
#[derive(Debug, Clone, Default)]
pub struct Now { pub mode: String, pub queue: i64, /** League's own name for the mode */ pub kind: String }
impl Now {
    pub fn of(session: &Value) -> Self {
        let q = &session["gameData"]["queue"];
        let kind = [&q["gameMode"], &session["map"]["gameMode"]].into_iter().filter_map(Value::as_str).find(|m| !m.is_empty()).unwrap_or("").to_string();
        let queue = q["id"].as_i64().unwrap_or(0);
        Self { mode: mode_of(queue, &kind).0.into(), queue, kind }
    }
    /// Lanes, ranks and vision belong to Summoner's Rift.
    pub fn rift(&self) -> bool { matches!(self.mode.as_str(), "rift" | "classic") }
    /// The client's records on a champion are from ranked games only. They say nothing about another mode, so there nobody's is asked for.
    pub fn ranked(&self) -> bool { self.mode == "rift" }
    /// What players call it, for the modes that someone can be new to.
    fn name(&self) -> &str { match self.mode.as_str() { "aram" | "mayhem" => "ARAM", "arena" => "Arena", _ => "" } }
    /// An earlier game that says how good someone is at this. ARAM and Mayhem count together.
    pub fn like(&self, g: &Value) -> bool {
        let m = played(g);
        match self.mode.as_str() { "aram" | "mayhem" => matches!(m, "aram" | "mayhem"), "classic" => matches!(m, "classic" | "rift"), "other" => g["gameMode"] == self.kind.as_str(), me => m == me }
    }
    /// Under the very same rules, so damage and deaths can be compared. Mayhem has a third more damage than ARAM, and Arena twice as much with teams of three as with two.
    fn same(&self, g: &Value) -> bool { self.like(g) && match self.mode.as_str() { "arena" => g["queueId"] == self.queue, "other" => true, me => played(g) == me } }
}
pub fn played(g: &Value) -> &'static str { mode_of(g["queueId"].as_i64().unwrap_or(0), g["gameMode"].as_str().unwrap_or("")).0 }
/// Remakes say nothing about anyone.
pub fn real(g: &Value) -> bool { g["participants"][0]["stats"]["gameEndedInEarlySurrender"] != true && g["gameDuration"].as_i64().unwrap_or(0) >= 300 }
/// Worth reading further back: they do play this, but not enough lately to say anything. Someone who never does won't have it further back either.
pub fn more(games: &[Value], now: &Now) -> bool { (1..5).contains(&games.iter().filter(|g| real(g) && now.like(g)).count()) }

#[derive(Debug, Clone, Default, PartialEq, Serialize)]
pub struct Person {
    #[serde(skip)] pub puuid: String,
    pub champ: i64, pub ours: bool, pub me: bool, pub role: String,
    /// "Gold II", or empty when unranked. `tier` is the plain tier, for ordering.
    pub rank: String, #[serde(skip)] pub tier: i64,
    /// On this champion: ranked this season when known, otherwise from the last games. `ranked` says which.
    pub on: Option<Record>, pub ranked: bool,
    /// The last games of this mode, or of any mode when there are too few. `alike` says which.
    pub recent: Option<Record>, pub alike: bool, pub streak: i64, pub points: Option<i64>,
    /// Same number means they queued together. 0 is alone.
    pub group: i64,
    /// As League's own loading screen shows them, which ours covers.
    pub name: String, pub spells: Vec<i64>, /** the keystone and the second tree, once the game shares them */ pub runes: Vec<i64>,
    /// How they usually play, for the chips.
    #[serde(skip)] pub habits: Option<Habits>, pub chips: Vec<Chip>, /** their damage on this champion in their last games */ #[serde(skip)] pub hits: Option<Hits>,
    pub note: String, pub bot: bool, /** they hide their profile in League, so nothing is shown here */ pub private: bool,
    /// Lookups still running.
    pub waiting: u8,
}
impl Person {
    /// What their last games say. Reading further back replaces all of it, or a record from other modes would stay behind.
    /// Outside the Rift, games of other modes say nothing about how they do on this champion here.
    pub fn learn(&mut self, r: &Recent, habits: Option<Habits>, now: &Now) {
        (self.habits, self.recent, self.alike, self.streak) = (habits, Some(r.all), r.alike, r.streak);
        if !self.ranked { self.on = Some(r.on).filter(|o| o[1] > 0 && (r.alike || now.rift())); }
    }
}
/// What someone's last games of this kind have in common, out of all that were `seen`.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Habits { pub games: i64, pub seen: i64, pub on: i64, /** the lane they play most, empty when it varies or there are none */ pub lane: String, /** first places in Arena */ pub firsts: i64, /** from five games under the very same rules on */ pub style: Option<Style> }
/// Per minute, and deaths per ten minutes.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Style { pub damage: f64, pub taken: f64, pub deaths: f64, pub vision: f64 }
/// How it went lately. `alike` is false when they hardly play this mode, and then every mode counts.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Recent { pub all: Record, pub on: Record, pub streak: i64, pub alike: bool }
/// `good` says whether it speaks for the player or against them.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Chip { pub text: String, pub good: Option<bool> }
#[derive(Debug, Clone, Default, PartialEq, Serialize)]
pub struct Line { pub champ: i64, pub ours: bool, pub head: String, pub why: String }
#[derive(Debug, Clone, Default, PartialEq, Serialize)]
pub struct Lobby { pub people: Vec<Person>, pub lines: Vec<Line>, /** yours and theirs, none in Arena */ pub teams: Vec<Side>, /** the game has started */ pub over: bool }

/// Both teams from the client's game session. Empty until the client knows them.
/// Arena has more than two, and the client doesn't say who is in which. Whoever queued with you is on your side, and everyone else is not.
pub fn people(session: &Value, my_puuid: &str) -> Vec<Person> {
    let (d, arena) = (&session["gameData"], Now::of(session).mode == "arena");
    let real = |v: &Value| v.as_str().filter(|p| !p.is_empty() && !p.starts_with("00000000")).map(String::from);
    let choice = |puuid: &str| d["playerChampionSelections"].as_array().into_iter().flatten().find(|x| !puuid.is_empty() && x["puuid"].as_str() == Some(puuid));
    let picked = |puuid: &str| choice(puuid).and_then(|x| x["championId"].as_i64()).unwrap_or(0);
    let team = |k: &str| -> Vec<Person> { d[k].as_array().into_iter().flatten().map(|p| {
        let puuid = real(&p["puuid"]).unwrap_or_default();
        let champ = p["championId"].as_i64().filter(|c| *c > 0).unwrap_or_else(|| picked(&puuid));
        let spells = choice(&puuid).map(|x| [&x["spell1Id"], &x["spell2Id"]].into_iter().filter_map(Value::as_i64).filter(|s| *s > 0).collect()).unwrap_or_default();
        Person { champ, me: !puuid.is_empty() && puuid == my_puuid, role: p["selectedPosition"].as_str().filter(|r| *r != "NONE").unwrap_or("").to_uppercase(),
            group: p["teamParticipantId"].as_i64().unwrap_or(0), bot: puuid.is_empty(), puuid, spells, ..Default::default() }
    }).filter(|p| p.champ > 0).collect() };
    let (mut one, mut two) = (team("teamOne"), team("teamTwo"));
    if arena {
        // One number for a whole half says nothing. Otherwise any size can be friends: a party can be larger than a team.
        for t in [&mut one, &mut two] { let first = t.first().map(|p| p.group); if t.len() > 3 && t.iter().all(|p| Some(p.group) == first) { for p in t { p.group = 0; } } }
        // Arena has no bots. An entry without an account, or one that picked nothing while others did, is nobody in this game.
        let picks = d["playerChampionSelections"].as_array().is_some_and(|x| !x.is_empty());
        let all: Vec<Person> = one.into_iter().chain(two).filter(|p| !p.bot && (!picks || choice(&p.puuid).is_some())).collect();
        let mine = all.iter().find(|p| p.me).map_or(0, |p| p.group);
        (one, two) = all.into_iter().partition(|p| p.me || mine > 0 && p.group == mine);
        one.sort_by_key(|p| !p.me);
    }
    if two.iter().any(|p| p.me) { std::mem::swap(&mut one, &mut two); }
    if !one.iter().any(|p| p.me) || two.is_empty() { return vec![]; }
    for t in [&mut one, &mut two] {
        // Number the groups 1, 2... and drop the ones with a single player.
        let ids: Vec<i64> = t.iter().map(|p| p.group).collect();
        let mut seen: Vec<i64> = vec![];
        for p in t.iter_mut() {
            // A whole team with one number says nothing, because the client also sends that when it doesn't know.
            p.group = if p.group == 0 || !arena && ids.iter().all(|g| *g == p.group) || ids.iter().filter(|g| **g == p.group).count() < 2 { 0 }
                else { let g = p.group; if !seen.contains(&g) { seen.push(g); } seen.iter().position(|x| *x == g).unwrap() as i64 + 1 };
        }
    }
    // Those who queued together stand together.
    if arena { two.sort_by_key(|p| (p.group == 0, p.group)); }
    for p in &mut one { p.ours = true; }
    one.into_iter().chain(two).collect()
}

/// Right after the draft the client can still describe the previous game. Its number tells, and so does your own champion.
pub fn is_old(session: &Value, last_game: i64, people: &[Person], picked: i64) -> bool {
    last_game > 0 && session["gameData"]["gameId"].as_i64() == Some(last_game) || picked > 0 && people.iter().any(|p| p.me && p.champ != picked)
}

const TIERS: [&str; 10] = ["IRON", "BRONZE", "SILVER", "GOLD", "PLATINUM", "EMERALD", "DIAMOND", "MASTER", "GRANDMASTER", "CHALLENGER"];
const DIVISIONS: [&str; 4] = ["I", "II", "III", "IV"];
/// Solo queue, or flex when there is no solo rank. The number orders tiers, 0 is unranked.
pub fn read_rank(v: &Value) -> (String, i64) {
    for (q, extra) in [("RANKED_SOLO_5x5", ""), ("RANKED_FLEX_SR", " flex")] {
        let Some(r) = v["queues"].as_array().into_iter().flatten().find(|x| x["queueType"] == q) else { continue };
        let Some(t) = r["tier"].as_str().and_then(|t| TIERS.iter().position(|x| *x == t)) else { continue };
        let name = format!("{}{}", &TIERS[t][..1], TIERS[t][1..].to_lowercase());
        let step = r["division"].as_str().filter(|d| t < 7 && *d != "NA").map(|d| format!(" {d}")).unwrap_or_default();
        return (format!("{name}{step}{extra}"), t as i64 + 1);
    }
    (String::new(), 0)
}

/// The average rank, and how many of them have one. From Master on there are no divisions, so each of those tiers counts as a single step.
pub fn average<'a>(ranks: impl Iterator<Item = &'a str>) -> (String, i64) {
    let steps: Vec<i64> = ranks.filter_map(|r| {
        let mut words = r.split(' ');
        let t = words.next().and_then(|w| TIERS.iter().position(|t| t.eq_ignore_ascii_case(w)))? as i64;
        Some(if t < 7 { t * 4 + 3 - words.next().and_then(|d| DIVISIONS.iter().position(|x| *x == d)).unwrap_or(3) as i64 } else { t + 21 })
    }).collect();
    if steps.is_empty() { return Default::default(); }
    let n = steps.len() as i64;
    let mid = (steps.iter().sum::<i64>() as f64 / n as f64).round() as i64;
    let name = |t: i64| format!("{}{}", &TIERS[t as usize][..1], TIERS[t as usize][1..].to_lowercase());
    (if mid < 28 { format!("{} {}", name(mid / 4), DIVISIONS[3 - mid as usize % 4]) } else { name(mid - 21) }, n)
}

pub fn read_mastery(v: &Value, champ: i64) -> Option<i64> {
    Some(v.as_array()?.iter().find(|x| x["championId"].as_i64() == Some(champ)).and_then(|x| x["championPoints"].as_i64()).unwrap_or(0))
}

/// The last games of the same kind, newest first: overall, on this champion, and the current streak.
pub fn read_recent(games: &[Value], champ: i64, now: &Now) -> Option<Recent> {
    let all: Vec<(bool, i64, bool)> = games.iter().filter(|g| real(g)).filter_map(|g| { let p = &g["participants"][0]; Some((now.like(g), p["championId"].as_i64()?, p["stats"]["win"].as_bool()?)) }).collect();
    let same: Vec<_> = all.iter().filter(|g| g.0).copied().collect();
    let alike = same.len() >= 5;
    let use_ = if alike { same } else { all };
    let count = |v: &mut dyn Iterator<Item = &(bool, i64, bool)>| v.fold([0, 0], |a, g| [a[0] + g.2 as i64, a[1] + 1]);
    let first = use_.first()?.2;
    let run = use_.iter().take_while(|g| g.2 == first).count() as i64;
    Some(Recent { all: count(&mut use_.iter()), on: count(&mut use_.iter().filter(|g| g.1 == champ)), streak: if first { run } else { -run }, alike })
}

/// How someone plays, over the last games of the same kind only: a Rift game says nothing about how often someone dies in ARAM.
pub fn read_habits(games: &[Value], champ: i64, now: &Now) -> Option<Habits> {
    let seen: Vec<&Value> = games.iter().filter(|g| real(g)).collect();
    if seen.is_empty() { return None; }
    let all: Vec<&Value> = seen.iter().filter(|g| now.like(g)).map(|g| &g["participants"][0]).collect();
    let same: Vec<&Value> = seen.iter().filter(|g| now.same(g)).copied().collect();
    let minutes = same.iter().map(|g| g["gameDuration"].as_f64().unwrap_or(0.0) / 60.0).sum::<f64>();
    let add = |k: &str| same.iter().map(|g| g["participants"][0]["stats"][k].as_f64().unwrap_or(0.0)).sum::<f64>() / minutes;
    let lane = |p: &Value| match (p["timeline"]["lane"].as_str()?, p["timeline"]["role"].as_str().unwrap_or("")) {
        _ if p["spell1Id"] == 11 || p["spell2Id"] == 11 => Some("JUNGLE"),
        ("TOP", _) => Some("TOP"), ("JUNGLE", _) => Some("JUNGLE"), ("MIDDLE" | "MID", _) => Some("MIDDLE"),
        ("BOTTOM" | "BOT", r) if r.contains("SUPPORT") => Some("UTILITY"), ("BOTTOM" | "BOT", _) => Some("BOTTOM"), _ => None };
    let lanes: Vec<&str> = if now.rift() { all.iter().filter_map(|p| lane(p)).collect() } else { vec![] };
    // Six games, and most of them there. League guesses these lanes itself, and not always well.
    let main = ["TOP", "JUNGLE", "MIDDLE", "BOTTOM", "UTILITY"].into_iter().find(|l| { let c = lanes.iter().filter(|x| *x == l).count(); c >= 6 && c * 10 >= lanes.len() * 6 });
    Some(Habits { games: all.len() as i64, seen: seen.len() as i64, on: all.iter().filter(|p| p["championId"].as_i64() == Some(champ)).count() as i64, lane: main.unwrap_or("").into(),
        firsts: all.iter().filter(|p| p["stats"]["subteamPlacement"] == 1).count() as i64,
        style: (same.len() >= 5).then(|| Style { damage: add("totalDamageDealtToChampions"), taken: add("totalDamageTaken"), deaths: add("deaths") * 10.0, vision: add("visionScore") }) })
}

/// The ranked record on one champion, from the client's list of someone's five most played. Someone with fewer has others in it, without any games.
pub fn read_season(v: &Value, champ: i64) -> Option<Record> {
    let c = v[0]["topSeasonChampions"].as_array()?.iter().find(|c| c["championId"].as_i64() == Some(champ))?;
    Some([c["winCount"].as_i64()?, c["gameCount"].as_i64()?]).filter(|r| r[1] > 0)
}

fn rate(r: Record) -> f64 { r[0] as f64 / r[1].max(1) as f64 }
fn thousands(p: i64) -> String { if p >= 1_000_000 { format!("{:.1}M", p as f64 / 1e6) } else { format!("{}k", p / 1000) } }
fn is_new(p: &Person) -> bool { p.points.is_some_and(|x| x < 4000) && p.on.is_none_or(|o| o[1] < 3) }

/// The one thing worth knowing about this player.
pub fn note(p: &Person) -> String {
    if p.bot { "Bot".into() } else if is_new(p) { "New to this champion".into() }
    else if p.streak >= 4 { format!("Won the last {}", p.streak) } else if p.streak <= -4 { format!("Lost the last {}", -p.streak) }
    else { p.points.filter(|x| *x >= 100_000).map(|x| format!("{} mastery", thousands(x))).unwrap_or_default() }
}

/// What is usual in a lane on the Rift: damage next to the average player of the game, and the vision score a minute that only one player in five beats. The same 48,000 games as `advise::MIX`, and 2025's say the same.
/// Deaths are the same in every lane.
fn in_lane(lane: &str) -> (f64, f64) { match lane { "TOP" => (1.1, 0.8), "JUNGLE" => (1.0, 1.05), "MIDDLE" => (1.2, 0.85), "BOTTOM" => (1.15, 0.8), "UTILITY" => (0.6, 2.4), _ => (1.0, 1.1) } }
/// Up to three short facts for everyone, the most telling first, and only those that matter in this mode. Damage and deaths are compared with the others in this very game.
pub fn chips(all: &[Person], now: &Now, name: impl Fn(i64) -> String) -> Vec<Vec<Chip>> {
    let middle = |f: fn(&Style) -> f64| { let mut v: Vec<f64> = all.iter().filter_map(|p| p.habits.as_ref()?.style.as_ref()).map(f).collect(); v.sort_by(f64::total_cmp); (v.len() >= 6).then(|| v[v.len() / 2]).filter(|m| *m > 0.0) };
    let (damage, taken, deaths) = (middle(|s| s.damage), middle(|s| s.taken), middle(|s| s.deaths));
    let (rift, arena) = (now.rift(), now.mode == "arena");
    all.iter().map(|p| {
        let mut out: Vec<Chip> = vec![];
        let mut say = |yes: bool, text: String, good: Option<bool>| if yes && out.len() < 3 { out.push(Chip { text, good }); };
        if p.bot || p.private { return out; }
        let h = p.habits.clone().unwrap_or_default();
        let lane = |r: &str| match r { "TOP" => "top", "JUNGLE" => "jungle", "MIDDLE" => "mid", "BOTTOM" => "bot", _ => "support" };
        let devoted = !is_new(p) && (h.games >= 8 && h.on * 5 >= h.games * 2 || p.ranked && p.on.is_some_and(|o| o[1] >= 60) || p.points.is_some_and(|x| x >= 300_000));
        let away = !h.lane.is_empty() && !p.role.is_empty() && h.lane != p.role;
        say(is_new(p), format!("New to {}", name(p.champ)), Some(false));
        // Riot does not say who was filled in. Another lane than usual is what can be seen.
        say(away, format!("Usually {}", lane(&h.lane)), Some(false));
        say(!now.name().is_empty() && h.seen >= 15 && h.games * 8 <= h.seen, format!("Rarely plays {}", now.name()), Some(false));
        say(devoted, format!("{} main", name(p.champ)), Some(true));
        // One team in six or eight comes first, so a quarter of all games is a lot.
        say(arena && h.firsts >= 3 && h.firsts * 4 >= h.games, format!("First in {} of {}", h.firsts, h.games), Some(true));
        // In Arena half of all teams win, and nobody would call that winning.
        say(!arena && p.streak >= 4, format!("Won the last {}", p.streak), Some(true));
        say(!arena && p.streak <= -4, format!("Lost the last {}", -p.streak), Some(false));
        if let Some(s) = &h.style {
            // Mid laners do more than most just by being mid laners. A support has to do a lot in this game, not only for a support.
            let (much, sees) = in_lane(&h.lane);
            say(damage.is_some_and(|m| s.damage >= m * 1.3 * much.max(1.0)), "High damage".into(), Some(true));
            say(deaths.is_some_and(|m| s.deaths >= m * 1.3), "Dies a lot".into(), Some(false));
            say(deaths.is_some_and(|m| s.deaths <= m * 0.7), "Rarely dies".into(), Some(true));
            // Without lanes it matters who goes in first.
            say(!rift && taken.is_some_and(|m| s.taken >= m * 1.3), "Soaks up damage".into(), None);
            say(rift && s.vision >= sees, "Great vision".into(), Some(true));
        }
        say(!away && !devoted && !h.lane.is_empty(), format!("{} main", ["Top", "Jungle", "Mid", "Bot", "Support"][["TOP", "JUNGLE", "MIDDLE", "BOTTOM", "UTILITY"].iter().position(|l| *l == h.lane).unwrap_or(0)]), None);
        out
    }).collect()
}

/// Their record in this mode, pulled towards even when there are few games. On the Rift the champion and the rank say more.
fn lately(p: &Person, now: &Now) -> Option<(f64, Record)> { p.recent.filter(|_| p.alike && !now.rift()).map(|r| (steady(r[0], r[1], 0.5, 15.0), r)) }
fn danger(p: &Person, avg: f64, now: &Now) -> f64 {
    lately(p, now).map_or(0.0, |l| (l.0 - 0.5) * 4.0) + p.on.map_or(0.0, |o| (steady(o[0], o[1], 0.5, 15.0) - 0.5) * 4.0) + p.points.map_or(0.0, |x| (x as f64 / 500_000.0).min(1.0) * 0.4)
        + p.streak.clamp(-5, 5) as f64 * 0.04 + if p.tier > 0 && now.rift() { (p.tier as f64 - avg) * 0.12 } else { 0.0 }
}

/// Up to three sentences for the loading screen, and only where the numbers back them up.
pub fn lines(all: &[Person], now: &Now, name: impl Fn(i64) -> String) -> Vec<Line> {
    let arena = now.mode == "arena";
    let ranked: Vec<f64> = all.iter().filter(|p| p.tier > 0 && now.rift()).map(|p| p.tier as f64).collect();
    let avg = ranked.iter().sum::<f64>() / ranked.len().max(1) as f64;
    let over = |o: Record, p: &Person| if arena { format!("Top half in {} of the last {} Arenas on it", o[0], o[1]) } else { format!("Wins {:.0}% on it in {} {}games", rate(o) * 100.0, o[1], if p.ranked { "ranked " } else { "recent " }) };
    // Some modes have the same champion more than once. Then only the name says who is meant.
    let head = |verb: &str, whose: &str, p: &Person| { let twin = all.iter().filter(|x| x.champ == p.champ && (arena || x.ours == p.ours)).count() > 1; if twin && !p.name.is_empty() { format!("{verb} {}", p.name) } else { format!("{verb} {whose}{}", name(p.champ)) } };
    let form = |r: Record| match now.name() { "Arena" => format!("Top half in {} of the last {} Arenas", r[0], r[1]), "" => format!("Won {} of the last {} in this mode", r[0], r[1]), n => format!("Won {} of the last {} {n}s", r[0], r[1]) };
    let weak = |p: &Person| -> Option<(f64, String)> {
        if p.bot { return None; }
        if is_new(p) { return Some((2.0, "New to this champion".into())); }
        if let Some(o) = p.on.filter(|o| o[1] >= 10 && rate(*o) <= 0.45) { return Some((1.0 + 0.5 - rate(o), over(o, p))); }
        if let Some((x, r)) = lately(p, now).filter(|l| l.0 <= 0.43) { return Some((1.0 + 0.5 - x, form(r))); }
        (p.streak <= -4 && !arena).then(|| (0.5 - p.streak as f64 * 0.01, format!("Lost the last {}", -p.streak)))
    };
    let good = |p: &Person| -> Option<String> {
        if let Some(o) = p.on.filter(|o| o[1] >= 10 && rate(*o) >= 0.54) { return Some(over(o, p)); }
        if let Some((_, r)) = lately(p, now).filter(|l| l.0 >= 0.57) { return Some(form(r)); }
        // Mastery or a high rank is no reason to fear someone who loses on this champion.
        if weak(p).is_some() { return None; }
        if let Some(x) = p.points.filter(|x| *x >= 150_000) { return Some(format!("{} mastery on it", thousands(x))); }
        if p.streak >= 4 && !arena { return Some(format!("Won the last {}", p.streak)); }
        (ranked.len() >= 4 && p.tier as f64 >= avg + 1.0).then(|| format!("{}, above this game’s average", p.rank))
    };
    let best = |ours: bool| all.iter().filter(|p| p.ours == ours && !p.me && !p.bot).filter_map(|p| Some((danger(p, avg, now), p, good(p)?))).max_by(|a, b| a.0.total_cmp(&b.0));
    let mut out = vec![];
    let strong = best(false);
    if let Some((_, p, why)) = &strong { out.push(Line { champ: p.champ, ours: false, head: if arena { head("Watch out for", "", p) } else { head("Respect", "their ", p) }, why: why.clone() }); }
    let soft = all.iter().filter(|p| !p.ours && strong.as_ref().is_none_or(|s| !std::ptr::eq(s.1, *p))).filter_map(|p| Some((weak(p)?, p))).max_by(|a, b| a.0.0.total_cmp(&b.0.0));
    if let Some(((_, why), p)) = soft { out.push(Line { champ: p.champ, ours: false, head: if arena { head("Go for", "", p) } else { head("Pressure", "their ", p) }, why }); }
    if let Some((_, p, why)) = best(true).filter(|_| !arena) { out.push(Line { champ: p.champ, ours: true, head: head("Play around", "your ", p), why }); }
    out
}
