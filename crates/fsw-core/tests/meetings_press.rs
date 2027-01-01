//! Meetings that feel like a room (who is being spoken to, who chips in,
//! what happens when patience runs out) and press conferences with a room
//! full of reporters who remember what you said.

use fsw_core::career::agenda::{self, Booking, Kind as Meet, Place, Slot};
use fsw_core::career::{self, Career, Seat, Stop};
use fsw_core::date::Date;
use fsw_core::model::World;
use fsw_core::talk::chat::{self, Approach, Kind, NpcReply};
use fsw_core::talk::press::{self, Said};
use fsw_core::talk::prompt::MAX_TOKENS;
use fsw_core::talk::room::{self, How};
use fsw_core::talk::Who;
use fsw_core::{generate, Pack};

fn setup(seed: u64) -> (Pack, World, Career) {
    let pack = Pack::england();
    let mut world = generate(&pack, seed);
    let club = world.competitions.iter().find(|c| c.tier == Some(2)).unwrap().club_ids[0];
    let c = career::new_career(&mut world, club, Seat::club(false, true)).unwrap();
    (pack, world, c)
}

fn team_meeting(world: &mut World, c: &mut Career) -> u32 {
    agenda::go(world, c, Place::TrainingGround).unwrap();
    let today = c.date;
    let b =
        Booking { kind: Meet::TeamMeeting, date: today, slot: Slot::Morning, invitees: None, urgent: true, auto: false, club: None, minute: None, now: true };
    let id = agenda::book(world, c, b).unwrap();
    agenda::open_meeting(world, c, id).unwrap()
}

fn conv(c: &Career, id: u32) -> chat::Conversation {
    c.talk.conversations.iter().find(|x| x.id == id).unwrap().clone()
}

#[test]
fn the_right_person_answers_in_a_meeting() {
    let (_, mut world, mut c) = setup(41);
    let id = team_meeting(&mut world, &mut c);
    let cv = conv(&c, id);
    let room = cv.room.clone().unwrap();
    assert!(room.members.len() >= 3, "a team meeting has players in it");
    let lead = room.lead;
    // Someone who is not the captain, addressed by name.
    let other = room.members.iter().find(|m| m.who != lead).unwrap().clone();
    let last = match other.who {
        Who::Player(p) => world.player(p).unwrap().person.last_name.clone(),
        _ => unreachable!(),
    };
    let unique = room.members.iter().filter(|m| m.name.contains(&last)).count() == 1;
    if unique {
        let a = room::address(&world, &c, &cv, &format!("{last}, what do you make of our pressing?"), Approach::Other).unwrap();
        assert_eq!(room.members[a.speaker].who, other.who, "named at the start: he answers");
        assert_eq!(a.how, How::Name);
        let a = room::address(&world, &c, &cv, &format!("What do you reckon, {last}?"), Approach::Other).unwrap();
        assert_eq!(room.members[a.speaker].who, other.who, "named at the end: he answers");
        // Talked about, not to: he is referenced, not the speaker by name.
        let a = room::address(&world, &c, &cv, &format!("Lads, {last} was poor on Saturday."), Approach::Other).unwrap();
        assert!(a.referenced.iter().any(|&i| room.members[i].who == other.who), "he is talked about");
        assert_ne!(a.how, How::Name);
    }
    // An @mention said to someone.
    let markup = format!(
        "@[{}]({}) how are the legs?",
        other.name,
        match other.who {
            Who::Player(p) => format!("player:{p}"),
            _ => unreachable!(),
        }
    );
    let a = room::address(&world, &c, &cv, &markup, Approach::Other).unwrap();
    assert_eq!(room.members[a.speaker].who, other.who);

    // The flow: after talking to him, "why?" goes back to him, not the captain.
    let v = chat::apply(&world, &mut c, id, &markup, None, None).unwrap();
    assert_eq!(v.conv.room.as_ref().unwrap().addressed, Some(other.who));
    let cv = conv(&c, id);
    let a = room::address(&world, &c, &cv, "Why do you say that?", Approach::Other).unwrap();
    assert_eq!(cv.room.as_ref().unwrap().members[a.speaker].who, other.who, "a follow-up stays with him");
    assert_eq!(a.how, How::Flow);

    // Pinned in the room list.
    let third = room.members.iter().find(|m| m.who != lead && m.who != other.who).unwrap().who;
    chat::pin(&world, &mut c, id, Some(third)).unwrap();
    let cv = conv(&c, id);
    let a = room::address(&world, &c, &cv, "And what about the set pieces?", Approach::Other).unwrap();
    assert_eq!(cv.room.as_ref().unwrap().members[a.speaker].who, third);
    chat::pin(&world, &mut c, id, None).unwrap();

    // To the whole room, the captain does not always answer.
    let mut voices = std::collections::BTreeSet::new();
    for k in 0..12 {
        let mut cv = conv(&c, id);
        let t0 = cv.turns[0].clone();
        cv.turns.extend((0..k).map(|_| t0.clone()));
        let a = room::address(&world, &c, &cv, "Lads, anyone got anything to say?", Approach::Other).unwrap();
        assert!(a.group);
        voices.insert(cv.room.as_ref().unwrap().members[a.speaker].who);
    }
    assert!(voices.len() >= 2, "different voices speak up for the room");
}

#[test]
fn patience_running_out_is_not_an_instant_walkout() {
    let (_, mut world, mut c) = setup(42);
    let id = team_meeting(&mut world, &mut c);
    let mut wrap_up = false;
    let mut turns = 0;
    while conv(&c, id).open && turns < 60 {
        let v = chat::apply(&world, &mut c, id, "", Some(Approach::Demand), None).unwrap();
        turns += 1;
        if v.conv
            .turns
            .iter()
            .any(|t| t.text.contains("wrap") || t.text.contains("conclude") || t.text.contains("call it there") || t.text.contains("draw a line"))
        {
            wrap_up = true;
        }
        let plan_ok = !v.conv.open || chat::prepare(&world, &c, id, "Again.", Some(Approach::Demand)).is_ok();
        assert!(plan_ok);
    }
    let cv = conv(&c, id);
    assert!(!cv.open, "the room ends it in the end");
    assert!(wrap_up, "someone asks to wrap up before it ends:\n{:#?}", cv.turns.iter().map(|t| &t.text).collect::<Vec<_>>());
    assert!(cv.ended_by_them);
    assert!(cv.room.unwrap().members.iter().any(|m| m.state.is_some()), "people's reactions are shown");
}

#[test]
fn a_phone_call_ends_politely_without_body_language() {
    let (_, world, mut c) = setup(43);
    let staff = world.club_staff(c.club_id).next().unwrap().id;
    let o = chat::Opening { method: fsw_core::talk::comms::Method::Phone, subject: Default::default(), urgent: false, ..Default::default() };
    let id = chat::start_with(&world, &mut c, Kind::Staff { staff }, o).unwrap();
    let mut n = 0;
    while conv(&c, id).open && n < 40 {
        chat::apply(&world, &mut c, id, "", Some(Approach::Criticise), None).unwrap();
        n += 1;
    }
    let cv = conv(&c, id);
    assert!(!cv.open && cv.ended_by_them);
    for t in &cv.turns {
        let note = t.note.clone().unwrap_or_default();
        assert!(!note.contains("glancing") && !note.contains("looks"), "no body language on the phone: {note}");
    }
}

#[test]
fn press_conference_has_a_room_of_reporters() {
    let (pack, mut world, mut c) = setup(44);
    // Play a few weeks so there is something to ask about.
    while c.date < Date::new(2026, 9, 20) {
        match career::advance(&mut world, &mut c, &pack) {
            Stop::MatchDay { .. } => {
                career::play_match(&mut world, &mut c, &pack, false).unwrap();
            }
            _ => break,
        }
    }
    let id = chat::start(&world, &mut c, Kind::Press { fixture: None }).unwrap();
    let cv = conv(&c, id);
    let p = cv.presser.clone().expect("a press room");
    assert!((3..=6).contains(&p.reporters.len()), "{} reporters", p.reporters.len());
    assert!((4..=8).contains(&p.planned));
    let outlets: std::collections::BTreeSet<_> = p.reporters.iter().map(|r| r.outlet_id).collect();
    assert!(outlets.len() >= 2, "more than one outlet");
    assert!(cv.turns.len() >= 2 && cv.turns[1].speaker.is_some(), "the first reporter is named");

    // Answer everything; dodge once to draw a follow-up.
    let mut asked_by = std::collections::BTreeSet::new();
    let mut n = 0;
    let mut tokens = vec![];
    while conv(&c, id).open && n < 20 {
        let a = if n == 0 {
            Approach::Deflect
        } else if n % 3 == 0 {
            Approach::Humour
        } else {
            Approach::Confident
        };
        for level in 0..=2 {
            let plan = chat::prepare_at(&world, &c, id, "", Some(a), level).unwrap();
            assert!(!plan.fallback.is_empty());
            tokens.push(plan.prompt.tokens);
        }
        let v = chat::apply(&world, &mut c, id, "", Some(a), None).unwrap();
        for r in v.conv.presser.iter().flat_map(|p| &p.reporters).filter(|r| r.asked > 0) {
            asked_by.insert(r.id);
        }
        n += 1;
    }
    let cv = conv(&c, id);
    assert!(!cv.open, "the conference ends");
    let p = cv.presser.clone().unwrap();
    assert!(p.asked >= 4, "{} questions", p.asked);
    assert!(asked_by.len() >= 2, "several reporters ask");
    assert!(!p.headlines.is_empty(), "the papers write it up");
    assert!(c.news.items.iter().any(|i| p.headlines.iter().any(|h| i.headline.ends_with(&h.text))), "headlines reach the news");
    let max = *tokens.iter().max().unwrap();
    assert!(max <= MAX_TOKENS() + 300, "press prompts stay compact: {max}");

    // A model's reaction and question are used.
    let id2 = chat::start(&world, &mut c, Kind::Press { fixture: None }).unwrap();
    let ai = NpcReply { reply: "Bold, as ever.".into(), question: Some("So which of your strikers starts on Saturday, then?".into()), ..NpcReply::default() };
    let v = chat::apply(&world, &mut c, id2, "We'll win the league.", None, Some(ai)).unwrap();
    assert!(v.conv.turns.iter().any(|t| t.text == "Bold, as ever." && t.by_ai));
    if v.conv.open {
        // A follow-up comes at once, and the next reporter when the press officer points.
        let v = press::call_on(&world, &mut c, id2, None).unwrap_or(v);
        assert!(v.conv.turns.last().unwrap().text.contains("strikers"));
    }
}

#[test]
fn reporters_remember_and_catch_contradictions() {
    let (_, world, mut c) = setup(45);
    let me = c.date;
    c.talk.press.said.push(Said {
        date: me.add_days(-30),
        journalist: world.journalists[0].id,
        outlet: "The Old Paper".into(),
        key: "ambition".into(),
        stance: 1,
        text: "We are going up this season, no doubt".into(),
    });
    let id = chat::start(&world, &mut c, Kind::Press { fixture: None }).unwrap();
    // Find an ambition question by answering until one comes up, then
    // play it down.
    let mut caught = false;
    let mut n = 0;
    while conv(&c, id).open && n < 12 {
        let cv = conv(&c, id);
        let cv = press::call_on(&world, &mut c, id, None).map_or(cv, |v| v.conv);
        let q = cv.presser.as_ref().and_then(|p| p.current.clone());
        let text = match q.map(|q| q.angle) {
            Some(press::Angle::Table | press::Angle::Result | press::Angle::Fixture | press::Angle::Rivalry | press::Angle::Callback) => {
                "Honestly, we just want to stay up. Survival is the aim."
            }
            _ => "We keep working.",
        };
        let v = chat::apply(&world, &mut c, id, text, None, None).unwrap();
        if v.conv.turns.iter().any(|t| t.text.contains("Which is it")) {
            caught = true;
        }
        n += 1;
    }
    assert!(caught, "an old quote is read back: {:#?}", conv(&c, id).turns.iter().map(|t| t.text.clone()).collect::<Vec<_>>());
    assert!(c.talk.press.said.iter().any(|s| s.stance == -1 && s.key == "ambition"), "the new line is remembered too");
}
