//! Plays N days of a career and prints the Kickfeed: post counts by kind and
//! author type, fan mood, and the last posts as they would read in the feed.
//! `cargo run --release -p fsw-core --example kickfeed [days] [seed]`

use std::collections::BTreeMap;

use fsw_core::career::kickfeed::{self, view, Author};
use fsw_core::career::{self, Seat, Stop};
use fsw_core::{generate, Pack};

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let days: i64 = args.get(1).and_then(|x| x.parse().ok()).unwrap_or(60);
    let seed: u64 = args.get(2).and_then(|x| x.parse().ok()).unwrap_or(7);
    let pack = Pack::england();
    let mut world = generate(&pack, seed);
    let club = world.clubs.iter().filter(|c| c.tier == 1).max_by_key(|c| c.reputation).unwrap().id;
    let mut c = career::new_career(&mut world, club, Seat::club(false, true)).unwrap();
    c.kickfeed.settings.pictures = kickfeed::Pictures::Auto;
    let until = c.date.add_days(days);
    while c.date < until {
        match career::advance(&mut world, &mut c, &pack) {
            Stop::MatchDay { .. } => {
                career::play_match(&mut world, &mut c, &pack, false).unwrap();
            }
            Stop::SeasonEnd { .. } | Stop::Sacked => break,
            Stop::Week { .. } => {}
            Stop::IntlMatchDay { .. } => {}
        }
    }
    let kf = &c.kickfeed;
    let mut kinds: BTreeMap<String, usize> = BTreeMap::new();
    let mut by: BTreeMap<&str, usize> = BTreeMap::new();
    for p in &kf.posts {
        *kinds.entry(format!("{:?}", p.kind)).or_default() += 1;
        let k = match p.by {
            Author::Player(_) => "player",
            Author::Staff(_) => "staff",
            Author::Club(_) => "club",
            Author::Fan(_) => "fan",
            Author::Journalist(_) => "journalist",
            _ => "other",
        };
        *by.entry(k).or_default() += 1;
    }
    println!(
        "{} posts in {days} days; fan mood {} ({}); hints {}; drafts {}",
        kf.posts.len(),
        kf.fan_mood,
        view::fan_word(kf.fan_mood),
        kf.posts.iter().filter(|p| p.hint.is_some()).count(),
        kf.posts.iter().filter(|p| p.draft).count()
    );
    println!("by kind: {kinds:?}");
    println!("by author: {by:?}");
    println!("queued pictures: {:?}", kickfeed::words::picture_queue(&c, 1));
    // DUMP=file.json writes the views the Kickfeed page shows (for UI checks).
    if let Ok(path) = std::env::var("DUMP") {
        let tabs: BTreeMap<&str, view::FeedView> =
            ["for_you", "club", "fans", "media", "mine"].iter().map(|t| (*t, view::feed(&world, &c, t, None, 30, 23 * 60))).collect();
        let player = kf.posts.iter().rev().find(|p| matches!(p.by, Author::Player(_))).map(|p| p.by).unwrap_or(Author::Club(club));
        let out = serde_json::json!({
            "tabs": tabs,
            "profiles": [view::profile(&world, &c, Author::Club(club), 23 * 60), view::profile(&world, &c, player, 23 * 60)],
        });
        std::fs::write(&path, serde_json::to_string(&out).unwrap()).unwrap();
        println!("wrote {path}");
    }
    let f = view::feed(&world, &c, "for_you", None, 25, 23 * 60);
    for p in &f.posts {
        println!("\n{} {} · {} · {}  [{}]", p.by.name, p.by.handle, p.by.role, p.when, p.kind_label);
        println!("  {}", p.text.replace('\n', "\n  "));
        println!(
            "  ♥ {}{}  💬 {}",
            p.likes,
            if p.liked_by.is_empty() { String::new() } else { format!(" (incl. {})", p.liked_by.join(", ")) },
            p.comments.len()
        );
        for cm in &p.comments {
            println!("    > {} {}: {}", cm.by.name, cm.by.handle, cm.text);
        }
    }
    println!("\ntrending: {:?}", f.trending.iter().map(|t| format!("{} {}", t.tag, t.posts)).collect::<Vec<_>>());
}
