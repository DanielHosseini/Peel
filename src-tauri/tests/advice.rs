mod apart;
use peel_lib::{advise::*, damage, hud::*, lcu, live, lobby::{self, Person}, report, mine, opgg::{self, *}, patch::{self, Block}, pro, sheet, statics::*, vision::*};
use serde_json::json;
use std::collections::{HashMap, HashSet};

fn statics() -> Statics { tokio::runtime::Runtime::new().unwrap().block_on(Statics::load()).expect("game data") }
fn champ<'a>(s: &'a Statics, k: &str) -> &'a Champ { s.champ_by_key(k).unwrap() }
/// The pages in the shop, with the usual one on top.
fn item_sets(s: &Statics, champ: i64, builds: &[Build], map: i64, mayhem: bool) -> Vec<serde_json::Value> { peel_lib::advise::item_sets(s, champ, &ways(s, builds, map), 0, builds, map, mayhem) }

#[test]
fn reads_real_patch_data() {
    assert!(!Statics::default().complete());
    let s = statics();
    assert!(s.champs.len() > 165 && s.runes.len() > 50);
    let b = champ(&s, "Blitzcrank");
    assert_eq!((b.id, b.ult_cd.clone()), (53, vec![60.0, 40.0, 20.0]));
    let fh = &s.items[&3110];
    assert!(fh.finished && fh.maps.contains(&12), "{fh:?}");
    assert!(!s.items[&1031].finished, "Chain Vest is only a component");
}

#[test]
fn draft_ban_then_pick_then_locked() {
    let v = |ban_done: bool, pick: i64, done: bool| json!({
        "localPlayerCellId": 4, "benchEnabled": false, "timer": {"adjustedTimeLeftInPhase": 20000},
        "actions": [[{"actorCellId": 4, "type": "ban", "championId": 25, "completed": ban_done, "isInProgress": !ban_done}],
                    [{"actorCellId": 4, "type": "pick", "championId": pick, "completed": done, "isInProgress": ban_done && !done}]],
        "myTeam": [{"cellId": 3, "championId": 222, "assignedPosition": "bottom"}, {"cellId": 4, "championId": if done { pick } else { 0 }, "championPickIntent": 53, "assignedPosition": "utility"}],
        "theirTeam": [{"cellId": 5, "championId": 51, "assignedPosition": ""}], "bans": {"myTeamBans": [], "theirTeamBans": []} });
    let a = lcu::parse_draft(&v(false, 0, false));
    assert_eq!((a.step.as_str(), a.hover, a.my_role.as_str(), a.my_champ), ("ban", 53, "UTILITY", 0));
    let b = lcu::parse_draft(&v(true, 53, false));
    assert_eq!((b.step.as_str(), b.banned.clone()), ("pick", vec![25]));
    let c = lcu::parse_draft(&v(true, 53, true));
    assert_eq!((c.step.as_str(), c.my_champ), ("done", 53));
    assert_eq!((a.mind(), c.mind(), a.ms_left), (53, 53, 20000));
    // You traded Leona for Blitzcrank: the pick still names Leona, whose number is higher.
    let mut s = v(true, 89, true);
    s["myTeam"][1]["championId"] = json!(53);
    let s = lcu::parse_draft(&s);
    assert_eq!((s.my_champ, s.hover, s.mind()), (53, 89, 53));
    for odd in [json!(i64::MAX), json!(-1), json!(null)] { let mut t = v(false, 0, false); t["timer"]["adjustedTimeLeftInPhase"] = odd; assert_eq!(lcu::parse_draft(&t).ms_left, 0, "a draft without a limit has no countdown"); }
}

#[test]
fn aram_uses_the_bench() {
    let d = lcu::parse_draft(&json!({ "localPlayerCellId": 0, "benchEnabled": true, "benchChampions": [{"championId": 1}, {"championId": 99}],
        "actions": [], "myTeam": [{"cellId": 0, "championId": 53}], "theirTeam": [] }));
    assert_eq!((d.step.as_str(), d.my_champ, d.bench, d.picked), ("done", 53, vec![1, 99], true));
    // Pointing at a card is not picking it.
    let d = lcu::parse_draft(&json!({ "localPlayerCellId": 0, "benchEnabled": true, "actions": [], "myTeam": [{"cellId": 0, "championId": 0, "championPickIntent": 53}, {"cellId": 1, "championId": 99}], "theirTeam": [] }));
    assert!(!d.picked);
}

#[test]
fn aram_leaves_no_champion_out() {
    let list: Vec<_> = [(1, 0.53), (2, 0.51), (3, 0.49)].map(|(champ, rate)| peel_lib::advise::Placed { champ, role: String::new(), main: true, grade: 'A', rate, games: 5000, picked: 0.1, banned: 0.0 }).into();
    let ids: HashSet<i64> = [1, 2, 3].into();
    let order = |known: &[(i64, f64)], waiting| { let v = peel_lib::advise::aram_picks(&ids, |c| known.iter().find(|k| k.0 == c).map(|k| (k.1, 900, "live".into())), waiting, &list, |_| "copied".into()); v.iter().map(|p| (p.champ, p.why.clone())).collect::<Vec<_>>() };
    let said = |v: [i64; 3], why: &str| v.map(|c| (c, why.to_string())).to_vec();
    assert_eq!(order(&[(1, 0.48), (2, 0.55), (3, 0.5)], false), said([2, 3, 1], "live"));
    assert_eq!(order(&[(1, 0.48), (2, 0.55)], true).len(), 2, "the last answer is still on its way");
    assert_eq!(order(&[(1, 0.48), (2, 0.55)], false), said([1, 2, 3], "copied"), "no answer for one, so all by the same list");
}

#[test]
fn one_champion_is_always_the_best() {
    let p = |champ, rate, games, place| Pick { champ, rate, games, why: String::new(), grade: ' ', place };
    let say = |bench: &[Pick], mine, offered| { let b = peel_lib::advise::best(bench, mine, offered, |c| ["", "Ashe", "Lux", "Vi"][c as usize]).unwrap(); (b.champ, b.text, b.why) };
    let is = |champ, text: &str, why: &str| (champ, text.to_string(), why.to_string());
    assert!(peel_lib::advise::best(&[], 1, false, |_| "").is_none());
    // Cards: always one, and it says so when the next one is close.
    assert_eq!(say(&[p(1, 0.53, 900, 0), p(2, 0.50, 900, 0)], 0, true), is(1, "Pick Ashe", ""));
    assert_eq!(say(&[p(1, 0.53, 900, 0), p(2, 0.527, 900, 0)], 0, true), is(1, "Pick Ashe", "Lux is about as good."));
    assert_eq!(say(&[p(1, 0.48, 900, 3), p(2, 0.52, 900, 7)], 2, true), is(1, "Pick Ashe", "Lux is about as good."), "in Mayhem the place counts, and pointing at a card is not having it");
    // The bench, by win rate.
    assert_eq!(say(&[p(1, 0.53, 900, 0), p(2, 0.50, 900, 0)], 2, false), is(1, "Ashe is worth the swap", "It wins 53.0% of its games, and yours wins 50.0%."));
    assert_eq!(say(&[p(1, 0.53, 900, 0), p(2, 0.52, 900, 0)], 2, false).1, "Ashe is only slightly better than yours");
    assert_eq!(say(&[p(1, 0.6, 40, 0), p(2, 0.5, 900, 0)], 2, false), is(1, "Ashe looks better than yours", "There are too few games to be sure."));
    assert_eq!(say(&[p(1, 0.6, 900, 0), p(2, 0.5, 0, 0)], 2, false).1, "Ashe looks better than yours", "nobody plays yours");
    assert_eq!(say(&[p(1, 0.53, 0, 0), p(2, 0.50, 0, 0)], 2, false).1, "Ashe is worth the swap", "the copied list doesn't say how many games");
    assert_eq!(say(&[p(1, 0.53, 900, 0), p(2, 0.50, 900, 0)], 1, false), is(1, "You already have the best one", ""));
    assert_eq!(say(&[p(1, 0.53, 900, 0), p(2, 0.53, 900, 0)], 2, false), is(2, "You already have the best one", ""), "a tie is no reason to swap");
    assert_eq!(say(&[p(1, 0.53, 900, 0), p(2, 0.50, 900, 0)], 3, false), is(1, "Ashe is the best one here", ""), "nothing is known about yours");
    // The bench in Mayhem, by place.
    assert_eq!(say(&[p(1, 0.48, 900, 3), p(2, 0.52, 900, 23)], 2, false), is(1, "Ashe is worth the swap", "It’s number 3 in the tier list, and yours is number 23."));
    assert_eq!(say(&[p(1, 0.48, 900, 3), p(2, 0.52, 900, 22)], 2, false).1, "Ashe is only slightly better than yours");
}

fn r(champ: i64, games: i64, wins: i64) -> Rate { Rate { champ, games, wins, role: 1.0, ..Default::default() } }

#[test]
fn small_samples_do_not_win() {
    let p = picks(&[r(1, 130, 120), r(2, 90_000, 46_800), r(3, 5, 5)], None, |_| true, |_| None, 3);
    assert!(p.iter().all(|x| x.champ != 3 && x.champ != 1), "too rare to recommend: {p:?}");
    let q = picks(&[r(1, 130, 120), r(2, 900, 490)], None, |_| true, |_| None, 3);
    assert!(q[0].rate < 0.62, "120 of 130 must not read as 92%: {q:?}");
}

#[test]
fn counters_change_the_order_and_say_why() {
    let base = [r(1, 100_000, 51_000), r(2, 100_000, 50_500)];
    let p = picks(&base, Some(("Caitlyn", &[r(1, 6000, 2700), r(2, 6000, 3300)])), |_| true, |_| None, 2);
    assert_eq!((p[0].champ, p[0].why.as_str(), p[1].why.as_str()), (2, "Beats Caitlyn", "Struggles into Caitlyn"));
}

/// The real numbers of top lane in patch 26.24. Zac was the best pick there, because win rate was all that counted.
#[test]
fn picks_start_from_the_tier_list() {
    let at = |champ, tier, place, games, wins| Rate { tier: Some(tier), place, ..r(champ, games, wins) };
    let (malphite, garen, zac) = (54, 86, 154);
    let base = [at(zac, 4, 41, 19_363, 10_091), at(garen, 1, 2, 265_552, 134_625), at(malphite, 1, 1, 251_116, 128_902), at(10, 2, 3, 92_058, 47_916), at(9, 5, 63, 30_000, 14_000), Rate { tier: None, ..r(8, 90_000, 40_000) }];
    let order = |foe: &[Rate], n| picks(&base, (!foe.is_empty()).then_some(("Pantheon", foe)), |_| true, |_| None, n).iter().map(|p| p.champ).collect::<Vec<_>>();
    assert_eq!(order(&[], 6), [malphite, garen, 10, zac, 9, 8], "as in the tier list, and one without a place counts like the last");
    assert_eq!(picks(&base, None, |_| true, |_| None, 4).iter().map(|p| p.grade).collect::<String>(), "SSAC");
    // Malphite 53.8 and Zac 54.7 against Pantheon: a little better isn't enough from so far down.
    assert_eq!(order(&[r(malphite, 9000, 4845), r(zac, 1500, 830)], 1), [malphite]);
    // A really good matchup is, and a bad one takes even the first one down.
    assert_eq!(order(&[r(malphite, 9000, 4600), r(zac, 5000, 2900)], 1), [zac]);
    assert_eq!(order(&[r(malphite, 9000, 4100)], 2), [garen, 10]);
}

/// The one thing about a team that shows in the results of real games.
#[test]
fn picks_bring_the_damage_your_team_is_short_of() {
    let s = statics();
    let short = |team: [(&str, &str); 4]| short_of(&team.map(|(k, lane)| (s.champs.values().find(|c| c.key == k), lane)));
    let physical = short([("Darius", "TOP"), ("Vi", "JUNGLE"), ("Jinx", "BOTTOM"), ("Lulu", "UTILITY")]).unwrap();
    assert!(physical.0 && (physical.1 - 0.029).abs() < 1e-9, "one with magic damage isn't enough: {physical:?}");
    assert!(!short([("Teemo", "TOP"), ("Lillia", "JUNGLE"), ("Ahri", "MIDDLE"), ("Lulu", "UTILITY")]).unwrap().0, "four are too many");
    assert_eq!(short([("Darius", "TOP"), ("Lillia", "JUNGLE"), ("Jinx", "BOTTOM"), ("Lulu", "UTILITY")]), None, "either is fine");
    for open in ["TOP", "JUNGLE", "MIDDLE", "BOTTOM", "UTILITY"] { let others: Vec<_> = ["TOP", "JUNGLE", "MIDDLE", "BOTTOM", "UTILITY"].into_iter().filter(|l| *l != open).map(|l| (None, l)).collect(); println!("{open}: {:?}", short_of(&others)); }
    assert!(short_of(&[]).is_none());
    // Only a good reason among others: it can't make a bad champion the best one.
    let need = |c: i64| (c == 2).then_some((0.029, "magic"));
    let at = |champ, place| Rate { tier: Some(2), place, ..r(champ, 100_000, 50_000) };
    let v = |place: i64, foe| picks(&[at(1, 1), at(2, place), at(3, 50)], foe, |_| true, need, 2);
    assert_eq!((v(20, None)[0].champ, v(20, None)[0].why.as_str(), v(40, None)[0].champ), (2, "Your team needs magic damage", 1));
    assert_eq!(v(20, Some(("Caitlyn", &[r(2, 6000, 3300)][..])))[0].why, "Beats Caitlyn, and your team needs magic damage");
}

#[test]
fn bans_cover_your_lane_and_the_rest_of_the_team() {
    let t = |champ, tier, games, wins| Rate { tier: Some(tier), ..r(champ, games, wins) };
    let tiers: Tiers = [("UTILITY".to_string(), vec![t(1, 1, 90_000, 46_000), t(2, 3, 60_000, 31_000), t(3, 1, 40_000, 20_100), t(9, 1, 40, 40), t(7, 2, 50_000, 25_500)]),
        ("JUNGLE".to_string(), vec![t(4, 0, 50_000, 26_000), t(1, 1, 80_000, 42_000), t(5, 2, 90_000, 46_500)]), ("MIDDLE".to_string(), vec![t(6, 1, 90_000, 46_000), t(4, 1, 30_000, 15_500)])].into();
    let ids = |b: &[Ban]| b.iter().map(|b| b.champ).collect::<Vec<_>>();
    let [lane, team] = bans(&tiers, "UTILITY", None, |c| c != 3, 2);
    assert_eq!((ids(&lane), ids(&team)), (vec![1, 7], vec![4, 6]), "by tier, never one that is banned or hardly played, and nobody twice");
    assert_eq!((lane[0].grade, team[0].grade, team[0].role.as_str()), ('S', 'S', "JUNGLE"));
    // What beats your champion is worth more than its tier.
    let [lane, _] = bans(&tiers, "UTILITY", Some(("Lux", &[r(1, 5000, 2600), r(2, 5000, 2250)])), |_| true, 2);
    assert_eq!((lane[0].champ, lane[0].why.as_str(), lane[0].games, lane[1].champ), (2, "Beats Lux", 5000, 1));
    // No lane yet: no lane list, and the best of all lanes for the team.
    let [lane, team] = bans(&tiers, "", None, |_| true, 3);
    assert_eq!((lane.len(), ids(&team)), (0, vec![4, 1, 6]));
}

#[test]
fn rune_choices_have_different_keystones() {
    let s = |k: i64, x: i64, games, wins| RuneStat { page: RunePage { primary: 1, sub: 2, perks: vec![k, x, 3, 4, 5, 6, 7, 8, 9] }, games, wins };
    let out = runes(Some(&s(10, 1, 40_000, 20_400)), &[s(10, 2, 2000, 1000), s(20, 1, 1500, 810), s(30, 1, 40, 40)], 3);
    assert_eq!(out.iter().map(|x| (x.0.page.perks[0], x.1)).collect::<Vec<_>>(), vec![(20, true), (10, false)], "40 lucky games are not a rune choice");
}

#[test]
fn reads_opgg_answers() {
    let t = "class A: name,list,nested\nclass B: x,y\n\nA(\"Kai'Sa (\\\"K\\\"), ok\",[1,-2.5,null],B(true,[B(1,[]),B(2,[3])]))\nOP.GG page: https://op.gg";
    assert_eq!(opgg::parse(t).unwrap(), json!({ "name": "Kai'Sa (\"K\"), ok", "list": [1, -2.5, null], "nested": { "x": true, "y": [{ "x": 1, "y": [] }, { "x": 2, "y": [3] }] } }));
    for bad in ["", "class A: x\n\nA(1", "Nope(1)", "A(", "<html>busy</html>", "class A: x\nA(\"é"] { assert!(opgg::parse(bad).is_err(), "{bad}"); }
}

#[test]
fn lanes_are_worked_out_together() {
    let mut t = Tiers::new();
    let mut put = |c: i64, l: &str, role: f64| t.entry(l.into()).or_default().push(Rate { champ: c, games: 1, wins: 0, role, ..Default::default() });
    put(1, "MIDDLE", 0.95); put(2, "MIDDLE", 0.6); put(2, "TOP", 0.38); put(3, "UTILITY", 0.9); put(4, "BOTTOM", 0.97); put(5, "JUNGLE", 0.8); put(5, "TOP", 0.15);
    assert_eq!(lanes(&[2], &t), ["MIDDLE"]);
    assert_eq!(lanes(&[2, 1, 3, 4, 5], &t), ["TOP", "MIDDLE", "UTILITY", "BOTTOM", "JUNGLE"], "the mid main pushes the flexible pick to top");
    assert_eq!(lanes(&[], &t).len(), 0);
    assert_eq!((main_lane(2, &t), main_lane(9, &t), main_lane(2, &Tiers::new())), ("MIDDLE", "", ""), "no lane is made up");
}

#[test]
fn nothing_is_asked_without_a_lane() {
    let o = Opgg::new("test");
    assert!(o.claim(vec![Want::build(false, "", 53), Want::lane("", 53, 89)]).is_empty(), "it would fail and look as if OP.GG were down");
    assert_eq!(o.claim(vec![Want::build(true, "", 53), Want::build(false, "UTILITY", 53)]).len(), 2);
}

/// Talks to OP.GG, a handful of requests.
#[test]
fn opgg_really_answers() {
    let s = statics();
    let o = Opgg::new("test");
    tokio::runtime::Runtime::new().unwrap().block_on(async {
        let (ahri, aram, blitz, lane) = (Want::build(false, "MIDDLE", 103), Want::build(true, "", 99), Want::build(true, "", 53), Want::lane("MIDDLE", 103, 238));
        for w in o.claim(vec![Want::Tiers, ahri.clone(), aram.clone(), blitz.clone(), lane.clone(), ahri.clone()]) { assert!(o.fetch(&s, &w).await, "{w:?}"); }
        assert!(o.claim(vec![Want::Tiers, ahri.clone()]).is_empty(), "nothing is asked twice");
        let t = o.tiers();
        assert!(LANES.iter().all(|l| t[l.0].len() > 25));
        let p = placed(&t);
        assert!(p.len() == t.values().map(Vec::len).sum::<usize>() && "SABCD".chars().all(|g| p.iter().any(|x| x.grade == g)) && p.iter().any(|x| x.picked > 0.0 && x.banned > 0.0), "every champion has a tier");
        assert_eq!(lanes(&[122, 64, 103, 51, 412], &t), ["TOP", "JUNGLE", "MIDDLE", "BOTTOM", "UTILITY"]);
        for w in [&ahri, &aram, &blitz] {
            let b = o.build(w).unwrap();
            assert!(b.rank > 0 && b.rank <= 200);
            assert_eq!(b.spells.len(), 2, "summoner spells");
            assert!(["AP", "AD", "BOTH"].contains(&b.damage.as_str()));
            assert!(!combos(&b.combos).is_empty(), "{:?}", b.combos);
            println!("{} games, {:.3}, {:?}, skills {}", b.games, b.rate, b.items.iter().map(|i| s.items[i].name.as_str()).collect::<Vec<_>>(), b.skills);
            assert!(!b.start.is_empty() && b.games > 1000 && b.items.len() == 6 && b.skills.len() >= 15 && b.runes.unwrap().page.perks.len() == 9);
        }
        let l = o.lane(&lane).unwrap();
        println!("{} counters, {} rune pages, {} items, tip: {}", l.counters.len(), l.runes.len(), l.used.len(), l.tip);
        assert!(l.counters.len() > 20 && !l.runes.is_empty() && l.used.len() >= 10);
        assert!(l.trend.len() >= 5 && l.trend.iter().all(|p| (0.4..0.6).contains(&p.rate) && p.picked > 0.0 && p.name.starts_with("2")) && l.lengths.len() >= 4, "{:?} {:?}", l.trend, l.lengths);
        let b = o.build(&ahri).unwrap();
        assert!(b.with.iter().any(|m| m.role == "JUNGLE") && b.with.iter().all(|m| m.role != "MIDDLE" && m.games > 0), "{:?}", b.with);
    });
}

#[test]
fn fed_jinx_gets_three_different_answers() {
    let s = statics();
    let me = Fighter { champ: 53, items: vec![1031], level: 11, gold: 2000, ..Default::default() };
    let f = |champ, items: Vec<i64>, kills, deaths| Fighter { champ, gold: items.iter().map(|i| s.items[i].gold).sum(), items, level: 11, kills, deaths, ..Default::default() };
    let foes = [f(222, vec![3031, 3046, 3006], 9, 1), f(16, vec![1001], 0, 5), f(99, vec![3020], 2, 4)];
    let (t, buys) = counter_items(&s, &me, &foes, &HashMap::new(), 12);
    let t = t.unwrap();
    assert!(t.champ == 222 && t.ahead, "{t:?}");
    for b in &buys { println!("{} ({}): {}", s.items[&b.item].name, b.gold, b.why); }
    assert_eq!(buys.len(), 3);
    assert_eq!(buys.iter().map(|b| &b.why).collect::<HashSet<_>>().len(), 3, "reasons should differ");
    assert!(buys.iter().all(|b| s.items[&b.item].maps.contains(&12)));
}

#[test]
fn a_known_build_still_leaves_room_for_answers() {
    let s = statics();
    let me = Fighter { champ: 53, level: 11, ..Default::default() };
    let foes = [Fighter { champ: 222, items: vec![3031, 3046, 3006], gold: 7300, level: 11, kills: 9, ..Default::default() }];
    let usual: HashMap<i64, f64> = [(3190, 0.76), (3050, 0.41), (3009, 0.7), (3109, 0.21)].into();
    let (_, buys) = counter_items(&s, &me, &foes, &usual, 11);
    let names: Vec<_> = buys.iter().map(|b| s.items[&b.item].name.as_str()).collect();
    println!("{buys:?}");
    assert!(names.contains(&"Randuin's Omen") && !names.contains(&"Boots of Swiftness"), "{names:?}");
}

#[test]
fn magic_threat_gets_magic_resist() {
    let s = statics();
    let me = Fighter { champ: 54, level: 9, ..Default::default() };
    let foes = [Fighter { champ: 45, items: vec![3089, 3020], gold: 5000, level: 12, kills: 8, ..Default::default() }];
    let (_, buys) = counter_items(&s, &me, &foes, &HashMap::new(), 11);
    assert!(s.items[&buys[0].item].tags.iter().any(|t| t == "SpellBlock"), "{buys:?}");
}

#[test]
fn skill_order_follows_winning_games() {
    let seqs = vec!["QEWQQRQEQEREEWW".to_string(); 3];
    assert_eq!(next_skill(54, &seqs, [0, 0, 0, 0], 1), Some('Q'));
    assert_eq!(next_skill(54, &seqs, [1, 0, 1, 0], 3), Some('W'));
    assert_eq!(next_skill(54, &seqs, [3, 1, 1, 0], 6), Some('R'));
    assert_eq!(next_skill(54, &seqs, [5, 4, 5, 3], 18), Some('W'), "past the end of the list, only one is left");
    assert_eq!(next_skill(54, &seqs, [1, 0, 0, 0], 1), None, "nothing to spend");
    // Shown ahead of time: the same question for one level higher.
    assert_eq!(next_skill(54, &seqs, [3, 1, 1, 0], 5 + 1), Some('R'));
    assert_eq!(next_skill(54, &seqs, [5, 5, 5, 3], 18 + 1), None, "everything is maxed");
}

#[test]
fn augments_fit_the_champion() {
    let s = statics();
    let grade = |c: &str, a: &str| rate_augment(champ(&s, c), s.augments.iter().find(|x| x.name == a).unwrap_or_else(|| panic!("{a}")));
    assert_eq!(grade("Blitzcrank", "Courage of the Colossus").grade, 'S');
    assert_eq!(grade("Jinx", "Typhoon").grade, 'A');
    assert_eq!(grade("Lux", "Soul Siphon").grade, 'C');
    assert_eq!(grade("Garen", "All For You").grade, 'C');
    assert_eq!(grade("Yasuo", "All For You").grade, 'C');
    assert_eq!((grade("Blitzcrank", "All For You").grade, grade("Soraka", "All For You").grade), ('C', 'S'));
    assert_ne!(grade("Jinx", "Tormentor").grade, 'S');
}

fn word(t: &str, x: f64, y: f64) -> Word { Word { text: t.into(), x, y, w: t.len() as f64 * 12.0, h: 22.0 } }

#[test]
fn finds_cards_even_wrapped_or_misread() {
    let a = augments();
    let w = vec![word("Goliath", 300.0, 300.0), word("Courage", 800.0, 300.0), word("of", 896.0, 300.0), word("the", 932.0, 300.0), word("Colossus", 830.0, 330.0),
        word("Maglc", 1300.0, 301.0), word("Missile", 1370.0, 301.0), word("Become", 260.0, 420.0), word("large", 340.0, 420.0)];
    let o = find_offers(&w, &a);
    let names: Vec<&str> = o.iter().map(|o| a.iter().find(|x| x.id == o.id).unwrap().name.as_str()).collect();
    assert_eq!(names, ["Goliath", "Courage of the Colossus", "Magic Missile"]);
    assert!(find_offers(&w[7..], &a).is_empty());
    let twice = [w[0].clone(), w[5].clone(), w[6].clone(), word("Goliath", 1000.0, 320.0)];
    assert_eq!(find_offers(&twice, &a).len(), 2, "a card that mentions another one is not a third card");
    assert!(find_offers(&[word("Goliath", 300.0, 300.0)], &a).is_empty(), "one word in chat is not an offer");
    let mid = |t: &str, x: f64, y: f64| word(t, x - t.len() as f64 * 6.0, y);
    let new = |x: f64, y: f64| find_offers(&[mid("Brandnewcard", -409.0, 500.0), mid("Goliath", x, 500.0), mid("Anothernewone", 409.0, y)], &a).len();
    assert_eq!((new(0.0, 502.0), new(0.0, 620.0), new(120.0, 502.0)), (1, 0, 0), "cards too new to be known don't hide the letter of the one beside them, but a name anywhere else is no card");
    assert_eq!(find_offers(&[word("Go1iath", 300.0, 300.0), word("Maglc", 700.0, 300.0), word("Mlssi1e", 770.0, 300.0)], &a).len(), 2, "l, i and 1 look the same");
    let mut same: HashMap<String, String> = HashMap::new();
    for x in &a { let n = x.name.to_lowercase(); assert_eq!(*same.entry(n.replace(['i', '1'], "l").replace('0', "o")).or_insert(n.clone()), n, "two cards that only differ in letters that look the same"); }
}

#[test]
fn items_in_the_shop_are_not_cards() {
    let s = statics();
    let id = |name: &str| s.augments.iter().find(|a| a.name == name).unwrap().id;
    let offer = |names: &[&str]| names.iter().zip([-409.0, 0.0, 409.0]).map(|(n, x)| Offer { id: id(n), x, y: 500.0 }).collect::<Vec<_>>();
    let shop = |names: &[&str]| is_shop(&offer(names), |id| s.sold(id));
    assert!(s.sold(id("The Brutalizer")) && !s.sold(id("Goliath")));
    assert!(shop(&["The Brutalizer"]) && shop(&["The Brutalizer", "Wooglet's Witchcap"]), "items with the name of an augment");
    assert!(!shop(&["The Brutalizer", "Goliath"]) && !shop(&["Goliath"]), "no item is called Goliath");
    assert!(!shop(&["The Brutalizer", "Wooglet's Witchcap", "Cruelty"]), "three in a row are cards");
    // What the shop looked like to Peel before: the name of an item, and any other text on the same line.
    let line = [word("The", 300.0, 420.0), word("Brutalizer", 342.0, 420.0), word("Black", -250.0, 421.0), word("Cleaver", -184.0, 421.0)];
    assert!(find_offers(&line, &s.augments).is_empty());
}

#[test]
fn mayhem_cards_of_every_kind_are_known() {
    let card = |id: i64, name: &str| json!({ "id": id, "nameTRA": name, "rarity": "kSilver", "augmentSmallIconPath": "" });
    let known = read_augments(&json!([card(38, "Goliath"), card(2131, "Don't Change the Channel"), card(3176, "   "), card(7014, "Ragebait")]));
    assert_eq!(known.iter().map(|a| a.id).collect::<Vec<_>>(), [2131, 7014], "Arena's and nameless ones are left out");
}

#[test]
fn letters_stay_while_you_choose_and_follow_a_reroll() {
    use peel_lib::vision::{Hand, Offer};
    let o = |id: i64, x: f64| Offer { id, x, y: 500.0 };
    let ids = |h: Vec<Offer>| h.iter().map(|o| o.id).collect::<Vec<_>>();
    let mut h = Hand::default();
    assert_eq!(ids(h.step(vec![o(1, -409.0), o(2, 0.0)], 0.0)), [1, 2], "shown at the first look");
    assert_eq!(ids(h.step(vec![o(1, -409.0), o(2, 0.0), o(3, 409.0)], 0.1)), [1, 2, 3]);
    let seen = h.step(vec![o(3, 404.0), o(1, -413.0)], 0.2);
    assert_eq!((ids(seen.clone()), seen[0].x, seen[2].x), (vec![1, 2, 3], -409.0, 409.0), "a name missed once keeps its letter, and none of them trembles");
    assert_eq!(ids(h.step(vec![o(1, -409.0), o(9, 12.0), o(3, 409.0)], 0.3)), [1, 9, 3], "rerolled");
    assert_eq!(ids(h.step(vec![o(1, -409.0), o(9, 12.0)], 1.35)), [1, 9], "one that can't be read for a second loses its letter");
    assert_eq!(ids(h.step(vec![], 1.45)), [1, 9]);
    assert!(h.step(vec![], 1.65).is_empty() && h.is_empty(), "gone soon after the cards are");
    let top = |ys: [f64; 2]| card_top(&ys.map(|y| Offer { id: 1, x: 0.0, y }));
    assert_eq!((top([500.0, 473.0]), top([600.0, 604.0])), (CARD_TOP, 335.0), "the letters go along when a new patch moves the cards");
}

#[test]
fn short_words_stay_on_their_line() {
    let a = augments();
    let w = |t: &str, x: f64, y: f64, w: f64, h: f64| Word { text: t.into(), x, y, w, h };
    // Measured the way Windows reports them: "of" and "the" sit lower or higher than their neighbours.
    let o = find_offers(&[w("Colossus", 480.0, 344.0, 78.0, 18.0), w("Courage", 385.0, 345.0, 72.0, 21.0), w("of", 461.0, 343.0, 16.0, 15.0), w("the", 440.0, 344.0, 17.0, 16.0),
        w("Goliath", 766.0, 344.0, 68.0, 18.0)].map(|mut x| { if x.text == "the" { x.x = 480.0; x.w = 28.0 } if x.text == "Colossus" { x.x = 514.0 } x }), &a);
    assert_eq!(o.len(), 2, "{o:?}");
}

#[test]
fn live_game_is_parsed() {
    let s = statics();
    let p = |id: &str, champ: &str, team: &str, items: serde_json::Value| json!({"riotId": id, "rawChampionName": format!("game_character_displayname_{champ}"), "championName": champ, "team": team, "level": 9, "isDead": false, "items": items, "scores": {"kills": 3, "deaths": 1, "assists": 4}, "position": ""});
    let l = live::parse(&json!({"activePlayer": {"riotId": "A#1", "level": 9, "abilities": {"Q": {"abilityLevel": 3}, "W": {"abilityLevel": 1}, "E": {"abilityLevel": 3}, "R": {"abilityLevel": 1}}},
        "allPlayers": [p("A#1", "Blitzcrank", "CHAOS", json!([{"itemID": 3075, "count": 1, "price": 450}])), p("B#1", "MonkeyKing", "ORDER", json!([]))],
        "gameData": {"gameMode": "KIWI", "mapNumber": 12, "gameTime": 300.0}}), &s).unwrap();
    assert_eq!((l.players[0].champ, l.players[0].gold, l.players[0].me, l.players[0].ours), (53, 2450, true, true));
    assert_eq!((l.players[1].champ, l.players[1].ours, l.skills), (62, false, [3, 1, 3, 1]));
    assert!(l.started() && !live::Live { time: 0.03, ..l }.started(), "still on the loading screen");
}

/// Whatever answers on the game's port or as the client, an odd answer must not stop a loop.
#[test]
fn odd_answers_are_refused_or_tamed() {
    for odd in [json!([]), json!("x"), json!(5), json!(true), json!(null), json!({}), json!({"itemSets": 1})] { assert!(lcu::merge_sets(odd.clone(), &[]).is_none(), "{odd}"); }
    assert_eq!(lcu::merge_sets(json!({"itemSets": [{"title": "Mine"}]}), &[json!({"title": "Peel: Vi"})]).unwrap()["itemSets"].as_array().unwrap().len(), 2);
    let l = live::parse(&json!({"activePlayer": {"riotId": "A#1", "level": 9, "abilities": {"Q": {"abilityLevel": 3}, "R": {"abilityLevel": -1}}}, "allPlayers": [{"riotId": "A#1", "championName": "Vi", "team": "ORDER"}], "gameData": {"gameMode": "CLASSIC", "gameTime": 300.0}}), &statics()).unwrap();
    assert_eq!(l.skills, [3, 0, 0, 0]);
    next_skill(254, &["QWEQQRQWQWRWWEE".to_string()], l.skills, l.level);
}

#[test]
fn ability_plan_names_the_first_to_finish() {
    let p = |s: &str| { let p = skill_plan(54, s).unwrap(); (p.start.iter().collect::<String>(), p.max.iter().collect::<String>()) };
    assert_eq!(p("QEWQQRQEQEREEWW"), ("QEW".into(), "QEW".into()));
    assert_eq!(p("QEWEEREWEWRWWQQ"), ("QEW".into(), "EWQ".into()), "one early point in Q must not outrank W");
    assert!(skill_plan(54, "").is_none());
    let one = |s: &str| [s.to_string()];
    let walk = |champ: i64, seq: &str, free: i64| { let mut l = [0, 0, 0, free]; (1..=seq.len() as i64).map(|n| { let c = next_skill(champ, &one(seq), l, n).unwrap_or('-'); if let Some(k) = "QWER".find(c) { l[k] += 1; } c }).collect::<String>() };
    // Orders as OP.GG gives them. Udyr, Aphelios and Elise do not follow the usual rules.
    for (champ, seq, free) in [(54, "QEWQQRQEQEREEWW", 0), (77, "QRWEQQQEQEQEEEW", 0), (523, "QQQEQREQEQEREEW", 0), (60, "QWEQQRQWQWRWWEE", 1), (43, "QEWQQRQEQEREEWW", 1)] { assert_eq!(walk(champ, seq, free), seq, "champion {champ}"); }
}

#[test]
fn never_two_items_that_exclude_each_other() {
    let s = statics();
    // An armoured healer calls for exactly the two items that Lord Dominik's rules out.
    let foes = [Fighter { champ: 86, items: vec![3075, 3068, 3110], gold: 8000, level: 14, kills: 5, ..Default::default() }, Fighter { champ: 54, items: vec![3075, 3068], gold: 6000, level: 13, ..Default::default() }];
    let buys = |items: Vec<i64>| -> Vec<i64> { counter_items(&s, &Fighter { champ: 222, items, level: 13, ..Default::default() }, &foes, &HashMap::new(), 12).1.iter().map(|b| b.item).collect() };
    let (free, with) = (buys(vec![]), buys(vec![3036]));
    assert!([3033, 3036, 3071].iter().any(|i| free.contains(i)), "{free:?}");
    assert!(!with.is_empty() && !with.contains(&3033) && !with.contains(&3071), "{with:?}");
    assert!(buys(vec![3031, 3046, 3094, 3036, 3072, 3006]).is_empty(), "no room left");
}

#[test]
fn new_augments_are_known_but_not_judged() {
    let s = statics();
    let find = |n: &str| s.augments.iter().find(|a| a.name == n).unwrap_or_else(|| panic!("{n} is missing"));
    let ultra = find("Ultra Hydra");
    assert_eq!((ultra.rarity.as_str(), ultra.icon.starts_with("assets/ux/")), ("prismatic", true));
    // Its name says which item it needs, so that one can be judged. Bouncing Bees cannot.
    assert_eq!((rate_augment(champ(&s, "Malphite"), ultra).grade, rate_augment(champ(&s, "Yasuo"), ultra).grade), ('C', 'A'));
    assert_eq!(rate_augment(champ(&s, "Malphite"), find("Bouncing Bees")).grade, '?');
    assert_eq!(rate_augment(champ(&s, "Malphite"), find("Upgrade Stormsurge")).grade, 'C');
    assert_eq!(rate_augment(champ(&s, "Jinx"), find("Scoped Weapons")).grade, 'S');
    assert!(tier_list(champ(&s, "Malphite"), &s.augments).iter().all(|a| a.grade != '?'));
    let o = Opgg::new("test");
    let text = tokio::runtime::Runtime::new().unwrap().block_on(async { assert!(o.fetch(&s, &Want::Cards(54)).await); o.cards(54) });
    println!("{} augments, {} without text, OP.GG describes {} for Malphite", s.augments.len(), s.augments.iter().filter(|a| a.desc.is_empty()).count(), text.len());
    assert!(text.len() > 30 && text.values().all(|t| !t.contains('<')));
}

#[test]
fn augment_letters_go_by_the_champion() {
    let s = statics();
    let mayhem = |n: &str| s.augments.iter().filter(|a| card_key(&a.name) == card_key(n)).max_by_key(|a| a.id).unwrap_or_else(|| panic!("{n} is not in the game"));
    let on = |c: &str, a: &str| grade_augment(champ(&s, c), mayhem(a));
    let row = |a: &str| ["Brand", "Malphite", "Soraka", "Yasuo"].map(|c| on(c, a).grade).iter().collect::<String>();
    // The very same card, on a mage, a tank, a healer and a fighter. Read on patch 26.24: change these when a new patch changes them.
    assert_eq!((row("Infernal Conduit"), row("Tank Engine"), row("It's Critical")), ("SDDD".into(), "DSAD".into(), "DDDS".into()));
    assert!(!on("Brand", "Infernal Conduit").guess && on("Brand", "Infernal Conduit").why.is_empty());
    // Hardly anyone takes these on them, so there is no badge. That is always marked, and never beats a card with the same letter that people do take.
    let hug = on("Brand", "Group Hug");
    assert_eq!((hug.grade, hug.guess, hug.why.as_str()), ('D', true, "Champions like yours hardly ever take it"));
    // A few mages do take this one, so they say how good it is.
    assert_eq!((on("Brand", "All For You").why.as_str(), on("Soraka", "All For You").grade), ("It’s weak on champions like yours", 'S'));
    // Too new to have a badge on anyone: the text of the card has to do.
    let new = Augment { id: 9999, name: "Brand New Card".into(), rarity: "gold".into(), desc: "Your attacks deal critical damage".into(), ..Default::default() };
    assert_eq!((grade_augment(champ(&s, "Jinx"), &new).guess, grade_augment(champ(&s, "Jinx"), &Augment { desc: String::new(), ..new.clone() }).grade), (true, '?'));
    // A champion that came out after the pages were read gets what most champions have.
    let nobody = Champ { id: 99999, ..champ(&s, "Lux").clone() };
    let t = grade_augment(&nobody, mayhem("Transmute: Prismatic"));
    assert!(t.guess && t.why.ends_with("on most champions") && tier_list(&nobody, &s.augments).len() > 200, "{t:?}");
}

#[test]
fn every_champion_has_augment_badges() {
    let s = statics();
    let list: serde_json::Value = serde_json::from_str(include_str!("../data/augments.json")).unwrap();
    let cards: Vec<&str> = list["cards"].as_array().unwrap().iter().map(|n| n.as_str().unwrap()).collect();
    let mut keys: Vec<String> = cards.iter().map(|n| card_key(n)).collect(); keys.sort(); keys.dedup();
    assert_eq!(keys.len(), cards.len(), "two cards look the same");
    let known = |n: &str| s.augments.iter().any(|a| a.id >= 1000 && card_key(&a.name) == card_key(n));
    let strange: Vec<_> = cards.iter().filter(|n| !known(n)).collect();
    assert!(strange.len() < 5, "not in the game: {strange:?}");
    for c in s.champs.values() {
        let (mine, all) = (&list["champs"][c.id.to_string()], tier_list(c, &s.augments));
        let Some(mine) = mine.as_array() else { println!("{} came out after the pages were read", c.name); continue };
        assert_eq!((mine.len(), list["alike"][c.id.to_string()].as_array().unwrap().len()), (6, 15));
        // Every card of the page that the game knows is in the list once, none is a guess, and they stand in the page's order.
        let want: Vec<String> = mine.iter().flat_map(|t| t.as_array().unwrap()).map(|i| cards[i.as_u64().unwrap() as usize]).filter(|n| known(n)).map(card_key).collect();
        let mut got: Vec<_> = all.iter().map(|t| (t.place, card_key(&t.name))).collect(); got.sort();
        let twice = got.len() - want.len();
        got.dedup();
        assert_eq!(got.iter().map(|g| &g.1).collect::<Vec<_>>(), want.iter().collect::<Vec<_>>(), "{}", c.name);
        assert!(twice < 3 && all.iter().all(|t| !t.guess && t.grade != '?') && all.iter().any(|t| t.grade == 'S'), "{}: {twice}", c.name);
    }
}

#[test]
fn the_best_offered_card_is_marked() {
    let s = statics();
    let mark = |c: &str, names: &[&str]| -> Vec<bool> { best_cards(&names.iter().map(|n| grade_augment(champ(&s, c), s.augments.iter().filter(|a| card_key(&a.name) == card_key(n)).max_by_key(|a| a.id).unwrap()).place).collect::<Vec<_>>()) };
    let three = ["Tank Engine", "It's Critical", "Infernal Conduit"];
    assert_eq!((mark("Malphite", &three), mark("Yasuo", &three), mark("Brand", &three)), (vec![true, false, false], vec![false, true, false], vec![false, false, true]));
    // Two with the same letter: the one higher on the champion's list, and only that one.
    assert_eq!(mark("Brand", &["Magic Missile", "Infernal Conduit"]), [false, true]);
    assert_eq!(best_cards(&[4500, usize::MAX, 4020]), [false, false, true], "one that can't be judged is never the best");
    assert_eq!(best_cards(&[500, 500, 1003]), [true, true, false], "nothing tells the first two apart");
    assert_eq!((best_cards(&[900, 900]), best_cards(&[usize::MAX; 2]), best_cards(&[])), (vec![false; 2], vec![false; 2], vec![]));
}

#[test]
fn the_card_list_is_ordered_and_complete() {
    let s = statics();
    let best = tier_list(champ(&s, "Malphite"), &s.augments);
    for r in ["silver", "gold", "prismatic"] {
        let row: Vec<_> = best.iter().filter(|a| a.rarity == r).collect();
        let order: Vec<usize> = row.iter().map(|a| "SABCD".find(a.grade).unwrap()).collect();
        assert!(order.is_sorted() && order.len() > 30, "{r}: best first: {order:?}");
        let mut names: Vec<_> = row.iter().map(|a| &a.name).collect(); names.sort(); names.dedup();
        assert_eq!(names.len(), row.len(), "no card twice");
    }
    assert!(best.iter().all(|a| a.name != "Hat on a Hat"), "not in the game's Mayhem list");
    let kit = |n: &str| champ(&s, n).kit.clone();
    assert!(kit("Malphite").len() == 5 && kit("Ahri").iter().all(|k| !k.name.is_empty() && !k.text.contains('<') && k.icon.ends_with(".png")));
    assert!(kit("Ahri")[1].cost.ends_with(" mana") && !kit("Ahri")[1].cooldown.is_empty() && kit("Ahri")[0].cost.is_empty() && kit("Ahri")[0].cooldown.is_empty(), "{:?}", kit("Ahri"));
    assert!(kit("Garen").iter().all(|k| k.cost.is_empty()), "Garen pays nothing: {:?}", kit("Garen"));
}

fn session(mine_second: bool) -> serde_json::Value {
    let p = |id: &str, champ: i64, party: i64| json!({ "puuid": id, "championId": champ, "teamParticipantId": party, "selectedPosition": "NONE" });
    let (a, b) = (json!([p("me", 54, 7), p("duo", 222, 7), p("solo", 0, 9)]), json!([p("x", 777, 1), p("y", 99, 2), { "championId": 1, "puuid": "" }]));
    json!({ "gameData": { "teamOne": if mine_second { &b } else { &a }, "teamTwo": if mine_second { &a } else { &b }, "playerChampionSelections": [{ "puuid": "solo", "championId": 16 }] } })
}

#[test]
fn loading_screen_knows_both_teams() {
    for second in [false, true] {
        let t = lobby::people(&session(second), "me");
        assert_eq!(t.iter().map(|p| (p.champ, p.ours, p.group)).collect::<Vec<_>>(), [(54, true, 1), (222, true, 1), (16, true, 0), (777, false, 0), (99, false, 0), (1, false, 0)]);
        assert!(t[0].me && t[5].bot);
    }
    let mut s = session(false); s["gameData"]["playerChampionSelections"][0]["spell1Id"] = json!(4); s["gameData"]["playerChampionSelections"][0]["spell2Id"] = json!(32);
    let t = lobby::people(&s, "me");
    assert!(t[2].spells == [4, 32] && t[0].spells.is_empty() && t[5].spells.is_empty());
    assert!(lobby::people(&session(false), "someone else").is_empty(), "watching is not playing");
    assert!(lobby::people(&json!({}), "me").is_empty());
}

#[test]
fn the_previous_game_is_not_this_one() {
    let mut s = session(false);
    s["gameData"]["gameId"] = json!(7);
    let t = lobby::people(&s, "me");
    assert!(lobby::is_old(&s, 7, &t, 54), "the same champion twice in a row, but still the last game's number");
    assert!(lobby::is_old(&s, 6, &t, 53) && !lobby::is_old(&s, 6, &t, 54) && !lobby::is_old(&s, 0, &t, 0));
}

/// The mode as the client's session tells it.
fn now(mode: &str) -> lobby::Now {
    let (id, kind) = match mode { "rift" => (420, "CLASSIC"), "aram" => (450, "ARAM"), "mayhem" => (2400, "KIWI"), "arena" => (1750, "CHERRY"), "classic" => (4300, "CLASSIC"), _ => (900, "URF") };
    let n = lobby::Now::of(&json!({ "gameData": { "queue": { "id": id, "gameMode": kind } } }));
    assert_eq!(n.mode, mode);
    n
}

/// Arena has six or eight teams, and the client puts all players in two lists.
#[test]
fn arena_has_no_two_sides() {
    let p = |i: i64, party: i64| json!({ "puuid": format!("p{i}"), "championId": 100 + i, "teamParticipantId": party });
    let session = |parties: [i64; 18]| { let v: Vec<_> = parties.iter().zip(0..).map(|(g, i)| p(i, *g)).collect(); json!({ "gameData": { "queue": { "id": 1750, "gameMode": "CHERRY" }, "teamOne": v[..9], "teamTwo": v[9..] } }) };
    let look = |parties| lobby::people(&session(parties), "p4").iter().map(|p| (p.champ, p.ours, p.group)).collect::<Vec<_>>();
    // You queued with someone from the other list. Two others did together, and so did four, who can't all be in one team.
    let t = look([1, 2, 3, 30, 9, 20, 5, 6, 7, 30, 30, 9, 20, 10, 11, 12, 13, 30]);
    assert_eq!((t.len(), &t[..8]), (18, &[(104, true, 1), (111, true, 1), (103, false, 1), (109, false, 1), (110, false, 1), (117, false, 1), (105, false, 2), (112, false, 2)][..]));
    assert!(t[8..].iter().all(|p| p.2 == 0 && !p.1));
    // Alone, or with nothing known: everyone else is an opponent. One number for a whole half is nothing known either.
    for all in [[0; 18], [7; 18], std::array::from_fn(|i| 1 + i as i64 / 9)] { let t = look(all); assert!(t.len() == 18 && t[0] == (104, true, 0) && t[1..].iter().all(|p| !p.1 && p.2 == 0), "{t:?}"); }
    // Everyone in one list, too.
    let mut s = session([0; 18]); let two = s["gameData"]["teamTwo"].take(); s["gameData"]["teamOne"].as_array_mut().unwrap().extend(two.as_array().unwrap().clone());
    assert_eq!(lobby::people(&s, "p4").len(), 18);
    // Whoever picked nothing, while the others did, isn't in this game.
    s["gameData"]["playerChampionSelections"] = (0..17).map(|i| json!({ "puuid": format!("p{i}"), "championId": 100 + i })).collect();
    assert_eq!(lobby::people(&s, "p4").len(), 17);
}

/// Reading further back can bring enough games of the mode. What was said about the champion before that came from other modes.
#[test]
fn a_record_from_another_mode_does_not_stay() {
    let g = |queue: i64, mode: &str, champ: i64, win: bool| json!({ "queueId": queue, "gameMode": mode, "gameDuration": 1200, "participants": [{ "championId": champ, "stats": { "win": win } }] });
    let first: Vec<_> = (0..20).map(|i| if i < 3 { g(2400, "KIWI", 2, true) } else { g(420, "CLASSIC", 1, i < 15) }).collect();
    let more = [first.clone(), vec![g(2400, "KIWI", 2, false); 4]].concat();
    let look = |mode: &str, pages: &[&Vec<serde_json::Value>]| { let mut p = Person { champ: 1, ..Default::default() }; for v in pages { p.learn(&lobby::read_recent(v, 1, &now(mode)).unwrap(), None, &now(mode)); } (p.recent, p.alike, p.on) };
    assert_eq!(look("mayhem", &[&first]), (Some([15, 20]), false, None), "all modes together, and nothing about the champion here");
    assert_eq!(look("mayhem", &[&first, &more]), (Some([3, 7]), true, None));
    assert_eq!(look("rift", &[&first]), (Some([12, 17]), true, Some([12, 17])));
    // On the Rift, too: four games there on another champion, then a fifth.
    let few: Vec<_> = (0..20).map(|i| if i < 4 { g(420, "CLASSIC", 2, true) } else { g(2400, "KIWI", 1, true) }).collect();
    let then = [few.clone(), vec![g(420, "CLASSIC", 2, false)]].concat();
    assert_eq!((look("rift", &[&few]).2, look("rift", &[&few, &then])), (Some([16, 16]), (Some([4, 5]), true, None)));
    // This season's ranked record is worth more than the last games.
    let mut p = Person { champ: 1, ranked: true, on: Some([30, 50]), ..Default::default() }; p.learn(&lobby::read_recent(&first, 1, &now("rift")).unwrap(), None, &now("rift"));
    assert_eq!((p.on, p.recent), (Some([30, 50]), Some([12, 17])));
}

/// They say nothing about another mode.
#[test]
fn ranked_records_are_for_the_rift_only() {
    assert_eq!(["rift", "aram", "mayhem", "arena", "classic", "other"].map(|m| now(m).ranked()), [true, false, false, false, false, false]);
}

/// In Arena, One for All and Swiftplay a champion can be there more than once.
#[test]
fn the_same_champion_twice_is_told_apart_by_name() {
    let p = |champ: i64, name: &str, ours: bool, wins: i64| Person { champ, name: name.into(), ours, points: Some(20_000), alike: true, recent: Some([wins, 20]), ..Default::default() };
    let say = |t: &[Person], mode: &str| lobby::lines(t, &now(mode), |c| format!("#{c}")).into_iter().map(|l| format!("{} ({})", l.head, l.champ)).collect::<Vec<_>>();
    let mut t = vec![Person { me: true, ..p(80, "You", true, 10) }, p(102, "Ironwall", false, 16), p(102, "ninth tail", false, 4), p(7, "sunrise", false, 10)];
    assert_eq!(say(&t, "arena"), ["Watch out for Ironwall (102)", "Go for ninth tail (102)"]);
    t[2].champ = 80;
    assert_eq!(say(&t, "arena"), ["Watch out for #102 (102)", "Go for ninth tail (80)"], "you play that one yourself");
    assert_eq!(say(&t, "other"), ["Respect their #102 (102)", "Pressure their #80 (80)"], "theirs can only be one");
    t[2].champ = 102; t[1].on = Some([9, 12]);
    assert_eq!(lobby::lines(&t, &now("arena"), |c| format!("#{c}"))[0].why, "Top half in 9 of the last 12 Arenas on it");
}

/// Every mode says what counts there, and nothing that doesn't.
#[test]
fn each_mode_has_its_own_facts() {
    let g = |queue: i64, mode: &str, damage: i64, taken: i64, deaths: i64, place: i64| json!({ "queueId": queue, "gameMode": mode, "gameDuration": 1200, "participants": [{ "championId": 1, "timeline": { "lane": "TOP", "role": "SOLO" },
        "stats": { "win": place < 4, "totalDamageDealtToChampions": damage, "totalDamageTaken": taken, "deaths": deaths, "visionScore": 60, "subteamPlacement": place } }] });
    let many = |n: usize, x: serde_json::Value| vec![x; n];
    // Mayhem deals more damage than ARAM, so only the record is shared.
    let mixed = [many(5, g(2400, "KIWI", 60_000, 60_000, 10, 0)), many(4, g(450, "ARAM", 20_000, 20_000, 10, 0)), many(11, g(420, "CLASSIC", 9_000, 9_000, 2, 0))].concat();
    let (m, a, r) = (lobby::read_habits(&mixed, 1, &now("mayhem")).unwrap(), lobby::read_habits(&mixed, 1, &now("aram")).unwrap(), lobby::read_habits(&mixed, 1, &now("rift")).unwrap());
    assert_eq!((m.games, m.seen, m.lane.as_str(), m.style.as_ref().unwrap().damage, a.games, a.style.is_none(), r.lane.as_str()), (9, 20, "", 3000.0, 9, true, "TOP"));
    assert_eq!(lobby::read_habits(&mixed, 1, &now("classic")).unwrap().lane, "TOP", "League Classic has the same lanes");
    // Teams of two and of three are other games, but a first place is a first place.
    let arena = [many(3, g(1700, "CHERRY", 10_000, 10_000, 4, 1)), many(6, g(1750, "CHERRY", 40_000, 40_000, 8, 5))].concat();
    let h = lobby::read_habits(&arena, 1, &now("arena")).unwrap();
    assert_eq!((h.games, h.firsts, h.style.clone().unwrap().damage), (9, 3, 2000.0));

    let style = lobby::Style { damage: 600.0, taken: 600.0, deaths: 5.0, vision: 3.0 };
    let usual = lobby::Habits { games: 12, seen: 20, on: 1, style: Some(style.clone()), ..Default::default() };
    let mut t: Vec<Person> = (1..=10).map(|champ| Person { champ, ours: champ < 6, points: Some(20_000), tier: 4, rank: "Gold II".into(), alike: true, recent: Some([10, 20]), habits: Some(usual.clone()), ..Default::default() }).collect();
    t[0].habits = Some(lobby::Habits { style: Some(lobby::Style { taken: 900.0, deaths: 7.0, ..style }), ..usual.clone() });
    t[1].habits = Some(lobby::Habits { games: 2, seen: 20, style: None, ..usual.clone() });
    t[2].habits = Some(lobby::Habits { firsts: 4, ..usual.clone() }); t[2].streak = 5;
    let c = |mode: &str| lobby::chips(&t, &now(mode), |c| format!("#{c}"))[..3].iter().map(|v| v.iter().map(|c| c.text.clone()).collect::<Vec<_>>().join(", ")).collect::<Vec<_>>();
    assert_eq!(c("mayhem"), ["Dies a lot, Soaks up damage", "Rarely plays ARAM", "Won the last 5"]);
    assert_eq!(c("arena"), ["Dies a lot, Soaks up damage", "Rarely plays Arena", "First in 4 of 12"]);
    assert_eq!(c("rift"), ["Dies a lot, Great vision", "", "Won the last 5, Great vision"]);
    assert_eq!(c("other"), ["Dies a lot, Soaks up damage", "", "Won the last 5"], "a mode that comes and goes: everyone rarely plays it");

    let say = |t: &[Person], mode: &str| lobby::lines(t, &now(mode), |c| format!("#{c}")).into_iter().map(|l| format!("{}: {}", l.head, l.why)).collect::<Vec<_>>();
    let mut t: Vec<Person> = t.into_iter().map(|p| Person { streak: 0, ..p }).collect();
    t[5].recent = Some([15, 20]); t[6].recent = Some([5, 20]); t[7].recent = Some([5, 6]); t[1].recent = Some([14, 20]); t[8].tier = 9; t[8].rank = "Grandmaster".into();
    assert_eq!(say(&t, "aram"), ["Respect their #6: Won 15 of the last 20 ARAMs", "Pressure their #7: Won 5 of the last 20 ARAMs", "Play around your #2: Won 14 of the last 20 ARAMs"]);
    assert_eq!(say(&t, "arena"), ["Watch out for #6: Top half in 15 of the last 20 Arenas", "Go for #7: Top half in 5 of the last 20 Arenas"], "whom to play with is settled there");
    assert_eq!(say(&t, "rift"), ["Respect their #9: Grandmaster, above this game’s average"], "a rank counts only on the Rift");
    for p in &mut t { p.alike = false; }
    assert!(say(&t, "aram").is_empty(), "games of other modes are no reason");
}

#[test]
fn each_team_and_its_damage() {
    let g = |mode: &str, secs: i64, all: Vec<(i64, [i64; 3])>| json!({ "gameMode": mode, "gameDuration": secs, "participants": all.iter().map(|(c, d)| json!({ "championId": c, "stats": { "physicalDamageDealtToChampions": d[0], "magicDamageDealtToChampions": d[1], "trueDamageDealtToChampions": d[2] } })).collect::<Vec<_>>() });
    let mut known = damage::Learned::default();
    damage::learn(&mut known, &[g("KIWI", 1200, vec![(1, [18_000, 1_000, 1_000]), (2, [0, 40_000, 0]), (3, [0, 0, 0])]), g("CHERRY", 1200, vec![(1, [1, 0, 0])]), g("PRACTICETOOL", 1200, vec![(1, [1, 0, 0])]), g("KIWI", 200, vec![(1, [1, 0, 0])])]);
    assert_eq!(known.keys().collect::<Vec<_>>(), ["mayhem"], "Arena has other rules, and a remake or the Practice Tool says nothing");
    assert_eq!((known["mayhem"].len(), known["mayhem"][&1].kinds, known["mayhem"][&1].minutes), (2, [18_000.0, 1_000.0, 1_000.0], 20.0), "someone who did nothing doesn't count");
    for _ in 0..200 { damage::learn(&mut known, &[g("KIWI", 1200, vec![(1, [20_000, 0, 0]), (2, [0, 40_000, 0])])]); }
    let h = &known["mayhem"][&1];
    assert!(h.games <= 61.0 && h.kinds[1] < 200.0, "what an old patch said fades: {h:?}");

    let c = |id: i64, tag: &str, text: &str| (id, Champ { id, tags: vec![tag.into()], text: text.into(), attack: 5, magic: 5, ..Default::default() });
    let champs = std::collections::HashMap::from([c(1, "Marksman", "physical damage"), c(2, "Mage", "magic damage"), c(3, "Tank", "magic damage"), c(4, "Fighter", "physical damage")]);
    let p = |champ: i64, ours: bool, rank: &str| Person { champ, ours, rank: rank.into(), ..Default::default() };
    let team = |a: &[i64], b: &[i64]| a.iter().map(|c| p(*c, true, "")).chain(b.iter().map(|c| p(*c, false, ""))).collect::<Vec<_>>();
    let look = |t: &[Person], mode: &str, k: &damage::Learned| damage::sides(t, &now(mode), &champs, k);
    // Nothing learned yet: Riot's description has to do.
    let s = look(&team(&[1, 1, 4], &[2, 3, 2]), "mayhem", &Default::default());
    assert!(s[0].ours && s[0].kinds[0] > 0.7 && !s[1].ours && s[1].kinds[1] > 0.7, "{s:?}");
    assert_eq!((s[0].tip, s[1].tip), ("Expect them to buy armor.", "Magic resist goes a long way against them."));
    assert!(s.iter().all(|s| (s.kinds.iter().sum::<f64>() - 1.0).abs() < 1e-9 && (1..=10).contains(&s.damage)));
    // Number 2 does twice as much as number 1, so one of each is mostly magic.
    let s = look(&team(&[1, 1], &[1, 2]), "mayhem", &known);
    assert!(s[0].kinds[0] > 0.9 && (0.6..0.7).contains(&s[1].kinds[1]) && s[1].damage > s[0].damage, "{s:?}");
    assert_eq!(look(&team(&[4, 2], &[1, 2, 3, 4, 9]), "aram", &Default::default())[0].tip, "They can’t stop you with just one resist.");
    // Someone who builds the other way: their own games on it say so.
    let mut t = team(&[1], &[2]); let ap = |c: i64, mode: &str| g(mode, 1200, vec![(c, [2_000, 18_000, 0])]);
    t[0].hits = Some(damage::own(&vec![ap(1, "KIWI"), ap(1, "ARAM"), ap(2, "KIWI"), ap(1, "CLASSIC")], 1, &now("mayhem")));
    assert_eq!(t[0].hits.as_ref().unwrap().games, 2.0, "this champion, in ARAM and Mayhem");
    assert!(look(&t, "mayhem", &Default::default())[0].kinds[1] > 0.6);
    assert!(look(&t, "arena", &known).is_empty() && look(&[], "aram", &known).is_empty());

    let mut t = vec![p(1, true, "Gold II"), p(1, true, "Gold IV flex"), p(1, true, ""), p(1, false, "Diamond I"), p(1, false, "Grandmaster")];
    let ranks = |t: &[Person]| look(t, "aram", &known).into_iter().map(|s| (s.rank, s.ranked)).collect::<Vec<_>>();
    assert_eq!(ranks(&t), [("Gold III".into(), 2), ("Master".into(), 2)]);
    t[2].waiting = 2;
    assert_eq!(ranks(&t)[0], (String::new(), 0), "not before everyone's rank is in");
    assert_eq!(ranks(&team(&[1], &[2])), [("Unranked".into(), 0), ("Unranked".into(), 0)]);
    let mean = |r: &[&str]| lobby::average(r.iter().copied()).0;
    assert_eq!((mean(&["Iron IV"]), mean(&["Challenger"]), mean(&["Silver I", "Gold IV", "Gold IV"]), mean(&["Diamond I", "Master"]), mean(&["", ""])), ("Iron IV".into(), "Challenger".into(), "Gold IV".into(), "Master".into(), String::new()));
}

#[test]
fn player_records_are_read() {
    let q = |t: &str, tier: &str, d: &str| json!({ "queueType": t, "tier": tier, "division": d });
    let rank = |v: Vec<serde_json::Value>| lobby::read_rank(&json!({ "queues": v }));
    assert_eq!(rank(vec![q("RANKED_FLEX_SR", "GOLD", "II"), q("RANKED_SOLO_5x5", "DIAMOND", "I")]), ("Diamond I".into(), 7));
    assert_eq!(rank(vec![q("RANKED_FLEX_SR", "GOLD", "II"), q("RANKED_SOLO_5x5", "", "NA")]), ("Gold II flex".into(), 4));
    assert_eq!(rank(vec![q("RANKED_SOLO_5x5", "MASTER", "I")]).0, "Master");
    assert_eq!(rank(vec![]), (String::new(), 0));
    let g = |mode: &str, champ: i64, win: bool, remake: bool| json!({ "gameMode": mode, "gameDuration": 1500, "participants": [{ "championId": champ, "stats": { "win": win, "gameEndedInEarlySurrender": remake } }] });
    let h = [g("KIWI", 1, true, true), g("KIWI", 1, false, false), g("ARAM", 2, false, false), g("CLASSIC", 1, true, false), g("KIWI", 1, false, false), g("ARAM", 1, true, false), g("ARAM", 3, true, false)];
    let recent = |mode: &str| lobby::read_recent(&h, 1, &now(mode));
    assert_eq!(recent("aram"), Some(lobby::Recent { all: [2, 5], on: [1, 3], streak: -3, alike: true }), "remakes and other modes are left out");
    assert_eq!(recent("mayhem"), recent("aram"), "they count together");
    for mode in ["rift", "arena", "other"] { assert_eq!(recent(mode), Some(lobby::Recent { all: [3, 6], on: [2, 4], streak: -2, alike: false }), "{mode}: too few of those, so all count, and it says so"); }
    assert_eq!(lobby::read_recent(&[], 1, &now("aram")), None);
    // Further back only for someone who does play this. The remake is not a game.
    assert!(lobby::more(&h, &now("rift")) && !lobby::more(&h, &now("aram")) && !lobby::more(&h, &now("arena")) && lobby::more(&h[..3], &now("aram")));
    assert_eq!(lobby::read_mastery(&json!([{ "championId": 1, "championPoints": 9000 }]), 2), Some(0));
}

#[test]
fn loading_advice_needs_evidence() {
    let p = |champ: i64, ours: bool| Person { champ, ours, points: Some(20_000), tier: 4, rank: "Gold II".into(), ..Default::default() };
    let name = |c: i64| format!("#{c}");
    let even: Vec<Person> = (1..=5).map(|c| p(c, true)).chain((6..=10).map(|c| p(c, false))).collect();
    assert!(lobby::lines(&even, &now("rift"), name).is_empty());
    let mut t = even.clone();
    t[0] = Person { me: true, on: Some([90, 100]), ranked: true, ..p(1, true) };
    t[1] = Person { on: Some([30, 50]), ranked: true, ..p(2, true) };
    t[5] = Person { on: Some([62, 100]), ranked: true, ..p(6, false) };
    t[6] = Person { points: Some(100), ..p(7, false) };
    t[7] = Person { on: Some([3, 3]), ..p(8, false) };
    let l = lobby::lines(&t, &now("rift"), name);
    println!("{l:?}");
    assert_eq!(l.iter().map(|l| l.head.as_str()).collect::<Vec<_>>(), ["Respect their #6", "Pressure their #7", "Play around your #2"], "three lucky games and your own record are not news");
    assert_eq!((lobby::note(&t[6]), lobby::note(&t[5])), ("New to this champion".into(), String::new()));
}

/// Chips say only what the last games of the same kind show.
#[test]
fn chips_on_the_loading_screen_need_evidence() {
    let g = |mode: &str, champ: i64, lane: &str, role: &str, damage: i64, deaths: i64, vision: i64| json!({ "queueId": if mode == "KIWI" { 2400 } else { 420 }, "gameMode": mode, "gameDuration": 1800,
        "participants": [{ "championId": champ, "spell1Id": 4, "spell2Id": 14, "timeline": { "lane": lane, "role": role }, "stats": { "win": true, "totalDamageDealtToChampions": damage, "deaths": deaths, "visionScore": vision } }] });
    let sup: Vec<_> = (0..7).map(|_| g("CLASSIC", 89, "BOTTOM", "SUPPORT", 9000, 6, 90)).chain((0..5).map(|_| g("KIWI", 1, "NONE", "DUO", 90_000, 20, 0))).collect();
    let h = lobby::read_habits(&sup, 89, &now("rift")).unwrap(); let s = h.style.unwrap();
    assert_eq!((h.games, h.on, h.lane.as_str(), s.damage, s.deaths, s.vision), (7, 7, "UTILITY", 300.0, 2.0, 3.0), "Mayhem says nothing about a lane");
    let h = lobby::read_habits(&sup, 1, &now("mayhem")).unwrap();
    assert_eq!((h.games, h.on, h.lane.as_str(), h.style.unwrap().damage), (5, 5, "", 3000.0));
    let mixed: Vec<_> = ["TOP", "MIDDLE", "JUNGLE", "TOP", "BOTTOM", "MIDDLE", "TOP", "MIDDLE"].iter().map(|l| g("CLASSIC", 1, l, "SOLO", 1, 1, 1)).collect();
    assert_eq!(lobby::read_habits(&mixed, 1, &now("rift")).unwrap().lane, "", "someone who plays everywhere has no lane");
    assert!(lobby::read_habits(&[], 1, &now("rift")).is_none());

    let usual = |champ: i64, role: &str| Person { champ, role: role.into(), points: Some(20_000), habits: Some(lobby::Habits { games: 10, on: 1, lane: role.into(), style: Some(lobby::Style { damage: 600.0, taken: 600.0, deaths: 2.0, vision: 0.7 }), ..Default::default() }), ..Default::default() };
    let mut t: Vec<Person> = ["TOP", "JUNGLE", "MIDDLE", "BOTTOM", "UTILITY"].iter().cycle().zip(1..=10).map(|(r, c)| usual(c, r)).collect();
    let with = |p: &mut Person, f: &dyn Fn(&mut lobby::Habits)| f(p.habits.as_mut().unwrap());
    with(&mut t[1], &|h| { h.lane = "TOP".into(); h.style.as_mut().unwrap().deaths = 3.0; });
    with(&mut t[2], &|h| { h.on = 5; h.style = Some(lobby::Style { damage: 960.0, taken: 900.0, deaths: 1.0, vision: 1.5 }); });
    with(&mut t[4], &|h| h.style.as_mut().unwrap().vision = 1.4);
    t[3].points = Some(500); t[5].private = true; t[6].bot = true; t[7].habits = None; t[8].streak = -5;
    let c: Vec<Vec<String>> = lobby::chips(&t, &now("rift"), |c| format!("#{c}")).into_iter().map(|v| v.into_iter().map(|c| c.text).collect()).collect();
    assert_eq!(c, [vec!["Top main"], vec!["Usually top", "Dies a lot"], vec!["#3 main", "High damage", "Rarely dies"], vec!["New to #4", "Bot main"], vec!["Support main"], vec![], vec![], vec![], vec!["Lost the last 5", "Bot main"], vec!["Support main"]]);
    with(&mut t[4], &|h| h.on = 4);
    assert_eq!(lobby::chips(&t, &now("rift"), |c| format!("#{c}"))[4].len(), 1, "who plays one champion needs no lane as well");
    // The same numbers say something else in another lane: a mid laner does more damage than most anyway, and a support has to ward more.
    let lane = |role: &str, damage: f64, vision: f64| { let mut t = t.clone(); with(&mut t[8], &|h| { h.lane = role.into(); h.style = Some(lobby::Style { damage, taken: 600.0, deaths: 2.0, vision }); }); t[8].role = role.into(); t[8].streak = 0; lobby::chips(&t, &now("rift"), |c| format!("#{c}"))[8].iter().map(|c| c.text.clone()).collect::<Vec<_>>() };
    assert_eq!((lane("MIDDLE", 850.0, 0.7), lane("JUNGLE", 850.0, 0.7)), (vec!["Mid main".to_string()], vec!["High damage".to_string(), "Jungle main".into()]));
    assert_eq!((lane("BOTTOM", 600.0, 0.9), lane("JUNGLE", 600.0, 0.9), lane("UTILITY", 600.0, 2.0)), (vec!["Great vision".to_string(), "Bot main".into()], vec!["Jungle main".to_string()], vec!["Support main".to_string()]));
    // Three known players are too few to call anyone's damage high.
    assert!(lobby::chips(&t[..3], &now("rift"), |c| format!("#{c}")).iter().flatten().all(|c| c.text != "High damage"));
}

/// As the client gave it on 30 December 2026.
#[test]
fn ranked_records_come_from_the_client() {
    let v = json!([{ "playerId": 1, "puuid": "a", "topMasteries": [], "topSeasonChampions": [{ "championId": 14, "winCount": 2, "gameCount": 3, "kda": 2.0 }, { "championId": 4, "winCount": 0, "gameCount": 0, "kda": 0.0 }] }]);
    assert_eq!([14, 4, 9].map(|c| lobby::read_season(&v, c)), [Some([2, 3]), None, None], "a champion without games only fills the list");
    assert!([json!([]), json!({}), serde_json::Value::Null].iter().all(|v| lobby::read_season(v, 14).is_none()));
}

#[test]
fn builds_become_shop_pages() {
    let s = statics();
    let b = Build { games: 9000, items: vec![3068, 3047, 3075], start: vec![1054, 2003, 2003], used: [(3068, 0.5), (3110, 0.2), (3143, 0.3), (999_999, 0.9), (3001, 0.001)].into(), ..Default::default() };
    let sets = item_sets(&s, 54, &[b], 11, false);
    let set = &sets[0];
    let block = |set: &serde_json::Value, name: &str| set["blocks"].as_array().unwrap().iter().find(|b| b["type"] == name).map(|b| b["items"].as_array().unwrap().iter().map(|i| format!("{}x{}", i["id"].as_str().unwrap(), i["count"])).collect::<Vec<_>>()).unwrap_or_default();
    assert_eq!(block(set, "Starting Items"), ["1054x1", "2003x2"]);
    assert_eq!(block(set, "Core Final Build"), ["3068x1", "3047x1", "3075x1"]);
    assert_eq!(block(set, "Situational Items"), ["3143x1", "3110x1"]);
    let order = block(set, "Core Build Order");
    assert!(order.len() > 6 && order.iter().position(|i| i == "3068x1") < order.iter().position(|i| i == "3047x1") && order.last().unwrap() == "3075x1", "{order:?}");
    assert_eq!((set["title"].as_str(), &set["associatedMaps"], &set["associatedChampions"]), (Some("Peel: Tank Malphite"), &json!([11]), &json!([54])));
    assert!(block(set, "Weapon of Destiny Items").is_empty(), "only in Mayhem");
    assert!(item_sets(&s, 54, &[Build::default()], 11, false).is_empty() && item_sets(&s, 54, &[], 11, false).is_empty());
}

#[test]
fn real_champions_get_several_builds() {
    let (s, o, mut most) = (statics(), Opgg::new("test"), 0);
    let rt = tokio::runtime::Runtime::new().unwrap();
    for (k, lanes) in [("Vi", ["JUNGLE", "TOP"]), ("Malphite", ["TOP", "UTILITY"]), ("Jinx", ["BOTTOM", "MIDDLE"]), ("Lux", ["UTILITY", "MIDDLE"])] {
        let c = champ(&s, k).id;
        let wants = [Want::build(true, "", c), Want::build(false, lanes[0], c), Want::build(false, lanes[1], c)];
        rt.block_on(async { for w in &wants { o.fetch(&s, w).await; } });
        let builds: Vec<Build> = wants.iter().filter_map(|w| o.build(w)).collect();
        let sets = item_sets(&s, c, &builds, 12, true);
        let mut titles = vec![];
        for x in &sets {
            titles.push(x["title"].as_str().unwrap().to_string());
            println!("{}", titles.last().unwrap());
            for b in x["blocks"].as_array().unwrap() {
                let ids: Vec<i64> = b["items"].as_array().unwrap().iter().map(|i| i["id"].as_str().unwrap().parse().unwrap()).collect();
                println!("   {}: {}", b["type"].as_str().unwrap(), ids.iter().map(|i| s.items[i].name.as_str()).collect::<Vec<_>>().join(", "));
                assert!(ids.iter().all(|i| s.items[i].maps.contains(&12)), "everything can be bought on this map");
                if b["type"] == "Core Final Build" { assert!(ids.len() == 6 && ids.iter().filter(|i| s.items[i].boots).count() <= 1); }
            }
            assert!(x["blocks"].as_array().unwrap().iter().any(|b| b["type"] == "Weapon of Destiny Items"));
        }
        let n = titles.len(); titles.sort(); titles.dedup(); most = most.max(n);
        assert!(n >= 1 && n <= 4 && titles.len() == n && titles.iter().all(|t| t.starts_with("Peel: ") && t.ends_with(&champ(&s, k).name)), "{titles:?}");
    }
    assert!(most > 1, "at least one of them can be built in two ways");
}

/// Blitzcrank mid is too rare for the tier list, but it is the only place with a full ability power build.
#[test]
fn a_tank_who_is_also_a_mage_gets_both_pages() {
    use peel_lib::advise::style_lanes;
    let st = |n: &str, games| Style { name: n.into(), games, wins: games / 2 };
    assert_eq!(style_lanes(&[st("Tank", 55019), st("Mage", 22052)]), ["TOP", "MIDDLE"]);
    assert_eq!(style_lanes(&[st("Fighter", 25623), st("Marksman", 4569), st("Tank", 3452), st("Slayer", 587)]), ["TOP", "BOTTOM"], "one lane once");
    assert!(style_lanes(&[st("Tank", 800), st("Mage", 900)]).is_empty() && style_lanes(&[st("Tank", 55019), st("Mage", 5000)]) == ["TOP"] && style_lanes(&[]).is_empty());
    // As the statistics had them on 24 December 2026. One single player bought the Lich Bane.
    let row = |id: i64, rate: f64, play: i64| json!({ "ids": [id], "pick_rate": rate, "play": play });
    let mid = read_build(&json!({ "data": { "summary": { "average_stats": { "play": 172369, "win_rate": 0.51 } }, "core_items": { "ids": [3118, 4646, 4645], "play": 9 }, "boots": { "ids": [3020], "play": 224 },
        "last_items": [row(3118, 0.72, 33), row(3087, 0.39, 18), row(4646, 0.26, 12)], "fourth_items": [row(3089, 0.36, 12), row(4645, 0.21, 7), row(3135, 0.12, 4)], "fifth_items": [row(3100, 0.5, 1), row(4645, 0.5, 1)] } })).unwrap();
    assert!(mid.items.contains(&4645) && !mid.used.contains_key(&3100), "{mid:?}");
    let support = Build { games: 172369, items: vec![3190, 3009, 3050, 2524, 3109, 2065], start: vec![2003], used: [(3190, 0.76), (3050, 0.41), (3075, 0.15), (3110, 0.11)].into(), ..Default::default() };
    let s = statics();
    // In ARAM it is a tank as well, but with other items.
    let aram = Build { games: 78726, items: vec![3119, 3111, 3084, 3075, 3083, 3110], used: [(3119, 0.43), (3084, 0.39)].into(), ..Default::default() };
    let sets = item_sets(&s, 53, &[support.clone(), mid, aram], 11, false);
    assert_eq!(item_sets(&s, 53, &[support.clone(), support], 11, false).len(), 1, "the same build twice is one page");
    let block = |n: usize, name: &str| sets[n]["blocks"].as_array().unwrap().iter().find(|b| b["type"] == name).unwrap()["items"].as_array().unwrap().iter().map(|i| i["id"].as_str().unwrap().parse().unwrap()).collect::<Vec<i64>>();
    assert_eq!(sets.iter().map(|x| x["title"].as_str().unwrap()).collect::<Vec<_>>(), ["Peel: Tank Blitzcrank", "Peel: AP Blitzcrank", "Peel: Winter's Approach Tank Blitzcrank"]);
    assert_eq!(block(1, "Core Final Build"), [3118, 3020, 3087, 4646, 3089, 4645]);
    assert_eq!((block(0, "Situational Items")[0], block(1, "Situational Items")[0]), (3119, 3135), "each page starts with its own kind");
}

/// Miss Fortune is built with crit or with lethality, about as often. Which one goes first depends on the opponent.
#[test]
fn the_build_that_fits_goes_first() {
    let s = statics();
    let mf = Build { games: 200_000, items: vec![3072, 3006, 6676, 3031, 3036, 3026], used: [(3072, 0.57), (6676, 0.8), (3031, 0.63), (3036, 0.41), (6697, 0.17), (3142, 0.12), (3814, 0.07), (3094, 0.1)].into(), ..Default::default() };
    let all = ways(&s, &[mf.clone()], 11);
    let names: Vec<&str> = all.iter().map(|w| w.name.as_str()).collect();
    assert_eq!(names[0], "Crit"); assert!(names.contains(&"Lethality"), "{names:?}");
    let at = names.iter().position(|n| *n == "Lethality").unwrap();
    let who = |k: &[&str]| k.iter().map(|k| champ(&s, k)).collect::<Vec<_>>();
    assert_eq!(best_way(&s, &all, &mf.used, None, &[], 5), (0, "The usual build".into()), "ARAM hides the enemies");
    let jhin = |games: i64, used: &[(i64, f64)]| Lane { games, used: used.iter().copied().collect(), ..Default::default() };
    let sharp = [(6676, 0.8), (6697, 0.6), (3142, 0.55), (3814, 0.4), (3072, 0.1), (3031, 0.1), (3036, 0.1)];
    let foe = champ(&s, "Jhin");
    assert_eq!(best_way(&s, &all, &mf.used, Some((&jhin(1562, &sharp), foe)), &who(&["Jhin"]), 5), (at, "The usual build against Jhin".into()));
    assert_eq!(best_way(&s, &all, &mf.used, Some((&jhin(60, &sharp), foe)), &who(&["Jhin"]), 5), (0, "The usual build".into()), "a few dozen games say nothing");
    assert_eq!(best_way(&s, &[], &mf.used, None, &[], 5), (0, String::new()));

    // Two ways to be a tank: with armor, and a little less often with magic resist.
    let tank = [Way { name: "Tank".into(), items: vec![3068, 3047, 3075, 3110, 3143, 3083] }, Way { name: "Kaenic Rookern Tank".into(), items: vec![3068, 3047, 2504, 4401, 3065, 3083] }];
    let used = [(3068, 0.6), (3075, 0.4), (3110, 0.4), (3143, 0.3), (2504, 0.3), (4401, 0.25), (3065, 0.25)].into();
    let best = |k: &[&str]| best_way(&s, &tank, &used, None, &who(k), 5);
    assert_eq!(best(&["Lux", "Ahri", "Karthus", "Brand", "Jinx"]), (1, "4 of them deal magic damage".into()));
    assert_eq!(best(&["Zed", "Darius", "LeeSin", "Lux", "Jinx"]), (0, "The usual build".into()));
    // With some of them still hidden, those you see aren't all of them.
    assert_eq!(best(&["Lux", "Ahri"]), (1, "2 of them deal magic damage".into()));
    assert_eq!(best_way(&s, &tank, &used, None, &who(&["Lux", "Ahri"]), 2), (1, "Both of them deal magic damage".into()));
    // What players buy against Teemo has his magic damage in it already, so alone he doesn't turn it. Two more do.
    let teemo = Lane { games: 1500, used: [(3075, 0.5), (3110, 0.5), (3143, 0.5), (2504, 0.29), (4401, 0.29), (3065, 0.29)].into(), ..Default::default() };
    let into = |lane: &Lane, k: &[&str]| best_way(&s, &tank, &used, Some((lane, champ(&s, "Teemo"))), &who(k), 5);
    assert_eq!(into(&teemo, &["Teemo"]), (0, "The usual build against Teemo".into()));
    assert_eq!(into(&teemo, &["Teemo", "Lux", "Ahri"]), (1, "3 of them deal magic damage".into()));
    // The other way round: magic resist is usual against him, and the rest of his team turns it back.
    let resist = Lane { games: 1500, used: [(3075, 0.3), (3110, 0.3), (3143, 0.3), (2504, 0.5), (4401, 0.5), (3065, 0.5)].into(), ..Default::default() };
    assert_eq!(into(&resist, &["Teemo"]), (1, "The usual build against Teemo".into()));
    assert_eq!(into(&resist, &["Teemo", "Zed", "Darius", "LeeSin", "Caitlyn"]), (0, "4 of them deal physical damage".into()));
    // Three builds: the one with the most of what the enemies call for goes first.
    let three = [tank[0].clone(), tank[1].clone(), Way { name: "Force of Nature Tank".into(), items: vec![3068, 3047, 2504, 4401, 3065, 3110] }];
    let of_three = |k: &[&str]| best_way(&s, &three, &used, None, &who(k), 5);
    assert_eq!(of_three(&["Lux", "Ahri", "Karthus", "Brand", "Teemo"]), (1, "All of them deal magic damage".into()));
    assert_eq!(of_three(&["Zed", "Darius", "LeeSin", "Caitlyn", "Pantheon"]), (0, "The usual build".into()));
    assert_eq!(best_way(&s, &tank, &HashMap::new(), None, &who(&["Lux", "Ahri", "Karthus", "Brand", "Teemo"]), 5), (0, "The usual build".into()), "nobody is known to buy the other one");
    let turned = [tank[1].clone(), tank[0].clone()];
    assert_eq!(best_way(&s, &turned, &used, None, &who(&["Zed", "Darius", "LeeSin", "Caitlyn", "Pantheon"]), 5), (1, "All of them deal physical damage".into()));

    // On top of the shop: the highest number comes first. Every page keeps its own items and its own name.
    let page = |first: usize| peel_lib::advise::item_sets(&s, 21, &all, first, &[mf.clone()], 11, false);
    let (usual, other) = (page(0), page(at));
    assert_eq!((&usual[0]["title"], &other[0]["title"]), (&json!("Peel: Crit Miss Fortune"), &json!("Peel: Lethality Miss Fortune")));
    assert!(other.windows(2).all(|x| x[0]["sortrank"].as_i64() > x[1]["sortrank"].as_i64()));
    for x in &usual { let y = other.iter().find(|y| y["uid"] == x["uid"]).unwrap(); assert_eq!((&x["title"], &x["blocks"]), (&y["title"], &y["blocks"]), "only the place changes"); }
    assert_eq!(usual.len(), other.len());
}

/// In League's own folder our pages stand above those of Blitz, and nobody else's file is touched.
#[test]
fn shop_pages_as_files() {
    use peel_lib::lcu::fill;
    let dir = std::env::temp_dir().join(format!("peel-files-{}", std::process::id())).join("Global/Recommended");
    let _ = std::fs::remove_dir_all(&dir);
    let page = |t: &str| json!({ "title": t, "uid": "x", "associatedChampions": [21], "sortrank": 1, "blocks": [{ "type": "Core", "items": [{ "id": "3031", "count": 1 }] }] });
    let there = || { let mut v: Vec<String> = std::fs::read_dir(&dir).unwrap().map(|f| f.unwrap().file_name().into_string().unwrap()).collect(); v.sort(); v };
    let read = |n: &str| serde_json::from_str::<serde_json::Value>(&std::fs::read_to_string(dir.join(n)).unwrap()).unwrap();
    fill(&dir, &[]).unwrap();
    assert!(!dir.exists(), "nothing to put there");
    fill(&dir, &[page("Peel: Crit"), page("Peel: AP"), page("Peel: Lethality")]).unwrap();
    for (name, text) in [("!!!blitz-0.json", r#"{"title":"Blitz: Crit Smolder","priority":true,"sortrank":1000000000}"#), ("peel-mine.json", "{}")] { std::fs::write(dir.join(name), text).unwrap(); }
    let ours = |n: usize| format!("!!!!!!0-peel-{n}.json");
    let (a, b, blitz) = (read(&ours(0)), read(&ours(1)), read("!!!blitz-0.json"));
    // The game goes by the names. Ours come first whether signs count or not, and in our order.
    let first = |key: fn(&String) -> String| { let mut v = there(); v.sort_by_key(key); v[..4].to_vec() };
    let want = [ours(0), ours(1), ours(2), "!!!blitz-0.json".into()];
    assert_eq!((first(|n| n.to_uppercase()), first(|n| n.chars().filter(|c| c.is_alphanumeric()).collect())), (want.to_vec(), want.to_vec()));
    // What the first try was called goes too.
    std::fs::write(dir.join("peel-0.json"), "{}").unwrap();
    assert_eq!((&a["title"], &a["priority"], &a["blocks"]), (&json!("Peel: Crit"), &json!(true), &page("")["blocks"]));
    let rank = |v: &serde_json::Value| v["sortrank"].as_i64().unwrap();
    assert!(rank(&a) > rank(&b) && rank(&b) > rank(&blitz) && rank(&a) <= i32::MAX as i64);
    // One that can't be taken away, here because it's a folder, doesn't keep the others there.
    std::fs::create_dir(dir.join(ours(9))).unwrap();
    assert!(fill(&dir, &[]).is_err());
    assert_eq!(there(), [ours(9), "!!!blitz-0.json".into(), "peel-mine.json".into()]);
    std::fs::remove_dir(dir.join(ours(9))).unwrap();
    fill(&dir, &[page("Peel: Crit"), page("Peel: AP"), page("Peel: Lethality")]).unwrap();
    // Another champion has fewer pages, and what is the same isn't written again.
    let old = std::fs::metadata(dir.join(ours(0))).unwrap().modified().unwrap();
    std::thread::sleep(std::time::Duration::from_millis(30));
    fill(&dir, &[page("Peel: Crit"), page("Peel: Tank")]).unwrap();
    assert_eq!((there(), &read(&ours(1))["title"]), (vec![ours(0), ours(1), "!!!blitz-0.json".into(), "peel-mine.json".into()], &json!("Peel: Tank")));
    assert_eq!(std::fs::metadata(dir.join(ours(0))).unwrap().modified().unwrap(), old);
    fill(&dir, &[]).unwrap();
    assert_eq!((there(), read("!!!blitz-0.json")), (["!!!blitz-0.json", "peel-mine.json"].map(String::from).to_vec(), blitz));
    std::fs::remove_dir_all(dir.parent().unwrap().parent().unwrap()).unwrap();
}

/// A tiny stand-in for the League client that stores item sets.
#[test]
fn your_own_item_sets_survive() {
    use std::{io::{Read, Write}, net::TcpListener, sync::{Arc, Mutex}};
    assert!(lcu::has_own_sets(&json!({ "itemSets": [{ "title": "Peel: Lux" }, { "title": "Mine" }] })) && !lcu::has_own_sets(&json!({ "itemSets": [{ "title": "Peel: Lux" }, { "title": "Riftwise: Lux" }] })) && !lcu::has_own_sets(&json!({ "itemSets": [] })), "an emptied list never replaces the copy");
    let mine = json!({ "title": "My Malphite", "uid": "abc", "blocks": [{ "type": "x", "items": [] }], "somethingNew": { "kept": true } });
    let kept = Arc::new(Mutex::new(json!({ "accountId": 7, "timestamp": 5, "itemSets": [mine.clone(), { "title": "Riftwise: Lux", "uid": "old" }] })));
    let l = TcpListener::bind("127.0.0.1:0").unwrap();
    let port = l.local_addr().unwrap().port();
    let store = kept.clone();
    std::thread::spawn(move || for c in l.incoming() {
        let (mut c, mut buf, mut b) = (c.unwrap(), vec![], [0u8; 4096]);
        let (head, body) = loop {
            let n = c.read(&mut b).unwrap(); if n == 0 { return; }
            buf.extend_from_slice(&b[..n]);
            let t = String::from_utf8_lossy(&buf).to_string();
            if let Some((h, d)) = t.split_once("\r\n\r\n") {
                let len: usize = h.lines().find_map(|l| l.to_lowercase().strip_prefix("content-length: ").and_then(|x| x.parse().ok())).unwrap_or(0);
                if d.len() >= len { break (h.to_string(), d.to_string()); }
            }
        };
        let out = if head.contains("current-summoner") { json!({ "summonerId": 42 }).to_string() } else if head.starts_with("PUT /lol-item-sets/v1/item-sets/42/sets") { *store.lock().unwrap() = serde_json::from_str(&body).unwrap(); String::new() }
            else if head.starts_with("GET /lol-item-sets/v1/item-sets/42/sets") { store.lock().unwrap().to_string() } else { "null".into() };
        let _ = write!(c, "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nConnection: close\r\nContent-Length: {}\r\n\r\n{out}", out.len());
    });
    let c = lcu::Lcu::new(lcu::Lock { port, password: "x".into(), scheme: "http".into() });
    let rt = tokio::runtime::Runtime::new().unwrap();
    for name in ["Peel: Jinx", "Peel: Malphite"] { rt.block_on(c.put_items(&[json!({ "title": name, "blocks": [] })])).unwrap(); }
    let ours = |n: &str| [json!({ "title": n })];
    assert_eq!(rt.block_on(c.has_items(&ours("Peel: Malphite"))), Some(true));
    assert_eq!(rt.block_on(c.has_items(&ours("Peel: Vi"))), Some(false), "another app brought back an older list");
    let now = kept.lock().unwrap().clone();
    assert_eq!(now, json!({ "accountId": 7, "timestamp": 5, "itemSets": [{ "title": "Peel: Malphite", "blocks": [] }, mine] }), "one page of ours, everything else untouched");
    // An answer that is not a list of item sets must never be written back.
    *kept.lock().unwrap() = json!({ "errorCode": "BUSY" });
    assert!(rt.block_on(c.put_items(&[json!({ "title": "Peel: Jinx" })])).is_err());
    assert_eq!(rt.block_on(c.has_items(&[])), None);
    assert_eq!(*kept.lock().unwrap(), json!({ "errorCode": "BUSY" }));
}

#[test]
fn the_client_connection_stays_on_this_computer() {
    use std::{io::{Read, Write}, net::TcpListener};
    let (first, second) = (TcpListener::bind("127.0.0.1:0").unwrap(), TcpListener::bind("127.0.0.1:0").unwrap());
    let (port, other) = (first.local_addr().unwrap().port(), second.local_addr().unwrap().port());
    std::thread::spawn(move || { let mut c = first.accept().unwrap().0; let _ = c.read(&mut [0u8; 4096]); let _ = write!(c, "HTTP/1.1 302 Found\r\nLocation: http://127.0.0.1:{other}/\r\nConnection: close\r\nContent-Length: 0\r\n\r\n"); });
    let c = lcu::Lcu::new(lcu::Lock { port, password: "x".into(), scheme: "http".into() });
    let rt = tokio::runtime::Runtime::new().unwrap();
    assert!(rt.block_on(c.get("/x")).is_none());
    second.set_nonblocking(true).unwrap();
    assert!(second.accept().is_err(), "sent somewhere else, and did not go there");
    assert_eq!(rt.block_on(c.put_spells([4, 14])), Err("The League client didn’t answer".into()), "a plain sentence, no address");
}

#[test]
fn the_game_is_summed_up() {
    // Champion, team, score, damage, taken, gold, healing, crowd control: a real Mayhem game's shape with invented players.
    let rows = [(114, 100, [5, 7, 9], 14085, 23013, 8803, 5991, 7), (81, 100, [2, 8, 7], 10703, 17490, 9941, 1162, 0), (51, 100, [1, 7, 5], 8294, 13533, 7271, 977, 13), (950, 100, [7, 11, 8], 11320, 19302, 9447, 593, 0), (99, 100, [5, 4, 13], 16268, 9644, 8685, 3637, 46),
        (29, 200, [6, 5, 18], 15363, 9673, 10302, 979, 8), (901, 200, [1, 6, 19], 9392, 12453, 8590, 2221, 4), (74, 200, [3, 2, 22], 13888, 5106, 9560, 912, 10), (154, 200, [4, 4, 16], 5182, 26897, 9081, 18744, 14), (360, 200, [23, 4, 8], 35720, 25391, 13543, 14720, 0)];
    let stats = |r: &(i64, i64, [i64; 3], i64, i64, i64, i64, i64)| json!({ "win": r.1 == 200, "kills": r.2[0], "deaths": r.2[1], "assists": r.2[2], "totalDamageDealtToChampions": r.3, "totalDamageTaken": r.4, "goldEarned": r.5, "totalHeal": r.6, "timeCCingOthers": r.7, "playerAugment1": 1030, "playerAugment2": 0 });
    let game = json!({ "gameId": 1, "gameMode": "KIWI", "gameDuration": 660, "participantIdentities": (0..10).map(|i| json!({ "participantId": i + 1, "player": { "puuid": format!("p{i}") } })).collect::<Vec<_>>(),
        "participants": rows.iter().enumerate().map(|(i, r)| json!({ "participantId": i + 1, "teamId": r.1, "championId": r.0, "stats": stats(r) })).collect::<Vec<_>>() });
    let old = |id: i64, mode: &str, dmg: i64| json!({ "gameId": id, "gameMode": mode, "gameDuration": 600, "participants": [{ "stats": { "totalDamageDealtToChampions": dmg } }] });
    let history = json!({ "games": { "games": [old(1, "KIWI", 999_999), old(2, "KIWI", 10_000), old(3, "ARAM", 10_000), old(4, "KIWI", 10_000), old(5, "KIWI", 10_000), old(6, "ARAM", 10_000), old(7, "CLASSIC", 90_000)] } });
    let lux = report::read(&game, &json!(null), &history, "p4", &Default::default()).unwrap();
    println!("{lux:?}");
    assert!(!lux.won && lux.players[0].me && lux.players.len() == 10 && lux.augments == [1030]);
    assert_eq!((lux.good[0].head.as_str(), lux.good[0].why.as_str()), ("Most crowd control in the game", "46 seconds. The next best had 14 seconds."));
    assert!(lux.good.iter().any(|g| g.head == "Most damage on your team" && g.why == "16.3k. The next best had 14.1k.") && lux.work.is_empty() && lux.story.is_none());
    assert!((lux.kill_share - 0.9).abs() < 0.01 && (lux.form.unwrap() - 0.479).abs() < 0.01, "this game itself and Rift games are left out");
    let mut early = game.clone();
    early["participants"][4]["stats"]["gameEndedInEarlySurrender"] = true.into();
    let early = report::read(&early, &json!(null), &history, "p4", &Default::default()).unwrap();
    assert_eq!((early.remake, early.form, early.good.len(), early.work.len()), (true, None, 0, 0), "a remake is not judged");
    let naafiri = report::read(&game, &json!(null), &json!({}), "p3", &Default::default()).unwrap();
    assert_eq!((naafiri.work[0].head.as_str(), naafiri.form), ("11 deaths, your teammates averaged 6", None));
    // Each name with its own champion, whoever's game it is. Champion 74 is a bot, which League names in another place, and nothing is known about 154.
    let mut named = game.clone();
    named["participantIdentities"].as_array_mut().unwrap().reverse();
    for (i, w) in named["participantIdentities"].as_array_mut().unwrap().iter_mut().rev().enumerate() { w["player"][if i == 7 { "summonerName" } else { "gameName" }] = if i == 8 { json!(null) } else { format!("Name of {}", rows[i].0).into() }; }
    for me in ["p4", "p9"] {
        let r = report::read(&named, &json!(null), &history, me, &Default::default()).unwrap();
        for p in &r.players { assert_eq!(p.name, if [74, 154].contains(&p.champ) { String::new() } else { format!("Name of {}", p.champ) }); }
    }
    assert!(report::read(&game, &json!(null), &history, "someone else", &Default::default()).is_none() && report::read(&json!({}), &json!(null), &history, "p4", &Default::default()).is_none());
}

/// Two teams of two on Howling Abyss. You are player 1. Every minute: gold of all four, then who died to whom.
fn told(golds: &[[i64; 4]], kills: &[(i64, i64, i64)], more: serde_json::Value) -> report::Report {
    let stats = |i: i64| json!({ "win": i < 3, "kills": kills.iter().filter(|k| k.1 == i).count(), "deaths": kills.iter().filter(|k| k.2 == i).count(), "assists": 0, "totalDamageDealtToChampions": 100 });
    let mut game = json!({ "gameId": 1, "gameMode": "KIWI", "mapId": 12, "gameModeMutators": ["mapskin_map12_bloom"], "gameDuration": 60 * golds.len(), "participantIdentities": (1..5).map(|i| json!({ "participantId": i, "player": { "puuid": format!("p{i}") } })).collect::<Vec<_>>(),
        "participants": (1..5).map(|i| json!({ "participantId": i, "teamId": if i < 3 { 100 } else { 200 }, "championId": i * 10, "stats": stats(i) })).collect::<Vec<_>>() });
    for (k, v) in more.as_object().into_iter().flatten() { game[k] = v.clone(); }
    let line = json!({ "frames": golds.iter().enumerate().map(|(m, g)| json!({ "timestamp": m * 60_000, "participantFrames": (1..5).map(|i| (i.to_string(), json!({ "participantId": i, "totalGold": g[i - 1] }))).collect::<serde_json::Map<_, _>>(),
        "events": kills.iter().filter(|k| k.0 / 60 == m as i64).map(|k| json!({ "type": "CHAMPION_KILL", "timestamp": k.0 * 1000, "killerId": k.1, "victimId": k.2, "assistingParticipantIds": [2], "position": { "x": -28, "y": 12858 } })).chain((m == 2).then(|| json!({ "type": "BUILDING_KILL", "buildingType": "TOWER_BUILDING", "teamId": 200, "killerId": 0, "timestamp": 130_000 }))).collect::<Vec<_>>() })).collect::<Vec<_>>() });
    report::read(&game, &line, &json!({}), "p1", &Default::default()).unwrap()
}

#[test]
fn a_game_is_told_minute_by_minute() {
    let r = told(&[[500; 4], [900, 800, 700, 600], [2500, 900, 800, 600], [4000, 1000, 900, 700], [4100, 1000, 900, 700], [5000, 1100, 900, 800]], &[(70, 1, 3), (100, 3, 1), (200, 0, 2)], json!({}));
    let s = r.story.unwrap();
    assert_eq!((s.map, s.foe, s.gold[1], s.gold[2]), ("bloom", 0, [60, 400, 250], [120, 2000, 1800]), "your team's lead, and yours on the average enemy");
    assert_eq!(s.kills.iter().map(|k| (k.ours, k.part, k.killer, k.victim)).collect::<Vec<_>>(), [(true, "kill", 10, 30), (false, "death", 30, 10), (false, "", 0, 20)]);
    assert_eq!((s.kills[0].x, s.kills[0].y), (0.0, 0.0), "the top left of the map");
    assert_eq!(s.marks, [report::Mark { at: 130, ours: true, what: "Turret" }], "their turret fell, even when minions took it");
    assert_eq!(s.tale, "Your team led in gold from start to finish.");
    // A map without a picture still gives a result, only no story.
    assert!(told(&[[500; 4]; 6], &[], json!({ "mapId": 30 })).story.is_none());
    let lead = |l: &[i64]| report::tale(&l.iter().enumerate().map(|(i, x)| (i as i64 * 60, *x)).collect::<Vec<_>>());
    assert_eq!(lead(&[0, 200, -300, 900, -800]), "Close from start to finish.");
    assert_eq!(lead(&[0, 200, 1200, 2400, 900, 1500, -100, -2000, -4900]), "They took the lead for good at minute 6. You were 2.4k ahead before that.");
    assert_eq!(lead(&[0, -100, -900, -300, 200, -400, 300, 800, 3000]), "Your team took the lead for good at minute 6.");
    assert_eq!(lead(&[0, 100, 900, 2300, 1200, 1100, 700, 600, -500]), "They only got ahead at the very end. You were 2.3k ahead before that.");
    assert_eq!(lead(&[0, 100, -900, -2300, -3000]), "They led in gold from minute 2 on.");
    assert_eq!(report::tale(&[]), "");
}

#[test]
fn what_to_work_on_comes_from_how_you_died() {
    let heads = |kills: &[(i64, i64, i64)]| { let r = told(&[[500; 4]; 20], kills, json!({})); (r.work.into_iter().map(|w| w.head).collect::<Vec<_>>(), r.seen.free) };
    // Where it slipped, and where it went well.
    let mut golds = [[500; 4]; 12];
    for g in &mut golds[7..] { g[2] = 4000; }
    let r = told(&golds, &[(400, 3, 1), (410, 4, 1)], json!({}));
    assert_eq!((r.work.len(), r.work[0].head.as_str(), r.work[0].why.starts_with("They gained 3.5k gold on your team, and you died twice.")), (1, "Minute 6 to 7 cost you the most", true));
    for g in &mut golds[7..] { *g = [4000, 500, 500, 500]; }
    assert!(told(&golds, &[(370, 1, 3), (390, 1, 4), (400, 1, 3)], json!({})).good.iter().any(|g| g.head == "Strong from minute 6 to 7" && g.why == "Your team gained 3.5k gold on them, and you were part of 3 kills."));
    // Six deaths, far apart, and nothing for them.
    let alone: Vec<_> = (1..7).map(|i| (i * 120, 3, 1)).collect();
    assert_eq!(heads(&alone), (vec!["6 deaths, your teammates averaged 0".to_string(), "6 of your 6 deaths got nothing back".into()], 6));
    // The same deaths, each with one of theirs falling 10 seconds later.
    let traded: Vec<_> = alone.iter().flat_map(|k| [*k, (k.0 + 10, 2, 4)]).collect();
    assert_eq!(heads(&traded), (vec!["6 deaths, your teammates averaged 0".to_string()], 0));
    // Rushing back in, at the very end.
    assert_eq!(heads(&[(1030, 3, 1), (1080, 3, 1), (1130, 3, 1), (1180, 3, 1)]).0, ["4 of your 4 deaths got nothing back", "You died again within a minute 3 times", "4 deaths in the last 3 minutes"]);
    assert!(heads(&[(100, 3, 1), (105, 1, 3)]).0.is_empty(), "nothing stands out, so nothing is said");
}

/// Two full teams on the Rift. You are the first player, `lanes` says who plays where, and everyone has the same numbers except for what `mine` changes.
fn on_the_rift(mine: serde_json::Value, golds: &[(i64, i64, i64)], kills: &[(i64, i64, i64)], took: &[(i64, i64)], usual: Option<i64>) -> report::Report {
    // Jinx, Darius, Vi, Ahri and Lulu against the same five.
    let team = [222, 122, 254, 103, 117];
    let row = |lane: i64| opgg::Rate { champ: team[lane as usize], games: 50_000, wins: 25_000, role: 0.95, ..Default::default() };
    let tiers: Tiers = [("BOTTOM", 0), ("TOP", 1), ("JUNGLE", 2), ("MIDDLE", 3), ("UTILITY", 4)].into_iter().map(|(l, i)| (l.to_string(), vec![row(i)])).collect();
    let game = json!({ "gameId": 1, "gameMode": "CLASSIC", "queueId": 420, "mapId": 11, "gameDuration": 1800, "participantIdentities": (1..11).map(|i| json!({ "participantId": i, "player": { "puuid": format!("p{i}") } })).collect::<Vec<_>>(),
        "participants": (1..11).map(|i: i64| { let mut s = json!({ "win": i < 6, "kills": 2, "deaths": 2, "assists": 2, "totalDamageDealtToChampions": 9000, "totalDamageTaken": 9000, "goldEarned": 9000, "totalMinionsKilled": 200, "visionScore": 20, "visionWardsBoughtInGame": 1 });
            if i == 1 { for (k, v) in mine.as_object().unwrap() { s[k] = v.clone(); } }
            json!({ "participantId": i, "teamId": if i < 6 { 100 } else { 200 }, "championId": team[(i as usize - 1) % 5], "stats": s }) }).collect::<Vec<_>>() });
    let line = json!({ "frames": (0..31).map(|m: i64| { let at = golds.iter().rev().find(|g| g.0 <= m); json!({ "timestamp": m * 60_000,
        "participantFrames": (1..11).map(|i: i64| (i.to_string(), json!({ "participantId": i, "totalGold": 1000 + m * 300 + if i == 2 { at.map_or(0, |g| g.1) } else { 0 }, "currentGold": if i == 1 { at.map_or(0, |g| g.2) } else { 0 } }))).collect::<serde_json::Map<_, _>>(),
        "events": kills.iter().filter(|k| k.0 / 60 == m).map(|k| json!({ "type": "CHAMPION_KILL", "timestamp": k.0 * 1000, "killerId": k.1, "victimId": k.2, "assistingParticipantIds": [], "position": { "x": 100, "y": 100 } }))
            .chain(took.iter().filter(|k| k.0 / 60 == m).map(|k| json!({ "type": "BUILDING_KILL", "buildingType": "TOWER_BUILDING", "teamId": k.1, "killerId": 6, "timestamp": k.0 * 1000 }))).collect::<Vec<_>>() }) }).collect::<Vec<_>>() });
    let past = json!({ "games": { "games": (0..usual.map_or(0, |_| 8)).map(|i| json!({ "gameId": 50 + i, "gameMode": "CLASSIC", "queueId": 420, "gameDuration": 1800, "participants": [{ "stats": { "totalDamageDealtToChampions": usual } }] })).collect::<Vec<_>>() } });
    report::read(&game, &line, &past, "p1", &tiers).unwrap()
}

#[test]
fn a_rift_game_has_more_to_say() {
    let say = |v: &[report::Note]| v.iter().map(|n| format!("{} | {}", n.head, n.why)).collect::<Vec<_>>();
    let quiet = on_the_rift(json!({}), &[], &[], &[], None);
    assert_eq!((quiet.seen.usual[0], quiet.seen.farm.map(|f| (f * 100.0).round())), (0.48, Some(95.0)), "a bot laner is part of fewer kills than a support");
    // What went well.
    let good = |mine, golds: &[_], kills: &[_], usual| say(&on_the_rift(mine, golds, kills, &[], usual).good);
    assert!(good(json!({ "totalMinionsKilled": 260 }), &[], &[], None).contains(&"60 minions ahead of {222} | That’s about 1.2k gold.".into()));
    assert!(good(json!({ "totalMinionsKilled": 260 }), &[], &[], None).contains(&"8.7 minions a minute | About 7.0 is usual in the bot lane.".into()));
    assert!(good(json!({ "damageDealtToTurrets": 6000 }), &[], &[], None).contains(&"Most damage to turrets in the game | 6.0k. The next best had 0.".into()));
    assert!(good(json!({ "visionScore": 41 }), &[], &[], None).iter().any(|g| g.starts_with("Your vision score was 41, {222} had 20")));
    assert!(good(json!({ "largestKillingSpree": 7 }), &[], &[], None).iter().any(|g| g.starts_with("7 kills in a row without dying")));
    assert!(good(json!({}), &[], &[], Some(6000)).iter().any(|g| g.starts_with("50% more damage a minute than usual")));
    assert!(good(json!({}), &[(10, -4000, 0), (11, -3500, 0), (20, 0, 0)], &[(1100, 1, 6), (1300, 1, 7), (1310, 3, 8)], None).contains(&"You came back from 4.0k gold behind | That was at minute 10. After that, you were part of 2 of your team’s 3 kills.".into()));
    let five: Vec<_> = (1..6).flat_map(|i| [(i * 200, 6, 1), (i * 200 + 5, 2, 7)]).collect();
    assert!(good(json!({ "deaths": 5 }), &[], &five, None).iter().any(|g| g.contains("You died 5 times, and 5 of those times someone on their team went down within 10 seconds too.")));
    // What to work on.
    let work = |mine, golds: &[_], kills: &[_], took: &[_]| say(&on_the_rift(mine, golds, kills, took, None).work);
    assert!(work(json!({}), &[], &[(100, 6, 1), (300, 6, 1), (500, 6, 1)], &[]).iter().any(|w| w.starts_with("3 deaths in the first 10 minutes")));
    assert!(work(json!({}), &[(15, 0, 2300), (16, 0, 0)], &[(910, 6, 1)], &[]).iter().any(|w| w.starts_with("You died with 2.3k gold to spend")));
    assert!(!work(json!({}), &[(15, 0, 2300), (16, 0, 0)], &[(950, 6, 1)], &[]).iter().any(|w| w.contains("to spend")), "you may have been back to buy");
    assert!(work(json!({ "totalMinionsKilled": 150 }), &[], &[], &[]).iter().any(|w| w.starts_with("50 minions behind {222}")));
    let took = work(json!({}), &[], &[(700, 6, 1), (1000, 6, 1), (1300, 6, 1)], &[(720, 100), (1025, 100), (1310, 100)]);
    assert!(took.contains(&"3 of your deaths cost an objective | They took a turret within 30 seconds of you dying. Play it safe when one of those is up next.".into()), "{took:?}");
    let fell: Vec<_> = (0..4).flat_map(|i| [(700 + i * 200, 6, 1), (705 + i * 200, 6, 2), (710 + i * 200, 1, 7)]).collect();
    assert!(work(json!({ "deaths": 4, "totalDamageTaken": 8000 }), &[], &fell, &[]).iter().any(|w| w.starts_with("You fell first in 4 of 4 fights")));
    assert!(!work(json!({ "deaths": 4, "totalDamageTaken": 20_000 }), &[], &fell, &[]).iter().any(|w| w.contains("fell first")), "whoever takes the hits goes in first");
    let lost = work(json!({ "win": false }), &[(12, 5000, 0), (13, 4500, 0), (20, -2000, 0)], &[(800, 6, 1), (1000, 6, 1), (1400, 6, 1)], &[]);
    assert!(lost.iter().any(|w| w.starts_with("Your team was 5.0k gold ahead at minute 12 | You died 3 times after that.")), "{lost:?}");
}

#[test]
fn your_last_games_show_what_you_are_good_at() {
    let seen = |damage: f64, deaths: f64, kills: f64, free: i64, lane: Option<i64>| report::Seen { parts: [damage, 1.0, 1.0, 1.0, 1.0, deaths, 1.0], kill_share: kills, free, lane, ..Default::default() };
    let of = |s: &report::Seen, n: usize, rift: bool| report::look(&vec![(s, 11, rift); n]);
    let heads = |v: &[report::Note]| v.iter().map(|n| n.head.clone()).collect::<Vec<_>>();
    let strong = of(&seen(1.5, 0.7, 0.7, 3, None), 30, false);
    assert_eq!((strong.games, heads(&strong.good), heads(&strong.work)), (20, vec!["You deal more than your share".to_string(), "You stay alive".into()], vec!["Get more out of your deaths".to_string()]));
    assert_eq!(strong.good[0].why, "You deal 50% more than an even share of your team’s damage.");
    let weak = of(&seen(1.0, 1.3, 0.7, 6, None), 10, false);
    assert_eq!((heads(&weak.work), weak.good.len()), (vec!["Your deaths get too little back".to_string(), "You die more than your teammates".into()], 0));
    assert!(weak.work[0].why.starts_with("In 55% of your deaths, nobody on their team died in return."));
    assert!(of(&seen(1.5, 1.5, 0.2, 9, None), 4, false).good.is_empty(), "four games say too little");
    let both = seen(1.0, 1.0, 0.7, 3, None);
    assert_eq!(report::look(&[(&both, 5, true), (&report::Seen { parts: [1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 0.0], ..both.clone() }, 5, false)]).parts[6], 1.0, "ARAM has no vision, so it doesn't count there");
    // The same part of the kills is little in ARAM and a lot on the Rift.
    let half = seen(1.0, 1.0, 0.55, 3, Some(-300));
    assert_eq!((heads(&of(&half, 8, false).work), heads(&of(&half, 8, true).good), heads(&of(&half, 8, true).work)), (vec!["You miss some of the fights".to_string()], vec!["Your deaths pay off".into(), "You’re there for the fights".into()], vec!["You fall behind in lane".into()]));
    // Every lane has its own measure, and who takes the hits may fall first.
    let game = |usual: [f64; 2], first: [i64; 2], farm: Option<f64>| report::Seen { usual, first, farm, ..seen(1.0, 1.0, 0.45, 5, None) };
    let (top, support) = (of(&game([0.37, 0.53], [0, 0], Some(1.2)), 8, true), of(&game([0.55, 0.53], [2, 5], Some(0.8)), 8, true));
    assert_eq!((heads(&top.good), heads(&top.work)), (vec!["You farm well".to_string(), "Your deaths pay off".into(), "You’re there for the fights".into()], vec!["Get more out of your deaths".to_string()]));
    assert_eq!(heads(&support.work), ["You’re often the first to fall", "You leave minions behind", "You miss some of the fights"]);
    assert_eq!((support.mind.as_str(), top.mind.as_str()), ("You die first in 40% of your team’s fights, and 20% would be an even share. Let someone tougher go in before you.", ""), "only a real weakness is worth a reminder");
    // Kept with your games, and older files without it still open.
    let old: mine::Me = serde_json::from_value(json!({ "games": [{ "id": 5, "mode": "mayhem", "damage": 100, "kda": [1, 2, 3] }, { "id": 4, "mode": "arena", "damage": 100 }, { "id": 3, "mode": "aram", "damage": 100, "remake": true }] })).unwrap();
    assert_eq!(old.looks()["mayhem"].games, 0);
    let all = mine::Me { games: old.games.into_iter().map(|g| mine::Past { seen: Some(half.clone()), ..g }).collect(), ..Default::default() };
    assert_eq!((all.looks()["all"].games, all.looks()["arena"].games, all.looks()["aram"].games), (1, 0, 0), "no Arena and no remakes");
}

#[test]
fn team_fit_names_real_combinations() {
    let s = statics();
    let fit = |me: &str, team: &[&str]| { let f = team_fit(champ(&s, me), &team.iter().map(|k| champ(&s, k)).collect::<Vec<_>>(), false); println!("{me} with {team:?}: {f:?}"); f };
    assert_eq!(fit("Malphite", &["Yasuo"])[0], "Your knock-ups let Yasuo use their ultimate");
    assert!(fit("Soraka", &["Jinx", "Ahri"])[0].contains("keep Jinx alive"));
    assert!(fit("Jinx", &["Lux", "Ezreal", "Ashe"])[0].contains("stand in front"));
    assert!(fit("Lux", &["Ahri", "Veigar", "Malphite"]).len() <= 2);
    assert!(fit("Garen", &[]).is_empty());
    let rift = |me: &str, team: &[&str]| team_fit(champ(&s, me), &team.iter().map(|k| champ(&s, k)).collect::<Vec<_>>(), true);
    assert_eq!(rift("Lux", &["Darius", "Vi", "Jinx", "Pyke"])[0], "You’re the only one with magic damage, so armor works on everyone else");
    assert_eq!(rift("Teemo", &["Lillia", "Ahri", "Jinx", "Lulu"])[0], "Only Jinx deals physical damage, so magic resist works on everyone else");
    assert!(rift("Jinx", &["Darius", "Vi", "Zed", "Pyke"])[0].starts_with("Your team only deals physical damage"));
    assert!(rift("Jinx", &["Lux", "Ezreal", "Ashe"]).iter().all(|f| !f.contains("stand in front")), "it makes no difference there");
}

#[test]
fn aram_cards_say_why() {
    let st = |n: &str, games, wins| Style { name: n.into(), games, wins };
    let malphite = [st("Mage", 44157, 20542), st("Tank", 26141, 14177)];
    assert_eq!(aram_why(&malphite, Some([3, 5])), "Wins 54% as tank, and you won 3 of 5");
    assert_eq!(aram_why(&malphite, None), "Wins 54% as tank");
    assert_eq!(aram_why(&[st("Mage", 9000, 4500), st("Tank", 40, 40)], Some([1, 1])), "", "forty games are not a way to play, and one game is no record");
    assert_eq!(aram_why(&[], None), "");
}

#[test]
fn the_second_screen_never_covers_the_game() {
    use peel_lib::vision::{Monitor, Rect, beside};
    let r = |x, y, w, h| Rect { x, y, w, h };
    // With a taskbar of 48 at the bottom.
    let screen = |x: i32, y: i32, w: i32, h: i32, scale: f64| Monitor { all: r(x, y, w, h), free: r(x, y, w, h - (48.0 * scale) as i32), scale };
    let (game, main) = (r(0, 0, 3840, 2160), |scale: f64| screen(0, 0, 3840, 2160, scale));
    let both = [main(1.5), screen(-3840, 0, 3840, 2160, 1.5)];
    assert_eq!(beside(r(1035, 489, 1770, 1110), 1.5, game, &both).unwrap()[1], r(-2805, 489, 1770, 1110), "on the game's screen: moved");
    for w in [r(-3000, 100, 1770, 1110), r(-1770, 0, 1770, 1110)] { assert_eq!(beside(w, 1.5, game, &both), Some([w, w]), "already beside it: left alone"); }
    assert_eq!(beside(r(-100, 100, 1770, 1110), 1.5, game, &both).unwrap()[1], r(-2805, 489, 1770, 1110), "half over the game: moved");
    assert_eq!(beside(r(100, 100, 1770, 1110), 1.5, game, &[main(1.5)]), None, "one screen only");
    // The same size to the eye on a screen with another scale: 200 to 100 percent, 150 to 100, 100 to 150, and a screen above the main one.
    for (from, w, to, end) in [
        (2.0, r(740, 292, 2360, 1480), screen(3840, 0, 1920, 1080, 1.0), r(4210, 146, 1180, 740)),
        (1.5, r(1035, 489, 1770, 1110), screen(-1920, 300, 1920, 1080, 1.0), r(-1550, 446, 1180, 740)),
        (1.0, r(1330, 686, 1180, 740), screen(3840, 0, 3840, 2160, 1.5), r(4875, 489, 1770, 1110)),
        (1.5, r(1035, 489, 1770, 1110), screen(500, -1440, 2560, 1440, 1.0), r(1190, -1114, 1180, 740)),
        // Larger than the free part of the screen: it gets smaller, and its top stays in sight.
        (1.0, r(1330, 686, 1180, 740), screen(-1366, 0, 1366, 768, 1.0), r(-1273, 0, 1180, 720)),
        (1.5, r(0, 0, 3840, 2088), screen(3840, 0, 1280, 720, 1.0), r(3840, 0, 1280, 672)),
    ] {
        let [first, last] = beside(w, from, game, &[main(from), to]).unwrap();
        assert_eq!(last, end);
        // Windows may change the size after the first step. Neither before nor after that does it leave the screen.
        for by in [1.0, to.scale / from] { let (w, h) = ((first.w as f64 * by) as i32, (first.h as f64 * by) as i32); assert!(first.x >= to.free.x && first.y >= to.free.y && first.x + w <= to.free.x + to.free.w && first.y + h <= to.free.y + to.free.h, "{first:?} {by}"); }
    }
}

#[test]
fn a_new_version_is_noticed() {
    use peel_lib::{made, replaced};
    let dir = std::env::temp_dir().join(format!("peel-test-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let (app, old) = (dir.join("app.exe"), dir.join("app.old.exe"));
    std::fs::write(&app, "one").unwrap();
    std::fs::File::options().write(true).open(&app).unwrap().set_modified(std::time::SystemTime::now() - std::time::Duration::from_secs(600)).unwrap();
    let then = made(&app);
    assert!(!replaced(&app, then), "same file: just show the window");
    // The way an update is put in place while the old version runs.
    std::fs::rename(&app, &old).unwrap();
    assert!(!replaced(&app, then), "nothing there to switch to");
    std::fs::write(&app, "two").unwrap();
    assert!(replaced(&app, then) && !replaced(&app, None));
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn summoner_spells_follow_lane_and_champion() {
    let rift = |lane: &str, usual: &[i64]| spells(false, lane, usual, None);
    assert_eq!(["TOP", "JUNGLE", "MIDDLE", "BOTTOM", "UTILITY"].map(|r| rift(r, &[]).unwrap()), [[4, 12], [4, 11], [4, 12], [4, 21], [4, 14]]);
    assert_eq!((rift("TOP", &[4, 14]), rift("JUNGLE", &[11, 14]), rift("", &[6, 14])), (Some([4, 14]), Some([11, 14]), Some([6, 14])));
    assert_eq!((rift("TOP", &[4, 11]), rift("JUNGLE", &[4, 14])), (Some([4, 12]), Some([4, 11])), "Smite belongs to the jungle only");
    // Flash stays on the key you use.
    assert_eq!((on_keys([4, 12], [4, 14], None, None), on_keys([4, 12], [14, 4], None, None)), ([4, 12], [12, 4]));
    assert_eq!((on_keys([4, 12], [14, 7], Some(true), None), on_keys([4, 12], [14, 7], Some(false), None)), ([4, 12], [12, 4]));
    assert_eq!(on_keys([11, 14], [14, 4], None, None), [14, 11], "Ignite was on the first key and stays there");
    // Unless Settings says where it belongs.
    assert_eq!((on_keys([4, 12], [14, 4], Some(false), flash_side("left")), on_keys([4, 12], [4, 14], Some(true), flash_side("right"))), ([4, 12], [12, 4]));
    assert_eq!((on_keys([11, 14], [14, 4], None, flash_side("left")), flash_side("auto")), ([14, 11], None), "without Flash there is nothing to place");
    let g = |a: i64, b: i64| json!({ "participants": [{ "spell1Id": a, "spell2Id": b }] });
    assert_eq!((flash_key(&json!({ "games": { "games": [g(4, 14), g(4, 11), g(14, 4), g(14, 32)] } })), flash_key(&json!({}))), (Some(true), None));
}

#[test]
fn every_mode_gets_spells_it_has() {
    // As League lists them on 25 December 2026.
    let (aram, mayhem, urf) = (HashSet::from([1, 3, 4, 6, 7, 13, 14, 21, 32]), HashSet::from([1, 4, 6, 7, 13, 14, 21, 32]), HashSet::from([1, 3, 4, 6, 7, 11, 14, 21]));
    assert_eq!((spells(true, "", &[32, 6], Some(&aram)), spells(true, "", &[], Some(&aram)), spells(true, "", &[], None)), (Some([32, 6]), Some([4, 32]), Some([4, 32])));
    assert_eq!((spells(true, "", &[4, 3], Some(&aram)), spells(true, "", &[4, 3], Some(&mayhem))), (Some([4, 3]), Some([4, 32])), "Mayhem has no Exhaust");
    // URF has no Teleport, and no lanes either: a jungler gets no Smite there.
    assert_eq!((spells(false, "", &[4, 12], Some(&urf)), spells(false, "", &[4, 11], Some(&urf)), spells(false, "", &[4, 6], Some(&urf))), (Some([4, 14]), Some([4, 14]), Some([4, 6])));
    assert_eq!((spells(false, "JUNGLE", &[4, 14], Some(&mayhem)), spells(false, "", &[4, 14], Some(&HashSet::from([30, 31])))), (None, None), "rather none than a wrong one");
    // League's own spell for Ultimate Spellbook stays where it is.
    assert_eq!(SpellHand::default().step([4, 55], [4, 14], 0.0), None);
}

#[test]
fn your_own_spell_choice_wins() {
    let start = || { let mut h = SpellHand::default(); assert_eq!(h.step([14, 4], [11, 4], 0.0), Some([11, 4])); h };
    let mut h = start();
    assert_eq!((h.step([14, 4], [11, 4], 1.0), h.yours), (None, false), "League is a moment behind");
    assert_eq!((h.step([11, 4], [11, 4], 2.0), h.yours), (None, false));
    assert_eq!(h.step([11, 4], [12, 4], 9.0), Some([12, 4]), "you swapped lanes, so ours changes too");
    assert_eq!(h.step([12, 4], [12, 4], 10.0), None);
    assert_eq!((h.step([3, 4], [12, 4], 20.0), h.yours), (None, true), "you chose Exhaust");
    assert_eq!(h.step([12, 4], [11, 4], 30.0), None, "and from then on it is left alone");
    let mut h = start();
    h.step([11, 4], [11, 4], 1.0);
    assert_eq!((h.step([14, 4], [11, 4], 8.0), h.yours), (None, true), "changed back by you");
    let mut h = SpellHand::default();
    assert_eq!(h.step([11, 4], [11, 4], 0.0), None);
    assert_eq!((h.step([6, 4], [11, 4], 5.0), h.yours), (None, true), "changed before Peel set anything");
    let mut h = SpellHand::default();
    h.look([14, 4]);
    assert_eq!((h.step([11, 4], [11, 4], 1.0), h.yours), (None, true), "you picked the very same ones, so they stay with another champion too");
    assert_eq!(h.step([11, 4], [12, 4], 2.0), None);
    let mut h = start();
    h.landed([11, 4]);
    assert_eq!((h.step([14, 4], [11, 4], 1.0), h.yours), (None, true), "League had shown ours already, so you put the old ones back");
    // Told once, when League shows them. Not for spells that were there already or that League refused.
    let mut h = start();
    assert_eq!((h.landed([14, 4]), h.landed([11, 4]), h.landed([11, 4])), (None, Some([14, 4]), None));
    let mut h = start();
    h.refuse();
    assert_eq!((h.landed([11, 4]), SpellHand::default().landed([11, 4])), (None, None));
    // Peel comes in the middle: after a restart it knows what it set, and otherwise they may be yours.
    let mut h = SpellHand::join(false, Some([11, 4]));
    assert_eq!((h.landed([11, 4]), h.step([11, 4], [12, 4], 100.0)), (None, Some([12, 4])));
    let mut h = SpellHand::join(false, Some([11, 4]));
    assert_eq!((h.step([14, 4], [12, 4], 100.0), h.yours, h.late), (None, true, false), "you changed them while it was closed");
    let mut h = SpellHand::join(false, None);
    assert_eq!((h.step([14, 4], [12, 4], 0.0), h.yours, h.late), (None, true, true));
    let h = SpellHand::join(true, Some([11, 4]));
    assert_eq!((h.yours, h.late), (true, false));
    // You click Peel's own: from then on they aren't yours any more, whatever was there and however late it came.
    let mut h = SpellHand::join(false, None);
    h.step([14, 4], [12, 4], 0.0);
    h.ask([14, 4]);
    assert_eq!((h.step([14, 4], [12, 4], 1.0), h.yours, h.late), (Some([12, 4]), false, false));
    h.ask([12, 4]);
    assert_eq!((h.step([14, 4], [12, 4], 2.0), h.yours), (None, false), "a second click, while League still shows the old ones");
    assert_eq!((h.step([12, 4], [12, 4], 3.0), h.step([3, 4], [12, 4], 9.0), h.yours), (None, None, true), "yours again");
    let mut h = SpellHand::default();
    for _ in 0..3 { h.step([14, 4], [12, 4], 0.0); h.refuse(); }
    assert_eq!(h.step([14, 4], [12, 4], 1.0), None, "League refused often enough");
    h.ask([14, 4]);
    assert_eq!(h.step([14, 4], [12, 4], 2.0), Some([12, 4]), "but a click tries again");
    // Setting them was turned off. What you do meanwhile still counts once it is on again.
    let mut h = SpellHand::default();
    h.watch([0, 0]); h.watch([14, 4]); h.watch([14, 4]);
    assert!(!h.yours);
    h.watch([3, 4]);
    assert_eq!((h.step([3, 4], [11, 4], 1.0), h.yours), (None, true));
    let mut h = start();
    h.watch([14, 4]);
    assert!(!h.yours, "League is a moment behind here too");
    h.landed([11, 4]); h.watch([11, 4]);
    assert!(!h.yours);
    h.watch([14, 4]);
    assert_eq!((h.step([11, 4], [12, 4], 1.0), h.yours), (None, true), "away and back is a choice too");
    // League said no. Finding the old spells afterwards is not a choice you made.
    let mut h = start();
    h.refuse();
    assert_eq!((h.step([14, 4], [11, 4], 9.0), h.yours), (Some([11, 4]), false), "tried again");
    h.refuse(); h.step([14, 4], [11, 4], 10.0); h.refuse();
    assert_eq!((h.step([14, 4], [11, 4], 11.0), h.yours), (None, false), "but not for ever");
    let mut h = start();
    h.refuse();
    assert_eq!((h.step([11, 4], [11, 4], 9.0), h.yours), (None, true), "League said no, so you set them yourself");
    assert_eq!(h.step([11, 4], [12, 4], 10.0), None, "and they stay with another champion too");
}

#[test]
fn settings_from_an_older_version_keep_working() {
    // `ults` was the switch for a part that is gone.
    let s: peel_lib::engine::Settings = serde_json::from_str(r#"{"autoRunes":false,"ults":true}"#).unwrap();
    assert!(!s.auto_runes && s.overlay && s.best_pick && s.items && s.close_to_tray && !s.start_with_windows);
    assert_eq!((s.flash.as_str(), s.shortcut.as_str()), ("auto", "Ctrl+Shift+X"));
    assert!(s.shortcut.parse::<tauri_plugin_global_shortcut::Shortcut>().is_ok() && "Ctrl+Alt+1".parse::<tauri_plugin_global_shortcut::Shortcut>().is_ok() && "F9".parse::<tauri_plugin_global_shortcut::Shortcut>().is_ok());
}

#[test]
fn a_changed_setting_leaves_the_others_alone() {
    let was = peel_lib::engine::Settings { start_with_windows: false, flash: "left".into(), ..Default::default() };
    let change = |v: serde_json::Value| was.with(v.as_object().unwrap().clone());
    let now = change(json!({ "details": false })).unwrap();
    assert!(!now.details && now.overlay && !now.start_with_windows && now.flash == "left");
    assert_eq!(change(json!({ "shortcut": "F9" })).unwrap().shortcut, "F9");
    assert!(change(json!({ "overlay": "maybe" })).is_none());
}

/// The keys are also looked at in the game, so every shortcut that Settings offers has to be known there.
#[test]
fn the_shortcut_is_known_as_keys() {
    use peel_lib::vision::key_codes;
    assert_eq!(key_codes("Ctrl+Shift+X"), Some(([true, false, true], 0x58)));
    assert_eq!(key_codes("Ctrl+Alt+Shift+Y"), Some(([true; 3], 0x59)));
    assert_eq!(key_codes("Ctrl+Alt+1"), Some(([true, true, false], 0x31)));
    assert_eq!((key_codes("F6"), key_codes("F11")), (Some(([false; 3], 0x75)), Some(([false; 3], 0x7A))));
    assert!(key_codes("Ctrl+Shift").is_none() && key_codes("Ctrl+Shift+Space").is_none() && key_codes("").is_none());
}

#[test]
fn the_shortcut_hides_everything_and_space_only_the_cards() {
    use peel_lib::{engine::{Game, State}, lobby::Lobby};
    let seen = |s: &State| (s.hidden, s.away);
    let mut s = State { phase: "idle".into(), ..Default::default() };
    s.hide(); s.put_away();
    assert_eq!(seen(&s), (false, false), "nothing to hide between games");
    (s.phase, s.lobby) = ("loading".into(), Some(Lobby::default()));
    s.put_away(); assert_eq!(seen(&s), (false, true));
    s.hide(); assert_eq!(seen(&s), (false, false), "either key brings back what the other one hid");
    s.hide(); assert_eq!(seen(&s), (true, false));
    s.put_away(); assert_eq!(seen(&s), (false, false));
    (s.phase, s.game) = ("game".into(), Some(Game::default()));
    s.put_away(); assert_eq!(seen(&s), (false, false), "Space belongs to the game by now");
    s.hide(); assert_eq!(seen(&s), (true, false));
    s.hide(); assert_eq!(seen(&s), (false, false));
    // Without the loading screen cards there is still an overlay to come.
    s = State { phase: "loading".into(), ..Default::default() };
    s.hide(); assert!(s.hidden);
    // In ARAM's champion select there are marks to hide, on the Rift there is nothing.
    let mut sel = peel_lib::engine::Select::default();
    s = State { phase: "select".into(), mode: "rift".into(), select: Some(sel.clone()), ..Default::default() };
    s.hide(); assert!(!s.hidden && !s.choosing());
    sel.shown = vec![1];
    s = State { mode: "aram".into(), select: Some(sel), ..s };
    s.hide(); assert!(s.hidden && s.choosing());
}

/// Uses its own name in Windows' list, and removes it again.
#[test]
#[cfg(windows)]
fn starting_with_windows_can_be_turned_on_and_off() {
    use peel_lib::startup::{command, set};
    let name = "Peel test";
    set(name, Some("\"C:\\Some folder\\Peel.exe\" --quiet")).unwrap();
    let there = command(name);
    set(name, None).unwrap();
    assert_eq!((there.as_deref(), command(name)), (Some("\"C:\\Some folder\\Peel.exe\" --quiet"), None));
}

#[test]
fn combos_are_read_and_chosen() {
    assert_eq!(combo_keys("Q + E + W + R"), Some(vec!["Q", "E", "W", "R"]));
    assert_eq!(combo_keys("E+Tiamet+Q2+AA+F"), Some(vec!["E", "Tiamat", "Q", "A", "Flash"]));
    assert_eq!((combo_keys("AWA"), combo_keys("AAA+Q")), (Some(vec!["A", "W", "A"]), Some(vec!["A", "A", "A", "Q"])));
    for name in ["Maximum Range Q", "ult combo", "Dragon Steal 2", "[Calibrum] Q + A", "Q", "2", "", "é + Q"] { assert_eq!(combo_keys(name), None, "{name}"); }
    let got = |v: &[&str]| { let all: Vec<_> = v.iter().map(|n| (n.to_string(), "aaaaaaaaaaa".to_string())).collect();
        combos(&all).into_iter().map(|c| if c.keys.is_empty() { c.name } else { format!("{}: {}", c.kind, c.keys.join(" ")) }).collect::<Vec<_>>() };
    assert_eq!(got(&["Maximum Range Q", "Q + E + W", "Q + E + W + R"]), ["With your ultimate: Q E W R", "Basic: Q E W", "Maximum Range Q"]);
    assert_eq!(got(&["QFA", "ult combo", "damage dealing combo", "Q + Flash full combo"]), ["With Flash: Q Flash A", "Ult combo", "Damage dealing combo"]);
    assert_eq!(got(&["AAA+Q+A+W+A+Q+AA", "AEWA"]), ["Basic: A E W A"], "as many abilities, fewer steps");
    assert!(got(&[]).is_empty());
    assert!(is_video("zHtoY2rbyqc") && !is_video("zHtoY2rbyq") && !is_video("a&b=c d/../") && !is_video(""));
}

#[test]
fn your_games_are_kept_and_never_counted_twice() {
    let g = |id: i64, queue: i64, mode: &str, secs: i64| json!({ "gameId": id, "gameCreation": id * 1000, "gameDuration": secs, "queueId": queue, "gameMode": mode,
        "participants": [{ "championId": 53, "stats": { "win": id % 2 == 0, "kills": 1, "deaths": 2, "assists": 3, "totalDamageDealtToChampions": 9000, "totalMinionsKilled": 10, "neutralMinionsKilled": 4, "item0": 3190, "item1": 0, "item2": 3050, "item6": 3364 } }] });
    let page = |l: Vec<serde_json::Value>| mine::read(&json!({ "games": { "games": l } }));
    let mut me = mine::Me::default();
    assert!(me.add(page(vec![g(2, 2400, "KIWI", 1200), g(1, 420, "CLASSIC", 1800)])));
    assert!(me.add(page(vec![g(3, 420, "CLASSIC", 200), g(2, 2400, "KIWI", 1200)])));
    assert!(!me.add(page(vec![g(3, 420, "CLASSIC", 200)])), "nothing new");
    assert_eq!(me.games.iter().map(|g| (g.id, g.mode.as_str(), g.won, g.remake)).collect::<Vec<_>>(), [(3, "solo", false, true), (2, "mayhem", true, false), (1, "solo", false, false)], "newest first");
    assert_eq!((me.games[1].items.clone(), me.games[1].cs, me.games[1].kda), (vec![3190, 3050], 14, [1, 2, 3]), "no empty slots and no ward");
    assert_eq!([mine::kind(440, "CLASSIC"), mine::kind(400, "CLASSIC"), mine::kind(450, "ARAM"), mine::kind(4300, "JADE"), mine::kind(3262, "CLASSIC"), mine::kind(900, "URF"), mine::kind(0, "CLASSIC"), mine::kind(1700, "CHERRY")], ["flex", "normal", "aram", "classic", "classic", "other", "other", "arena"]);
    assert!(mine::read(&json!(null)).is_empty());
    assert_eq!((me.record(53, true), me.record(53, false), me.record(54, true)), (Some([1, 1]), Some([0, 1]), None), "Rift apart from ARAM, no remakes");
}

#[test]
fn reading_games_leaves_no_hole() {
    let games = |ids: std::ops::RangeInclusive<i64>| ids.rev().map(|id| mine::Past { id, at: id, ..Default::default() }).collect::<Vec<_>>();
    let mut me = mine::Me::default();
    assert!(!me.take(games(81..=100), false) && !me.whole, "twenty is all the client remembers, and not all there is");
    assert!(me.take(games(44..=100), false) && me.whole, "fewer than it was asked for, so these are all");
    assert!(me.take(games(82..=101), true), "one new game, and the rest is known");
    // Fifty games later the newest twenty don't reach what was there.
    assert!(!me.take(games(132..=151), true) && !me.whole);
    assert!(me.take(games(1..=151), false) && me.games.windows(2).all(|w| w[0].id == w[1].id + 1), "no game is missing in between");
    assert!(mine::Me::default().take(vec![], false) && !mine::Me::default().take(games(1..=20), true), "none at all, and twenty since the last look");
}

#[test]
fn champions_are_placed_by_tier() {
    let row = |champ: i64, games: i64, tier: Option<i64>, place: i64| Rate { champ, games, wins: games / 2, tier, place, ..Default::default() };
    let t: Tiers = HashMap::from([("TOP".to_string(), vec![row(1, 900, Some(2), 9), row(2, 100, Some(1), 3), row(5, 800, Some(0), 1)]), ("MIDDLE".to_string(), vec![row(2, 500, Some(5), 60), row(3, 500, Some(1), 1), row(4, 10, None, 0)])]);
    let p = placed(&t);
    assert_eq!(p.iter().map(|p| (p.champ, p.role.as_str(), p.grade, p.main)).collect::<Vec<_>>(), [(5, "TOP", 'S', true), (3, "MIDDLE", 'S', true), (2, "TOP", 'S', false), (1, "TOP", 'A', true), (2, "MIDDLE", 'D', true)], "without a tier it is left out");
}

#[test]
fn copied_tier_lists_name_every_champion() {
    let s = statics();
    for mode in ["aram", "mayhem"] {
        let b = copied(mode, &s.champs);
        assert_eq!(b.champs.iter().map(|p| p.champ).collect::<HashSet<_>>().len(), b.champs.len(), "{mode}: nobody twice");
        // A champion released after the copy may be missing, a misspelt name may not.
        assert!(b.champs.len() >= 173 && b.patch.starts_with("2"), "{mode}: {} of {}", b.champs.len(), s.champs.len());
        assert!(b.champs.is_sorted_by_key(|p| "SABCD ".find(p.grade).unwrap()), "{mode}: best first");
    }
    assert!(["aram", "mayhem"].iter().all(|m| copied(m, &s.champs).champs.iter().all(|p| p.grade != ' ' && p.rate > 0.4 && p.rate < 0.6)));
    let aram = copied("aram", &s.champs).champs;
    let mean = aram.iter().map(|p| p.rate).sum::<f64>() / aram.len() as f64;
    assert!((mean - 0.5).abs() < 0.01, "ARAM's win rates are real ones: {mean}");
    assert!(copied("solo", &s.champs).champs.is_empty());
}

#[test]
fn patch_notes_are_taken_apart() {
    let html = r#"<h2 id="patch-top">&nbsp;</h2><blockquote class="blockquote context"><p>Hi <i>there</i>!<br><br>Bye</p></blockquote><div class="context-designers"><span class="context-designer"><img src="https://cmsassets.rgpub.io/a.png">Someone</span></div>
        <header><h2>Champions</h2></header><div class="content-border"><div><p><a class="reference-link"><img src="https://am-a.akamaihd.net/image?f=https://ddragon.leagueoflegends.com/cdn/1/img/champion/Annie.png"></a></p><h3 class="change-title"><a>Annie</a></h3>
        <blockquote><p>Too strong &amp; fast.</p></blockquote><h4 class="change-detail-title ability-title"><img src="https://ddragon.leagueoflegends.com/cdn/1/img/spell/Q.png">Q - Cunning</h4>/Slam<ul><li><strong>Damage</strong>: 150 &rArr; <strong>125</strong></li>
        <li><span style="background-color:#53ad56;"><strong>&nbsp; NEW &nbsp;</strong></span>&nbsp;<strong>Range</strong>: 500</li><li>Fixed a <strong>bug</strong>: it works</li></ul></div></div>
        <h2>Skins</h2><div class="content-border"><p><img src="https://cmsassets.rgpub.io/x-1920x1080.jpg"></p><h4 class="skin-title"><a>Santa</a></h4><p><img src="https://evil.example/x.png"><script>alert(1)</script></p><h4><strong>AUGMENTS</strong></h4><p>End</p></div>"#;
    let (intro, s) = patch::read_body(html);
    assert_eq!(intro, "Hi there!\n\nBye");
    assert_eq!(s.iter().map(|s| s.name.as_str()).collect::<Vec<_>>(), ["Champions", "Skins"]);
    let a = &s[0].parts[0];
    assert_eq!((a.name.as_str(), a.icon.as_str()), ("Annie", "https://ddragon.leagueoflegends.com/cdn/1/img/champion/Annie.png"));
    let ch = |t: &str, w: &str, b: &str, n: &str| Block::Change { tag: t.into(), what: w.into(), before: b.into(), after: n.into() };
    assert_eq!(a.blocks, [Block::Why { text: "Too strong & fast.".into() }, Block::Head { text: "Q - Cunning/Slam".into(), icon: "https://ddragon.leagueoflegends.com/cdn/1/img/spell/Q.png".into() },
        ch("", "Damage", "150", "125"), ch("New", "Range", "", "500"), ch("", "", "", "Fixed a bug: it works")]);
    assert_eq!(s[1].parts[0].blocks, [Block::Picture { url: "https://cmsassets.rgpub.io/x-1920x1080.jpg".into(), text: "Santa".into() }, Block::Group { text: "Augments".into() }, Block::Text { text: "End".into() }], "no foreign picture and no script");
    assert!(patch::is_id("patch-26-3-notes") && !patch::is_id("../x") && !patch::is_id("a?b"));
    for broken in ["<", "<li", "<h4>", "a & b &zzz; <li>x", "</div></li>⇒", "<ul><li><strong>abc</strong><h4>x</h4>éé</li>"] { patch::read_body(broken); }
}

#[test]
fn riot_really_publishes_patch_notes() {
    tokio::runtime::Runtime::new().unwrap().block_on(async {
        let list = patch::list().await.expect("the list");
        assert!(list.len() > 20 && list.iter().all(|c| c.name.contains('.') && c.date.len() == 10));
        for c in list.iter().step_by(6) {
            let n = patch::notes(&c.id).await.expect(&c.id);
            let blocks: Vec<&Block> = n.sections.iter().flat_map(|s| &s.parts).flat_map(|p| &p.blocks).collect();
            let changes = blocks.iter().filter(|b| matches!(b, Block::Change { before, .. } if !before.is_empty())).count();
            println!("{} {}: {} sections, {} blocks, {changes} changes", n.name, n.date, n.sections.len(), blocks.len());
            assert!(n.name == c.name && n.sections.len() >= 4 && changes > 15 && !n.intro.is_empty());
        }
    });
}

/// Parts of a real 4K screenshot from an ARAM game, and item pictures as the app loads them.
fn picture(name: &str) -> Shot { decode(&std::fs::read(format!("{}/tests/hud/{name}.png", env!("CARGO_MANIFEST_DIR"))).unwrap()).unwrap() }
/// The real minimap with some relics changed: the ground without a cross, a champion on it, or our own number over it. `lit` is a place your team can see.
fn relics(change: &[(usize, char)], lit: bool) -> Shot {
    let mut s = picture("minimap");
    for (i, what) in change {
        let (x, y) = [(299, 377), (343, 328), (409, 264), (461, 221)][*i];
        let ground: Vec<f64> = { let i = ((y - 9) * s.w as i32 + x - 7) as usize * 4; s.px[i..i + 3].iter().map(|v| *v as f64).collect() };
        for dy in -24..25i32 { for dx in -24..25i32 {
            let p = ((y + dy) * s.w as i32 + x + dx) as usize * 4;
            let mut c: Vec<f64> = s.px[p..p + 3].iter().map(|v| *v as f64).collect();
            if *what != 'x' && dx * dx + dy * dy <= 49 { c = ground.clone(); }
            if lit { c.iter_mut().for_each(|v| *v = (*v * 2.7).min(255.0)); }
            if *what == 'c' && dx * dx + dy * dy <= 400 { c = vec![(dx * 9 + 120) as f64, 60.0, (dy * 9 + 120) as f64]; }
            if *what == 'n' || *what == 'x' && !lit { if dx.abs() < 20 && dy.abs() < 12 { c.iter_mut().for_each(|v| *v = *v * 0.5 + 6.0); if (dx.abs() == 6 || dx.abs() == 14) && dy.abs() < 7 { c = vec![245.0; 3]; } } }
            for k in 0..3 { s.px[p + k] = c[k].clamp(0.0, 255.0) as u8; }
        } }
    }
    s
}
/// Whole seconds of every number on the minimap, from your side to theirs, with `<` for one that can be back sooner.
fn numbers(r: &[Relic]) -> String { r.iter().map(|r| format!("{}{}", if r.most { "<" } else { "" }, r.left.ceil())).collect::<Vec<_>>().join(" ") }

#[test]
fn relics_count_down_from_the_first_second_on() {
    let (real, mut t) = (picture("minimap"), Relics::default());
    assert_eq!(numbers(&t.step(&real, 2160.0, &[1.0], 5.0)), "145 100 100 145");
    let first = t.step(&real, 2160.0, &[1.0], 104.0);
    assert_eq!(numbers(&first), "46 1 1 46");
    assert!((first[1].x - 343.5).abs() < 1.5 && (first[1].y - 327.8).abs() < 1.5 && (first[1].size - 509.0).abs() < 2.0, "right on the relic: {first:?}");
    assert_eq!(numbers(&t.step(&real, 2160.0, &[1.0], 105.5)), "45 45");
    assert_eq!(numbers(&t.step(&real, 2160.0, &[1.0], 150.5)), "");
    // The next game starts at zero again, and the minimap is still where it was.
    assert_eq!(numbers(&t.step(&real, 2160.0, &[1.0], 3.0)), "147 102 102 147");
}

#[test]
fn a_taken_relic_counts_down_and_always_again() {
    // The second one is a sharp Mac screen, where nobody knows how large League's pixels are.
    for sizes in [&[1.0][..], &[1.0, 2.0]] {
    let mut t = Relics::default();
    let mut look = |change: &[(usize, char)], lit: bool, from: f64, to: f64| { let (s, mut now, mut last) = (relics(change, lit), from, String::new()); while now <= to { last = numbers(&t.step(&s, 2160.0, sizes, now)); now += 0.5; } last };
    assert_eq!(look(&[(1, 'x')], true, 200.0, 204.0), "");
    // Three times in a row. The old way lost count after the first few.
    for n in 0..3 {
        let at = 204.5 + n as f64 * 200.0;
        assert_eq!(look(&[(1, 'c')], true, at, at + 4.0), "", "somebody standing on it hides it, which is not taking it");
        assert_eq!(look(&[(1, 'g')], true, at + 4.5, at + 6.0), "88", "the beam came 3 to 4 seconds after they stepped on it");
        assert_eq!(look(&[(1, 'c')], true, at + 6.5, at + 20.0), "74", "it runs on below a champion");
        assert_eq!(look(&[(1, 'x')], true, at + 93.5, at + 199.5), "", "and is over when it is back");
    }
    }
}

#[test]
fn relics_are_seen_on_a_sharp_mac_screen() {
    use peel_lib::{hud::spot_in, mac::cut, vision::closeness};
    assert_eq!([closeness(2160, 1.0), closeness(1080, 1.0), closeness(900, 1.0), closeness(800, 1.0)], [(1, vec![1.0]), (1, vec![1.0]), (2, vec![2.0]), (3, vec![3.0])], "as on Windows");
    assert_eq!([closeness(1080, 2.0), closeness(956, 2.0), closeness(800, 2.0)], [(2, vec![1.0, 2.0]), (2, vec![1.0, 2.0]), (3, vec![1.5, 3.0])]);
    let all = [0, 1, 2, 3];
    for (what, lit, want) in [('x', false, Spot::Cross), ('x', true, Spot::Cross), ('g', true, Spot::Bare)] {
        let s = relics(&all.map(|i| (i, what)), lit);
        // League draws every pixel of the screen, or only every point and macOS makes that twice as large.
        let large = cut(&s.px, s.w * 4, (s.w, s.h), (0.0, 0.0, s.w as f64, s.h as f64), (s.w * 2, s.h * 2));
        for (s, game_h) in [(&s, 2160.0), (&large, 4320.0)] { let m = find_map(s, game_h, false).unwrap(); assert_eq!(all.map(|i| spot_in(s, &m, i, &[1.0, 2.0], false).0), [want; 4], "{what} {lit} {game_h}"); }
    }
    // A 14 inch MacBook Pro shows 1512 x 982 points, and the smallest minimap there is about this large.
    let s = relics(&[(0, 'g'), (1, 'g'), (2, 'g'), (3, 'g')], true);
    let small = cut(&s.px, s.w * 4, (s.w, s.h), (0.0, 0.0, s.w as f64, s.h as f64), (s.w * 9 / 10, s.h * 9 / 10));
    let m = find_map(&small, 1944.0, false).unwrap();
    assert_eq!(all.map(|i| spot_in(&small, &m, i, &[1.0, 2.0], false).0), [Spot::Bare; 4]);
}

#[test]
fn a_part_is_cut_out_of_the_picture_a_mac_sends() {
    use peel_lib::mac::{cut, overlap};
    // Four by two pixels, and every line has eight more bytes at its end, as macOS likes to have them.
    let v = |x: usize, y: usize| (x * 40 + y * 100) as u8;
    let mut px = vec![9u8; 2 * 24];
    for y in 0..2 { for x in 0..4 { px[y * 24 + x * 4..][..3].fill(v(x, y)); } }
    let get = |from, out: (usize, usize)| { let s = cut(&px, 24, (4, 2), from, out); assert_eq!((s.w, s.h, s.px.len()), (out.0, out.1, out.0 * out.1 * 4)); s.px.chunks_exact(4).map(|p| p[0]).collect::<Vec<_>>() };
    assert_eq!(get((1.0, 0.0, 2.0, 2.0), (2, 2)), [40, 80, 140, 180], "as it is");
    assert_eq!(get((0.0, 0.0, 4.0, 2.0), (2, 1)), [70, 150], "half as large");
    assert_eq!(get((0.0, 0.0, 2.0, 1.0), (4, 2)), [0, 10, 30, 50, 25, 35, 55, 75], "twice as large, without hard steps");
    assert_eq!(get((-2.0, 1.0, 4.0, 3.0), (4, 3)), [0, 0, 100, 140, 0, 0, 0, 0, 0, 0, 0, 0], "black beyond the edge");
    let r = |x, y, w, h| Rect { x, y, w, h };
    use peel_lib::vision::Rect;
    assert_eq!((overlap(r(-100, 50, 800, 600), r(0, 0, 1512, 982)), overlap(r(0, 0, 1512, 982), r(0, 0, 1512, 982)), overlap(r(1512, 0, 10, 10), r(0, 0, 1512, 982))), (Some(r(0, 50, 700, 600)), Some(r(0, 0, 1512, 982)), None));
}

#[test]
fn a_relic_taken_unseen_says_at_most() {
    let mut t = Relics::default();
    let mut look = |change: &[(usize, char)], lit: bool, from: f64, to: f64| { let (s, mut now, mut last) = (relics(change, lit), from, String::new()); while now <= to { last = numbers(&t.step(&s, 2160.0, &[1.0], now)); now += 0.5; } last };
    // In fog the cross stays although it is long gone. Then your team walks up.
    assert_eq!(look(&[], false, 200.0, 240.0), "");
    assert_eq!(look(&[(2, 'g')], true, 240.5, 241.0), "<90");
    // Back sooner, and seen through our own number.
    assert_eq!(look(&[(2, 'n')], false, 241.5, 260.0), "<71");
    assert_eq!(look(&[(2, 'x')], false, 260.5, 262.0), "", "there again");
    // Peel opened in the middle of a game with two of them gone.
    let mut t = Relics::default();
    let s = relics(&[(0, 'g'), (3, 'g')], false);
    t.step(&s, 2160.0, &[1.0], 900.0);
    assert_eq!(numbers(&t.step(&s, 2160.0, &[1.0], 900.5)), "<90 <90");
    // Something over the whole minimap takes nothing, and the numbers stay.
    let grey = Shot { w: s.w, h: s.h, px: vec![40; s.w * s.h * 4] };
    assert_eq!(numbers(&t.step(&grey, 2160.0, &[1.0], 903.0)), "<88 <88");
}

/// A picture as on a screen that is `z` times as high.
fn sized(s: &Shot, z: f64) -> Shot {
    let (w, h) = ((s.w as f64 * z).round() as usize, (s.h as f64 * z).round() as usize);
    let at = |v: usize, i: usize, max: usize| (((v as f64 + (i as f64 + 0.5) / 6.0) / z) as usize).min(max - 1);
    let px = (0..w * h * 4).map(|p| { let (x, y, c) = (p / 4 % w, p / 4 / w, p % 4); ((0..36).map(|i| s.px[(at(y, i / 6, s.h) * s.w + at(x, i % 6, s.w)) * 4 + c] as usize).sum::<usize>() / 36) as u8 }).collect();
    Shot { w, h, px }
}

#[test]
fn leagues_own_relic_timers_are_read() {
    use Told::*;
    // The top of the scoreboard in recorded games: two of yours away, two of theirs away behind the augment cards, and a small HUD on another map and a 1440p screen.
    for (name, game_h, want) in [("board", 1080.0, [Left(74.0), Left(33.0), There, There]), ("board-dark", 1080.0, [There, There, Left(82.0), Left(75.0)]), ("board-small", 1440.0, [There, Left(76.0), Left(48.0), There])] {
        let real = picture(name);
        for h in [800.0, 1080.0, 1440.0, 2160.0] { assert_eq!(board(&sized(&real, h / game_h), h, 700.0), Some(want.map(Some)), "{name} at {h}"); }
    }
    // Everywhere else there is nothing to read.
    for name in ["minimap", "items"] { assert_eq!(board(&picture(name), 1080.0, 700.0), None, "{name}"); }
    // It is cut out in the same way as these pictures, on a wide screen too.
    let r = board_area(Rect { x: 100, y: 50, w: 1920, h: 1080 });
    assert_eq!((r.x, r.y, r.w, r.h), (100 + 960 - 173, 50, 389, 70));
    assert_eq!((picture("board").w, picture("board").h), (389, 70));
}

#[test]
fn leagues_own_timers_beat_the_minimap() {
    use Told::*;
    let mut t = Relics::default();
    let look = |t: &mut Relics, change: &[(usize, char)], lit: bool, from: f64, to: f64| { let (s, mut now, mut last) = (relics(change, lit), from, String::new()); while now <= to { last = numbers(&t.step(&s, 2160.0, &[1.0], now)); now += 0.5; } last };
    // Nobody saw it being taken, so all we know is "within 90 seconds". The scoreboard says 34.
    look(&mut t, &[], false, 200.0, 240.0);
    assert_eq!(look(&mut t, &[(2, 'g')], true, 240.5, 241.0), "<90");
    // It really comes back at 274.7. Each look narrows that down, until our number is the same as League's.
    for now in [241.1, 241.6, 241.8, 242.3, 242.75] { t.hear([Some(There), Some(There), Some(Left((274.7f64 - now).ceil())), Some(There)], now); }
    assert_eq!(look(&mut t, &[(2, 'g')], true, 243.0, 243.0), "32");
    assert_eq!(look(&mut t, &[(2, 'g')], true, 243.5, 274.5), "1");
    // Also one that the minimap never showed as taken, because somebody was standing on it. What can't be read changes nothing.
    t.hear([Some(Left(50.0)), None, None, Some(There)], 276.0);
    assert_eq!(look(&mut t, &[(0, 'c')], true, 276.5, 290.0), "36");
    assert_eq!(look(&mut t, &[], true, 290.5, 292.0), "34", "a cross that is only there for a moment is something else");
    assert_eq!(look(&mut t, &[(0, 'g')], true, 292.5, 325.0), "1");
    assert_eq!(look(&mut t, &[(0, 'x')], true, 325.5, 345.0), "", "back at the right time");
    // Taken again in sight, without the scoreboard. Then our own count starts again.
    assert_eq!(look(&mut t, &[(0, 'g')], true, 345.5, 346.5), "89");
    // League says that it lies there, whatever we thought.
    t.hear([Some(There); 4], 350.0);
    assert_eq!(look(&mut t, &[(0, 'c')], true, 350.5, 351.0), "");
}

/// One of Riot's minimaps in the lower right of a screen, in fog. Also where it is. `light` says how bright a place is, from 0 to 1 in both directions.
fn minimap(look: usize, game_h: f64, part: f64, tint: [f64; 3], light: impl Fn(f64, f64) -> f64) -> (Shot, f64, f64, f64) {
    let looks = std::fs::read("data/minimaps.gray").unwrap();
    assert_eq!(looks.len(), (GROUND.len() + 6) * 64 * 64, "ARAM's and six of the Rift");
    let (side, n) = (game_h * part, (game_h * 0.55) as usize);
    let (x0, y0) = (n as f64 - side * 1.0424, n as f64 - side * 1.0495);
    let grey = |x: usize, y: usize| looks[(look * 64 + y.min(63)) * 64 + x.min(63)] as f64;
    let mut s = Shot { w: n, h: n, px: vec![255; n * n * 4] };
    for y in 0..n { for x in 0..n {
        let (u, v) = (((x as f64 - x0) / side * 64.0 - 0.5).max(0.0), ((y as f64 - y0) / side * 64.0 - 0.5).max(0.0));
        let (a, b, p, q) = (u as usize, v as usize, u.fract(), v.fract());
        let inside = x as f64 >= x0 && y as f64 >= y0 && (x as f64) < x0 + side && (y as f64) < y0 + side;
        let l = if inside { light(u / 64.0, v / 64.0) * ((grey(a, b) * (1.0 - p) + grey(a + 1, b) * p) * (1.0 - q) + (grey(a, b + 1) * (1.0 - p) + grey(a + 1, b + 1) * p) * q) } else { ((x * 7 + y * 3) % 90) as f64 };
        for k in 0..3 { s.px[(y * n + x) * 4 + k] = (l * tint[2 - k]) as u8; }
    } }
    (s, x0, y0, side)
}

/// The number that Peel draws there, as dark as it can be: 1.1 em to each side and 0.6 up and down.
fn label(s: &mut Shot, r: &Relic) {
    let em = (r.size * 0.044).max(11.0);
    for y in (r.y - 0.6 * em) as usize..(r.y + 0.6 * em) as usize { for x in (r.x - 1.1 * em) as usize..(r.x + 1.1 * em) as usize { let at = (y * s.w + x) * 4; let c = if (x + y) % 5 < 2 { 250 } else { 12 }; s.px[at..at + 3].fill(c); } }
}

#[test]
fn inhibitors_count_down_where_they_stood() {
    // Every look of the Rift, partly in fog and in other sizes.
    for (i, (game_h, part)) in [(1080.0, 0.24), (1080.0, 0.473), (2160.0, 0.236), (1440.0, 0.29), (768.0, 0.21), (1440.0, 0.4)].into_iter().enumerate() {
        let (s, x0, y0, side) = minimap(GROUND.len() + i, game_h, part, [1.0; 3], |u, v| if (u * 5.0) as i32 % 2 == (v * 4.0) as i32 % 2 { 0.9 } else { 0.4 });
        assert!(find_map(&s, game_h, false).is_none(), "look {i} is no ARAM map");
        let mut place = Place::default();
        let m = place.step(&s, game_h, true, 0.0).unwrap_or_else(|| panic!("look {i} not found"));
        assert!((m.side - side).abs() < side * 0.012 && (m.x - x0).abs() < side * 0.012 && (m.y - y0).abs() < side * 0.012, "look {i}: {m:?}, and it is at {x0} {y0} {side}");
        // Blue's at the bottom, a third of the way in, and red's on top.
        let down = inhibs(&m, &[(0, 1500.0), (5, 1620.4)], 1700.0);
        assert_eq!(down.iter().map(|r| r.left.ceil()).collect::<Vec<_>>(), [100.0, 221.0]);
        for (r, (u, v)) in down.iter().zip([(0.2384, 0.9102), (0.7592, 0.0864)]) { assert!((r.x - x0 - u * side).abs() < side * 0.015 && (r.y - y0 - v * side).abs() < side * 0.015, "look {i}: {r:?}"); }
        assert!(inhibs(&m, &[(0, 1500.0)], 1800.0).is_empty(), "it is back after five minutes");
        // Our own numbers are in the next picture, and it has to be the same map.
        let mut ours = Shot { w: s.w, h: s.h, px: s.px.clone() };
        for r in inhibs(&m, &[0, 1, 2, 3, 4, 5].map(|i| (i, 1690.0)), 1700.0) { label(&mut ours, &r); }
        let seen = place.step(&ours, game_h, true, 0.5).unwrap_or_else(|| panic!("look {i} lost"));
        assert_eq!((seen.x, seen.y, seen.side, seen.look), (m.x, m.y, m.side, m.look));
        // The shop lies over it. The numbers stay where the minimap was seen last.
        assert!(place.step(&Shot { w: s.w, h: s.h, px: vec![20; s.px.len()] }, game_h, true, 1.0).is_none() && place.map == Some(seen));
    }
    let (s, x0, y0, side) = minimap(0, 1080.0, 0.24, [1.0; 3], |_, _| 0.37);
    assert!(find_map(&s, 1080.0, true).is_none(), "and ARAM is not the Rift");
    let m = find_map(&s, 1080.0, false).unwrap();
    let down = inhibs(&m, &[(1, 700.0), (4, 760.0)], 900.0);
    assert_eq!(down.iter().map(|r| r.left).collect::<Vec<_>>(), [50.0, 110.0], "they come back sooner in ARAM");
    for (r, (u, v)) in down.iter().zip([(0.241, 0.7515), (0.754, 0.2579)]) { assert!((r.x - x0 - u * side).abs() < 3.0 && (r.y - y0 - v * side).abs() < 3.0, "{r:?}"); }
    // On the smallest screen their numbers still leave the relics beside them alone.
    let (mut s, ..) = minimap(0, 800.0, 0.236, GROUND[0].map(|c| c * 3.0 / GROUND[0].iter().sum::<f64>()), |_, _| 0.37);
    let m = find_map(&s, 800.0, false).unwrap();
    let before = [0, 1, 2, 3].map(|i| spot(&s, &m, i, 1.0, false));
    for r in inhibs(&m, &[(1, 700.0), (4, 760.0)], 900.0) { label(&mut s, &r); }
    assert_eq!([0, 1, 2, 3].map(|i| spot(&s, &m, i, 1.0, false)), before);
}

#[test]
fn the_game_says_which_inhibitors_are_down() {
    let s = statics();
    let down = |events: serde_json::Value| live::parse(&json!({ "activePlayer": { "riotId": "me" }, "allPlayers": [{ "riotId": "me", "team": "ORDER" }], "events": { "Events": events }, "gameData": { "gameTime": 2000.0 } }), &s).unwrap().inhibs;
    let e = |what: &str, name: &str, at: f64| json!({ "EventName": what, what: name, "EventTime": at, "KillerName": "Minion_T200L0S14N0086" });
    assert_eq!(down(json!([e("TurretKilled", "Turret_TOrder_L0_P1_3812066093_0", 1400.0), e("InhibKilled", "Inhib_TOrder_L0_P1_2971077479_0", 1500.0), e("InhibKilled", "Inhib_TChaos_L2_P1_2351107073", 1620.5), e("InhibKilled", "Inhib_TChaos_L1_P1_1931666598_0", 1630.0)])), [(0, 1500.0), (5, 1620.5), (4, 1630.0)]);
    // One is back, and another one fell for the second time.
    assert_eq!(down(json!([e("InhibKilled", "Inhib_TOrder_L1_P1_196971597_0", 700.0), e("InhibKilled", "Inhib_TChaos_L1_P1_2432143522_0", 720.0), e("InhibRespawningSoon", "Inhib_TOrder_L1_P1_196971597_0", 935.0), e("InhibRespawned", "Inhib_TOrder_L1_P1_196971597_0", 950.0), e("InhibRespawned", "Inhib_TChaos_L1_P1_2432143522_0", 970.0), e("InhibKilled", "Inhib_TChaos_L1_P1_2432143522_0", 981.0)])), [(4, 981.0)]);
    // As in Riot's own description.
    assert_eq!(down(json!([e("InhibKilled", "Barracks_T2_R1", 1000.0), e("InhibKilled", "Barracks_T1_L1", 1001.0), e("InhibKilled", "Something_New", 1002.0), e("InhibKilled", "Inhib_T200_L1_P1_1931666598", 1003.0)])), [(3, 1000.0), (2, 1001.0), (4, 1003.0)]);
}

#[test]
fn every_look_of_the_aram_map_is_recognised() {
    // Riot's own pictures, in fog, in other sizes and on other screens. The inner relics are there and the outer ones are gone.
    for (i, (game_h, part)) in [(1080.0, 0.24), (1080.0, 0.354), (2160.0, 0.236), (1440.0, 0.29), (1440.0, 0.4)].into_iter().enumerate() {
        let (mut s, x0, y0, side) = minimap(i, game_h, part, GROUND[i].map(|c| c * 3.0 / GROUND[i].iter().sum::<f64>()), |_, _| 0.37);
        let n = s.w;
        let m = find_map(&s, game_h, false).unwrap_or_else(|| panic!("look {i} not found"));
        assert!(m.look == i && (m.side - side).abs() < side * 0.006 && (m.x - x0).abs() < 2.5 && (m.y - y0).abs() < 2.5, "look {i}: {m:?}, and it is at {x0} {y0} {side}");
        for r in [0, 3] { let (x, y) = m.relic(r); for d in -4..5 { for w in -1..2 { for (dx, dy) in [(d, w), (w, d)] { let p = ((y.round() as i32 + dy) * n as i32 + x.round() as i32 + dx) as usize * 4; s.px[p..p + 3].copy_from_slice(&[108, 186, 150]); } } } }
        assert_eq!([0, 1, 2, 3].map(|r| spot(&s, &m, r, 1.0, false)), [(Spot::Cross, false), (Spot::Bare, false), (Spot::Bare, false), (Spot::Cross, false)], "look {i}");
    }
}

#[test]
fn the_trinket_is_found_among_the_items() {
    let real = picture("items");
    // A staff in the second place, and the ARAM snack in the trinket slot. You are dead, so the snack is dark.
    let near = |name: &str, x: f64, y: f64| { let f = find_slot(&real, 2160.0, &picture(name)); assert!(f.is_some_and(|f| (f.0 - x).abs() < 4.0 && (f.1 - y).abs() < 4.0), "{name} {f:?}"); };
    near("3135", 319.0, 169.0); near("2052", 446.0, 171.0);
    assert!(Trinket::default().step(&real, 2160.0, &picture("2052"), 0.0).is_none(), "there, but it cannot be used now");
    assert!(find_slot(&real, 2160.0, &picture("3340")).is_none(), "there is no ward in this game");
    // A ward drawn into the trinket slot, bright, then dark while it recharges.
    let ward = picture("3340");
    let with = |light: f64| {
        let mut s = picture("items");
        for y in 0..48usize { for x in 0..48usize { let (i, j) = (((147 + y) * s.w + 422 + x) * 4, (y * 64 / 48 * ward.w + x * 64 / 48) * 4); for k in 0..3 { s.px[i + k] = (ward.px[j + k] as f64 * light) as u8; } } }
        s
    };
    let mut t = Trinket::default();
    let at = t.step(&with(1.0), 2160.0, &ward, 0.0).expect("ready");
    assert!((at.0 - 446.0).abs() < 3.0 && (at.1 - 171.0).abs() < 3.0 && (at.2 - 48.0).abs() < 4.0, "{at:?}");
    assert!(t.step(&with(0.4), 2160.0, &ward, 1.0).is_none(), "recharging");
    assert!(t.step(&with(1.0), 2160.0, &ward, 2.0).is_some());
}

#[test]
fn objectives_are_announced_ahead() {
    let k = |what: &'static str, at: f64, ours: bool| (what, at, Some(ours));
    let say = |now: f64, kills: &[(&str, f64, Option<bool>)]| objectives(now, kills).into_iter().map(|s| (s.name, s.left)).collect::<Vec<_>>();
    assert_eq!(say(240.0, &[]), [("Dragon", 60)]);
    assert!(say(270.0, &[]).is_empty() && say(300.0, &[]).is_empty(), "quiet in between, and once it is there");
    assert_eq!((say(290.0, &[]), say(470.0, &[]), say(890.0, &[]), say(1145.0, &[])), (vec![("Dragon", 10)], vec![("Void Grubs", 10)], vec![("Rift Herald", 10)], vec![("Baron", 55)]));
    assert_eq!(say(640.0, &[k("Dragon", 400.0, true)]), [("Dragon", 60)]);
    assert_eq!(say(1740.0, &[k("Baron", 1390.0, false)]), [("Baron", 10)]);
    // The fourth dragon for one team brings Elder Dragons, six minutes later.
    let soul: Vec<_> = (0..4).map(|i| k("Dragon", 400.0 + i as f64 * 310.0, true)).collect();
    assert_eq!(say(1330.0 + 300.0, &soul), [("Elder Dragon", 60)]);
    let mixed: Vec<_> = (0..4).map(|i| k("Dragon", 400.0 + i as f64 * 310.0, i % 2 == 0)).collect();
    assert_eq!(say(1330.0 + 290.0, &mixed), [("Dragon", 10)]);
}

#[test]
fn big_kills_are_read_with_their_team() {
    let s = statics();
    let p = |n: &str, team: &str| json!({"riotId": format!("{n}#1"), "riotIdGameName": n, "rawChampionName": "game_character_displayname_Vi", "championName": "Vi", "team": team, "level": 9, "isDead": false, "items": [], "scores": {}, "position": ""});
    let l = live::parse(&json!({"activePlayer": {"riotId": "me#1", "level": 9, "abilities": {}}, "allPlayers": [p("me", "ORDER"), p("foe", "CHAOS")], "gameData": {"gameMode": "CLASSIC", "mapNumber": 11, "gameTime": 900.0},
        "events": {"Events": [{"EventName": "DragonKill", "EventTime": 400.0, "DragonType": "Fire", "KillerName": "foe", "Assisters": []}, {"EventName": "DragonKill", "EventTime": 800.0, "DragonType": "Elder", "KillerName": "me"}, {"EventName": "BaronKill", "EventTime": 850.0, "KillerName": "Minion"}, {"EventName": "ChampionKill", "EventTime": 5.0}]}}), &s).unwrap();
    assert_eq!(l.kills, [("Dragon", 400.0, Some(false)), ("Elder", 800.0, Some(true)), ("Baron", 850.0, None)]);
}

#[test]
fn the_benchmark_is_about_this_game() {
    let p = |cs: i64, kda: [i64; 3], gold: i64| live::Player { cs, kills: kda[0], deaths: kda[1], assists: kda[2], gold, ..Default::default() };
    let (me, foe, other) = (p(142, [5, 2, 4], 6200), p(131, [3, 4, 8], 7000), p(20, [1, 1, 1], 3000));
    let rows = |b: Vec<report::Bench>| b.into_iter().map(|b| (b.name, b.mine, b.theirs, b.good)).collect::<Vec<_>>();
    assert_eq!(rows(report::bench(&me, &[&foe], false, 600.0)), [("Minions", 142, 131, true), ("Kills and assists", 9, 11, false), ("Item gold", 6200, 7000, false)]);
    assert_eq!(rows(report::bench(&me, &[&foe, &other], true, 600.0)), [("Deaths", 2, 3, true), ("Kills and assists", 9, 7, true), ("Item gold", 6200, 5000, true)]);
    assert_eq!([(1, 0.5), (1, 60.0), (1, 179.2), (1, 180.0), (5, 900.0), (0, 60.0)].map(|(foes, at)| report::bench_in(foes, at)), [180, 120, 1, 0, 0, 0], "a countdown until then");
    // The chart: every 15 seconds, against whoever is your opponent now, and turned back with the clock.
    let at = |champ: i64, gold: i64| live::Player { champ, gold, ..Default::default() };
    let mut t = report::Trend::default();
    for (time, mine, a, b) in [(1.0, 500, 500, 500), (9.0, 900, 0, 0), (16.0, 1000, 700, 1100), (40.0, 1500, 1800, 1000)] { t.step(time, &at(1, mine), &[&at(2, a), &at(3, b)]); }
    assert_eq!((t.lead(&[2]), t.lead(&[2, 3]), t.lead(&[9])), (vec![0, 300, -300], vec![0, 100, 100], vec![]));
    t.step(20.0, &at(1, 1000), &[&at(2, 700)]);
    assert_eq!(t.lead(&[2]), [0, 300]);
    assert!(report::bench(&me, &[&foe], false, 170.0).is_empty() && report::bench(&me, &[], false, 600.0).is_empty());
}

#[test]
fn a_smaller_screen_works_too() {
    // The same pictures as on a 1440p and a 1080p screen.
    for (a, b) in [(2, 3), (1, 2)] {
        let small = |s: Shot| { let (w, h) = (s.w * a / b, s.h * a / b); let mut px = vec![255u8; w * h * 4];
            for y in 0..h { for x in 0..w { for k in 0..3 { let mut sum = 0; for j in 0..4 { for i in 0..4 { sum += s.px[(((y * 4 + j) * b / a / 4).min(s.h - 1) * s.w + ((x * 4 + i) * b / a / 4).min(s.w - 1)) * 4 + k] as usize; } } px[(y * w + x) * 4 + k] = (sum / 16) as u8; } } }
            Shot { w, h, px } };
        let game_h = (2160 * a / b) as f64;
        let scale = a as f64 / b as f64;
        let mut r = Relics::default();
        r.step(&small(picture("minimap")), game_h, &[1.0], 1.0);
        assert!(r.place.map.is_some(), "{game_h}");
        assert!(find_slot(&small(picture("items")), game_h, &picture("3340")).is_none(), "{game_h}: the round icon under the items is no ward");
        let t = find_slot(&small(picture("items")), game_h, &picture("3135"));
        assert!(t.is_some_and(|t| (t.0 - 319.0 * scale).abs() < 3.0), "{game_h} {t:?}");
    }
}

#[test]
fn fullscreen_is_noticed_and_forgotten_in_time() {
    use peel_lib::engine::Screen;
    let looks = |s: &mut Screen, full: bool, n: usize| for _ in 0..n { s.see(full); };
    let mut s = Screen::default();
    assert_eq!(s.full, None, "nothing has told yet, so nothing is claimed");
    s.hear(true); assert_eq!(s.full, Some(true));
    looks(&mut s, false, 3); looks(&mut s, true, 9); looks(&mut s, false, 3);
    assert_eq!(s.full, Some(true), "opening and closing a game in Fullscreen changes nothing");
    s.over(); looks(&mut s, false, 6);
    assert_eq!(s.full, Some(false), "changed during the game");
    s.hear(true); assert_eq!(s.full, Some(false), "the client still gives its old answer");
    s.hear(false); s.hear(true); assert_eq!(s.full, Some(true), "changed again later");
    looks(&mut s, false, 6); s.restart(); s.hear(true);
    assert_eq!(s.full, Some(true), "a client that just started knows best");
}

#[test]
fn grown_items_are_bought_as_what_they_grow_from() {
    // Statistics name what players end with: Seraph's Embrace, Muramana, and boots from the mid lane quest.
    let row = |id: i64, rate: f64| json!({ "ids": [id], "pick_rate": rate });
    let b = read_build(&json!({ "data": { "summary": { "average_stats": { "play": 5000, "win_rate": 0.5 } }, "boots": { "ids": [3175], "play": 900 }, "core_items": { "ids": [3040, 6657, 3118], "play": 900 }, "fourth_items": [row(3157, 0.2), row(3003, 0.1)], "last_items": [row(3040, 0.79), row(3042, 0.1)] } })).unwrap();
    assert_eq!((b.items.clone(), b.used[&3003], b.used.get(&3040), b.used[&3004]), (vec![3003, 3020, 6657, 3118, 3157], 0.79, None, 0.1));
    assert_eq!(read_lane(&json!({ "last_items": [row(3040, 0.4), row(3003, 0.1)], "boots": [row(3171, 0.3)] })).used, HashMap::from([(3003, 0.4), (3158, 0.3)]), "the higher of the two");
    let s = statics();
    let page = item_sets(&s, 38, &[b], 12, false);
    assert!(page[0]["blocks"].as_array().unwrap().iter().any(|b| b["type"] == "Core Final Build" && b["items"][0]["id"] == "3003"), "{page:?}");
    // ARAM has its own Hubris, and Whispering Circlet only turns into something nobody buys.
    assert!([126697, 2526].iter().all(|i| s.items[i].finished) && ![3040, 3042, 2530, 3175, 223089].iter().any(|i| s.items.get(i).is_some_and(|i| i.finished)));
}

#[test]
fn damage_comes_from_the_abilities() {
    let s = statics();
    let line = |foe: &str, items: Vec<i64>| counter_items(&s, &Fighter { champ: 54, ..Default::default() }, &[Fighter { champ: champ(&s, foe).id, gold: 100, items, ..Default::default() }], &HashMap::new(), 11).0.unwrap().line;
    for c in ["Vex", "Seraphine", "Rell", "Gwen", "TwistedFate", "Locke", "Ahri", "Malphite"] { assert_eq!(line(c, vec![]), "Expect magic damage", "{c}"); }
    for c in ["Qiyana", "Belveth", "Akshan", "Jinx", "Zed", "Warwick", "KogMaw", "Darius"] { assert_eq!(line(c, vec![]), "Expect attack damage", "{c}"); }
    assert_eq!((line("Malphite", vec![3068, 3110]).as_str(), line("Malphite", vec![3089]).as_str()), ("Expect magic damage", "They’re building magic damage"), "armour is not damage");
}

#[test]
fn nothing_is_called_usual_without_statistics() {
    let s = statics();
    for c in ["Vex", "Qiyana", "Jinx", "Malphite"] { for map in [11, 12] {
        let buys = counter_items(&s, &Fighter { champ: champ(&s, c).id, ..Default::default() }, &[Fighter { champ: 222, items: vec![3031], gold: 3500, ..Default::default() }], &HashMap::new(), map).1;
        assert!(!buys.is_empty() && buys.iter().all(|b| !b.why.contains("usual")), "{c} {buys:?}");
    } }
    let vex = counter_items(&s, &Fighter { champ: champ(&s, "Vex").id, ..Default::default() }, &[Fighter { champ: 222, items: vec![3031], gold: 3500, ..Default::default() }], &HashMap::new(), 11).1;
    assert!(vex.iter().all(|b| s.items[&b.item].tags.iter().any(|t| t == "SpellDamage")), "{vex:?}");
}

#[test]
fn advice_knows_what_you_already_have() {
    let s = statics();
    let foes = [Fighter { champ: 266, items: vec![3071], gold: 3000, ..Default::default() }];
    let buys = |me: &str, items: Vec<i64>, used: &[(i64, f64)]| counter_items(&s, &Fighter { champ: champ(&s, me).id, items, ..Default::default() }, &foes, &used.iter().copied().collect(), 11).1;
    let cuts = |b: &[Buy]| b.iter().any(|b| b.why.starts_with("Cuts"));
    let usual = [(3031, 0.5), (3094, 0.3)];
    assert!(cuts(&buys("Jinx", vec![], &usual)) && cuts(&buys("Jinx", vec![3123], &usual)) && !cuts(&buys("Jinx", vec![3033], &usual)), "one is enough, but a component still has to be finished");
    // No room: the support item, and a grown Muramana, take a place like any other.
    assert!(buys("Leona", vec![3877, 3190, 3109, 3110, 3050, 3047], &[(3143, 0.5)]).is_empty() && buys("Ezreal", vec![3042, 3078, 6694, 3072, 3158, 3026], &[(3031, 0.5)]).is_empty());
    assert!(!buys("Leona", vec![3190, 3109, 3110, 3050, 3047, 2055], &[(3143, 0.5)]).is_empty(), "a ward can go");
    let items = |b: Vec<Buy>| b.iter().map(|b| b.item).collect::<Vec<_>>();
    assert_eq!((items(buys("Ezreal", vec![3078], &[(3508, 0.3)])).contains(&3508), items(buys("TahmKench", vec![2525], &[(3053, 0.3)])).contains(&3053)), (false, false), "one Spellblade, one Lifeline");
}

#[test]
fn advice_is_about_the_enemies_in_this_game() {
    let s = statics();
    let id = |n: &str| s.items.values().find(|i| i.name == n && i.finished && i.maps.contains(&12)).unwrap_or_else(|| panic!("{n}")).id;
    let foe = |c: &str, items: &[&str]| { let items: Vec<i64> = items.iter().map(|n| id(n)).collect(); Fighter { champ: champ(&s, c).id, level: 9, gold: 500 + items.iter().map(|i| s.items[i].gold).sum::<i64>(), items, ..Default::default() } };
    let tips = |me: &str, used: &[(&str, f64)], foes: &[Fighter], alone: bool| -> Vec<(String, String)> {
        let used = used.iter().map(|u| (id(u.0), u.1)).collect();
        counter_items(&s, &Fighter { champ: champ(&s, me).id, level: 9, gold: 3000, alone, ..Default::default() }, foes, &used, 12).1.into_iter().map(|b| (s.items[&b.item].name.clone(), b.why)).collect()
    };
    let has = |v: &[(String, String)], n: &str| v.iter().any(|x| x.0 == n);
    let tank = [("Thornmail", 0.54), ("Sunfire Aegis", 0.4), ("Plated Steelcaps", 0.4), ("Heartsteel", 0.3), ("Mercury's Treads", 0.4), ("Spirit Visage", 0.2), ("Locket of the Iron Solari", 0.1)];
    let mage = [("Zhonya's Hourglass", 0.6), ("Malignance", 0.57), ("Shadowflame", 0.44), ("Void Staff", 0.12), ("Liandry's Torment", 0.09)];
    // The game this was found in: Thornmail against a lone Lissandra, because over half of all Maokais buy it.
    for foes in [vec![foe("Lissandra", &[])], vec![foe("Lissandra", &["Malignance", "Zhonya's Hourglass"])], vec![foe("Lissandra", &[]), foe("Ahri", &[]), foe("Zyra", &[])]] {
        let v = tips("Maokai", &tank, &foes, foes.len() == 1);
        assert!(v.len() == 3 && v.iter().all(|x| s.items[&id(&x.0)].tags.iter().any(|t| t == "SpellBlock")), "{v:?}");
    }
    let v = tips("Maokai", &tank, &[foe("Zed", &[])], true);
    assert!(has(&v, "Thornmail") && !has(&v, "Mercury's Treads") && !has(&v, "Spirit Visage"), "{v:?}");
    // The other side: a lone tank is reason enough for damage that goes by health, and no armour against his magic.
    let v = tips("Lissandra", &mage, &[foe("Maokai", &["Force of Nature"])], true);
    assert!(has(&v, "Void Staff") && has(&v, "Liandry's Torment") && !has(&v, "Zhonya's Hourglass"), "{v:?}");
    assert!(v.contains(&("Void Staff".into(), "Maokai is buying magic resist".into())), "{v:?}");
    assert!(has(&tips("Lissandra", &mage, &[foe("Zed", &[])], true), "Zhonya's Hourglass"));
    // Both kinds of damage: an answer to each.
    let v = tips("Maokai", &tank, &[foe("Lissandra", &["Malignance"]), foe("Jinx", &["Infinity Edge"]), foe("Soraka", &[])], true);
    assert!(v[0] == ("Randuin's Omen".into(), "Jinx’s crits hit you softer".into()) && v.iter().any(|x| x.1.contains("Lissandra")), "{v:?}");
    // Nobody to shield or heal.
    let both = [foe("Lissandra", &[]), foe("Jinx", &[])];
    let healer = [("Locket of the Iron Solari", 0.6), ("Redemption", 0.5), ("Moonstone Renewer", 0.5), ("Mikael's Blessing", 0.3)];
    let team = ["Locket of the Iron Solari", "Mikael's Blessing"];
    let (with, without) = (tips("Soraka", &healer, &both, false), tips("Soraka", &healer, &both, true));
    assert!(team.iter().any(|n| has(&with, n)) && !healer.iter().any(|h| has(&without, h.0)) && without.len() == 3, "{with:?} {without:?}");
}

#[test]
fn a_fed_enemy_comes_first() {
    let s = statics();
    let id = |n: &str| s.items.values().find(|i| i.name == n && i.finished && i.maps.contains(&11)).unwrap_or_else(|| panic!("{n}")).id;
    let f = |c: &str, kills, deaths, level, items: &[&str]| { let items: Vec<i64> = items.iter().map(|n| id(n)).collect(); Fighter { champ: champ(&s, c).id, gold: items.iter().map(|i| s.items[i].gold).sum(), items, kills, deaths, level, ..Default::default() } };
    // Four of the five deal magic damage, and still it is the 20/0 Jinx you need an answer to.
    let foes = [f("Lissandra", 3, 4, 15, &["Malignance", "Zhonya's Hourglass"]), f("Zyra", 3, 5, 14, &["Liandry's Torment"]), f("Ahri", 5, 4, 15, &["Malignance", "Shadowflame"]), f("Diana", 5, 4, 15, &["Lich Bane"]),
        f("Jinx", 20, 0, 18, &["Berserker's Greaves", "Infinity Edge", "Runaan's Hurricane", "Lord Dominik's Regards", "Bloodthirster"])];
    let tips = |me: &str, used: &[(&str, f64)]| {
        let (t, v) = counter_items(&s, &Fighter { champ: champ(&s, me).id, level: 14, gold: 6000, ..Default::default() }, &foes, &used.iter().map(|u| (id(u.0), u.1)).collect(), 11);
        assert!(t.is_some_and(|t| t.champ == 222 && t.ahead) && v.len() == 3 && v.iter().filter(|b| b.why.contains("Jinx")).count() >= 2 && v[0].why.contains("Jinx"), "{me}: {v:?}");
        v.iter().map(|b| s.items[&b.item].name.clone()).collect::<Vec<_>>()
    };
    let v = tips("Malphite", &[("Sunfire Aegis", 0.5), ("Hollow Radiance", 0.4), ("Mercury's Treads", 0.5)]);
    assert!(["Randuin's Omen", "Frozen Heart", "Thornmail"].iter().all(|n| v.iter().any(|x| x == n)), "{v:?}");
    // Someone who fights up close with magic isn't a tank, and a marksman needs a way to live through it.
    for me in ["Diana", "Ahri"] { let v = tips(me, &[("Zhonya's Hourglass", 0.4), ("Shadowflame", 0.4), ("Lich Bane", 0.3)]); assert!(v[0] == "Zhonya's Hourglass" && v.iter().all(|n| s.items[&id(n)].tags.iter().any(|t| t == "SpellDamage")), "{v:?}"); }
    assert!(tips("Smolder", &[("Lord Dominik's Regards", 0.3), ("Mortal Reminder", 0.1), ("Infinity Edge", 0.4)]).contains(&"Guardian Angel".to_string()));
}

#[test]
fn everyone_gets_answers_to_anyone() {
    let s = statics();
    let foe = |c: i64| Fighter { champ: c, level: 9, gold: 1000, ..Default::default() };
    for a in s.champs.values() { for b in s.champs.values().filter(|b| b.id % 7 == 0) {
        let (t, v) = counter_items(&s, &Fighter { champ: a.id, level: 9, gold: 1000, alone: true, ..Default::default() }, &[foe(b.id)], &HashMap::new(), 12);
        assert!(v.len() >= 2 && !t.unwrap().ahead, "{} against {}: {v:?}", a.name, b.name);
    } }
    // A lone enemy can be ahead of you, and nobody has to have gold or a level yet.
    let lone = |gold| counter_items(&s, &Fighter { champ: 57, gold: 2000, ..Default::default() }, &[Fighter { gold, ..Fighter { champ: 127, ..Default::default() } }], &HashMap::new(), 12).0.unwrap().ahead;
    assert_eq!([0, 2500, 6000].map(lone), [false, false, true]);
}

#[test]
fn loading_advice_is_true() {
    let p = |champ: i64, ours: bool| Person { champ, ours, points: Some(20_000), tier: 4, rank: "Gold II".into(), ..Default::default() };
    let mut t: Vec<Person> = (1..=5).map(|c| p(c, true)).chain((6..=10).map(|c| p(c, false))).collect();
    let say = |t: &[Person]| lobby::lines(t, &now("rift"), |c| format!("#{c}")).into_iter().map(|l| format!("{}: {}", l.head, l.why)).collect::<Vec<_>>();
    t[5] = Person { on: Some([30, 100]), ranked: true, points: Some(200_000), ..p(6, false) };
    assert_eq!(say(&t), ["Pressure their #6: Wins 30% on it in 100 ranked games"]);
    t[5] = Person { streak: -5, tier: 7, rank: "Diamond I".into(), ..p(6, false) };
    assert_eq!(say(&t), ["Pressure their #6: Lost the last 5"]);
    t[5] = Person { on: Some([60, 100]), ranked: true, streak: -5, ..p(6, false) };
    assert_eq!(say(&t), ["Respect their #6: Wins 60% on it in 100 ranked games"], "a good record outweighs a bad day");
    t[5] = Person { tier: 7, rank: "Diamond I".into(), ..p(6, false) };
    assert_eq!(say(&t), ["Respect their #6: Diamond I, above this game’s average"]);
}

#[test]
fn control_and_front_line_are_real() {
    let s = statics();
    let locks = |k: &str| champ(&s, k).locks;
    for k in ["Rumble", "KhaZix", "Naafiri", "Graves", "Samira"] { assert!(locks(k) < 0.35, "{k} {}", locks(k)); }
    for k in ["Vex", "Kennen", "Annie", "Braum", "Shyvana", "Leona", "Ahri"] { assert!(locks(k) >= 0.8, "{k} {}", locks(k)); }
    assert!(locks("Zoe") > 0.35, "sleep counts");
    let fit = |me: &str, team: &[&str]| team_fit(champ(&s, me), &team.iter().map(|k| champ(&s, k)).collect::<Vec<_>>(), false).join(". ");
    for k in ["Zoe", "Karma", "Taliyah"] { assert!(fit(k, &["Jinx", "Ezreal", "Lux"]).contains("Nobody can stand in front yet"), "{k}"); }
    assert!(!fit("Samira", &["Yasuo"]).contains("knock-ups") && fit("Nautilus", &["Yasuo"]).contains("knock-ups"));
}

#[test]
fn lethality_is_not_crit() {
    let s = statics();
    let title = |c: i64, items: Vec<i64>| item_sets(&s, c, &[Build { games: 9000, items, ..Default::default() }], 11, false)[0]["title"].as_str().unwrap().to_string();
    assert_eq!(title(950, vec![6697, 3111, 6676, 6699, 6333, 6694]), "Peel: Lethality Naafiri");
    assert_eq!(title(222, vec![6676, 3006, 3031, 3094, 3036]), "Peel: Crit Jinx", "The Collector alone does not change a crit build");
}

#[test]
fn a_game_without_deaths_is_said_well() {
    let row = |i: i64, deaths: i64| json!({ "participantId": i, "teamId": 100, "championId": i, "stats": { "win": true, "deaths": deaths, "totalDamageDealtToChampions": 100 } });
    let good = |deaths: i64| report::read(&json!({ "gameId": 1, "gameMode": "ARAM", "gameDuration": 1200, "participantIdentities": [{ "participantId": 1, "player": { "puuid": "me" } }], "participants": [row(1, deaths), row(2, 5)] }), &json!(null), &json!({}), "me", &Default::default()).unwrap().good.into_iter().map(|g| g.head).collect::<Vec<_>>();
    assert_eq!([good(0), good(1), good(2), good(4)], [vec!["You didn’t die once".to_string()], vec!["Only 1 death".into()], vec!["Only 2 deaths".into()], vec![]]);
}

#[test]
#[cfg(windows)]
fn a_low_screen_is_read_larger() {
    use windows::Win32::Graphics::Gdi::*;
    use peel_lib::vision::zoom;
    assert_eq!([720, 768, 859, 860, 1079, 1080, 1440, 2160].map(zoom), [3, 3, 3, 2, 2, 1, 1, 1]);
    // Scaled in memory the way `grab` does it: down to a low screen, and up again.
    let scaled = |s: &Shot, w: usize, h: usize| unsafe {
        let info = |w: usize, h: usize| BITMAPINFO { bmiHeader: BITMAPINFOHEADER { biSize: size_of::<BITMAPINFOHEADER>() as u32, biWidth: w as i32, biHeight: -(h as i32), biPlanes: 1, biBitCount: 32, ..Default::default() }, ..Default::default() };
        let (dc, mut p) = (CreateCompatibleDC(None), std::ptr::null_mut());
        let b = CreateDIBSection(Some(dc), &info(w, h), DIB_RGB_COLORS, &mut p, None, 0).unwrap();
        SelectObject(dc, b.into()); SetStretchBltMode(dc, HALFTONE);
        StretchDIBits(dc, 0, 0, w as i32, h as i32, 0, 0, s.w as i32, s.h as i32, Some(s.px.as_ptr().cast()), &info(s.w, s.h), DIB_RGB_COLORS, SRCCOPY);
        let _ = GdiFlush();
        let px = std::slice::from_raw_parts(p as *const u8, w * h * 4).to_vec();
        let _ = DeleteDC(dc); let _ = DeleteObject(b.into());
        Shot { w, h, px }
    };
    for h in [800, 900, 1050] {
        let k = zoom(h as i32) as usize;
        let low = |name: &str| { let s = picture(name); let (w, h) = (s.w * h / 2160, s.h * h / 2160); scaled(&scaled(&s, w, h), w * k, h * k) };
        let mut r = Relics::default(); r.step(&low("minimap"), (h * k) as f64, &[k as f64], 1.0);
        assert!(r.place.map.is_some(), "{h}");
    }
}

/// A drawn strip with three names, read by the text recognition of this computer: that of Windows, or that of macOS.
#[test]
fn the_names_on_the_cards_are_read_from_a_picture() {
    use peel_lib::vision::{Rect, in_units, names_area, read_words};
    let (known, game) = (peel_lib::statics::augments(), Rect { x: 0, y: 0, w: 1512, h: 850 });
    let s = sized(&picture("names"), 2.0);
    let found = find_offers(&in_units(read_words(&s).unwrap(), s.w, names_area(game), game), &known);
    let name = |id: i64| known.iter().find(|a| a.id == id).unwrap().name.as_str();
    assert_eq!(found.iter().map(|o| name(o.id)).collect::<Vec<_>>(), ["Goliath", "All For You", "Apex Inventor"]);
    for (o, x) in found.iter().zip([-409.0, 0.0, 409.0]) { assert!((o.x - x).abs() < 12.0 && (490.0..520.0).contains(&o.y), "{o:?}"); }
}

#[test]
fn cards_are_looked_for_in_the_right_place_on_any_screen() {
    use peel_lib::vision::{Rect, UNITS, cards_area, in_units, names_area, read_width};
    assert_eq!(cards_area(Rect { x: 0, y: 0, w: 3840, h: 2160 }), Rect { x: 480, y: 216, w: 2880, h: 1296 });
    assert_eq!(cards_area(Rect { x: -1920, y: 100, w: 1920, h: 1080 }), Rect { x: -1680, y: 208, w: 1440, h: 648 }, "on a screen to the left");
    assert_eq!(names_area(Rect { x: 0, y: 0, w: 3840, h: 2160 }), Rect { x: 649, y: 832, w: 2542, h: 137 });
    let windows = [(1024, 768), (1280, 720), (1920, 1080), (1920, 1200), (2560, 1080), (2560, 1440), (3440, 1440), (3840, 1080), (3840, 1600), (3840, 2160), (5120, 1440)].map(|s| (s, 1.0));
    // Macs with two pixels to a point.
    let macs = [(1280, 800), (1440, 900), (1470, 956), (1512, 982), (1728, 1117), (1920, 1080), (2560, 1440), (3008, 1692)].map(|s| (s, 2.0));
    for ((w, h), sharp) in windows.into_iter().chain(macs) {
        let game = Rect { x: -w, y: 40, w, h };
        for a in [cards_area(game), names_area(game)] {
            assert!(((a.x - game.x) * 2 + a.w - w).abs() <= 1 && a.w <= w && a.y >= game.y && a.y + a.h <= game.y + h, "{w}x{h}: in the middle");
            // A name is 24 units high. Below some 18 pixels it can't be read well.
            let k = read_width(a, h, sharp) as f64 / a.w as f64;
            assert!(24.0 / UNITS * h as f64 * k >= 21.0, "{w}x{h}: names too small to read");
            // A word in the picture ends up where it is in the game: here the middle of the right card, in the line of its name.
            let (x, y) = (w as f64 / 2.0 + 409.0 * h as f64 / UNITS, 500.0 * h as f64 / UNITS);
            let at = |v: f64, from: i32, game: i32| (v + game as f64 - from as f64) * k;
            let o = &in_units(vec![Word { text: "Goliath".into(), x: at(x, a.x, game.x), y: at(y, a.y, game.y), w: 0.0, h: 0.0 }], read_width(a, h, sharp) as usize, a, game)[0];
            assert!((o.x - 409.0).abs() < 1.0 && (o.y - 500.0).abs() < 1.0, "{w}x{h}: {o:?}");
            assert!(a.w as f64 >= (409.0 * 2.0 + 288.0) * h as f64 / UNITS, "{w}x{h}: the outer names are cut off");
        }
    }
}

#[test]
fn mayhem_select_follows_the_mayhem_list() {
    let s = statics();
    let list = copied("mayhem", &s.champs).champs;
    let id = |k: &str| champ(&s, k).id;
    let ids: HashSet<i64> = [id("Ashe"), id("Teemo"), id("Lux"), -1].into();
    let v = mayhem_picks(&ids, &list, |c| if c == id("Teemo") { "You won 3 of 5".into() } else { String::new() });
    assert_eq!(v.iter().map(|p| p.champ).collect::<Vec<_>>(), list.iter().map(|p| p.champ).filter(|c| ids.contains(c)).collect::<Vec<_>>(), "in the order of the list, not by win rate");
    let teemo = v.iter().find(|p| p.champ == id("Teemo")).unwrap();
    assert!(teemo.grade != ' ' && teemo.rate > 0.4 && teemo.why == format!("Number {}, and you won 3 of 5", teemo.place));
    assert!(v.iter().filter(|p| p.champ != id("Teemo")).all(|p| !p.why.contains(',')));
    assert!(mayhem_picks(&HashSet::new(), &list, |_| String::new()).is_empty());
}

#[test]
fn a_champion_page_says_where_and_how_it_is_played() {
    let t = |champ, tier, place, games, wins| Rate { tier: Some(tier), place, ..r(champ, games, wins) };
    let tiers: Tiers = [("MIDDLE".to_string(), vec![t(103, 1, 2, 90_000, 46_000), t(1, 1, 1, 50_000, 26_000)]), ("TOP".to_string(), vec![t(103, 4, 1, 900, 430)])].into();
    let names = |id: i64, name: &str| (id, Champ { id, name: name.into(), ..Default::default() });
    let spots = sheet::spots(103, &tiers, &[names(103, "Ahri"), names(1, "Annie")].into());
    assert_eq!(spots.iter().map(|s| s.id.as_str()).collect::<Vec<_>>(), ["MIDDLE", "TOP", "aram", "mayhem"], "most played lane first");
    assert_eq!((spots[0].place, spots[0].of, spots[0].grade, spots[1].grade), (2, 2, 'S', 'C'));
    assert!(sheet::spots(9999, &tiers, &HashMap::new()).is_empty(), "a brand new champion has no numbers, and none are made up");
    // In champion select it's your lane that counts. The build has all lanes together, so only ARAM goes by it.
    let (all, known) = (Build { games: 186_509, rate: 0.52, rank: 12, ..Default::default() }, HashMap::from([names(103, "Ahri"), names(1, "Annie")]));
    let at = |spot: &str| { let x = sheet::standing(103, spot, &all, &tiers, &known); (x.rate, x.games, x.place, x.of) };
    let mid = spots.iter().find(|x| x.id == "MIDDLE").unwrap();
    assert_eq!(at("MIDDLE"), (mid.rate, mid.games, mid.place, mid.of));
    assert_eq!((at("JUNGLE"), at("")), ((0.0, 0, 0, 0), (0.52, 186_509, 12, 2)), "too rare there, and ARAM");
    let letter = |spot: &str| sheet::standing(103, spot, &all, &tiers, &known).grade;
    assert_eq!((letter("MIDDLE"), letter("JUNGLE"), letter("")), (' ', ' ', ' '));
    assert!("SABCD".contains(letter("mayhem")) && at("mayhem").1 == 0, "only Mayhem has a letter, and nobody says how many games");
    let ahri = Champ { tags: vec!["Mage".into(), "Assassin".into()], range: 550.0, ..Default::default() };
    assert_eq!((sheet::line(&ahri, "AP").as_str(), sheet::line(&ahri, "").as_str(), sheet::line(&Champ::default(), "").as_str()), ("A ranged mage and assassin. Deals mostly magic damage.", "A ranged mage and assassin.", ""));
}

#[test]
fn matchups_go_from_hard_to_easy() {
    let v = sheet::against(&[r(1, 4000, 2200), r(2, 4000, 1800), r(3, 50, 50), r(4, 30, 0)], 0.5);
    assert_eq!(v.iter().map(|o| o.champ).collect::<Vec<_>>(), [2, 1, 3]);
    assert!(v.iter().all(|o| o.champ != 4), "30 games say nothing");
    assert!(v.iter().find(|o| o.champ == 3).unwrap().rate < 0.57, "50 wins of 50 are not 100%");
    let feel = |wins| sheet::against(&[r(1, 1_000_000, wins)], 0.5)[0].feel;
    assert_eq!([470_000, 490_000, 500_000, 510_000, 530_000].map(feel), [-2, -1, 0, 1, 2], "hard, a little hard, even, a little easy, easy");
}

#[test]
fn a_champion_page_shows_only_what_says_something() {
    let item = |id: i64, finished: bool, map: i64| (id, Item { id, finished, maps: vec![map], ..Default::default() });
    let s = Statics { items: [item(1, true, 11), item(2, true, 11), item(3, true, 12), item(4, false, 11), item(5, true, 11), item(6, true, 11)].into(), ..Default::default() };
    let (c, rune) = (Champ { id: 103, title: "the Nine-Tailed Fox".into(), ..Default::default() }, |games, wins| RuneStat { page: RunePage { primary: 8100, sub: 8200, perks: vec![8112] }, games, wins });
    let style = |name: &str, games, wins| Style { name: name.into(), games, wins };
    let mate = |champ, games, wins| Mate { role: "JUNGLE".into(), champ, games, wins };
    let b = Build { games: 5000, items: vec![1], used: [(1, 0.9), (2, 0.1), (3, 0.5), (4, 0.5), (5, 0.4), (6, 0.01)].into(), runes: Some(rune(90, 60)), styles: vec![style("Burst", 3000, 1500), style("Tank", 1000, 560), style("Odd", 900, 900)],
        with: vec![mate(1, 5000, 2600), mate(2, 5000, 2800), mate(3, 90, 90)], ..Default::default() };
    let spots = vec![sheet::Spot { id: "MIDDLE".into(), rate: 0.5, ..Default::default() }];
    let v = sheet::put(&s, &c, spots.clone(), "MIDDLE", Some(b.clone()), Some((99, Lane { tip: "Dodge.".into(), runes: vec![rune(5000, 2600)], ..Default::default() })), vec![]);
    let p = v.plan.unwrap();
    assert_eq!(p.more, [5, 2], "most common first, without what is in the build, on another map, a part or rare");
    assert!(p.runes.is_none(), "90 games don't make a page");
    assert_eq!(p.styles, [("tank".to_string(), 0.56), ("burst".to_string(), 0.5)], "the better one first");
    assert_eq!(v.with.iter().map(|o| o.champ).collect::<Vec<_>>(), [2, 1], "best first, and 90 games together say nothing");
    assert_eq!((v.foe, v.matchup.tip.as_str(), v.matchup.runes.is_some(), v.waiting, v.failed), (99, "Dodge.", true, false, false));
    let aram = sheet::put(&s, &c, spots, "aram", Some(Build { styles: vec![style("Burst", 3000, 1500), style("Tank", 1000, 505)], ..b }), None, vec![]).plan.unwrap();
    assert_eq!((aram.more, aram.styles), (vec![3], vec![]), "items of that map, and half a point is no difference");
    assert!(sheet::put(&s, &c, vec![], "", None, None, vec![]).plan.is_none());
}

#[test]
fn reads_a_matchup_with_its_history() {
    let win = |v: &str, x: f64| json!({ "version": v, "rate": x });
    let l = read_lane(&json!({ "counters": [], "trends": { "win": [win("16.24", 0.513), win("16.9", 0.5), win("odd", 0.4)], "pick": [win("16.24", 0.1)], "ban": null }, "game_lengths": [{ "game_length": 0, "rate": 0.5 }, { "game_length": 25, "rate": 0.52 }, { "game_length": 40, "rate": 0.0 }] }));
    assert_eq!(l.trend.iter().map(|p| (p.name.as_str(), p.rate, p.picked)).collect::<Vec<_>>(), [("26.9", 0.5, 0.0), ("26.24", 0.513, 0.1)], "oldest first, and by the name players use");
    assert_eq!(l.lengths, [(0, 25, 0.5), (25, 40, 0.52)], "no games over 40 minutes is not a win rate of 0%, and the one before still ends there");
    assert_eq!(read_lane(&json!({})), Lane::default());
}

#[test]
fn more_combos_start_with_the_same_three() {
    let all: Vec<(String, String)> = ["Q + E", "Q + W + E", "Q + W + E + R", "Flash + E + Q", "Q + W + E", "W + E", "orb walk"].iter().map(|n| (n.to_string(), "IBu3ErcdugI".into())).collect();
    let (three, six) = (combos(&all), some_combos(&all, 6));
    assert_eq!((three.len(), &six[..3]), (3, &three[..]));
    assert_eq!(six.iter().map(|c| c.name.as_str()).collect::<Vec<_>>(), ["Q + W + E + R", "Q + W + E", "Flash + E + Q", "Q + E", "W + E", "Orb walk"], "nothing twice");
}

#[test]
fn reads_pro_games() {
    let item = |id: i64, name: &str, finished: bool, boots: bool| (id, Item { id, name: name.into(), finished, boots, maps: vec![11], ..Default::default() });
    let s = Statics { items: [item(3118, "Malignance", true, false), item(223118, "Malignance", true, false), item(3020, "Sorcerer's Shoes", true, true), item(3175, "Spellslinger's Shoes", false, true), item(1058, "Needlessly Large Rod", false, false)].into(),
        runes: [(8112, Rune { name: "Electrocute".into(), ..Default::default() })].into(), ..Default::default() };
    let row = |player: &str, items: &str, won: &str| json!({ "title": { "Player": player, "Items": items, "KeystoneRune": "Electrocute", "Won": won, "Team": "LYON (2024 American Team)", "TeamVs": "T1", "Kills": "4", "Deaths": "1", "Assists": null, "Date": "2026-11-08 23:58:00", "Event": "Worlds 2026" } });
    let g = pro::read(&json!({ "cargoquery": [row("Zeka (Kim Geon-woo)", "Spellslinger's Shoes;;Malignance;Needlessly Large Rod;Gone Item;Malignance", "Yes"), row("", "", "No")] }), &s).unwrap();
    assert_eq!(g.len(), 1, "a row without a player is no game");
    assert_eq!((g[0].player.as_str(), g[0].team.as_str(), g[0].day.as_str(), g[0].won, g[0].kda, g[0].keystone), ("Zeka", "LYON", "2026-11-08", true, [4, 1, 0], 8112));
    assert_eq!(g[0].items, [3118, 3020], "boots from a quest count as the ones you buy, and parts are left out");
    let p = pro::sum(vec![g[0].clone(), pro::Game { items: vec![3118], won: false, ..g[0].clone() }], |i| i == 3020);
    assert_eq!((p.won, p.items, p.keystones), (1, vec![(3118, 2), (3020, 1)], vec![(8112, 2)]));
    assert!(pro::read(&json!({ "error": { "code": "ratelimited" } }), &s).is_none());
}

/// Asks Leaguepedia, once.
#[test]
fn leaguepedia_really_answers() {
    let s = statics();
    let rt = tokio::runtime::Runtime::new().unwrap();
    let p = rt.block_on(pro::games(&s, 145)).unwrap();
    assert!(p.games.len() > 5 && p.items.len() >= 4 && p.games.iter().filter(|g| g.items.len() >= 2 && g.keystone > 0).count() * 2 > p.games.len(), "{:?}", p.games.first());
    assert!(p.games.windows(2).all(|w| w[0].day >= w[1].day), "newest first");
    assert_eq!(rt.block_on(pro::games(&s, 145)).unwrap(), p, "from the database the second time");
}

/// Screens as a Mac measures them, in points: from a window on an old Air to an ultrawide, a second screen left of and above the main one, and one with a camera notch.
#[test]
fn the_overlay_fits_the_game_on_every_mac_screen() {
    use peel_lib::{mac::{Pane, picture}, vision::Rect};
    let r = |x, y, w, h| Rect { x, y, w, h };
    let sizes = [(1024, 640), (1280, 800), (1440, 900), (1470, 956), (1512, 982), (1680, 1050), (1710, 1112), (1728, 1117), (1800, 1169), (1920, 1080), (2056, 1329), (2560, 1080), (2560, 1440), (3008, 1692), (3440, 1440), (3840, 2160), (5120, 1440)];
    for (w, h) in sizes { for (x, y) in [(0, 0), (-w, 0), (1512, -300)] {
        let screens = [r(0, 0, 1512, 982), r(x, y, w, h)];
        let game = |level, at| picture(&Pane { pid: 7, level, at }, &screens);
        // League's own levels: 1000 in Borderless, and the one that shields the screen in Fullscreen.
        for level in [0, 1000, 2_147_483_628] { assert_eq!(game(level, r(x, y, w, h)), r(x, y, w, h), "{w} x {h} at level {level} is all game"); }
        for level in [0, 1000] { assert_eq!(game(level, r(x, y + 38, w, h - 38)), r(x, y + 38, w, h - 38), "{w} x {h} below a notch has no title bar either"); }
        assert_eq!(game(0, r(x + 40, y + 60, w / 2, h / 2 + 28)), r(x + 40, y + 88, w / 2, h / 2), "in a window it goes below the title bar");
    } }
}

/// What macOS says about text and screens, turned into what the rest of Peel works with.
#[test]
fn what_a_mac_reads_ends_up_in_the_right_place() {
    use peel_lib::{mac::{screen_of, split, upright}, startup::agent, vision::Rect};
    let screens = [Rect { x: 0, y: 0, w: 1512, h: 982 }, Rect { x: 1512, y: -200, w: 2560, h: 1440 }, Rect { x: -1920, y: 0, w: 1920, h: 1080 }];
    let on = |x, y, w, h| screen_of(Rect { x, y, w, h }, &screens);
    assert_eq!((on(0, 0, 1512, 982), on(1512, -200, 2560, 1440), on(-1920, 100, 800, 600), on(1400, 0, 1280, 720), on(0, 5000, 10, 10)), (Some(0), Some(1), Some(2), Some(1), None));
    let word = |t: &str, at, len| (t.to_string(), at, len);
    assert_eq!(split(" Quest:  Urf’s 😀 Champion"), [word("Quest:", 1, 6), word("Urf’s", 9, 5), word("😀", 15, 2), word("Champion", 18, 8)]);
    assert!(split("  ").is_empty());
    // A quarter of the picture from the left, and its top a tenth from the top.
    let w = upright("Goredrink".into(), (0.25, 0.7, 0.1, 0.2), 1000.0, 80.0);
    assert!((w.x - 250.0).abs() < 1e-9 && (w.y - 8.0).abs() < 1e-9 && (w.w - 100.0).abs() < 1e-9 && (w.h - 16.0).abs() < 1e-9);
    let file = agent("Peel", "/Users/a & b/Applications/Peel.app/Contents/MacOS/peel");
    assert!(file.contains("<string>gg.peelapp.peel</string>") && file.contains("<string>/Users/a &amp; b/Applications/Peel.app/Contents/MacOS/peel</string><string>--quiet</string>"));
}

#[test]
fn a_mac_shows_no_marks_below_another_window() {
    use peel_lib::{mac::{Pane, in_sight, largest}, vision::{Rect, marks}};
    let r = |x, y, w, h| Rect { x, y, w, h };
    let pane = |pid, level, at| Pane { pid, level, at };
    let client = r(-1700, 200, 1600, 900);
    assert!(in_sight(client, &[], &marks(true)));
    assert!(in_sight(client, &[pane(1, 0, r(0, 0, 1512, 982))], &marks(true)), "beside it");
    assert!(!in_sight(client, &[pane(1, 0, r(-1300, 700, 400, 300))], &marks(true)), "over the first card");
    assert!(in_sight(client, &[pane(1, 0, r(-1300, 700, 400, 300))], &marks(false)), "but not over the bench");
    assert!(in_sight(client, &[pane(1, i32::MAX - 18, client), pane(2, 25, client)], &marks(true)), "our own overlay and the menu bar don't count");
    let all = [pane(3, 0, r(0, 0, 9000, 9000)), pane(7, 0, r(0, 0, 10, 10)), pane(7, 0, client)];
    assert_eq!((largest(&all, 7), largest(&all, 8)), (Some(2), None), "a program's small helper windows are not the one");
}

#[test]
fn boots_go_by_the_enemies() {
    let s = statics();
    let id = |n: &str| s.items.values().find(|i| i.name == n && i.id < 100_000 && i.maps.contains(&11)).unwrap_or_else(|| panic!("{n}")).id;
    let foes = |v: &[&str]| v.iter().map(|c| Fighter { champ: champ(&s, c).id, level: 3, gold: 500, ..Default::default() }).collect::<Vec<_>>();
    let shares = |v: &[(&str, f64)]| v.iter().map(|x| (id(x.0), x.1)).collect::<HashMap<i64, f64>>();
    let ask = |me: &str, team: &[Fighter], usual: &[(&str, f64)], lane: Option<&[(&str, f64)]>, foe: &str, map: i64| {
        let v = boots(&s, &Fighter { champ: champ(&s, me).id, level: 3, gold: 500, ..Default::default() }, team, &shares(usual), lane.map(shares).as_ref(), if foe.is_empty() { 0 } else { champ(&s, foe).id }, map);
        println!("{me}: {:?}", v.iter().map(|b| format!("{}: {}", s.items[&b.item].name, b.why)).collect::<Vec<_>>());
        assert!((1..=2).contains(&v.len()) && v.iter().all(|b| !b.why.is_empty() && b.gold == s.items[&b.item].gold), "{v:?}");
        v.into_iter().map(|b| (s.items[&b.item].name.clone(), b.why)).collect::<Vec<_>>()
    };
    let (mercs, caps) = ("Mercury's Treads", "Plated Steelcaps");
    // A tank in ARAM. Only the usual pair is known there, and the enemies decide.
    let tank: &[(&str, f64)] = &[(mercs, 0.62)];
    let v = ask("Blitzcrank", &foes(&["Lissandra", "Ahri", "Leona", "Morgana", "Jinx"]), tank, None, "", 12);
    assert!(v.len() == 1 && v[0].0 == mercs && v[0].1.starts_with("4 of them deal magic damage, and ") && v[0].1.ends_with(" can’t hold you as long"), "{v:?}");
    let v = ask("Blitzcrank", &foes(&["Jinx", "Darius", "Zed", "Caitlyn", "Ahri"]), tank, None, "", 12);
    assert_eq!(v[0], (caps.to_string(), "4 of them deal physical damage".to_string()));
    let v = ask("Blitzcrank", &foes(&["Jinx", "Darius", "Zed", "Ahri", "Lux"]), tank, None, "", 12);
    assert_eq!(v.iter().map(|x| x.0.as_str()).collect::<HashSet<_>>(), [mercs, caps].into(), "a mix leaves the choice to you");
    // Resistance against damage that nobody deals is never right.
    assert!(ask("Blitzcrank", &foes(&["Jinx", "Darius", "Zed", "Caitlyn", "Talon"]), tank, None, "", 12).iter().all(|x| x.0 != mercs));
    assert!(ask("Darius", &foes(&["Lissandra", "Ahri", "Lux", "Morgana", "Zyra"]), &[(caps, 0.9)], None, "", 11).iter().all(|x| x.0 != caps));
    // A marksman keeps to what suits them, with a number that says so.
    let v = ask("Jinx", &foes(&["Garen", "Vi", "Ahri", "Caitlyn", "Lux"]), &[("Berserker's Greaves", 0.93)], None, "Caitlyn", 11);
    assert_eq!(v, [("Berserker's Greaves".to_string(), "93% of Jinx players buy them".to_string())]);
    let v = ask("Ahri", &foes(&["Garen", "Vi", "Zed", "Caitlyn", "Lux"]), &[], Some(&[("Sorcerer's Shoes", 0.56), ("Ionian Boots of Lucidity", 0.32), (caps, 0.11), (mercs, 0.01)]), "Zed", 11);
    assert_eq!(v, [("Sorcerer's Shoes".to_string(), "56% of Ahri players buy them against Zed".to_string()), ("Ionian Boots of Lucidity".to_string(), "Your abilities and summoner spells are ready sooner".to_string())]);
    // Top lane: the opponent counts double, and even more so when the numbers are about exactly this matchup.
    let rest = ["Vi", "Ahri", "Jinx", "Lux"];
    let first = |foe: &str, lane: Option<&[(&str, f64)]>| ask("Sion", &foes(&[&[foe][..], &rest].concat()), &[(caps, 0.5), (mercs, 0.4)], lane, foe, 11)[0].0.clone();
    assert_eq!((first("Darius", None).as_str(), first("Teemo", None).as_str()), (caps, mercs));
    assert_eq!(first("Garen", Some(&[(mercs, 0.67), ("Boots of Swiftness", 0.18), (caps, 0.13)])), mercs, "what players buy against exactly him comes first");
    // Whoever is ahead counts for more: here it is the only one with physical damage.
    let mut fed = foes(&["Ahri", "Lux", "Jinx"]);
    let even = ask("Sion", &fed, &[(caps, 0.45), (mercs, 0.45)], None, "", 12);
    fed[2] = Fighter { gold: 9000, kills: 15, level: 14, ..fed[2].clone() };
    let after = ask("Sion", &fed, &[(caps, 0.45), (mercs, 0.45)], None, "", 12);
    assert!(even[0].0 == mercs && after[0] == (caps.to_string(), "Softens Jinx’s attacks".to_string()), "{even:?} {after:?}");
}

#[test]
fn boots_make_room_once_you_have_them() {
    let s = statics();
    let foes: Vec<Fighter> = ["Ahri", "Jinx"].map(|c| Fighter { champ: champ(&s, c).id, level: 3, gold: 500, ..Default::default() }).into();
    let ask = |c: &str, items: &[i64], map: i64| boots(&s, &Fighter { champ: champ(&s, c).id, items: items.to_vec(), ..Default::default() }, &foes, &HashMap::new(), None, 0, map).len();
    // The first pair for 300 gold still has to be finished, and so has the free one from the rune.
    for some in [&[][..], &[1001], &[2422], &[3190, 3110, 3050]] { assert!(ask("Leona", some, 12) > 0, "{some:?}"); }
    // Upgraded ones count too. Riot doesn't call Gunmetal Greaves boots.
    for done in [3006, 3047, 3111, 3010, 3172, 3173, 1111] { assert_eq!(ask("Yasuo", &[done], 11), 0, "{done}"); }
    assert_eq!((ask("Leona", &[3190, 3110, 3050, 3109], 12), ask("Yuumi", &[], 11)), (0, 0), "they don't want any");
    assert!(boots(&s, &Fighter { champ: 89, ..Default::default() }, &[], &HashMap::new(), None, 0, 11).is_empty() && !s.items[&3172].finished);
    // Boots come from `boots` alone.
    assert!(counter_items(&s, &Fighter { champ: 89, ..Default::default() }, &foes, &[(3111, 0.9), (3047, 0.9)].into(), 11).1.iter().all(|b| !s.items[&b.item].boots));
    // Everyone gets a pair against anyone, also when the only enemy is their own champion.
    for a in s.champs.values().filter(|c| c.id != 350) { for b in s.champs.values().filter(|b| b.id % 9 == 0 || b.id == a.id) { for lane in [None, Some(HashMap::from([(3009, 1.0)]))] {
        let v = boots(&s, &Fighter { champ: a.id, ..Default::default() }, &[Fighter { champ: b.id, ..Default::default() }], &HashMap::new(), lane.as_ref(), b.id, 11);
        assert!((1..=2).contains(&v.len()) && v.iter().all(|x| !x.why.is_empty()), "{} against {}: {v:?}", a.name, b.name);
    } } }
}

#[test]
fn no_boots_before_the_rune_brings_them() {
    let s = statics();
    let read = |runes: serde_json::Value, items: serde_json::Value| live::parse(&json!({"activePlayer": {"riotId": "A#1", "level": 3, "abilities": {}, "fullRunes": {"generalRunes": runes}}, "allPlayers": [{"riotId": "A#1", "championName": "Vi", "team": "ORDER", "items": items}], "gameData": {"gameMode": "CLASSIC", "gameTime": 30.0}, "events": {"Events": []}}), &s).unwrap().barefoot;
    let shoes = json!([{"id": 8010}, {"id": 8304}]);
    assert_eq!([read(shoes.clone(), json!([])), read(shoes, json!([{"itemID": 2422, "count": 1}])), read(json!([{"id": 8010}]), json!([])), read(json!(null), json!([]))], [true, false, false, false]);
}

#[test]
fn how_many_wear_the_usual_boots() {
    let build = |boots: serde_json::Value| read_build(&json!({ "data": { "summary": { "average_stats": { "play": 5000, "win_rate": 0.5 } }, "boots": boots, "core_items": { "ids": [6657, 3118, 3157], "play": 900 } } })).unwrap().used;
    assert_eq!((build(json!({ "ids": [3172], "play": 900, "pick_rate": 0.88 }))[&3006], build(json!({ "ids": [3020], "play": 40, "pick_rate": 0.9 }))[&3020]), (0.88, 0.3), "forty games are too few");
    assert_eq!(read_lane(&json!({ "last_items": [{ "ids": [3157], "play": 93, "pick_rate": 0.4009 }, { "ids": [3089], "play": 4, "pick_rate": 0.0 }] })).games, 232);
    let lane = |play: i64| read_lane(&json!({ "last_items": [{ "ids": [3157], "pick_rate": 0.4 }], "boots": [{ "ids": [3020], "play": play, "pick_rate": 0.7 }, { "ids": [3158], "play": 20, "pick_rate": 0.3 }] })).used.contains_key(&3020);
    assert_eq!((lane(300), lane(50)), (true, false));
}
