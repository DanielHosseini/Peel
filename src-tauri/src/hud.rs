//! What League itself shows around the edges of the screen: the minimap with its health relics and inhibitors, the relics' timers on the scoreboard, and your trinket.
//! Works on pictures only, so all of it can be tested without a game.
use crate::vision::Shot;
use std::f64::consts::TAU;

impl Shot {
    /// Red, green and blue. Outside the picture counts as black.
    fn rgb(&self, x: f64, y: f64) -> [f64; 3] {
        let (x, y) = (x.round(), y.round());
        if x < 0.0 || y < 0.0 || x >= self.w as f64 || y >= self.h as f64 { return [0.0; 3]; }
        let i = (y as usize * self.w + x as usize) * 4;
        [self.px[i + 2] as f64, self.px[i + 1] as f64, self.px[i] as f64]
    }
    fn light(&self, x: f64, y: f64) -> f64 { self.rgb(x, y).iter().sum::<f64>() / 3.0 }
}

/// How well two patterns match, whatever their brightness: 1 is the same, 0 has nothing in common.
fn alike(a: &[f64], b: &[f64]) -> f64 {
    let mean = |v: &[f64]| v.iter().sum::<f64>() / v.len().max(1) as f64;
    let (ma, mb) = (mean(a), mean(b));
    let (mut ab, mut aa, mut bb) = (0.0, 0.0, 0.0);
    for (x, y) in a.iter().zip(b) { let (x, y) = (x - ma, y - mb); ab += x * y; aa += x * x; bb += y * y; }
    if aa * bb > 0.0 { ab / (aa * bb).sqrt() } else { 0.0 }
}

// ---- Health relics in ARAM ----

/// How wide the map is, from its own files.
const SIDE: f64 = 12860.0;
/// Where the relics lie, also from its files: inner and outer on the blue side, then outer and inner on the red side. In the Bloom look they lie a little elsewhere.
const RELICS: [(f64, f64); 4] = [(4790.0, 3932.0), (5929.0, 5191.0), (7583.0, 6797.0), (8890.0, 7883.0)];
const BLOOM: [(f64, f64); 4] = [(4707.0, 4033.0), (5919.0, 5216.0), (7559.0, 6823.0), (8877.0, 7977.0)];
/// When the first ones appear, and how long a new one takes. That starts when the healing beam comes down, which is also when the cross leaves the minimap (measured in two recorded games).
const FIRST: [f64; 4] = [150.0, 105.0, 105.0, 150.0];
const AGAIN: f64 = 90.0;
/// Every look of the map as a small grey picture: Howling Abyss, Butcher's Bridge, Koeshin's Crossing (Bloom), Crepe and Jade, and then the Rift: as it starts, and as each kind of dragon changes it. Made by `examples/minimaps.rs`.
const LOOKS: &[u8] = include_bytes!("../data/minimaps.gray");
const GRID: usize = 64;
/// From this look on it is the Rift.
const RIFT: usize = 5;
/// The colour of the lane where the relics lie, in the same order.
pub const GROUND: [[f64; 3]; 5] = [[173.0, 159.0, 134.0], [193.0, 170.0, 133.0], [215.0, 201.0, 210.0], [168.0, 157.0, 155.0], [175.0, 132.0, 85.0]];

/// A health relic or an inhibitor that is away: where it is and how large the minimap is, in pixels of the shot.
#[derive(Debug, Clone, PartialEq, serde::Serialize)]
pub struct Relic { pub x: f64, pub y: f64, pub size: f64, /** seconds until it is back */ pub left: f64, /** nobody saw it being taken, so it can be back sooner */ pub most: bool }
/// Where the minimap is, which look it has, and how brightly it is drawn.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Map { pub x: f64, pub y: f64, pub side: f64, pub look: usize, light: f64 }

/// How well the best look fits a minimap in this place. In ARAM only the parts beside the lane count: nobody can walk there, so they never change. The Rift is known by its black walls, which are everywhere.
fn looks(s: &Shot, x: f64, y: f64, side: f64, rift: bool) -> (f64, Map) {
    let still = || (0..GRID * GRID).map(|i| (i % GRID, i / GRID)).filter(|(x, y)| (rift || ((x + y + 1) as f64 / GRID as f64 - 1.0).abs() > 0.27 && !(*x < 7 && *y < 7)) && (2..GRID - 2).contains(x) && (2..GRID - 2).contains(y)).step_by(3);
    let cell = side / GRID as f64;
    let seen: Vec<f64> = still().map(|(i, j)| [(0.25, 0.25), (0.75, 0.25), (0.25, 0.75), (0.75, 0.75)].iter().map(|d| s.light(x + (i as f64 + d.0) * cell, y + (j as f64 + d.1) * cell)).sum::<f64>() / 4.0).collect();
    LOOKS.chunks_exact(GRID * GRID).enumerate().filter(|(look, _)| (*look >= RIFT) == rift).map(|(look, l)| {
        let real: Vec<f64> = still().map(|(i, j)| l[j * GRID + i] as f64).collect();
        (alike(&seen, &real), Map { x, y, side, look, light: seen.iter().sum::<f64>() / real.iter().sum::<f64>() })
    }).max_by(|a, b| a.0.total_cmp(&b.0)).unwrap()
}
/// Finds the minimap by its picture, in every size. It stands in the lower right corner, and its distance from both edges goes with its size (from the game's own layout).
pub fn find_map(s: &Shot, game_h: f64, rift: bool) -> Option<Map> {
    let (w, h, mut side) = (s.w as f64, s.h as f64, game_h * 0.1);
    let mut best = looks(s, w - side * 1.042, h - side * 1.05, side, rift);
    while side * 1.05 < w.min(h) { let f = looks(s, w - side * 1.042, h - side * 1.05, side, rift); if f.0 > best.0 { best = f; } side *= 1.006; }
    if best.0 < 0.4 { return None; }
    for step in [0.004, 0.0015] { for _ in 0..4 {
        let (from, m) = best; let d = m.side * step;
        for z in [-d, 0.0, d] { for i in -1..2 { for j in -1..2 { let f = looks(s, m.x + i as f64 * d - z / 2.0, m.y + j as f64 * d - z / 2.0, m.side + z, rift); if f.0 > best.0 { best = f; } } } }
        if best.0 == from { break; }
    } }
    // On real screens the minimap reaches 0.75 to 0.99, and nothing else came above 0.4.
    (best.0 > 0.6).then_some(best.1)
}
impl Map {
    /// Whether it is still there. Something can lie over it for a moment.
    fn check(self, s: &Shot) -> Option<Map> { let f = looks(s, self.x, self.y, self.side, self.look >= RIFT); (f.0 > 0.6).then_some(f.1) }
    /// The middle of an inhibitor, by its number in `INHIBS`, in pixels of the shot.
    pub fn inhib(&self, i: usize) -> (f64, f64) {
        let (p, [left, low, right, high]) = if self.look >= RIFT { (INHIBS[i], [-120.0, -120.0, 14870.0, 14980.0]) } else { (ABYSS[i / 3], [0.0, 0.0, SIDE, SIDE]) };
        (self.x + self.side * (p.0 - left) / (right - left), self.y + self.side * (high - p.1) / (high - low))
    }
    /// The middle of a relic, in pixels of the shot.
    pub fn relic(&self, i: usize) -> (f64, f64) { let r = if self.look == 2 { BLOOM[i] } else { RELICS[i] }; (self.x + self.side * r.0 / SIDE, self.y + self.side * (1.0 - r.1 / SIDE)) }
}

/// Follows where the minimap is.
#[derive(Default, Clone, Copy)]
pub struct Place { /** where it was seen last, as something can lie over it for a moment */ pub map: Option<Map>, /** when to search for it again */ next: f64 }
impl Place {
    /// The minimap, but only while it can be seen.
    pub fn step(&mut self, s: &Shot, game_h: f64, rift: bool, now: f64) -> Option<Map> {
        let mut clear = self.map.and_then(|m| m.check(s));
        // Searching takes much longer than a look, so not every time while something lies over it.
        if clear.is_none() && now >= self.next { clear = find_map(s, game_h, rift); self.next = now + 2.0; }
        if clear.is_some() { self.map = clear; }
        clear
    }
}

/// What can be seen where a relic lies.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Spot { /** its green cross */ Cross, /** only the ground */ Bare, /** a champion, or something else that lies over it */ Covered }
/// The cross stays greenish however dark the screen is, and also below our own number.
fn green([r, g, b]: [f64; 3]) -> bool { g > r * 1.03 + 1.0 && g > b * 1.12 + 2.0 && g > 14.0 }
/// No colour of its own, and brighter than `from`: a white line, or the digits of our number. They say nothing about what is below them.
fn white([r, g, b]: [f64; 3], from: f64) -> bool { let (low, high) = (r.min(g).min(b), r.max(g).max(b)); low > from && high - low < low * 0.14 }
/// How much of a cross with arms of length `l` is green here, and how much right around it.
fn cross(s: &Shot, x: f64, y: f64, l: f64, from: f64) -> (f64, f64) {
    let (mut n, mut all, mut weak) = (0, 0, false);
    // All four arms, or the green in somebody's portrait would do.
    for (u, v) in [(1.0, 0.0), (-1.0, 0.0), (0.0, 1.0), (0.0, -1.0)] {
        let (mut hit, mut of) = (0, 0);
        for t in [0.3, 0.6, 0.85] { for d in [-0.2, 0.0, 0.2] { let c = s.rgb(x + (u * t + v * d) * l, y + (v * t + u * d) * l); if !white(c, from) { of += 1; hit += green(c) as i32; } } }
        n += hit; all += of; weak |= of > 3 && hit * 3 < of;
    }
    let arms = if weak || all < 12 { n as f64 / 72.0 } else { n as f64 / all as f64 };
    let (mut hit, mut of) = (0.0, 0.0);
    for (u, v) in [(0.8, 0.8), (1.7, 0.0), (1.2, 1.2), (1.6, 0.7), (0.7, 1.6)] { for (u, v) in [(u, v), (-v, u), (-u, -v), (v, -u)] { let c = s.rgb(x + u * l, y + v * l); if !white(c, from) { of += 1.0; if green(c) { hit += 1.0; } } } }
    (arms, if of < 5.0 { 0.0 } else { hit / of })
}
/// What is there, and whether your team can see the place. `k` is how much larger the picture was read: the cross has the same few pixels on every screen. `ours` while our number stands on it.
pub fn spot(s: &Shot, m: &Map, i: usize, k: f64, ours: bool) -> (Spot, bool) {
    let ((x, y), mut best, [lr, lg, lb]) = (m.relic(i), (0.0, 0.0), GROUND[m.look]);
    // Two of the lanes are nearly white themselves.
    let from = if white(GROUND[m.look], 100.0) { lr.min(lg).min(lb) * 1.08 } else { 100.0 };
    for l in [3.5, 4.5, 5.5, 7.0] { for dy in -2..3 { for dx in -2..3 { let c = cross(s, x + dx as f64 * k, y + dy as f64 * k, l * k, from); if c.0 - c.1 > best.0 - best.1 { best = c; } } } }
    // The lane keeps its colour in light, in fog and when the screen goes dark. Only how bright it is changes.
    let ground = |[r, g, b]: [f64; 3]| ((r + 3.0) / (g + 3.0) * lg / lr).ln().abs() < 0.15 && ((b + 3.0) / (g + 3.0) * lg / lb).ln().abs() < 0.28;
    // How much of a few rings is ground, how bright they are and how uneven.
    let rings = |r: &[f64]| {
        let c: Vec<[f64; 3]> = r.iter().flat_map(|r| (0..12).map(move |j| (r * k, j as f64 / 12.0 * TAU))).map(|(r, a)| s.rgb(x + r * a.sin(), y - r * a.cos())).filter(|c| !white(*c, from)).collect();
        let (n, mut light) = (c.len().max(1) as f64, c.iter().map(|c| c.iter().sum::<f64>() / 3.0).collect::<Vec<_>>());
        let mean = light.iter().sum::<f64>() / n;
        let rough = light.iter().map(|l| (l - mean).abs()).sum::<f64>() / n / (mean + 5.0);
        light.sort_by(f64::total_cmp);
        (c.len(), c.iter().filter(|c| ground(**c)).count() as f64 / n, light.get(light.len() / 2).copied().unwrap_or(0.0), rough)
    };
    let (inside, around) = (rings(&[1.0, 2.5, 4.0, 5.5]), rings(&[8.0, 10.5]));
    let is = if around.1 <= 0.55 { Spot::Covered } else if best.1 <= 0.25 && best.0 - best.1 >= if ours { 0.35 } else { 0.5 } { Spot::Cross }
        else if best.0 < 0.2 && inside.0 > 24 && inside.1 > 0.85 && inside.3 < 0.28 { Spot::Bare } else { Spot::Covered };
    // In fog the lane is as dark as the rest of the map. Where your team can see, it is nearly three times as bright.
    (is, around.2 > (lr + lg + lb) / 3.0 * m.light * 1.7)
}

/// The same where League's pixels can have one of several sizes in the picture. A cross of any size is one, and bare ground has to look bare in every size.
pub fn spot_in(s: &Shot, m: &Map, i: usize, sizes: &[f64], ours: bool) -> (Spot, bool) {
    let all: Vec<_> = sizes.iter().map(|k| spot(s, m, i, *k, ours)).collect();
    [Spot::Cross, Spot::Covered, Spot::Bare].iter().find_map(|is| all.iter().find(|x| x.0 == *is)).copied().unwrap_or((Spot::Covered, false))
}

#[derive(Debug, Clone, Copy)]
struct Site { /** when it comes back, and whether that is the latest moment */ back: Option<(f64, bool)>, /** the last time it was surely there */ since: f64, /** it came at a time we knew, and not some time before */ sure: bool, /** its cross was seen since it came */ seen: bool, /** looks in a row that say something new */ news: u32, /** between which moments it comes back, as League says itself */ told: Option<(f64, f64)> }
/// Follows the relics by the clock of the game. Each one either lies there, or is away and has a time at which it is back.
pub struct Relics { pub place: Place, sites: [Site; 4], /** the last look */ last: f64 }
impl Default for Relics { fn default() -> Self { Self { place: Place::default(), sites: FIRST.map(|t| Site { back: Some((t, false)), since: 0.0, sure: true, seen: false, news: 0, told: None }), last: 0.0 } } }
impl Relics {
    /// A new game. The minimap stays where it was.
    pub fn restart(&mut self) { *self = Self { place: Place { map: self.place.map, ..Default::default() }, ..Default::default() }; }
    /// What League's own timers say, from `board`. They also know what the minimap can't show: a relic that was taken below the champions fighting on it.
    pub fn hear(&mut self, told: [Option<Told>; 4], now: f64) {
        for (t, told) in self.sites.iter_mut().zip(told) { match told {
            // Nobody has proven that League tells you about one that was taken in fog. So this ends a countdown, but it is no proof that the relic still lay there.
            Some(Told::There) => if t.back.is_some() { *t = Site { back: None, since: now, sure: true, seen: true, news: 0, told: None } },
            Some(Told::Left(left)) => {
                // League rounds up to whole seconds, so every look narrows down when it really is. The picture can be a moment older than the clock.
                let (from, to) = (now + left - 1.0, now + left);
                let when = match t.told { Some(o) if from < o.1 + 0.3 && to > o.0 - 0.3 => { let n = (from.max(o.0), to.min(o.1)); if n.0 < n.1 { n } else { o } } _ => (from, to) };
                *t = Site { back: Some(((when.0 + when.1) / 2.0, false)), news: 0, told: Some(when), ..*t };
            }
            None => {}
        } }
    }
    /// `sizes` is how large a pixel of League's can be in this picture, and `now` the clock of the game.
    pub fn step(&mut self, s: &Shot, game_h: f64, sizes: &[f64], now: f64) -> Vec<Relic> {
        if now < self.last - 5.0 { self.restart(); }
        self.last = now;
        let clear = self.place.step(s, game_h, false, now);
        for (i, t) in self.sites.iter_mut().enumerate() {
            // Time is up. Whether it really lies there shows as soon as nobody stands on it.
            if let Some((back, most)) = t.back && now >= back { *t = Site { back: None, since: back, sure: !most, seen: false, news: 0, told: None }; }
            let Some(m) = clear else { continue };
            let (is, lit) = spot_in(s, &m, i, sizes, t.back.is_some());
            match (is, t.back) {
                // There sooner than we thought. Never the first ones, and one look is not enough: a few champions have green things that look like it.
                // What League said itself takes six seconds to doubt.
                (Spot::Cross, Some((back, most))) if t.since > 0.0 => { t.news += 1; if t.news >= if t.told.is_some() { 12 } else if !most && back - now < 5.0 { 2 } else { 4 } { *t = Site { back: None, since: now, sure: true, seen: true, news: 0, told: None }; } }
                // In fog the cross stays until your team sees the place again, so there it proves nothing.
                (Spot::Cross, None) => { if lit || !t.seen { t.since = now; } t.seen = true; t.news = 0; }
                (Spot::Bare, None) => {
                    t.news += 1;
                    let gap = now - 0.5 - t.since;
                    // Two looks, and not when it only comes a few seconds later than we worked out.
                    if t.news < 2 || !t.seen && gap < if t.sure { 8.0 } else { 2.0 } { continue; }
                    // Nobody knows when it was taken. It can't take longer than from now.
                    let most = gap > 10.0 || !t.seen && !t.sure;
                    // Whoever takes it hides the cross, the beam comes 2.5 seconds later, and they stand there a little longer. Someone who was waiting for it takes it at once.
                    let gone = if most { now } else if !t.seen { t.since + 3.0 } else if gap < 1.5 { t.since + gap / 2.0 } else if gap < 3.5 { now - 0.75 } else { t.since + 3.5 + (gap - 3.5) / 2.0 };
                    *t = Site { back: Some((gone + AGAIN, most)), news: 0, ..*t };
                }
                // Our own number hides some of a cross in one look out of five.
                (_, Some(_)) => t.news = t.news.saturating_sub(1),
                _ => t.news = 0,
            }
        }
        let Some(m) = self.place.map else { return vec![] };
        self.sites.iter().enumerate().filter_map(|(i, t)| { let ((back, most), (x, y)) = (t.back?, m.relic(i)); (back > now).then_some(Relic { x, y, size: m.side, left: back - now, most }) }).collect()
    }
}

// ---- Inhibitors ----

/// Where they stand on the Rift, from the game's own files: bottom, middle and top, blue's and then red's. ARAM has only the middle ones.
const INHIBS: [(f64, f64); 6] = [(3453.0, 1236.0), (3203.0, 3208.0), (1171.0, 3572.0), (13605.0, 11319.0), (11600.0, 11667.0), (11261.0, 13675.0)];
const ABYSS: [(f64, f64); 2] = [(3099.0, 3196.0), (9696.0, 9544.0)];
/// Those that are down, by when they fell on the game's clock. One is gone for 5 minutes on the Rift and for 250 seconds in ARAM (300.02 in a recorded Rift game, and 249.97 to 250.00 in three of Mayhem).
pub fn inhibs(m: &Map, fell: &[(usize, f64)], now: f64) -> Vec<Relic> {
    let gone = if m.look >= RIFT { 300.0 } else { 250.0 };
    fell.iter().map(|(i, at)| { let (x, y) = m.inhib(*i); Relic { x, y, size: m.side, left: at + gone - now, most: false } }).filter(|r| r.left > 0.0).collect()
}

// ---- League's own timers for the health relics ----

/// League's green cross (54 x 56), then the digits and the colon of its font (20 x 27 each, for letters of 36). Made by `scripts/timers.py`.
const MARKS: &[u8] = include_bytes!("../data/timers.gray");
const CROSS: (usize, usize) = (54, 56);
const DIGIT: (usize, usize) = (20, 27);
/// How far each timer is from the middle of a screen that is 1200 high, in the order of `RELICS`. From the game's own layout, `lolhaneutraltimerviewcontroller` on CommunityDragon.
const TIMERS: [f64; 4] = [-92.0, -15.0, 66.5, 145.5];
/// What League's scoreboard says about a relic.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Told { There, /** seconds until it is back, rounded up */ Left(f64) }

/// One of the small pictures in `MARKS`, between its pixels too.
fn mark(from: usize, (w, h): (usize, usize), x: f64, y: f64) -> f64 {
    let (x, y) = (x - 0.5, y - 0.5); let (a, b) = (x.floor(), y.floor()); let (p, q) = (x - a, y - b);
    let at = |x: f64, y: f64| if x < 0.0 || y < 0.0 || x >= w as f64 || y >= h as f64 { 0.0 } else { MARKS[from + y as usize * w + x as usize] as f64 };
    (at(a, b) * (1.0 - p) + at(a + 1.0, b) * p) * (1.0 - q) + (at(a, b + 1.0) * (1.0 - p) + at(a + 1.0, b + 1.0) * p) * q
}
/// The colour between the pixels.
fn between(s: &Shot, x: f64, y: f64) -> [f64; 3] {
    let (x, y) = (x - 0.5, y - 0.5); let (a, b) = (x.floor(), y.floor()); let (p, q) = (x - a, y - b);
    let c = [s.rgb(a, b), s.rgb(a + 1.0, b), s.rgb(a, b + 1.0), s.rgb(a + 1.0, b + 1.0)];
    std::array::from_fn(|i| (c[0][i] * (1.0 - p) + c[1][i] * p) * (1.0 - q) + (c[2][i] * (1.0 - p) + c[3][i] * p) * q)
}
/// How well League's cross fits here, `size` times as large as in its file.
fn sign(s: &Shot, x: f64, y: f64, size: f64) -> f64 {
    let at = || (0..225).map(|i| ((i % 15) as f64 * 2.6 - 18.2, (i / 15) as f64 * 2.6 - 18.2));
    alike(&at().map(|(u, v)| { let c = between(s, x + u * size, y + v * size); c[1] - c[0] }).collect::<Vec<_>>(), &at().map(|(u, v)| mark(0, CROSS, 27.0 + u, 28.0 + v)).collect::<Vec<_>>())
}
/// Where a time is looked at, from its middle and in parts of the letter size.
fn points() -> impl Iterator<Item = (f64, f64)> { (0..560).map(|i| (((i % 40) as f64 + 0.5) / 40.0 * 2.1 - 1.05, ((i / 40) as f64 + 0.5) / 14.0 * 0.9 - 0.45)) }
/// Every time from 0:00 to 2:30 as it looks in League's font, with a mean of 0 and a length of 1.
static TIMES: std::sync::LazyLock<Vec<Vec<f64>>> = std::sync::LazyLock::new(|| (0..=150).map(|t| {
    let v: Vec<f64> = points().map(|(u, v)| { let u = u + 0.9605;
        let (n, x) = if u < 0.555 { (t / 60, u) } else if u < 0.811 { (10, u - 0.555) } else if u < 1.366 { (t % 60 / 10, u - 0.811) } else { (t % 10, u - 1.366) };
        mark(CROSS.0 * CROSS.1 + n * DIGIT.0 * DIGIT.1, DIGIT, x * 36.0, (v + 0.37) * 36.0) }).collect();
    let mean = v.iter().sum::<f64>() / v.len() as f64; let long = v.iter().map(|x| (x - mean).powi(2)).sum::<f64>().sqrt();
    v.iter().map(|x| (x - mean) / long).collect()
}).collect());
/// The time that stands here, if one fits clearly better than all others. League moves it by a pixel or two, as its letters have whole widths.
fn time(s: &Shot, x: f64, y: f64, em: f64, most: usize) -> Option<f64> {
    let mut fits = vec![0.0f64; most.min(150) + 1];
    for d in 0..77 {
        let (dx, dy) = ((d % 11 - 5) as f64 * em / 24.0, (d / 11 - 3) as f64 * em / 24.0);
        let seen: Vec<f64> = points().map(|(u, v)| between(s, x + u * em + dx, y + v * em + dy).iter().sum()).collect();
        let mean = seen.iter().sum::<f64>() / seen.len() as f64; let long = seen.iter().map(|x| (x - mean).powi(2)).sum::<f64>().sqrt().max(1.0);
        for (f, t) in fits.iter_mut().zip(TIMES.iter()) { *f = f.max(seen.iter().zip(t).map(|(a, b)| a * b).sum::<f64>() / long); }
    }
    let mut order: Vec<usize> = (0..fits.len()).collect(); order.sort_by(|a, b| fits[*b].total_cmp(&fits[*a]));
    // On recorded games the right one reached 0.87 to 0.94, and was 0.03 to 0.14 ahead of the next.
    (fits[order[0]] > 0.75 && fits[order[0]] - fits[order[1]] > 0.015).then_some(order[0] as f64)
}
/// Reads the four timers at the top of League's scoreboard, while it is open.
/// The picture is the top middle of the screen: 0.36 of the game's height wide, 0.065 high, and 0.02 to the right of the middle. `now` is the clock of the game.
pub fn board(s: &Shot, game_h: f64, now: f64) -> Option<[Option<Told>; 4]> {
    let mid = s.w as f64 / 2.0 - game_h * 0.02;
    // A large cross for a relic that is there, a small one below the time for one that is away.
    let (there, away) = (|x: f64, k: f64| sign(s, mid + x * k, 34.0 * k, k), |x: f64, k: f64| sign(s, mid + x * k, 46.5 * k, k * 32.0 / 54.0));
    let fits = |k: f64| { let mut low = 1.0f64; for x in TIMERS { low = low.min(there(x, k).max(away(x, k))); if low < 0.4 { return 0.0; } } low };
    // The HUD size in League's settings changes how large it is.
    let (mut best, mut k) = ((0.0, 0.0), game_h / 1200.0 * 0.5);
    while k < game_h / 1200.0 * 1.15 { let f = fits(k); if f > best.0 { best = (f, k); } k *= 1.01; }
    // With the scoreboard open the worst of the four reached 0.75 to 0.90, and nothing else came above 0.35.
    if best.0 < 0.55 { return None; }
    for z in [0.994, 0.997, 1.003, 1.006] { let f = fits(best.1 * z); if f > best.0 { best = (f, best.1 * z); } }
    let k = best.1;
    // Longer than a new one takes, only the first ones can be away.
    let most = AGAIN.max(FIRST[0] - now + 1.0) as usize;
    Some(TIMERS.map(|x| if there(x, k) > away(x, k) { Some(Told::There) } else { time(s, mid + x * k, 21.5 * k, 23.3 * k, most).map(Told::Left) }))
}

// ---- Your trinket ----

/// Ward, blue trinket and sweeper.
pub const TRINKETS: [i64; 3] = [3340, 3363, 3364];
/// Finds your trinket among your items by its picture. League darkens it while it recharges.
#[derive(Default)]
pub struct Trinket { spot: Option<(f64, f64, f64)>, seen: f64, next: f64, pause: f64 }

/// How well the picture fits here, and how bright it is compared with the real one. The corners hold the key and the number of charges.
fn slot(s: &Shot, x: f64, y: f64, size: f64, icon: &Shot, n: i32) -> (f64, f64) {
    let (mut a, mut b) = (vec![], vec![]);
    for v in 0..n { for u in 0..n {
        let (u, v) = ((u as f64 + 0.5) / n as f64 - 0.5, (v as f64 + 0.5) / n as f64 - 0.5);
        if v > 0.2 && u.abs() > 0.15 { continue; }
        a.extend(s.rgb(x + u * size, y + v * size)); b.extend(icon.rgb((u + 0.5) * icon.w as f64, (v + 0.5) * icon.h as f64));
    } }
    (alike(&a, &b), a.iter().sum::<f64>() / b.iter().sum::<f64>().max(1.0))
}
pub fn find_slot(s: &Shot, game_h: f64, icon: &Shot) -> Option<(f64, f64, f64)> {
    // A rough look everywhere, then a close one at the best few places. The very best rough one can be something else.
    let mut rough: Vec<(f64, (f64, f64, f64))> = vec![];
    let mut size = game_h * 0.016;
    while size < game_h * 0.046 {
        let step = size / 9.0;
        let (mut y, half) = (size / 2.0, size / 2.0);
        while y < s.h as f64 - half {
            let mut x = half;
            while x < s.w as f64 - half { let (f, light) = slot(s, x, y, size, icon, 5); if f > 0.35 && light > 0.35 { rough.push((f, (x, y, size))); } x += step; }
            y += step;
        }
        size *= 1.07;
    }
    rough.sort_by(|a, b| b.0.total_cmp(&a.0));
    let mut places: Vec<(f64, f64, f64)> = vec![];
    for (_, p) in rough { if places.len() < 8 && !places.iter().any(|q| (p.0 - q.0).abs() < p.2 / 4.0 && (p.1 - q.1).abs() < p.2 / 4.0 && (p.2 / q.2 - 1.0).abs() < 0.12) { places.push(p); } }
    let mut fine = (0.0, (0.0, 0.0, 0.0));
    for (x, y, size) in places { for i in -4..5 { for j in -4..5 { for z in -4..5 {
        let at = (x + i as f64 * size / 36.0, y + j as f64 * size / 36.0, size * (1.0 + z as f64 * 0.015));
        let f = slot(s, at.0, at.1, at.2, icon, 9).0;
        if f > fine.0 { fine = (f, at); }
    } } } }
    // On a real screen, items that are there reach 0.73 to 0.92. Below 4K the round icon under the items reaches 0.72 for a ward,
    // and once taken for it, it would stay so all game. A trinket that is still recharging is found a little later.
    (fine.0 > 0.75).then_some(fine.1)
}
impl Trinket {
    /// Middle and size of the slot, but only while the trinket can be used.
    pub fn step(&mut self, s: &Shot, game_h: f64, icon: &Shot, now: f64) -> Option<(f64, f64, f64)> {
        if self.spot.is_none() && now >= self.next {
            self.spot = find_slot(s, game_h, icon); self.seen = now;
            // Looking everywhere takes long, so less and less often while it is nowhere to be seen.
            self.pause = if self.spot.is_some() { 0.0 } else { (self.pause * 2.0).clamp(5.0, 20.0) }; self.next = now + self.pause;
        }
        let (x, y, size) = self.spot?;
        let (fits, light) = slot(s, x, y, size, icon, 9);
        if fits > 0.45 { self.seen = now; } else if now - self.seen > 10.0 { self.spot = None; }
        (fits > 0.6 && light > 0.68).then_some((x, y, size))
    }
}
