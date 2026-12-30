//! Everything Peel keeps, in one SQLite file: settings, your games, and what was fetched from others. The parts that keep something use this and never touch the file themselves.
use crate::{damage, mine::{self, Book, Me, Past}, opgg, patch, pro, report::{self, Report}, statics::{self, data_dir, now_ms}};
use rusqlite::{Connection, ErrorCode, OptionalExtension, Transaction, TransactionBehavior::Immediate, params};
use serde::{Serialize, de::{DeserializeOwned, IgnoredAny}};
use serde_json::Value;
use std::{fs, path::{Path, PathBuf}, sync::{LazyLock, Mutex, MutexGuard}, time::Duration};

pub const FILE: &str = "peel.db";
/// The JSON files from before the database that can't be fetched again go here, and to folders with a number when there are more. Peel only reads them when the database is lost.
pub const OLD: &str = "before-database";
pub const SETTINGS: &str = "settings";
/// Copies of your own item sets, by account.
pub const SETS: &str = "item-sets";
/// What you changed yourself in the champion select you are in.
pub const DRAFT: &str = "draft";
const DAY: i64 = 86_400_000;

/// Raise this when the tables change, and teach `upgrade` the way there. A database with a higher number is left alone: a newer Peel made it.
const VERSION: i64 = 5;
/// `keep` holds small things by kind and id, each as JSON. `accounts` has everyone who signed in here, and `at` is when that was last. `games` has a row for every game of an account:
/// the line in your list, and the whole game once it was read. `pictures` are only those Peel compares the screen with, as the windows keep their own.
/// No CHECK on the JSON: looking the file over at the start would then call all of it damaged for one bad row.
const TABLES: &str = "CREATE TABLE IF NOT EXISTS keep (kind TEXT NOT NULL, id TEXT NOT NULL, value TEXT NOT NULL, PRIMARY KEY (kind, id));
    CREATE TABLE IF NOT EXISTS accounts (id TEXT PRIMARY KEY, at INTEGER NOT NULL, whole INTEGER NOT NULL, rank TEXT NOT NULL, points TEXT NOT NULL, name TEXT NOT NULL DEFAULT '', icon INTEGER) STRICT, WITHOUT ROWID;
    CREATE TABLE IF NOT EXISTS games (account TEXT NOT NULL REFERENCES accounts, id INTEGER NOT NULL, at INTEGER NOT NULL, made INTEGER NOT NULL DEFAULT 0, past TEXT NOT NULL, seen TEXT, report TEXT, PRIMARY KEY (account, id)) STRICT;
    CREATE INDEX IF NOT EXISTS newest ON games (account, at DESC);
    CREATE TABLE IF NOT EXISTS pictures (id TEXT PRIMARY KEY, at INTEGER NOT NULL, bytes BLOB NOT NULL) STRICT;";
/// Version 1 had the accounts as JSON in `keep`, and nothing that tied a game to one. These run before and after `TABLES`.
const FROM_1: [&str; 2] = ["ALTER TABLE games RENAME TO games_1; DROP INDEX newest;",
    "INSERT INTO accounts (id, at, whole, rank, points) SELECT id, id IS (SELECT value ->> '$' FROM keep WHERE kind = 'last-account' AND json_valid(value)), ifnull(value ->> 'whole', 0), ifnull(value ->> 'rank', ''), ifnull(value -> 'points', '{}') FROM keep WHERE kind = 'account' AND json_valid(value);
    INSERT OR IGNORE INTO accounts (id, at, whole, rank, points) SELECT DISTINCT account, 0, 0, '', '{}' FROM games_1;
    INSERT INTO games SELECT account, id, at, made, past, seen, report FROM games_1;
    DROP TABLE games_1;
    DELETE FROM keep WHERE kind IN ('account', 'last-account');"];
/// Version 2 didn't keep what an account is called. Its games know, as everyone's name is saved with them, only without what comes after the #.
const NAMES: &str = "UPDATE accounts SET name = ifnull((SELECT p.value ->> 'name' FROM games g, json_each(CASE WHEN json_valid(g.report) THEN g.report ELSE '{}' END, '$.players') p
    WHERE g.account = accounts.id AND p.value ->> 'me' AND p.value ->> 'name' <> '' ORDER BY g.at DESC LIMIT 1), '')";

/// `real` is false when there is only memory to write to.
pub struct Store { db: Mutex<Connection>, real: bool }
static ONE: LazyLock<Store> = LazyLock::new(|| {
    let dir = data_dir();
    // A folder that was chosen for a test has nothing to do with the player's own. When the old file can't be moved just now, an empty new one would hide your games for good.
    if statics::chosen_dir().is_none() && !move_in(&dir.with_file_name("gg.riftwise.app"), &dir) { return Store { db: Mutex::new(memory()), real: false }; }
    Store::open(&dir)
});
pub fn store() -> &'static Store { &ONE }

/// The app was called Riftwise until 26 December 2026. This moves everything it kept to where Peel looks. The database goes last, because as long as it is in the old place there is still something to do.
/// False when it couldn't be moved, such as when another program holds it. Then the next start tries again.
pub fn move_in(old: &Path, new: &Path) -> bool {
    let (was, now) = (old.join("riftwise.db"), new.join(FILE));
    if now.exists() || !was.exists() { return true; }
    // Opening it once lets SQLite finish what it was in the middle of, so nothing beside the file is needed any more.
    let _ = Connection::open(&was).and_then(|db| db.query_row("SELECT count(*) FROM sqlite_schema", [], |_| Ok(())));
    for f in names(old).iter().filter(|f| *f != "riftwise.db") { let _ = fs::rename(old.join(f), new.join(f.replacen("riftwise.", "peel.", 1))); }
    for d in olds(old) { let _ = fs::rename(&d, new.join(d.file_name().unwrap())); }
    // The old program may only just have closed, and a virus scanner can hold a file for a moment.
    let done = (0..10).any(|n| { if n > 0 { std::thread::sleep(Duration::from_millis(300)); } fs::rename(&was, &now).is_ok() });
    // Only when it is empty.
    let _ = fs::remove_dir(old);
    done
}

/// Opens the file, looks it over and only then changes anything. The error says whether it is damaged, and not just in use, out of reach or from a newer Peel.
fn ready(file: &Path) -> Result<Connection, bool> {
    let open = || -> rusqlite::Result<Result<Connection, bool>> {
        let mut db = Connection::open(file)?;
        db.busy_timeout(Duration::from_secs(5))?;
        db.pragma_update(None, "foreign_keys", true)?;
        if db.query_row("PRAGMA quick_check(1)", [], |r| r.get::<_, String>(0))? != "ok" { return Ok(Err(true)); }
        if version(&db)? > VERSION { return Ok(Err(false)); }
        upgrade(&mut db)?;
        Ok(Ok(db))
    };
    open().unwrap_or_else(|e| Err(matches!(e.sqlite_error_code(), Some(ErrorCode::NotADatabase | ErrorCode::DatabaseCorrupt))))
}
fn version(db: &Connection) -> rusqlite::Result<i64> { db.query_row("PRAGMA user_version", [], |r| r.get(0)) }
/// Goes by the tables and not by the number: a first start that was cut short has the old ones and still says 0. In one go, so being cut short changes nothing.
fn upgrade(db: &mut Connection) -> rusqlite::Result<()> {
    let t = db.transaction_with_behavior(Immediate)?;
    let has = |name: &str| t.query_row("SELECT EXISTS (SELECT 1 FROM sqlite_schema WHERE type = 'table' AND name = ?1)", [name], |r| r.get::<_, bool>(0));
    let old = has("games")? && !has("accounts")?;
    let there = has("accounts")?;
    let lacks = |column: &str| t.query_row("SELECT NOT EXISTS (SELECT 1 FROM pragma_table_info('accounts') WHERE name = ?1)", [column], |r| r.get::<_, bool>(0)).map(|no| there && no);
    // Version 3 brought the names, and version 4 the pictures. Those only League knows.
    let (nameless, faceless) = (lacks("name")?, lacks("icon")?);
    if old { t.execute_batch(FROM_1[0])?; }
    if nameless { t.execute_batch("ALTER TABLE accounts ADD COLUMN name TEXT NOT NULL DEFAULT ''")?; }
    if faceless { t.execute_batch("ALTER TABLE accounts ADD COLUMN icon INTEGER")?; }
    t.execute_batch(TABLES)?;
    if old { t.execute_batch(FROM_1[1])?; }
    // Signing in brings the name too, so nothing depends on this.
    if old || nameless { let _ = t.execute(NAMES, []); }
    // Until version 5 an account counted as read to the end after twenty games, so League is asked once more.
    if version(&t)? < 5 { t.execute("UPDATE accounts SET whole = 0", [])?; }
    // 0 stays 0 until the JSON files are in.
    if version(&t)? > 0 { t.pragma_update(None, "user_version", VERSION)?; }
    t.commit()
}
fn memory() -> Connection { let mut db = Connection::open_in_memory().expect("memory"); upgrade(&mut db).expect("tables"); db }
/// A damaged file is kept under another name, as someone might still get more out of it. Gives that name.
fn set_aside(file: &Path) -> Option<PathBuf> {
    let to = (1..).map(|n| file.with_extension(if n == 1 { "damaged.db".into() } else { format!("damaged-{n}.db") })).find(|f| !f.exists()).unwrap();
    // What SQLite was in the middle of belongs to the damaged file, not to the new one.
    let journal = |f: &Path| PathBuf::from(format!("{}-journal", f.display()));
    let _ = fs::rename(journal(file), journal(&to));
    fs::rename(file, &to).ok()?;
    Some(to)
}
/// Gets out of a damaged file what can't be fetched again: your games, accounts, settings and item sets. Row by row, as one torn page would stop anything bigger.
fn salvage(from: &Path, db: &mut Connection) -> rusqlite::Result<()> {
    let bad = Connection::open(from)?;
    // Each way of reading stops at the first bad page it meets, so come from both ends, by the index and by the table.
    let ids = |table: &str, a: &str, b: &str| {
        let mut out: Vec<(String, rusqlite::types::Value)> = vec![];
        for how in [format!("INDEXED BY sqlite_autoindex_{table}_1 ORDER BY {a}, {b}"), format!("INDEXED BY sqlite_autoindex_{table}_1 ORDER BY {a} DESC, {b} DESC"), "NOT INDEXED ORDER BY rowid".into(), "NOT INDEXED ORDER BY rowid DESC".into()] {
            let Ok(mut q) = bad.prepare(&format!("SELECT {a}, {b} FROM {table} {how}")) else { continue };
            if let Ok(rows) = q.query_map([], |r| Ok((r.get::<_, String>(0)?, r.get::<_, rusqlite::types::Value>(1)?))) { for r in rows.flatten() { out.push(r); } }
        }
        out
    };
    let fine = |t: &str| serde_json::from_str::<IgnoredAny>(t).is_ok();
    let t = db.transaction_with_behavior(Immediate)?;
    for (kind, id) in ids("keep", "kind", "id") {
        if ![SETTINGS, SETS].contains(&kind.as_str()) { continue; }
        if let Ok(v) = bad.query_row("SELECT value FROM keep WHERE kind = ?1 AND id = ?2", params![kind, id], |r| r.get::<_, String>(0)) { if fine(&v) { t.execute("INSERT OR IGNORE INTO keep VALUES (?1, ?2, ?3)", params![kind, id, v])?; } }
    }
    // The file can be from before accounts had a picture, or a name. Some games may be lost, so none of them counts as read to the end.
    if let Some(mut q) = ["name, icon", "name, NULL", "'', NULL"].iter().find_map(|new| bad.prepare(&format!("SELECT id, at, rank, points, {new} FROM accounts")).ok()) {
        let rows = q.query_map([], |r| Ok((r.get::<_, String>(0)?, r.get::<_, i64>(1)?, r.get::<_, String>(2)?, r.get::<_, String>(3)?, r.get::<_, String>(4)?, r.get::<_, Option<i64>>(5)?)))?;
        for a in rows.flatten().filter(|a| fine(&a.3)) { t.execute("INSERT OR IGNORE INTO accounts VALUES (?1, ?2, 0, ?3, ?4, ?5, ?6)", params![a.0, a.1, a.2, a.3, a.4, a.5])?; }
    }
    if let Ok(mut one) = bad.prepare("SELECT at, made, past, seen, report FROM games WHERE account = ?1 AND id = ?2") {
        for (account, id) in ids("games", "account", "id") {
            let Ok((at, made, past, seen, report)) = one.query_row(params![account, id], |r| Ok((r.get::<_, i64>(0)?, r.get::<_, i64>(1)?, r.get::<_, String>(2)?, r.get::<_, Option<String>>(3)?, r.get::<_, Option<String>>(4)?))) else { continue };
            if !fine(&past) { continue; }
            // A whole game that is torn can be read again as long as League has it.
            let report = report.filter(|r| fine(r));
            t.execute("INSERT OR IGNORE INTO accounts VALUES (?1, ?2, 0, '', '{}', '', NULL)", params![account, at])?;
            t.execute("INSERT OR IGNORE INTO games VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)", params![account, id, at, if report.is_some() { made } else { 0 }, past, seen.filter(|s| fine(s)), report])?;
        }
    }
    t.commit()
}
fn json<T: Serialize + ?Sized>(v: &T) -> String { serde_json::to_string(v).unwrap() }
fn write(t: &Transaction, kind: &str, id: &str, value: &str) -> rusqlite::Result<usize> { t.execute("INSERT INTO keep VALUES (?1, ?2, ?3) ON CONFLICT DO UPDATE SET value = excluded.value WHERE value <> excluded.value", [kind, id, value]) }

impl Store {
    /// Without a file that works, everything is kept in memory until Peel closes, and the file is left alone. Then nothing counts as saved.
    pub fn open(dir: &Path) -> Self {
        let file = dir.join(FILE);
        let db = ready(&file).or_else(|damaged| {
            let from = if damaged { set_aside(&file) } else { None }.ok_or(false)?;
            let mut db = ready(&file)?;
            let _ = salvage(&from, &mut db);
            Ok::<_, bool>(db)
        });
        let real = db.is_ok();
        let mut db = db.unwrap_or_else(|_| memory());
        let first = version(&db) == Ok(0);
        // Also when an older Peel ran in between and wrote its files again: games that are only in there come along.
        if first || names(dir).iter().any(|f| own(f)) {
            // Another program can hold a file for a moment, such as a virus scanner.
            let done = (0..5).any(|n| { if n > 0 { std::thread::sleep(Duration::from_millis(200)); } import(&mut db, dir, first).is_some() });
            // Starting with an empty database would save new settings, and those would beat your old ones at the next start.
            if !done && first { return Self { db: Mutex::new(memory()), real: false }; }
            if !done { return Self { db: Mutex::new(db), real }; }
        }
        if real { tidy(&db, dir); }
        Self { db: Mutex::new(db), real }
    }
    fn db(&self) -> MutexGuard<'_, Connection> { self.db.lock().unwrap_or_else(|e| e.into_inner()) }
    /// All of it or nothing, also when the power goes. False when it is not in the file. It asks for its turn to write at once, or two that read first could never both go on.
    fn change(&self, f: impl FnOnce(&Transaction) -> rusqlite::Result<()>) -> bool { let mut db = self.db(); db.transaction_with_behavior(Immediate).and_then(|t| { f(&t)?; t.commit() }).is_ok() && self.real }

    /// None when it isn't there, or is in a shape this version doesn't know.
    pub fn get<T: DeserializeOwned>(&self, kind: &str, id: &str) -> Option<T> {
        let text: String = self.db().query_row("SELECT value FROM keep WHERE kind = ?1 AND id = ?2", [kind, id], |r| r.get(0)).optional().ok()??;
        serde_json::from_str(&text).ok()
    }
    pub fn all<T: DeserializeOwned>(&self, kind: &str) -> Vec<(String, T)> {
        let db = self.db();
        let Ok(mut q) = db.prepare("SELECT id, value FROM keep WHERE kind = ?1") else { return vec![] };
        let Ok(rows) = q.query_map([kind], |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?))) else { return vec![] };
        rows.flatten().filter_map(|(id, t)| Some((id, serde_json::from_str(&t).ok()?))).collect()
    }
    pub fn put<T: Serialize + ?Sized>(&self, kind: &str, id: &str, value: &T) -> bool { let text = json(value); self.change(|t| write(t, kind, id, &text).map(|_| ())) }
    /// Several at once. With `only`, everything else of this kind goes.
    pub fn put_all(&self, kind: &str, rows: &[(String, String)], only: bool) -> bool {
        self.change(|t| { if only { t.execute("DELETE FROM keep WHERE kind = ?1", [kind])?; } for (id, value) in rows { write(t, kind, id, value)?; } Ok(()) })
    }
    /// Forgets the others of this kind. The row without a name always stays.
    pub fn keep_only(&self, kind: &str, wanted: impl Fn(&str) -> bool) {
        self.change(|t| {
            let ids: Vec<String> = t.prepare("SELECT id FROM keep WHERE kind = ?1 AND id <> ''")?.query_map([kind], |r| r.get(0))?.flatten().collect();
            for id in ids.iter().filter(|id| !wanted(id)) { t.execute("DELETE FROM keep WHERE kind = ?1 AND id = ?2", [kind, id])?; }
            Ok(())
        });
    }

    /// A picture that was fetched before, and when.
    pub fn picture(&self, id: &str) -> Option<(i64, Vec<u8>)> { self.db().query_row("SELECT at, bytes FROM pictures WHERE id = ?1", [id], |r| Ok((r.get(0)?, r.get(1)?))).optional().ok()? }
    pub fn put_picture(&self, id: &str, at: i64, bytes: &[u8]) -> bool { self.change(|t| t.execute("INSERT INTO pictures VALUES (?1, ?2, ?3) ON CONFLICT DO UPDATE SET at = excluded.at, bytes = excluded.bytes", params![id, at, bytes]).map(|_| ())) }

    /// Every account with its newest games, up to `most` each. Older ones stay in the file.
    pub fn book(&self, most: usize) -> Book {
        let (mut b, db) = (Book::default(), self.db());
        let mut accounts: Vec<(String, Me)> = vec![];
        if let Ok(mut q) = db.prepare("SELECT id, whole, rank, points, name, icon FROM accounts ORDER BY at DESC") {
            if let Ok(rows) = q.query_map([], |r| Ok((r.get(0)?, Me { whole: r.get(1)?, rank: r.get(2)?, points: serde_json::from_str(&r.get::<_, String>(3)?).unwrap_or_default(), name: r.get(4)?, icon: r.get(5)?, games: vec![] }))) { accounts.extend(rows.flatten()); }
        }
        b.last = accounts.first().map(|a| a.0.clone()).unwrap_or_default();
        for (id, mut me) in accounts {
            if let Ok(mut q) = db.prepare("SELECT past, seen FROM games WHERE account = ?1 ORDER BY at DESC LIMIT ?2") {
                if let Ok(rows) = q.query_map(params![id, most as i64], |r| Ok((r.get::<_, String>(0)?, r.get::<_, Option<String>>(1)?))) {
                    me.games = rows.flatten().filter_map(|(past, seen)| Some(Past { seen: seen.and_then(|s| serde_json::from_str(&s).ok()), ..serde_json::from_str(&past).ok()? })).collect();
                }
            }
            b.all.insert(id, me);
        }
        b
    }
    /// The account that is signed in now. League never gives more than `ASK` games, so older ones can't have changed.
    /// All of those are sent and not just the new one: only what changed is really written, and what failed before is made good.
    pub fn put_me(&self, id: &str, me: &Me) -> bool { self.change(|t| put_me(t, id, me, now_ms(), mine::ASK, false)) }
    /// The picture of an account that isn't signed in, so it stays below the one that is.
    pub fn put_icon(&self, id: &str, icon: i64) -> bool { self.change(|t| t.execute("UPDATE accounts SET icon = ?2 WHERE id = ?1", params![id, icon]).map(|_| ())) }
    /// One whole game, as it is shown when you open it. False when it is worth reading again: an older version of Peel read it, or something was missing.
    pub fn report(&self, account: &str, id: i64) -> Option<(Value, bool)> {
        let (text, made): (String, i64) = self.db().query_row("SELECT report, made FROM games WHERE account = ?1 AND id = ?2 AND report IS NOT NULL", params![account, id], |r| Ok((r.get(0)?, r.get(1)?))).optional().ok()??;
        Some((serde_json::from_str(&text).ok()?, made >= report::MADE))
    }
    /// Which `report::MADE` one of your games was read with, 0 when it wasn't read yet.
    pub fn made(&self, account: &str, id: i64) -> i64 { self.db().query_row("SELECT made FROM games WHERE account = ?1 AND id = ?2", params![account, id], |r| r.get(0)).unwrap_or(0) }
    /// Only for a game that is in your list already. `whole` is false when it should be read again later.
    pub fn put_report(&self, account: &str, id: i64, r: &Report, whole: bool) -> bool {
        self.change(|t| t.execute("UPDATE games SET report = ?3, seen = ?4, made = CASE WHEN ?5 THEN ?6 ELSE min(made, ?6 - 1) END WHERE account = ?1 AND id = ?2", params![account, id, json(r), json(&r.seen), whole, report::MADE]).map(|_| ()))
    }
    /// Which of the newest `most` games still have to be read in full, newest first.
    pub fn unread(&self, account: &str, most: usize) -> Vec<i64> {
        let db = self.db();
        let Ok(mut q) = db.prepare("SELECT id FROM (SELECT id, at, made FROM games WHERE account = ?1 ORDER BY at DESC LIMIT ?2) WHERE made < ?3 ORDER BY at DESC") else { return vec![] };
        q.query_map(params![account, most as i64, report::MADE], |r| r.get(0)).map(|r| r.flatten().collect()).unwrap_or_default()
    }
}
/// `old` comes from the files of before, and changes nothing that is there already.
fn put_me(t: &Transaction, id: &str, me: &Me, at: i64, most: usize, old: bool) -> rusqlite::Result<()> {
    let or = |update: &str| if old { "NOTHING".to_string() } else { format!("UPDATE SET {update}") };
    t.execute(&format!("INSERT INTO accounts VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7) ON CONFLICT DO {}", or("at = excluded.at, whole = excluded.whole, rank = excluded.rank, points = excluded.points, name = excluded.name, icon = excluded.icon")), params![id, at, me.whole && !old, me.rank, json(&me.points), me.name, me.icon])?;
    // How you played comes with the whole game, and has its own column. Here it is only filled in, for games from before the database.
    let mut q = t.prepare(&format!("INSERT INTO games (account, id, at, past, seen) VALUES (?1, ?2, ?3, ?4, ?5) ON CONFLICT DO {}", or("at = excluded.at, past = excluded.past WHERE past <> excluded.past")))?;
    for g in me.games.iter().take(most) { q.execute(params![id, g.id, g.at, json(&Past { seen: None, ..g.clone() }), g.seen.as_ref().map(json)])?; }
    Ok(())
}

fn number<'a>(name: &'a str, start: &str) -> Option<&'a str> { name.strip_prefix(start)?.strip_suffix(".json").filter(|n| !n.is_empty() && n.bytes().all(|b| b.is_ascii_digit())) }
fn names(dir: &Path) -> Vec<String> { fs::read_dir(dir).into_iter().flatten().flatten().filter(|f| f.path().is_file()).map(|f| f.file_name().to_string_lossy().into_owned()).collect() }
/// Your own files: these are moved and never deleted.
fn own(name: &str) -> bool { matches!(name, "settings.json" | "games-1.json") || number(name, "item-sets-").is_some() }

/// The folders with your old files, the newest first.
fn olds(dir: &Path) -> Vec<PathBuf> { let mut v: Vec<_> = (1..).map(|n| dir.join(if n == 1 { OLD.into() } else { format!("{OLD}-{n}") })).take_while(|d| d.is_dir()).collect(); v.reverse(); v }

/// Takes over the JSON files that Peel used until 24 December 2026. None when one of them can't be opened just now: then all of it waits for the next start.
/// What is in the database already is newer, so it stands. A file that makes no sense is skipped for an older one that does, and stays in the folder for old ones.
/// Without `first`, the caches are left out: they could be from another patch than what is there.
fn import(db: &mut Connection, dir: &Path, first: bool) -> Option<()> {
    let places: Vec<PathBuf> = [dir.to_path_buf()].into_iter().chain(olds(dir)).collect();
    let read = |name: &str| -> Option<Vec<Value>> {
        let mut all = vec![];
        for d in &places { match fs::read(d.join(name)) { Ok(b) => all.extend(serde_json::from_slice(b.strip_prefix(b"\xef\xbb\xbf").unwrap_or(&b)).ok()), Err(e) if e.kind() == std::io::ErrorKind::NotFound => {} Err(_) => return None } }
        Some(all)
    };
    // The first of each counts, so the newest.
    let mut rows: Vec<(&str, String, Value)> = read("settings.json")?.into_iter().filter(Value::is_object).map(|v| (SETTINGS, String::new(), v)).collect();
    let mut files: Vec<String> = places.iter().flat_map(|d| names(d)).collect();
    files.sort(); files.dedup();
    for f in &files { if let Some(n) = number(f, "item-sets-") { rows.extend(read(f)?.into_iter().map(|v| (SETS, n.into(), v))); } }
    if first {
        rows.extend(read(&format!("{}.json", statics::KIND))?.into_iter().map(|v| (statics::KIND, String::new(), v)));
        // One row for each answer and each article, and one for what they have in common.
        for (kind, many) in [(opgg::KIND, "kept"), (patch::KIND, "read")] {
            let Some(mut v) = read(&format!("{kind}.json"))?.into_iter().next() else { continue };
            if let Some(Value::Object(m)) = v.as_object_mut().and_then(|o| o.remove(many)) { rows.extend(m.into_iter().map(|(id, x)| (kind, id, x))); }
            rows.push((kind, String::new(), v));
        }
    }
    let books: Vec<Book> = read("games-1.json")?.into_iter().filter_map(|v| serde_json::from_value(v).ok()).collect();
    let t = db.transaction_with_behavior(Immediate).ok()?;
    let put = || {
        for (kind, id, v) in &rows { t.execute("INSERT OR IGNORE INTO keep VALUES (?1, ?2, ?3)", params![kind, id, v.to_string()])?; }
        for b in &books { for (id, me) in &b.all { put_me(&t, id, me, (*id == b.last) as i64, usize::MAX, true)?; } }
        t.pragma_update(None, "user_version", VERSION)
    };
    put().ok()?;
    t.commit().ok()
}
/// Takes away what nothing reads any more: caches with an older number, pictures nobody asked for in three months, and the JSON files that are in the database now.
/// A file of yours is only moved, and never over one that was moved before.
fn tidy(db: &Connection, dir: &Path) {
    for (start, now) in [("statics-", statics::KIND), ("opgg-", opgg::KIND), ("notes-", patch::KIND), ("pros-", pro::KIND), ("damage-", damage::KIND)] { let _ = db.execute("DELETE FROM keep WHERE kind LIKE ?1 || '%' AND kind <> ?2", [start, now]); }
    let _ = db.execute("DELETE FROM pictures WHERE at < ?1", [now_ms() - 90 * DAY]);
    for f in names(dir) {
        if own(&f) {
            let to = (1..).map(|n| dir.join(if n == 1 { OLD.into() } else { format!("{OLD}-{n}") })).find(|d| !d.join(&f).exists()).unwrap();
            if fs::create_dir_all(&to).is_ok() { let _ = fs::rename(dir.join(&f), to.join(&f)); }
        }
        else if ["statics.json", "settings.tmp", "games-1.tmp"].contains(&f.as_str()) || ["statics-", "opgg-", "notes-"].iter().any(|k| number(&f, k).is_some()) { let _ = fs::remove_file(dir.join(&f)); }
    }
}
