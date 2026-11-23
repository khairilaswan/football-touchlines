//! Prints the assistant's AI prompt for a sample request.
use fsw_core::career::{self, assistant, Seat};
use fsw_core::{generate, Pack};

fn main() {
    let pack = Pack::england();
    let mut world = generate(&pack, 77);
    let club = world.clubs.iter().filter(|c| c.tier == 2).max_by_key(|c| c.reputation).unwrap().id;
    let c = career::new_career(&mut world, club, Seat::club(true, false)).unwrap();
    let rival = world.players.iter().find(|p| p.club_id.is_some() && p.club_id != Some(club)).unwrap();
    let ask = std::env::args().nth(1).unwrap_or(format!("what's the potential of {}?", rival.person.full_name()));
    let screens: Vec<assistant::Screen> =
        ["home", "squad", "fixtures", "news", "facilities", "page:medical"].iter().map(|s| assistant::Screen::from(*s)).collect();
    let (system, user) = assistant::chat_prompt(&world, &c, &ask, &screens);
    println!("{system}\n---\n{user}\n--- about {} tokens", fsw_core::talk::prompt::estimate(&system));
}
