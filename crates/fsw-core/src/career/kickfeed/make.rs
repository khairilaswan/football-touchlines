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
        (K::Goal, true) => pick(
            rng,
            &[
                "WHAT A FEELING ⚽🔥 {score}",
                "Get in!!! {score} 💥 Thank you {club} fans!",
                "That's why we work every day 😤⚽ {score}",
                "Feeling unstoppable right now 🚀 {score}",
                "Limbs in the away end! ⚽🔥 {score} #Matchday",
                "Back of the net — nothing beats that roar 🙌 {score}",
                "Put it on a plate and buried it ⚽🎯 {score}",
            ],
        ),
        (K::Goal, false) => pick(
            rng,
            &[
                "Happy to help the team. {score} Big three points.",
                "Great team performance. Pleased to get on the scoresheet. {score}",
                "{score} On to the next one.",
                "Important goal at a big moment. Proud of the shift from everyone. {score}",
                "Three points and a goal — can't ask for much more. {score}",
            ],
        ),
        (K::GreatGame, true) => pick(
            rng,
            &[
                "What a night 🔥 {score} Proud of this team!",
                "Big performance from the boys 💪 {score}",
                "This is what we do 😤 {score}",
                "Under the lights, three points in the bag ⚡ {score} #Matchday",
                "Statement win from start to finish! 🔥🙌 {score}",
            ],
        ),
        (K::GreatGame, false) => pick(
            rng,
            &[
                "Good team effort today. {score}",
                "Pleased with the performance. Recover and go again. {score}",
                "{score} Thanks for the support as always.",
                "Solid display and a deserved result. Focus turns to the next fixture. {score}",
                "Every single player fought for the badge today. {score}",
            ],
        ),
        (K::BadGame, true) => pick(
            rng,
            &[
                "Not good enough today. I know that. I'll fix it.",
                "On me today. Back stronger.",
                "Tough one. Heads up 🙏",
                "No excuses from us. The fans deserved way better today.",
                "Hurts to lose like that. We owe everyone a reaction next match.",
            ],
        ),
        (K::BadGame, false) => pick(
            rng,
            &[
                "Not our day. We go again.",
                "Disappointing result. We'll learn from it.",
                "Hard to take. Thank you to the fans who travelled.",
                "Below our standards today. Back on the training pitch tomorrow.",
            ],
        ),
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
                "It's matchday! 🆚 {opp} | {what} #Matchday",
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
    world.club(club).map(|c| c.short_name.chars().filter(|c| c.is_ascii_alphanumeric()).collect::<String>()).unwrap_or_default()
}

/// The "#...Out" tag for the human player (or the board if he owns the club).
pub(crate) fn out_tag(world: &World, career: &Career) -> String {
    let last = career.profile.last_name.chars().filter(|c| c.is_ascii_alphanumeric()).collect::<String>();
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

fn first(world: &World, who: Who) -> String {
    match who {
        Who::Player(i) => world.player(i).map(|p| p.person.last_name.clone()).unwrap_or_default(),
        _ => String::new(),
    }
}

fn handles(world: &World, career: &Career, mates: &[Who]) -> String {
    mates.iter().map(|m| super::handle(world, career, Author::of(*m))).collect::<Vec<_>>().join(" ")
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
            Activity::NightOut if note.contains("papers") => (K::Leak, 0.0, 7, "portrait", "leaving a nightclub at night, paparazzi flash, city street"),
            // Professionals keep nights out off social media.
            Activity::NightOut => (
                K::NightOut,
                tune::rate::NIGHT_OUT() * (1.2 - super::f(t.professionalism)),
                4,
                "portrait",
                "a selfie with teammates at a restaurant in the city at night, warm lights",
            ),
            Activity::Social => (K::Social, tune::rate::SOCIAL(), 3, "portrait", "a relaxed group photo with teammates, casual clothes"),
            Activity::Charity => (K::Charity, tune::rate::CHARITY(), 6, "portrait", "smiling with children at a community event, wearing a club tracksuit"),
            Activity::Gym => (K::Training, tune::rate::GYM(), 2, "pose", "a gym selfie after a workout, training kit, weights in the background"),
            Activity::ExtraTraining => (K::Training, tune::rate::EXTRA_TRAINING(), 3, "action", "alone on the training pitch at dusk with a bag of balls"),
            Activity::Family => (K::Family, tune::rate::FAMILY(), 2, "portrait", "at home with family, cosy living room, candid"),
            Activity::Hobby => (K::Hobby, tune::rate::HOBBY(), 2, "portrait", "relaxing at home with a game controller"),
            Activity::Media => (K::Media, tune::rate::MEDIA(), 4, "portrait", "in a podcast studio with microphones"),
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
                    (kind, tune::rate::LEISURE(), 3, "portrait", pt.scene)
                }
                None => continue,
            },
            Activity::Personal if note.contains("father") => (K::Baby, 1.0, 9, "portrait", "holding a newborn baby in a hospital, emotional, soft light"),
            Activity::Personal
                if note.contains("hurt") || note.contains("strain") || note.contains("knock") || note.contains("ankle") || note.contains("slipped") =>
            {
                (K::Injury, tune::rate::INJURY(), 5, "portrait", "in the treatment room with ice on the injury")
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
                .photo(Author::Player(id), "portrait", scene);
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
        for m in &mates {
            d = d.tag(Author::of(*m));
        }
        // A night out posted before a match: the hangover shows.
        if kind == K::NightOut && crate::career::pds::has(career, id, S::Hungover) {
            d = d.hint(S::Hungover);
        }
        let post = publish(world, career, d);
        // The player finds out about a night out from the post itself.
        if kind == K::NightOut {
            if let Some(act) = career.talk.life.log.iter_mut().rev().find(|x| x.d == today && x.who == a.who && x.a == Activity::NightOut) {
                if act.heard.is_none() {
                    act.heard = Some(Heard::Social);
                }
            }
            let _ = post;
        }
    }
}

fn pick_journalist(world: &World, rng: &mut Rng) -> Option<Id> {
    if world.journalists.is_empty() {
        return None;
    }
    let n = world.journalists.len().min(12);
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
                "looking out of a rainy window, thoughtful",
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
                "on the training pitch smiling, sunny day",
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
                "back on the training pitch after injury",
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
            d = d.photo(Author::Player(id), "portrait", scene);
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
                            .photo(Author::Player(pid), "pose", format!("unveiled as a new signing, holding up the {club_name} shirt, stadium background"));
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
                        career.kickfeed.fan_mood = (i32::from(career.kickfeed.fan_mood) + tune::mood::SIGNING()).clamp(-100, 100) as i8;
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
/// heroes and villains, the journalists, a rival's gloat and the fans.
pub fn after_match(world: &World, career: &mut Career, f: &Fixture, outcome: &MatchOutcome) {
    let club = career.club_id;
    if f.home != club && f.away != club {
        return;
    }
    let side: u8 = if f.home == club { 0 } else { 1 };
    let opp = if side == 0 { f.away } else { f.home };
    let (gf, ga) = if side == 0 { (outcome.home_goals, outcome.away_goals) } else { (outcome.away_goals, outcome.home_goals) };
    let mut rng = rng_for(career, &format!("match-{}", f.id));
    let names = |c: Id| world.club(c).map(|x| x.short_name.clone()).unwrap_or_default();
    let score = format!("{} {}-{} {}", names(f.home), outcome.home_goals, outcome.away_goals, names(f.away));
    let ko = f.ko();
    let ft = ko + 115;
    let friendly = f.kind == FixtureKind::Friendly;
    // Fan mood (weighted by derby rivalry and cup-final/semi stakes).
    if !friendly {
        let mut m = i32::from(career.kickfeed.fan_mood);
        let diff = i32::from(gf) - i32::from(ga);
        let derby = world.club(club).is_some_and(|c| c.rival_ids.contains(&opp)) || world.club(opp).is_some_and(|c| c.rival_ids.contains(&club));
        let round_lc = f.round_name.to_ascii_lowercase();
        let big_cup = (round_lc.contains("final") && !round_lc.contains("quarter")) || round_lc.contains("semi");
        let mult = if derby {
            1.6
        } else if big_cup {
            1.5
        } else {
            1.0
        };
        let mut delta = match diff.signum() {
            1 => tune::mood::WIN(),
            0 => tune::mood::DRAW(),
            _ => tune::mood::LOSS(),
        };
        if diff.abs() >= 3 {
            delta += tune::mood::BIG() * diff.signum();
        }
        m += (delta as f32 * mult).round() as i32;
        career.kickfeed.fan_mood = m.clamp(-100, 100) as i8;
    }
    // The club account.
    let ours: Vec<&crate::matchsim::PlayerMatchStats> = outcome.players.iter().filter(|p| p.team == side && p.minutes > 0).collect();
    let goal_names: Vec<String> = ours
        .iter()
        .filter(|p| p.goals > 0)
        .map(|p| {
            let n = first(world, Who::Player(p.id));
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
    let tone = match gf.cmp(&ga) {
        std::cmp::Ordering::Greater => Tone::Happy,
        std::cmp::Ordering::Equal => Tone::Neutral,
        std::cmp::Ordering::Less => Tone::Sad,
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
            (K::Goal, 1.0, 9, Tone::Proud)
        } else if l.goals > 0 && gf >= ga {
            (K::Goal, tune::rate::GOAL(), 6 + l.goals.min(2), Tone::Happy)
        } else if l.rating >= tune::GREAT_RATING() && gf >= ga {
            (K::GreatGame, tune::rate::GREAT_GAME(), 6, Tone::Happy)
        } else if l.rating <= tune::BAD_RATING() && gf < ga {
            (K::BadGame, tune::rate::BAD_GAME(), 5, Tone::Sad)
        } else {
            continue;
        };
        if !rng.chance(base * posty(t).max(0.5)) {
            continue;
        }
        posted += 1;
        let text = fill(template(kind, st, &mut rng), &[("score", score.clone()), ("club", names(club))]);
        let scene = match kind {
            K::Goal => "celebrating a goal in front of the fans, arms wide",
            K::GreatGame => "applauding the fans after the final whistle",
            _ => "walking off the pitch, head down, after the final whistle",
        };
        let preset = if kind == K::BadGame { "portrait" } else { "celebration" };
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
        if kind == K::BadGame || l.rating <= tune::BAD_RATING() {
            super::react::pile_on(world, career, id, l.id);
        } else if l.rating >= tune::GREAT_RATING() + 0.4 {
            super::react::fan_love(world, career, id, l.id);
        }
    }
    // Dropped and unhappy: a cryptic post.
    let starters: Vec<Id> = outcome.players.iter().filter(|p| p.team == side && p.minutes > 0).map(|p| p.id).collect();
    for p in world.squad(club).filter(|p| p.squad == SquadRole::Senior && p.loan.is_none() && !starters.contains(&p.id)) {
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
    if ga > gf && world.club(club).is_some_and(|c| c.rival_ids.contains(&opp)) {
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
    // Viral U5 signature match moments -> pundit/fan Kickfeed buzz.
    let mut viral_posts = 0u8;
    for note in &outcome.notes {
        if viral_posts >= 2 {
            break;
        }
        use crate::matchsim::engine::NoteKind as NK;
        let maybe_line: Option<(Id, String, Tone, u8)> = match &note.kind {
            NK::OlympicGoal { taker } => Some((
                *taker,
                format!("AN OLYMPIC GOAL directly from the corner flag by {} in {}! Pure magic. #GoalOfTheSeason", first(world, Who::Player(*taker)), score),
                Tone::Happy,
                8,
            )),
            NK::Panenka { taker, scored: true } => Some((
                *taker,
                format!("Ice in the veins! {} just pulled off a Panenka penalty in {}. Unbelievable nerve.", first(world, Who::Player(*taker)), score),
                Tone::Happy,
                7,
            )),
            NK::Panenka { taker, scored: false } => Some((
                *taker,
                format!("{} tried a Panenka in {} and the keeper caught it standing still... you cannot live that down.", first(world, Who::Player(*taker)), score),
                Tone::Funny,
                7,
            )),
            NK::ScorpionKick { shooter } => Some((
                *shooter,
                format!("Did {} seriously just attempt a scorpion kick in {}?! Instant highlight reel.", first(world, Who::Player(*shooter)), score),
                Tone::Happy,
                7,
            )),
            NK::BicycleKick { shooter } => Some((
                *shooter,
                format!("Overhead bicycle kick attempt from {} in {} — the whole stadium gasped!", first(world, Who::Player(*shooter)), score),
                Tone::Happy,
                6,
            )),
            NK::Nutmeg { attacker, defender } => Some((
                *attacker,
                format!("Filthy nutmeg from {} on {} in {}! Someone check on the defender.", first(world, Who::Player(*attacker)), first(world, Who::Player(*defender)), score),
                Tone::Funny,
                5,
            )),
            NK::GoalLineClearance { defender } => Some((
                *defender,
                format!("Heroic goal-line clearance by {} in {}! Worth a goal on its own.", first(world, Who::Player(*defender)), score),
                Tone::Happy,
                6,
            )),
            NK::DoubleSave { keeper } => Some((
                *keeper,
                format!("Sensational double save by {} in {}! Brick wall between the sticks.", first(world, Who::Player(*keeper)), score),
                Tone::Happy,
                6,
            )),
            _ => None,
        };
        if let Some((pid, text, tone, imp)) = maybe_line {
            let d = Draft::new(Author::Club(club), K::Goal, tone, text, imp)
                .at(ft + 25 + u16::from(viral_posts) * 35)
                .tag(Author::Player(pid))
                .fixture(f.id)
                .topic(format!("Match highlight in {score}"));
            publish(world, career, d);
            viral_posts += 1;
        }
    }
    // A journalist's verdict.
    if let Some(j) = pick_journalist(world, &mut rng) {
        let verdict = match gf.cmp(&ga) {
            std::cmp::Ordering::Greater if gf - ga >= 3 => format!("Statement win from {}. {score}", names(club)),
            std::cmp::Ordering::Greater => format!("Important three points for {}. {score}", names(club)),
            std::cmp::Ordering::Equal => format!("Honours even. {score}"),
            std::cmp::Ordering::Less if ga - gf >= 3 => format!("Humbling afternoon for {}. Questions will be asked. {score}", names(club)),
            std::cmp::Ordering::Less => format!("Frustration for {}. {score}", names(club)),
        };
        let d = Draft::new(Author::Journalist(j), K::Story, if ga > gf { Tone::Critical } else { Tone::Neutral }, verdict, 4)
            .at(ft + 25)
            .tag(Author::Club(club))
            .fixture(f.id)
            .topic(score.clone());
        publish(world, career, d);
    }
    // The fans.
    let fans = fans_of(world, career, club);
    let mood = career.kickfeed.fan_mood;
    let tag = club_tag(world, club);
    let out = out_tag(world, career);
    let nick = world.club(club).map(|c| if c.nickname.is_empty() { c.short_name.clone() } else { c.nickname.clone() }).unwrap_or_default();
    for i in 0..2.min(fans.len()) {
        let fan = fans[(rng.range_u32(0, fans.len() as u32 - 1) as usize + i) % fans.len()];
        let kind = career.kickfeed.fans.iter().find(|x| x.id == fan).map(|x| x.kind).unwrap_or(super::FanKind::Ultra);
        let fan_stance = career.kickfeed.fans.iter().find(|x| x.id == fan).map(|x| x.stance).unwrap_or(0);
        let eff_mood = (i32::from(mood) + i32::from(fan_stance) / 2).clamp(-100, 100) as i8;
        let (line, tone) = if gf > ga {
            fan_line(tune::mood::HYPE().max(eff_mood), kind, &mut rng)
        } else if gf < ga {
            fan_line(eff_mood.min(tune::mood::OUT()), kind, &mut rng)
        } else {
            fan_line(eff_mood / 2, kind, &mut rng)
        };
        let mut text = fill(line, &[("club", names(club)), ("tag", tag.clone()), ("out", out.clone()), ("nick", nick.clone())]);
        // Occasionally cite a vivid terrace memory in classic mode.
        if rng.chance(0.35) {
            if let Some(mem) = crate::career::supporters::recall(career, club, 2)
                .into_iter()
                .find(|m| (gf < ga && m.sentiment < 0) || (gf > ga && m.sentiment > 0))
            {
                text.push_str(&format!(" ({})", mem.headline));
            }
        }
        let d = Draft::new(Author::Fan(fan), K::FanTalk, tone, text, 3).at(ft + 5 + rng.range_u32(0, 60) as u16).fixture(f.id).topic(score.clone());
        publish(world, career, d);
    }
    // A public promise to win this one.
    let win = gf > ga;
    let pledges: Vec<super::Pledge> = career.kickfeed.pledges.iter().filter(|p| p.kind == "win" && p.fixture == Some(f.id)).cloned().collect();
    career.kickfeed.pledges.retain(|p| !(p.kind == "win" && p.fixture == Some(f.id)));
    for pl in pledges {
        if win {
            career.kickfeed.fan_mood = (i32::from(career.kickfeed.fan_mood) + 3).clamp(-100, 100) as i8;
            crate::career::supporters::on_pledge(career, club, true, &format!("beat {}", names(opp)));
            super::note(career, pl.post, "You promised a win and delivered. The fans love it.".into());
        } else {
            career.kickfeed.fan_mood = (i32::from(career.kickfeed.fan_mood) + tune::own::PROMISE_BROKEN()).clamp(-100, 100) as i8;
            crate::career::supporters::on_pledge(career, club, false, &format!("beat {}", names(opp)));
            crate::career::pds::put_manager(career, S::CredibilityHit, "promised a win on Kickfeed and didn't deliver");
            super::note(career, pl.post, "You promised a win on Kickfeed. The fans are throwing your post back at you.".into());
        }
    }
}

/// The score line of a fixture, for views.
pub fn fixture_score(world: &World, f: &Fixture) -> String {
    score_line(world, f)
}
