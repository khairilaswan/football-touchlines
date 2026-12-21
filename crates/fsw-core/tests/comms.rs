//! Communication methods, locations, @mentions, contextual actions and
//! contract negotiation.

use fsw_core::career::{self, agenda, Career, Seat, Stop};
use fsw_core::date::Date;
use fsw_core::model::{StaffRole, World};
use fsw_core::talk::actions::{self, Action};
use fsw_core::talk::chat::{self, Approach, Kind, Opening};
use fsw_core::talk::comms::{self, Message, Method, Subject, Tone};
use fsw_core::talk::mentions::{self, MentionKind};
use fsw_core::talk::negotiate::{self, Status};
use fsw_core::talk::prompt::MAX_TOKENS;
use fsw_core::talk::{relations, Who};
use fsw_core::{generate, Pack};

fn start(seed: u64) -> (Pack, World, Career) {
    let pack = Pack::england();
    let mut world = generate(&pack, seed);
    let club = world.clubs.iter().filter(|c| c.tier == 2).max_by_key(|c| c.reputation).unwrap().id;
    let c = career::new_career(&mut world, club, Seat::club(true, true)).unwrap();
    (pack, world, c)
}

fn play_until(world: &mut World, c: &mut Career, pack: &Pack, until: Date) {
    while c.date < until {
        match career::advance(world, c, pack) {
            Stop::MatchDay { .. } => {
                if c.date >= until {
                    break;
                }
                career::play_match(world, c, pack, false).unwrap();
            }
            Stop::SeasonEnd { .. } | Stop::Sacked => break,
            Stop::Week { .. } => {}
            Stop::IntlMatchDay { .. } => {}
        }
    }
}

fn senior(world: &World, c: &Career) -> u32 {
    world.squad(c.club_id).filter(|p| p.loan.is_none() && p.agent_id.is_some()).max_by_key(|p| p.ability).unwrap().id
}

#[test]
fn chat_directory_includes_away_players_club_aliases_and_duplicate_names() {
    let (_, mut world, c) = start(5);
    let local = senior(&world, &c);
    let remote = world.players.iter().find(|p| p.club_id.is_some_and(|id| id != c.club_id)).unwrap().id;
    let mut person = serde_json::to_value(&world.player(local).unwrap().person).unwrap();
    person.as_object_mut().unwrap().remove("aliases");
    let mut person: fsw_core::model::Person = serde_json::from_value(person).unwrap();
    assert!(person.aliases.is_empty(), "old saves have no aliases");
    person.aliases.push("The Rocket".into());
    for player in world.players.iter_mut().filter(|p| [local, remote].contains(&p.id)) {
        player.person = person.clone();
    }

    let names = mentions::names(&world, &c);
    let players: Vec<_> = names.iter().filter(|n| n.kind == MentionKind::Player && n.name == person.full_name()).collect();
    assert!(players.iter().any(|n| n.id == local && n.local));
    assert!(players.iter().any(|n| n.id == remote && !n.local && n.aliases.contains(&"The Rocket".into())));
    assert!(players.iter().all(|n| n.aliases.contains(&person.last_name)));
    assert!(names.iter().any(|n| n.kind == MentionKind::Staff && n.local));
    assert!(names.iter().any(|n| n.kind == MentionKind::Journalist));

    let club = world.clubs.iter().find(|x| x.id != c.club_id).unwrap();
    let club_name = names.iter().find(|n| n.kind == MentionKind::Club && n.id == club.id).unwrap();
    assert!(club_name.aliases.contains(&club.short_name));
    assert!(club_name.aliases.contains(&club.nickname));
    assert_eq!(club_name.code.as_deref(), Some(club.code.as_str()));
}

#[test]
fn place_and_method_change_how_well_a_talk_lands() {
    let (_, world, mut c) = start(5);
    let p = senior(&world, &c);
    let who = Who::Player(p);
    agenda::go(&world, &mut c, agenda::Place::TrainingGround).unwrap();
    let ground = comms::fit(&world, &c, who, Method::FaceToFace, Subject::Tactics);
    let phone = comms::fit(&world, &c, who, Method::Phone, Subject::Tactics);
    assert!(ground.factor > phone.factor, "tactics: training ground {} v phone {}", ground.factor, phone.factor);
    let wishes_phone = comms::fit(&world, &c, who, Method::Phone, Subject::Celebration);
    assert!(wishes_phone.factor > phone.factor);
    assert_eq!(phone.grade, "poor");
    // Away from the club, no face-to-face talk.
    agenda::go(&world, &mut c, agenda::Place::Home).unwrap();
    let err = chat::start_with(&world, &mut c, Kind::Player { player: p }, Opening { method: Method::FaceToFace, subject: Subject::General, urgent: false, ..Default::default() });
    assert!(err.is_err());
    // The phone still works.
    let id =
        chat::start_with(&world, &mut c, Kind::Player { player: p }, Opening { method: Method::Phone, subject: Subject::Celebration, urgent: true, ..Default::default() }).unwrap();
    let conv = c.talk.conversations.iter().find(|x| x.id == id).unwrap();
    assert!(conv.open);
    assert!(conv.turns[0].text.starts_with("Hello?"));
}

#[test]
fn people_refuse_and_a_false_urgent_costs_trust() {
    let (_, world, mut c) = start(7);
    let p = senior(&world, &c);
    let who = Who::Player(p);
    // Wear him out with talks until he refuses.
    let mut refused = None;
    for _ in 0..12 {
        let id =
            chat::start_with(&world, &mut c, Kind::Player { player: p }, Opening { method: Method::Phone, subject: Subject::General, urgent: false, ..Default::default() }).unwrap();
        let conv = c.talk.conversations.iter().find(|x| x.id == id).unwrap().clone();
        if conv.refused.is_some() {
            refused = Some(conv);
            break;
        }
        chat::finish(&world, &mut c, id).unwrap();
    }
    let refused = refused.expect("someone called a dozen times in a day should refuse");
    assert!(!refused.open);
    // Insisting works, but a general chat was not urgent.
    let before = relations::get(&world, &c, who, Who::User).trust;
    let id = chat::start_with(&world, &mut c, Kind::Player { player: p }, Opening { method: Method::Phone, subject: Subject::General, urgent: true, ..Default::default() }).unwrap();
    let conv = c.talk.conversations.iter().find(|x| x.id == id).unwrap();
    assert!(conv.open && conv.refused.is_none());
    assert!(conv.log.iter().any(|l| l.text.contains("did not think that was urgent")));
    assert!(relations::get(&world, &c, who, Who::User).trust < before);
}

#[test]
fn npcs_end_long_conversations() {
    let (_, world, mut c) = start(9);
    let p = senior(&world, &c);
    agenda::go(&world, &mut c, agenda::Place::TrainingGround).unwrap();
    let id = chat::start_with(&world, &mut c, Kind::Player { player: p }, Opening { method: Method::Phone, subject: Subject::Tactics, urgent: true, ..Default::default() }).unwrap();
    let max = c.talk.conversations.iter().find(|x| x.id == id).unwrap().patience_max;
    let mut ended = false;
    for _ in 0..20 {
        let v = chat::apply(&world, &mut c, id, "so anyway", None, None).unwrap();
        if !v.conv.open {
            assert!(v.conv.ended_by_them);
            ended = true;
            break;
        }
    }
    assert!(ended, "patience {max} never ran out");
}

#[test]
fn mentions_search_and_drive_staff_talks() {
    let (_, world, mut c) = start(11);
    let p = senior(&world, &c);
    let pl = world.player(p).unwrap();
    let first = pl.person.last_name.clone();
    let hits = mentions::search(&world, &c, &first, &[], 20);
    assert!(hits.iter().any(|m| m.kind == MentionKind::Player && m.id == p), "search for {first}");
    let quick = mentions::search(&world, &c, "", &[], 30);
    assert!(quick.iter().all(|m| m.kind != MentionKind::Nation));
    let nations = mentions::search(&world, &c, "eng", &[MentionKind::Nation], 5);
    assert!(nations.iter().any(|m| m.code.is_some()));
    let other = world.clubs.iter().find(|x| x.id != c.club_id).unwrap();
    let clubs = mentions::search(&world, &c, &other.name, &[MentionKind::Club], 5);
    assert_eq!(clubs[0].id, other.id);

    // Markup round trip.
    let m = &hits.iter().find(|m| m.id == p).unwrap();
    let text = format!("how is {} doing in training lately?", m.markup());
    assert_eq!(mentions::parse(&world, &c, &text).len(), 1);
    assert!(mentions::plain(&text).contains(&pl.person.full_name()));
    assert!(!mentions::plain(&text).contains("@["));

    // A coach reports on the mentioned player.
    agenda::go(&world, &mut c, agenda::Place::TrainingGround).unwrap();
    let coach = world.club_staff(c.club_id).find(|s| matches!(s.role, StaffRole::Coach | StaffRole::AssistantManager)).unwrap().id;
    let id = chat::start(&world, &mut c, Kind::Staff { staff: coach }).unwrap();
    let plan = chat::prepare(&world, &c, id, &text, None).unwrap();
    assert_eq!(plan.approach, Approach::AskReport);
    assert!(plan.prompt.tokens <= MAX_TOKENS());
    assert!(plan.prompt.system.contains("Mentioned:"));
    let v = chat::apply(&world, &mut c, id, &text, None, None).unwrap();
    let reply = &v.conv.turns.last().unwrap().text;
    assert!(!reply.contains("Who do you want"), "coach reply: {reply}");

    // A scout is sent to watch a player at another club.
    let scout = world.club_staff(c.club_id).find(|s| s.role == StaffRole::Scout).unwrap().id;
    let target = world.players.iter().find(|x| x.club_id == Some(other.id)).unwrap();
    let tm = mentions::of_who(&world, &c, Who::Player(target.id)).unwrap();
    let sid = chat::start(&world, &mut c, Kind::Staff { staff: scout }).unwrap();
    let ask = format!("can you scout {} from {} for me?", tm.markup(), clubs[0].markup());
    let v = chat::apply(&world, &mut c, sid, &ask, None, None).unwrap();
    assert!(v.conv.log.iter().any(|l| l.text.starts_with("Scouting")), "{:?}", v.conv.log);
    assert!(c.market.scouting.iter().any(|r| r.player_id == target.id));
    // The club can be watched from the actions.
    assert!(v.actions.iter().any(|a| matches!(a.action, Action::ScoutClub { .. })));
}

#[test]
fn contract_talks_with_drafts_counters_and_a_later_decision() {
    let (_, world, mut c) = start(13);
    let mut world = world;
    let p = senior(&world, &c);
    let id = chat::start(&world, &mut c, Kind::Agent { player: p }).unwrap();
    let v = chat::view(&world, &c, c.talk.conversations.iter().find(|x| x.id == id).unwrap());
    assert!(v.actions.iter().any(|a| a.action == Action::Negotiate && a.enabled));
    let done = actions::perform(&world, &mut c, id, Action::Negotiate).unwrap();
    let nid = done.negotiation.unwrap();
    let n = c.talk.negotiations.iter().find(|n| n.id == nid).unwrap().clone();
    assert_eq!(n.status, Status::Draft);
    assert_eq!(n.conv, Some(id));

    // A draft is saved without sending.
    let mut draft = n.draft.clone();
    draft.wage_weekly = n.ask.wage_weekly * 3 / 4;
    draft.appearance_fee = 500;
    negotiate::save_draft(&mut c, nid, draft.clone()).unwrap();
    assert!(c.talk.negotiations.iter().find(|n| n.id == nid).unwrap().rounds.is_empty());

    // A low offer brings a counteroffer with a deadline.
    let out = negotiate::send(&world, &mut c, nid, draft.clone()).unwrap();
    assert_eq!(out.status, Status::Countered, "{}", out.message);
    let n = c.talk.negotiations.iter().find(|n| n.id == nid).unwrap().clone();
    assert!(n.deadline > c.date);
    assert!(n.ask.wage_weekly > draft.wage_weekly);
    // The counter keeps the club's structure (the appearance fee).
    assert_eq!(n.ask.appearance_fee, 500);

    // Decide later: a day passes, then sign the counteroffer.
    c.date = c.date.add_days(1);
    negotiate::daily(&world, &mut c);
    assert_eq!(c.talk.negotiations.iter().find(|n| n.id == nid).unwrap().status, Status::Countered);
    let out = negotiate::sign(&mut world, &mut c, nid).unwrap();
    assert_eq!(out.status, Status::Signed, "{}", out.message);
    let contract = world.player(p).unwrap().contract.clone().unwrap();
    assert_eq!(contract.wage_weekly, n.ask.wage_weekly);
    assert_eq!(contract.terms.appearance_bonus, 500);
    assert_eq!(contract.terms.started, Some(c.date));
}

#[test]
fn a_missed_deadline_lets_the_talks_lapse() {
    let (_, world, mut c) = start(17);
    let p = senior(&world, &c);
    let nid = negotiate::open(&world, &mut c, p, None).unwrap();
    let n = c.talk.negotiations.iter().find(|n| n.id == nid).unwrap().clone();
    let mut low = n.draft.clone();
    low.wage_weekly = n.ask.wage_weekly * 4 / 5;
    let out = negotiate::send(&world, &mut c, nid, low).unwrap();
    assert_eq!(out.status, Status::Countered, "{}", out.message);
    let deadline = c.talk.negotiations.iter().find(|n| n.id == nid).unwrap().deadline;
    c.date = deadline.add_days(1);
    negotiate::daily(&world, &mut c);
    assert_eq!(c.talk.negotiations.iter().find(|n| n.id == nid).unwrap().status, Status::Expired);
    assert!(c.inbox.iter().any(|m| m.subject == "Contract talks lapsed"));
}

#[test]
fn leave_takes_a_player_out_of_the_side_and_promises_are_tracked() {
    let (_, world, mut c) = start(19);
    let p = senior(&world, &c);
    agenda::go(&world, &mut c, agenda::Place::TrainingGround).unwrap();
    let id =
        chat::start_with(&world, &mut c, Kind::Player { player: p }, Opening { method: Method::FaceToFace, subject: Subject::Leave, urgent: true, ..Default::default() }).unwrap();
    let done = actions::perform(&world, &mut c, id, Action::GrantLeave { days: 5 }).unwrap();
    assert!(done.conversation.conv.log.iter().any(|l| l.text.starts_with("Time off")));
    assert!(comms::on_leave(&c, p));
    assert!(!career::sheets::available(&c, p));
    let done = actions::perform(&world, &mut c, id, Action::PromiseNoSale).unwrap();
    assert!(done.conversation.conv.log.iter().any(|l| l.kind == chat::LogKind::Promise));
    assert!(c.talk.comms.commitments.iter().any(|x| x.text.starts_with("Not to sell") && x.status == comms::CommitStatus::Open));
    c.date = c.date.add_days(6);
    comms::daily(&world, &mut c);
    assert!(!comms::on_leave(&c, p));
}

#[test]
fn public_messages_are_seen_by_everyone() {
    let (_, world, mut c) = start(23);
    let p = senior(&world, &c);
    let before = c.talk.mood(p);
    let sent = comms::send(
        &world,
        &mut c,
        Message { to: Who::Player(p), method: Method::SocialMedia, subject: Subject::Celebration, tone: Tone::Wishes, text: String::new(), via: None },
    )
    .unwrap();
    assert!(sent.post.is_some());
    assert!(c.talk.mood(p) > before);
    assert!(c.talk.facts.iter().any(|f| f.scope == fsw_core::talk::Scope::Public && f.text.contains("posted about")));
    // Through someone else.
    let via = comms::go_betweens(&world, &c, Who::Player(p));
    assert!(!via.is_empty());
    let sent = comms::send(
        &world,
        &mut c,
        Message {
            to: Who::Player(p),
            method: Method::Intermediary,
            subject: Subject::Performance,
            tone: Tone::Encourage,
            text: String::new(),
            via: Some(via[0].0),
        },
    )
    .unwrap();
    assert!(sent.post.is_none());
    assert!(sent.fit.factor < 1.0);
}

#[test]
fn npcs_ask_for_a_word_and_new_talks_stay_under_budget() {
    let (pack, mut world, mut c) = start(29);
    // One unhappy player, so the test does not hang on how the season goes.
    let sulker = world.squad(c.club_id).find(|p| p.squad == fsw_core::model::SquadRole::Senior).unwrap().id;
    c.talk.shift_mood(sulker, -90);
    play_until(&mut world, &mut c, &pack, Date::new(2026, 12, 20));
    // Over half a season someone wanted a word.
    assert!(!c.talk.comms.requests.is_empty(), "no NPC asked to talk in half a season");
    for kind in [Kind::Team, Kind::Staff { staff: world.club_staff(c.club_id).next().unwrap().id }] {
        let id = chat::start(&world, &mut c, kind).unwrap();
        for a in chat::approaches(kind) {
            let conv = c.talk.conversations.iter().find(|x| x.id == id).unwrap();
            if !conv.open {
                break;
            }
            let plan = chat::prepare(&world, &c, id, "", Some(a)).unwrap();
            assert!(plan.prompt.tokens <= MAX_TOKENS(), "{}", plan.prompt.system);
            assert!(!plan.fallback.is_empty(), "{a:?}");
            chat::apply(&world, &mut c, id, "", Some(a), None).unwrap();
        }
    }
}

#[test]
fn own_club_people_know_the_next_match_and_the_ground() {
    use fsw_core::talk::facts::Topic;
    use fsw_core::talk::prompt;
    let (pack, mut world, mut c) = start(5);
    let next = c.next_fixture().unwrap().clone();
    let opponent = if next.home == c.club_id { next.away } else { next.home };
    let opp_name = world.club(opponent).unwrap().name.clone();
    let stadium = world.stadium(world.club(c.club_id).unwrap().stadium_id).unwrap().name.clone();
    // A few days before the match the fixture is public.
    play_until(&mut world, &mut c, &pack, next.date.add_days(-3));
    assert!(c.talk.facts.iter().any(|f| f.topic == Topic::Fixture && f.text.contains(&opp_name)), "the fixture is public knowledge");
    let staff = world.club_staff(c.club_id).next().unwrap().id;
    let id = chat::start(&world, &mut c, Kind::Staff { staff }).unwrap();
    let conv = c.talk.conversations.iter().find(|x| x.id == id).unwrap();
    let (own, _) = prompt::build(&world, &c, conv, "Who is our next opponent?", "");
    assert!(own.system.contains(&opp_name), "own-club staff name the opponent");
    assert!(own.system.contains(&stadium), "own-club staff name the ground");
    assert!(own.system.contains("Best players here"), "own-club staff know their squad");
    // A journalist gets the public facts only, not our club's internal lines.
    let oid = chat::start(&world, &mut c, Kind::Press { fixture: None }).unwrap();
    let oconv = c.talk.conversations.iter().find(|x| x.id == oid).unwrap();
    let (other, _) = prompt::build(&world, &c, oconv, "hi", "");
    assert!(!other.system.contains("Best players here"), "outsiders do not get our club's internal lines");
    assert!(other.system.contains(&opp_name), "the fixture is public, so outsiders can know it too");
}
