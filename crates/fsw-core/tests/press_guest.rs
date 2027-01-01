//! Somebody from the club beside the manager at a press conference.

use fsw_core::career::{self, Career, Seat};
use fsw_core::model::{Id, Personality, SquadRole, StaffRole, World};
use fsw_core::talk::chat::{self, Conversation, Kind, NpcReply};
use fsw_core::talk::press::{Angle, Presser, Question};
use fsw_core::talk::press_guest::{self as guest, Ask, Take};
use fsw_core::talk::{relations, Who};
use fsw_core::{generate, Pack};

fn game(seed: u64) -> (World, Career) {
    game_in(&Pack::england(), seed)
}
fn game_in(pack: &Pack, seed: u64) -> (World, Career) {
    let mut world = generate(pack, seed);
    let club = world.competitions.iter().find(|c| c.tier == Some(2)).unwrap().club_ids[0];
    let c = career::new_career(&mut world, club, Seat::club(false, true)).unwrap();
    (world, c)
}
fn conference(seed: u64) -> (World, Career, u32) {
    let (world, mut c) = game(seed);
    let id = chat::start(&world, &mut c, Kind::Press { fixture: None }).unwrap();
    (world, c, id)
}
fn conv(c: &Career, id: u32) -> &Conversation {
    c.talk.conversations.iter().find(|x| x.id == id).unwrap()
}
fn presser(c: &Career, id: u32) -> Presser {
    conv(c, id).presser.clone().unwrap()
}
fn floor<'a>(c: &'a mut Career, id: u32) -> &'a mut Presser {
    c.talk.conversations.iter_mut().find(|x| x.id == id).unwrap().presser.as_mut().unwrap()
}
fn senior(world: &World, c: &Career) -> Id {
    world.squad(c.club_id).filter(|p| p.squad == SquadRole::Senior).max_by_key(|p| (p.ability, p.id)).unwrap().id
}
/// Somebody with these traits and everything else average.
fn character(world: &mut World, id: Id, f: impl Fn(&mut Personality)) {
    let p = world.players.iter_mut().find(|p| p.id == id).unwrap();
    let mut x = Personality::default();
    f(&mut x);
    p.hidden.personality = x;
}
/// Puts a question on the floor.
fn asked(c: &mut Career, id: u32, angle: Angle, about: Option<Who>, to_guest: bool) {
    let p = floor(c, id);
    p.hands.clear();
    let by = p.current.as_ref().map(|q| q.by).unwrap_or(0);
    p.current = Some(Question { about, to_guest, ..Question::new(by, angle, "And what do you make of that?".into()) });
}
fn answer(world: &World, c: &mut Career, id: u32) {
    let ai = NpcReply {
        reply: "Right.".into(),
        question: Some("And how is the squad looking?".into()),
        changes: Some(serde_json::json!({"read_as": "calm", "follow_up": false})),
        ..NpcReply::default()
    };
    chat::apply_led(world, c, id, "We keep working.", None, Some(ai), true).unwrap();
}

#[test]
fn alone_by_default_and_anybody_may_come() {
    let (world, mut c, id) = conference(70);
    let p = presser(&c, id);
    assert!(p.guest.is_none() && p.seating, "nobody sits there until somebody is asked");
    let list = guest::invitations(&world, &c, id).unwrap();
    let squad = world.squad(c.club_id).count();
    assert!(list.people.len() >= squad, "{} people for a squad of {squad}", list.people.len());
    assert!(list.people.iter().any(|i| matches!(i.who, Who::Staff(_))));
    assert!(list.people[0].why.is_some(), "somebody is recommended first");
    assert!(list.people.iter().filter(|i| i.why.is_some()).count() <= 3);
    let mut seen: Vec<Who> = list.people.iter().map(|i| i.who).collect();
    seen.sort_by_key(|w| w.key());
    seen.dedup();
    assert_eq!(seen.len(), list.people.len(), "nobody is listed twice");

    guest::sit_down(&world, &mut c, id, None).unwrap();
    let p = presser(&c, id);
    assert!(p.guest.is_none() && !p.seating);
    let late = guest::sit_down(&world, &mut c, id, Some(list.people[0].who));
    assert!(late.is_err(), "nobody joins once it has started");
}

#[test]
fn a_guest_gets_questions_and_a_small_lift() {
    let (world, mut c, id) = conference(71);
    let who = senior(&world, &c);
    let before = (presser(&c, id), c.talk.mood(who), relations::get(&world, &c, Who::Player(who), Who::User).trust);
    guest::sit_down(&world, &mut c, id, Some(Who::Player(who))).unwrap();
    let p = presser(&c, id);
    let g = p.guest.clone().unwrap();
    assert_eq!(g.who, Who::Player(who));
    let mine = p.queue.iter().chain(&p.current).filter(|q| q.to_guest).count();
    assert!((1..=2).contains(&mine), "{mine} questions for the guest");
    assert!(p.queue.iter().filter(|q| !q.to_guest).all(|q| q.about != Some(g.who)), "nobody talks about somebody in front of them");
    assert_eq!(p.planned, before.0.planned + 1);
    assert!(conv(&c, id).turns.iter().any(|t| t.text.contains(&g.name) && t.text.contains("sits down beside you")));
    assert!(c.talk.mood(who) > before.1);
    assert!(relations::get(&world, &c, Who::Player(who), Who::User).trust > before.2);
    // Not every week.
    let mood = c.talk.mood(who);
    c.talk.conversations.iter_mut().for_each(|x| x.open = false);
    let again = chat::start(&world, &mut c, Kind::Press { fixture: None }).unwrap();
    guest::sit_down(&world, &mut c, again, Some(Who::Player(who))).unwrap();
    assert_eq!(c.talk.mood(who), mood);
}

#[test]
fn somebody_who_has_fallen_out_with_you_says_no() {
    let (world, mut c, id) = conference(72);
    let who = Who::Player(senior(&world, &c));
    relations::adjust(&mut c, who, Who::User, -70, 0, 0);
    let no = guest::sit_down(&world, &mut c, id, Some(who)).unwrap_err();
    assert!(no.contains("rather not"), "{no}");
    let p = presser(&c, id);
    assert!(p.guest.is_none() && p.seating, "the chair is still free");
    let list = guest::invitations(&world, &c, id).unwrap();
    assert!(list.people.iter().find(|i| i.who == who).unwrap().no.is_some());
    let other = list.people.iter().find(|i| i.no.is_none()).unwrap().who;
    guest::sit_down(&world, &mut c, id, Some(other)).unwrap();
}

#[test]
fn only_your_own_people() {
    let (world, mut c, id) = conference(73);
    let other = world.players.iter().find(|p| p.club_id.is_some() && p.club_id != Some(c.club_id)).unwrap().id;
    assert!(guest::sit_down(&world, &mut c, id, Some(Who::Player(other))).is_err());
    assert!(guest::sit_down(&world, &mut c, id, Some(Who::Journalist(1))).is_err());
}

#[test]
fn a_question_for_the_guest_is_answered_by_the_guest() {
    let (world, mut c, id) = conference(74);
    let who = Who::Player(senior(&world, &c));
    guest::sit_down(&world, &mut c, id, Some(who)).unwrap();
    asked(&mut c, id, Angle::DressingRoom, Some(who), true);
    let n = conv(&c, id).turns.len();
    let asked_before = presser(&c, id).asked;
    guest::speak(&world, &mut c, id, Ask::Answer, None, None).unwrap();
    let new = &conv(&c, id).turns[n..];
    assert!(!new.iter().any(|t| t.user), "the manager said nothing");
    assert_eq!(new[0].speaker_who, Some(who));
    assert!(!new[0].text.contains('{'), "{}", new[0].text);
    let p = presser(&c, id);
    assert_eq!(p.guest.as_ref().unwrap().said.len(), 1);
    assert!(!p.hands.is_empty() || p.current.as_ref().is_some_and(|q| q.follow_up) || p.asked > asked_before, "the conference goes on");
}

#[test]
fn a_view_leaves_the_question_with_you() {
    let (world, mut c, id) = conference(75);
    let who = Who::Player(senior(&world, &c));
    guest::sit_down(&world, &mut c, id, Some(who)).unwrap();
    asked(&mut c, id, Angle::Fixture, None, false);
    guest::speak(&world, &mut c, id, Ask::View, None, None).unwrap();
    let p = presser(&c, id);
    assert!(p.current.as_ref().is_some_and(|q| q.viewed && !q.to_guest), "the question is still yours");
    assert!(p.hands.is_empty());
    assert!(guest::speak(&world, &mut c, id, Ask::View, None, None).is_err(), "one view for each question");
    answer(&world, &mut c, id);
    assert!(!presser(&c, id).current.as_ref().is_some_and(|q| q.viewed));
}

#[test]
fn passing_on_your_own_future_is_a_dodge() {
    let mut pressed = 0;
    for seed in 76..82 {
        let (world, mut c, id) = conference(seed);
        let who = Who::Player(senior(&world, &c));
        guest::sit_down(&world, &mut c, id, Some(who)).unwrap();
        asked(&mut c, id, Angle::Board, None, false);
        let n = conv(&c, id).turns.len();
        guest::speak(&world, &mut c, id, Ask::Answer, None, None).unwrap();
        let new = &conv(&c, id).turns[n..];
        assert!(new[0].user, "the manager hands it over in words");
        assert!(new.iter().any(|t| t.text.contains("a question for you")), "the room notices");
        pressed += u32::from(presser(&c, id).current.as_ref().is_some_and(|q| q.follow_up && !q.to_guest));
    }
    assert!(pressed > 0, "some reporters insist");
}

/// How often somebody answers like this, over many conferences.
fn takes(f: impl Fn(&mut Personality), mood: i32, angle: Angle, heat: i32) -> Vec<Take> {
    let (mut world, mut base, id) = conference(83);
    let who = senior(&world, &base);
    character(&mut world, who, f);
    guest::sit_down(&world, &mut base, id, Some(Who::Player(who))).unwrap();
    base.talk.shift_mood(who, mood);
    (0..60)
        .map(|k| {
            let mut c = base.clone();
            c.seed = c.seed.wrapping_add(k);
            asked(&mut c, id, angle, Some(Who::Player(who)), true);
            floor(&mut c, id).heat = heat;
            guest::speak(&world, &mut c, id, Ask::Answer, None, None).unwrap();
            presser(&c, id).guest.unwrap().said[0].take
        })
        .collect()
}
fn count(v: &[Take], t: Take) -> usize {
    v.iter().filter(|x| **x == t).count()
}

#[test]
fn character_and_mood_decide_the_answer() {
    let calm = takes(|p| (p.professionalism, p.temperament, p.pressure) = (90, 90, 90), 0, Angle::DressingRoom, 0);
    let loud = takes(|p| (p.controversy, p.temperament, p.impulsiveness) = (95, 15, 80), 0, Angle::DressingRoom, 0);
    let nervous = takes(|p| (p.pressure, p.self_confidence) = (10, 10), 0, Angle::DressingRoom, 6);
    assert!(count(&calm, Take::Steady) > 40, "{calm:?}");
    // Loud people are blunt more than anything else, though not every time.
    assert!(Take::ALL.iter().all(|t| *t == Take::Blunt || count(&loud, *t) < count(&loud, Take::Blunt)), "{loud:?}");
    assert!(count(&loud, Take::Blunt) > 20, "{loud:?}");
    assert!(count(&nervous, Take::Shaky) > 30, "{nervous:?}");
    assert!(count(&calm, Take::Shaky) < 4 && count(&calm, Take::Blunt) < 4, "{calm:?}");
}

#[test]
fn only_the_unhappy_hint_at_leaving() {
    let happy = takes(|p| p.ambition = 90, 20, Angle::Future, 0);
    let unhappy = takes(|p| (p.ambition, p.loyalty) = (90, 15), -45, Angle::Future, 0);
    assert_eq!(count(&happy, Take::Restless), 0, "{happy:?}");
    assert!(count(&unhappy, Take::Restless) > 15, "{unhappy:?}");
}

#[test]
fn stepping_in_helps_somebody_who_struggles() {
    let (mut world, mut c, id) = conference(84);
    let who = senior(&world, &c);
    character(&mut world, who, |p| (p.pressure, p.self_confidence) = (10, 10));
    guest::sit_down(&world, &mut c, id, Some(Who::Player(who))).unwrap();
    asked(&mut c, id, Angle::DressingRoom, Some(Who::Player(who)), true);
    floor(&mut c, id).guest.as_mut().unwrap().shaken = true;
    let (mood, trust) = (c.talk.mood(who), relations::get(&world, &c, Who::Player(who), Who::User).trust);
    answer(&world, &mut c, id);
    let g = presser(&c, id).guest.unwrap();
    assert!(!g.shaken && g.covered == 1);
    assert!(c.talk.mood(who) > mood);
    assert!(relations::get(&world, &c, Who::Player(who), Who::User).trust > trust);
    assert!(conv(&c, id).turns.iter().any(|t| t.note.as_deref().is_some_and(|n| n.contains("glad you stepped in"))));
}

#[test]
fn what_the_guest_says_goes_in_the_papers() {
    let mut printed = 0;
    for seed in 85..91 {
        let (mut world, mut c, id) = conference(seed);
        let who = senior(&world, &c);
        character(&mut world, who, |p| (p.controversy, p.temperament, p.impulsiveness) = (98, 8, 90));
        guest::sit_down(&world, &mut c, id, Some(Who::Player(who))).unwrap();
        let mut turns = 0;
        while conv(&c, id).open && turns < 20 {
            turns += 1;
            let p = presser(&c, id);
            if !p.hands.is_empty() {
                fsw_core::talk::press::call_on(&world, &mut c, id, None).unwrap();
            } else if p.current.as_ref().is_some_and(|q| q.to_guest) {
                guest::speak(&world, &mut c, id, Ask::Answer, None, None).unwrap();
            } else {
                answer(&world, &mut c, id);
            }
        }
        let p = presser(&c, id);
        assert!(!conv(&c, id).open && !conv(&c, id).walked_out, "it ends in the normal way");
        assert!(p.headlines.iter().filter(|h| h.by.is_some()).count() <= 1, "one paper at most");
        let g = p.guest.clone().unwrap();
        for h in p.headlines.iter().filter(|h| h.by.is_some()) {
            printed += 1;
            assert_eq!(h.by.as_deref(), Some(g.name.as_str()));
            assert!(g.said.iter().any(|s| s.text == h.quote), "only what was said");
        }
    }
    assert!(printed >= 3, "{printed} stories out of 6");
}

#[test]
fn a_signing_sits_there_at_the_unveiling() {
    let (world, mut c) = game(92);
    let who = Who::Player(senior(&world, &c));
    let opening = chat::Opening { occasion: Some("Signing unveiling".into()), guest: Some(who), ..Default::default() };
    let id = chat::start_with(&world, &mut c, Kind::Press { fixture: None }, opening).unwrap();
    let p = presser(&c, id);
    let g = p.guest.clone().expect("the signing is there");
    assert!(g.signing && g.who == who && !p.seating);
    assert!(p.queue.iter().chain(&p.current).filter(|q| q.to_guest).count() >= 2);
    assert!(conv(&c, id).turns.iter().any(|t| t.text.contains("your new signing")));
}

#[test]
fn staff_answer_what_they_know() {
    let (world, mut c, id) = conference(93);
    let Some(coach) = world.club_staff(c.club_id).find(|s| s.role == StaffRole::AssistantManager).map(|s| s.id) else { return };
    guest::sit_down(&world, &mut c, id, Some(Who::Staff(coach))).unwrap();
    asked(&mut c, id, Angle::Tactics, None, false);
    let n = conv(&c, id).turns.len();
    guest::speak(&world, &mut c, id, Ask::Answer, None, None).unwrap();
    assert!(!conv(&c, id).turns[n..].iter().any(|t| t.text.contains("a question for you")), "a coach may talk about tactics");
}

#[test]
fn typed_words_hand_over_the_floor() {
    let (world, mut c, id) = conference(94);
    let who = Who::Player(senior(&world, &c));
    guest::sit_down(&world, &mut c, id, Some(who)).unwrap();
    asked(&mut c, id, Angle::Fixture, None, false);
    let g = presser(&c, id).guest.unwrap();
    let ask = |t: &str| guest::called_on(conv(&c, id), &t.replace("NAME", &g.first));
    assert_eq!(ask("NAME, you take this one."), Some(Ask::Answer));
    assert_eq!(ask("What do you think, NAME?"), Some(Ask::View));
    assert_eq!(ask("What do you think?"), None, "a name has to be in it");
    assert_eq!(ask("NAME has been excellent in training all week and deserves every bit of praise, so take this as a compliment to the whole group."), None);
}

#[test]
fn the_prompt_says_who_speaks_and_how() {
    let (world, mut c, id) = conference(95);
    let who = Who::Player(senior(&world, &c));
    guest::sit_down(&world, &mut c, id, Some(who)).unwrap();
    asked(&mut c, id, Angle::DressingRoom, Some(who), true);
    for rich in 0..3 {
        let plan = guest::plan(&world, &c, id, Ask::Answer, rich).unwrap();
        assert!(plan.prompt.system.contains("\"reply\""));
        assert!(plan.prompt.tokens < 2600, "{} tokens at level {rich}", plan.prompt.tokens);
        // What the model is told is what the rules then do.
        let mut x = c.clone();
        guest::speak(&world, &mut x, id, Ask::Answer, None, None).unwrap();
        assert_eq!(presser(&x, id).guest.unwrap().said[0].text, plan.fallback);
    }
}

#[test]
fn old_saves_load_without_a_guest() {
    let (_, c, id) = conference(96);
    let mut v = serde_json::to_value(presser(&c, id)).unwrap();
    for k in ["guest", "seating", "declined"] {
        v.as_object_mut().unwrap().remove(k);
    }
    let p: Presser = serde_json::from_value(v).unwrap();
    assert!(p.guest.is_none() && !p.seating, "a conference that is running stays as it is");
}

#[test]
fn the_top_cup_of_the_continent_wants_a_player_too() {
    use fsw_core::model::CONTINENTAL;
    // The cups of the continent need the other nations too.
    let (world, mut c) = game_in(&Pack::standard(), 97);
    let cup = world.competitions.iter().find(|x| x.is_continental() && x.level == 1 && x.nation == CONTINENTAL).cloned().unwrap();
    let next = c.next_fixture().unwrap().id;
    let start = |c: &mut Career| chat::start(&world, c, Kind::Press { fixture: None }).unwrap();
    let id = start(&mut c);
    assert!(guest::invitations(&world, &c, id).unwrap().asked_for.is_none(), "nobody asks for a player before a friendly");
    c.talk.conversations.iter_mut().for_each(|x| x.open = false);

    let tomorrow = c.date.add_days(1);
    let f = c.season.fixtures.iter_mut().find(|f| f.id == next).unwrap();
    (f.competition_id, f.date) = (cup.id, tomorrow);
    let id = start(&mut c);
    assert_eq!(guest::invitations(&world, &c, id).unwrap().asked_for.as_deref(), Some(cup.name.as_str()));
    // Alone is allowed, and the room does not like it.
    let mut alone = c.clone();
    let heat = presser(&c, id).heat;
    guest::sit_down(&world, &mut alone, id, None).unwrap();
    assert_eq!(presser(&alone, id).heat, heat + 1);
    let turns = &conv(&alone, id).turns;
    assert!(turns[turns.len() - 2].text.contains("had asked for a player"), "before the first question");
    let who = Who::Player(senior(&world, &c));
    guest::sit_down(&world, &mut c, id, Some(who)).unwrap();
    assert_eq!(presser(&c, id).heat, heat);
}
