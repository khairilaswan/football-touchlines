//! Staff who hold the transfer bids see a signing through: they haggle with
//! the selling club, agree the player's contract, or walk away.

use fsw_core::career::duties::{self, Action, Change, Duty, Holder, Mode};
use fsw_core::career::market::{self, DealKind, Stage};
use fsw_core::career::{self, Career, Seat, Stop};
use fsw_core::model::{Id, SquadRole, World};
use fsw_core::{generate, Pack};

/// A rich second-tier club with staff on transfer bids and good players of
/// its own division on the shortlist.
fn setup(seed: u64, mode: Mode) -> (Pack, World, Career) {
    let pack = Pack::england();
    let mut world = generate(&pack, seed);
    let me = world.clubs.iter().filter(|c| c.tier == 2).max_by_key(|c| c.reputation).unwrap().id;
    let mut c = career::new_career(&mut world, me, Seat::club(true, true)).unwrap();
    let f = &mut world.clubs.iter_mut().find(|x| x.id == me).unwrap().finances;
    f.balance = 120_000_000;
    f.transfer_budget = 60_000_000;
    f.wage_budget_weekly += 400_000;
    let staff = duties::candidates(&world, &c, Duty::TransferBids).into_iter().find(|h| *h != Holder::Me).expect("someone to bid");
    duties::apply(&mut world, &mut c, Change::Assign { duty: Duty::TransferBids, holder: staff }).unwrap();
    duties::apply(&mut world, &mut c, Change::Mode { duty: Duty::TransferBids, mode }).unwrap();
    let mut good: Vec<(u8, Id)> = world
        .players
        .iter()
        .filter(|p| p.squad == SquadRole::Senior && p.loan.is_none() && p.club_id.is_some_and(|k| k != me && world.club(k).is_some_and(|k| k.tier == 2)))
        .map(|p| (p.ability, p.id))
        .collect();
    good.sort_unstable_by(|a, b| b.cmp(a));
    c.market.shortlist = good.into_iter().take(40).map(|x| x.1).collect();
    (pack, world, c)
}

/// Plays on to a date, doing `act` after every day.
fn until(world: &mut World, c: &mut Career, pack: &Pack, month: u8, day: u8, mut act: impl FnMut(&mut World, &mut Career)) {
    for _ in 0..200 {
        if (c.date.month, c.date.day) == (month, day) {
            return;
        }
        if let Stop::MatchDay { .. } = career::advance_day(world, c, pack) {
            career::play_match(world, c, pack, false).unwrap();
        }
        act(world, c);
    }
    panic!("never got there");
}

fn signed(c: &Career) -> Vec<market::Deal> {
    c.market.deals.iter().filter(|d| d.to == c.club_id && d.kind == DealKind::Permanent && d.stage == Stage::Done).cloned().collect()
}

#[test]
fn staff_acting_alone_finish_the_signings_they_start() {
    let (pack, mut world, mut c) = setup(11, Mode::Tell);
    until(&mut world, &mut c, &pack, 9, 2, |_, _| {});
    let done = signed(&c);
    let log: Vec<&str> = c.duties.log.iter().filter(|l| l.duty == Duty::TransferBids).map(|l| l.text.as_str()).collect();
    assert!(!done.is_empty(), "nobody signed: {log:#?}");
    for d in &done {
        let p = world.player(d.player_id).unwrap();
        assert_eq!(p.club_id, Some(c.club_id));
        assert!(p.contract.is_some());
    }
    // The window closed with nothing left hanging, and nothing went cold.
    assert!(c.duties.talks.is_empty() || !c.market.deals.iter().any(|d| d.to == c.club_id && matches!(d.stage, Stage::ClubTalks | Stage::PersonalTerms)), "{log:#?}");
    assert!(!c.market.deals.iter().any(|d| d.to == c.club_id && d.note == "Talks went cold."), "{log:#?}");
    // Someone was haggled down or refused, not just paid.
    assert!(log.iter().any(|t| t.starts_with("Raise the bid") || t.starts_with("End the talks")), "{log:#?}");
    let me = world.club(c.club_id).unwrap();
    assert!(me.finances.transfer_budget >= 0, "{}", me.finances.transfer_budget);
}

#[test]
fn staff_who_ask_first_ask_at_every_step() {
    let (pack, mut world, mut c) = setup(11, Mode::Ask);
    let mut steps = std::collections::BTreeSet::new();
    until(&mut world, &mut c, &pack, 9, 2, |w, c| {
        for p in c.duties.proposals.clone().into_iter().filter(|p| p.duty == Duty::TransferBids) {
            steps.insert(match &p.action {
                Action::Bid { .. } => "bid",
                Action::Talks { .. } => "talks",
                _ => "other",
            });
            let _ = duties::apply(w, c, Change::Approve { id: p.id });
        }
    });
    assert!(steps.contains("bid") && steps.contains("talks"), "{steps:?}");
    assert!(!signed(&c).is_empty());
}

#[test]
fn nothing_is_signed_without_an_answer() {
    let (pack, mut world, mut c) = setup(11, Mode::Ask);
    let mut asked = 0;
    until(&mut world, &mut c, &pack, 8, 10, |w, c| {
        for p in c.duties.proposals.clone().into_iter().filter(|p| p.duty == Duty::TransferBids) {
            // Yes to the bid, no to whatever follows.
            let yes = matches!(p.action, Action::Bid { .. });
            asked += usize::from(!yes);
            let _ = duties::apply(w, c, if yes { Change::Approve { id: p.id } } else { Change::Decline { id: p.id } });
        }
    });
    assert!(asked > 0);
    // Each step was asked about once, not again every day.
    let deals = c.market.deals.iter().filter(|d| d.to == c.club_id).count();
    assert!(asked <= deals, "{asked} questions about {deals} deals");
    assert!(signed(&c).is_empty());
}

#[test]
fn the_spending_limit_holds_through_the_talks() {
    let (pack, mut world, mut c) = setup(11, Mode::Tell);
    let mut limits = c.duties.assigned[&Duty::TransferBids].limits.clone();
    limits.spend = Some(4_000_000);
    duties::apply(&mut world, &mut c, Change::Limits { duty: Duty::TransferBids, limits }).unwrap();
    let mut over = 0;
    until(&mut world, &mut c, &pack, 9, 2, |_, c| over += c.duties.proposals.iter().filter(|p| p.duty == Duty::TransferBids && p.over_limit).count());
    assert!(over > 0, "nobody asked about going over the limit");
    for d in c.market.deals.iter().filter(|d| d.to == c.club_id) {
        assert!(d.offer.fee <= 4_000_000, "{} for {}", d.offer.fee, d.player_name);
    }
}

#[test]
fn a_january_signing_stays_past_the_summer() {
    let (pack, mut world, mut c) = setup(11, Mode::Tell);
    // Older players ask for one year, which in January would end in June.
    let mut wanted = std::mem::take(&mut c.market.shortlist);
    wanted.retain(|id| world.player(*id).is_some_and(|p| world.age(&p.person) >= 31));
    until(&mut world, &mut c, &pack, 1, 1, |_, _| {});
    let me = c.club_id;
    let f = &mut world.clubs.iter_mut().find(|x| x.id == me).unwrap().finances;
    f.transfer_budget = 60_000_000;
    f.wage_budget_weekly += 400_000;
    c.market.shortlist = wanted;
    until(&mut world, &mut c, &pack, 2, 1, |_, _| {});
    let done = signed(&c);
    assert!(!done.is_empty(), "{:#?}", c.duties.log.iter().filter(|l| l.duty == Duty::TransferBids).collect::<Vec<_>>());
    for d in done {
        let ends = world.player(d.player_id).unwrap().contract.as_ref().unwrap().expires;
        assert!(ends.year > c.date.year, "{} leaves on {ends}", d.player_name);
    }
}
