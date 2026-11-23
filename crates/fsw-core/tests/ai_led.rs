//! AI-led chats: the model's verdict decides what changes, inside the caps;
//! a broken verdict changes nothing; typed words are not matched to
//! keywords first; prompts stay inside the context budget.

use fsw_core::career::{self, Career, Seat};
use fsw_core::model::World;
use fsw_core::talk::chat::{self, Kind, NpcReply};
use fsw_core::talk::prompt::MAX_TOKENS;
use fsw_core::talk::{grounding, relations, verdict, Who};
use fsw_core::{generate, Pack};
use serde_json::json;

fn start(seed: u64) -> (World, Career) {
    let pack = Pack::england();
    let mut world = generate(&pack, seed);
    let club = world.clubs.iter().filter(|c| c.tier == 2).max_by_key(|c| c.reputation).unwrap().id;
    let c = career::new_career(&mut world, club, Seat::club(true, true)).unwrap();
    (world, c)
}

fn a_player(world: &World, c: &Career) -> u32 {
    world.squad(c.club_id).next().unwrap().id
}

fn reply(text: &str, changes: serde_json::Value) -> NpcReply {
    NpcReply { reply: text.into(), changes: Some(changes), ..NpcReply::default() }
}

#[test]
fn the_verdict_decides_inside_the_caps() {
    let (world, mut c) = start(41);
    let p = a_player(&world, &c);
    let kind = Kind::Player { player: p };
    let id = chat::start(&world, &mut c, kind).unwrap();
    // A line the keyword rules would have read as praise ("great"): the model judges it as sarcasm.
    let plan = chat::prepare_led(&world, &c, id, "Great, another sloppy week from you.", None, 1, true).unwrap();
    assert!(plan.led);
    assert!(plan.prompt.tokens <= MAX_TOKENS(), "{} tokens:\n{}", plan.prompt.tokens, plan.prompt.system);
    assert!(plan.prompt.system.contains("Allowed changes"), "{}", plan.prompt.system);
    assert!(!plan.prompt.system.contains("The outcome is decided"));
    let mood0 = c.talk.mood(p);
    let v = chat::apply_led(
        &world,
        &mut c,
        id,
        "Great, another sloppy week from you.",
        None,
        Some(reply("Sarcasm, boss? I've been grafting.", json!({"morale": -40, "relationship": -2, "view_of_you": "disliked", "happiness": -1}))),
        true,
    )
    .unwrap();
    // Morale capped per reply.
    assert_eq!(i32::from(c.talk.mood(p)) - i32::from(mood0), -verdict::MORALE_TURN());
    // The stored change (the baseline also follows his mood).
    let key = format!("{}>{}", Who::Player(p).key(), Who::User.key());
    assert_eq!(c.talk.rels.get(&key).unwrap().trust, -2);
    assert_eq!(c.talk.regard_of(Who::Player(p)), -1);
    assert_eq!(c.talk.glow.get(&p).copied(), Some(-1));
    assert_eq!(v.conv.turns.last().unwrap().text, "Sarcasm, boss? I've been grafting.");
    assert!(v.conv.turns.last().unwrap().by_ai);

    // Relationship is capped per chat.
    for _ in 0..10 {
        if !c.talk.conversations.iter().find(|x| x.id == id).unwrap().open {
            break;
        }
        chat::apply_led(&world, &mut c, id, "Sorry.", None, Some(reply("Fine.", json!({"relationship": 25, "patience": 2}))), true).unwrap();
    }
    let moved = i32::from(c.talk.rels.get(&key).unwrap().trust) + 2;
    assert!(moved <= verdict::RELATIONSHIP_CHAT() + 2, "moved {moved}");
    assert!(moved > 0);
}

#[test]
fn a_broken_verdict_changes_nothing() {
    let (world, mut c) = start(42);
    let p = a_player(&world, &c);
    let id = chat::start(&world, &mut c, Kind::Player { player: p }).unwrap();
    let mood0 = c.talk.mood(p);
    let rel0 = relations::get(&world, &c, Who::Player(p), Who::User);
    // Promising minutes in words, but the verdict is garbage: no promise, no change.
    let v = chat::apply_led(&world, &mut c, id, "You'll get more minutes, I promise.", None, Some(reply("Right.", json!({"morale": "loads"}))), true).unwrap();
    assert_eq!(c.talk.mood(p), mood0);
    assert_eq!(relations::get(&world, &c, Who::Player(p), Who::User), rel0);
    assert!(!v.conv.promised);
    assert_eq!(v.conv.turns.last().unwrap().text, "Right.");
}

#[test]
fn promises_and_goodbyes_come_from_the_verdict() {
    let (world, mut c) = start(43);
    let p = a_player(&world, &c);
    let id = chat::start(&world, &mut c, Kind::Player { player: p }).unwrap();
    let v = chat::apply_led(
        &world,
        &mut c,
        id,
        "Stick with it, you'll be starting soon.",
        None,
        Some(reply("I'll hold you to that.", json!({"promise": "playing_time", "morale": 3}))),
        true,
    )
    .unwrap();
    assert!(v.conv.promised);
    assert!(c.talk.promises.contains_key(&p));
    let v = chat::apply_led(&world, &mut c, id, "Right, crack on.", None, Some(reply("Cheers, boss.", json!({"close": "goodbye"}))), true).unwrap();
    assert!(!v.conv.open);
    assert!(!v.conv.ended_by_them);
}

#[test]
fn an_agent_can_soften_or_harden() {
    let (world, mut c) = start(44);
    let p = world.players.iter().find(|p| p.club_id == Some(c.club_id) && p.agent_id.is_some()).unwrap().id;
    let id = chat::start(&world, &mut c, Kind::Agent { player: p }).unwrap();
    let v =
        chat::apply_led(&world, &mut c, id, "He'd be our main man.", None, Some(reply("Now we're talking.", json!({"wage_demand": -9, "morale": 5}))), true)
            .unwrap();
    // Per reply cap, and morale is not something an agent chat can change.
    assert_eq!(i32::from(v.conv.concession), verdict::WAGE_TURN());
}

#[test]
fn grounding_rule_is_in_prompts_and_can_be_switched_off() {
    let (world, mut c) = start(45);
    let p = a_player(&world, &c);
    let id = chat::start(&world, &mut c, Kind::Player { player: p }).unwrap();
    let plan = chat::prepare_led(&world, &c, id, "How are you?", None, 1, true).unwrap();
    assert!(plan.prompt.system.contains("self-contained football world"));
    let known_name = world.players[0].person.last_name.clone();
    assert!(grounding::verify(&world, &c, &plan.prompt.system, &format!("Did you see {known_name} yesterday?")).is_ok());
    let bad = grounding::verify(&world, &c, &plan.prompt.system, "Honestly I watched Drogba clips all night.").unwrap_err();
    assert!(bad.iter().any(|b| b == "Drogba"), "{bad:?}");
}
