//! Likes and comments: the first wave when a post goes up, the fans piling
//! on or showing love, what the human player's likes, comments and posts
//! do, and the slow consequences (ignored big moments, deleted posts,
//! promises and teased signings).

use serde::{Deserialize, Serialize};

use super::make::{club_tag, out_tag, style, Style};
use super::{fans_of, name, note, publish, rules, tune, Author, Comment, Draft, FanKind, Post, PostKind as K, Tone, Words};
use crate::career::Career;
use crate::model::{Id, SquadRole, World};
use crate::pds::Kind as S;
use crate::rng::{hash_str, Rng};
use crate::talk::memory::{self, Kind as Mem};
use crate::talk::{relations, Who};

fn rng_for(career: &Career, label: &str) -> Rng {
    Rng::new(career.seed ^ hash_str(&format!("kf-react-{label}-{}", career.date)))
}

fn pick(rng: &mut Rng, a: &[&'static str]) -> &'static str {
    a[(rng.f64() * a.len() as f64) as usize % a.len()]
}

pub(crate) fn comment(career: &mut Career, post: u32, by: Author, text: String, tone: Tone, minute: u16, reply_to: Option<u32>) -> Option<u32> {
    let id = career.kickfeed.next();
    // First reactions land on the post's day; an answer to you comes now.
    let d = if reply_to.is_some() { career.date.max(career.kickfeed.post(post)?.d) } else { career.kickfeed.post(post)?.d };
    let likes = if matches!(by, Author::Fan(_)) { id.wrapping_mul(7919) % 40 } else { id.wrapping_mul(104_729) % 120 + 5 };
    career.kickfeed.post_mut(post)?.comments.push(Comment {
        id,
        by,
        text,
        d,
        minute,
        tone,
        likes,
        user_liked: false,
        like_target: 0,
        liked_by: vec![],
        reply_to,
        words: Words::Template,
    });
    Some(id)
}

/// How the fans take a post: a factor for likes.
fn fan_factor(career: &Career, p: &Post) -> f64 {
    let mood = f64::from(career.kickfeed.fan_mood) / 100.0;
    let base = match p.tone {
        Tone::Happy | Tone::Proud => 1.0 + mood.max(0.0) * 0.8,
        Tone::Sad => 0.8,
        Tone::Angry | Tone::Critical => 0.6 + (-mood).max(0.0) * 0.8,
        Tone::Funny => 1.1,
        Tone::Cryptic => 0.9,
        Tone::Neutral => 0.7,
    };
    base * if p.photo.is_some() { 1.3 } else { 1.0 }
}

/// Likes and comments in the first hours of a post.
pub fn first_wave(world: &World, career: &mut Career, id: u32) {
    let Some(p) = career.kickfeed.post(id).cloned() else { return };
    let mut rng = rng_for(career, &format!("wave-{id}"));
    let followers = f64::from(super::followers(world, career, p.by));
    let likes = followers * tune::LIKE_RATE() * (0.4 + f64::from(p.importance) / 10.0) * fan_factor(career, &p) * rng.uniform(0.6, 1.4);
    let club = career.club_id;
    let author_club = super::club_of(world, career, p.by);
    let mut named: Vec<Author> = Vec::new();
    let mut comments: Vec<(Author, String, Tone)> = Vec::new();
    // Teammates and staff of the author's club, if it is the career's club.
    if author_club == Some(club) {
        if let Some(who) = p.by.who() {
            let mates: Vec<Id> = world.squad(club).filter(|x| x.squad == SquadRole::Senior && Author::Player(x.id) != p.by).map(|x| x.id).collect();
            for m in mates {
                let rel = relations::get(world, career, Who::Player(m), who);
                let unfollowed = career.kickfeed.unfollowed.get(&Author::Player(m).key()).is_some_and(|l| l.contains(&p.by.key()));
                if unfollowed {
                    continue;
                }
                let t = world.player(m).map(|x| x.hidden.personality.clone()).unwrap_or_default();
                let chance = (f64::from(rel.trust) - 35.0) / 100.0 * (0.5 + super::f(t.sociability));
                if p.tone != Tone::Angry && rng.chance(chance.clamp(0.0, 0.7)) {
                    named.push(Author::Player(m));
                    if named.len() <= 6 && rng.chance(0.18 + super::f(t.extroversion) * 0.2) && comments.len() < 3 {
                        let line = mate_line(p.kind, p.tone, style(&t), &mut rng);
                        if !line.is_empty() {
                            comments.push((Author::Player(m), line.to_string(), Tone::Happy));
                        }
                    }
                }
            }
        }
        // The club account likes the good news.
        if matches!(p.kind, K::Goal | K::Charity | K::Baby | K::GreatGame | K::Signing) && !matches!(p.by, Author::Club(_)) {
            named.push(Author::Club(club));
        }
    }
    // Fans comment: the author's own fans, or the career club's fans when
    // someone from elsewhere is talking about them.
    let about_us = p.tags.contains(&Author::Club(club)) || p.tags.contains(&Author::User);
    let fans_club = if about_us { club } else { author_club.unwrap_or(club) };
    let fans = fans_of(world, career, fans_club);
    let n = match p.importance {
        0..=3 => rng.range_u32(0, 1),
        4..=6 => rng.range_u32(1, 2),
        _ => rng.range_u32(2, 4),
    } as usize;
    let mood = career.kickfeed.fan_mood;
    for i in 0..n.min(fans.len()) {
        let fan = fans[(rng.range_u32(0, fans.len() as u32 - 1) as usize + i) % fans.len()];
        if Author::Fan(fan) == p.by {
            continue;
        }
        let kind = career.kickfeed.fans.iter().find(|f| f.id == fan).map(|f| f.kind).unwrap_or(FanKind::Optimist);
        let (line, tone) = fan_reply(p.kind, p.tone, mood, kind, &mut rng);
        if line.is_empty() || comments.iter().any(|c| c.0 == Author::Fan(fan) || c.1 == line) {
            continue;
        }
        let line = line.replace("{out}", &out_tag(world, career)).replace("{tag}", &club_tag(world, club));
        comments.push((Author::Fan(fan), line, tone));
    }
    // A journalist asks about a rant or a leak.
    if matches!(p.kind, K::Rant) {
        if let Some(j) = super::make::pick_journalist(world, &mut rng) {
            let line = pick(&mut rng, &["Would you like to expand on this? DMs open.", "Is this about the manager? 👀", "Interesting. Who is this aimed at?"]);
            comments.push((Author::Journalist(j), line.into(), Tone::Neutral));
        }
    }
    let minute = p.minute;
    if let Some(post) = career.kickfeed.post_mut(id) {
        post.fan_likes = likes as u32;
        for a in named {
            if !post.likes.contains(&a) {
                post.likes.push(a);
            }
        }
    }
    for (i, (by, text, tone)) in comments.into_iter().enumerate() {
        comment(career, id, by, text, tone, (minute + 5 + 9 * i as u16).min(23 * 60 + 59), None);
    }
}

/// After the AI rewords a post and its tone changed: the likes and the fans'
/// first comments were made for the old words, so they follow the new ones.
pub(crate) fn after_rewording(world: &World, career: &mut Career, id: u32, old: Tone) {
    let Some(p) = career.kickfeed.post(id).cloned() else { return };
    if p.tone == old {
        return;
    }
    let mut before = p.clone();
    before.tone = old;
    let ratio = fan_factor(career, &p) / fan_factor(career, &before).max(0.01);
    let mood = career.kickfeed.fan_mood;
    let out = out_tag(world, career);
    let tag = club_tag(world, career.club_id);
    let mut rng = rng_for(career, &format!("reword-{id}"));
    let kinds: Vec<(u32, FanKind)> = career.kickfeed.fans.iter().map(|f| (f.id, f.kind)).collect();
    let Some(post) = career.kickfeed.post_mut(id) else { return };
    post.fan_likes = (f64::from(post.fan_likes) * ratio).round() as u32;
    for c in post.comments.iter_mut().filter(|c| c.reply_to.is_none() && c.words == Words::Template && !c.user_liked) {
        let Author::Fan(f) = c.by else { continue };
        let kind = kinds.iter().find(|k| k.0 == f).map(|k| k.1).unwrap_or(FanKind::Optimist);
        let (line, tone) = fan_reply(p.kind, p.tone, mood, kind, &mut rng);
        if !line.is_empty() {
            c.text = line.replace("{out}", &out).replace("{tag}", &tag);
            c.tone = tone;
        }
    }
}

fn mate_line(kind: K, tone: Tone, s: Style, rng: &mut Rng) -> &'static str {
    match (kind, tone) {
        (K::Goal | K::GreatGame, _) => pick(rng, &["Machine 🔥", "What a player 👏", "Get in bro!!", "Carried us today 😂🐐", "🔥🔥🔥"]),
        (K::Baby, _) => pick(rng, &["Congrats bro ❤️", "Welcome to the world little one 👶", "Massive congratulations to you both 🙏"]),
        (K::Injury | K::BadGame, _) => pick(rng, &["Back stronger 💪", "We go again brother", "Heads up, we need you ❤️"]),
        (K::NightOut | K::Social, _) => match s {
            Style::Joker => pick(rng, &["Who invited this guy 😂", "You still owe me dinner 😅", "Worst dancer in the squad 😂"]),
            _ => pick(rng, &["Good times 🙌", "Great night lads", "Again next week? 😄"]),
        },
        (K::Training, _) => pick(rng, &["Animal 💪", "Leave some for the rest of us 😂", "Respect 👏"]),
        (_, Tone::Sad | Tone::Cryptic) => pick(rng, &["You good bro? 🙏", "Here if you need me ❤️", ""]),
        _ => "",
    }
}

fn fan_reply(kind: K, tone: Tone, mood: i8, fan: FanKind, rng: &mut Rng) -> (&'static str, Tone) {
    match (kind, tone) {
        (K::Goal | K::GreatGame, _) => {
            (pick(rng, &["Our player 🔥", "Give him a new contract NOW", "Best signing in years 👏", "Get in!!! ⚽", "Ballon d'Or incoming 😂"]), Tone::Happy)
        }
        (K::BadGame, _) => {
            if mood < 0 || fan == FanKind::Doomer {
                (
                    pick(
                        rng,
                        &[
                            "Shocking performance. Not good enough.",
                            "Apologise to the fans who paid to watch that",
                            "Get him out of the starting XI",
                            "Words are cheap. Show it on the pitch.",
                        ],
                    ),
                    Tone::Angry,
                )
            } else {
                (pick(rng, &["Bad day at the office. Bounce back 💪", "We're with you. Next game.", "Happens to the best."]), Tone::Neutral)
            }
        }
        (K::NightOut, _) => {
            if mood < 0 {
                (pick(rng, &["Partying after that?? Unreal.", "Maybe train as hard as you party", "Priorities 🙄"]), Tone::Angry)
            } else {
                (pick(rng, &["Enjoy it lads, you deserve it 🍻", "Living the life 😎", "Save some energy for Saturday!"]), Tone::Happy)
            }
        }
        (K::Cryptic | K::Dropped, _) => (
            pick(rng, &["What does this mean?? 👀", "Is he leaving? 😳", "Someone tell the manager to play him", "Stay strong ❤️", "Agent's been busy I see"]),
            Tone::Cryptic,
        ),
        (K::Rant, _) => (pick(rng, &["Delete this 😬", "Finally someone says it", "Not the way to go about it", "Screenshot taken 📸"]), Tone::Cryptic),
        (K::Baby | K::Charity | K::Family, _) => (pick(rng, &["Lovely ❤️", "Class act 👏", "Congratulations!! 🎉", "This is why we love him"]), Tone::Happy),
        (K::Signing, _) => {
            (pick(rng, &["WELCOME 🔥🔥", "What a signing!!", "Never heard of him but welcome 😂", "Big statement from the club 💪"]), Tone::Happy)
        }
        (K::Result, Tone::Happy) => (pick(rng, &["Get in!! 🔥", "Big win 💪", "Up the lads!!", "Brilliant from start to finish"]), Tone::Happy),
        (K::Result, Tone::Sad) => {
            if mood <= super::tune::mood::OUT() || (fan == FanKind::Doomer && mood < 0) {
                (pick(rng, &["Not good enough.", "Same old story.", "#{out}", "Changes needed. Now.", "Embarrassing"]), Tone::Angry)
            } else if mood >= 20 {
                (pick(rng, &["Unlucky. On to the next one.", "Not our day. Still behind the lads 💪", "Bad day at the office."]), Tone::Sad)
            } else {
                (pick(rng, &["Not good enough today.", "Gutted.", "Need a reaction next game."]), Tone::Critical)
            }
        }
        (K::Matchday, _) => (pick(rng, &["Come on lads!! 💪", "Big performance today please 🙏", "Let's go! #{tag}", "Predict: 2-1 us"]), Tone::Happy),
        (K::MindGames | K::Gloat, _) => (pick(rng, &["Talk is cheap 🙄", "Who even asked?", "Save it for the pitch", "Bitter much? 😂"]), Tone::Angry),
        (K::Praise | K::Thanks, _) => (pick(rng, &["Love this manager ❤️", "This is what we want to hear 👏", "Class"]), Tone::Happy),
        (K::Tease, _) => (pick(rng, &["👀👀👀", "Don't tease us like this!", "Who is it?? 😳", "Please be a striker 🙏"]), Tone::Happy),
        (K::ReplyCritics, _) => {
            if mood < -20 {
                (pick(rng, &["Results do the talking. Yours aren't.", "Bold words. #{out}", "Less talking, more winning"]), Tone::Angry)
            } else {
                (pick(rng, &["Well said 👏", "Tell them 💪", "Back the manager"]), Tone::Happy)
            }
        }
        _ => ("", Tone::Neutral),
    }
}

/// Fans react to a player's bad game: when they are fed up they pile on
/// and he may be rattled; when things are going well they back him.
pub fn pile_on(world: &World, career: &mut Career, post: u32, player: Id) {
    let mut rng = rng_for(career, &format!("pile-{post}"));
    let fans = fans_of(world, career, career.club_id);
    if career.kickfeed.fan_mood >= 25 {
        let lines = ["One off day. We go again 💪", "Still our player ❤️", "Happens to everyone. Bounce back.", "Heads up, you'll be fine"];
        for i in 0..2.min(fans.len()) {
            let fan = fans[(i * 3 + rng.range_u32(0, 2) as usize) % fans.len()];
            let line = pick(&mut rng, &lines).to_string();
            comment(career, post, Author::Fan(fan), line, Tone::Happy, 23 * 60, None);
        }
        return;
    }
    let lines = [
        "Get him out of my club",
        "Worst performance I've seen in years",
        "Don't bother turning up next week",
        "Absolute passenger",
        "Embarrassing. Every single week.",
    ];
    for i in 0..3.min(fans.len()) {
        let fan = fans[(i * 3 + rng.range_u32(0, 2) as usize) % fans.len()];
        let line = pick(&mut rng, &lines).to_string();
        comment(career, post, Author::Fan(fan), line, Tone::Angry, 23 * 60, None);
    }
    if let Some(p) = world.player(player) {
        crate::career::pds::try_put(world, career, p, S::Rattled, 1.0, "fans piled on him on Kickfeed after a bad game", None, &format!("kf-pile-{post}"));
    }
}

/// Fans show love after a great game: a lift for the confident.
pub fn fan_love(world: &World, career: &mut Career, post: u32, player: Id) {
    if let Some(p) = career.kickfeed.post_mut(post) {
        p.fan_likes = p.fan_likes * 3 / 2 + 200;
    }
    if let Some(p) = world.player(player) {
        crate::career::pds::try_put(world, career, p, S::ConfidenceBoost, 0.8, "the fans' love on Kickfeed", None, &format!("kf-love-{post}"));
    }
}

// ------------------------------------------------------------ the day

pub fn daily(world: &World, career: &mut Career) {
    let today = career.date;
    // (The fan mood drifts in `supporters::daily_fan_mood`, every day.)
    // Posts keep collecting likes for a day.
    for p in career.kickfeed.posts.iter_mut().filter(|p| p.d.days_until(today) == 1 && p.deleted.is_none() && !p.draft) {
        p.fan_likes += p.fan_likes / 4;
    }
    // Your comments keep collecting likes for two days.
    for p in career.kickfeed.posts.iter_mut().filter(|p| p.deleted.is_none()) {
        for c in p.comments.iter_mut().filter(|c| c.by == Author::User && c.like_target > c.likes) {
            let age = c.d.days_until(today);
            c.likes = if age >= 2 { c.like_target } else { c.likes.max(c.like_target * 4 / 5) };
        }
    }
    deleted_rants(world, career);
    ignored_moments(world, career);
    drafts(world, career);
}

/// Yesterday's rants are deleted; the fans kept screenshots.
fn deleted_rants(world: &World, career: &mut Career) {
    let today = career.date;
    let rants: Vec<(u32, Author, String)> = career
        .kickfeed
        .posts
        .iter()
        // Only other people's rants: yours stay up until you delete them.
        .filter(|p| p.kind == K::Rant && p.by != Author::User && p.deleted.is_none() && p.d.days_until(today) >= 1)
        .map(|p| (p.id, p.by, p.text.clone()))
        .collect();
    for (id, by, text) in rants {
        if let Some(p) = career.kickfeed.post_mut(id) {
            p.deleted = Some(today);
        }
        let fans = fans_of(world, career, career.club_id);
        if let Some(&fan) = fans.get(2).or(fans.first()) {
            let h = super::handle(world, career, by);
            let d = Draft::new(Author::Fan(fan), K::Sleuth, Tone::Cryptic, format!("📸 {h} deleted this, but the internet never forgets: \"{text}\""), 6)
                .at(9 * 60 + 40)
                .tag(by)
                .hint(S::Frustrated)
                .topic("a deleted post screenshotted by fans");
            publish(world, career, d);
        }
        if career.seat.manager && own_player(world, career, by).is_some() {
            let n = name(world, career, by);
            career.message("Media officer", &format!("{n} deleted a post"), format!("{n} posted an angry message late last night and deleted it this morning. Fans have screenshots and the press are asking about it. You may want a word with him."));
        }
    }
}

/// Own players' big moments the player never reacted to.
fn ignored_moments(world: &World, career: &mut Career) {
    let today = career.date;
    let club = career.club_id;
    let due: Vec<(u32, Author)> = career
        .kickfeed
        .posts
        .iter()
        .filter(|p| !p.settled && p.importance >= tune::BIG_MOMENT() && p.d.days_until(today) >= tune::IGNORE_DAYS() && matches!(p.by, Author::Player(_)))
        .filter(|p| !matches!(p.kind, K::Rant | K::Cryptic | K::Dropped))
        .map(|p| (p.id, p.by))
        .collect();
    for (id, by) in due {
        let reacted = career.kickfeed.post(id).is_some_and(|p| p.liked_by_user() || p.comments.iter().any(|c| c.by == Author::User));
        if let Some(p) = career.kickfeed.post_mut(id) {
            p.settled = true;
        }
        let Author::Player(pid) = by else { continue };
        if reacted || world.player(pid).is_none_or(|p| p.club_id != Some(club)) {
            continue;
        }
        relations::adjust(career, Who::Player(pid), Who::User, i32::from(tune::react::IGNORED_TRUST()), 0, 0);
        memory::remember(career, Who::Player(pid), Mem::Ignored, &[Who::User], "boss ignored my big moment on Kickfeed", -1, 3);
    }
}

/// Teased signings: did one arrive in time? (Runs every day, see
/// [`super::daily_always`].)
pub(crate) fn pledges(world: &World, career: &mut Career) {
    let today = career.date;
    let club = career.club_id;
    let due: Vec<super::Pledge> = career.kickfeed.pledges.iter().filter(|p| p.kind == "tease").cloned().collect();
    for pl in due {
        let signed = career.news.items.iter().any(|n| {
            n.category == crate::career::news::Category::Transfer
                && n.date >= pl.d
                && n.id >= pl.news_from
                && n.clubs.contains(&club)
                && n.players.iter().any(|x| world.player(*x).is_some_and(|p| p.club_id == Some(club)))
        });
        if signed {
            career.kickfeed.pledges.retain(|x| x.post != pl.post);
            crate::career::supporters::nudge_fan_mood(career, tune::own::TEASE_KEPT());
            crate::career::supporters::on_pledge(career, club, true, "delivered the teased signing");
            note(career, pl.post, "The signing you teased arrived. The fans are delighted.".into());
        } else if pl.d.days_until(today) >= tune::own::TEASE_DAYS() {
            career.kickfeed.pledges.retain(|x| x.post != pl.post);
            crate::career::supporters::nudge_fan_mood(career, tune::own::TEASE_BROKEN());
            crate::career::supporters::on_pledge(career, club, false, "teased a signing that never arrived");
            crate::career::pds::put_manager(career, S::CredibilityHit, "teased a signing on Kickfeed that never came");
            note(career, pl.post, "Two weeks on, no signing. Fans are asking where it is.".into());
        }
    }
}

/// Club announcements nobody approved go out after a day.
fn drafts(world: &World, career: &mut Career) {
    let today = career.date;
    let due: Vec<u32> = career.kickfeed.posts.iter().filter(|p| p.draft && p.d.days_until(today) >= 1).map(|p| p.id).collect();
    for id in due {
        let _ = approve(world, career, id);
    }
}

// ------------------------------------------------------------ the human player

/// The tone of a comment the human player writes.
#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum Say {
    Praise,
    Support,
    Banter,
    Criticise,
    Neutral,
}

/// The kind of post the human player writes.
#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum OwnKind {
    Status,
    Praise,
    ReplyCritics,
    Thanks,
    Tease,
    Criticise,
}

pub(crate) fn own_player(world: &World, career: &Career, a: Author) -> Option<Id> {
    match a {
        Author::Player(p) if world.player(p).is_some_and(|x| x.club_id == Some(career.club_id)) => Some(p),
        _ => None,
    }
}

/// Likes (or unlikes) a post. Returns a line on what it did, if anything.
/// What a like does counts once per post: liking it again after unliking
/// it changes nothing more.
pub fn like(world: &World, career: &mut Career, id: u32) -> Result<Option<String>, String> {
    let p = career.kickfeed.post(id).cloned().ok_or("That post is gone.")?;
    if p.deleted.is_some() {
        return Err("That post was deleted.".into());
    }
    if p.liked_by_user() {
        if let Some(x) = career.kickfeed.post_mut(id) {
            x.likes.retain(|a| *a != Author::User);
        }
        return Ok(None);
    }
    if let Some(x) = career.kickfeed.post_mut(id) {
        x.likes.push(Author::User);
    }
    // What a like says.
    let mut said = None;
    if let Some(pid) = own_player(world, career, p.by) {
        if rules::once(career, id, "like") {
            let big = p.importance >= tune::BIG_MOMENT();
            let first_like = !career.kickfeed.posts.iter().any(|x| x.id != id && x.by == p.by && x.liked_by_user() && x.d.days_until(career.date) <= 3);
            if first_like {
                rules::trust(career, p.by, i32::from(if big { tune::react::LIKE_BIG_TRUST() } else { tune::react::LIKE_TRUST() }));
            }
            if matches!(p.tone, Tone::Sad | Tone::Cryptic) {
                rules::morale(career, pid, 1);
            }
            if p.kind == K::Rant {
                career.extra.discipline.standard = (career.extra.discipline.standard - 2.0).max(0.0);
            }
        }
        if p.kind == K::Rant {
            said = Some("Liking a player's rant reads as agreeing with him. The rest of the dressing room noticed.".to_string());
        }
    }
    let author_club = super::club_of(world, career, p.by);
    if matches!(p.kind, K::Gloat | K::MindGames) && author_club != Some(career.club_id) {
        if rules::once(career, id, "like-dig") {
            rules::fans(career, tune::react::LIKED_A_DIG());
        }
        said = Some("You liked a rival's dig at your own club. The fans are not amused.".into());
    }
    if p.tone == Tone::Critical {
        for t in &p.tags {
            if own_player(world, career, *t).is_some() {
                if rules::once(career, id, &format!("like-crit-{}", t.key())) {
                    rules::trust(career, *t, i32::from(tune::react::LIKED_CRITICISM()));
                }
                said = Some(format!("{} saw you liked a post criticising him.", name(world, career, *t)));
            }
        }
    }
    Ok(said)
}

/// The human player comments on a post. The author may answer. What a
/// comment does goes through [`rules`]: today's caps per person, once per
/// post for the lasting effects, and the rules for swearing and the officials.
pub fn comment_on(world: &World, career: &mut Career, id: u32, text: &str, say: Say) -> Result<String, String> {
    let text = rules::text_ok(text)?;
    let p = career.kickfeed.post(id).cloned().ok_or("That post is gone.")?;
    if p.deleted.is_some() {
        return Err("That post was deleted.".into());
    }
    let minute = crate::career::agenda::minute(career);
    let reading = rules::read(text);
    let tone = match say {
        _ if reading.abuse.is_some() => Tone::Angry,
        Say::Praise => Tone::Proud,
        Say::Support => Tone::Sad,
        Say::Banter => Tone::Funny,
        Say::Criticise => Tone::Critical,
        Say::Neutral => Tone::Neutral,
    };
    let cid = {
        let cid = career.kickfeed.next();
        let today = career.date;
        let post = career.kickfeed.post_mut(id).ok_or("That post is gone.")?;
        post.comments.push(Comment {
            id: cid,
            by: Author::User,
            text: text.to_string(),
            d: today,
            minute,
            tone,
            likes: 0,
            user_liked: false,
            like_target: 0,
            liked_by: vec![],
            reply_to: None,
            words: Words::Template,
        });
        cid
    };
    user_comment_wave(world, career, id, cid, &[]);
    let mut said: Vec<String> = Vec::new();
    let targets = rules::targets(world, career, &p, None, &[]);
    rules::apply_words(world, career, &reading, &targets, false, &mut said);
    let mut out = "Comment posted.".to_string();
    let Some(pid) = own_player(world, career, p.by) else {
        // A rival manager or a journalist.
        if matches!(p.kind, K::MindGames | K::Gloat) && super::club_of(world, career, p.by) != Some(career.club_id) {
            let land = say != Say::Criticise || crate::rng::Rng::new(career.seed ^ u64::from(cid)).chance(0.5);
            if rules::once(career, id, "reply-dig") {
                rules::fans(career, if land { 4 } else { -3 });
                if let Some(club) = super::club_of(world, career, p.by) {
                    if say == Say::Criticise {
                        crate::career::pds::put_team(career, club, S::RivalFiredUp, 1.0, "the other manager answered back on Kickfeed");
                    }
                }
                out = if land { "The fans loved your reply.".into() } else { "Your reply backfired a little: the fans think you rose to the bait.".into() };
            } else {
                out = "You already answered him. Going on about it changes nothing.".into();
            }
        }
        said.insert(0, out);
        return Ok(said.join(" "));
    };
    let (trust, mood) = match say {
        Say::Praise => tune::react::PRAISE(),
        Say::Support => tune::react::SUPPORT(),
        Say::Banter => tune::react::BANTER(),
        Say::Criticise => tune::react::CRITICISE(),
        Say::Neutral => (0, 0),
    };
    rules::trust(career, p.by, i32::from(trust));
    rules::morale(career, pid, mood);
    let player = world.player(pid).cloned();
    let who = Who::Player(pid);
    match say {
        Say::Praise => {
            if rules::once(career, id, "comment-praise") {
                memory::remember(career, who, Mem::Praise, &[Who::User], "praised in public on Kickfeed", 2, 4);
            }
            if let Some(pl) = &player {
                if p.importance >= 6 {
                    crate::career::pds::try_put(
                        world,
                        career,
                        pl,
                        S::ConfidenceBoost,
                        0.9,
                        "your public praise on Kickfeed",
                        Some("you".into()),
                        &format!("kf-praise-{id}"),
                    );
                }
            }
            out = "He'll appreciate that.".into();
        }
        Say::Support => {
            if rules::once(career, id, "comment-support") {
                memory::remember(career, who, Mem::Praise, &[Who::User], "backed in public when down", 2, 4);
            }
            out = "He'll appreciate that.".into();
            // A kind word in public can ease what is on his mind (one try a post).
            if let (Some(pl), Some(h)) = (&player, p.hint) {
                if matches!(h, S::Homesick | S::Frustrated | S::FamilyWorries | S::Burnout | S::Distracted) && rules::once(career, id, "support-ease") {
                    let mut rng = crate::rng::Rng::new(career.seed ^ u64::from(id) ^ 77);
                    if rng.chance(0.35) {
                        crate::career::pds::clear(career, pl.id, h, "your support on Kickfeed");
                        out = "He took your support to heart. Something seems to have lifted.".into();
                    }
                }
            }
        }
        Say::Criticise => {
            if rules::once(career, id, "comment-criticise") {
                memory::remember(career, who, Mem::Criticism, &[Who::User], "criticised in public on Kickfeed", -4, 7);
                if let Some(pl) = &player {
                    let resilient = pl.hidden.personality.resilience >= 65;
                    let k = if resilient { S::PointToProve } else { S::Frustrated };
                    crate::career::pds::put(world, career, pl, k, 1.0, "criticised in public on Kickfeed", Some("you".into()));
                }
                career.talk.add(
                    career.date,
                    crate::talk::facts::Draft::new(
                        crate::talk::Topic::Media,
                        crate::talk::Scope::Public,
                        2,
                        format!("The manager criticised {} in public on Kickfeed.", player.as_ref().map(|p| p.person.full_name()).unwrap_or_default()),
                    )
                    .about(who)
                    .about(Who::User)
                    .club(career.club_id),
                );
            }
            out = "Public criticism stings. He and the dressing room will remember it; the press will ask about it.".into();
        }
        _ => {}
    }
    // He answers.
    if let Some(pl) = &player {
        let mut rng = crate::rng::Rng::new(career.seed ^ u64::from(cid) ^ 99);
        let reply = if reading.abuse.is_some() {
            pick(&mut rng, &["Wow. In public, boss?", "Not the way to speak to your players.", "..."])
        } else {
            match say {
                Say::Praise | Say::Support => pick(&mut rng, &["Thanks boss 🙏", "Means a lot gaffer ❤️", "Appreciate you boss 💪", "🙏🙏"]),
                Say::Banter => pick(&mut rng, &["😂😂 Fair", "You can't talk boss 😂", "Haha ok ok 😅"]),
                Say::Criticise => {
                    if pl.hidden.personality.temperament < 40 {
                        pick(&mut rng, &["Could've said that to my face.", "Nice. Very professional.", "Okay."])
                    } else {
                        pick(&mut rng, &["Understood. I'll do better.", "Heard you boss.", ""])
                    }
                }
                Say::Neutral => pick(&mut rng, &["👍", "Thanks boss", ""]),
            }
        };
        if !reply.is_empty() {
            let rid = comment(career, id, p.by, reply.to_string(), Tone::Neutral, minute.saturating_add(12).min(23 * 60 + 59), Some(cid));
            if let (Some(rid), true) = (rid, career.kickfeed.settings.ai_words) {
                if let Some(c) = career.kickfeed.post_mut(id).and_then(|x| x.comments.iter_mut().find(|c| c.id == rid)) {
                    c.words = Words::Wanted;
                }
            }
        }
    }
    said.insert(0, out);
    Ok(said.join(" "))
}

/// Likes a comment.
pub fn like_comment(career: &mut Career, post: u32, comment: u32) -> Result<(), String> {
    let c = career.kickfeed.post_mut(post).and_then(|p| p.comments.iter_mut().find(|c| c.id == comment)).ok_or("That comment is gone.")?;
    c.user_liked = !c.user_liked;
    if c.user_liked {
        c.likes += 1;
    } else {
        c.likes = c.likes.saturating_sub(1);
    }
    Ok(())
}

/// The human player posts. Returns the new post's id and what it did.
pub fn post(world: &World, career: &mut Career, kind: OwnKind, text: &str, tags: Vec<Author>, photo: bool) -> Result<(u32, String), String> {
    let text = rules::text_ok(text)?;
    rules::burst(career)?;
    let minute = crate::career::agenda::minute(career);
    // Swearing, or going after the referee, makes it a rant.
    let reading = rules::read(text);
    let (pk, tone, imp) = match kind {
        _ if reading.rant() => (K::Rant, Tone::Angry, 7),
        OwnKind::Status => (K::Status, Tone::Neutral, 4),
        OwnKind::Praise => (K::Praise, Tone::Proud, 5),
        OwnKind::ReplyCritics => (K::ReplyCritics, Tone::Angry, 5),
        OwnKind::Thanks => (K::Thanks, Tone::Happy, 4),
        OwnKind::Tease => (K::Tease, Tone::Happy, 6),
        OwnKind::Criticise => (K::Status, Tone::Critical, 5),
    };
    // Tagged people show in the words, the way a real post would read.
    let mut full = text.to_string();
    for t in &tags {
        let h = super::handle(world, career, *t);
        if !full.to_lowercase().contains(&h.to_lowercase()) && full.chars().count() + h.chars().count() < 280 {
            full = format!("{full} {h}");
        }
    }
    let text = full.as_str();
    let mut d = Draft::new(Author::User, pk, tone, text, imp).at(minute).topic(text);
    for t in &tags {
        d = d.tag(*t);
    }
    if photo {
        d = d.photo(Author::User, "candid", "the manager standing on the touchline of the training ground, arms folded, watching a session, overcast daylight");
    }
    let id = publish(world, career, d);
    let mut said: Vec<String> = Vec::new();
    let mut rng = crate::rng::Rng::new(career.seed ^ u64::from(id) ^ 0x5eed);
    match kind {
        OwnKind::Praise | OwnKind::Criticise => {
            let (trust, mood) = if kind == OwnKind::Praise { tune::own::PRAISE() } else { tune::own::CRITICISE() };
            for t in &tags {
                let Some(pid) = own_player(world, career, *t) else { continue };
                rules::trust(career, *t, i32::from(trust));
                rules::morale(career, pid, mood);
                if let Some(pl) = world.player(pid) {
                    if kind == OwnKind::Praise {
                        memory::remember(career, Who::Player(pid), Mem::Praise, &[Who::User], "praised by the boss on Kickfeed", 2, 4);
                        crate::career::pds::try_put(
                            world,
                            career,
                            pl,
                            S::ConfidenceBoost,
                            1.0,
                            "praised by you on Kickfeed",
                            Some("you".into()),
                            &format!("kf-own-{id}"),
                        );
                    } else {
                        memory::remember(career, Who::Player(pid), Mem::Criticism, &[Who::User], "called out by the boss on Kickfeed", -4, 7);
                        let k = if pl.hidden.personality.resilience >= 65 { S::PointToProve } else { S::Frustrated };
                        crate::career::pds::put(world, career, pl, k, 1.0, "called out by you on Kickfeed", Some("you".into()));
                    }
                }
                said.push(if kind == OwnKind::Praise {
                    format!("{} will appreciate being praised in public.", name(world, career, *t))
                } else {
                    format!("{} won't forget being called out in public.", name(world, career, *t))
                });
            }
            rules::fans(career, if kind == OwnKind::Criticise { -2 } else { 2 });
        }
        OwnKind::Thanks => {
            let recent = career.kickfeed.thanked.is_some_and(|d| d.days_until(career.date) < tune::own::THANKS_EVERY());
            if !recent {
                rules::fans(career, tune::own::THANKS());
                career.kickfeed.thanked = Some(career.date);
                said.push("The fans appreciate it.".into());
            } else {
                said.push("You thanked them only the other day; it doesn't land the same twice.".into());
            }
        }
        OwnKind::ReplyCritics => {
            let lands = rng.chance(tune::own::REPLY_LANDS() + f64::from(career.kickfeed.fan_mood) / 300.0);
            rules::fans(career, if lands { tune::own::REPLY().0 } else { tune::own::REPLY().1 });
            said.push(if lands { "Your reply landed well." } else { "Your reply backfired: some fans think you can't take criticism." }.into());
        }
        OwnKind::Tease => {
            let open = career.kickfeed.pledges.iter().any(|p| p.kind == "tease");
            if !open {
                rules::fans(career, tune::own::TEASE());
            }
            rules::pledge_signing(career, id, &mut said);
        }
        OwnKind::Status => {}
    }
    // A public promise to win the next match.
    if reading.promise {
        rules::pledge_win(career, id, &mut said);
    }
    // Swearing, the officials and the board.
    let at: Vec<Author> = tags.iter().copied().filter(|t| own_player(world, career, *t).is_some()).collect();
    rules::apply_words(world, career, &reading, &at, true, &mut said);
    // Followers.
    let gain = (career.kickfeed.post(id).map(|p| p.fan_likes).unwrap_or(0) / 8).max(10);
    career.kickfeed.followers += gain;
    Ok((id, if said.is_empty() { "Posted.".into() } else { said.join(" ") }))
}

/// Approves a club announcement (or it goes out on its own after a day).
pub fn approve(world: &World, career: &mut Career, id: u32) -> Result<String, String> {
    let now = crate::career::agenda::minute(career);
    let p = career.kickfeed.post_mut(id).ok_or("That post is gone.")?;
    if !p.draft {
        return Err("That has already gone out.".into());
    }
    p.draft = false;
    p.minute = p.minute.max(now);
    p.d = career.date.max(p.d);
    first_wave(world, career, id);
    Ok("The club's announcement is out.".into())
}

/// Edits a club announcement before it goes out.
pub fn edit_draft(career: &mut Career, id: u32, text: &str) -> Result<(), String> {
    let p = career.kickfeed.post_mut(id).ok_or("That post is gone.")?;
    if !p.draft {
        return Err("That has already gone out.".into());
    }
    let t = text.trim();
    if t.is_empty() || t.chars().count() > 280 {
        return Err("Between 1 and 280 characters, please.".into());
    }
    p.text = t.to_string();
    p.words = Words::Template;
    Ok(())
}

/// Deletes one of the human player's own posts (or a club draft).
pub fn delete(career: &mut Career, id: u32) -> Result<(), String> {
    let today = career.date;
    let p = career.kickfeed.post_mut(id).ok_or("That post is gone.")?;
    if p.by != Author::User && !p.draft {
        return Err("You can only delete your own posts.".into());
    }
    if p.draft {
        career.kickfeed.posts.retain(|x| x.id != id);
    } else {
        // The fans saw it: a promise or a teased signing stands after the
        // post is gone, so deleting it is no way out.
        p.deleted = Some(today);
    }
    Ok(())
}

/// What the staff make of a post: they may read a hidden state into it.
pub fn ask_staff(world: &World, career: &mut Career, id: u32) -> Result<String, String> {
    let p = career.kickfeed.post(id).cloned().ok_or("That post is gone.")?;
    let Some(pid) = own_player(world, career, p.by).or_else(|| p.tags.iter().find_map(|t| own_player(world, career, *t))) else {
        return Err("Your staff only read your own players' posts.".into());
    };
    if p.asked {
        return Err("You already asked about this one.".into());
    }
    if let Some(x) = career.kickfeed.post_mut(id) {
        x.asked = true;
    }
    let staff = world
        .club_staff(career.club_id)
        .filter(|s| matches!(s.role, crate::model::StaffRole::AssistantManager | crate::model::StaffRole::Coach))
        .max_by_key(|s| s.attributes.man_management)
        .map(|s| (s.person.full_name(), s.attributes.man_management));
    let (who, skill) = staff.unwrap_or_else(|| ("Your assistant".into(), 50));
    let him = world.player(pid).map(|x| x.person.first_name.clone()).unwrap_or_default();
    let Some(hint) = p.hint else {
        return Ok(format!("{who}: \"Nothing in it, I think. {him} is just being {him}.\""));
    };
    let mut rng = crate::rng::Rng::new(career.seed ^ u64::from(id) ^ 0xa5);
    let chance = tune::READ_BASE() + tune::READ_SKILL() * f64::from(skill) / 100.0;
    if !rng.chance(chance) {
        return Ok(format!("{who}: \"Hard to say. Could be nothing, could be something. I'll keep an eye on {him}.\""));
    }
    let def = crate::pds::def(hint);
    let revealed = crate::career::pds::reveal(career, pid, &format!("{who} read his Kickfeed post"), true);
    let line = match hint {
        S::Homesick => format!("I think {him} is homesick. He's been quiet at the training ground too."),
        S::Frustrated => format!("{him} is frustrated. Probably about his minutes. Worth a word."),
        S::WantsOut | S::Unsettled => "I'd be careful. That reads like a lad thinking about a move.".to_string(),
        S::FamilyWorries => format!("Something is going on at home for {him}. Go gently."),
        S::Distracted => format!("{him}'s mind is elsewhere at the moment."),
        S::Hungover => "He was out the night before a game. You'll see it in his legs.".to_string(),
        S::Feud => "There's bad blood between those two. It started on the training ground.".to_string(),
        S::Burnout => format!("{him} is running on empty. He needs a rest."),
        _ => format!("I'd say {him} is {}.", def.name.to_lowercase()),
    };
    let tail = if revealed.is_empty() { String::new() } else { " (now in Player states)".to_string() };
    Ok(format!("{who}: \"{line}\"{tail}"))
}

/// Your comment on a post gathers likes like anyone's: fans who read the
/// post like it more when it says what they feel (praise when they are
/// happy, criticism when they are angry), and the author and his teammates
/// may like it too if they think well of you. `ai_likers` are people the
/// AI's verdict said liked it. Likes arrive over a day or two.
pub fn user_comment_wave(world: &World, career: &mut Career, post: u32, cid: u32, ai_likers: &[Author]) {
    let Some(p) = career.kickfeed.post(post).cloned() else { return };
    let Some(c) = p.comments.iter().find(|c| c.id == cid).cloned() else { return };
    let mut rng = rng_for(career, &format!("ucw-{cid}"));
    let reach = f64::from(super::followers(world, career, p.by));
    let mine = f64::from(career.kickfeed.followers);
    let mood = f64::from(career.kickfeed.fan_mood) / 100.0;
    let tone = match c.tone {
        Tone::Proud | Tone::Happy => 1.0 + mood.max(0.0) * 0.6,
        Tone::Sad => 0.9,
        Tone::Funny => 1.15,
        Tone::Critical | Tone::Angry => 0.5 + (-mood).max(0.0) * 1.0,
        Tone::Cryptic | Tone::Neutral => 0.7,
    };
    let target = (reach * tune::COMMENT_REACH() + mine * tune::COMMENT_OWN()) * tone * rng.uniform(0.6, 1.4);
    let mut named: Vec<Author> = ai_likers.iter().copied().filter(|a| *a != Author::User).collect();
    if !matches!(c.tone, Tone::Critical | Tone::Angry) {
        if let Some(who) = p.by.who() {
            let rel = relations::get(world, career, who, Who::User);
            if p.by != Author::User && rng.chance(((f64::from(rel.trust) - 30.0) / 60.0).clamp(0.05, 0.85)) && !named.contains(&p.by) {
                named.push(p.by);
            }
        }
        // Teammates of the author, at your club, who rate you.
        if super::club_of(world, career, p.by) == Some(career.club_id) {
            let mates: Vec<Id> = world.squad(career.club_id).filter(|x| x.squad == SquadRole::Senior && Author::Player(x.id) != p.by).map(|x| x.id).collect();
            for m in mates {
                let rel = relations::get(world, career, Who::Player(m), Who::User);
                if named.len() < 6 && rng.chance(((f64::from(rel.trust) - 45.0) / 200.0).clamp(0.0, 0.25)) {
                    named.push(Author::Player(m));
                }
            }
        }
    }
    let target = (target.round() as u32).max(named.len() as u32);
    if let Some(x) = career.kickfeed.post_mut(post).and_then(|x| x.comments.iter_mut().find(|x| x.id == cid)) {
        x.like_target = target;
        x.likes = (target * 2 / 5).max(named.len() as u32);
        for a in named {
            if !x.liked_by.contains(&a) {
                x.liked_by.push(a);
            }
        }
    }
}

/// Attaches a custom uploaded/Studio data-URL image to a freshly published post.
pub fn set_custom_image(career: &mut Career, post_id: u32, image: Option<String>) {
    if let Some(img) = image.filter(|s| !s.trim().is_empty()) {
        if let Some(p) = career.kickfeed.post_mut(post_id) {
            p.custom_image = Some(img);
        }
    }
}

/// Quote-post an earlier Kickfeed post (replying to a rival's banter or
/// amplifying a player's win). The same rules as any post of yours: the
/// length, the burst limit, swearing and the officials, and what it does to
/// the person quoted counts once per post and inside today's caps.
pub fn quote_post(world: &World, career: &mut Career, target_id: u32, text: &str, say: Say) -> Result<(u32, String), String> {
    let target = career.kickfeed.post(target_id).cloned().ok_or("Original post not found.")?;
    if target.deleted.is_some() {
        return Err("That post was deleted.".into());
    }
    let trimmed = rules::text_ok(text)?;
    rules::burst(career)?;
    let reading = rules::read(trimmed);
    let (kind, tone) = match say {
        _ if reading.rant() => (K::Rant, Tone::Angry),
        Say::Praise | Say::Support => (K::Praise, Tone::Proud),
        Say::Banter => (K::Gloat, Tone::Funny),
        Say::Criticise => (K::ReplyCritics, Tone::Critical),
        Say::Neutral => (K::Status, Tone::Neutral),
    };
    let minute = crate::career::agenda::minute(career);
    let pid = publish(
        world,
        career,
        Draft {
            d: Some(career.date),
            minute,
            by: Author::User,
            kind,
            tone,
            text: trimmed.to_string(),
            topic: format!("Quoted post #{target_id}"),
            tags: vec![target.by],
            photo: None,
            importance: 6,
            hint: None,
            draft: false,
            fixture: target.fixture,
        },
    );
    if let Some(p) = career.kickfeed.post_mut(pid) {
        p.quote_of = Some(target_id);
    }
    let author_name = name(world, career, target.by);
    let ours = super::club_of(world, career, target.by) == Some(career.club_id);
    let rival_dig = matches!(target.kind, K::Gloat | K::MindGames) && !ours;
    let mut said: Vec<String> = Vec::new();
    match say {
        Say::Praise | Say::Support => {
            if rules::once(career, target_id, "quote-praise") {
                rules::trust(career, target.by, 4);
                rules::respect(career, target.by, 2);
                if ours {
                    rules::fans(career, 2);
                }
            }
            said.push(format!("Quote-posted {author_name}: fans and the dressing room liked the backing."));
        }
        Say::Banter => {
            if rival_dig && rules::once(career, target_id, "quote-banter") {
                rules::fans(career, 3);
                said.push(format!("Quote-posted {author_name} with banter: the timeline is buzzing!"));
            } else {
                said.push(format!("Quote-posted {author_name}."));
            }
        }
        Say::Criticise => {
            rules::trust(career, target.by, -8);
            rules::respect(career, target.by, -4);
            if let Some(p) = own_player(world, career, target.by).and_then(|id| world.player(id)) {
                if rules::once(career, target_id, "quote-criticise") {
                    memory::remember(career, Who::Player(p.id), Mem::Criticism, &[Who::User], "called out by the boss in a quote-post", -4, 7);
                    let k = if p.hidden.personality.resilience >= 65 { S::PointToProve } else { S::Frustrated };
                    crate::career::pds::put(world, career, p, k, 1.0, "called out by you on Kickfeed", Some("you".into()));
                }
            }
            if rival_dig && rules::once(career, target_id, "reply-dig") {
                if let Some(club) = super::club_of(world, career, target.by) {
                    crate::career::pds::put_team(career, club, S::RivalFiredUp, 1.0, "the other manager answered back on Kickfeed");
                }
            }
            said.push(format!("Publicly called out {author_name} in a quote-post: expect a sharp reaction."));
        }
        Say::Neutral => said.push(format!("Quote-posted {author_name}.")),
    }
    if reading.promise {
        rules::pledge_win(career, pid, &mut said);
    }
    let at: Vec<Author> = [target.by].into_iter().filter(|a| own_player(world, career, *a).is_some()).collect();
    rules::apply_words(world, career, &reading, &at, true, &mut said);
    Ok((pid, said.join(" ")))
}

/// Casts the human player's vote in an interactive Kickfeed fan poll. A vote
/// is one of thousands: it does not move the fan mood.
pub fn vote_poll(career: &mut Career, post_id: u32, option_idx: usize) -> Result<String, String> {
    let p = career.kickfeed.post_mut(post_id).ok_or("Post not found.")?;
    let poll = p.poll.as_mut().ok_or("This post has no poll.")?;
    if poll.user_vote.is_some() {
        return Err("You have already voted in this poll.".into());
    }
    let opt = poll.options.get_mut(option_idx).ok_or("Invalid poll option.")?;
    opt.votes += 1;
    let label = opt.label.clone();
    poll.user_vote = Some(option_idx);
    Ok(format!("Voted for \"{label}\" in the poll."))
}

/// The kinds of a player's post the manager can act on.
pub(crate) fn manageable(kind: K) -> bool {
    matches!(kind, K::NightOut | K::Rant | K::Cryptic | K::Dropped | K::Leak | K::ReplyCritics)
}

/// Manager discipline straight from a player's risky Kickfeed post: a
/// private warning, a week's wages (paid to the club, like any fine), or an
/// order to delete it. The dressing room judges whether it was fair: a fine
/// for a rant or a tabloid photo is fair; a fine for a cryptic post or a
/// night out is harsh.
pub fn manage_player_post(world: &mut World, career: &mut Career, post_id: u32, action: &str) -> Result<String, String> {
    let p = career.kickfeed.post(post_id).cloned().ok_or("Post not found.")?;
    let Author::Player(pid) = p.by else {
        return Err("You can only take social media action on a player's post.".into());
    };
    if super::club_of(world, career, p.by) != Some(career.club_id) {
        return Err("That player is not at your club.".into());
    }
    if !career.seat.manager {
        return Err("The manager deals with discipline.".into());
    }
    if p.managed_action.is_some() {
        return Err("You have already dealt with this post.".into());
    }
    if !manageable(p.kind) {
        return Err("There is nothing in this post to take action over.".into());
    }
    let pname = world.player(pid).map(|x| x.person.full_name()).unwrap_or_else(|| "The player".into());
    let serious = matches!(p.kind, K::Rant | K::Leak);
    let temperament = world.player(pid).map(|x| x.hidden.personality.temperament).unwrap_or(50);
    let set = |career: &mut Career, what: &str| {
        if let Some(post) = career.kickfeed.post_mut(post_id) {
            post.managed_action = Some(what.into());
        }
    };
    match action {
        "warn" => {
            set(career, "Warned privately");
            relations::adjust(career, Who::Player(pid), Who::User, -1, 2, 0);
            career.talk.shift_mood(pid, -1);
            Ok(format!("Warned {pname} privately about his social media conduct."))
        }
        "fine" => {
            let wage = world.player(pid).and_then(|x| x.contract.as_ref()).map(|c| c.wage_weekly).unwrap_or(0);
            set(career, "Fined 1 week's wages");
            let club = career.club_id;
            if let Some(cs) = career.clubs.get_mut(&club) {
                cs.ledger.fines += wage;
            }
            if let Some(c) = world.clubs.iter_mut().find(|c| c.id == club) {
                c.finances.balance += wage;
            }
            career.extra.discipline.fines += wage;
            let money = crate::career::market::money(wage);
            if serious {
                relations::adjust(career, Who::Player(pid), Who::User, -3, 2, 0);
                career.talk.shift_mood(pid, -4);
                career.extra.discipline.standard = (career.extra.discipline.standard + 2.0).min(100.0);
                if rules::once(career, post_id, "fined") {
                    crate::career::supporters::nudge_fan_mood(career, 2);
                }
                Ok(format!("Fined {pname} a week's wages ({money}) for bringing the club into disrepute. The squad thinks it fair."))
            } else {
                relations::adjust(career, Who::Player(pid), Who::User, -8, -2, 0);
                career.talk.shift_mood(pid, -8 - i32::from(temperament < 40) * 3);
                memory::remember(career, Who::Player(pid), Mem::Criticism, &[Who::User], "fined a week's wages over a social media post", -4, 7);
                Ok(format!("Fined {pname} a week's wages ({money}). He thinks that is harsh for a post like that, and the dressing room agrees."))
            }
        }
        "delete_request" => {
            set(career, "Ordered deleted");
            if let Some(post) = career.kickfeed.post_mut(post_id) {
                post.deleted = Some(career.date);
            }
            relations::adjust(career, Who::Player(pid), Who::User, if serious { -2 } else { -4 }, if serious { 1 } else { 0 }, 0);
            career.talk.shift_mood(pid, -3);
            Ok(format!("Instructed {pname} to delete the post immediately."))
        }
        _ => Err("Unknown action.".into()),
    }
}
