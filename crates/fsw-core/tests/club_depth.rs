//! Club depth: match conditions and referees, match preparation, finances
//! (TV money, prizes, loans), club vision, contracts (agents, bonuses,
//! clauses, image rights) and the season's awards and review.

use fsw_core::career::extra::{awards, conditions, contracts};
use fsw_core::career::{self, pages, Career, Seat, Stop};
use fsw_core::matchsim::{MatchConditions, RefereeStyle, NEUTRAL_PITCH};
use fsw_core::model::World;
use fsw_core::{generate, Pack};
use serde_json::{json, Value};

fn setup(seed: u64, tier: u8, seat: Seat) -> (Pack, World, Career) {
    let pack = Pack::england();
    let mut world = generate(&pack, seed);
    let club = world.clubs.iter().filter(|c| c.tier == tier).max_by_key(|c| c.reputation).unwrap().id;
    let c = career::new_career(&mut world, club, seat).unwrap();
    (pack, world, c)
}

/// Advances to the career club's next competitive match day, playing any
/// pre-season friendlies on the way.
fn to_match(world: &mut World, c: &mut Career, pack: &Pack) -> u32 {
    for _ in 0..400 {
        match career::advance(world, c, pack) {
            Stop::MatchDay { fixture_id } => {
                if c.fixture(fixture_id).is_some_and(|f| f.kind != career::FixtureKind::Friendly) {
                    return fixture_id;
                }
                career::play_match(world, c, pack, false).unwrap();
            }
            Stop::SeasonEnd { .. } => panic!("season ended before a match"),
            Stop::Sacked => panic!("sacked"),
            Stop::Week { .. } => {}
            Stop::IntlMatchDay { .. } => {}
        }
    }
    panic!("no match day");
}

const NEW_PAGES: &[&str] = &["prep", "referees", "finances", "vision", "contracts", "awards"];

fn all_pages_render(world: &World, c: &Career) {
    for key in NEW_PAGES {
        let p = pages::view(world, c, key, &Value::Null).unwrap_or_else(|e| panic!("{key}: {e}"));
        assert!(!p.tabs.is_empty(), "{key} has no tabs");
        assert!(p.tabs.iter().all(|t| !t.blocks.is_empty()), "{key} has an empty tab");
    }
    let listed: Vec<String> = pages::list(world, c).into_iter().map(|p| p.key.to_string()).collect();
    for key in NEW_PAGES {
        assert!(listed.iter().any(|k| k == key), "{key} is not on the menu");
    }
}

#[test]
fn old_saves_and_old_match_conditions_load() {
    let (_, _world, c) = setup(5, 2, Seat::club(false, true));
    let mut v = serde_json::to_value(&c).unwrap();
    let extra = v.get_mut("extra").and_then(|e| e.as_object_mut()).unwrap();
    for k in ["prep", "referees", "vision", "finance", "contracts", "awards"] {
        extra.remove(k);
    }
    let back: Career = serde_json::from_value(v).unwrap();
    assert!(back.extra.awards.reviews.is_empty());
    assert!(back.extra.prep.assistant, "the assistant plans open days by default");

    // A MatchConditions saved before referees and pitches existed.
    let old = json!({
        "pitch_length": 105.0, "pitch_width": 68.0, "weather": "rain", "home_advantage": true,
        "referee_strictness": 50, "knockout": false, "seed": 7
    });
    let back: MatchConditions = serde_json::from_value(old).unwrap();
    assert_eq!(back.referee, RefereeStyle::default());
    assert_eq!(back.pitch, NEUTRAL_PITCH);
    assert_eq!(back.temperature, 14);
}

#[test]
fn forecast_on_match_day_is_what_happens() {
    let (pack, mut world, mut c) = setup(9, 2, Seat::club(false, true));
    all_pages_render(&world, &c);
    let id = to_match(&mut world, &mut c, &pack);
    let f = c.fixture(id).cloned().unwrap();
    let fc = conditions::forecast(&world, &c, &f);
    assert!(fc.referee_named && fc.confidence == 100);
    assert!(!fc.conditions.referee_name.is_empty());
    let played = career::play_match(&mut world, &mut c, &pack, false).unwrap();
    let got = played.conditions.expect("the match keeps its conditions");
    assert_eq!(got.weather, fc.conditions.weather);
    assert_eq!(got.pitch, fc.conditions.pitch);
    assert_eq!(got.referee, fc.conditions.referee);
    assert!((5..=100).contains(&got.pitch));
    // The referee's match is on his record.
    assert!(c.extra.referees.mine.iter().any(|m| m.fixture == id), "the referee's match is logged");
    all_pages_render(&world, &c);
}

#[test]
fn preparation_is_planned_and_played() {
    let (pack, mut world, mut c) = setup(13, 2, Seat::club(false, true));
    // Get past the first match so the next one is a few days away.
    to_match(&mut world, &mut c, &pack);
    career::play_match(&mut world, &mut c, &pack, false).unwrap();
    let page = pages::view(&world, &c, "prep", &Value::Null).unwrap();
    assert!(page.tabs.iter().any(|t| t.key == "plan"));
    let msg = pages::run(&mut world, &mut c, &pack, "prep", "auto", &Value::Null).unwrap();
    assert!(!msg.is_empty());
    assert!(!c.extra.prep.days.is_empty(), "a plan for the days before the match");
    let id = to_match(&mut world, &mut c, &pack);
    career::play_match(&mut world, &mut c, &pack, false).unwrap();
    let past = c.extra.prep.past.last().expect("the week's work is kept");
    assert_eq!(past.fixture, id);
    assert!(!past.sessions.is_empty());
    assert!(!past.result.is_empty());
}

#[test]
fn the_owner_borrows_and_repays() {
    let (pack, mut world, mut c) = setup(17, 2, Seat::club(true, false));
    let offers = fsw_core::career::extra::finance::offers(&world, &c, c.club_id);
    let rating = fsw_core::career::extra::finance::rating(&world, &c, c.club_id);
    let f = &world.club(c.club_id).unwrap().finances;
    assert!(!offers.is_empty(), "a sound club is offered loans: rating {rating:?}, balance {}, debt {}", f.balance, f.total_debt());
    let (lender, most, _) = offers[0];
    let club = c.club_id;
    let before = world.club(club).unwrap().finances.balance;
    let loans = world.club(club).unwrap().finances.loans.len();
    pages::run(&mut world, &mut c, &pack, "finances", "borrow", &json!({"lender": lender, "amount": most / 2, "years": 3})).unwrap();
    assert_eq!(world.club(club).unwrap().finances.balance, before + most / 2);
    assert_eq!(world.club(club).unwrap().finances.loans.len(), loans + 1);
    // Too much is refused.
    assert!(pages::run(&mut world, &mut c, &pack, "finances", "borrow", &json!({"lender": lender, "amount": most * 10, "years": 3})).is_err());
    pages::run(&mut world, &mut c, &pack, "finances", "repay", &json!({"loan": loans})).unwrap();
    assert_eq!(world.club(club).unwrap().finances.loans.len(), loans);
    assert!(world.club(club).unwrap().finances.balance < before, "the early-repayment fee is paid");

    // A manager cannot borrow.
    let (pack, mut world, mut c) = setup(17, 2, Seat::club(false, true));
    assert!(pages::run(&mut world, &mut c, &pack, "finances", "borrow", &json!({"lender": lender, "amount": 1, "years": 3})).is_err());
}

#[test]
fn contract_talks_carry_agent_fees_bonuses_and_clauses() {
    let (_, world, mut c) = setup(21, 1, Seat::club(false, true));
    // The best-known player in the squad has image value.
    let star = world.squad(c.club_id).max_by_key(|p| p.reputation.current).unwrap();
    assert!(contracts::image_weekly(&world, star) > 0.0);
    // Talk to every squad player until one has an agent.
    let ids: Vec<_> = world.squad(c.club_id).map(|p| p.id).collect();
    let mut checked = 0;
    for id in ids {
        let Ok(n) = fsw_core::talk::negotiate::open(&world, &mut c, id, None) else { continue };
        let neg = c.talk.negotiations.iter().find(|x| x.id == n).unwrap().clone();
        let view = fsw_core::talk::negotiate::view(&world, &c, &neg);
        assert!(view.ask_cost > 0);
        assert!(view.ask_cost >= neg.ask.wage_weekly * 52, "the cost covers at least a year's wages");
        if view.has_agent {
            assert!(neg.ask.agent_fee > 0, "an agent wants a fee");
            assert!(neg.draft.agent_fee <= neg.ask.agent_fee);
            checked += 1;
        }
        if checked >= 2 {
            break;
        }
    }
    assert!(checked > 0, "nobody in a top squad has an agent");
    let p = pages::view(&world, &c, "contracts", &Value::Null).unwrap();
    assert!(p.tabs.iter().any(|t| t.key == "talks"));
}

#[test]
fn a_season_ends_with_awards_and_a_review() {
    let (pack, mut world, mut c) = setup(31, 3, Seat::club(true, false));
    let year = c.season.year;
    let mut stops = 0;
    let mut checked_midseason = false;
    loop {
        stops += 1;
        assert!(stops < 600, "season never ended");
        match career::advance(&mut world, &mut c, &pack) {
            Stop::MatchDay { .. } => {
                career::play_match(&mut world, &mut c, &pack, false).unwrap();
            }
            Stop::SeasonEnd { .. } => break,
            Stop::Sacked => panic!("owner cannot be sacked"),
            Stop::Week { .. } => {}
            Stop::IntlMatchDay { .. } => {}
        }
        if !checked_midseason && c.date.month == 1 {
            checked_midseason = true;
            all_pages_render(&world, &c);
            let race = pages::view(&world, &c, "awards", &Value::Null).unwrap();
            assert!(race.tabs.iter().any(|t| t.key == "race"));
        }
    }
    let r = c.extra.awards.reviews.last().expect("a season review");
    assert_eq!(r.year, year);
    assert!(r.position >= 1 && r.position <= r.size);
    assert_eq!(u32::from(r.won + r.drawn + r.lost), u32::from(r.played));
    assert!(!r.story.is_empty() && !r.headline.is_empty());
    assert_eq!(r.team.len(), 11, "a full team of the season");
    let pots = r.awards.iter().find(|a| a.title == "Player of the season").expect("player of the season");
    assert!(!pots.shortlist.is_empty() && pots.shortlist.len() <= awards::SHORTLIST());
    assert!(r.awards.iter().any(|a| a.title == "Manager of the season"));
    // The same winners in the history book.
    let w = pots.winner().unwrap().player.unwrap();
    assert!(c
        .chronicle
        .awards
        .iter()
        .any(|a| a.year == year && a.competition_id == r.competition && a.kind == fsw_core::model::AwardKind::PlayerOfSeason && a.person.id == w));
    let tots: Vec<_> = c
        .chronicle
        .awards
        .iter()
        .filter(|a| a.year == year && a.competition_id == r.competition && a.kind == fsw_core::model::AwardKind::TeamOfSeason)
        .map(|a| a.person.id)
        .collect();
    let mut mine: Vec<_> = r.team.iter().map(|p| p.player).collect();
    let mut theirs = tots.clone();
    mine.sort_unstable();
    theirs.sort_unstable();
    assert_eq!(mine, theirs, "one team of the season everywhere");
    // One review message, and no separate team-of-the-season message.
    assert_eq!(c.inbox.iter().filter(|m| m.subject.contains("in review")).count(), 1);
    assert!(c.inbox.iter().all(|m| m.subject != "Team of the season"));
    // Money: TV and prizes were paid and kept.
    let money = c.extra.finance.past.last().or(Some(&c.extra.finance.mine)).unwrap();
    assert!(money.tv_equal > 0);
    all_pages_render(&world, &c);
    let past = pages::view(&world, &c, "awards", &json!({"year": year})).unwrap();
    assert!(past.tabs.iter().any(|t| t.key == "team"));
}
