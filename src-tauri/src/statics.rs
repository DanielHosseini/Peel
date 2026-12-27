//! Champions, items, runes and augments. Fetched once per patch from Riot's Data Dragon, then cached.
use serde::{Deserialize, Serialize};
use serde_json::Value;
use crate::store::store;
use std::{collections::HashMap, path::PathBuf, time::Duration};

pub const KIND: &str = "statics-10";

/// Another folder for the database, for tests.
pub fn chosen_dir() -> Option<PathBuf> { std::env::var_os("PEEL_DATA").map(PathBuf::from) }
pub fn data_dir() -> PathBuf {
    let dir = chosen_dir()
        .unwrap_or_else(|| dirs::data_dir().unwrap_or_else(|| PathBuf::from(".")).join("gg.peelapp"));
    let _ = std::fs::create_dir_all(&dir);
    dir
}

pub fn now_ms() -> i64 { std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_millis() as i64 }
/// Data Dragon's "16.24.1" and the client's "16.24.8469498+branch" are both patch 16.24. None for anything else.
pub fn patch_of(version: &str) -> Option<(u32, u32)> {
    let mut n = version.split('.').map(|n| n.parse().ok().filter(|_| n.bytes().all(|b| b.is_ascii_digit())));
    Some((n.next()??, n.next()??))
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct Champ {
    pub id: i64, pub key: String, pub name: String, pub tags: Vec<String>,
    pub attack: i64, pub magic: i64, pub defense: i64, pub range: f64, pub mana: bool,
    /// Crowd control, counted by how often it is up: 1 is one lockdown every 10 seconds.
    pub locks: f64, /// Heals or shields other people
    pub mends: bool,
    pub basic_cd: f64, pub ult_cd: Vec<f64>, pub text: String, pub ult_text: String,
    /// "the Nine-Tailed Fox"
    pub title: String,
    /// The passive, then Q, W, E and R, in Riot's own words.
    pub kit: Vec<Skill>,
}
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Skill { pub name: String, pub icon: String, pub text: String, /** seconds for each rank, "20/19/18", or empty */ pub cooldown: String, /** "55/65/75 Mana", or empty */ pub cost: String }
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct Item {
    pub id: i64, pub name: String, pub gold: i64, pub tags: Vec<String>, pub maps: Vec<i64>,
    pub desc: String, pub finished: bool, pub boots: bool, /** what it is made of */ pub from: Vec<i64>,
}
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct Rune { pub name: String, pub icon: String }
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct Augment { pub id: i64, pub name: String, pub rarity: String, pub icon: String, pub desc: String }

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct Statics {
    pub version: String,
    pub champs: HashMap<i64, Champ>, pub items: HashMap<i64, Item>, pub runes: HashMap<i64, Rune>,
    #[serde(skip)] pub augments: Vec<Augment>,
    /// Augments newer than the list Peel was built with, and the game version they are from.
    #[serde(default)] pub fresh: Vec<Augment>, #[serde(default)] pub cards: String,
}

fn strings(v: &Value) -> Vec<String> { v.as_array().into_iter().flatten().filter_map(|x| x.as_str().map(String::from)).collect() }
fn nums(v: &Value) -> Vec<f64> { v.as_array().into_iter().flatten().filter_map(Value::as_f64).collect() }

pub fn plain(html: &str) -> String {
    let (mut out, mut tag) = (String::with_capacity(html.len()), false);
    for ch in html.chars() {
        match ch { '<' => { tag = true; out.push(' ') } '>' => tag = false, c if !tag => out.push(c), _ => {} }
    }
    out.split_whitespace().collect::<Vec<_>>().join(" ")
}

pub fn parse_champs(v: &Value) -> HashMap<i64, Champ> {
    v["data"].as_object().into_iter().flatten().filter_map(|(_, c)| {
        let spells = c["spells"].as_array()?;
        let say = |s: &Value| plain(&format!("{} {}", s["description"].as_str().unwrap_or(""), s["tooltip"].as_str().unwrap_or(""))).to_lowercase();
        // Does this take control away? Not the names of values, a shield that is pulled up, or the title "Taste Their Fear".
        let holds = |t: String| { let t = t.split("{{").filter_map(|x| x.rsplit("}}").next()).collect::<String>().replace("pulls up", "").replace("their fear", "");
            ["stun", "root", "knock", "pull", "airborne", "charm", "taunt", "fear", "suppress", "asleep", "flee "].iter().any(|w| t.contains(w)) };
        let passive = plain(c["passive"]["description"].as_str().unwrap_or("")).to_lowercase();
        let basics: Vec<f64> = spells.iter().take(3).filter_map(|s| nums(&s["cooldown"]).get(2).copied()).filter(|x| *x > 0.0).collect();
        let id: i64 = c["key"].as_str()?.parse().ok()?;
        Some((id, Champ {
            id, key: c["id"].as_str()?.into(), name: c["name"].as_str()?.into(), tags: strings(&c["tags"]),
            attack: c["info"]["attack"].as_i64().unwrap_or(5), magic: c["info"]["magic"].as_i64().unwrap_or(5),
            defense: c["info"]["defense"].as_i64().unwrap_or(5), range: c["stats"]["attackrange"].as_f64().unwrap_or(0.0),
            // A passive that stuns or frightens has no cooldown to go by, so it counts as just enough.
            locks: spells.iter().filter(|s| holds(say(s))).map(|s| (10.0 / nums(&s["cooldown"]).get(1).copied().unwrap_or(60.0).max(5.0)).min(1.0)).sum::<f64>()
                .max(if ["stun", "to fear"].iter().any(|w| passive.contains(w)) { 0.8 } else { 0.0 }),
            mends: spells.iter().any(|s| say(s).split('.').any(|t| (t.contains("heal") || t.contains("shield")) && t.split(|c: char| !c.is_alphabetic()).any(|w| matches!(w, "ally" | "allies" | "allied")))),
            title: c["title"].as_str().unwrap_or("").into(),
            kit: [&c["passive"]].into_iter().chain(spells).map(|s| {
                let burn = |k: &str| s[k].as_str().filter(|t| t.split('/').any(|n| n.parse::<f64>().is_ok_and(|n| n > 0.0))).unwrap_or("").to_string();
                let cost = burn("costBurn");
                // Some abilities cost health or something of their own, and then Riot only says so in the text.
                let pays = s["costType"].as_str().is_some_and(|t| t.contains("abilityresourcename"));
                Skill { name: s["name"].as_str().unwrap_or("").into(), icon: s["image"]["full"].as_str().unwrap_or("").into(), text: plain(s["description"].as_str().unwrap_or("")), cooldown: burn("cooldownBurn"),
                    cost: if cost.is_empty() || !pays { String::new() } else { format!("{cost} {}", c["partype"].as_str().unwrap_or("").to_lowercase()) } }
            }).collect(),
            mana: c["partype"].as_str() == Some("Mana"),
            basic_cd: basics.iter().sum::<f64>() / basics.len().max(1) as f64,
            ult_cd: spells.get(3).map(|s| nums(&s["cooldown"])).unwrap_or_default(),
            ult_text: spells.get(3).map(say).unwrap_or_default(),
            text: spells.iter().take(3).map(say).collect::<Vec<_>>().join(" ") + " " + &passive,
        }))
    }).collect()
}

pub fn parse_items(v: &Value) -> HashMap<i64, Item> {
    v["data"].as_object().into_iter().flatten().filter_map(|(id, i)| {
        let id: i64 = id.parse().ok()?;
        let tags = strings(&i["tags"]);
        let desc = plain(i["description"].as_str().unwrap_or(""));
        let gold = i["gold"]["total"].as_i64().unwrap_or(0);
        // "10 Ability Haste" appears in the stat block of the description.
        // An item that only grows into another one by itself is finished. Boots made from finished boots come from a quest.
        let (into, from) = (strings(&i["into"]), strings(&i["from"]));
        // Riot doesn't call Gunmetal Greaves boots, though they are made from Berserker's Greaves.
        let boots = tags.iter().any(|t| t == "Boots") || from.iter().any(|x| strings(&v["data"][x]["tags"]).iter().any(|t| t == "Boots"));
        let leaf = !into.iter().any(|x| v["data"][x]["gold"]["purchasable"] == true);
        let earned = boots && from.iter().any(|x| v["data"][x]["gold"]["total"].as_i64() >= Some(900));
        let buyable = i["gold"]["purchasable"].as_bool().unwrap_or(false) && i["requiredAlly"].is_null() && i["requiredChampion"].is_null();
        Some((id, Item {
            id, name: i["name"].as_str()?.into(), gold, boots, tags,
            maps: i["maps"].as_object().into_iter().flatten().filter(|(_, on)| on.as_bool() == Some(true)).filter_map(|(m, _)| m.parse().ok()).collect(),
            // Six-digit ids are the same items re-priced for other modes. Those that start with 12 are ARAM's own.
            finished: buyable && (id < 100_000 || id / 10_000 == 12) && if boots { gold >= 900 && !earned } else { leaf && gold >= 2000 }, desc: desc.to_lowercase(),
            from: from.iter().filter_map(|x| x.parse().ok()).collect(),
        }))
    }).collect()
}

pub fn parse_runes(v: &Value) -> HashMap<i64, Rune> {
    let mut out = HashMap::new();
    let mut add = |r: &Value| if let (Some(id), Some(n), Some(i)) = (r["id"].as_i64(), r["name"].as_str(), r["icon"].as_str()) {
        out.insert(id, Rune { name: n.into(), icon: i.into() });
    };
    for t in v.as_array().into_iter().flatten() {
        add(t);
        for s in t["slots"].as_array().into_iter().flatten() { for r in s["runes"].as_array().into_iter().flatten() { add(r); } }
    }
    out
}

pub fn augments() -> Vec<Augment> { serde_json::from_str(include_str!("../data/mayhem.json")).expect("bundled augment data") }

/// The current Mayhem augments by name, rarity and picture. This list has no descriptions.
pub fn read_augments(v: &Value) -> Vec<Augment> {
    v.as_array().into_iter().flatten().filter_map(|a| {
        let (id, name) = (a["id"].as_i64().filter(|i| (2000..4000).contains(i) || (7000..8000).contains(i))?, a["nameTRA"].as_str()?.trim());
        let rarity = a["rarity"].as_str()?.trim_start_matches('k').to_lowercase();
        (!name.is_empty() && matches!(rarity.as_str(), "silver" | "gold" | "prismatic")).then(|| Augment { id, name: name.into(), rarity,
            icon: a["augmentSmallIconPath"].as_str().unwrap_or("").to_lowercase().trim_start_matches("/lol-game-data/assets/").into(), ..Default::default() })
    }).collect()
}

impl Statics {
    /// Whether an item has the same name as this augment.
    pub fn sold(&self, augment: i64) -> bool { self.augments.iter().find(|a| a.id == augment).is_some_and(|a| self.items.values().any(|i| i.name.eq_ignore_ascii_case(&a.name))) }
    /// The game data in the database, when all of it is there.
    pub fn kept() -> Option<Self> { store().get::<Self>(KIND, "").filter(Self::complete).map(Self::finish) }
    /// The newest there is. With data there already, a slow network must not hold this up for long.
    pub async fn load() -> Result<Self, String> {
        let old = Self::kept();
        let new = Self::newer(old.as_ref());
        let new = if old.is_some() { tokio::time::timeout(Duration::from_secs(6), new).await.unwrap_or(Err("offline".into())) } else { new.await };
        match new { Ok(Some(s)) => Ok(s), Ok(None) => old.ok_or("offline".into()), Err(e) => old.ok_or(e) }
    }
    /// Asks whether there is something newer than `old`, which costs a few KB, and only then fetches and keeps it. None when there is not.
    pub async fn newer(old: Option<&Self>) -> Result<Option<Self>, String> {
        let http = reqwest::Client::builder().https_only(true).timeout(Duration::from_secs(30)).build().unwrap();
        let get = |url: String| { let http = http.clone(); async move {
            http.get(url).send().await.map_err(|e| e.to_string())?.json::<Value>().await.map_err(|e| e.to_string()) } };
        let v = get("https://ddragon.leagueoflegends.com/api/versions.json".into()).await?;
        let version = v[0].as_str().filter(|v| patch_of(v).is_some()).ok_or("no version")?;
        let same = old.filter(|o| o.version == version);
        let mut s = match same {
            Some(o) => o.clone(),
            None => {
                let base = format!("https://ddragon.leagueoflegends.com/cdn/{version}/data/en_US");
                // On patch day one file can be missing for a while. Then last patch's data stays.
                let (c, i, r) = tokio::try_join!(get(format!("{base}/championFull.json")), get(format!("{base}/item.json")), get(format!("{base}/runesReforged.json")))?;
                let (fresh, cards) = old.map(|o| (o.fresh.clone(), o.cards.clone())).unwrap_or_default();
                Statics { version: version.into(), champs: parse_champs(&c), items: parse_items(&i), runes: parse_runes(&r), fresh, cards, ..Default::default() }
            }
        };
        // An answer in a shape we do not know must not be kept for the whole patch.
        if !s.complete() { return Err("incomplete".into()); }
        // The cards come from somewhere else, hours before or after the rest. Nice to have: without them, Peel still knows the ones it was built with.
        let site = "https://raw.communitydragon.org/latest";
        let cards = get(format!("{site}/content-metadata.json")).await.ok().and_then(|v| v["version"].as_str().map(String::from)).filter(|v| *v != s.cards);
        let list = match &cards { Some(_) => get(format!("{site}/plugins/rcp-be-lol-game-data/global/default/v1/cherry-augments.json")).await.map(|v| read_augments(&v)).unwrap_or_default(), None => vec![] };
        if let (Some(v), false) = (cards, list.is_empty()) { (s.cards, s.fresh) = (v, list); } else if same.is_some() { return Ok(None); }
        store().put(KIND, "", &s);
        Ok(Some(s.finish()))
    }
    pub fn complete(&self) -> bool { !self.champs.is_empty() && !self.items.is_empty() && !self.runes.is_empty() }
    fn finish(mut self) -> Self {
        self.augments = augments();
        for a in &self.fresh { if !self.augments.iter().any(|b| b.id == a.id) { self.augments.push(a.clone()); } }
        self
    }
    pub fn champ_by_key(&self, key: &str) -> Option<&Champ> { self.champs.values().find(|c| c.key.eq_ignore_ascii_case(key)) }
}
