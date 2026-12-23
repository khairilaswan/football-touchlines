//! The scouting network: regional knowledge, opinions with verdicts, the
//! weekly recruitment meeting, intel, the budget, and the deep report with
//! its extras (clips, similar players, comparison, radar).

use fsw_core::career::recruit::{self, Brief, Focus, Target};
use fsw_core::career::scouting::{self, clips, network, report, view, work, Decision, Philosophy, Watcher};
use fsw_core::career::{self, Career, Seat, Stop};
use fsw_core::model::{Id, StaffRole, World};
use fsw_core::{generate, Pack};

fn setup() -> (Pack, World, Career, Id) {
    let pack = Pack::england();
    let mut world = generate(&pack, 2026);
    let club = world.clubs.iter().filter(|c| c.tier == 2).max_by_key(|c| c.reputation).unwrap().id;
    let mut career = career::new_career(&mut world, club, Seat::club(false, true)).unwrap();
    // As the game does: national teams are set up with the career.
    career::intl::setup(&mut world, &mut career, &pack);
    (pack, world, career, club)
}

fn days(world: &mut World, c: &mut Career, pack: &Pack, n: i64) {
    let end = c.date.add_days(n);
    while c.date < end {
        match career::advance(world, c, pack) {
            Stop::MatchDay { .. } => {
                career::play_match(world, c, pack, false).unwrap();
            }
            Stop::Sacked => panic!("sacked"),
            _ => {}
        }
    }
}

fn scouts(world: &World, club: Id) -> Vec<Id> {
    world.club_staff(club).filter(|s| matches!(s.role, StaffRole::Scout | StaffRole::ChiefScout)).map(|s| s.id).collect()
}

#[test]
fn a_month_of_scouting_builds_the_network() {
    let (pack, mut world, mut c, club) = setup();
    let ids = scouts(&world, club);
    assert!(!ids.is_empty());
    let top = world.competitions.iter().find(|x| x.tier == Some(1)).unwrap().id;
    let brief = Brief { position: None, min_age: None, max_age: Some(30), max_value: None, max_wage: None, target: Target::Any };
    recruit::assign_days(&world, &mut c, ids[0], Focus::Competition { id: top }, brief.clone(), Some(60)).unwrap();
    let home = world.club(club).unwrap().nation.clone();
    let before = c.scouting.areas.get(&home).copied().unwrap_or(0.0);
    // A standing focus: scouts keep an eye out for it wherever they go.
    let focus: work::FocusInput = serde_json::from_value(serde_json::json!({
        "name": "Young centre-back", "position": "CB", "min_age": null, "max_age": 23, "max_fee": 8_000_000,
        "max_wage": null, "min_now": null, "min_later": 6, "nation": null, "foot": null
    }))
    .unwrap();
    work::save_focus(&world, &mut c, focus).unwrap();

    days(&mut world, &mut c, &pack, 35);

    // Reports carry a scout's opinion with a verdict, stars and confidence.
    let rows = view::reports(&world, &c);
    assert!(rows.len() >= 6, "{} reports", rows.len());
    assert!(rows.iter().any(|r| r.rec.is_some()), "some reports have a verdict");
    for r in rows.iter().filter(|r| r.rec.is_some()) {
        let conf = r.confidence.unwrap();
        assert!((5..=100).contains(&conf), "confidence {conf}");
    }
    // The home area is known better after a month of work.
    let after = c.scouting.areas.get(&home).copied().unwrap_or(0.0);
    assert!(after >= before, "home knowledge {before} -> {after}");
    // Money was spent on the scouts.
    let o = view::overview(&world, &c);
    assert!(o.budget.total > 0);
    assert!(o.budget.spent > 0, "a month of scouting costs money");
    assert!(!o.nations.is_empty());
    // The focus found centre-backs (by main or second position).
    let f = view::focuses(&world, &c);
    let cb = fsw_core::model::Position::CB;
    assert!(
        f[0].rows.iter().all(|r| {
            let p = world.player(r.row.player.id).unwrap();
            (p.position == cb || p.other_positions.contains(&cb)) && r.row.player.age <= 23
        }),
        "focus fits"
    );
    // A meeting was held with this week's best finds.
    let m = view::meeting(&world, &c);
    assert!(m.date.is_some(), "a weekly meeting took place");
    assert!(!m.items.is_empty(), "the meeting had an agenda");
}

#[test]
fn meeting_decisions_and_the_deep_report() {
    let (pack, mut world, mut c, club) = setup();
    let ids = scouts(&world, club);
    let top = world.competitions.iter().find(|x| x.tier == Some(1)).unwrap().id;
    let brief = Brief { position: None, min_age: None, max_age: None, max_value: None, max_wage: None, target: Target::Any };
    recruit::assign_days(&world, &mut c, ids[0], Focus::Competition { id: top }, brief, Some(30)).unwrap();
    days(&mut world, &mut c, &pack, 15);

    let m = view::meeting(&world, &c);
    let first = m.items.first().expect("an agenda").row.row.player.id;
    let text = work::decide(&mut world, &mut c, first, Decision::Shortlist).unwrap();
    assert!(!text.is_empty());
    assert!(c.market.shortlist.contains(&first), "shortlisted from the meeting");
    if let Some(second) = m.items.get(1).map(|i| i.row.row.player.id) {
        work::decide(&mut world, &mut c, second, Decision::Ignore).unwrap();
        assert!(c.scouting.ignored.contains(&second));
        work::unignore(&mut c, second);
        assert!(!c.scouting.ignored.contains(&second));
    }

    // The deep report has every section.
    let d = report::deep(&world, &c, first).unwrap();
    assert!(!d.layers.is_empty());
    assert!(!d.medical.risk.is_empty());
    assert!(d.adaptation.chance <= 100);
    assert!(d.projection.len() >= 3, "three years ahead");
    assert!(d.confidence <= 100);
    // Extras: clips, similar players, comparison, the contract radar.
    let cl = clips::clips(&world, &c, first).unwrap();
    assert!(cl.slot < 22);
    for x in &cl.clips {
        assert_eq!(x.frames.len() % cl.frame_len, 0);
        assert!(x.key_frame * cl.frame_len < x.frames.len());
    }
    let sim = report::similar(&world, &c, first, report::SimilarMode::Any).unwrap();
    assert!(sim.iter().all(|r| r.player.id != first));
    let cmp = report::compare(&world, &c, &[first]).unwrap();
    assert!(cmp.iter().any(|r| !r.own) && cmp.iter().any(|r| r.own), "a target against own players");
    let _ = report::radar(&world, &c);

    // Checks cost money from the scouting budget.
    let left = network::left(&c);
    work::medical(&mut world, &mut c, first).unwrap();
    assert!(network::left(&c) < left, "a medical costs money");
    assert!(report::deep(&world, &c, first).unwrap().medical.checked);
    let _ = work::ask_references(&mut world, &mut c, first);
    let _ = work::second_look(&world, &mut c, first);
}

#[test]
fn watching_in_person_is_booked_in_the_diary() {
    let (pack, mut world, mut c, club) = setup();
    days(&mut world, &mut c, &pack, 3);
    let target = world.players.iter().find(|p| p.club_id.is_some_and(|x| x != club && world.club(x).is_some_and(|k| k.tier == 1))).unwrap().id;
    match work::watch(&mut world, &mut c, target, Watcher::Me) {
        Ok(t) => assert!(!t.is_empty()),
        Err(e) => assert!(e.contains("match") || e.contains("busy") || e.contains("diary"), "{e}"),
    }
    let ids = scouts(&world, club);
    let _ = work::watch(&mut world, &mut c, target, Watcher::Scout { id: ids[0] });
    // Seen-in-person opinions arrive after the match.
    days(&mut world, &mut c, &pack, 25);
    let d = report::deep(&world, &c, target).unwrap();
    assert!(d.watch.booked.is_none() || !d.watch.past.is_empty() || d.watch.next_match.is_some());
}

#[test]
fn settings_partners_packs_and_schools() {
    let (_, mut world, mut c, _) = setup();
    network::ensure(&world, &mut c);
    network::set_philosophy(&mut c, Philosophy::Youth).unwrap();
    assert_eq!(c.scouting.philosophy, Philosophy::Youth);
    let top = world.competitions.iter().find(|x| x.tier == Some(1)).unwrap().id;
    let left = network::left(&c);
    network::buy_pack(&mut world, &mut c, top).unwrap();
    assert!(network::has_pack(&world, &c, top));
    assert!(network::left(&c) < left);
    assert!(network::buy_pack(&mut world, &mut c, top).is_err(), "a pack is bought once a season");
    let cands = network::partner_candidates(&world, &c);
    if let Some((id, ..)) = cands.first() {
        network::add_partner(&mut world, &mut c, *id).unwrap();
        assert_eq!(c.scouting.partners.len(), 1);
        network::drop_partner(&mut c, *id).unwrap();
        assert!(c.scouting.partners.is_empty());
    }
    network::set_schools(&mut c, 2).unwrap();
    assert_eq!(c.scouting.schools.level, 2);
    assert!(network::set_schools(&mut c, 99).is_err());
}

#[test]
fn leaked_interest_raises_the_price() {
    let (_, world, mut c, club) = setup();
    let target = world.players.iter().find(|p| p.club_id.is_some_and(|x| x != club)).unwrap().id;
    assert_eq!(scouting::price_heat(&c, target), 1.0);
    c.scouting.heat.insert(target, (2, c.date));
    assert!(scouting::price_heat(&c, target) > 1.0);
}

#[test]
fn old_saves_load_without_scouting() {
    let (_, _, c, _) = setup();
    let mut v = serde_json::to_value(&c).unwrap();
    v.as_object_mut().unwrap().remove("scouting");
    let back: Career = serde_json::from_value(v).unwrap();
    assert!(back.scouting.opinions.is_empty());
}
