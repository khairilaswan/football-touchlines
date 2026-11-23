//! Prints a sample press conference and player chat with AI off, and the
//! prompt a model would get for one reply.
//!
//! cargo run --release -p fsw-core --example talk [seed]
use fsw_core::career::{self, Seat, Stop};
use fsw_core::date::Date;
use fsw_core::model::SquadRole;
use fsw_core::talk::chat::{self, Kind};
use fsw_core::{generate, Pack};

fn main() {
    let seed: u64 = std::env::args().nth(1).and_then(|s| s.parse().ok()).unwrap_or(31);
    let pack = Pack::england();
    let mut world = generate(&pack, seed);
    let club = world.clubs.iter().filter(|c| c.tier == 2).max_by_key(|c| c.reputation).unwrap().id;
    let mut c = career::new_career(&mut world, club, Seat::club(false, true)).unwrap();
    while c.date < Date::new(2026, 10, 25) {
        if let Stop::MatchDay { .. } = career::advance(&mut world, &mut c, &pack) {
            career::play_match(&mut world, &mut c, &pack, false).unwrap();
        }
    }
    let due = c.talk.press_due;
    let id = chat::start(&world, &mut c, Kind::Press { fixture: due }).unwrap();
    for (text, a) in [("", Some(chat::Approach::BackPlayers)), ("We're confident we can go up this year.", None), ("", Some(chat::Approach::Deflect))] {
        if !c.talk.conversations.iter().any(|x| x.id == id && x.open) {
            break;
        }
        let plan = chat::prepare(&world, &c, id, text, a).unwrap();
        if text.is_empty() {
            println!("---- prompt ({} tokens) ----\n{}\n>> {}\n", plan.prompt.tokens, plan.prompt.system, plan.prompt.user);
        }
        chat::apply(&world, &mut c, id, text, a, None).unwrap();
    }
    print_conv(&c, id);
    let unhappy = world.squad(club).filter(|p| p.squad == SquadRole::Senior).min_by_key(|p| c.talk.mood(p.id)).unwrap().id;
    let id = chat::start(&world, &mut c, Kind::Player { player: unhappy }).unwrap();
    for a in [chat::Approach::AskFuture, chat::Approach::PromiseMinutes, chat::Approach::Goodbye] {
        chat::apply(&world, &mut c, id, "", Some(a), None).unwrap();
    }
    print_conv(&c, id);
}

fn print_conv(c: &career::Career, id: u32) {
    let conv = c.talk.conversations.iter().find(|x| x.id == id).unwrap();
    println!("==== with {} ====", conv.with_name);
    for t in &conv.turns {
        println!("{}: {}{}", if t.user { "YOU" } else { "THEM" }, t.text, t.note.as_ref().map(|n| format!("   [{n}]")).unwrap_or_default());
    }
    println!("summary: {:?}\n", conv.summary);
}
