//! The player's own money: weekly pay, job changes, old saves and spending.

use fsw_core::career::extra::jobs;
use fsw_core::career::profile::{self, Background, Profile};
use fsw_core::career::wallet::{self, Kind, Wallet};
use fsw_core::career::{self, Career, Seat, Stop};
use fsw_core::model::World;
use fsw_core::{generate, Pack};

fn start(seat: Seat) -> (World, Career, Pack) {
    let pack = Pack::england();
    let mut world = generate(&pack, 7);
    let club = world.clubs[0].id;
    let mut c = career::new_career(&mut world, club, seat).unwrap();
    c.profile = Profile { first_name: "Alex".into(), last_name: "Morgan".into(), background: Background::Coach, ..Profile::default() };
    profile::start(&world, &mut c);
    (world, c, pack)
}

fn savings(c: &Career) -> i64 {
    wallet::current(c).savings
}

/// Nothing has been dropped from these short histories, so they add up.
fn adds_up(c: &Career) {
    let w: &Wallet = &wallet::current(c);
    assert_eq!(w.savings, w.entries.iter().map(|e| e.amount).sum::<i64>());
}

#[test]
fn pay_follows_the_wage_of_the_day_and_stops_out_of_work() {
    let (mut world, mut c, _) = start(Seat::club(false, true));
    let opening = Background::Coach.savings();
    assert_eq!(savings(&c), opening);
    c.profile.wage_weekly = 7_000;

    c.date = c.date.add_days(14);
    wallet::settle_pay(&mut c);
    wallet::settle_pay(&mut c);
    assert_eq!(savings(&c), opening + 14_000, "two weeks, and never twice for the same day");

    // A rise pays from now on; the weeks before it stay as they were.
    c.profile.wage_weekly = 70_000;
    assert_eq!(savings(&c), opening + 14_000);

    // Three more days at the new wage, then the job ends.
    c.date = c.date.add_days(3);
    jobs::resign(&mut world, &mut c).unwrap();
    assert_eq!(savings(&c), opening + 44_000);
    c.date = c.date.add_days(70);
    wallet::settle_pay(&mut c);
    assert_eq!(savings(&c), opening + 44_000, "no pay out of work");
    adds_up(&c);
}

#[test]
fn a_new_job_pays_from_its_first_day() {
    let (mut world, mut c, pack) = start(Seat::club(false, true));
    c.profile.wage_weekly = 7_000;
    let (old, new) = (c.club_id, world.clubs[1].id);
    c.date = c.date.add_days(7);
    c.extra.jobs.openings.push(jobs::Opening {
        club: new,
        since: c.date,
        closes: c.date.add_days(14),
        approach: true,
        stage: Some(jobs::Stage::Offered),
        answers: Vec::new(),
        wage: 14_000,
        years: 2,
        reply_on: None,
    });
    jobs::take_job(&mut world, &mut c, &pack, new).unwrap();
    c.date = c.date.add_days(7);
    wallet::settle_pay(&mut c);

    assert_eq!(savings(&c), Background::Coach.savings() + 7_000 + 14_000);
    let paid = |club| wallet::current(&c).entries.iter().filter(|e| e.kind == Kind::Wages && e.club == Some(club)).map(|e| e.amount).sum::<i64>();
    assert_eq!((paid(old), paid(new)), (7_000, 14_000));
    adds_up(&c);
}

#[test]
fn days_that_pass_bring_wages_and_show_on_the_profile() {
    let (mut world, mut c, pack) = start(Seat::club(false, true));
    let from = c.date;
    while from.days_until(c.date) < 14 {
        if let Stop::MatchDay { .. } = career::advance_day(&mut world, &mut c, &pack) {
            career::play_match(&mut world, &mut c, &pack, false).unwrap();
        }
    }
    let days = from.days_until(wallet::current(&c).paid_to);
    assert!((7..=14).contains(&days), "two pay days have come round");
    assert_eq!(savings(&c), Background::Coach.savings() + c.profile.wage_weekly * days / 7);
    let me = profile::my_profile(&world, &c);
    assert_eq!(me.savings, savings(&c));
    assert!(me.money_log[0].text.starts_with("Wages from "));
}

#[test]
fn saves_from_before_the_wallet_keep_the_savings_they_showed() {
    let (_, mut c, _) = start(Seat::club(false, true));
    c.profile.wage_weekly = 7_000;
    c.date = c.date.add_days(24);
    let mut old = serde_json::to_value(&c).unwrap();
    old.as_object_mut().unwrap().remove("wallet");
    let mut c: Career = serde_json::from_value(old).unwrap();

    let shown = Background::Coach.savings() + 3 * 7_000;
    assert_eq!(savings(&c), shown);
    // The three days since the last whole week are still owed.
    wallet::settle_pay(&mut c);
    assert_eq!(savings(&c), shown + 3_000);
    let again: Career = serde_json::from_str(&serde_json::to_string(&c).unwrap()).unwrap();
    assert_eq!(again.wallet, c.wallet);
}

#[test]
fn spending_stops_at_what_the_player_has() {
    let (mut world, mut c, _) = start(Seat::club(false, true));
    let had = savings(&c);
    wallet::spend(&mut world, &mut c, 40_000, "A car").unwrap();
    assert_eq!(savings(&c), had - 40_000);
    let before = c.wallet.clone();
    for bad in [had, 0, -5] {
        assert!(wallet::spend(&mut world, &mut c, bad, "Too much").is_err());
    }
    assert_eq!(c.wallet, before, "a refused purchase changes nothing");
    assert_eq!(wallet::lines(&world, &c, 1)[0].amount, -40_000);
    adds_up(&c);
}

#[test]
fn owners_spend_their_private_wealth() {
    let (mut world, mut c, _) = start(Seat::club(true, false));
    let id = world.club(c.club_id).unwrap().owner_id;
    let had = world.owner(id).unwrap().wealth;
    assert_eq!(wallet::purse(&world, &c), had);
    wallet::spend(&mut world, &mut c, 1_000, "Dinner").unwrap();
    assert_eq!(world.owner(id).unwrap().wealth, had - 1_000);
    assert_eq!(savings(&c), Background::Coach.savings(), "savings are left alone");
    assert_eq!(profile::my_profile(&world, &c).money_log.len(), 1);
}

#[test]
fn a_new_manager_in_the_same_world_starts_with_their_own_savings() {
    let (mut world, mut c, pack) = start(Seat::club(false, true));
    wallet::spend(&mut world, &mut c, 40_000, "A car").unwrap();
    c.date = c.date.add_days(7);
    let club = world.clubs[1].id;
    jobs::start_new_manager_in_world(&mut world, &mut c, &pack, club, Some("Sam".into()), Some("Reid".into())).unwrap();
    assert_eq!(savings(&c), c.profile.background.savings());
    assert_eq!(wallet::current(&c).entries.len(), 1);
}
