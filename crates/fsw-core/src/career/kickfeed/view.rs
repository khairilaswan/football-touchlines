//! What the Kickfeed screen shows: the feed by tab, profiles, notifications,
//! trends and the club's drafts waiting for approval. Hidden states are
//! never shown; only the posts themselves.

use serde::Serialize;

use super::{club_of, followers, handle, make, name, tune, Author, Kickfeed, Photo, PhotoState, Pictures, Post, PostKind, Settings, Tone, Words};
use crate::career::Career;
use crate::date::Date;
use crate::model::{Id, World};
use crate::talk::Who;

#[derive(Debug, Clone, Serialize)]
pub struct AuthorView {
    pub author: Author,
    pub key: String,
    pub name: String,
    pub handle: String,
    /// "Striker · Camden United", "Reporter · The Herald", "Official account".
    pub role: String,
    pub verified: bool,
    pub club: Option<Id>,
    pub followers: u32,
    /// The person to draw a face for, if any.
    pub who: Option<Who>,
    /// Someone at the human player's club.
    pub ours: bool,
    /// The colours and crest of the author's club.
    pub kit: Option<crate::career::view::KitView>,
    /// A drawn face for people without a picture.
    pub look: Option<Look>,
}

#[derive(Debug, Clone, Serialize)]
pub struct Look {
    pub skin_tone: u8,
    pub hair_style: String,
    pub hair_colour: String,
    pub build: String,
    pub face_seed: u32,
}

fn look_of(a: &crate::model::Appearance) -> Look {
    Look {
        skin_tone: a.skin_tone,
        hair_style: a.hair_style.clone(),
        hair_colour: a.hair_colour.clone(),
        build: format!("{:?}", a.build).to_lowercase(),
        face_seed: (a.face_seed % 4_000_000_000) as u32,
    }
}

#[derive(Debug, Clone, Serialize)]
pub struct CommentView {
    pub id: u32,
    pub by: AuthorView,
    pub text: String,
    pub when: String,
    pub likes: u32,
    pub liked: bool,
    /// People (not fans) who liked it, best known first.
    pub liked_by: Vec<String>,
    pub reply_to: Option<u32>,
    pub own: bool,
    pub ai: bool,
}

/// A score card for result and matchday posts.
#[derive(Debug, Clone, Serialize)]
pub struct Card {
    /// The fixture, for the match details (Rule #13).
    pub fixture: u32,
    pub competition_id: Id,
    pub home: Id,
    pub away: Id,
    pub home_name: String,
    pub away_name: String,
    pub home_goals: Option<u8>,
    pub away_goals: Option<u8>,
    pub competition: String,
    pub when: String,
    /// Scorers per side.
    pub scorers: [Vec<String>; 2],
    pub home_kit: crate::career::view::KitView,
    pub away_kit: crate::career::view::KitView,
}

#[derive(Debug, Clone, Serialize)]
pub struct PhotoView {
    pub of: Author,
    pub preset: String,
    pub scene: String,
    pub state: PhotoState,
    pub file: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
pub struct QuotePreview {
    pub id: u32,
    pub by_name: String,
    pub by_handle: String,
    pub text: String,
    pub when: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct PostView {
    pub id: u32,
    pub by: AuthorView,
    pub when: String,
    pub date: Date,
    pub minute: u16,
    pub kind: PostKind,
    pub kind_label: &'static str,
    pub tone: Tone,
    pub text: String,
    pub tags: Vec<AuthorView>,
    pub photo: Option<PhotoView>,
    pub custom_image: Option<String>,
    /// You uploaded a picture for it: ask for it with `kickfeed_upload`.
    pub upload: bool,
    pub card: Option<Card>,
    pub quote: Option<QuotePreview>,
    pub poll: Option<super::Poll>,
    pub likes: u32,
    pub liked: bool,
    /// The best-known people who liked it.
    pub liked_by: Vec<String>,
    pub comments: Vec<CommentView>,
    /// All the comments under the post (the feed sends only the top two).
    pub comment_count: usize,
    pub importance: u8,
    /// The staff can be asked what it means.
    pub can_ask: bool,
    pub asked: bool,
    /// Manager can warn/fine/order-delete on a player's risky post.
    pub can_manage: bool,
    pub managed_action: Option<String>,
    pub own: bool,
    pub draft: bool,
    pub ai: bool,
}

#[derive(Debug, Clone, Serialize)]
pub struct Trend {
    pub tag: String,
    pub posts: u32,
}

#[derive(Debug, Clone, Serialize)]
pub struct NoteView {
    pub post: u32,
    pub text: String,
    pub when: String,
    pub read: bool,
}

#[derive(Debug, Clone, Serialize)]
pub struct FeedView {
    pub tab: String,
    pub posts: Vec<PostView>,
    pub more: bool,
    pub me: AuthorView,
    pub my_posts: usize,
    pub trending: Vec<Trend>,
    pub fan_mood: i8,
    pub fan_word: &'static str,
    pub unread: usize,
    pub notes: Vec<NoteView>,
    pub drafts: Vec<PostView>,
    pub settings: Settings,
    pub pictures_today: u8,
    pub words_today: u8,
    pub club: Id,
    /// People the human player can tag.
    pub people: Vec<AuthorView>,
    /// The AI reads what the player writes and decides how people react
    /// (set by the desktop app, which knows whether the AI is on).
    pub ai_led: bool,
}

#[derive(Debug, Clone, Serialize)]
pub struct ProfileView {
    pub by: AuthorView,
    pub bio: String,
    pub posts: Vec<PostView>,
    pub post_count: usize,
    pub following: u32,
    /// "Follows you", "Doesn't follow Bale any more".
    pub notes: Vec<String>,
    /// You follow them (people and clubs outside your own club).
    pub followed: bool,
    /// You can follow or unfollow them (not yourself, your own club or its people).
    pub can_follow: bool,
}

pub fn fan_word(m: i8) -> &'static str {
    match m {
        60.. => "Euphoric",
        35..=59 => "Buzzing",
        10..=34 => "Upbeat",
        -9..=9 => "Calm",
        -34..=-10 => "Restless",
        -59..=-35 => "Angry",
        _ => "Toxic",
    }
}

fn when(today: Date, now: u16, d: Date, minute: u16) -> String {
    let days = d.days_until(today);
    if days == 0 {
        let m = now.saturating_sub(minute);
        if m < 60 {
            format!("{}m", m.max(1))
        } else {
            format!("{}h", m / 60)
        }
    } else if days == 1 {
        "Yesterday".into()
    } else if days < 7 {
        ["Mon", "Tue", "Wed", "Thu", "Fri", "Sat", "Sun"][usize::from(d.weekday().min(6))].to_string()
    } else {
        crate::talk::day_text(d)
    }
}

pub fn role(world: &World, career: &Career, a: Author) -> String {
    let club = |c: Option<Id>| c.and_then(|c| world.club(c)).map(|c| c.name.clone());
    match a {
        Author::User => {
            let r = if career.seat.owner && career.seat.manager {
                "Owner and manager"
            } else if career.seat.owner {
                "Owner"
            } else if career.seat.director {
                "Director of football"
            } else {
                "Manager"
            };
            format!("{r} · {}", club(Some(career.club_id)).unwrap_or_default())
        }
        Author::Player(i) => {
            world.player(i).map(|p| format!("{} · {}", pos_word(p.position), club(p.club_id).unwrap_or_else(|| "Free agent".into()))).unwrap_or_default()
        }
        Author::Staff(i) => {
            world.staff.iter().find(|s| s.id == i).map(|s| format!("{} · {}", s.role.title(), club(s.club_id).unwrap_or_default())).unwrap_or_default()
        }
        Author::Owner(i) => world.clubs.iter().find(|c| c.owner_id == i).map(|c| format!("Owner · {}", c.name)).unwrap_or_else(|| "Owner".into()),
        Author::Agent(_) => "Football agent".into(),
        Author::Journalist(i) => world
            .journalists
            .iter()
            .find(|j| j.id == i)
            .map(|j| format!("Reporter · {}", world.media_outlets.iter().find(|o| o.id == j.outlet_id).map(|o| o.name.clone()).unwrap_or_default()))
            .unwrap_or_else(|| "Reporter".into()),
        Author::Club(_) => "Official account".into(),
        Author::Fan(i) => {
            career.kickfeed.fans.iter().find(|f| f.id == i).map(|f| format!("Fan · {}", club(Some(f.club)).unwrap_or_default())).unwrap_or_else(|| "Fan".into())
        }
    }
}

fn pos_word(p: crate::model::Position) -> &'static str {
    use crate::model::Position::*;
    match p {
        GK => "Goalkeeper",
        LB | RB => "Full-back",
        CB => "Centre-back",
        DM => "Defensive midfielder",
        CM => "Midfielder",
        AM => "Attacking midfielder",
        LW | RW => "Winger",
        ST => "Striker",
    }
}

pub fn author(world: &World, career: &Career, a: Author) -> AuthorView {
    let club = club_of(world, career, a);
    let followers = followers(world, career, a);
    let verified = match a {
        Author::Fan(_) => false,
        Author::User | Author::Club(_) | Author::Journalist(_) => true,
        _ => followers > 5_000,
    };
    AuthorView {
        author: a,
        key: a.key(),
        name: name(world, career, a),
        handle: handle(world, career, a),
        role: role(world, career, a),
        verified,
        club,
        followers,
        who: a.who(),
        ours: club == Some(career.club_id),
        kit: club.map(|c| crate::career::view::kit(world, c, false)),
        look: match a {
            Author::Player(i) => world.player(i).map(|p| look_of(&p.appearance)),
            Author::Staff(i) => world.staff.iter().find(|s| s.id == i).map(|s| look_of(&s.appearance)),
            Author::Owner(i) => world.owner(i).map(|o| look_of(&o.appearance)),
            _ => None,
        },
    }
}

/// Posts the player can see now: not drafts, not deleted, and not in the future.
pub fn visible(career: &Career, p: &Post, now: u16) -> bool {
    let today = career.date;
    !p.draft && p.deleted.is_none() && (p.d < today || (p.d == today && p.minute <= now))
}

fn card(world: &World, career: &Career, p: &Post) -> Option<Card> {
    if !matches!(p.kind, PostKind::Result | PostKind::Matchday) {
        return None;
    }
    let f = career.season.fixtures.iter().find(|f| Some(f.id) == p.fixture)?;
    let n = |c: Id| world.club(c).map(|x| x.short_name.clone()).unwrap_or_default();
    let mut scorers: [Vec<String>; 2] = [vec![], vec![]];
    if p.kind == PostKind::Result {
        if let Some(r) = &f.result {
            for g in &r.goals {
                let who = world.player(g.player).map(|x| x.person.last_name.clone()).unwrap_or_default();
                scorers[usize::from(g.team.min(1))].push(format!("{who} {}'{}", crate::career::calendar::minute_text(g.minute, g.stoppage), if g.penalty { " (pen)" } else { "" }));
            }
        }
    }
    let competition = world.competitions.iter().find(|c| c.id == f.competition_id).map(|c| c.name.clone()).unwrap_or_else(|| f.round_name.clone());
    let ko = f.ko();
    Some(Card {
        fixture: f.id,
        competition_id: f.competition_id,
        home: f.home,
        away: f.away,
        home_name: n(f.home),
        away_name: n(f.away),
        home_goals: if p.kind == PostKind::Result { f.result.as_ref().map(|r| r.home_goals) } else { None },
        away_goals: if p.kind == PostKind::Result { f.result.as_ref().map(|r| r.away_goals) } else { None },
        competition,
        when: format!("{} · {:02}:{:02}", crate::talk::day_text(f.date), ko / 60, ko % 60),
        scorers,
        home_kit: crate::career::view::kit(world, f.home, false),
        away_kit: crate::career::view::kit(world, f.away, false),
    })
}

fn photo(p: &Option<Photo>) -> Option<PhotoView> {
    p.as_ref().map(|x| PhotoView { of: x.of, preset: x.preset.clone(), scene: x.scene.clone(), state: x.state, file: x.file.clone() })
}

pub fn post(world: &World, career: &Career, p: &Post, now: u16, all_comments: bool) -> PostView {
    let today = career.date;
    let mut comments: Vec<CommentView> = p
        .comments
        .iter()
        .filter(|c| c.d < today || c.minute <= now || c.by == Author::User || c.d != today)
        .map(|c| CommentView {
            id: c.id,
            by: author(world, career, c.by),
            text: c.text.clone(),
            when: when(today, now, c.d, c.minute),
            likes: c.likes,
            liked: c.user_liked,
            liked_by: c.liked_by.iter().take(3).map(|a| name(world, career, *a)).collect(),
            reply_to: c.reply_to,
            own: c.by == Author::User,
            ai: c.words == Words::Ai,
        })
        .collect();
    let total = comments.len();
    if !all_comments && comments.len() > 2 {
        // The two most-liked (and the player's own) in a collapsed card.
        comments.sort_by_key(|c| std::cmp::Reverse((c.own, c.likes)));
        comments.truncate(2);
        comments.sort_by_key(|c| c.id);
    }
    let mut liked_by: Vec<(u32, String)> =
        p.likes.iter().filter(|a| **a != Author::User).map(|a| (followers(world, career, *a), name(world, career, *a))).collect();
    liked_by.sort_by_key(|x| std::cmp::Reverse(x.0));
    let can_ask = p.hint.is_some() || matches!(p.kind, PostKind::Cryptic | PostKind::Dropped | PostKind::Rant | PostKind::Sleuth);
    let ours = |a: Author| club_of(world, career, a) == Some(career.club_id) && matches!(a, Author::Player(_));
    let can_manage = ours(p.by) && career.seat.manager && p.managed_action.is_none() && super::react::manageable(p.kind);
    let quote = p.quote_of.and_then(|qid| career.kickfeed.post(qid)).map(|qp| QuotePreview {
        id: qp.id,
        by_name: name(world, career, qp.by),
        by_handle: handle(world, career, qp.by),
        text: qp.text.clone(),
        when: when(today, now, qp.d, qp.minute),
    });
    PostView {
        id: p.id,
        by: author(world, career, p.by),
        when: when(today, now, p.d, p.minute),
        date: p.d,
        minute: p.minute,
        kind: p.kind,
        kind_label: p.kind.label(),
        tone: p.tone,
        text: p.text.clone(),
        tags: p.tags.iter().map(|t| author(world, career, *t)).collect(),
        photo: photo(&p.photo),
        // A picture you uploaded: a file next to the Kickfeed photos (the
        // screen asks for it by post), or an old save's inline data.
        custom_image: p.custom_image.as_ref().filter(|x| x.starts_with("data:")).cloned(),
        upload: p.custom_image.as_ref().is_some_and(|x| !x.starts_with("data:")),
        card: card(world, career, p),
        quote,
        poll: p.poll.clone(),
        likes: p.fan_likes + p.likes.len() as u32,
        liked: p.liked_by_user(),
        liked_by: liked_by.into_iter().take(3).map(|x| x.1).collect(),
        comments,
        comment_count: total,
        importance: p.importance,
        can_ask: can_ask && (ours(p.by) || p.tags.iter().any(|t| ours(*t))),
        asked: p.asked,
        can_manage,
        managed_action: p.managed_action.clone(),
        own: p.by == Author::User,
        draft: p.draft,
        ai: p.words == Words::Ai,
    }
}

fn tab_filter(world: &World, career: &Career, tab: &str, p: &Post) -> bool {
    let ours = club_of(world, career, p.by) == Some(career.club_id);
    match tab {
        "club" => ours && !matches!(p.by, Author::Fan(_)),
        "fans" => matches!(p.by, Author::Fan(_)),
        "media" => matches!(p.by, Author::Journalist(_)) || (!ours && matches!(p.by, Author::Club(_) | Author::Staff(_))),
        "mine" => p.by == Author::User || p.tags.contains(&Author::User),
        "following" => career.kickfeed.following.contains(&p.by) || (p.kind == PostKind::Result && !ours && p.by != Author::User),
        _ => {
            career.kickfeed.settings.other_clubs
                || ours
                || career.kickfeed.following.contains(&p.by)
                || p.tags.iter().any(|t| club_of(world, career, *t) == Some(career.club_id))
        }
    }
}

fn trending(world: &World, career: &Career, now: u16) -> Vec<Trend> {
    let today = career.date;
    let mut counts: std::collections::BTreeMap<String, u32> = std::collections::BTreeMap::new();
    for p in career.kickfeed.posts.iter().filter(|p| visible(career, p, now) && p.d.days_until(today) <= 3) {
        for w in p.text.split_whitespace().filter(|w| w.starts_with('#') && w.len() > 2) {
            let tag: String = w.chars().take_while(|c| *c == '#' || c.is_alphanumeric()).collect();
            *counts.entry(tag).or_default() += 1 + u32::from(p.importance) / 3;
        }
    }
    let m = career.kickfeed.fan_mood;
    if m <= tune::mood::OUT() {
        *counts.entry(format!("#{}", make::out_tag(world, career))).or_default() += (u32::from(m.unsigned_abs()) / 4).max(3);
    } else if m >= tune::mood::HYPE() {
        *counts.entry(format!("#{}", make::club_tag(world, career.club_id))).or_default() += u32::from(m.unsigned_abs()) / 5;
    }
    if let Some(f) = career.next_fixture() {
        if career.date.days_until(f.date) <= 1 {
            let n = |c: Id| make::club_tag(world, c);
            *counts.entry(format!("#{}v{}", n(f.home), n(f.away))).or_default() += 6;
        }
    }
    // The feed shows a sample: scale up to the wider network, varied per tag.
    let mut v: Vec<Trend> = counts
        .into_iter()
        .map(|(tag, n)| {
            let h = crate::rng::hash_str(&tag) as u32;
            Trend { posts: n * (90 + h % 120) + h % 60, tag }
        })
        .collect();
    v.sort_by_key(|t| std::cmp::Reverse(t.posts));
    v.truncate(5);
    v
}

/// The feed. `before` pages back (post id); `limit` posts.
pub fn feed(world: &World, career: &Career, tab: &str, before: Option<u32>, limit: usize, now: u16) -> FeedView {
    feed_filtered(world, career, tab, before, limit, now, None)
}

/// The feed with optional text or `#hashtag` search query.
pub fn feed_filtered(world: &World, career: &Career, tab: &str, before: Option<u32>, limit: usize, now: u16, query: Option<&str>) -> FeedView {
    let kf: &Kickfeed = &career.kickfeed;
    let q_low = query.map(|s| s.trim().to_lowercase()).filter(|s| !s.is_empty());
    let mut list: Vec<&Post> = kf
        .posts
        .iter()
        .filter(|p| {
            if !visible(career, p, now) {
                return false;
            }
            if let Some(ref q) = q_low {
                let by_name = name(world, career, p.by).to_lowercase();
                let by_h = handle(world, career, p.by).to_lowercase();
                return p.text.to_lowercase().contains(q) || by_name.contains(q) || by_h.contains(q);
            }
            tab_filter(world, career, tab, p)
        })
        .collect();
    list.sort_by_key(|p| std::cmp::Reverse((p.d, p.minute, p.id)));
    let start = before.and_then(|b| list.iter().position(|p| p.id == b).map(|i| i + 1)).unwrap_or(0);
    let page: Vec<PostView> = list.iter().skip(start).take(limit).map(|p| post(world, career, p, now, false)).collect();
    let more = list.len() > start + limit;
    let drafts = kf.posts.iter().filter(|p| p.draft).map(|p| post(world, career, p, now, false)).collect();
    let today = career.date;
    let notes =
        kf.notes.iter().rev().take(40).map(|n| NoteView { post: n.post, text: n.text.clone(), when: when(today, now, n.d, n.minute), read: n.read }).collect();
    let people = world
        .squad(career.club_id)
        .filter(|p| p.squad == crate::model::SquadRole::Senior)
        .map(|p| author(world, career, Author::Player(p.id)))
        .chain(std::iter::once(author(world, career, Author::Club(career.club_id))))
        .collect();
    FeedView {
        tab: tab.to_string(),
        posts: page,
        more,
        me: author(world, career, Author::User),
        my_posts: kf.posts.iter().filter(|p| p.by == Author::User && p.deleted.is_none()).count(),
        trending: trending(world, career, now),
        fan_mood: kf.fan_mood,
        fan_word: fan_word(kf.fan_mood),
        unread: kf.unread(),
        notes,
        drafts,
        settings: kf.settings.clone(),
        pictures_today: if kf.pictures_today.0 == Some(today) { kf.pictures_today.1 } else { 0 },
        words_today: if kf.words_today.0 == Some(today) { kf.words_today.1 } else { 0 },
        club: career.club_id,
        people,
        ai_led: false,
    }
}

/// One post with all its comments.
pub fn one(world: &World, career: &Career, id: u32, now: u16) -> Option<PostView> {
    career.kickfeed.post(id).map(|p| post(world, career, p, now, true))
}

/// Someone's profile.
pub fn profile(world: &World, career: &Career, a: Author, now: u16) -> ProfileView {
    let by = author(world, career, a);
    let bio = match a {
        Author::Player(i) => world
            .player(i)
            .map(|p| {
                let age = world.age(&p.person);
                format!("{} · {age} · {}", pos_word(p.position), p.person.nationality)
            })
            .unwrap_or_default(),
        Author::Club(c) => world
            .club(c)
            .map(|c| {
                let st = world.stadium(c.stadium_id).map(|s| s.name.clone()).unwrap_or_default();
                format!("The official account of {}. Founded {}. Home: {st}, {}.", c.name, c.founded, c.town)
            })
            .unwrap_or_default(),
        Author::Journalist(i) => world.journalists.iter().find(|j| j.id == i).map(|j| format!("Covering {}. DMs open for tips.", j.beat)).unwrap_or_default(),
        Author::Fan(i) => career
            .kickfeed
            .fans
            .iter()
            .find(|f| f.id == i)
            .map(|f| {
                let c = world.club(f.club).map(|c| c.name.clone()).unwrap_or_default();
                match f.kind {
                    super::FanKind::Ultra => format!("Home and away. {c} till I die."),
                    super::FanKind::Optimist => format!("{c} fan. Glass half full, always."),
                    super::FanKind::Doomer => format!("{c} fan. Expecting the worst since birth."),
                    super::FanKind::Stats => format!("Charts, numbers and {c}. Opinions my own."),
                    super::FanKind::Banter => format!("Here for the {c} memes."),
                    super::FanKind::Veteran => format!("Season ticket holder for 40 years. {c}."),
                }
            })
            .unwrap_or_default(),
        Author::User => career.profile.name().map(|n| format!("{n}. {}.", role(world, career, a))).unwrap_or_default(),
        _ => role(world, career, a),
    };
    let mut posts: Vec<&Post> = career.kickfeed.posts.iter().filter(|p| p.by == a && visible(career, p, now)).collect();
    posts.sort_by_key(|p| std::cmp::Reverse((p.d, p.minute, p.id)));
    let mut notes = Vec::new();
    if let Some(list) = career.kickfeed.unfollowed.get(&a.key()) {
        for k in list.iter().take(3) {
            if let Some(id) = k.strip_prefix("player:").and_then(|x| x.parse::<Id>().ok()) {
                notes.push(format!("Doesn't follow {} any more", name(world, career, Author::Player(id))));
            }
        }
    }
    if let Some(w) = a.who() {
        if club_of(world, career, a) == Some(career.club_id) && w != Who::User {
            let t = crate::talk::relations::get(world, career, w, Who::User).trust;
            if t >= 50 {
                notes.push("Follows you".into());
            }
        }
    }
    let following = 80 + (crate::rng::hash_str(&a.key()) % 600) as u32;
    let followed = career.kickfeed.following.contains(&a);
    let can_follow = a != Author::User && !matches!(a, Author::Fan(_)) && club_of(world, career, a) != Some(career.club_id);
    ProfileView {
        by,
        bio,
        post_count: posts.len(),
        posts: posts.into_iter().take(30).map(|p| post(world, career, p, now, false)).collect(),
        following,
        notes,
        followed,
        can_follow,
    }
}

/// Whether a picture may be drawn automatically now.
pub fn auto_pictures(career: &Career) -> bool {
    career.kickfeed.settings.pictures == Pictures::Auto
}
