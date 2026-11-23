//! Following people outside your club, the suggestions, their posts, and
//! big-match results from your league and the other top leagues.

use serde::Serialize;

use super::make::{fill, posty, style, template};
use super::view::{author, AuthorView};
use super::{publish, tune, Author, Draft, PostKind as K, Tone};
use crate::career::{Career, Fixture, FixtureKind};
use crate::model::{Id, SquadRole, World};
use crate::rng::{hash_str, Rng};

fn rng_for(career: &Career, label: &str) -> Rng {
    Rng::new(career.seed ^ hash_str(&format!("kf-follow-{label}-{}", career.date)))
}

/// Follow (or stop following) someone. Returns whether you follow them now.
pub fn set_follow(career: &mut Career, a: Author, on: bool) -> bool {
    let list = &mut career.kickfeed.following;
    list.retain(|x| *x != a);
    if on && a != Author::User {
        list.push(a);
    }
    on
}

pub fn follows(career: &Career, a: Author) -> bool {
    career.kickfeed.following.contains(&a)
}

/// A suggestion to follow, with the reason shown under the name.
#[derive(Debug, Clone, Serialize)]
pub struct Suggestion {
    pub author: AuthorView,
    pub reason: String,
    pub following: bool,
}

#[derive(Debug, Clone, Serialize)]
pub struct Suggestions {
    pub following: Vec<AuthorView>,
    /// "In your league", "Around the world", "On your shortlist"...
    pub groups: Vec<(String, Vec<Suggestion>)>,
}

fn star_score(world: &World, id: Id) -> u32 {
    world.player(id).map(|p| u32::from(p.reputation.current.max(p.reputation.world)) * 2 + u32::from(p.ability)).unwrap_or(0)
}

/// People to follow: the biggest names in your league, the world's stars,
/// players on your shortlist and the other clubs in your league.
pub fn suggestions(world: &World, career: &Career) -> Suggestions {
    let club = career.club_id;
    let league = world.club(club).map(|c| c.competition_id);
    let not_ours = |p: &&crate::model::Player| p.club_id.is_some() && p.club_id != Some(club) && p.squad == SquadRole::Senior;
    let make = |a: Author, reason: String| Suggestion { author: author(world, career, a), reason, following: follows(career, a) };
    let mut league_stars: Vec<&crate::model::Player> =
        world.players.iter().filter(not_ours).filter(|p| p.club_id.and_then(|c| world.club(c)).map(|c| Some(c.competition_id)) == Some(league)).collect();
    league_stars.sort_by_key(|p| std::cmp::Reverse((star_score(world, p.id), p.id)));
    let mut world_stars: Vec<&crate::model::Player> = world.players.iter().filter(not_ours).collect();
    world_stars.sort_by_key(|p| std::cmp::Reverse((star_score(world, p.id), p.id)));
    let league_ids: Vec<Id> = league_stars.iter().take(tune::follow::SUGGEST()).map(|p| p.id).collect();
    let mut groups: Vec<(String, Vec<Suggestion>)> = Vec::new();
    let club_word = |p: &crate::model::Player| p.club_id.and_then(|c| world.club(c)).map(|c| c.short_name.clone()).unwrap_or_default();
    groups.push((
        "Big names in your league".into(),
        league_stars.iter().take(tune::follow::SUGGEST()).map(|p| make(Author::Player(p.id), format!("{:?} · {}", p.position, club_word(p)))).collect(),
    ));
    groups.push((
        "Stars around the world".into(),
        world_stars
            .iter()
            .filter(|p| !league_ids.contains(&p.id))
            .take(tune::follow::SUGGEST())
            .map(|p| make(Author::Player(p.id), format!("{:?} · {}", p.position, club_word(p))))
            .collect(),
    ));
    let shortlist: Vec<Suggestion> = career
        .market
        .shortlist
        .iter()
        .filter_map(|id| world.player(*id))
        .filter(|p| p.club_id != Some(club))
        .take(tune::follow::SUGGEST())
        .map(|p| make(Author::Player(p.id), "On your shortlist".into()))
        .collect();
    if !shortlist.is_empty() {
        groups.push(("Players you are watching".into(), shortlist));
    }
    let clubs: Vec<Suggestion> = world
        .clubs
        .iter()
        .filter(|c| Some(c.competition_id) == league && c.id != club)
        .map(|c| make(Author::Club(c.id), "Club in your league".into()))
        .collect();
    groups.push(("Clubs in your league".into(), clubs));
    let following = career.kickfeed.following.iter().map(|a| author(world, career, *a)).collect();
    Suggestions { following, groups }
}

/// Posts from the people you follow, and the big results of the day.
pub fn daily(world: &World, career: &mut Career) {
    followed_posts(world, career);
    big_results(world, career);
}

/// The last finished match of a club within the past day.
fn last_match<'a>(career: &'a Career, club: Id) -> Option<&'a Fixture> {
    let today = career.date;
    career
        .season
        .fixtures
        .iter()
        .filter(|f| f.result.is_some() && (f.home == club || f.away == club) && f.date.days_until(today) <= 1 && f.date <= today)
        .max_by_key(|f| (f.date, f.id))
}

fn followed_posts(world: &World, career: &mut Career) {
    let today = career.date;
    let club = career.club_id;
    let mut rng = rng_for(career, "posts");
    let people: Vec<Id> = career
        .kickfeed
        .following
        .iter()
        .filter_map(|a| if let Author::Player(id) = a { Some(*id) } else { None })
        .filter(|id| world.player(*id).is_some_and(|p| p.club_id != Some(club)))
        .collect();
    let mut made = 0;
    for id in people {
        if made >= tune::follow::POSTS_A_DAY() {
            break;
        }
        let Some(p) = world.player(id) else { continue };
        let t = &p.hidden.personality;
        // One post a day at most from each, and not every day.
        if career.kickfeed.posts.iter().any(|x| x.by == Author::Player(id) && x.d == today) {
            continue;
        }
        if !rng.chance(tune::follow::DAILY() * posty(t)) {
            continue;
        }
        let st = style(t);
        let after = p.club_id.and_then(|c| last_match(career, c)).cloned();
        let (kind, tone, text, fixture) = match after.as_ref().and_then(|f| f.result.as_ref().map(|r| (f, r))) {
            Some((f, r)) if !career.kickfeed.posts.iter().any(|x| x.by == Author::Player(id) && x.fixture == Some(f.id)) => {
                let side = if Some(f.home) == p.club_id { 0 } else { 1 };
                let goals = r.goals.iter().filter(|g| g.player == id && !g.own_goal).count();
                let rating = r.players.iter().find(|x| x.id() == id).map(|x| x.6).unwrap_or(0);
                let (gf, ga) = if side == 0 { (r.home_goals, r.away_goals) } else { (r.away_goals, r.home_goals) };
                let score = super::make::fixture_score(world, f);
                let clubname = p.club_id.and_then(|c| world.club(c)).map(|c| c.short_name.clone()).unwrap_or_default();
                let ctx = [("score", score), ("club", clubname)];
                if goals > 0 {
                    (K::Goal, Tone::Proud, fill(template(K::Goal, st, &mut rng), &ctx), Some(f.id))
                } else if gf > ga && rating >= 70 {
                    (K::GreatGame, Tone::Happy, fill(template(K::GreatGame, st, &mut rng), &ctx), Some(f.id))
                } else if gf < ga {
                    (K::BadGame, Tone::Sad, fill(template(K::BadGame, st, &mut rng), &ctx), Some(f.id))
                } else if rating == 0 {
                    continue;
                } else {
                    (K::GreatGame, Tone::Neutral, fill(template(K::GreatGame, st, &mut rng), &ctx), Some(f.id))
                }
            }
            _ => {
                let kind = *rng.pick(&[K::Training, K::Family, K::Hobby, K::Training, K::Status]);
                let what = *rng.pick(&["golf", "padel", "the PlayStation", "fishing", "a good book", "cooking"]);
                let text = fill(template(kind, st, &mut rng), &[("what", what.to_string()), ("mates", String::new()), ("day", String::new())]);
                (kind, Tone::Happy, text, None)
            }
        };
        if text.contains('{') {
            continue;
        }
        let minute = 18 * 60 + rng.range_u32(0, 180) as u16;
        let mut d = Draft::new(Author::Player(id), kind, tone, text, 3).at(minute);
        if let Some(fx) = fixture {
            d = d.fixture(fx);
        }
        publish(world, career, d);
        made += 1;
    }
}

/// How big a finished match is for the feed: 0 means not worth a post.
fn bigness(world: &World, career: &Career, f: &Fixture) -> u32 {
    let Some(r) = &f.result else { return 0 };
    let (Some(h), Some(a)) = (world.club(f.home), world.club(f.away)) else { return 0 };
    let mine = world.club(career.club_id).map(|c| c.competition_id);
    let in_my_league = Some(h.competition_id) == mine || Some(a.competition_id) == mine;
    let top = h.tier == 1 && a.tier == 1;
    if !in_my_league && !top && f.kind != FixtureKind::Cup {
        return 0;
    }
    let rep = (u32::from(h.reputation) + u32::from(a.reputation)) / 2;
    let mut score = rep / 10;
    if h.rival_ids.contains(&a.id) || a.rival_ids.contains(&h.id) {
        score += 4;
    }
    // An upset: the lesser side won.
    let (win, lose) = match r.home_goals.cmp(&r.away_goals) {
        std::cmp::Ordering::Greater => (h, a),
        std::cmp::Ordering::Less => (a, h),
        _ => (h, a),
    };
    if r.home_goals != r.away_goals && lose.reputation >= win.reputation.saturating_add(18) {
        score += 4;
    }
    if r.home_goals + r.away_goals >= 6 {
        score += 2;
    }
    if in_my_league {
        score += 2;
    }
    if f.kind == FixtureKind::Cup {
        score += 1;
    }
    if score >= tune::follow::BIG_AT() {
        score
    } else {
        0
    }
}

fn big_results(world: &World, career: &mut Career) {
    if !career.kickfeed.settings.other_clubs {
        return;
    }
    let today = career.date;
    let club = career.club_id;
    let mut list: Vec<(u32, Fixture)> = career
        .season
        .fixtures
        .iter()
        .filter(|f| f.result.is_some() && f.kind != FixtureKind::Friendly && f.home != club && f.away != club)
        .filter(|f| f.date <= today && f.date.days_until(today) <= 1)
        .filter(|f| !career.kickfeed.big_done.contains(&f.id))
        .map(|f| (bigness(world, career, f), f.clone()))
        .filter(|x| x.0 > 0)
        .collect();
    list.sort_by_key(|x| std::cmp::Reverse((x.0, x.1.id)));
    let mut rng = rng_for(career, "big");
    for (_, f) in list.into_iter().take(tune::follow::BIG_A_DAY()) {
        let Some(r) = f.result.clone() else { continue };
        let score = super::make::fixture_score(world, &f);
        let winner = match r.home_goals.cmp(&r.away_goals) {
            std::cmp::Ordering::Greater => Some(f.home),
            std::cmp::Ordering::Less => Some(f.away),
            _ => r.penalties.map(|(a, b)| if a > b { f.home } else { f.away }),
        };
        let comp = world.competitions.iter().find(|c| c.id == f.competition_id).map(|c| c.name.clone()).unwrap_or_default();
        let by = match winner {
            Some(w) if rng.chance(0.6) => Author::Club(w),
            _ => world.journalists.first().map(|j| Author::Journalist(j.id)).unwrap_or(Author::Club(f.home)),
        };
        let text = match by {
            Author::Club(_) => fill(*rng.pick(&["FT | {score} 🔥", "FULL TIME. {score} 💪", "Three points! {score}"]), &[("score", score.clone())]),
            _ => fill(
                *rng.pick(&["FT in the {comp}: {score}", "Full time: {score}. What a game.", "Big result in the {comp}. {score}"]),
                &[("score", score.clone()), ("comp", comp.clone())],
            ),
        };
        let at = (f.ko() + 115).min(23 * 60 + 30);
        let mut d = Draft::new(by, K::Result, Tone::Neutral, text, 4).fixture(f.id).tag(Author::Club(f.home)).tag(Author::Club(f.away)).topic(score);
        d = if f.date == today { d.at(at) } else { d.at(8 * 60 + 15) };
        publish(world, career, d);
        career.kickfeed.big_done.push(f.id);
    }
    let n = career.kickfeed.big_done.len();
    if n > 400 {
        career.kickfeed.big_done.drain(..n - 400);
    }
}
