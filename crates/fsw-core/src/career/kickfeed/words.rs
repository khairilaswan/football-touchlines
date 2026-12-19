//! AI words for Kickfeed: which posts and replies are worth a call, the
//! prompt (the person's own persona and voice), and cleaning up the answer.
//! The daily caps (by AI intensity) are counted here; the call itself is
//! made by the desktop app.

use serde::Serialize;

use super::{tune, Author, Kickfeed, Words};
use crate::career::Career;
use crate::model::World;
use crate::talk::prompt;

/// One piece of AI wording to do.
#[derive(Debug, Clone, Serialize)]
pub struct Job {
    pub post: u32,
    /// A reply comment to word instead of the post.
    pub comment: Option<u32>,
    pub system: String,
    pub user: String,
    /// The model writes the post from the facts and answers in JSON (see
    /// [`super::led::apply_written`]); false: plain words, see [`apply`].
    #[serde(default)]
    pub led: bool,
    /// What the author said lately (the no-repeat guard asks again).
    #[serde(default)]
    pub earlier: Vec<String>,
}

pub(crate) fn persona(world: &World, career: &Career, a: Author) -> String {
    match a {
        Author::Club(c) => {
            let n = world.club(c).map(|c| c.name.clone()).unwrap_or_default();
            format!("You run the official social media account of {n}, a football club. You are upbeat, polished and on brand.")
        }
        Author::Fan(i) => {
            let f = career.kickfeed.fans.iter().find(|f| f.id == i);
            let club_id = f.map(|f| f.club).unwrap_or(career.club_id);
            let club = world.club(club_id).map(|c| c.name.clone()).unwrap_or_default();
            let kind = f.map(|f| format!("{:?}", f.kind).to_lowercase()).unwrap_or_else(|| "loyal".into());
            let mut s = format!("You are a {kind} supporter of {club} posting on social media. You are passionate and opinionated.");
            if let Some(fan) = f {
                let stance_word = match fan.stance {
                    20.. => "firmly behind the manager",
                    5..=19 => "warming to the manager",
                    -4..=4 => "undecided on the manager",
                    -19..=-5 => "sceptical of the manager",
                    _ => "firmly fed up with the manager",
                };
                s.push_str(&format!(" Personally, you are {stance_word}."));
                if let Some(pid) = fan.favourite_player {
                    if let Some(p) = world.player(pid) {
                        s.push_str(&format!(" Your favourite player is {}.", p.person.full_name()));
                    }
                }
                if let Some(ref g) = fan.grudge {
                    s.push_str(&format!(" You still haven't forgotten: {g}."));
                }
            }
            if let Some(mem) = crate::career::supporters::prompt_memory_line(career, club_id) {
                s.push(' ');
                s.push_str(&mem);
            }
            s
        }
        other => {
            // The persona already carries the person's voice.
            prompt::persona(world, career, other.who().unwrap_or(crate::talk::Who::User))
        }
    }
}

/// Words left today for `intensity` (0 low, 1 normal, 2 rich).
pub fn left(kf: &Kickfeed, today: crate::date::Date, intensity: u8) -> u8 {
    let used = if kf.words_today.0 == Some(today) { kf.words_today.1 } else { 0 };
    super::words_cap(intensity).saturating_sub(used)
}

/// The next jobs, most important first, up to what is left today. Replies
/// to the human player's comments come first: he is waiting for them.
pub fn jobs(world: &World, career: &Career, intensity: u8, max: usize) -> Vec<Job> {
    let kf = &career.kickfeed;
    if !kf.settings.ai_words {
        return vec![];
    }
    let n = usize::from(left(kf, career.date, intensity)).min(max);
    let mut out = Vec::new();
    for p in kf.posts.iter().rev() {
        if out.len() >= n {
            break;
        }
        for c in p.comments.iter().filter(|c| c.words == Words::Wanted) {
            let asked = c.reply_to.and_then(|r| p.comments.iter().find(|x| x.id == r)).map(|x| x.text.clone()).unwrap_or_default();
            let user = format!(
                "On Kickfeed (a football social network) you posted: \"{}\". Your manager commented: \"{asked}\". Write your reply comment: one short line, at most 100 characters, in your own voice. Draft: \"{}\". Reply with the comment text only, no quotes.",
                p.text, c.text
            );
            let earlier = said_by(kf, c.by, 12);
            out.push(Job {
                post: p.id,
                comment: Some(c.id),
                system: crate::talk::grounding::with_rule(persona(world, career, c.by)),
                user,
                led: false,
                earlier,
            });
        }
    }
    let mut posts: Vec<&super::Post> = kf.posts.iter().filter(|p| p.words == Words::Wanted && !p.draft && p.deleted.is_none()).collect();
    posts.sort_by_key(|p| std::cmp::Reverse((p.importance, p.d, p.id)));
    for p in posts {
        if out.len() >= n {
            break;
        }
        let earlier = said_by(kf, p.by, 12);
        if super::led::writes() {
            let system = crate::talk::grounding::with_rule(persona(world, career, p.by));
            out.push(Job { post: p.id, comment: None, system, user: super::led::write_prompt(world, career, p), led: true, earlier });
            continue;
        }
        let vague = if p.hint.is_some() { " Do not say outright what is wrong; keep it vague and a little cryptic." } else { "" };
        let user = format!(
            "Write one post for Kickfeed, a football social network, at most 220 characters, in your own voice. What happened: {}. Draft: \"{}\". Keep every @handle and #hashtag from the draft. Use at most two emojis.{vague} Reply with the post text only, no quotes.",
            if p.topic.is_empty() { p.kind.label() } else { &p.topic },
            p.text
        );
        out.push(Job { post: p.id, comment: None, system: crate::talk::grounding::with_rule(persona(world, career, p.by)), user, led: false, earlier });
    }
    out.truncate(n);
    out
}

/// Cleans an AI answer: one line, no quotes, no preamble, within the limit.
pub fn clean(text: &str, max: usize) -> Option<String> {
    let t = text.trim();
    let t = t.lines().find(|l| !l.trim().is_empty()).unwrap_or("").trim();
    let t = t.trim_start_matches(['"', '\'', '“']).trim_end_matches(['"', '\'', '”']);
    let lower = t.to_lowercase();
    // A preamble ("Here is the post:", "Sure!"), not a post. "Here we go!"
    // and "Here's to the lads" are posts.
    let preamble = ["here is", "here are", "here's a ", "here's an ", "here's the post", "here's my", "here's your", "here’s a ", "here’s the post", "sure"];
    if t.is_empty() || preamble.iter().any(|p| lower.starts_with(p)) || lower.contains("as an ai") {
        return None;
    }
    let s: String = t.chars().take(max).collect();
    Some(s)
}

/// Stores an AI answer (or gives up on the job if it is unusable).
pub fn apply(career: &mut Career, post: u32, comment: Option<u32>, text: Option<&str>) {
    let today = career.date;
    let mut cleaned = text.and_then(|t| clean(t, if comment.is_some() { 140 } else { 280 }));
    // Words that repeat something this author (or this thread) already
    // said are not used: the written words stay.
    if let Some(t) = &cleaned {
        if crate::talk::fresh::is_repeat(t, &said_before(&career.kickfeed, post, comment)) {
            cleaned = None;
        }
    }
    let Some(p) = career.kickfeed.post_mut(post) else { return };
    // Only words still waiting take the AI's: a second answer for the same
    // post (two rounds overlapping) neither rewrites it nor counts again.
    let waiting = match comment {
        Some(cid) => p.comments.iter().any(|c| c.id == cid && c.words == Words::Wanted),
        None => p.words == Words::Wanted,
    };
    if !waiting {
        return;
    }
    match comment {
        Some(cid) => {
            if let Some(c) = p.comments.iter_mut().find(|c| c.id == cid) {
                match cleaned {
                    Some(t) => {
                        c.text = t;
                        c.words = Words::Ai;
                    }
                    None => c.words = Words::Template,
                }
            }
        }
        None => {
            // Handles the template had are kept even if the AI dropped them.
            match cleaned {
                Some(mut t) => {
                    for h in p.text.split_whitespace().filter(|w| w.starts_with('@') || w.starts_with('#')) {
                        if !t.contains(h) && t.chars().count() + h.len() < 279 {
                            t.push(' ');
                            t.push_str(h);
                        }
                    }
                    p.text = t;
                    p.words = Words::Ai;
                }
                None => p.words = Words::Template,
            }
        }
    }
    if text.is_some() {
        let kf = &mut career.kickfeed;
        if kf.words_today.0 != Some(today) {
            kf.words_today = (Some(today), 0);
        }
        kf.words_today.1 = kf.words_today.1.saturating_add(1);
    }
}

/// Posts waiting for words that will never get them today (cap reached or
/// AI off) keep their template words.
pub fn settle(career: &mut Career) {
    let today = career.date;
    for p in career.kickfeed.posts.iter_mut() {
        if p.words == Words::Wanted && p.d.days_until(today) >= 2 {
            p.words = Words::Template;
        }
        // Replies that never got the AI's words keep their own, so they stop
        // queueing ahead of newer posts.
        for c in p.comments.iter_mut().filter(|c| c.words == Words::Wanted && c.d.days_until(today) >= 2) {
            c.words = Words::Template;
        }
    }
}

/// The automatic pictures still allowed today, and the posts waiting for one.
pub fn picture_queue(career: &Career, intensity: u8) -> Vec<u32> {
    let kf = &career.kickfeed;
    if kf.settings.pictures != super::Pictures::Auto {
        return vec![];
    }
    let used = if kf.pictures_today.0 == Some(career.date) { kf.pictures_today.1 } else { 0 };
    let left = super::picture_cap(career, intensity).saturating_sub(used);
    let mut v: Vec<&super::Post> =
        kf.posts.iter().filter(|p| p.photo.as_ref().is_some_and(|ph| ph.state == super::PhotoState::Queued) && p.deleted.is_none() && !p.draft).collect();
    v.sort_by_key(|p| std::cmp::Reverse((p.importance, p.d, p.id)));
    v.into_iter().take(usize::from(left)).map(|p| p.id).collect()
}

/// Counts an automatic picture.
pub fn count_picture(career: &mut Career) {
    let today = career.date;
    let kf = &mut career.kickfeed;
    if kf.pictures_today.0 != Some(today) {
        kf.pictures_today = (Some(today), 0);
    }
    kf.pictures_today.1 = kf.pictures_today.1.saturating_add(1);
}

fn target(career: &Career, a: Author) -> crate::studio::Target {
    match a {
        Author::Player(i) => crate::studio::Target::Player(i),
        Author::Staff(i) => crate::studio::Target::Staff(i),
        Author::Owner(i) => crate::studio::Target::Owner(i),
        Author::Club(c) => crate::studio::Target::Club(c),
        Author::User => crate::studio::Target::User,
        Author::Journalist(i) => crate::studio::Target::Journalist(i),
        Author::Agent(i) => crate::studio::Target::Agent(i),
        Author::Fan(_) => crate::studio::Target::Club(career.club_id),
    }
}

/// What to draw for a post: the studio target, preset, scene and the other
/// people in the photo (their profile pictures are face references).
pub fn picture(career: &Career, post: u32) -> Option<(crate::studio::Target, String, String, Vec<crate::studio::Target>)> {
    let p = career.kickfeed.post(post)?;
    let ph = p.photo.as_ref()?;
    let main = target(career, ph.of);
    let kind = photo_kind(p, &ph.preset, main);
    let scene = format!("{}, candid social media photo, natural light, shot on a phone", ph.scene);
    let _ = tune::AUTO_PICTURE_FROM();
    let max = usize::from(super::led::PHOTO_PEOPLE()).saturating_sub(1);
    let with: Vec<crate::studio::Target> =
        ph.with.iter().filter(|a| !matches!(a, Author::Fan(_) | Author::Club(_))).map(|a| target(career, *a)).filter(|t| *t != main).take(max).collect();
    Some((main, kind, scene, with))
}

/// The kind of picture a post's photo is drawn as. Saves from before the
/// scene-first photos stored a studio "portrait" or "pose" for nearly every
/// post (a head-and-shoulders shot against a plain backdrop, in a match
/// shirt even in a nightclub): those are read from the post instead.
fn photo_kind(p: &super::Post, stored: &str, main: crate::studio::Target) -> String {
    use super::PostKind as K;
    if matches!(main, crate::studio::Target::Club(_)) {
        return stored.to_string();
    }
    match stored {
        "portrait" | "pose" => match p.kind {
            K::Signing => "signing",
            K::Training | K::Charity => "candid_training",
            K::Goal | K::GreatGame | K::BadGame | K::Result | K::Matchday => "candid_kit",
            _ => "candid",
        }
        .to_string(),
        other => other.to_string(),
    }
}

/// Records a drawn picture (or a failure).
pub fn picture_done(career: &mut Career, post: u32, file: Option<String>) {
    if let Some(ph) = career.kickfeed.post_mut(post).and_then(|p| p.photo.as_mut()) {
        match file {
            Some(f) => {
                ph.file = Some(f);
                ph.state = super::PhotoState::Ready;
            }
            None => ph.state = super::PhotoState::Failed,
        }
    }
}

/// What the author of a post (or reply) said lately on Kickfeed, and the
/// other replies under the same post: AI words that repeat them are dropped.
pub(crate) fn said_before(kf: &Kickfeed, post: u32, comment: Option<u32>) -> Vec<String> {
    let Some(p) = kf.post(post) else { return Vec::new() };
    let by = match comment {
        Some(cid) => match p.comments.iter().find(|c| c.id == cid) {
            Some(c) => c.by,
            None => return Vec::new(),
        },
        None => p.by,
    };
    let mut out: Vec<String> = p.comments.iter().filter(|c| Some(c.id) != comment && c.words == Words::Ai).map(|c| c.text.clone()).collect();
    for q in kf.posts.iter().rev().filter(|q| q.id != post && q.words == Words::Ai).take(200) {
        if q.by == by {
            out.push(q.text.clone());
        }
        out.extend(q.comments.iter().filter(|c| c.by == by && c.words == Words::Ai).map(|c| c.text.clone()));
        if out.len() >= 30 {
            break;
        }
    }
    out
}

/// What `by` posted or commented lately (newest first), for the no-repeat guard.
pub fn said_by(kf: &Kickfeed, by: Author, n: usize) -> Vec<String> {
    let mut out = Vec::new();
    for p in kf.posts.iter().rev().take(300) {
        if p.by == by && p.deleted.is_none() {
            out.push(p.text.clone());
        }
        out.extend(p.comments.iter().filter(|c| c.by == by).map(|c| c.text.clone()));
        if out.len() >= n {
            break;
        }
    }
    out.truncate(n);
    out
}
