//! What is kept on disk, and when it is fetched again.
mod apart;
use apart::{alone, empty};
use peel_lib::{damage, mine::{Me, Past}, opgg::{self, *}, patch, pro, report::{self, Report, Seen}, statics::{self, *}, store::{self, Store, store}};
use serde_json::{Value, json};
use std::{fs, path::Path};

const HOUR: i64 = 3_600_000;
const DAY: i64 = 24 * HOUR;
fn wait<T>(f: impl Future<Output = T>) -> T { tokio::runtime::Runtime::new().unwrap().block_on(f) }

#[test]
fn tests_stay_out_of_the_real_folder() {
    assert!(data_dir() != dirs::data_dir().unwrap().join("gg.peelapp"), "{:?}", data_dir());
}

/// The app was called Riftwise until 26 December 2026, and what it kept comes along.
#[test]
fn everything_from_riftwise_comes_along() {
    let (all, there) = (empty("was-riftwise"), |d: &Path, f: &str| d.join(f).exists());
    let (old, new) = (all.join("gg.riftwise.app"), all.join("gg.peelapp"));
    for d in [&old, &new] { fs::create_dir_all(d).unwrap(); }
    assert!(store::move_in(&old, &new) && !there(&new, store::FILE), "nothing to move");
    { let db = Store::open(&old); assert!(db.put(store::SETTINGS, "", &json!({ "overlay": false })) && db.put_me("me", &Me { games: vec![Past { id: 7, at: 7, ..Default::default() }], ..Default::default() })); }
    fs::rename(old.join(store::FILE), old.join("riftwise.db")).unwrap();
    fs::write(old.join("riftwise.damaged.db"), "x").unwrap();
    for d in ["before-database", "before-database-2"] { fs::create_dir(old.join(d)).unwrap(); fs::write(old.join(d).join("settings.json"), "{}").unwrap(); }
    // While another program has it open it stays where it is, and nothing is lost.
    #[cfg(windows)]
    {
        let held = rusqlite::Connection::open(old.join("riftwise.db")).unwrap();
        held.query_row("SELECT count(*) FROM keep", [], |_| Ok(())).unwrap();
        assert!(!store::move_in(&old, &new) && there(&old, "riftwise.db") && !there(&new, store::FILE));
    }
    assert!(store::move_in(&old, &new) && !old.exists());
    assert!(["peel.damaged.db", "before-database/settings.json", "before-database-2/settings.json"].iter().all(|f| there(&new, f)));
    { let db = Store::open(&new); assert!(db.get::<Value>(store::SETTINGS, "").unwrap()["overlay"] == false && db.book(9).me().unwrap().games[0].id == 7); }
    // An old one that was opened again later never replaces it.
    fs::create_dir(&old).unwrap(); fs::write(old.join("riftwise.db"), "newer").unwrap();
    assert!(store::move_in(&old, &new) && there(&old, "riftwise.db") && Store::open(&new).book(9).me().unwrap().games.len() == 1);
    let _ = fs::remove_dir_all(&all);
}

#[test]
fn an_answer_lasts_as_long_as_the_patch_was_old() {
    let since = 1_800_000_000_000;
    for (day, good_for) in [(0, DAY / 2), (1, DAY), (5, 5 * DAY), (13, 13 * DAY)] {
        let at = since + day * DAY;
        assert!(good(at, since, at) && good(at, since, at + good_for - 1) && !good(at, since, at + good_for), "day {day}");
        assert!(!good(at, since, at - 1), "from the future, so the clock was wrong");
    }
    assert!(good(since - DAY, since, since - DAY + HOUR) && !good(since - DAY, since, since), "a clock set back means half a day");
    let (mut now, mut asked) = (since, 0);
    while now < since + 14 * DAY { let at = now; asked += 1; while good(at, since, now) { now += HOUR; } }
    assert_eq!(asked, 6, "in a patch of two weeks");
}

#[test]
fn versions_are_read_strictly() {
    assert_eq!(["16.24.1", "16.24.8469498+branch.releases-16-24.content.release", "26.24"].map(patch_of), [Some((16, 24)), Some((16, 24)), Some((26, 24))]);
    for odd in ["", "16", "test", "16.", "16.x.1", "+16.24", "16.24+branch", "99999999999.1", "<html>", "-1.2"] { assert_eq!(patch_of(odd), None, "{odd}"); }
}

fn tiers(at: i64) -> Value { json!({ "tiers": { "at": at, "data": { "Tiers": { "TOP": [{ "champ": 1, "games": 5, "wins": 3 }] } } } }) }
fn stored() -> Value { let mut v: Value = store().get(opgg::KIND, "").unwrap(); v["kept"] = store().all::<Value>(opgg::KIND).into_iter().filter(|r| !r.0.is_empty()).collect::<serde_json::Map<_, _>>().into(); v }
fn seed(patch: &str, since: i64, kept: Value) {
    let rows: Vec<_> = kept.as_object().unwrap().iter().map(|(k, v)| (k.clone(), v.to_string())).chain([(String::new(), json!({ "patch": patch, "since": since }).to_string())]).collect();
    assert!(store().put_all(opgg::KIND, &rows, true));
}
/// When the database was last written.
fn written() -> std::time::SystemTime { fs::metadata(data_dir().join(store::FILE)).unwrap().modified().unwrap() }

/// One test, as they all use the same statistics.
#[test]
fn statistics_follow_the_patch() {
    let (now, all) = (now_ms(), || vec![Want::Tiers]);
    // A hotfix is the same patch. Nothing is asked again, and nothing written.
    seed("16.24", now - 10 * DAY, tiers(now - 4 * DAY));
    let before = stored();
    let o = Opgg::new("16.24.2");
    assert!(!o.tiers().is_empty() && !o.on_patch("16.24.2", false) && !o.on_patch("16.24.9999999+branch.hotfix", true) && o.claim(all()).is_empty());
    o.save();
    assert_eq!(stored(), before);
    // Given on day 6 and 7 days old: asked again, and still shown until the new one is there.
    seed("16.24", now - 13 * DAY, tiers(now - 7 * DAY));
    let o = Opgg::new("16.24.1");
    assert!(!o.tiers().is_empty() && o.claim(all()) == all());
    seed("16.24", now - 13 * DAY, tiers(now + 400 * DAY));
    assert_eq!(Opgg::new("16.24.1").claim(all()), all(), "dated in the future");
    // The patch changes while Peel runs.
    seed("16.24", now - 13 * DAY, tiers(now - HOUR));
    let o = Opgg::new("16.24.1");
    for odd in ["", "null", "busy", "1.0.0.1", "99.9", "16.0", "16.77"] { assert!(!o.on_patch(odd, true), "{odd}"); }
    assert!(!o.tiers().is_empty() && !o.on_patch("16.23.1", false), "Data Dragon being late is no news");
    assert!(o.on_patch("16.25.8500000+branch.releases-16-25", true) && o.patch() == Some((16, 25)));
    assert!(o.tiers().is_empty() && !o.on_patch("16.24.1", false) && !o.on_patch("16.25.1", false));
    assert_eq!(o.claim(all()), all());
    o.save();
    assert_eq!(stored()["patch"], "16.24", "not while an answer is on its way");
    drop(o);
    // After a restart Data Dragon still says the old patch, and the client's word stands.
    seed("16.25", now, tiers(now));
    let o = Opgg::new("16.24.1");
    assert!(o.patch() == Some((16, 25)) && !o.tiers().is_empty());
    assert!(o.on_patch("16.24.1", true) && o.on_patch("17.1.1", true), "back from the test server, then a new year");
    o.save();
    assert!(stored()["patch"] == "17.1" && stored()["kept"] == json!({}) && stored()["since"].as_i64().unwrap() >= now);
    assert!(Opgg::new("17.2.1").tiers().is_empty() && Opgg::new("17.2.1").patch() == Some((17, 2)));
    store().put(opgg::KIND, "", "16.24");
    assert!(Opgg::new("16.24.1").patch() == Some((16, 24)) && Opgg::new("16.24.1").tiers().is_empty(), "what makes no sense starts empty");
    // One answer that can't be read costs only that one.
    seed("16.24", now, json!({ "tiers": tiers(now)["tiers"], "b153": { "at": now, "data": "?" } }));
    let o = Opgg::new("16.24.1");
    assert!(!o.tiers().is_empty() && o.claim(vec![Want::Tiers, Want::build(true, "", 53)]).len() == 1);
}

/// Talks to OP.GG, two requests.
#[test]
#[ignore = "started by a_batch_is_written_once"]
fn batch() {
    let s = wait(Statics::load()).unwrap();
    let o = Opgg::new("16.24.1");
    let (a, b) = (Want::Tiers, Want::build(true, "", 103));
    assert_eq!(o.claim(vec![a.clone(), b.clone()]).len(), 2);
    assert!(wait(o.fetch(&s, &a)));
    o.save();
    assert!(store().get::<Value>(opgg::KIND, "tiers").is_none(), "the other one is still on its way");
    assert!(wait(o.fetch(&s, &b)));
    std::thread::scope(|t| for _ in 0..4 { t.spawn(|| o.save()); });
    assert_eq!(stored()["kept"].as_object().unwrap().len(), 2);
    let before = written();
    o.save();
    assert_eq!(written(), before, "nothing new, nothing written");
}
#[test]
fn a_batch_is_written_once() { let d = empty("batch"); alone("batch", &d, true); let _ = fs::remove_dir_all(d); }

/// Talks to Data Dragon and CommunityDragon.
#[test]
fn a_new_patch_is_noticed_while_running() {
    let now = wait(Statics::load()).unwrap();
    assert!(!now.cards.is_empty() && !now.fresh.is_empty());
    assert!(wait(Statics::newer(Some(&now))).unwrap().is_none(), "nothing new");
    let mut old = now.clone(); old.version = "16.1.1".into(); old.champs.remove(&103);
    let new = wait(Statics::newer(Some(&old))).unwrap().expect("a new patch");
    assert!(new.version == now.version && new.champs.contains_key(&103) && !new.augments.is_empty());
    let mut old = now.clone(); old.cards = "16.1.1".into(); old.fresh.truncate(1);
    let new = wait(Statics::newer(Some(&old))).unwrap().expect("newer cards alone count too");
    assert!(new.fresh.len() == now.fresh.len() && new.cards == now.cards);
    assert_eq!(Statics::kept().unwrap().version, now.version);
}

#[test]
#[ignore = "started by everything_kept_works_offline"]
fn offline() {
    assert!(wait(Statics::newer(None)).is_err(), "there is no connection");
    let s = wait(Statics::load()).unwrap();
    assert!(s.version == "16.23.1" && !s.augments.is_empty() && Statics::kept().is_some());
    let (new, old) = ("patch-26-24-notes", "patch-26-23-notes");
    assert_eq!(wait(patch::list()).unwrap().len(), 2, "two days old, and better than nothing");
    assert_eq!((wait(patch::notes(new)).unwrap().name, wait(patch::notes(old)).unwrap().name), ("26.24".into(), "26.23".into()));
    assert!(wait(patch::notes("patch-26-22-notes")).unwrap_err().contains("internet"), "never read, so not here");
}
#[test]
#[ignore = "started by everything_kept_works_offline"]
fn offline_and_empty() {
    assert!(wait(Statics::load()).is_err() && wait(patch::list()).is_err());
}
#[test]
fn everything_kept_works_offline() {
    let d = empty("offline");
    alone("offline_and_empty", &d, false);
    let mut s = wait(Statics::load()).unwrap(); s.version = "16.23.1".into();
    let db = Store::open(&d);
    db.put(statics::KIND, "", &s);
    let note = |name: &str| json!({ "id": format!("patch-{}-notes", name.replace('.', "-")), "name": name, "date": "2026-12-08", "intro": "Hi", "sections": [{ "name": "Champions", "parts": [{ "name": "Ahri", "icon": "", "blocks": [{ "kind": "change", "tag": "", "what": "Damage", "before": "1", "after": "2" }] }] }] });
    let two = now_ms() - 2 * DAY;
    let shelve = |at: i64| {
        db.put(patch::KIND, "", &json!({ "at": at, "list": [note("26.24"), note("26.23")] }));
        for (name, newest) in [("26.24", true), ("26.23", false)] { db.put(patch::KIND, &format!("patch-{}-notes", name.replace('.', "-")), &json!({ "at": at, "newest": newest, "notes": note(name) })); }
    };
    shelve(two);
    alone("offline", &d, false);
    // Young enough: with a connection the list and both notes still come from disk.
    shelve(now_ms() - HOUR * 2);
    alone("from_disk", &d, true);
    drop(db);
    let _ = fs::remove_dir_all(d);
}
#[test]
#[ignore = "started by everything_kept_works_offline"]
fn from_disk() {
    assert_eq!(wait(patch::list()).unwrap().len(), 2);
    assert_eq!(wait(patch::list_for(Some((16, 24)))).unwrap().len(), 2, "the game is on the newest patch in the list");
    assert_eq!(wait(patch::notes("patch-26-24-notes")).unwrap().intro, "Hi");
    assert!(wait(patch::list_for(Some((16, 25)))).unwrap().len() > 20, "the game is ahead, so Riot is asked");
}

/// Talks to Riot's site.
#[test]
#[ignore = "started by damaged_notes_are_fetched_again"]
fn damaged_notes() {
    let list = wait(patch::list()).unwrap();
    let n = wait(patch::notes(&list[0].id)).unwrap();
    let kept = |id: &str| store().get::<Value>(patch::KIND, id).unwrap();
    assert!(list.len() > 20 && kept("")["list"].as_array().unwrap().len() == list.len() && kept(&list[0].id)["newest"] == true);
    assert_eq!(serde_json::from_value::<patch::Notes>(kept(&list[0].id)["notes"].clone()).unwrap(), n, "the same after a restart");
    assert!(store().get::<Value>(patch::KIND, "patch-1-1-notes").is_none(), "notes that left the list are forgotten");
}
#[test]
fn damaged_notes_are_fetched_again() {
    let d = empty("notes");
    { let db = Store::open(&d); db.put(patch::KIND, "", &json!({ "at": 17 })); db.put(patch::KIND, "patch-1-1-notes", "?"); }
    alone("damaged_notes", &d, true);
    let _ = fs::remove_dir_all(d);
}

fn past(id: i64) -> Past { Past { id, at: id * 1000, mode: "mayhem".into(), champ: 53, damage: 9000, secs: 1200, ..Default::default() } }
fn seen(kill_share: f64) -> Seen { Seen { kill_share, ..Default::default() } }
fn there(d: &Path, names: &[&str]) -> Vec<bool> { names.iter().map(|n| d.join(n).exists()).collect() }

#[test]
fn the_old_files_move_into_the_database() {
    let d = empty("import");
    let write = |name: &str, v: Value| fs::write(d.join(name), v.to_string()).unwrap();
    let mut old = past(2); old.seen = Some(seen(0.7));
    write("settings.json", json!({ "flash": "left" }));
    write("games-1.json", json!({ "last": "me", "all": { "me": { "games": [old, past(1)], "whole": true, "points": { "53": 9 }, "rank": "Gold IV" }, "other": { "games": [past(1)] } } }));
    write("item-sets-42.json", json!({ "itemSets": [{ "title": "Mine" }] }));
    write(&format!("{}.json", opgg::KIND), json!({ "patch": "16.24", "since": 5, "kept": tiers(7) }));
    write("notes-1.json", json!({ "at": 3, "list": [], "read": { "patch-26-24-notes": { "at": 4 } } }));
    fs::write(d.join("statics-8.json"), "{ half").unwrap();
    for f in ["statics.json", "statics-6.json", "opgg-7.json", "my-opgg-7.json", "games-1.damaged.json", "lockfile"] { fs::write(d.join(f), "x").unwrap(); }
    // Twice, as nothing may change or go the second time.
    for _ in 0..2 {
        let db = Store::open(&d);
        let get = |kind: &str, id: &str| db.get::<Value>(kind, id).unwrap_or_default();
        assert_eq!((get(store::SETTINGS, "")["flash"].as_str(), get(store::SETS, "42")["itemSets"][0]["title"].as_str()), (Some("left"), Some("Mine")));
        assert_eq!((get(opgg::KIND, ""), get(opgg::KIND, "tiers")["at"].as_i64()), (json!({ "patch": "16.24", "since": 5 }), Some(7)));
        assert_eq!((get(patch::KIND, "")["at"].as_i64(), get(patch::KIND, "patch-26-24-notes")["at"].as_i64(), get(statics::KIND, "")), (Some(3), Some(4), Value::Null));
        let b = db.book(100);
        let me = b.me().unwrap();
        assert_eq!((b.all.len(), me.whole, me.rank.as_str(), me.points[&53]), (2, false, "Gold IV", 9), "older games are asked for once more");
        assert_eq!((me.games.iter().map(|g| g.id).collect::<Vec<_>>(), me.games[0].seen.as_ref().map(|s| s.kill_share)), (vec![2, 1], Some(0.7)));
    }
    assert_eq!(there(&d, &["settings.json", "games-1.json", "item-sets-42.json", &format!("{}.json", opgg::KIND), "notes-1.json", "statics-8.json", "statics.json", "statics-6.json", "opgg-7.json"]), [false; 9]);
    assert_eq!(there(&d, &["my-opgg-7.json", "games-1.damaged.json", "lockfile", "before-database/settings.json", "before-database/games-1.json", "before-database/item-sets-42.json"]), [true; 6]);
    // The database gets lost: your old games and settings are still there to start from.
    fs::write(d.join(store::FILE), "no database at all, but long enough to look like something").unwrap();
    let db = Store::open(&d);
    assert!(db.book(100).me().is_some_and(|m| m.games.len() == 2) && db.get::<Value>(store::SETTINGS, "").is_some() && there(&d, &["peel.damaged.db"])[0]);
    drop(db);
    let _ = fs::remove_dir_all(d);
}

#[test]
fn whole_games_are_kept_and_read_once() {
    let d = empty("whole");
    let db = Store::open(&d);
    let me = Me { games: (1..=5).rev().map(past).collect(), whole: true, ..Default::default() };
    assert!(db.put_me("me", &me) && db.put_me("other", &Me { games: vec![past(3)], ..Default::default() }) && db.put_me("me", &me));
    assert_eq!((db.unread("me", 100), db.unread("me", 2)), (vec![5, 4, 3, 2, 1], vec![5, 4]), "newest first");
    let r = Report { won: true, minutes: 20, seen: seen(0.6), ..Default::default() };
    assert!(db.put_report("me", 3, &r, true) && db.put_report("me", 4, &r, false) && db.put_report("me", 99, &r, true));
    assert_eq!((db.unread("me", 100), db.unread("other", 100)), (vec![5, 4, 2, 1], vec![3]), "4 lacked something, and the other account has its own");
    // Everyone's damage in a game is added up once, also when a newer Peel reads the game again and that goes wrong the first time.
    assert_eq!((db.made("me", 3), db.made("me", 4), db.made("me", 5), db.made("me", 99)), (report::MADE, 0, 0, 0));
    assert!(db.put_report("me", 3, &r, false) && db.made("me", 3) == report::MADE - 1 && report::MADE > damage::SINCE && db.put_report("me", 3, &r, true));
    // The list is written again after every game, and must not undo what was read.
    assert!(db.put_me("me", &me));
    drop(db);
    let db = Store::open(&d);
    let (got, sure) = db.report("me", 3).unwrap();
    assert!(sure && got == serde_json::to_value(&r).unwrap() && db.report("me", 4).is_some_and(|r| !r.1));
    assert!(db.report("me", 5).is_none() && db.report("me", 99).is_none() && db.report("other", 3).is_none());
    let b = db.book(4);
    assert_eq!(b.all["me"].games.iter().map(|g| (g.id, g.seen.is_some())).collect::<Vec<_>>(), [(5, false), (4, true), (3, true), (2, false)]);
    // An account that shows fewer games loses none.
    assert!(db.put_me("me", &b.all["me"]) && db.book(100).all["me"].games.len() == 5 && b.last == "me" && report::MADE > 0);
    drop(db);
    let _ = fs::remove_dir_all(d);
}

#[test]
fn a_damaged_database_is_kept_and_a_busy_one_left_alone() {
    let d = empty("broken");
    let f = d.join(store::FILE);
    for n in 1..=3 { fs::write(&f, format!("{n} is not a database, whatever its name says")).unwrap(); let db = Store::open(&d); assert!(db.put("a", "", &n) && db.get::<i64>("a", "") == Some(n)); }
    assert_eq!(["", "-2", "-3"].map(|n| fs::read_to_string(d.join(format!("peel.damaged{n}.db"))).unwrap()[..1].to_string()), ["1", "2", "3"]);
    // Torn in the middle, with a good beginning.
    { let db = Store::open(&d); for i in 0..200 { db.put("a", &i.to_string(), &"x".repeat(500)); } }
    let mut all = fs::read(&f).unwrap();
    let n = all.len(); all[n / 3..n / 2].fill(7);
    fs::write(&f, all).unwrap();
    { let db = Store::open(&d); assert!(db.put("a", "", &4) && db.all::<Value>("a").len() == 1 && d.join("peel.damaged-4.db").exists()); }
    // Another program holds it: this run works from memory, and the file keeps what it had.
    let other = rusqlite::Connection::open(&f).unwrap();
    other.execute_batch("BEGIN EXCLUSIVE").unwrap();
    { let db = Store::open(&d); assert!(db.get::<i64>("a", "").is_none() && !db.put("a", "", &5) && db.get::<i64>("a", "") == Some(5), "not saved, and it says so"); }
    other.execute_batch("ROLLBACK").unwrap();
    drop(other);
    { let db = Store::open(&d); assert!(db.get::<i64>("a", "") == Some(4) && !d.join("peel.damaged-5.db").exists()); }
    let _ = fs::remove_dir_all(d);
}

#[test]
fn many_can_write_at_once() {
    let d = empty("many");
    Store::open(&d);
    std::thread::scope(|s| for n in 0..4 { let d = &d; s.spawn(move || { let db = Store::open(d); for i in 0..10 { assert!(db.put("k", &format!("{n}-{i}"), &i)); } }); });
    let db = Store::open(&d);
    assert_eq!(db.all::<i64>("k").len(), 40);
    db.put("k", "", &0);
    db.keep_only("k", |id| id.starts_with("1-"));
    assert_eq!(db.all::<i64>("k").len(), 11);
    for kind in ["damage-0", "statics-6", "opgg-99", "notes-0", "pros-0", damage::KIND, statics::KIND, opgg::KIND, patch::KIND, pro::KIND] { db.put(kind, "x", &1); }
    drop(db);
    let db = Store::open(&d);
    assert_eq!(["damage-0", "statics-6", "opgg-99", "notes-0", "pros-0", damage::KIND, statics::KIND, opgg::KIND, patch::KIND, pro::KIND, "k"].map(|k| db.all::<i64>(k).len()), [0, 0, 0, 0, 0, 1, 1, 1, 1, 1, 11], "only caches with another number go");
    drop(db);
    let _ = fs::remove_dir_all(d);
}

/// The tables as they were on the first day, with one account and three games.
fn version_1(d: &Path) {
    let c = rusqlite::Connection::open(d.join(store::FILE)).unwrap();
    c.execute_batch("CREATE TABLE keep (kind TEXT NOT NULL, id TEXT NOT NULL, value TEXT NOT NULL, PRIMARY KEY (kind, id));
        CREATE TABLE games (account TEXT NOT NULL, id INTEGER NOT NULL, at INTEGER NOT NULL, made INTEGER NOT NULL DEFAULT 0, past TEXT NOT NULL, seen TEXT, report TEXT, PRIMARY KEY (account, id));
        CREATE INDEX newest ON games (account, at DESC); PRAGMA user_version = 1;").unwrap();
    let put = |kind: &str, value: Value| { c.execute("INSERT INTO keep VALUES (?1, ?2, ?3)", [kind, if kind == "account" { "me" } else { "" }, &value.to_string()]).unwrap(); };
    put("last-account", json!("me")); put("account", json!({ "games": [], "whole": true, "points": { "53": 9 }, "rank": "Gold IV" })); put("settings", json!({ "flash": "left" }));
    for (who, id) in [("me", 1), ("me", 2), ("nobody", 1)] { c.execute("INSERT INTO games VALUES (?1, ?2, ?2, ?4, ?3, '{\"kill_share\":0.5}', '{\"won\":true}')", rusqlite::params![who, id, serde_json::to_string(&past(id)).unwrap(), report::MADE]).unwrap(); }
}

#[test]
fn the_first_database_gets_real_accounts() {
    let d = empty("upgrade");
    version_1(&d);
    for _ in 0..2 {
        let db = Store::open(&d);
        let b = db.book(100);
        let me = b.me().unwrap();
        assert_eq!((b.last.as_str(), b.all.len(), me.whole, me.rank.as_str(), me.points[&53], me.games.len()), ("me", 2, false, "Gold IV", 9, 2), "it only had twenty when it said that this was all");
        assert!(me.games.iter().all(|g| g.seen.is_some()) && db.report("me", 2).is_some_and(|r| r.1 && r.0["won"] == true) && b.all["nobody"].games.len() == 1);
        assert!(db.get::<Value>("account", "me").is_none() && db.get::<Value>(store::SETTINGS, "").unwrap()["flash"] == "left");
    }
    // The account that signs in now is the last one, and a game can't be without its account.
    { let db = Store::open(&d); assert!(db.put_me("nobody", &Me::default()) && db.book(1).last == "nobody"); }
    let c = rusqlite::Connection::open(d.join(store::FILE)).unwrap();
    c.pragma_update(None, "foreign_keys", true).unwrap();
    assert!(c.execute("INSERT INTO games VALUES ('stranger', 1, 1, 0, '{}', NULL, NULL)", []).is_err() && c.execute("DELETE FROM accounts", []).is_err());
    // A newer Peel made it: this one doesn't touch it.
    c.pragma_update(None, "user_version", 99).unwrap();
    drop(c);
    let before = fs::read(d.join(store::FILE)).unwrap();
    { let db = Store::open(&d); assert!(!db.put(store::SETTINGS, "", &1) && db.book(1).all.is_empty()); }
    assert!(fs::read(d.join(store::FILE)).unwrap() == before && !d.join("peel.damaged.db").exists());
    let _ = fs::remove_dir_all(d);
}

#[test]
fn accounts_from_before_names_and_pictures() {
    let d = empty("names");
    let games = |ids: std::ops::RangeInclusive<i64>| Me { games: ids.rev().map(past).collect(), whole: true, rank: "Gold IV".into(), points: [(53, 9)].into(), ..Default::default() };
    let named = |name: &str| Report { players: vec![report::Line { name: "Someone else".into(), ..Default::default() }, report::Line { me: true, name: name.into(), ..Default::default() }], ..Default::default() };
    {
        let db = Store::open(&d);
        assert!(db.put_me("nameless", &games(1..=2)) && db.put_me("other", &games(1..=2)) && db.put_me("me", &games(1..=4)));
        // The newest game that has a name says it, as people can change theirs. One read before 27 December 2026 has none.
        assert!([(1, "Oldest"), (2, "Newer"), (3, "")].iter().all(|(id, name)| db.put_report("me", *id, &named(name), true)) && db.put_report("other", 1, &named("Second"), true) && db.put_report("nameless", 2, &named(""), true));
    }
    // As version 2 had it, with one game that makes no sense.
    let c = rusqlite::Connection::open(d.join(store::FILE)).unwrap();
    c.execute_batch("ALTER TABLE accounts DROP COLUMN icon; ALTER TABLE accounts DROP COLUMN name; UPDATE games SET report = '{ half' WHERE account = 'me' AND id = 4; PRAGMA user_version = 2;").unwrap();
    drop(c);
    fs::copy(d.join(store::FILE), d.join("old.db")).unwrap();
    let names = |db: &Store| { let b = db.book(9); ["me", "other", "nameless"].map(|who| b.all[who].name.clone()) };
    for _ in 0..2 {
        let db = Store::open(&d);
        let b = db.book(9);
        assert_eq!((names(&db), b.last.as_str(), b.all["me"].rank.as_str(), b.all["me"].points[&53], b.all["me"].games.len(), b.all["me"].whole), (["Newer", "Second", ""].map(String::from), "me", "Gold IV", 9, 4, false));
    }
    // Signing in brings the whole name, and it is there at the next start.
    { let db = Store::open(&d); assert!(db.put_me("other", &Me { name: "Second#EUW".into(), ..games(1..=2) })); }
    assert_eq!((names(&Store::open(&d)), Store::open(&d).book(9).last), (["Newer", "Second#EUW", ""].map(String::from), "other".into()));
    assert_eq!(["me", "other"].map(|who| Store::open(&d).book(9).all[who].whole), [false, true], "read to the end by now, and that stays");
    // Version 3 had the names, and they stay as they are.
    let c = rusqlite::Connection::open(d.join(store::FILE)).unwrap();
    c.execute_batch("ALTER TABLE accounts DROP COLUMN icon; PRAGMA user_version = 3;").unwrap();
    drop(c);
    fs::copy(d.join(store::FILE), d.join("named.db")).unwrap();
    let icons = |db: &Store| { let b = db.book(9); ["me", "other", "nameless"].map(|who| b.all[who].icon) };
    {
        let db = Store::open(&d);
        assert_eq!((names(&db), icons(&db)), (["Newer", "Second#EUW", ""].map(String::from), [None; 3]));
        // The picture of another account doesn't make it the last one signed in.
        assert!(db.put_me("other", &Me { name: "Second#EUW".into(), icon: Some(0), ..games(1..=2) }) && db.put_icon("me", 588));
    }
    let db = Store::open(&d);
    assert_eq!((names(&db), icons(&db), db.book(9).last), (["Newer", "Second#EUW", ""].map(String::from), [Some(588), Some(0), None], "other".into()));
    drop(db);
    // A damaged file from before either still gives its accounts back. Here one index is torn.
    for (file, last, name) in [("old.db", "me", ""), ("named.db", "other", "Newer")] {
        let mut old = fs::read(d.join(file)).unwrap();
        let c = rusqlite::Connection::open(d.join(file)).unwrap();
        let page: usize = c.query_row("SELECT rootpage FROM sqlite_schema WHERE name = 'newest'", [], |r| r.get(0)).unwrap();
        drop(c);
        old[(page - 1) * 4096..page * 4096].fill(7);
        fs::write(d.join(store::FILE), old).unwrap();
        let db = Store::open(&d);
        let b = db.book(9);
        assert!(d.join("peel.damaged.db").exists() && b.last == last && b.all.len() == 3 && b.all["me"].name == name && b.all["me"].rank == "Gold IV" && b.all["me"].games.len() == 4, "{file}");
        drop(db);
        fs::remove_file(d.join("peel.damaged.db")).unwrap();
    }
    let _ = fs::remove_dir_all(d);
}

#[test]
fn a_torn_database_gives_back_your_games() {
    let d = empty("torn");
    let r = Report { players: vec![Default::default(); 10], story: Some(report::Story { gold: vec![[1000, 2000, 3000]; 250], ..Default::default() }), ..Default::default() };
    {
        let db = Store::open(&d);
        assert!(db.put(store::SETTINGS, "", &json!({ "flash": "left" })) && db.put(store::SETS, "42", &json!({ "itemSets": [] })) && db.put(statics::KIND, "", &"x".repeat(700_000)));
        assert!(db.put_me("me", &Me { games: (1..=200).rev().map(past).collect(), rank: "Gold IV".into(), ..Default::default() }));
        for id in 1..=200 { assert!(db.put_report("me", id, &r, true)); }
    }
    let f = d.join(store::FILE);
    let mut all = fs::read(&f).unwrap();
    // One page in every fifty, but not the first ones, which say what is where.
    for page in (20..all.len() / 4096).step_by(50) { all[page * 4096..(page + 1) * 4096].fill(7); }
    fs::write(&f, all).unwrap();
    let db = Store::open(&d);
    let b = db.book(1000);
    let whole = (1..=200).filter(|id| db.report("me", *id).is_some_and(|r| r.1)).count();
    println!("{} of 200 games came back, {whole} of them whole", b.all["me"].games.len());
    assert!(d.join("peel.damaged.db").exists() && b.all["me"].games.len() >= 180 && whole >= 150 && b.last == "me" && b.all["me"].rank == "Gold IV");
    assert!(db.get::<Value>(store::SETTINGS, "").unwrap()["flash"] == "left" && db.get::<Value>(store::SETS, "42").is_some() && db.get::<Value>(statics::KIND, "").is_none(), "yours comes back, and what can be fetched is fetched");
    assert_eq!(db.unread("me", 1000).len(), b.all["me"].games.len() - whole, "torn ones are read again");
    drop(db);
    let _ = fs::remove_dir_all(d);
}

#[test]
fn old_files_in_a_bad_state_cost_nothing() {
    let d = empty("odd");
    let book = |ids: std::ops::RangeInclusive<i64>, last: &str| json!({ "last": last, "all": { "me": { "games": ids.map(past).collect::<Vec<_>>() } } }).to_string();
    let old = d.join(store::OLD);
    fs::create_dir_all(&old).unwrap();
    // Good ones from before, and worse ones next to the database. No account is named as the last.
    fs::write(old.join("games-1.json"), book(1..=30, "")).unwrap();
    fs::write(old.join("settings.json"), "\u{feff}{\"flash\":\"left\"}").unwrap();
    fs::write(d.join("games-1.json"), "{ half").unwrap();
    fs::write(d.join("settings.json"), "").unwrap();
    { let db = Store::open(&d); assert!(db.book(100).me().is_some_and(|m| m.games.len() == 30) && db.get::<Value>(store::SETTINGS, "").unwrap()["flash"] == "left"); }
    assert_eq!(there(&d, &["games-1.json", "settings.json", "before-database/games-1.json", "before-database-2/games-1.json", "before-database-2/settings.json"]), [false, false, true, true, true]);
    // The version before the database runs again and writes its files. Its new games come along, and your settings of now stand.
    { let db = Store::open(&d); assert!(db.put(store::SETTINGS, "", &json!({ "flash": "right" })) && db.put(opgg::KIND, "tiers", &1)); }
    fs::write(d.join("games-1.json"), book(29..=35, "me")).unwrap();
    fs::write(d.join("settings.json"), "{\"flash\":\"left\"}").unwrap();
    fs::write(d.join(format!("{}.json", opgg::KIND)), json!({ "patch": "16.1", "since": 1, "kept": { "tiers": 2, "b153": 2 } }).to_string()).unwrap();
    {
        let db = Store::open(&d);
        assert!(db.book(100).all["me"].games.len() == 35 && db.get::<Value>(store::SETTINGS, "").unwrap()["flash"] == "right");
        assert_eq!(db.all::<i64>(opgg::KIND), [("tiers".to_string(), 1)], "no answers of another patch");
    }
    // And then the database is lost: every old file counts.
    fs::remove_file(d.join(store::FILE)).unwrap();
    assert_eq!(Store::open(&d).book(100).all["me"].games.len(), 35);
    let _ = fs::remove_dir_all(d);
}

/// Another program holds your settings file at the very first start.
#[test]
#[cfg(windows)]
fn a_held_file_does_not_cost_your_settings() {
    use std::os::windows::fs::OpenOptionsExt;
    let d = empty("held");
    let f = d.join("settings.json");
    fs::write(&f, "{\"flash\":\"left\"}").unwrap();
    let held = fs::OpenOptions::new().read(true).share_mode(0).open(&f).unwrap();
    { let db = Store::open(&d); assert!(!db.put(store::SETTINGS, "", &json!({ "flash": "right" }))); }
    drop(held);
    assert!(f.exists() && Store::open(&d).get::<Value>(store::SETTINGS, "").unwrap()["flash"] == "left");
    let _ = fs::remove_dir_all(d);
}

#[test]
fn pictures_are_kept_for_a_while() {
    let d = empty("pictures");
    { let db = Store::open(&d); for (id, days) in [("new", 1), ("old", 60), ("gone", 91)] { assert!(db.put_picture(id, now_ms() - days * DAY, &[1, 2, 0, 255])); } assert!(db.put_picture("new", now_ms(), &[3])); }
    let db = Store::open(&d);
    assert_eq!(["new", "old", "gone"].map(|id| db.picture(id).map(|p| p.1)), [Some(vec![3]), Some(vec![1, 2, 0, 255]), None]);
    drop(db);
    let _ = fs::remove_dir_all(d);
}

#[test]
fn a_hollow_answer_never_replaces_a_good_one() {
    let b = |games: i64, items: Vec<i64>, runes: bool| hollow(&Build { games, items, runes: runes.then(Default::default), ..Default::default() });
    assert_eq!([b(9000, vec![1], true), b(9000, vec![], true), b(9000, vec![1], false), b(40, vec![], false)], [false, true, true, false], "a rare champion can really have nothing");
}

/// How long it takes with as many games as Peel shows, each as big as a real one. Run it with `--release` to see the app's own speed.
#[test]
#[ignore = "a measurement"]
fn speed() {
    let d = empty("speed");
    let time = |what: &str, f: &mut dyn FnMut()| { let t = std::time::Instant::now(); f(); println!("{what}: {:.1} ms", t.elapsed().as_secs_f64() * 1000.0); };
    let mut me = Me { games: (1..=2000).rev().map(past).collect(), ..Default::default() };
    let kill = report::Kill { at: 1, x: 0.123456789, y: 0.123456789, ours: true, part: "kill", killer: 53, victim: 89 };
    let r = Report { players: vec![Default::default(); 10], story: Some(report::Story { gold: vec![[1000, 2000, 3000]; 25], kills: vec![kill; 90], ..Default::default() }), ..Default::default() };
    println!("one game: {} bytes", serde_json::to_string(&r).unwrap().len());
    let db = Store::open(&d);
    time("first list", &mut || for g in me.games.chunks(200) { db.put_me("me", &Me { games: g.to_vec(), ..Default::default() }); });
    time("one whole game", &mut || { db.put_report("me", 1, &r, true); });
    { let c = rusqlite::Connection::open(d.join(store::FILE)).unwrap(); c.execute("UPDATE games SET made = ?1, seen = (SELECT seen FROM games WHERE id = 1), report = (SELECT report FROM games WHERE id = 1)", [report::MADE]).unwrap(); }
    drop(db);
    println!("file: {} KB", fs::metadata(d.join(store::FILE)).unwrap().len() / 1024);
    let mut db = None;
    time("open", &mut || db = Some(Store::open(&d)));
    let db = db.unwrap();
    time("your list", &mut || { assert_eq!(db.book(2000).all["me"].games.len(), 2000); });
    time("open a game", &mut || { assert!(db.report("me", 1000).is_some()); });
    me.games.insert(0, past(2001));
    time("one new game", &mut || { db.put_me("me", &me); });
    drop(db);
    let _ = fs::remove_dir_all(d);
}
