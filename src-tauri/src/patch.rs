//! Riot's patch notes from the League website, taken apart into plain pieces. No HTML from the site ever reaches the window.
use crate::{opgg::HALF_DAY, statics::{now_ms, patch_of}, store::store};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::{collections::HashSet, time::Duration};

const SITE: &str = "https://www.leagueoflegends.com/en-us/news";
/// Only pictures from Riot's own two hosts are shown.
const PICTURES: [&str; 2] = ["https://ddragon.leagueoflegends.com/", "https://cmsassets.rgpub.io/"];

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Card { /** the last part of its address */ pub id: String, /** "26.24" */ pub name: String, pub date: String }
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "lowercase")]
pub enum Block { /** Riot's reason */ Why { text: String }, /** a heading over several things */ Group { text: String }, /** one ability, item or augment */ Head { text: String, icon: String },
    /** `before` is empty when only the new state is told */ Change { tag: String, what: String, before: String, after: String }, Text { text: String }, Picture { url: String, text: String } }
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Part { pub name: String, pub icon: String, pub blocks: Vec<Block> }
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Section { pub name: String, pub parts: Vec<Part> }
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Notes { pub id: String, pub name: String, pub date: String, pub intro: String, pub sections: Vec<Section> }

pub fn is_id(id: &str) -> bool { !id.is_empty() && id.len() < 100 && id.bytes().all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-') }
pub fn address(id: &str) -> String { format!("{SITE}/game-updates/{id}/") }

/// The site puts everything a page shows into one JSON block.
fn page(html: &str) -> Option<Value> {
    let t = &html[html.find("id=\"__NEXT_DATA__\"")?..];
    let t = &t[t.find('>')? + 1..];
    let mut v: Value = serde_json::from_str(&t[..t.find("</script>")?]).ok()?;
    v.pointer_mut("/props/pageProps/page").map(Value::take)
}
/// "League of Legends Patch 26.24 Notes" is just 26.24.
fn number(title: &str) -> Option<String> { title.split_whitespace().find(|w| w.contains('.') && w.starts_with(|c: char| c.is_ascii_digit())).map(String::from) }
fn day(v: &Value) -> String { v.as_str().unwrap_or("").chars().take(10).collect() }

pub fn read_list(html: &str) -> Vec<Card> {
    let Some(p) = page(html) else { return vec![] };
    let mut seen = HashSet::new();
    p["blades"].as_array().into_iter().flatten().flat_map(|b| b["items"].as_array().into_iter().flatten()).filter_map(|i| {
        let id = i["action"]["payload"]["url"].as_str()?.trim_end_matches('/').strip_prefix("/en-us/news/game-updates/")?.to_string();
        is_id(&id).then_some(Card { id, name: number(i["title"].as_str()?)?, date: day(&i["publishedAt"]) })
    }).filter(|c| !c.date.is_empty() && seen.insert(c.id.clone())).take(40).collect()
}
pub fn read_notes(id: &str, html: &str) -> Option<Notes> {
    let p = page(html)?;
    let of = |k: &str| p["blades"].as_array().into_iter().flatten().find(|b| b["type"] == k).cloned().unwrap_or_default();
    let head = of("articleMasthead");
    let (intro, sections) = read_body(of("patchNotesRichText")["richText"]["body"].as_str()?);
    if sections.is_empty() { return None; }
    Some(Notes { id: id.into(), name: number(head["title"].as_str().unwrap_or("")).unwrap_or_default(), date: day(&head["publishDate"]), intro, sections })
}

const LATE: &str = "Couldn’t load the patch notes. Check your internet connection and try again.";
/// With an old copy at hand, a slow network must not hold it up for long.
async fn load(url: &str, old: bool) -> Result<String, String> {
    let http = reqwest::Client::builder().https_only(true).timeout(Duration::from_secs(if old { 5 } else { 15 })).build().unwrap();
    let r = http.get(url).send().await.map_err(|_| LATE)?;
    if !r.status().is_success() { return Err(LATE.into()); }
    r.text().await.map_err(|_| LATE.into())
}

pub const KIND: &str = "notes-1";
/// The list, and in rows of their own the notes you have read, kept so they open at once and without a connection. What can't be read is simply fetched again.
/// Raise the number when `read_body` changes, or old articles stay as they were read before.
#[derive(Default, Serialize, Deserialize)]
struct Shelf { at: i64, list: Vec<Card> }
fn shelf() -> Shelf { store().get(KIND, "").unwrap_or_default() }
/// Riot still edits the newest notes. `newest` marks a copy that was made while they were the newest, so it is fetched again later, even after the next patch.
#[derive(Clone, Serialize, Deserialize)]
struct Read { at: i64, newest: bool, notes: Notes }
fn young(at: i64, ms: i64) -> bool { (0..ms).contains(&(now_ms() - at)) }

pub async fn list() -> Result<Vec<Card>, String> { list_for(None).await }
/// The list changes once a patch, so it is asked for twice a day at most. When the game is on a patch it doesn't have yet, once an hour.
pub async fn list_for(game: Option<(u32, u32)>) -> Result<Vec<Card>, String> {
    let Shelf { at, list: old } = shelf();
    // The game calls patch 26.24 "16.24".
    let behind = game.zip(old.first().and_then(|c| patch_of(&c.name))).is_some_and(|(g, n)| n < (g.0 + 10, g.1));
    if !old.is_empty() && young(at, if behind { HALF_DAY / 12 } else { HALF_DAY }) { return Ok(old); }
    match load(&format!("{SITE}/tags/patch-notes/"), !old.is_empty()).await.map(|t| read_list(&t)) {
        Ok(l) if !l.is_empty() => { store().put(KIND, "", &Shelf { at: now_ms(), list: l.clone() }); store().keep_only(KIND, |id| l.iter().any(|c| c.id == id)); Ok(l) }
        // Yesterday's list beats none.
        other => if old.is_empty() { Err(other.err().unwrap_or(LATE.into())) } else { Ok(old) },
    }
}
pub async fn notes(id: &str) -> Result<Notes, String> {
    if !is_id(id) { return Err(LATE.into()); }
    let old = store().get::<Read>(KIND, id);
    if let Some(r) = old.as_ref().filter(|r| !r.newest || young(r.at, HALF_DAY)) { return Ok(r.notes.clone()); }
    match load(&address(id), old.is_some()).await.and_then(|t| read_notes(id, &t).ok_or("Peel can’t read these notes. You can still open them on Riot’s site.".into())) {
        Ok(n) => { store().put(KIND, id, &Read { at: now_ms(), newest: shelf().list.first().is_none_or(|c| c.id == id), notes: n.clone() }); Ok(n) }
        Err(e) => old.map(|r| r.notes).ok_or(e),
    }
}

/// The few named characters the site uses. Anything else is left as it came.
fn letters(t: &str) -> String {
    let mut out = String::with_capacity(t.len());
    let mut rest = t;
    while let Some(i) = rest.find('&') {
        out.push_str(&rest[..i]);
        rest = &rest[i..];
        let end = rest.find(';').filter(|e| *e < 10);
        let ch = end.and_then(|e| Some(match &rest[1..e] {
            "nbsp" => ' ', "amp" => '&', "lt" => '<', "gt" => '>', "quot" => '"', "apos" => '\'', "rArr" => '⇒', "rarr" => '→', "rsquo" => '’', "lsquo" => '‘', "ldquo" => '“', "rdquo" => '”',
            "ndash" => '–', "mdash" => '—', "hellip" => '…', "times" => '×', "eacute" => 'é', "bull" => '•', "deg" => '°',
            n => char::from_u32(n.strip_prefix("#x").map(|h| u32::from_str_radix(h, 16)).or_else(|| n.strip_prefix('#').map(str::parse))?.ok()?)?,
        }));
        match (ch, end) { (Some(c), Some(e)) => { out.push(c); rest = &rest[e + 1..]; } _ => { out.push('&'); rest = &rest[1..]; } }
    }
    out + rest
}
/// Single spaces, and at most one empty line. The site's own line breaks mean nothing; `\u{1}` stands for a real one.
fn tidy(t: &str) -> String {
    let lines: Vec<String> = letters(t).split('\u{1}').map(|l| l.split_whitespace().collect::<Vec<_>>().join(" ")).collect();
    let mut out = String::new();
    for l in lines { if !l.is_empty() || !out.is_empty() && !out.ends_with("\n\n") { out += &l; out.push('\n'); } }
    out.trim().into()
}
/// "ARAM: MAYHEM" shouts, "Aram: mayhem" does not. Real names with small letters stay as they are.
fn calm(t: &str) -> String { let l = t.to_lowercase(); l.chars().take(1).flat_map(char::to_uppercase).chain(l.chars().skip(1)).collect() }
fn attr<'a>(tag: &'a str, k: &str) -> &'a str {
    [('"', format!("{k}=\"")), ('\'', format!("{k}='"))].iter().find_map(|(q, s)| tag.split_once(s.as_str()).map(|x| x.1.split(*q).next().unwrap_or(""))).unwrap_or("")
}
/// Riot sends small pictures through a resizer. The original is on Data Dragon, which the window already uses.
fn picture(src: &str) -> Option<String> {
    let u = letters(src.split_once("image?f=").map_or(src, |x| x.1));
    PICTURES.iter().any(|h| u.starts_with(h)).then_some(u)
}

/// `bold` is how much of the start was set in bold: the name of what changes. Bold further on is only emphasis.
fn change(tag: String, text: &str, bold: usize) -> Block {
    let name = tidy(&text[..bold]);
    let rest = tidy(&text[bold..]);
    let (what, rest) = match rest.strip_prefix(':') { Some(r) if !name.is_empty() => (name, r.trim().to_string()), _ if name.ends_with(':') => (name.trim_end_matches(':').into(), rest), _ => (String::new(), tidy(text)) };
    let (before, after) = rest.split_once(['⇒', '→']).map(|(a, b)| (a.trim().to_string(), b.trim().to_string())).unwrap_or((String::new(), rest));
    Block::Change { tag, what, before, after }
}

#[derive(Default)]
struct Reader { intro: String, out: Vec<Section>, open: bool, icon: String }
impl Reader {
    fn part(&mut self) -> Option<&mut Part> {
        let s = self.out.last_mut()?;
        if !self.open || s.parts.is_empty() { s.parts.push(Part::default()); self.open = true; }
        s.parts.last_mut()
    }
    fn put(&mut self, b: Block) { if let Some(p) = self.part() { p.blocks.push(b); } }
    fn text(&mut self, t: String) {
        if t.is_empty() { return; }
        // Some headings go on after their own end: "Q - Cunning Sweep</h4>/Sundering Slam".
        if t.starts_with('/') { if let Some(Block::Head { text, .. }) = self.part().and_then(|p| p.blocks.last_mut()) { *text += &t; return; } }
        self.put(Block::Text { text: t });
    }
}

/// Walks through the article once. Every tag it does not know only separates words.
pub fn read_body(html: &str) -> (String, Vec<Section>) {
    let mut r = Reader::default();
    let (mut buf, mut tag, mut bold) = (String::new(), String::new(), None::<usize>);
    let (mut quote, mut list, mut head, mut skip, mut in_tag) = (false, 0usize, String::new(), "", false);
    let mut rest = html;
    while !rest.is_empty() {
        let Some(i) = rest.find('<') else { buf += rest; break };
        if skip.is_empty() { if in_tag { tag += &rest[..i]; } else { buf += &rest[..i]; } }
        let Some(e) = rest[i..].find('>') else { break };
        let t = &rest[i + 1..i + e];
        rest = &rest[i + e + 1..];
        let end = t.starts_with('/');
        let name = t.trim_start_matches('/').split(|c: char| c.is_whitespace() || c == '/').next().unwrap_or("").to_lowercase();
        if !skip.is_empty() { if end && name == skip { skip = ""; } continue; }
        let class = attr(t, "class");
        match (name.as_str(), end) {
            ("script", false) => skip = "script", ("style", false) => skip = "style",
            // Portraits and names of the people who wrote it.
            ("div", false) if class.contains("context-designers") => skip = "div",
            ("div", false) => { let x = tidy(&std::mem::take(&mut buf)); r.text(x); if class.contains("content-border") { r.open = false; r.icon.clear(); } }
            ("blockquote", false) => { let x = tidy(&std::mem::take(&mut buf)); r.text(x); quote = true; }
            ("blockquote", true) => {
                quote = false;
                let x = tidy(&std::mem::take(&mut buf));
                if x.is_empty() {} else if r.out.is_empty() { if !r.intro.is_empty() { r.intro += "\n\n"; } r.intro += &x; } else { r.put(Block::Why { text: x }); }
            }
            ("h2" | "h3" | "h4", false) => { let x = tidy(&std::mem::take(&mut buf)); r.text(x); head = class.into(); }
            ("h2", true) => { let x = tidy(&std::mem::take(&mut buf)); if !x.is_empty() { r.out.push(Section { name: x, parts: vec![] }); r.open = false; r.icon.clear(); } }
            ("h3" | "h4", true) => {
                let x = tidy(&std::mem::take(&mut buf));
                let icon = std::mem::take(&mut r.icon);
                if x.is_empty() { continue; }
                if head.contains("skin-title") { if let Some(Block::Picture { text, .. }) = r.part().and_then(|p| p.blocks.last_mut()).filter(|b| matches!(b, Block::Picture { text, .. } if text.is_empty())) { *text = x; } continue; }
                if name == "h3" { if r.part().is_some_and(|p| !p.name.is_empty() || !p.blocks.is_empty()) { r.open = false; } if let Some(p) = r.part() { p.name = x; p.icon = icon; } }
                else if x.chars().filter(|c| c.is_alphabetic()).count() > 4 && !x.chars().any(char::is_lowercase) { r.put(Block::Group { text: calm(&x) }); }
                else { r.put(Block::Head { text: x, icon }); }
            }
            ("li", _) | ("ul" | "ol", false) => {
                let x = std::mem::take(&mut buf);
                // A heading or box inside the line has emptied the text, and then the bold part is gone too.
                let (g, b) = (calm(&tidy(&std::mem::take(&mut tag))), bold.take().filter(|b| x.is_char_boundary(*b)).unwrap_or(0));
                if list > 0 { if !tidy(&x).is_empty() { r.put(change(g, &x, b)); } } else { r.text(tidy(&x)); }
                if name == "li" { if end { list = list.saturating_sub(1); } else { list += 1; } }
            }
            // The first bold words of a line name what changes.
            ("strong" | "b", true) if bold.is_none() && !in_tag => bold = Some(buf.len()),
            ("strong" | "b", false) if bold.is_none() && !tidy(&buf).is_empty() => bold = Some(0),
            ("span", false) if attr(t, "style").contains("background-color") && list > 0 => in_tag = true,
            ("span", true) => in_tag = false,
            ("img", false) => if let Some(url) = picture(attr(t, "src")) {
                if url.contains("/img/") || !class.is_empty() || url.contains("512x512") { r.icon = url; } else { r.put(Block::Picture { url, text: String::new() }); }
            },
            ("br", _) => buf.push('\u{1}'),
            ("p", true) if quote => buf += "\u{1}\u{1}",
            ("p" | "tr", true) if list == 0 => { let x = tidy(&std::mem::take(&mut buf)); r.text(x); }
            _ => {}
        }
    }
    let x = tidy(&buf);
    r.text(x);
    for s in &mut r.out { s.parts.retain(|p| !p.blocks.is_empty()); }
    r.out.retain(|s| !s.parts.is_empty());
    (r.intro, r.out)
}
