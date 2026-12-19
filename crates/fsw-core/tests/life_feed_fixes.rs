//! Khai's 2026-11-21 list: realistic nights out and lateness, more varied
//! evenings, likes on your Kickfeed comments, following people outside the
//! club, other clubs' big results, the paged player search and the press
//! conference walk-out.

use fsw_core::career::extra::discipline::Kind as Disc;
use fsw_core::career::kickfeed::react::{self, Say};
use fsw_core::career::kickfeed::{follow, view, Author, PostKind};
use fsw_core::career::recruit::{self, PagedSearch, Paging};
use fsw_core::career::{self, Career, Seat, Stop};
use fsw_core::date::Date;
use fsw_core::model::{SquadRole, World};
use fsw_core::talk::life::Activity;
use fsw_core::talk::Who;
use fsw_core::{generate, Pack};

fn start(seed: u64) -> (Pack, World, Career) {
    let pack = Pack::england();
    let mut world = generate(&pack, seed);
    let club = world.clubs.iter().filter(|c| c.tier == 1).max_by_key(|c| c.reputation).unwrap().id;
    let c = career::new_career(&mut world, club, Seat::club(false, true)).unwrap();
    (pack, world, c)
}

fn play_until(world: &mut World, c: &mut Career, pack: &Pack, until: Date) {
    while c.date < until {
        match career::advance(world, c, pack) {
            Stop::MatchDay { .. } => {
                career::play_match(world, c, pack, false).unwrap();
            }
            Stop::SeasonEnd { .. } | Stop::Sacked => break,
            Stop::Week { .. } => {}
            Stop::IntlMatchDay { .. } => {}
        }
    }
}

#[test]
fn professionals_are_rarely_late_and_evenings_vary() {
    let (pack, mut world, mut c) = start(31);
    let until = c.date.add_days(120);
    play_until(&mut world, &mut c, &pack, until);
    let lates = c.extra.discipline.incidents.iter().filter(|i| i.kind == Disc::Late).count();
    // About four months: a real club sees a handful at most.
    assert!(lates <= 4, "{lates} late-for-training incidents in 120 days");
    let log = &c.talk.life.log;
    let nights = log.iter().filter(|a| a.a == Activity::NightOut && !a.note.starts_with("Late")).count();
    let leisure: std::collections::BTreeSet<&str> =
        log.iter().filter(|a| a.a == Activity::Leisure).filter_map(|a| fsw_core::talk::life::pastime_of(&a.note).map(|p| p.key)).collect();
    assert!(leisure.len() >= 8, "only {} kinds of free time: {leisure:?}", leisure.len());
    // Nobody repeats the same pastime within the cooldown more than rarely.
    let mut repeats = 0;
    for (i, a) in log.iter().enumerate().filter(|(_, a)| a.a == Activity::Leisure) {
        let key = fsw_core::talk::life::pastime_of(&a.note).map(|p| p.key);
        if log[..i]
            .iter()
            .rev()
            .any(|b| b.who == a.who && b.a == Activity::Leisure && b.d.days_until(a.d) <= 7 && fsw_core::talk::life::pastime_of(&b.note).map(|p| p.key) == key)
        {
            repeats += 1;
        }
    }
    let total = log.iter().filter(|a| a.a == Activity::Leisure).count().max(1);
    assert!(repeats * 10 <= total, "{repeats} of {total} pastimes repeated within a week");
    assert!(nights < 200, "{nights} nights out in 120 days");
}

#[test]
fn your_comments_collect_likes() {
    let (pack, mut world, mut c) = start(32);
    let until = c.date.add_days(20);
    play_until(&mut world, &mut c, &pack, until);
    let post =
        c.kickfeed.posts.iter().rev().find(|p| matches!(p.by, Author::Player(_)) && p.deleted.is_none() && !p.draft).map(|p| p.id).expect("a player post");
    react::comment_on(&world, &mut c, post, "Brilliant work, proud of you", Say::Praise).unwrap();
    let mine = c.kickfeed.post(post).unwrap().comments.iter().find(|x| x.by == Author::User).unwrap().clone();
    assert!(mine.like_target > 0, "no likes coming for your comment");
    let first = mine.likes;
    let until = c.date.add_days(3);
    play_until(&mut world, &mut c, &pack, until);
    let later = c.kickfeed.post(post).map(|p| p.comments.iter().find(|x| x.by == Author::User).unwrap().likes).unwrap_or(0);
    assert!(later >= first && later > 0, "likes did not grow: {first} -> {later}");
    let v = view::one(&world, &c, post, 23 * 60).unwrap();
    assert!(v.comments.iter().any(|x| x.own && x.likes > 0));
}

#[test]
fn follow_people_outside_the_club_and_see_big_results() {
    let (pack, mut world, mut c) = start(33);
    let s = follow::suggestions(&world, &c);
    let first = s.groups[0].1.first().expect("a suggestion").author.author;
    let Author::Player(star) = first else { panic!("suggested a non-player first") };
    assert_ne!(world.player(star).unwrap().club_id, Some(c.club_id));
    follow::set_follow(&mut c, first, true);
    assert!(follow::follows(&c, first));
    let until = c.date.add_days(45);
    play_until(&mut world, &mut c, &pack, until);
    assert!(c.kickfeed.posts.iter().any(|p| p.by == first), "the player you follow never posted");
    let others = c
        .kickfeed
        .posts
        .iter()
        .filter(|p| {
            p.kind == PostKind::Result && p.fixture.is_some_and(|f| c.season.fixtures.iter().any(|x| x.id == f && x.home != c.club_id && x.away != c.club_id))
        })
        .count();
    assert!(others > 0, "no big results from other matches");
    let f = view::feed(&world, &c, "following", None, 50, 23 * 60);
    assert!(!f.posts.is_empty(), "the Following tab is empty");
    let prof = view::profile(&world, &c, first, 23 * 60);
    assert!(prof.followed && prof.can_follow);
    // Your own players can't be "followed": they are always in the feed.
    let mine = world.squad(c.club_id).find(|p| p.squad == SquadRole::Senior).unwrap().id;
    assert!(!view::profile(&world, &c, Author::Player(mine), 23 * 60).can_follow);
}

#[test]
fn the_player_search_pages_and_sorts() {
    let (_pack, world, c) = start(34);
    let q = PagedSearch { paging: Paging { page: 0, per_page: Some(200), sort: Some("age".into()), asc: true }, ..Default::default() };
    let p = recruit::player_search_page(&world, &c, &q);
    assert!(p.total > 200, "only {} players in the world", p.total);
    assert_eq!(p.rows.len(), 200);
    assert!(p.rows.windows(2).all(|w| w[0].row.player.age <= w[1].row.player.age), "not sorted by age");
    let q2 = PagedSearch { paging: Paging { page: 1, ..q.paging.clone() }, ..Default::default() };
    let p2 = recruit::player_search_page(&world, &c, &q2);
    assert_eq!(p2.page, 1);
    assert!(p2.rows.iter().all(|r| !p.rows.iter().any(|x| x.row.player.id == r.row.player.id)), "pages overlap");
    // Nobody from your own club, as before.
    assert!(p.rows.iter().all(|r| r.row.player.club_id != Some(c.club_id)));
    let _ = Who::User;
}

#[test]
fn a_played_match_saves_in_full_with_offside_lines() {
    use fsw_core::career::saved_matches;
    use fsw_core::matchsim::engine::NoteKind;
    let (pack, mut world, mut c) = start(35);
    let played = loop {
        match career::advance(&mut world, &mut c, &pack) {
            Stop::MatchDay { .. } => break career::play_match(&mut world, &mut c, &pack, false).unwrap(),
            Stop::SeasonEnd { .. } | Stop::Sacked => panic!("no match"),
            Stop::Week { .. } => {}
            Stop::IntlMatchDay { .. } => {}
        }
    };
    // Not watched: the screen gets no frames, but the recording is kept to save.
    assert!(played.outcome.replay.is_none());
    let dir = std::env::temp_dir().join(format!("fsw-saved-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let info = saved_matches::save_last(&dir, &world, &c, None).unwrap();
    assert!(info.has_replay && info.bytes > 0);
    assert_eq!(saved_matches::list(&dir).len(), 1);
    let back = saved_matches::load(&dir, &info.id).unwrap();
    let visuals = back.played.visuals.as_ref().unwrap();
    assert_eq!(visuals.kickoff, back.played.fixture.ko());
    assert!(visuals.capacity > 0);
    let r = back.played.outcome.replay.as_ref().unwrap();
    for id in &r.slot_players {
        assert_eq!(visuals.looks.get(id), world.player(*id).map(|p| &p.appearance));
    }
    let frames = (r.frames.len() / r.frame_len) as u32;
    assert!(frames > 40_000, "only {frames} frames: not the whole match");
    assert_eq!(r.fine.len(), frames as usize * 3 * 47, "the 30 Hz track must survive disk storage");
    assert!(r.moves.iter().any(|m| m.early_ms.is_some_and(|v| (1..100).contains(&v))));
    let offs: Vec<_> = back
        .played
        .outcome
        .notes
        .iter()
        .filter_map(|n| if let NoteKind::Offside { line, pass_frame, .. } = n.kind { Some((n.frame, line, pass_frame)) } else { None })
        .collect();
    for (frame, line, pass) in &offs {
        assert!(*pass <= *frame && *pass + 300 > *frame, "pass {pass} long before the flag at {frame}");
        assert!(*line > 0.0 && *line < r.pitch_length);
    }
    assert!(saved_matches::rename(&dir, &info.id, "Derby day").unwrap().title == "Derby day");
    assert!(saved_matches::load(&dir, "../etc").is_err());
    saved_matches::delete(&dir, &info.id).unwrap();
    assert!(saved_matches::list(&dir).is_empty());
    let _ = std::fs::remove_dir_all(&dir);
}
