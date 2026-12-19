//! Audit probe: plays seasons as a manager who does nothing by hand,
//! checks world invariants and save round trips each season.
//! cargo run --release -p fsw-core --example audit_probe [seasons] [seed]
use std::collections::{BTreeMap, HashMap, HashSet};
use fsw_core::career::{self, Seat, Stop};
use fsw_core::{generate, Pack, db};

fn sizes(v: &serde_json::Value) -> Vec<(String, usize)> {
    let mut out = Vec::new();
    if let Some(o) = v.as_object() {
        for (k, x) in o { out.push((k.clone(), serde_json::to_string(x).unwrap().len())); }
    }
    out.sort_by_key(|x| std::cmp::Reverse(x.1));
    out
}

fn diff(a: &serde_json::Value, b: &serde_json::Value, path: &str, out: &mut Vec<String>, depth: usize) {
    if a == b { return; }
    if out.len() > 40 { return; }
    match (a, b) {
        (serde_json::Value::Object(x), serde_json::Value::Object(y)) if depth < 6 => {
            let keys: HashSet<&String> = x.keys().chain(y.keys()).collect();
            for k in keys { diff(x.get(k).unwrap_or(&serde_json::Value::Null), y.get(k).unwrap_or(&serde_json::Value::Null), &format!("{path}.{k}"), out, depth + 1); }
        }
        (serde_json::Value::Array(x), serde_json::Value::Array(y)) if depth < 6 && x.len() == y.len() => {
            for (i, (p, q)) in x.iter().zip(y).enumerate() { diff(p, q, &format!("{path}[{i}]"), out, depth + 1); if out.len() > 40 { return; } }
        }
        _ => {
            let s = |v: &serde_json::Value| { let t = v.to_string(); if t.len() > 120 { format!("{}...", &t[..t.char_indices().nth(120).map(|c|c.0).unwrap_or(t.len())]) } else { t } };
            out.push(format!("{path}: {} -> {}", s(a), s(b)));
        }
    }
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let seasons: usize = args.get(1).and_then(|s| s.parse().ok()).unwrap_or(2);
    let seed: u64 = args.get(2).and_then(|s| s.parse().ok()).unwrap_or(2026);
    let pack = if std::env::var("WORLD").as_deref() == Ok("england") { Pack::england() } else { Pack::standard() };
    let mut world = match std::env::var("DB") {
        Ok(path) => { let text = std::fs::read_to_string(&path).unwrap(); let (w, warn) = fsw_core::editor::import_json(&text, &pack).expect("import"); println!("imported {} players, {} warnings", w.players.len(), warn.len()); w }
        Err(_) => generate(&pack, seed),
    };
    let tier: u8 = std::env::var("TIER").ok().and_then(|s| s.parse().ok()).unwrap_or(3);
    let club = match std::env::var("CLUB") { Ok(n) => world.clubs.iter().find(|c| c.name == n).unwrap().id, Err(_) => world.clubs.iter().filter(|c| c.tier == tier && c.nation == "ENG").max_by_key(|c| c.reputation).unwrap().id };
    let start_fa = world.players.iter().filter(|p| p.club_id.is_none()).count();
    let start_debt: Vec<(u8, usize, usize)> = (1..=3u8).map(|t| (t, world.clubs.iter().filter(|c| c.tier == t).count(), world.clubs.iter().filter(|c| c.tier == t && c.finances.balance < 0).count())).collect();
    println!("start: free agents {start_fa}; (tier, clubs, in debt) {:?}", start_debt);
    let seat = if std::env::var("OWNER").is_ok() { Seat::club(true, true) } else { Seat::club(false, true) };
    let mut c = career::new_career(&mut world, club, seat).unwrap();
    println!("club {} ({}), problems at start: {}", world.club(club).unwrap().name, club, fsw_core::validate::validate(&world).len());
    let t = std::time::Instant::now();
    let mut done = 0;
    let mut matches = 0;
    let mut stops: BTreeMap<String, usize> = BTreeMap::new();
    let mut sacked = false;
    let mut last_inbox = 0usize;
    let mut snap: BTreeMap<u32, career::Ledger> = BTreeMap::new();
    let mut start_bal: BTreeMap<u32, i64> = world.clubs.iter().map(|x| (x.id, x.finances.balance)).collect();
    while done < seasons {
        {
            snap = c.clubs.iter().map(|(id, cs)| (*id as u32, cs.ledger.clone())).collect();
        }
        let stop = career::advance(&mut world, &mut c, &pack);
        let k = match &stop { Stop::MatchDay{..} => "match", Stop::SeasonEnd{..} => "season", Stop::Sacked => "sacked", Stop::Week{..} => "week", Stop::IntlMatchDay{..} => "intl" };
        *stops.entry(k.into()).or_default() += 1;
        match stop {
            Stop::MatchDay { .. } => {
                if let Err(e) = career::play_match(&mut world, &mut c, &pack, false) { println!("play_match error on {}: {e}", c.date); break; }
                matches += 1;
            }
            Stop::Week { .. } => {
                // advance one day so we never loop on the same stop
                let s2 = career::advance_day(&mut world, &mut c, &pack);
                if let Stop::MatchDay{..} = s2 { career::play_match(&mut world, &mut c, &pack, false).ok(); matches += 1; }
                if let Stop::SeasonEnd{year} = s2 { done += 1; report(&world, &c, year, t.elapsed().as_secs_f32(), matches, &stops, &mut last_inbox); econ(&world, &snap, &mut start_bal); }
            }
            Stop::IntlMatchDay { .. } => {}
            Stop::Sacked => {
                println!("SACKED on {}", c.date);
                let comp = world.club(club).unwrap().competition_id;
                let t = c.table(comp);
                for (i, r) in t.iter().enumerate() { if r.club_id == club { println!("  position {} of {}: P{} W{} D{} L{} GF{} GA{} pts{}", i+1, t.len(), r.played, r.won, r.drawn, r.lost, r.goals_for, r.goals_against, r.points); } }
                let mut res = Vec::new();
                for f in c.season.fixtures.iter().filter(|f| (f.home==club||f.away==club) && f.result.is_some()) { let r=f.result.as_ref().unwrap(); let (g,a)= if f.home==club {(r.home_goals,r.away_goals)} else {(r.away_goals,r.home_goals)}; res.push(format!("{} {:?} {}-{}", f.date, f.kind, g, a)); }
                println!("  results: {}", res.join(" | "));
                for m in c.inbox.iter().filter(|m| m.from.contains("Board") || m.subject.to_lowercase().contains("board") || m.subject.contains("warning") || m.subject.contains("ultimatum") || m.subject.contains("dismiss")) { println!("  [{}] {}: {} -- {}", m.date, m.from, m.subject, m.body.chars().take(400).collect::<String>()); }
                for e in &c.board.ledger { println!("  conf {} {:+.1} {}", e.date, e.delta, e.source); }
                sacked = true; break; }
            Stop::SeasonEnd { year } => {
                done += 1;
                report(&world, &c, year, t.elapsed().as_secs_f32(), matches, &stops, &mut last_inbox);
                econ(&world, &snap, &mut start_bal);
            }
        }
    }
    let _ = sacked;
    // Save round trip.
    let path = std::path::PathBuf::from("/tmp/audit_probe.fsw");
    let _ = std::fs::remove_file(&path);
    let t2 = std::time::Instant::now();
    db::save_career(&path, &world, &c).unwrap();
    let st = t2.elapsed().as_secs_f32();
    let t3 = std::time::Instant::now();
    let (w2, c2) = db::load_career(&path).unwrap();
    let lt = t3.elapsed().as_secs_f32();
    let c2 = c2.unwrap();
    println!("save {:.1}s load {:.1}s size {} MB", st, lt, std::fs::metadata(&path).unwrap().len() / 1_000_000);
    let mut d = Vec::new();
    for (i, (p, q)) in world.players.iter().zip(&w2.players).enumerate() { let (a, b) = (serde_json::to_value(p).unwrap(), serde_json::to_value(q).unwrap()); diff(&a, &b, &format!("players[{i}]"), &mut d, 0); }
    let fields = |w: &fsw_core::World| -> Vec<(String, String)> { let v = serde_json::to_value(w).unwrap(); v.as_object().unwrap().iter().filter(|(k,_)| *k != "players").map(|(k, x)| (k.clone(), x.to_string())).collect() };
    let (fa, fb) = (fields(&world), fields(&w2));
    for ((k, a), (_, b)) in fa.iter().zip(&fb) { if a != b { d.push(format!("world.{k} differs")); } }
    drop((fa, fb));
    let (a, b) = (serde_json::to_value(&c).unwrap(), serde_json::to_value(&c2).unwrap());
    diff(&a, &b, "career", &mut d, 0);
    drop((a, b));
    let nat = d.iter().filter(|x| x.contains("international_nation")).count();
    println!("round-trip diffs: {} ({} are international_nation)", d.len(), nat);
    let d: Vec<String> = d.into_iter().filter(|x| !x.contains("international_nation")).collect();
    for x in d.iter().take(40) { println!("  {x}"); }
    // Continue a few days on the loaded copy vs original to detect divergence.
    let (mut w2, mut c2) = (w2, c2);
    let mut w1 = world; let mut c1 = c;
    for _ in 0..20 {
        let s1 = career::advance_day(&mut w1, &mut c1, &pack);
        if let Stop::MatchDay{..} = s1 { career::play_match(&mut w1, &mut c1, &pack, false).ok(); }
        let s2 = career::advance_day(&mut w2, &mut c2, &pack);
        if let Stop::MatchDay{..} = s2 { career::play_match(&mut w2, &mut c2, &pack, false).ok(); }
    }
    let mut d = Vec::new();
    for (i, (p, q)) in w1.players.iter().zip(&w2.players).enumerate() { let (a, b) = (serde_json::to_value(p).unwrap(), serde_json::to_value(q).unwrap()); diff(&a, &b, &format!("players[{i}]"), &mut d, 0); }
    if w1.players.len() != w2.players.len() { d.push(format!("player counts {} vs {}", w1.players.len(), w2.players.len())); }
    let (a, b) = (serde_json::to_value(&c1).unwrap(), serde_json::to_value(&c2).unwrap());
    diff(&a, &b, "career", &mut d, 0);
    println!("divergence after 20 days from loaded copy: {}", d.len());
    for x in d.iter().take(40) { println!("  {x}"); }
}

fn report(world: &fsw_core::World, c: &career::Career, year: i32, secs: f32, matches: usize, stops: &BTreeMap<String, usize>, last_inbox: &mut usize) {
    println!("\n==== season end {year} at {:.0}s, {} user matches, stops {:?}, date {}", secs, matches, stops, c.date);
    let probs = fsw_core::validate::validate(world);
    println!("validate problems: {}", probs.len());
    for p in probs.iter().take(10) { println!("  - {p}"); }
    let clubs: HashMap<u32, &fsw_core::model::Club> = world.clubs.iter().map(|x| (x.id, x)).collect();
    let mut ids = HashSet::new(); let mut dup = 0;
    for p in &world.players { if !ids.insert(p.id) { dup += 1; } }
    let mut bad_club = 0; let mut no_contract = 0; let mut expired = 0; let mut old = 0; let mut neg = 0; let mut free = 0; let mut loan_bad = 0;
    let mut squad: HashMap<u32, usize> = HashMap::new();
    for p in &world.players {
        match p.club_id {
            Some(cid) => {
                if !clubs.contains_key(&cid) { bad_club += 1; continue; }
                *squad.entry(cid).or_default() += 1;
                match &p.contract { None => no_contract += 1, Some(k) => { if k.expires < c.date { expired += 1; } if k.wage_weekly < 0 { neg += 1; } } }
                if let Some(l) = &p.loan { if l.until < c.date || !clubs.contains_key(&l.parent_id) || l.parent_id == cid { loan_bad += 1; } }
            }
            None => free += 1,
        }
        if c.date.year - p.person.birth_date.year > 41 && p.club_id.is_some() { old += 1; }
        if p.value < 0 { neg += 1; }
    }
    println!("players {} dup {} bad_club {} at-club-no-contract {} expired-contract {} over41-at-club {} negative {} free agents {} bad loans {}", world.players.len(), dup, bad_club, no_contract, expired, old, neg, free, loan_bad);
    // squad sizes for league clubs by tier
    for tier in 1..=5u8 {
        let mut v: Vec<usize> = world.clubs.iter().filter(|x| x.tier == tier).map(|x| *squad.get(&x.id).unwrap_or(&0)).collect();
        if v.is_empty() { continue; }
        v.sort();
        let debt = world.clubs.iter().filter(|x| x.tier == tier && x.finances.balance < 0).count();
        let mut bal: Vec<i64> = world.clubs.iter().filter(|x| x.tier == tier).map(|x| x.finances.balance).collect(); bal.sort();
        println!("tier {tier}: {} clubs squad min {} med {} max {} | in debt {} | balance med {:.1}m min {:.1}m", v.len(), v[0], v[v.len()/2], v[v.len()-1], debt, bal[bal.len()/2] as f64/1e6, bal[0] as f64/1e6);
    }
    let us = *squad.get(&c.club_id).unwrap_or(&0);
    let ucl = world.club(c.club_id).unwrap();
    println!("user club {} tier {} squad {} balance {:.1}m", ucl.name, ucl.tier, us, ucl.finances.balance as f64 / 1e6);
    // staff
    let mut mgr: HashSet<u32> = HashSet::new();
    for s in &world.staff { if let (Some(cid), fsw_core::model::StaffRole::Manager) = (s.club_id, s.role) { if !mgr.insert(cid) { } } }
    let nomgr = world.clubs.iter().filter(|x| x.tier <= 5 && !mgr.contains(&x.id)).count();
    println!("clubs tier<=5 without a manager: {nomgr}; staff {}", world.staff.len());
    println!("inbox {} (+{}), unread {}", c.inbox.len(), c.inbox.len().saturating_sub(*last_inbox), c.inbox.iter().filter(|m| !m.read).count());
    *last_inbox = c.inbox.len();
    let v = serde_json::to_value(c).unwrap();
    let total = serde_json::to_string(&v).unwrap().len();
    println!("career JSON {:.1} MB; biggest:", total as f64 / 1e6);
    for (k, s) in sizes(&v).iter().take(12) { println!("   {k}: {:.2} MB", *s as f64 / 1e6); }
    let wv = serde_json::to_value(world).unwrap();
    println!("world JSON {:.1} MB; biggest:", serde_json::to_string(&wv).unwrap().len() as f64 / 1e6);
    for (k, s) in sizes(&wv).iter().take(6) { println!("   {k}: {:.2} MB", *s as f64 / 1e6); }
    // subjects histogram in inbox for spam detection
    let mut subj: HashMap<String, usize> = HashMap::new();
    for m in &c.inbox { let key: String = m.subject.chars().filter(|ch| !ch.is_ascii_digit()).take(40).collect(); *subj.entry(key).or_default() += 1; }
    let mut sv: Vec<_> = subj.into_iter().collect(); sv.sort_by_key(|x| std::cmp::Reverse(x.1));
    println!("top inbox subjects: {:?}", &sv[..sv.len().min(15)]);
}

fn econ(world: &fsw_core::World, snap: &BTreeMap<u32, career::Ledger>, start: &mut BTreeMap<u32, i64>) {
    println!("ledger snapshot clubs: {}", snap.len());
    let mut by: BTreeMap<(u8, String), (usize, usize, i64, i64, i64, i64, i64, i64)> = BTreeMap::new();
    for cl in world.clubs.iter().filter(|x| x.tier <= 2) {
        let e = by.entry((cl.tier, cl.nation.clone())).or_default();
        e.0 += 1;
        if cl.finances.balance < 0 { e.1 += 1; }
        if let Some(l) = snap.get(&cl.id) {
            e.2 += l.gate + l.tv + l.commercial + l.sponsorship + l.prize;
            e.3 += l.player_wages + l.staff_wages;
            e.4 += l.transfers_in - l.transfers_out;
            e.5 += l.fees_and_bonuses;
            e.6 += l.owner_funding;
        }
        e.7 += cl.finances.balance - start.get(&cl.id).copied().unwrap_or(0);
    }
    println!("tier nation clubs debt | revenue wages wage% | transfers net(in-out) fees+bonuses owner | balance change (all m, per club avg)");
    for ((t, n), e) in &by {
        let k = e.0.max(1) as f64 * 1e6;
        println!("  T{t} {n}: {} {} | {:.1} {:.1} {:.0}% | {:.1} {:.1} {:.1} | {:+.1}", e.0, e.1, e.2 as f64 / k, e.3 as f64 / k, e.3 as f64 * 100.0 / (e.2.max(1)) as f64, e.4 as f64 / k, e.5 as f64 / k, e.6 as f64 / k, e.7 as f64 / k);
    }
    *start = world.clubs.iter().map(|x| (x.id, x.finances.balance)).collect();
    // free agents
    let fa: Vec<&fsw_core::model::Player> = world.players.iter().filter(|p| p.club_id.is_none()).collect();
    let mut ages = [0usize; 5]; let mut abil = [0usize; 5];
    let today = world.meta.current_date.unwrap_or(world.meta.start_date);
    for p in &fa { let a = p.person.birth_date.age_on(today) as usize; ages[match a { 0..=20 => 0, 21..=24 => 1, 25..=29 => 2, 30..=33 => 3, _ => 4 }] += 1; abil[(p.ability as usize / 20).min(4)] += 1; }
    println!("free agents {}: ages <=20/21-24/25-29/30-33/34+ {:?}; ability 0-19/20-39/40-59/60-79/80+ {:?}", fa.len(), ages, abil);
}
