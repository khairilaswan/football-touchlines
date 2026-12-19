//! Where posts come from: evenings, results, states, the news and the fans.
//! Template words only; [`super::words`] rewords the important ones with AI.

use super::{fans_of, publish, tune, Author, Draft, PostKind as K, Tone};
use crate::career::pds::Holder;
use crate::career::{Career, Fixture, FixtureKind};
use crate::matchsim::MatchOutcome;
use crate::model::{Id, Personality, SquadRole, World};
use crate::pds::Kind as S;
use crate::rng::{hash_str, Rng};
use crate::talk::life::{Activity, Heard};
use crate::talk::Who;

/// How someone writes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Style {
    /// Emojis, capitals, exclamation marks.
    Hype,
    /// Measured and polished.
    Pro,
    /// Says what he thinks, and then some.
    Spicy,
    /// Modest, thanks everyone.
    Humble,
    /// Jokes.
    Joker,
}

pub fn style(t: &Personality) -> Style {
    if t.controversy >= 65 {
        Style::Spicy
    } else if t.extroversion >= 68 {
        Style::Hype
    } else if t.professionalism >= 72 {
        Style::Pro
    } else if t.sociability >= 65 {
        Style::Joker
    } else {
        Style::Humble
    }
}

/// How likely someone is to post about something, as a multiplier.
pub fn posty(t: &Personality) -> f64 {
    (0.35 + 0.9 * super::f(t.extroversion) + 0.3 * super::f(t.controversy) - 0.25 * super::f(t.professionalism)).clamp(0.1, 1.4)
}

fn loud(s: Style) -> bool {
    matches!(s, Style::Hype | Style::Spicy | Style::Joker)
}

/// Fills `{club}`, `{opp}`, `{mates}`, `{score}`, `{day}`, `{what}`, `{n}`.
pub(super) fn fill(t: &str, ctx: &[(&str, String)]) -> String {
    let mut s = t.to_string();
    for (k, v) in ctx {
        if *k == "what" {
            s = s.replace("{What}", &capital(v));
        }
        s = s.replace(&format!("{{{k}}}"), v);
    }
    // Leftover blanks ("with  ." when nobody came along).
    s = s.replace("  ", " ").replace(" .", ".");
    capital(s.trim())
}

fn capital(s: &str) -> String {
    let mut c = s.chars();
    match c.next() {
        Some(x) if x.is_lowercase() => x.to_uppercase().collect::<String>() + c.as_str(),
        Some(x) => x.to_string() + c.as_str(),
        None => String::new(),
    }
}

fn pick(rng: &mut Rng, a: &[&'static str]) -> &'static str {
    a[(rng.f64() * a.len() as f64) as usize % a.len()]
}

/// Template words for a kind of post in a style.
pub fn template(kind: K, s: Style, rng: &mut Rng) -> &'static str {
    let l = loud(s);
    match (kind, l) {
        (K::NightOut, true) => pick(
            rng,
            &[
                "Good times with the boys {mates} 🍾🔥",
                "Needed this one 🕺 {mates}",
                "Saturday night sorted 😎 {mates}",
                "Celebrating properly tonight 🥂 {mates}",
            ],
        ),
        (K::NightOut, false) => {
            pick(rng, &["Nice evening out with the lads {mates}", "Good food, good company {mates}", "A rare night off with friends {mates}"])
        }
        (K::Social, true) => pick(rng, &["{What} with these clowns 😂 {mates}", "Team bonding 💯 {mates}", "Who's buying next time? 😅 {mates}"]),
        (K::Social, false) => {
            pick(rng, &["{What} with {mates}. Good to switch off.", "Great evening: {what} with the boys {mates}", "{What} with {mates}. Strong group this."])
        }
        (K::Charity, _) => pick(
            rng,
            &[
                "Today I {what}. Days like this put everything in perspective ❤️",
                "Today I {what}. Thank you for having me 🙏",
                "What a day. I {what} and it made my week ❤️",
                "Small things matter. Today I {what} 🙏",
            ],
        ),
        (K::Training, true) => {
            pick(rng, &["Extra work 💪 No days off.", "While you were sleeping... 😤💪", "Grind never stops 🔋", "Put the work in when no one's watching 💯"])
        }
        (K::Training, false) => pick(rng, &["A bit of extra work after training.", "Staying sharp. Back at it tomorrow.", "Good session in the gym tonight."]),
        (K::Family, _) => pick(rng, &["Family time ❤️", "Nothing beats a quiet night at home with these ones.", "Best part of the week 👨‍👩‍👧"]),
        (K::Hobby, _) => pick(rng, &["Switching off with a bit of {what} 🎮", "Day off = {what}.", "New hobby unlocked: {what} 😄"]),
        (K::Media, _) => pick(
            rng,
            &["Had a great chat on {what}. Link in bio 🎙️", "Thanks for having me on {what}!", "Spoke about life at {club} on {what}. Give it a listen."],
        ),
        (K::Injury, true) => pick(
            rng,
            &[
                "Gutted. Setbacks are part of it. I'll be back stronger 💪",
                "Not the news I wanted. Head down, rehab starts now 🙏",
                "Can't keep me down for long 😤",
            ],
        ),
        (K::Injury, false) => pick(
            rng,
            &[
                "Disappointed to pick up a knock. Working hard to get back as soon as I can.",
                "Thank you for the messages. Rehab starts tomorrow.",
                "Frustrating, but I'll be back soon.",
            ],
        ),
        (K::Goal | K::GreatGame | K::BadGame, _) => match_template(kind, s, MatchCtx::WIN, rng),
        (K::Status, true) => {
            pick(rng, &["Good day today 🙌", "Back at it tomorrow 💪", "Grateful for every day doing this ⚽", "Locked in 🔒", "Vibes are good 😎"])
        }
        (K::Status, false) => {
            pick(rng, &["Good day at the training ground.", "Back at it tomorrow.", "Enjoying the week. Thanks for the support.", "Rest day. Recharging."])
        }
        (K::Dropped, _) | (K::Cryptic, _) => pick(
            rng,
            &[
                "Patience is a virtue... 🤐",
                "Some things speak for themselves.",
                "Keep working. Your time will come.",
                "🤫",
                "Silence is the best answer.",
                "Not everything is as it seems.",
                "Interesting choices lately. I'll keep my head down. ⏳",
                "Hard work doesn't always get rewarded the way you expect.",
            ],
        ),
        (K::Baby, _) => pick(
            rng,
            &[
                "Our little one has arrived 👶❤️ The best feeling in the world.",
                "Welcome to the world, little one. Daddy's so proud ❤️",
                "Can't describe this feeling. Our family just got bigger 👶",
            ],
        ),
        (K::Signing, _) => pick(
            rng,
            &[
                "✍️ We are delighted to announce the signing of {what}. Welcome to {club}! #TransferNews",
                "🔴 NEW SIGNING: {what} joins {club}. Welcome to the family! #TransferNews",
                "Official ✅ {what} is a {club} player. #TransferNews",
                "🚨 DONE DEAL: {what} puts pen to paper at {club}! #TransferNews",
                "📸 New shirt, new chapter — welcome to {club}, {what}! #TransferNews",
            ],
        ),
        (K::Farewell, _) => pick(
            rng,
            &[
                "Thank you {club}. It's been an honour. Time for a new chapter.",
                "Words can't describe what this club means to me. Thank you for everything ❤️",
                "Goodbyes are never easy. Thank you, {club}.",
                "Memories I'll carry forever. Wishing everyone at {club} nothing but the best 🙏",
            ],
        ),
        (K::Result, _) => pick(rng, &["FT | {score} #Matchday", "Full time. {score} #Matchday", "FULL TIME 🔔 {score} #Matchday"]),
        (K::Matchday, _) => pick(
            rng,
            &[
                "🏟️ MATCHDAY | {club} v {opp} | Kick-off {what} #Matchday",
                "It's matchday! {club} 🆚 {opp} | {what} #Matchday",
                "Game day. {club} v {opp}, {what}. Let's go! #Matchday",
            ],
        ),
        (K::Rumour, _) => pick(
            rng,
            &[
                "Understand {what} 👀 More to follow. #TransferNews",
                "Hearing {what}. Talks at an early stage. #TransferNews",
                "EXCL: {what}. Watch this space. #TransferNews",
                "🚨 TIER 1 UPDATE: {what} — medical and personal terms being discussed! #TransferNews",
                "✈️ Sources tell me {what}. Agent spotted near the training ground today. #TransferNews",
                "Here we go soon? {what} — key 48 hours ahead. #TransferNews",
            ],
        ),
        (K::Story, _) => pick(rng, &["{what}", "Story: {what}", "Big one: {what}", "Breaking: {what}"]),
        (K::MindGames, _) => pick(
            rng,
            &[
                "Looking forward to {opp}. All the pressure is on them, not us. #MindGames",
                "Respect to {opp}, but we're coming for the points. They know it. #MindGames",
                "Interesting to see how {opp} handle the pressure this weekend 😉 #MindGames",
                "Everyone talks up {opp}, let's see if they can back it up on the pitch. #MindGames",
            ],
        ),
        (K::Gloat, _) => pick(
            rng,
            &[
                "Three points against {opp}. Some people should talk less 😉 {score}",
                "What a win. {score} Enjoy the weekend, {opp} 👋",
                "Told you. {score}",
                "Receipts kept. {score} against {opp} — silence on the timeline tonight! 🔥",
            ],
        ),
        (K::Rant, _) => pick(
            rng,
            &[
                "Sick of being the scapegoat. Some people need to look in the mirror.",
                "Funny how nobody talks about the real problem at this club 🙄",
                "I give everything and this is the thanks I get?",
                "Interesting decisions being made... very interesting.",
                "If you're going to blame someone, at least say it to my face.",
            ],
        ),
        (K::Leak, _) => pick(rng, &["EXCLUSIVE: {what} 📸", "PICTURED: {what}", "📸 {what}. Club yet to comment."]),
        (K::Sleuth, _) => pick(rng, &["👀 {what}", "Anyone else noticed {what}? 👀", "Not reading into it but... {what} 🤔"]),
        _ => pick(rng, &["{what}"]),
    }
}

/// A match result from one side's point of view.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Res {
    Win,
    Draw,
    Loss,
}

/// What the words of a match post must agree with: the result, the venue
/// and the competition (no "three points" in a cup tie, no "away end" at
/// home, no "big three points" after a draw).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MatchCtx {
    pub res: Res,
    pub home: bool,
    pub cup: bool,
}

impl MatchCtx {
    pub const WIN: MatchCtx = MatchCtx { res: Res::Win, home: true, cup: false };

    /// The match as `club` saw it (a cup tie won on penalties is a win).
    pub fn of(f: &Fixture, club: Id, home_goals: u8, away_goals: u8, penalties: Option<(u8, u8)>) -> MatchCtx {
        let home = f.home == club;
        let (gf, ga) = if home { (home_goals, away_goals) } else { (away_goals, home_goals) };
        let res = match gf.cmp(&ga) {
            std::cmp::Ordering::Greater => Res::Win,
            std::cmp::Ordering::Less => Res::Loss,
            std::cmp::Ordering::Equal => match penalties {
                Some((h, a)) if (h > a) == home => Res::Win,
                Some(_) => Res::Loss,
                None => Res::Draw,
            },
        };
        MatchCtx { res, home, cup: f.kind != FixtureKind::League && f.kind != FixtureKind::Friendly }
    }
}

/// A line can be said after this match.
fn fits(line: &str, m: MatchCtx) -> bool {
    let l = line.to_lowercase();
    if m.cup && (l.contains("three points") || l.contains(" point") || l.contains("points")) {
        return false;
    }
    if m.home && (l.contains("away end") || l.contains("travelled")) {
        return false;
    }
    if !m.home && l.contains("home crowd") {
        return false;
    }
    if !m.cup && l.contains("next round") {
        return false;
    }
    true
}

fn pick_fit(rng: &mut Rng, lines: &[&'static str], m: MatchCtx) -> &'static str {
    let ok: Vec<&'static str> = lines.iter().copied().filter(|l| fits(l, m)).collect();
    if ok.is_empty() {
        "{score}"
    } else {
        pick(rng, &ok)
    }
}

/// Words for a player's post after a match, by the result, venue and competition.
pub fn match_template(kind: K, s: Style, m: MatchCtx, rng: &mut Rng) -> &'static str {
    let l = loud(s);
    let lines: &[&'static str] = match (kind, m.res, l) {
        (K::Goal, Res::Win, true) => &[
            "WHAT A FEELING ⚽🔥 {score}",
            "Get in!!! {score} 💥 Thank you {club} fans!",
            "That's why we work every day 😤⚽ {score}",
            "Feeling unstoppable right now 🚀 {score}",
            "Limbs in the away end! ⚽🔥 {score} #Matchday",
            "Home crowd was unreal tonight 🏟️⚽ {score}",
            "Back of the net — nothing beats that roar 🙌 {score}",
            "Put it on a plate and buried it ⚽🎯 {score}",
        ],
        (K::Goal, Res::Win, false) => &[
            "Happy to help the team. {score} Big three points.",
            "Great team performance. Pleased to get on the scoresheet. {score}",
            "{score} On to the next one.",
            "Important goal at a big moment. Proud of the shift from everyone. {score}",
            "Three points and a goal — can't ask for much more. {score}",
            "Through to the next round and on the scoresheet. Proud of the lads. {score}",
        ],
        (K::Goal, Res::Draw, true) => {
            &["Buzzing to score, gutted not to win it 😤 {score}", "Got one, wanted the win. Go again 💪 {score}", "Goal's nice, the point isn't 😤 {score}"]
        }
        (K::Goal, Res::Draw, false) => &[
            "Pleased to score, but we wanted the win. {score}",
            "A point. We take the positives and go again. {score}",
            "Happy to get on the scoresheet. Still everything to play for. {score}",
        ],
        (K::Goal, Res::Loss, true) => &["Scoring means nothing without the result. We go again 😤 {score}", "Gutted. The goal doesn't matter today. {score}"],
        (K::Goal, Res::Loss, false) => {
            &["Nice to score, but the result is what counts. We'll be back. {score}", "Disappointing result. Thanks for the support as always. {score}"]
        }
        (K::GreatGame, Res::Win, true) => &[
            "What a night 🔥 {score} Proud of this team!",
            "Big performance from the boys 💪 {score}",
            "This is what we do 😤 {score}",
            "Under the lights, three points in the bag ⚡ {score} #Matchday",
            "Statement win from start to finish! 🔥🙌 {score}",
            "Into the next round 🔥 What a team. {score}",
        ],
        (K::GreatGame, Res::Win, false) => &[
            "Good team effort today. {score}",
            "Pleased with the performance. Recover and go again. {score}",
            "{score} Thanks for the support as always.",
            "Solid display and a deserved result. Focus turns to the next fixture. {score}",
            "Every single player fought for the badge today. {score}",
        ],
        (K::GreatGame, Res::Draw, true) => &["Left everything out there 💪 {score}", "Proud of the fight. Should've won it 😤 {score}"],
        (K::GreatGame, Res::Draw, false) => &["Good performance, frustrating result. {score}", "Gave everything. We go again. {score}"],
        (K::GreatGame, Res::Loss, _) => &["Proud of the boys even if the result didn't come. {score}", "Gave it everything. Not our day. {score}"],
        (K::BadGame, Res::Loss, true) => &[
            "Not good enough today. I know that. I'll fix it.",
            "On me today. Back stronger.",
            "Tough one. Heads up 🙏",
            "No excuses from us. The fans deserved way better today.",
            "Hurts to lose like that. We owe everyone a reaction next match.",
        ],
        (K::BadGame, Res::Loss, false) => &[
            "Not our day. We go again.",
            "Disappointing result. We'll learn from it.",
            "Hard to take. Thank you to the fans who travelled.",
            "Below our standards today. Back on the training pitch tomorrow.",
        ],
        (K::BadGame, Res::Draw, _) => &["Not good enough from me today. {score}", "Should have won that. I'll be better."],
        (K::BadGame, Res::Win, _) => &["The team got me through today. I'll be better.", "Glad of the result. My own game wasn't there."],
        _ => &["{score}"],
    };
    pick_fit(rng, lines, m)
}

/// What fans say, by mood and kind of fan.
fn fan_line(mood: i8, kind: super::FanKind, rng: &mut Rng) -> (&'static str, Tone) {
    use super::FanKind as F;
    if mood >= tune::mood::HYPE() {
        match kind {
            F::Doomer => (pick(rng, &["Fine, I'll admit it. This team is decent.", "Waiting for it all to go wrong... but not yet."]), Tone::Happy),
            F::Stats => {
                (pick(rng, &["Best points-per-game run in years. The numbers back it up 📈", "Underlying numbers are elite right now 📊"]), Tone::Happy)
            }
            F::Banter => (pick(rng, &["Rivals in shambles 😂", "Can't stop smiling at work today 😂⚽"]), Tone::Funny),
            _ => (
                pick(
                    rng,
                    &[
                        "What a time to be a {club} fan 🔥",
                        "Never seen us play like this. Believe! 💪",
                        "I love this team ❤️ #{tag}",
                        "Sold out again. Get behind the lads! #{tag}",
                    ],
                ),
                Tone::Happy,
            ),
        }
    } else if mood <= tune::mood::OUT() {
        match kind {
            F::Optimist => (pick(rng, &["Stick together. It'll turn.", "Still believe in this squad. One win changes everything."]), Tone::Sad),
            F::Stats => {
                (pick(rng, &["Worst run since records began 📉 Something has to change.", "Conceding way too many. The numbers don't lie."]), Tone::Critical)
            }
            F::Banter => (pick(rng, &["Watching us defend is my new horror film 😂😭", "At this point I'd rather watch paint dry"]), Tone::Funny),
            _ => (
                pick(
                    rng,
                    &[
                        "Enough is enough. #{out}",
                        "Same mistakes every week. #{out}",
                        "Not good enough. The fans deserve better. #{out}",
                        "Embarrassing. #{out}",
                    ],
                ),
                Tone::Angry,
            ),
        }
    } else {
        match kind {
            F::Stats => {
                (pick(rng, &["Mid-table form, mid-table numbers. Need a spark.", "Interesting stat: we've scored first in most games."]), Tone::Neutral)
            }
            F::Veteran => (pick(rng, &["Seen better, seen worse. Up the {nick}!", "Forty years and I'm still here. Come on {club}."]), Tone::Neutral),
            F::Banter => (pick(rng, &["Who's coming to the game? Pints after 🍻", "Need a new away kit, mine's seen things"]), Tone::Funny),
            _ => (
                pick(
                    rng,
                    &["Big game coming up. Need the lads to show up.", "Who would you start up front? Discuss.", "Not bad, not great. Come on {club}! #{tag}"],
                ),
                Tone::Neutral,
            ),
        }
    }
}

pub(crate) fn club_tag(world: &World, club: Id) -> String {
    world.club(club).map(|c| super::slug(&c.short_name)).unwrap_or_default()
}

/// The "#...Out" tag for the human player (or the board if he owns the club).
pub(crate) fn out_tag(world: &World, career: &Career) -> String {
    let last = super::slug(&career.profile.last_name);
    if career.seat.manager && !last.is_empty() {
        format!("{last}Out")
    } else if career.seat.manager {
        "ManagerOut".to_string()
    } else {
        format!("{}BoardOut", club_tag(world, career.club_id))
    }
}

fn rng_for(career: &Career, label: &str) -> Rng {
    Rng::new(career.seed ^ hash_str(&format!("kickfeed-{label}-{}", career.date)))
}

/// A player's surname, as a scoreline or a highlight names him.
fn surname(world: &World, who: Who) -> String {
    match who {
        Who::Player(i) => world.player(i).map(|p| p.person.last_name.clone()).unwrap_or_default(),
        _ => String::new(),
    }
}

fn handles(world: &World, career: &Career, mates: &[Who]) -> String {
    mates.iter().filter_map(|m| Author::of(*m)).map(|a| super::handle(world, career, a)).collect::<Vec<_>>().join(" ")
}

fn score_line(world: &World, f: &Fixture) -> String {
    let Some(r) = &f.result else { return String::new() };
    let n = |c: Id| world.club(c).map(|x| x.short_name.clone()).unwrap_or_default();
    format!("{} {}-{} {}", n(f.home), r.home_goals, r.away_goals, n(f.away))
}

// ------------------------------------------------------------ daily

pub fn daily(world: &World, career: &mut Career) {
    life_posts(world, career);
    state_posts(world, career);
    news_posts(world, career);
    matchday(world, career);
    rants(world, career);
    fan_chatter(world, career);
    super::follow::daily(world, career);
}

/// The evening's activities, in the players' own words.
fn life_posts(world: &World, career: &mut Career) {
    let today = career.date;
    let club = career.club_id;
    let acts: Vec<crate::talk::life::Act> = career.talk.life.log.iter().filter(|a| a.d == today).cloned().collect();
    let mut rng = rng_for(career, "life");
    let mut posted: Vec<Who> = Vec::new();
    for a in acts {
        let Who::Player(id) = a.who else { continue };
        let Some(p) = world.player(id).filter(|p| p.club_id == Some(club)) else { continue };
        if posted.contains(&a.who) {
            continue;
        }
        let t = &p.hidden.personality;
        let st = style(t);
        let note = a.note.to_lowercase();
        let (kind, base, importance, preset, scene) = match a.a {
            Activity::NightOut if note.contains("late in") => continue,
            Activity::NightOut if note.contains("row with") => continue,
            Activity::NightOut if note.contains("papers") => (K::Leak, 0.0, 7, "candid", "a paparazzi photo taken from across a city street at night, walking out of a nightclub door, squinting into the camera flash, coat over one arm"),
            // Professionals keep nights out off social media.
            Activity::NightOut => (
                K::NightOut,
                tune::rate::NIGHT_OUT() * (1.2 - super::f(t.professionalism)),
                4,
                "candid",
                "a phone selfie held at arm's length with teammates crowding into the frame at a restaurant table in the city at night, plates and glasses, warm lights",
            ),
            Activity::Social => (K::Social, tune::rate::SOCIAL(), 3, "candid", "a relaxed group photo with teammates standing together outdoors, arms round shoulders, laughing, casual clothes"),
            Activity::Charity => (K::Charity, tune::rate::CHARITY(), 6, "candid_training", "crouching down to high-five children at a community football event on an artificial pitch, smiling, bright daylight"),
            Activity::Gym => (K::Training, tune::rate::GYM(), 2, "candid_training", "a mirror selfie in the club gym after a workout, phone in one hand, slightly out of breath, racks of weights behind"),
            Activity::ExtraTraining => (K::Training, tune::rate::EXTRA_TRAINING(), 3, "candid_training", "wide shot from behind the goal, striking a ball alone on an empty training pitch at dusk, a bag of balls at his feet, long shadows"),
            Activity::Family => (K::Family, tune::rate::FAMILY(), 2, "candid", "sitting on the sofa at home laughing with family, a cosy living room, warm lamp light"),
            Activity::Hobby => (K::Hobby, tune::rate::HOBBY(), 2, "candid", "leaning forward on a sofa holding a game controller, eyes on the television, in a hoodie, a warm living room at night"),
            Activity::Media => (K::Media, tune::rate::MEDIA(), 4, "candid", "seated at a podcast desk mid-conversation, leaning towards a microphone and gesturing with one hand, headphones on, studio lights"),
            Activity::Leisure => match crate::talk::life::pastime_of(&a.note) {
                Some(pt) => {
                    let kind = match pt.post {
                        "family" => K::Family,
                        "social" => K::Social,
                        "charity" => K::Charity,
                        "media" => K::Media,
                        "status" => K::Status,
                        _ => K::Hobby,
                    };
                    (kind, tune::rate::LEISURE(), 3, "candid", pt.scene)
                }
                None => continue,
            },
            Activity::Personal if note.contains("father") => (K::Baby, 1.0, 9, "candid", "cradling a newborn baby in both arms in a hospital room, looking down at the baby, emotional, soft window light"),
            Activity::Personal
                if note.contains("hurt") || note.contains("strain") || note.contains("knock") || note.contains("ankle") || note.contains("slipped") =>
            {
                (K::Injury, tune::rate::INJURY(), 5, "candid_training", "sitting on a physio table in the club treatment room with an ice pack strapped to the injury, looking at it")
            }
            _ => continue,
        };
        let chance = if kind == K::Leak || kind == K::Baby { base.max(0.9) } else { base * posty(t) };
        if !rng.chance(chance) {
            continue;
        }
        posted.push(a.who);
        let what = match a.a {
            Activity::Social => a.note.split(" with ").next().unwrap_or("dinner").to_lowercase(),
            Activity::Charity => note.clone(),
            Activity::Hobby => pick(&mut rng, &["golf", "the PlayStation", "fishing", "chess", "padel"]).to_string(),
            Activity::Media => pick(&mut rng, &["the club podcast", "a fan podcast", "a radio show", "a YouTube channel"]).to_string(),
            Activity::Leisure => lower_first(&a.note),
            _ => String::new(),
        };
        let minute = 19 * 60 + rng.range_u32(30, 230) as u16;
        if kind == K::Leak {
            // The papers post the photo; the player does not.
            let Some(j) = world.journalists.first().map(|j| j.id) else { continue };
            let j = pick_journalist(world, &mut rng).unwrap_or(j);
            let text = fill(template(K::Leak, Style::Pro, &mut rng), &[("what", format!("{} leaving a nightclub in the early hours", p.person.full_name()))]);
            let d = Draft::new(Author::Journalist(j), K::Leak, Tone::Critical, text, 7)
                .topic(format!("{} pictured leaving a nightclub in the early hours", p.person.full_name()))
                .at(minute + 120)
                .tag(Author::Player(id))
                .photo(Author::Player(id), "candid", scene);
            publish(world, career, d);
            continue;
        }
        let mates: Vec<Who> = a.with.iter().copied().filter(|w| matches!(w, Who::Player(_))).collect();
        let own_line = if a.a == Activity::Leisure { crate::talk::life::pastime_of(&a.note).and_then(|pt| pastime_line(pt.key, &mut rng)) } else { None };
        let text = fill(
            own_line.unwrap_or_else(|| template(kind, st, &mut rng)),
            &[("mates", handles(world, career, &mates)), ("what", what.clone()), ("club", world.club(club).map(|c| c.name.clone()).unwrap_or_default())],
        );
        let tone = match kind {
            K::Injury => Tone::Sad,
            K::Baby | K::Charity => Tone::Proud,
            K::Hobby | K::Social => Tone::Funny,
            _ => Tone::Happy,
        };
        let mut d = Draft::new(Author::Player(id), kind, tone, text.trim(), importance)
            .topic(format!("{}: {}", p.person.full_name(), a.note))
            .at(minute)
            .photo(Author::Player(id), preset, scene);
        for a in mates.iter().filter_map(|m| Author::of(*m)) {
            d = d.tag(a);
        }
        // A night out posted before a match: the hangover shows.
        if kind == K::NightOut && crate::career::pds::has(career, id, S::Hungover) {
            d = d.hint(S::Hungover);
        }
        publish(world, career, d);
        // The player finds out about a night out from the post itself.
        if kind == K::NightOut {
            if let Some(act) = career.talk.life.log.iter_mut().rev().find(|x| x.d == today && x.who == a.who && x.a == Activity::NightOut) {
                if act.heard.is_none() {
                    act.heard = Some(Heard::Social);
                }
            }
        }
    }
}

/// A reporter, any of them (not always the same few).
pub(crate) fn pick_journalist(world: &World, rng: &mut Rng) -> Option<Id> {
    if world.journalists.is_empty() {
        return None;
    }
    let n = world.journalists.len();
    Some(world.journalists[rng.range_u32(0, n as u32 - 1) as usize].id)
}

/// States that started today show in posts, often before anyone tells you.
fn state_posts(world: &World, career: &mut Career) {
    let today = career.date;
    let club = career.club_id;
    let entries: Vec<crate::career::pds::LogEntry> = career.pds.log.iter().filter(|e| e.d == today && e.on).cloned().collect();
    let mut rng = rng_for(career, "states");
    for e in entries {
        let Holder::Player(id) = e.who else { continue };
        let Some(p) = world.player(id).filter(|p| p.club_id == Some(club) && p.squad == SquadRole::Senior) else { continue };
        let t = &p.hidden.personality;
        let st = style(t);
        let (kind, tone, importance, texts, scene): (K, Tone, u8, &[&str], &str) = match e.kind {
            S::Homesick => (
                K::Cryptic,
                Tone::Sad,
                5,
                &[
                    "Missing home a lot lately 🌧️",
                    "Some days you just miss the people you love most.",
                    "Home is where the heart is 💭",
                    "Counting the days until I see my family again.",
                ],
                "sitting by a rainy window at home, chin on one hand, looking out, thoughtful",
            ),
            S::Frustrated => (
                K::Cryptic,
                Tone::Cryptic,
                5,
                &[
                    "Patience is running thin... 🤐",
                    "Hard work should be rewarded.",
                    "Keep quiet and keep working. For now.",
                    "Some things I'll keep to myself.",
                ],
                "",
            ),
            S::WantsOut | S::Unsettled => (
                K::Cryptic,
                Tone::Cryptic,
                6,
                &[
                    "New chapters are written by those brave enough to turn the page.",
                    "Sometimes you have to do what's best for you.",
                    "Grateful for everything. Thinking about the future.",
                    "Big decisions ahead 🤔",
                ],
                "",
            ),
            S::FamilyWorries => (
                K::Cryptic,
                Tone::Sad,
                4,
                &["Thoughts are with my family right now 🙏", "Football isn't everything. Family first.", "Tough week away from the pitch."],
                "",
            ),
            S::Distracted => {
                (K::Cryptic, Tone::Cryptic, 4, &["A lot going on right now.", "Head's all over the place lately.", "Need to switch off for a bit."], "")
            }
            S::ConfidenceBoost | S::OnSong | S::Buzzing => (
                K::Status,
                Tone::Happy,
                4,
                if loud(st) {
                    &["Feeling sharp 🔥 Let's keep this going!", "Confidence is everything 😤", "Can't wait for the next game ⚽🔥"]
                } else {
                    &["Feeling good. Keep working.", "Enjoying my football right now.", "Good week of training. Ready for the weekend."]
                },
                "jogging across the training pitch with a big smile, a ball under one arm, sunny day",
            ),
            S::Burnout => (K::Cryptic, Tone::Sad, 4, &["Body says rest. Mind says go. 😮‍💨", "Need a few days to recharge.", "Running on empty lately."], ""),
            S::FearOfInjury => (
                K::Status,
                Tone::Neutral,
                4,
                &[
                    "Back on the grass. Taking it one step at a time.",
                    "Still a bit nervous, but happy to be back 🙏",
                    "Long road. Not there yet but getting closer.",
                ],
                "back on the training pitch after injury, carefully passing a ball with the inside of his foot, a physio watching",
            ),
            S::Feud => {
                // Unfollows: the fans notice.
                if let Some(other) = career.pds.players.get(&id).and_then(|l| l.iter().find(|s| s.kind == S::Feud).and_then(|s| s.with)) {
                    sleuth_unfollow(world, career, id, other, &mut rng);
                }
                continue;
            }
            _ => continue,
        };
        // Known states are less of a clue; hidden ones post less often.
        let chance = tune::rate::STATE_HINT() * posty(t) * if e.known { 0.6 } else { 1.0 };
        if !rng.chance(chance) {
            continue;
        }
        let text = texts[rng.range_u32(0, texts.len() as u32 - 1) as usize];
        let minute = 18 * 60 + rng.range_u32(0, 300) as u16;
        let mut d = Draft::new(Author::Player(id), kind, tone, text, importance)
            .topic(format!("{} feels {}: {}", p.person.full_name(), crate::pds::def(e.kind).name, e.cause))
            .at(minute)
            .hint(e.kind);
        if !scene.is_empty() {
            // Moments on the training pitch are in training wear; the rest in their own clothes.
            let kind = if scene.contains("training pitch") { "candid_training" } else { "candid" };
            d = d.photo(Author::Player(id), kind, scene);
        }
        publish(world, career, d);
        // Wanting out: he likes a bigger club's post.
        if e.kind == S::WantsOut {
            like_elsewhere(world, career, id, &mut rng);
        }
    }
}

fn sleuth_unfollow(world: &World, career: &mut Career, a: Id, b: Id, rng: &mut Rng) {
    let ka = Author::Player(a).key();
    let kb = Author::Player(b).key();
    let list = career.kickfeed.unfollowed.entry(ka.clone()).or_default();
    if list.contains(&kb) {
        return;
    }
    list.push(kb);
    career.kickfeed.unfollowed.entry(Author::Player(b).key()).or_default().push(ka);
    let fans = fans_of(world, career, career.club_id);
    if fans.is_empty() {
        return;
    }
    let fan = fans[rng.range_u32(0, fans.len() as u32 - 1) as usize];
    let ha = super::handle(world, career, Author::Player(a));
    let hb = super::handle(world, career, Author::Player(b));
    let text = fill(template(K::Sleuth, Style::Joker, rng), &[("what", format!("{ha} and {hb} don't follow each other any more"))]);
    let d = Draft::new(Author::Fan(fan), K::Sleuth, Tone::Cryptic, text, 5)
        .topic("two teammates unfollowed each other")
        .at(21 * 60 + 15)
        .tag(Author::Player(a))
        .tag(Author::Player(b))
        .hint(S::Feud);
    publish(world, career, d);
}

/// A player who wants out likes a bigger club's post.
fn like_elsewhere(world: &World, career: &mut Career, id: Id, rng: &mut Rng) {
    let ours = world.club(career.club_id).map(|c| c.reputation).unwrap_or(50);
    let bigger: Vec<Id> = world.clubs.iter().filter(|c| c.reputation > ours + 5).map(|c| c.id).collect();
    if bigger.is_empty() {
        return;
    }
    let c = bigger[rng.range_u32(0, bigger.len() as u32 - 1) as usize];
    let name = world.club(c).map(|x| x.name.clone()).unwrap_or_default();
    let text = pick(rng, &["Big week ahead for the club 💪", "Training today ☀️", "Inside the dressing room after the win 🎥"]);
    let d = Draft::new(Author::Club(c), K::Status, Tone::Happy, text, 3).topic(format!("{name} club account post")).at(17 * 60).photo(
        Author::Club(c),
        "stadium_inside",
        "the club's dressing room, shirts hanging",
    );
    let post = publish(world, career, d);
    if let Some(p) = career.kickfeed.post_mut(post) {
        p.likes.push(Author::Player(id));
        p.hint = Some(S::WantsOut);
    }
    let fans = fans_of(world, career, career.club_id);
    if let Some(&fan) = fans.first() {
        let who = super::handle(world, career, Author::Player(id));
        let text = format!("👀 {who} liking {name}'s posts at 1am... nothing to see here");
        let d = Draft::new(Author::Fan(fan), K::Sleuth, Tone::Cryptic, text, 5)
            .topic("a player liked a bigger club's post")
            .at(23 * 60)
            .tag(Author::Player(id))
            .hint(S::WantsOut);
        publish(world, career, d);
    }
}

/// Today's news: signings, departures, rumours, sackings.
fn news_posts(world: &World, career: &mut Career) {
    use crate::career::news::Category as C;
    let today = career.date;
    let club = career.club_id;
    let items: Vec<crate::career::news::NewsItem> = career.news.items.iter().filter(|n| n.date == today).cloned().collect();
    let mut rng = rng_for(career, "news");
    let club_name = world.club(club).map(|c| c.name.clone()).unwrap_or_default();
    let mut journalist_posts = 0;
    for n in items {
        let ours = n.clubs.contains(&club);
        match n.category {
            C::Transfer if ours => {
                for &pid in &n.players {
                    let Some(p) = world.player(pid) else { continue };
                    if p.club_id == Some(club) {
                        // A signing: the club account's announcement waits for approval.
                        let manages = career.seat.manager || career.seat.owner || career.seat.director;
                        let text = fill(
                            template(K::Signing, Style::Pro, &mut rng),
                            &[("what", super::handle(world, career, Author::Player(pid))), ("club", club_name.clone())],
                        );
                        let mut d = Draft::new(Author::Club(club), K::Signing, Tone::Proud, text, 8)
                            .topic(format!("{club_name} sign {}", p.person.full_name()))
                            .at(12 * 60)
                            .tag(Author::Player(pid))
                            .photo(Author::Player(pid), "signing", format!("unveiled as a new signing, holding up the {club_name} shirt, stadium background"));
                        if manages {
                            d = d.draft();
                        }
                        publish(world, career, d);
                        let st = style(&p.hidden.personality);
                        let hello =
                            if loud(st) { "Buzzing to be here!! Let's make history 🔥✍️" } else { "Delighted to join. Can't wait to get started." };
                        let d = Draft::new(
                            Author::Player(pid),
                            K::Signing,
                            Tone::Happy,
                            format!("{hello} {}", super::handle(world, career, Author::Club(club))),
                            6,
                        )
                        .topic(format!("{} on joining {club_name}", p.person.full_name()))
                        .at(14 * 60)
                        .tag(Author::Club(club));
                        publish(world, career, d);
                    } else if p.club_id != Some(club) && career.kickfeed.posts.iter().all(|x| !(x.kind == K::Farewell && x.by == Author::Player(pid))) {
                        // Leaving: a farewell.
                        let text = fill(template(K::Farewell, Style::Humble, &mut rng), &[("club", club_name.clone())]);
                        let d = Draft::new(Author::Player(pid), K::Farewell, Tone::Sad, text, 6)
                            .topic(format!("{} leaves {club_name}", p.person.full_name()))
                            .at(16 * 60)
                            .tag(Author::Club(club));
                        publish(world, career, d);
                    }
                }
            }
            C::Rumour | C::Manager | C::Press | C::Award if journalist_posts < 3 => {
                // Charity days and fan podcasts are not worth a reporter's post.
                let soft = ["visited", "coaching session", "food bank", "community pitch", "fan podcast", "schools"].iter().any(|w| n.headline.contains(w));
                let relevant = !soft && (ours || n.importance >= 4);
                if !relevant || !rng.chance(tune::rate::JOURNALIST()) {
                    continue;
                }
                let Some(j) = pick_journalist(world, &mut rng) else { continue };
                let kind = if n.category == C::Rumour { K::Rumour } else { K::Story };
                let what = n.headline.trim_end_matches('.').to_string();
                let what = if kind == K::Rumour { lower_first(&what) } else { what };
                let text = fill(template(kind, Style::Pro, &mut rng), &[("what", what)]);
                let mut d = Draft::new(Author::Journalist(j), kind, Tone::Neutral, text, if ours { 5 } else { 3 })
                    .topic(n.headline.clone())
                    .at(10 * 60 + rng.range_u32(0, 480) as u16);
                for &c in n.clubs.iter().take(2) {
                    d = d.tag(Author::Club(c));
                }
                publish(world, career, d);
                journalist_posts += 1;
            }
            _ => {}
        }
    }
}

/// A post in the player's words for a pastime (None: the kind's usual lines).
fn pastime_line(key: &str, rng: &mut Rng) -> Option<&'static str> {
    Some(match key {
        "gaming" => pick(rng, &["PlayStation night with {mates} 🎮 Someone's getting battered 😂", "Gaming night. Still the best on the squad 🎮😎"]),
        "throwback" => pick(rng, &["#Throwback to where it all started ❤️ Never forget the journey.", "Little me had big dreams 🙏 #TBT"]),
        "family_day" => pick(rng, &["Days like this 💛", "Family day. Recharged 🙌"]),
        "partner" => pick(rng, &["Date night ❤️", "Best company 🥂"]),
        "famous" => pick(rng, &["What a night! Great to meet a legend of music 🎤🙌", "Surreal evening 🎤 Thanks for having me!"]),
        "fans" => pick(rng, &["Always love meeting you guys in town ❤️ Thanks for the support!", "Bumped into some of our fans today. You're the best 🙏"]),
        "cafe" => pick(rng, &["Coffee and autographs ☕✍️ Thanks for coming down!", "Lovely morning meeting the young fans ☕❤️"]),
        "shoot" => pick(rng, &["New boots, who dis? 👟🔥", "Fun day on set 📸 Something special coming soon..."]),
        "stream" => pick(rng, &["Live now 🎮 Come say hi!", "Thanks to everyone who joined the stream tonight 🎮❤️"]),
        "barber" => pick(rng, &["Fresh 💈", "New week, new trim 💈😎"]),
        "worship" => pick(rng, &["Grateful 🙏", "Peace and family 🙏"]),
        "badges" => pick(rng, &["Back to the books 📚 Thinking about the future already.", "Coaching course homework 📋 The game never stops teaching."]),
        "language" => pick(rng, &["Lesson number ten ✅ Getting there slowly 😅", "Learning the language, one word at a time 📖"]),
        "business" => pick(rng, &["Proud of what we're building off the pitch 🍽️", "Come and try the new menu 👨‍🍳"]),
        "courtside" => pick(rng, &["Courtside tonight 🏀🔥", "Great night at the basketball 🏀"]),
        "mentor" => pick(rng, &["Spent the evening with our academy boys. The future is bright ⭐", "Passing on what I've learned. These kids have talent ⚽"]),
        "cooking" => pick(rng, &["Chef mode 👨‍🍳 Results may vary 😂", "Cooking class with {mates}. Masterchef next? 😂"]),
        "padel" => pick(rng, &["Padel with {mates} 🎾 I let them win 😂", "Padel session 🎾 Competitive as always"]),
        "fishing" => pick(rng, &["Peace and quiet 🎣", "Nothing biting today but who cares 🎣"]),
        "golf_staff" => pick(rng, &["Golf with the staff ⛳ Not saying who won...", "Out on the course ⛳ Handicap is a work in progress"]),
        "car" => pick(rng, &["New ride 🚗", "Treated myself 🏎️"]),
        "hometown" => pick(rng, &["Back home. Never forget where you came from ❤️", "Hometown love 🏡"]),
        "reading" => pick(rng, &["Quiet night with a good book 📖", "Recommend me your next read 📚"]),
        "cinema" => pick(rng, &["Movie night 🍿", "Cinema with {mates} 🍿 No spoilers!"]),
        "dog" => pick(rng, &["Best boy 🐶", "Walkies 🐕🍂"]),
        "concert" => pick(rng, &["What a show 🎶🔥", "Concert night 🎤"]),
        "cards" => pick(rng, &["Cards with {mates} 🃏 Someone owes me dinner", "Hotel card school is back 🃏😂"]),
        "hospital" => pick(rng, &["The bravest kids I know ❤️ Thank you for having us.", "Humbling visit today. Big respect to the staff and families 🙏"]),
        _ => return None,
    })
}

fn lower_first(s: &str) -> String {
    let mut c = s.chars();
    match c.next() {
        Some(x) => x.to_lowercase().collect::<String>() + c.as_str(),
        None => String::new(),
    }
}

/// The day before a match: the club's matchday post (for the morning) and
/// rival managers' mind games.
fn matchday(world: &World, career: &mut Career) {
    let club = career.club_id;
    let tomorrow = career.date.add_days(1);
    let Some(f) = career.season.fixtures.iter().find(|f| f.date == tomorrow && (f.home == club || f.away == club)).cloned() else { return };
    let mut rng = rng_for(career, "matchday");
    let opp = if f.home == club { f.away } else { f.home };
    let names = |c: Id| world.club(c).map(|x| x.name.clone()).unwrap_or_default();
    let ko = f.ko();
    let time = format!("{:02}:{:02}", ko / 60, ko % 60);
    let text =
        fill(template(K::Matchday, Style::Pro, &mut rng), &[("club", names(f.home)), ("opp", names(if f.home == club { opp } else { club })), ("what", time)]);
    let text = format!("{text} #{}", club_tag(world, club));
    let d =
        Draft::new(Author::Club(club), K::Matchday, Tone::Happy, text, 4).on(tomorrow).at(9 * 60 + 30).tag(Author::Club(opp)).fixture(f.id).topic("matchday");
    publish(world, career, d);
    // Mind games from the other manager before a big one.
    let big = f.kind != FixtureKind::Friendly && (crate::career::pds::context::derby(world, &f) || f.kind != FixtureKind::League);
    if big && rng.chance(tune::rate::MIND_GAMES() * 2.0) || rng.chance(tune::rate::MIND_GAMES() * 0.3) {
        if let Some(m) = world.club_staff(opp).find(|s| s.role == crate::model::StaffRole::Manager) {
            let text = fill(template(K::MindGames, style(&m.personality), &mut rng), &[("opp", super::handle(world, career, Author::Club(club)))]);
            let d = Draft::new(Author::Staff(m.id), K::MindGames, Tone::Cryptic, text, 6)
                .topic(format!("{} plays mind games before facing {}", m.person.full_name(), names(club)))
                .at(18 * 60)
                .tag(Author::User)
                .tag(Author::Club(club))
                .fixture(f.id);
            publish(world, career, d);
        }
    }
}

/// Controversial, unhappy players say too much, and delete it the next day.
fn rants(world: &World, career: &mut Career) {
    let club = career.club_id;
    let mut rng = rng_for(career, "rants");
    let ids: Vec<Id> = world.squad(club).filter(|p| p.squad == SquadRole::Senior && p.hidden.personality.controversy >= 70).map(|p| p.id).collect();
    for id in ids {
        if career.talk.mood(id) > -35 || !rng.chance(tune::rate::RANT() * 0.15) {
            continue;
        }
        let Some(p) = world.player(id) else { continue };
        let text = template(K::Rant, Style::Spicy, &mut rng);
        let d = Draft::new(Author::Player(id), K::Rant, Tone::Angry, text, 7)
            .topic(format!("{} lets off steam about his situation at the club", p.person.full_name()))
            .at(23 * 60 + 20)
            .hint(S::Frustrated);
        publish(world, career, d);
        career.talk.add(
            career.date,
            crate::talk::facts::Draft::new(
                crate::talk::Topic::Media,
                crate::talk::Scope::Public,
                2,
                format!("{} posted an angry message on Kickfeed about his situation.", p.person.full_name()),
            )
            .about(Who::Player(id))
            .club(club),
        );
    }
}

/// The fans talk every day, more before and after matches.
fn fan_chatter(world: &World, career: &mut Career) {
    let club = career.club_id;
    let fans = fans_of(world, career, club);
    if fans.is_empty() {
        return;
    }
    let mut rng = rng_for(career, "fans");
    let mood = career.kickfeed.fan_mood;
    let tag = club_tag(world, club);
    let out = out_tag(world, career);
    let nick = world.club(club).map(|c| if c.nickname.is_empty() { c.short_name.clone() } else { c.nickname.clone() }).unwrap_or_default();
    let cname = world.club(club).map(|c| c.short_name.clone()).unwrap_or_default();
    for i in 0..tune::rate::FAN_POSTS() {
        if !rng.chance(tune::rate::FAN_DAY()) {
            continue;
        }
        let fan = fans[(rng.range_u32(0, fans.len() as u32 - 1) as usize + i) % fans.len()];
        let kind = career.kickfeed.fans.iter().find(|f| f.id == fan).map(|f| f.kind).unwrap_or(super::FanKind::Optimist);
        let (line, tone) = fan_line(mood, kind, &mut rng);
        let text = fill(line, &[("club", cname.clone()), ("tag", tag.clone()), ("out", out.clone()), ("nick", nick.clone())]);
        let d = Draft::new(Author::Fan(fan), K::FanTalk, tone, text, 2).at(8 * 60 + rng.range_u32(0, 14 * 60) as u16).topic("fans talking");
        publish(world, career, d);
    }
}

// ------------------------------------------------------------ matches

/// After one of the club's matches: the club account, the scorers, the
/// heroes and villains, the journalists, a rival's gloat and the fans. (The
/// fan mood itself moves in `supporters`, whatever the Kickfeed settings.)
pub fn after_match(world: &World, career: &mut Career, f: &Fixture, outcome: &MatchOutcome) {
    let club = career.club_id;
    if f.home != club && f.away != club {
        return;
    }
    let side: u8 = if f.home == club { 0 } else { 1 };
    let opp = if side == 0 { f.away } else { f.home };
    let (gf, ga) = if side == 0 { (outcome.home_goals, outcome.away_goals) } else { (outcome.away_goals, outcome.home_goals) };
    let ctx = MatchCtx::of(f, club, outcome.home_goals, outcome.away_goals, outcome.penalties);
    let mut rng = rng_for(career, &format!("match-{}", f.id));
    let names = |c: Id| world.club(c).map(|x| x.short_name.clone()).unwrap_or_default();
    let pens = outcome.penalties.map(|(h, a)| format!(" ({h}-{a} pens)")).unwrap_or_default();
    let score = format!("{} {}-{} {}{pens}", names(f.home), outcome.home_goals, outcome.away_goals, names(f.away));
    let ko = f.ko();
    let ft = ko + 115;
    let friendly = f.kind == FixtureKind::Friendly;
    // The club account.
    let ours: Vec<&crate::matchsim::PlayerMatchStats> = outcome.players.iter().filter(|p| p.team == side && p.minutes > 0).collect();
    let goal_names: Vec<String> = ours
        .iter()
        .filter(|p| p.goals > 0)
        .map(|p| {
            let n = surname(world, Who::Player(p.id));
            if p.goals > 1 {
                format!("{n} ({})", p.goals)
            } else {
                n
            }
        })
        .collect();
    let result_text = {
        let base = fill(template(K::Result, Style::Pro, &mut rng), &[("score", score.clone())]);
        if goal_names.is_empty() {
            base
        } else {
            format!("{base}\n⚽ {}", goal_names.join(", "))
        }
    };
    let tone = match ctx.res {
        Res::Win => Tone::Happy,
        Res::Draw => Tone::Neutral,
        Res::Loss => Tone::Sad,
    };
    let d = Draft::new(Author::Club(club), K::Result, tone, result_text, if friendly { 3 } else { 6 })
        .at(ft)
        .fixture(f.id)
        .tag(Author::Club(opp))
        .topic(score.clone());
    publish(world, career, d);
    if friendly {
        return;
    }
    // Players.
    let mut best: Vec<&&crate::matchsim::PlayerMatchStats> = ours.iter().collect();
    best.sort_by(|a, b| b.rating.partial_cmp(&a.rating).unwrap_or(std::cmp::Ordering::Equal));
    let mut posted = 0;
    for l in best.iter() {
        if posted >= 3 {
            break;
        }
        let Some(p) = world.player(l.id) else { continue };
        let t = &p.hidden.personality;
        let st = style(t);
        let (kind, base, imp, tone) = if l.goals >= 3 {
            (K::Goal, 1.0, 9, if ctx.res == Res::Loss { Tone::Sad } else { Tone::Proud })
        } else if l.goals > 0 && ctx.res != Res::Loss {
            (K::Goal, tune::rate::GOAL(), 6 + l.goals.min(2), if ctx.res == Res::Win { Tone::Happy } else { Tone::Neutral })
        } else if l.rating >= tune::GREAT_RATING() && ctx.res != Res::Loss {
            (K::GreatGame, tune::rate::GREAT_GAME(), 6, if ctx.res == Res::Win { Tone::Happy } else { Tone::Neutral })
        } else if l.rating <= tune::BAD_RATING() && ctx.res == Res::Loss {
            (K::BadGame, tune::rate::BAD_GAME(), 5, Tone::Sad)
        } else {
            continue;
        };
        if !rng.chance(base * posty(t).max(0.5)) {
            continue;
        }
        posted += 1;
        let text = fill(match_template(kind, st, ctx, &mut rng), &[("score", score.clone()), ("club", names(club))]);
        let scene = match kind {
            K::Goal if ctx.res == Res::Win => "celebrating a goal in front of the fans, arms wide",
            K::Goal => "jogging back to the centre circle after scoring, focused, pointing to teammates",
            K::GreatGame => "a wide shot on the pitch after the final whistle, clapping his hands above his head towards the fans in the stands",
            _ => "walking off the pitch after the final whistle, head down, hands on hips, the stands behind",
        };
        // Only a winning goal is a celebration; the rest are taken on the pitch as they happen.
        let preset = if kind == K::Goal && ctx.res == Res::Win { "celebration" } else { "candid_kit" };
        let topic = match kind {
            K::Goal if l.goals >= 3 => format!("{} scored a hat-trick in {score}", p.person.full_name()),
            K::Goal => format!("{} scored in {score}", p.person.full_name()),
            K::GreatGame => format!("{} was excellent (rated {:.1}) in {score}", p.person.full_name(), l.rating),
            _ => format!("{} had a poor game (rated {:.1}) in {score}", p.person.full_name(), l.rating),
        };
        let d = Draft::new(Author::Player(l.id), kind, tone, text, imp)
            .at(ft + 40 + rng.range_u32(0, 120) as u16)
            .photo(Author::Player(l.id), preset, scene)
            .fixture(f.id)
            .topic(topic);
        let id = publish(world, career, d);
        if kind == K::BadGame {
            super::react::pile_on(world, career, id, l.id);
        } else if l.rating >= tune::GREAT_RATING() + 0.4 {
            super::react::fan_love(world, career, id, l.id);
        }
    }
    // Fit, available and left out, and unhappy about it: a cryptic post.
    let played: Vec<Id> = outcome.players.iter().filter(|p| p.team == side && p.minutes > 0).map(|p| p.id).collect();
    let unavailable = |id: Id| {
        career.players.get(&id).is_some_and(|s| s.injury_days > 0 || s.suspended > 0 || s.competition_bans.get(&f.competition_id).is_some_and(|n| *n > 0))
    };
    for p in world.squad(club).filter(|p| p.squad == SquadRole::Senior && p.loan.is_none() && !played.contains(&p.id)) {
        if unavailable(p.id) || outcome.players.iter().any(|l| l.id == p.id && l.injury_days.is_some()) {
            continue;
        }
        if career.talk.mood(p.id) > -15 || p.ability < 55 || !rng.chance(tune::rate::DROPPED() * posty(&p.hidden.personality)) {
            continue;
        }
        let text = template(K::Dropped, Style::Humble, &mut rng);
        let d = Draft::new(Author::Player(p.id), K::Dropped, Tone::Cryptic, text, 5)
            .at(ft + 90)
            .hint(S::Frustrated)
            .topic(format!("{} was left out of {score}", p.person.full_name()));
        publish(world, career, d);
        break;
    }
    // A rival manager enjoys beating you.
    if ctx.res == Res::Loss && world.club(club).is_some_and(|c| c.rival_ids.contains(&opp)) {
        if let Some(m) = world.club_staff(opp).find(|s| s.role == crate::model::StaffRole::Manager) {
            let text = fill(
                template(K::Gloat, style(&m.personality), &mut rng),
                &[("opp", super::handle(world, career, Author::Club(club))), ("score", score.clone())],
            );
            let d = Draft::new(Author::Staff(m.id), K::Gloat, Tone::Funny, text, 6)
                .at(ft + 150)
                .tag(Author::Club(club))
                .tag(Author::User)
                .fixture(f.id)
                .topic(format!("{} gloats after beating {}", m.person.full_name(), names(club)));
            publish(world, career, d);
        }
    }
    highlights(world, career, f, outcome, side, &score, ft, &mut rng);
    // A journalist's verdict.
    if let Some(j) = pick_journalist(world, &mut rng) {
        let n = names(club);
        let verdict = match ctx.res {
            Res::Win if outcome.penalties.is_some() => format!("{n} through on penalties. Nerves of steel. {score}"),
            Res::Loss if outcome.penalties.is_some() => format!("Heartbreak for {n}, out on penalties. {score}"),
            Res::Win if gf >= ga + 3 => format!("Statement win from {n}. {score}"),
            Res::Win if ctx.cup => format!("Job done for {n}. {score}"),
            Res::Win => format!("Important three points for {n}. {score}"),
            Res::Draw => format!("Honours even. {score}"),
            Res::Loss if ga >= gf + 3 => format!("Humbling day for {n}. Questions will be asked. {score}"),
            Res::Loss => format!("Frustration for {n}. {score}"),
        };
        let d = Draft::new(Author::Journalist(j), K::Story, if ctx.res == Res::Loss { Tone::Critical } else { Tone::Neutral }, verdict, 4)
            .at(ft + 25)
            .tag(Author::Club(club))
            .fixture(f.id)
            .topic(score.clone());
        publish(world, career, d);
    }
    // The fans: each reads the result against the table, the form, the
    // opponent and their own view of the manager.
    let fans = fans_of(world, career, club);
    let read = FanContext::new(world, career, f, outcome, side);
    let tag = club_tag(world, club);
    let out = out_tag(world, career);
    let nick = world.club(club).map(|c| if c.nickname.is_empty() { c.short_name.clone() } else { c.nickname.clone() }).unwrap_or_default();
    for i in 0..2.min(fans.len()) {
        let fan = fans[(rng.range_u32(0, fans.len() as u32 - 1) as usize + i) % fans.len()];
        let (kind, stance) = career.kickfeed.fans.iter().find(|x| x.id == fan).map(|x| (x.kind, x.stance)).unwrap_or((super::FanKind::Ultra, 0));
        let (line, tone) = fan_after(read.verdict(career.kickfeed.fan_mood, kind, stance), kind, ctx, &mut rng);
        let mut text = fill(line, &[("club", names(club)), ("tag", tag.clone()), ("out", out.clone()), ("nick", nick.clone())]);
        // Occasionally cite a vivid terrace memory in classic mode.
        if rng.chance(0.35) {
            if let Some(mem) = crate::career::supporters::recall(career, club, 2)
                .into_iter()
                .find(|m| (ctx.res == Res::Loss && m.sentiment < 0) || (ctx.res == Res::Win && m.sentiment > 0))
            {
                text.push_str(&format!(" ({})", mem.headline));
            }
        }
        let d = Draft::new(Author::Fan(fan), K::FanTalk, tone, text, 3).at(ft + 5 + rng.range_u32(0, 60) as u16).fixture(f.id).topic(score.clone());
        publish(world, career, d);
    }
}

/// The match's moments worth a post: ours on the club account, the other
/// side's (and our own blushes) from a reporter.
#[allow(clippy::too_many_arguments)]
fn highlights(world: &World, career: &mut Career, f: &Fixture, outcome: &MatchOutcome, side: u8, score: &str, ft: u16, rng: &mut Rng) {
    use crate::matchsim::engine::NoteKind as NK;
    let club = career.club_id;
    let team_of = |id: Id| outcome.players.iter().find(|p| p.id == id).map(|p| p.team);
    let mut posts = 0u16;
    for note in &outcome.notes {
        if posts >= 2 {
            break;
        }
        let n = |id: Id| surname(world, Who::Player(id));
        // (who it is about, good for his side, the words, tone, importance, a goal)
        let line: Option<(Id, bool, String, Tone, u8, bool)> = match &note.kind {
            NK::OlympicGoal { taker } => Some((
                *taker,
                true,
                format!("AN OLYMPIC GOAL directly from the corner flag by {} in {score}! Pure magic. #GoalOfTheSeason", n(*taker)),
                Tone::Happy,
                8,
                true,
            )),
            NK::Panenka { taker, scored: true } => Some((
                *taker,
                true,
                format!("Ice in the veins! {} just pulled off a Panenka penalty in {score}. Unbelievable nerve.", n(*taker)),
                Tone::Happy,
                7,
                true,
            )),
            NK::Panenka { taker, scored: false } => Some((
                *taker,
                false,
                format!("{} tried a Panenka in {score} and the keeper caught it standing still... you cannot live that down.", n(*taker)),
                Tone::Funny,
                7,
                false,
            )),
            NK::ScorpionKick { shooter } => Some((
                *shooter,
                true,
                format!("Did {} seriously just attempt a scorpion kick in {score}?! Instant highlight reel.", n(*shooter)),
                Tone::Happy,
                7,
                false,
            )),
            NK::BicycleKick { shooter } => Some((
                *shooter,
                true,
                format!("Overhead bicycle kick attempt from {} in {score} — the whole stadium gasped!", n(*shooter)),
                Tone::Happy,
                6,
                false,
            )),
            NK::Nutmeg { attacker, defender } => Some((
                *attacker,
                true,
                format!("Filthy nutmeg from {} on {} in {score}! Someone check on the defender.", n(*attacker), n(*defender)),
                Tone::Funny,
                5,
                false,
            )),
            NK::GoalLineClearance { defender } => {
                Some((*defender, true, format!("Heroic goal-line clearance by {} in {score}! Worth a goal on its own.", n(*defender)), Tone::Happy, 6, false))
            }
            NK::DoubleSave { keeper } => {
                Some((*keeper, true, format!("Sensational double save by {} in {score}! Brick wall between the sticks.", n(*keeper)), Tone::Happy, 6, false))
            }
            _ => None,
        };
        let Some((pid, good, text, tone, imp, goal)) = line else { continue };
        let Some(team) = team_of(pid) else { continue };
        let by = if team == side && good {
            Author::Club(club)
        } else {
            match pick_journalist(world, rng) {
                Some(j) => Author::Journalist(j),
                None => continue,
            }
        };
        let kind = if goal && by == Author::Club(club) { K::Goal } else { K::Story };
        let d =
            Draft::new(by, kind, tone, text, imp).at(ft + 25 + posts * 35).tag(Author::Player(pid)).fixture(f.id).topic(format!("Match highlight in {score}"));
        publish(world, career, d);
        posts += 1;
    }
}

/// How the fans read a result: the table against what was expected, the
/// recent form, the opponent and the margin.
struct FanContext {
    res: Res,
    margin: i32,
    derby: bool,
    big_cup: bool,
    /// The opponent's reputation minus ours.
    opp_gap: i32,
    /// Places above (positive) or below the board's expectation, once five
    /// league games are played.
    standing: Option<i32>,
    /// Defeats and wins in the last five competitive matches, this one included.
    losses: usize,
    wins: usize,
}

/// What a fan makes of the result.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Verdict {
    /// Fed up: "#...Out".
    Furious,
    /// A bad defeat, but no calls for anyone's head.
    Gutted,
    /// A defeat in a good season: "one bad day".
    Unlucky,
    /// A win while fed up: "about time".
    Grudging,
    Pleased,
    Ecstatic,
    DrawOk,
    DrawAnnoyed,
}

impl FanContext {
    fn new(world: &World, career: &Career, f: &Fixture, outcome: &MatchOutcome, side: u8) -> FanContext {
        let club = career.club_id;
        let opp = if side == 0 { f.away } else { f.home };
        let (gf, ga) = if side == 0 { (outcome.home_goals, outcome.away_goals) } else { (outcome.away_goals, outcome.home_goals) };
        let ctx = MatchCtx::of(f, club, outcome.home_goals, outcome.away_goals, outcome.penalties);
        let rep = |c: Id| world.club(c).map(|x| i32::from(x.reputation)).unwrap_or(50);
        let derby = world.club(club).is_some_and(|c| c.rival_ids.contains(&opp)) || world.club(opp).is_some_and(|c| c.rival_ids.contains(&club));
        let round = f.round_name.to_ascii_lowercase();
        let big_cup = (round.contains("final") && !round.contains("quarter")) || round.contains("semi");
        let standing = world.club(club).and_then(|c| {
            let table = career.table(c.competition_id);
            let pos = table.iter().position(|r| r.club_id == club)?;
            let played = table.get(pos).map(|r| r.played).unwrap_or(0);
            if played < 5 {
                return None;
            }
            let expected = career.clubs.get(&club).map(|c| i32::from(c.expected_position)).filter(|e| *e > 0)?;
            Some(expected - (pos as i32 + 1))
        });
        // The last four before this one, newest first.
        let mut dated: Vec<(crate::date::Date, u32, Res)> = career
            .season
            .fixtures
            .iter()
            .filter(|x| x.id != f.id && x.kind != FixtureKind::Friendly && x.result.is_some() && (x.home == club || x.away == club) && x.date <= f.date)
            .map(|x| {
                let r = x.result.as_ref().expect("filtered");
                (x.date, x.id, MatchCtx::of(x, club, r.home_goals, r.away_goals, r.penalties).res)
            })
            .collect();
        dated.sort_by_key(|x| std::cmp::Reverse((x.0, x.1)));
        let mut recent: Vec<Res> = vec![ctx.res];
        recent.extend(dated.into_iter().take(4).map(|x| x.2));
        FanContext {
            res: ctx.res,
            margin: i32::from(gf) - i32::from(ga),
            derby,
            big_cup,
            opp_gap: rep(opp) - rep(club),
            standing,
            losses: recent.iter().filter(|r| **r == Res::Loss).count(),
            wins: recent.iter().filter(|r| **r == Res::Win).count(),
        }
    }

    /// One fan's verdict, from the fan mood after the match, his kind and his stance.
    fn verdict(&self, mood: i8, kind: super::FanKind, stance: i8) -> Verdict {
        use super::FanKind as F;
        let bias = match kind {
            F::Doomer => -12,
            F::Optimist => 12,
            F::Ultra => 4,
            _ => 0,
        };
        let eff = i32::from(mood) + i32::from(stance) / 2 + bias;
        let out = i32::from(tune::mood::OUT());
        let hype = i32::from(tune::mood::HYPE());
        let behind = self.standing.is_some_and(|s| s < 0);
        let ahead = self.standing.unwrap_or(0) >= 0;
        match self.res {
            Res::Loss => {
                let heavy = self.margin <= -3;
                let weaker = self.opp_gap <= -8;
                if eff <= out || self.losses >= 4 || (self.losses >= 3 && behind) || (heavy && weaker && eff < 10) {
                    Verdict::Furious
                } else if eff >= 20 && !heavy && ahead && self.losses <= 2 && (!self.derby || eff >= 50) {
                    Verdict::Unlucky
                } else if self.opp_gap >= 10 && !heavy && eff > out + 20 && !self.derby {
                    Verdict::Unlucky
                } else {
                    Verdict::Gutted
                }
            }
            Res::Win => {
                if eff <= out && self.wins <= 1 {
                    Verdict::Grudging
                } else if eff >= hype || self.derby || self.big_cup || self.opp_gap >= 10 || (self.margin >= 3 && eff > 0) {
                    Verdict::Ecstatic
                } else {
                    Verdict::Pleased
                }
            }
            Res::Draw => {
                if eff < 0 || self.opp_gap <= -10 {
                    Verdict::DrawAnnoyed
                } else {
                    Verdict::DrawOk
                }
            }
        }
    }
}

/// What a fan posts after a match, from his verdict.
pub(crate) fn fan_after(v: Verdict, kind: super::FanKind, m: MatchCtx, rng: &mut Rng) -> (&'static str, Tone) {
    use super::FanKind as F;
    match v {
        Verdict::Furious => fan_line(tune::mood::OUT(), kind, rng),
        Verdict::Ecstatic => fan_line(tune::mood::HYPE(), kind, rng),
        Verdict::Gutted => match kind {
            F::Doomer => (pick(rng, &["Here we go again...", "Knew it. Always the same when it matters."]), Tone::Critical),
            F::Stats => (pick(rng, &["Lost the xG battle and the game. Needs fixing 📉", "Too many chances given away today."]), Tone::Critical),
            _ => (
                pick_fit(
                    rng,
                    &[
                        "Gutted. Need a reaction next game.",
                        "Poor today. Not acceptable.",
                        "That one hurts. Too many mistakes.",
                        "Not good enough today, simple as that.",
                    ],
                    m,
                ),
                Tone::Critical,
            ),
        },
        Verdict::Unlucky => match kind {
            F::Stats => (pick(rng, &["One result. The underlying numbers are still good 📊", "Should've had more from that on the chances 📊"]), Tone::Neutral),
            F::Banter => (pick(rng, &["Fine, we lost. I'm still top of my fantasy league 😂", "Every team has an off day. Ours was today 😅"]), Tone::Funny),
            _ => (
                pick_fit(
                    rng,
                    &[
                        "Unlucky today. Still a good season so far 👏",
                        "One bad day. Onto the next one #{tag}",
                        "Didn't go our way. Still behind the lads 💪",
                        "Not our day. Keep the faith.",
                    ],
                    m,
                ),
                Tone::Sad,
            ),
        },
        Verdict::Grudging => {
            (pick(rng, &["About time. One win doesn't fix everything.", "Finally. Now do it again.", "A win. Still a long way to go."]), Tone::Neutral)
        }
        Verdict::Pleased => (
            pick_fit(
                rng,
                &["Good win. Keep it going #{tag}", "Job done 👏", "Solid. On to the next.", "Get in! Up the {nick}", "Three points, happy days 🙌"],
                m,
            ),
            Tone::Happy,
        ),
        Verdict::DrawOk => (
            pick_fit(rng, &["Point's fine. Keep building.", "Not bad, not great. On to the next. #{tag}", "Could've been worse. Come on {club}!"], m),
            Tone::Neutral,
        ),
        Verdict::DrawAnnoyed => {
            (pick_fit(rng, &["Should have won that.", "Two points dropped. Again.", "Expected more today. Come on {club}."], m), Tone::Critical)
        }
    }
}

/// The score line of a fixture, for views.
pub fn fixture_score(world: &World, f: &Fixture) -> String {
    score_line(world, f)
}
