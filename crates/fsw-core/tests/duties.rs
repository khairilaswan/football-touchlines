//! Staff responsibilities: who may set which duty, delegation that changes
//! the club's settings, proposals, guardrails and a full delegated season.

use fsw_core::career::duties::{self, Change, Duty, Holder, Mode};
use fsw_core::career::{self, Career, Seat, Stop};
use fsw_core::model::{Id, World};
use fsw_core::{generate, Pack};

fn setup(seed: u64, tier: u8) -> (Pack, World, Id) {
    let pack = Pack::england();
    let world = generate(&pack, seed);
    let club = world.clubs.iter().filter(|c| c.tier == tier).max_by_key(|c| c.reputation).unwrap().id;
    (pack, world, club)
}

fn season(world: &mut World, c: &mut Career, pack: &Pack, mut act: impl FnMut(&mut World, &mut Career)) {
    let year = c.season.year;
    for _ in 0..800 {
        match career::advance(world, c, pack) {
            Stop::MatchDay { .. } => {
                act(world, c);
                career::play_match(world, c, pack, false).unwrap();
            }
            Stop::Week { .. } => act(world, c),
            Stop::IntlMatchDay { .. } => {}
            Stop::SeasonEnd { year: y } => {
                assert_eq!(y, year);
                return;
            }
            Stop::Sacked => panic!("sacked"),
        }
    }
    panic!("season never ended");
}

#[test]
fn a_new_career_keeps_every_duty_it_can_set() {
    let (_, mut world, club) = setup(7, 2);
    let c = career::new_career(&mut world, club, Seat::club(false, true)).unwrap();
    for duty in [Duty::Training, Duty::Scouting, Duty::IncomingBids, Duty::Renewals] {
        assert!(duties::sets(&c, duty), "{duty:?}");
        assert_eq!(duties::holder(&c, duty), Holder::Me, "{duty:?}");
    }
    // Team selection follows the tactics screen's auto-pick switch.
    let auto = c.clubs[&club].tactic.auto_select;
    assert_eq!(duties::holder(&c, Duty::TeamSelection) != Holder::Me, auto);
    // The manager does not run the business side.
    assert!(!duties::sets(&c, Duty::Sponsorship));
    assert_eq!(duties::holder(&c, Duty::Sponsorship), Holder::Board);
    let v = duties::view(&world, &c);
    let sponsor = v.areas.iter().flat_map(|a| &a.duties).find(|d| d.duty == Duty::Sponsorship).unwrap();
    assert!(!sponsor.editable && sponsor.locked.is_some());
}

#[test]
fn an_owner_sets_only_the_business_side() {
    let (_, mut world, club) = setup(7, 2);
    let mut c = career::new_career(&mut world, club, Seat::club(true, false)).unwrap();
    assert!(duties::sets(&c, Duty::Sponsorship) && duties::sets(&c, Duty::TicketPrices));
    let manager = world.club_staff(club).find(|s| s.role == fsw_core::model::StaffRole::Manager).unwrap().id;
    assert_eq!(duties::holder(&c, Duty::Training), Holder::Staff { id: manager });
    let err = duties::apply(&mut world, &mut c, Change::Assign { duty: Duty::Training, holder: Holder::Me }).unwrap_err();
    assert!(err.contains("manager"), "{err}");
    duties::apply(&mut world, &mut c, Change::Assign { duty: Duty::TicketPrices, holder: Holder::Commercial }).unwrap();
    assert_eq!(duties::holder(&c, Duty::TicketPrices), Holder::Commercial);
}

#[test]
fn handing_over_training_and_selection_changes_those_screens() {
    let (_, mut world, club) = setup(9, 3);
    let mut c = career::new_career(&mut world, club, Seat::club(false, true)).unwrap();
    let assistant = duties::candidates(&world, &c, Duty::Training).into_iter().find(|h| *h != Holder::Me).expect("an assistant");
    duties::apply(&mut world, &mut c, Change::Assign { duty: Duty::Training, holder: assistant }).unwrap();
    assert!(c.training.delegate);
    duties::apply(&mut world, &mut c, Change::Assign { duty: Duty::TeamSelection, holder: assistant }).unwrap();
    assert!(c.clubs[&club].tactic.auto_select);
    // Taking training back on its own screen shows here too.
    c.training.delegate = false;
    duties::ensure(&world, &mut c);
    assert_eq!(duties::holder(&c, Duty::Training), Holder::Me);
}

#[test]
fn too_many_duties_wear_a_person_down() {
    let (_, mut world, club) = setup(11, 2);
    let mut c = career::new_career(&mut world, club, Seat::club(false, true)).unwrap();
    // The assistant manager, who can take on every one of these duties.
    let can_pick = duties::candidates(&world, &c, Duty::TeamSelection);
    let h = duties::candidates(&world, &c, Duty::Renewals).into_iter().find(|h| *h != Holder::Me && can_pick.contains(h)).unwrap();
    let fresh = duties::competence(&world, &c, Duty::Renewals, h).unwrap();
    for d in [Duty::TeamSelection, Duty::Training, Duty::Scouting, Duty::IncomingBids, Duty::SetPieces, Duty::OppositionReports] {
        if duties::candidates(&world, &c, d).contains(&h) {
            duties::apply(&mut world, &mut c, Change::Assign { duty: d, holder: h }).unwrap();
        }
    }
    let tired = duties::competence(&world, &c, Duty::Renewals, h).unwrap();
    assert!(tired < fresh, "{tired} vs {fresh}");
    let v = duties::view(&world, &c);
    assert!(v.people.iter().any(|p| p.holder == h && p.stretched) || tired == 1);
}

#[test]
fn guardrails_are_checked() {
    let (_, mut world, club) = setup(13, 2);
    let mut c = career::new_career(&mut world, club, Seat::club(false, true)).unwrap();
    let mut r = c.duties.rules;
    r.bid_reject = 150;
    r.bid_accept = 120;
    assert!(duties::apply(&mut world, &mut c, Change::Rules { rules: r }).is_err());
    r.bid_reject = 70;
    r.renew_max_years = 9;
    assert!(duties::apply(&mut world, &mut c, Change::Rules { rules: r }).is_err());
    r.renew_max_years = 2;
    duties::apply(&mut world, &mut c, Change::Rules { rules: r }).unwrap();
    assert_eq!(c.duties.rules.renew_max_years, 2);
    // An owner who does not trade cannot set them.
    let (_, mut world2, club2) = setup(13, 2);
    let mut o = career::new_career(&mut world2, club2, Seat::club(true, false)).unwrap();
    assert!(duties::apply(&mut world2, &mut o, Change::Rules { rules: r }).is_err());
}

#[test]
fn asking_first_makes_proposals_and_approving_carries_them_out() {
    let (pack, mut world, club) = setup(17, 2);
    let mut c = career::new_career(&mut world, club, Seat::club(true, true)).unwrap();
    duties::apply(&mut world, &mut c, Change::Preset { name: "balanced".into() }).unwrap();
    assert_ne!(duties::holder(&c, Duty::Renewals), Holder::Me);
    assert_eq!(c.duties.assigned[&Duty::Renewals].mode, Mode::Ask);
    let mut seen = 0;
    let mut approved = 0;
    season(&mut world, &mut c, &pack, |w, c| {
        seen = seen.max(c.duties.proposals.len());
        let ids: Vec<u32> = c.duties.proposals.iter().map(|p| p.id).collect();
        for id in ids {
            if duties::apply(w, c, Change::Approve { id }).is_ok() {
                approved += 1;
            }
        }
    });
    assert!(seen > 0, "no proposals all season");
    assert!(approved > 0, "nothing approved");
    assert!(c.duties.log.iter().any(|l| l.who == "You"));
}

#[test]
fn a_hands_off_season_runs_and_is_logged() {
    let (pack, mut world, club) = setup(23, 3);
    let mut c = career::new_career(&mut world, club, Seat::club(true, true)).unwrap();
    duties::apply(&mut world, &mut c, Change::Preset { name: "hands_off".into() }).unwrap();
    for d in [Duty::Scouting, Duty::IncomingBids, Duty::Renewals, Duty::Sponsorship, Duty::TicketPrices] {
        duties::apply(&mut world, &mut c, Change::Mode { duty: d, mode: Mode::Quiet }).unwrap();
    }
    season(&mut world, &mut c, &pack, |_, _| {});
    let scouting = c.duties.log.iter().filter(|l| l.duty == Duty::Scouting).count();
    assert!(scouting > 0, "scouts never sent out");
    let quiet = [Duty::Scouting, Duty::Renewals, Duty::Sponsorship, Duty::TicketPrices];
    for p in &c.duties.proposals {
        println!("{:?} {} advice={} over={}", p.duty, p.title, p.advice, p.over_limit);
    }
    // Quiet duties act alone, unless it costs more than they may spend.
    assert!(c.duties.proposals.iter().all(|p| !quiet.contains(&p.duty) || p.over_limit), "quiet duties should not ask");
    let v = duties::view(&world, &c);
    assert!(!v.log.is_empty());
    // Saved and loaded, the duties survive.
    let json = serde_json::to_string(&c).unwrap();
    let back: Career = serde_json::from_str(&json).unwrap();
    assert_eq!(back.duties, c.duties);
}
