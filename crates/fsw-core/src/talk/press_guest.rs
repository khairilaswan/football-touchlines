//! Somebody from the club beside the manager at a press conference.
//!
//! Before it starts the manager may bring one person along: any player or
//! member of staff who is around. The game suggests who fits the day, and
//! somebody who has fallen out with the manager can say no. At the unveiling
//! of a signing the new player is there without being asked.
//!
//! The reporters have a few questions for the guest. The manager can let the
//! guest answer, answer in the guest's place, hand over a question of his
//! own, or ask for the guest's view and then answer himself. Passing on what
//! only the manager can answer (his job, his tactics, his results) is a
//! dodge, and the room takes it as one.
//!
//! How a guest answers ([`Take`]) comes from personality, mood, what they
//! think of the manager, the question and the room. A model only words it.

use serde::{Deserialize, Serialize};

use super::chat::{self, Approach, Conversation, ConversationView, Plan, Turn};
use super::facts::{Draft, Scope, Topic};
use super::press::{self, Angle, Headline, Presser, Question, Reporter, Style};
use super::press_guest_words::{self as words, About};
use super::prompt::{self, estimate, Prompt};
use super::{comms, memory, mentions, relations, Who};
use crate::career::{Career, FixtureKind};
use crate::model::{Id, Personality, SquadRole, StaffRole, World};
use crate::rng::{hash_str, Rng};

crate::knobs! {
    GUEST_KNOBS in "press_guest", group "talk", section "A guest beside you at a press conference";
    /// Questions the reporters bring for somebody who sits beside you.
    pub QUESTIONS: u8 = 2 => [0, 4];
    /// Questions the reporters bring for a signing at the unveiling.
    pub QUESTIONS_SIGNING: u8 = 3 => [0, 5];
    /// Trust in you somebody gains when you ask them along.
    pub LIFT_TRUST: i32 = 2 => [0, 10];
    /// Morale a player gains when you ask him along.
    pub LIFT_MOOD: i32 = 2 => [0, 10];
    /// Days before asking the same person along pleases them again.
    pub LIFT_DAYS: i64 = 14 => [0, 120];
    /// Somebody who trusts you this little will not sit beside you.
    pub REFUSE_TRUST: i32 = -15 => [-100, 0];
    /// A player whose morale is this low will not sit beside you.
    pub REFUSE_MOOD: i32 = -35 => [-100, 0];
    /// Morale a player loses when the questions get to him.
    pub SHAKEN_MOOD: i32 = 3 => [0, 15];
    /// How much a view that you ask for counts against a full answer.
    pub VIEW_SHARE: f64 = 0.5 => [0.0, 1.0];
}

// ------------------------------------------------------------------ types

/// What sort of work somebody does, for what they are asked and can answer.
#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum Job {
    Player,
    Coach,
    Medical,
    Recruitment,
    Youth,
}

/// How a guest answers.
#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, PartialOrd, Ord, Hash)]
#[serde(rename_all = "snake_case")]
pub enum Take {
    /// Calm and sensible: the room settles.
    Steady,
    /// A promise or a boast.
    Bold,
    /// Stands by the manager and the group.
    Loyal,
    Joke,
    /// The questions get to them.
    Shaky,
    /// Says what they think, also of their own side.
    Blunt,
    /// Hints at leaving.
    Restless,
}

impl Take {
    pub const ALL: [Take; 7] = [Take::Steady, Take::Bold, Take::Loyal, Take::Joke, Take::Shaky, Take::Blunt, Take::Restless];

    /// How it sounds, for the voice and the face.
    fn tone(self) -> &'static str {
        match self {
            Take::Steady => "calm",
            Take::Bold => "excited",
            Take::Loyal | Take::Joke => "warm",
            Take::Shaky => "nervous",
            Take::Blunt => "annoyed",
            Take::Restless => "evasive",
        }
    }

    /// For a model that words it.
    fn gist(self) -> &'static str {
        match self {
            Take::Steady => "calmly and sensibly, giving the papers very little",
            Take::Bold => "boldly: you back yourself and the team, a line the papers can use",
            Take::Loyal => "loyally: you stand by the manager and the group",
            Take::Joke => "with a light joke that takes the heat out of it",
            Take::Shaky => "nervously: the cameras get to you, you hesitate and do not finish every thought",
            Take::Blunt => "bluntly: you say what is wrong, also with your own side, without naming anybody",
            Take::Restless => "restlessly: without saying it outright you let the room hear that you may not stay",
        }
    }

    /// How good a story it is.
    fn story(self) -> u8 {
        match self {
            Take::Restless => 6,
            Take::Blunt => 5,
            Take::Bold => 4,
            Take::Shaky => 3,
            Take::Joke => 2,
            Take::Loyal => 2,
            Take::Steady => 1,
        }
    }
}

/// Something the guest said.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Said {
    pub take: Take,
    pub angle: Angle,
    pub text: String,
}

/// Whoever sits beside the manager.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Guest {
    pub who: Who,
    pub name: String,
    /// What the reporters call them.
    pub first: String,
    /// "Captain", "Right winger", "Assistant manager", "New signing".
    pub role: String,
    pub job: Job,
    /// Here to be shown to the press.
    #[serde(default)]
    pub signing: bool,
    /// Who helps with the language, when they and the manager share none.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub interpreter: Option<String>,
    /// The questions got to them.
    #[serde(default)]
    pub shaken: bool,
    /// How often the manager answered a question that was meant for them.
    #[serde(default)]
    pub covered: u8,
    #[serde(default)]
    pub said: Vec<Said>,
}

/// Somebody who could come along.
#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct Invitation {
    pub who: Who,
    pub name: String,
    pub role: String,
    /// What they are like in front of reporters.
    pub hint: String,
    /// Why they would be a good choice today.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub why: Option<String>,
    /// Why they cannot come, or will not.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub no: Option<String>,
    /// They would need an interpreter.
    pub interpreter: bool,
}

/// What the manager picks from before a press conference starts.
#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct Invitations {
    pub occasion: String,
    /// The competition wants a player here as well.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub asked_for: Option<String>,
    /// Those who fit today first, then the squad and the staff.
    pub people: Vec<Invitation>,
}

/// What the manager wants from the guest.
#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum Ask {
    /// "You take this one": the guest answers the question on the floor.
    Answer,
    /// "What do you think?": the guest says something first, and the question
    /// stays with the manager.
    View,
}

// ----------------------------------------------------------------- people

fn person(world: &World, who: Who) -> Option<&crate::model::Person> {
    super::room::person(world, who)
}

/// What the reporters call somebody: the first name, or the only one.
fn called(p: &crate::model::Person) -> String {
    match &p.identity.known_as {
        Some(n) if !n.trim().is_empty() => n.trim().to_string(),
        _ if !p.first_name.trim().is_empty() => p.first_name.trim().to_string(),
        _ => p.last_name.trim().to_string(),
    }
}

fn job_of(world: &World, who: Who) -> Job {
    let Who::Staff(id) = who else { return Job::Player };
    use StaffRole::*;
    match world.staff.iter().find(|s| s.id == id).map(|s| s.role) {
        Some(Physio | HeadPhysio | FitnessCoach | SportsScientist | HeadOfSportsScience) => Job::Medical,
        Some(Scout | ChiefScout | RecruitmentAnalyst | DirectorOfFootball | TechnicalDirector | LoanManager) => Job::Recruitment,
        Some(YouthCoach | HeadOfYouthDevelopment) => Job::Youth,
        _ => Job::Coach,
    }
}

/// A trait between -1 and 1; one that the world does not know counts as average.
fn bent(v: u8) -> f64 {
    if v == 0 {
        0.0
    } else {
        ((f64::from(v) - 50.0) / 50.0).clamp(-1.0, 1.0)
    }
}

fn traits(world: &World, who: Who) -> Personality {
    prompt::personality(world, who).cloned().unwrap_or_default()
}

/// What somebody is like in front of reporters, in a few words.
fn manner(world: &World, career: &Career, who: Who) -> String {
    let p = traits(world, who);
    let cool = bent(p.temperament) + bent(p.pressure) + bent(p.professionalism);
    let text = if let Who::Player(id) = who {
        if career.talk.mood(id) <= -20 {
            return "Not happy at the moment".into();
        }
        None
    } else {
        None
    };
    let text: &str = text.unwrap_or(if bent(p.controversy) >= 0.4 {
        "Makes headlines"
    } else if bent(p.pressure) <= -0.3 || bent(p.self_confidence) <= -0.4 {
        "Gets nervous in front of cameras"
    } else if cool >= 1.0 {
        "Calm with reporters"
    } else if bent(p.self_confidence) >= 0.4 && bent(p.competitiveness) >= 0.2 {
        "Sure of themselves, likes a bold line"
    } else if bent(p.extroversion) >= 0.4 {
        "Likes to talk, good for a joke"
    } else if bent(p.temperament) <= -0.4 {
        "Short fuse"
    } else if bent(p.loyalty) >= 0.4 {
        "Stands by the club"
    } else {
        "Keeps it short"
    });
    text.into()
}

/// Why somebody cannot be there, if so.
fn elsewhere(world: &World, career: &Career, who: Who) -> Option<String> {
    let Who::Player(id) = who else { return None };
    let p = world.player(id)?;
    if let Some((from, until, nation)) = career.intl.away.get(&id) {
        if career.date >= *from && career.date <= *until {
            return Some(format!("Away with {nation}"));
        }
    }
    if p.club_id != Some(career.club_id) {
        return Some("Out on loan".into());
    }
    if comms::on_leave(career, id) {
        return Some("On leave".into());
    }
    None
}

/// Somebody who has fallen out with the manager says no.
fn says_no(world: &World, career: &Career, who: Who) -> bool {
    if i32::from(relations::get(world, career, who, Who::User).trust) <= REFUSE_TRUST() {
        return true;
    }
    matches!(who, Who::Player(id) if i32::from(career.talk.mood(id)) <= REFUSE_MOOD())
}

/// The last signing of the last two weeks who is still here.
fn newest_signing(world: &World, career: &Career) -> Option<Id> {
    career
        .market
        .news
        .iter()
        .filter(|n| n.to == Some(career.club_id) && n.date.days_until(career.date) <= 14)
        .filter(|n| world.player(n.player_id).is_some_and(|p| p.club_id == Some(career.club_id)))
        .max_by_key(|n| (n.date, n.fee))
        .map(|n| n.player_id)
}

/// The signing that an unveiling is for: the one named in the diary, or the newest.
pub fn signing(world: &World, career: &Career, label: Option<&str>) -> Option<Who> {
    let named = label.and_then(|l| {
        let wanted = l.split_once('—').map(|(_, n)| n.trim().to_lowercase()).filter(|n| !n.is_empty())?;
        world.squad(career.club_id).find(|p| p.person.full_name().to_lowercase() == wanted).map(|p| p.id)
    });
    named.or_else(|| newest_signing(world, career)).map(Who::Player)
}

/// The match that the conference is about or comes before.
fn next_match<'a>(career: &'a Career, conv: &Conversation) -> Option<&'a crate::career::Fixture> {
    let chat::Kind::Press { fixture } = conv.kind else { return None };
    fixture.and_then(|f| career.fixture(f)).filter(|f| f.result.is_none()).or_else(|| career.next_fixture())
}

/// The top continental competition wants the head coach and at least one
/// player in front of the press the day before a match.
fn wants_player(world: &World, career: &Career, conv: &Conversation) -> Option<String> {
    let p = conv.presser.as_ref()?;
    if p.occasion == "Post-match" {
        return None;
    }
    let f = next_match(career, conv).filter(|f| (0..=2).contains(&career.date.days_until(f.date)))?;
    let c = world.competition(f.competition_id)?;
    (c.is_continental() && c.level == 1 && c.nation == crate::model::CONTINENTAL).then(|| c.name.clone())
}

/// Those who fit the day, best first, with the reason.
fn suggestions(world: &World, career: &Career, conv: &Conversation) -> Vec<(Who, String)> {
    let mut out: Vec<(Who, String)> = Vec::new();
    let Some(p) = conv.presser.as_ref() else { return out };
    let club = career.club_id;
    let occ = p.occasion.to_lowercase();
    let mut add = |who: Who, why: String| {
        if !out.iter().any(|(w, _)| *w == who) {
            out.push((who, why));
        }
    };
    let captain = chat::captain(world, career).map(Who::Player);
    let new = newest_signing(world, career).map(Who::Player);
    if let Some(n) = new.filter(|_| occ.contains("unveiling") || occ.contains("start of season") || occ.contains("start-of-season")) {
        add(n, "Your newest signing, and everybody wants to hear from them".into());
    }
    if let Some((f, ours, theirs)) = press::last_match(career).filter(|(f, ..)| occ == "post-match" || f.date.days_until(career.date) <= 2) {
        let opp = press::club_name(world, if f.home == club { f.away } else { f.home });
        if ours > theirs {
            let side = u8::from(f.away == club);
            let best = f.result.as_ref().and_then(|r| {
                r.players.iter().filter(|x| x.team() == side && x.minutes() > 0).max_by_key(|x| ((x.rating() * 10.0) as u32, std::cmp::Reverse(x.id())))
            });
            if let Some(b) = best {
                add(Who::Player(b.id()), format!("Your best player in the {ours}-{theirs} win over {opp} ({:.1})", b.rating()));
            }
        } else if let Some(c) = captain.filter(|_| ours < theirs) {
            add(c, format!("Your captain, to face the questions after {opp}"));
        }
    }
    if let (Some(c), Some(f)) = (captain, next_match(career, conv).filter(|f| f.kind != FixtureKind::Friendly && career.date.days_until(f.date) <= 7)) {
        let opp_id = if f.home == club { f.away } else { f.home };
        let opp = press::club_name(world, opp_id);
        let derby = world.club(club).is_some_and(|x| x.rival_ids.contains(&opp_id));
        add(c, if derby { format!("Your captain, before the derby with {opp}") } else { format!("Your captain, before {opp}") });
    }
    if let Some(n) = new {
        add(n, "Just signed, and the reporters have not met them yet".into());
    }
    if let Some(a) = world.club_staff(club).find(|s| s.role == StaffRole::AssistantManager) {
        add(Who::Staff(a.id), "Your assistant, a safe pair of hands".into());
    }
    if let Some(c) = captain {
        add(c, "Your captain".into());
    }
    out
}

fn role_of(world: &World, career: &Career, who: Who) -> String {
    match who {
        Who::Player(id) if chat::captain(world, career) == Some(id) => "Captain".into(),
        Who::Player(id) => world.player(id).map(|p| chat::capitalise(super::position_word(p.position))).unwrap_or_default(),
        Who::Staff(id) => world.staff.iter().find(|s| s.id == id).map(|s| s.role.title().to_string()).unwrap_or_default(),
        _ => String::new(),
    }
}

/// Everybody who could sit beside the manager at this press conference.
pub fn invitations(world: &World, career: &Career, conv_id: u32) -> Result<Invitations, String> {
    let conv = career.talk.conversations.iter().find(|c| c.id == conv_id).ok_or("No such press conference.")?;
    let p = conv.presser.as_ref().ok_or("Not a press conference.")?;
    let fits = suggestions(world, career, conv);
    let club = career.club_id;
    let mut squad: Vec<&crate::model::Player> = world.squad(club).collect();
    squad.sort_by_key(|p| (p.squad != SquadRole::Senior, p.squad != SquadRole::Reserve, std::cmp::Reverse(p.ability), p.id));
    let mut staff: Vec<&crate::model::Staff> = world.club_staff(club).filter(|s| !matches!(s.role, StaffRole::Manager | StaffRole::NationalCoach)).collect();
    staff.sort_by_key(|s| (s.role != StaffRole::AssistantManager, std::cmp::Reverse(s.reputation), s.id));
    let all: Vec<Who> = squad.iter().map(|p| Who::Player(p.id)).chain(staff.iter().map(|s| Who::Staff(s.id))).collect();
    let card = |who: Who, why: Option<String>| {
        let no = elsewhere(world, career, who).or_else(|| p.declined.contains(&who).then(|| "Said no".to_string()));
        Invitation {
            who,
            name: person(world, who).map(|p| p.display_name()).unwrap_or_default(),
            role: role_of(world, career, who),
            hint: manner(world, career, who),
            why,
            no,
            interpreter: super::shared_language_clarity(world, career, who).status == "barrier",
        }
    };
    let me = career.seat.person.map(|p| p.who());
    let mut people: Vec<Invitation> = Vec::new();
    for (who, why) in fits.into_iter().filter(|(w, _)| all.contains(w)) {
        let c = card(who, Some(why));
        // Nobody is recommended who cannot be there.
        if c.no.is_none() && people.len() < 3 && Some(who) != me {
            people.push(c);
        }
    }
    for who in all {
        if Some(who) != me && !people.iter().any(|x| x.who == who) {
            people.push(card(who, None));
        }
    }
    Ok(Invitations { occasion: p.occasion.clone(), asked_for: wants_player(world, career, conv), people })
}

fn make(world: &World, career: &Career, who: Who, signing: bool) -> Option<Guest> {
    let p = person(world, who)?;
    let lang = super::shared_language_clarity(world, career, who);
    let interpreter = (lang.status == "barrier").then(|| lang.translator.unwrap_or_else(|| "a club interpreter".into()));
    Some(Guest {
        who,
        name: p.display_name(),
        first: called(p),
        role: if signing { "New signing".into() } else { role_of(world, career, who) },
        job: job_of(world, who),
        signing,
        interpreter,
        shaken: false,
        covered: 0,
        said: Vec::new(),
    })
}

// --------------------------------------------------------------- questions

/// What a question is about, for the words of the answer.
fn about(career: &Career, g: &Guest, q: &Question) -> About {
    let own = q.about == Some(g.who);
    match q.angle {
        // A question about the match is about the match for a signing too.
        Angle::Player | Angle::DressingRoom | Angle::Fans | Angle::Human if g.signing => About::New,
        _ if g.signing && (q.to_guest || own) => About::New,
        Angle::Fixture | Angle::Rivalry => About::Before,
        Angle::Result => match press::last_match(career) {
            Some((_, a, b)) if a > b => About::Won,
            Some(_) => About::Lost,
            None => About::Else,
        },
        Angle::Injuries if g.job == Job::Medical || own => About::Hurt,
        Angle::Player if own => About::Own,
        Angle::Future if own => About::Staying,
        Angle::Transfers if own => About::Staying,
        Angle::Transfers => About::Moves,
        Angle::Future | Angle::Board | Angle::Callback => About::Boss,
        Angle::DressingRoom | Angle::Discipline | Angle::Fans | Angle::Human => About::Room,
        _ => About::Else,
    }
}

/// Only the manager can answer these, so passing them on is a dodge.
fn for_manager_only(g: &Guest, q: &Question) -> bool {
    if q.to_guest {
        return false;
    }
    match q.angle {
        Angle::Board | Angle::Callback | Angle::Table => true,
        Angle::Future => q.about != Some(g.who),
        Angle::Tactics => g.job != Job::Coach,
        Angle::Result => g.job != Job::Player,
        _ => false,
    }
}

/// Nobody in the room knows better than this guest.
fn knows_best(g: &Guest, q: &Question) -> bool {
    matches!(
        (g.job, q.angle),
        (Job::Medical, Angle::Injuries)
            | (Job::Recruitment, Angle::Transfers)
            | (Job::Coach, Angle::Tactics)
            | (Job::Player, Angle::DressingRoom | Angle::Fans)
    ) || q.about == Some(g.who)
}

/// Fills in the names of a line.
fn fill(world: &World, career: &Career, g: &Guest, opp: Option<Id>, text: &str) -> String {
    let score = press::last_match(career).map(|(_, a, b)| format!("{a}-{b}")).unwrap_or_default();
    text.replace("{g}", &g.first)
        .replace("{opp}", &opp.map(|o| press::club_name(world, o)).unwrap_or_else(|| "them".into()))
        .replace("{club}", &press::club_name(world, career.club_id))
        .replace("{score}", &score)
}

/// Whom the talk is about: the last opponent for a result, the next one otherwise.
fn opponent(career: &Career, conv: &Conversation, a: About) -> Option<Id> {
    let other = |f: &crate::career::Fixture| if f.home == career.club_id { f.away } else { f.home };
    match a {
        About::Won | About::Lost => press::last_match(career).map(|(f, ..)| other(f)),
        _ => next_match(career, conv).map(other),
    }
}

/// What the reporters have for the guest, best first.
fn questions(world: &World, career: &Career, conv: &Conversation, g: &Guest, rng: &mut Rng) -> Vec<Question> {
    let occ = conv.presser.as_ref().map(|p| p.occasion.clone()).unwrap_or_default();
    let mut topics: Vec<About> = Vec::new();
    if g.signing {
        topics.extend([About::New; 4]);
    } else {
        if let Who::Player(id) = g.who {
            let pl = world.player(id);
            if career.players.get(&id).is_some_and(|s| s.injury_days > 0) {
                topics.push(About::Hurt);
            }
            let runs_out = pl.and_then(|p| p.contract.as_ref()).is_some_and(|c| career.date.days_until(c.expires) <= 365);
            if runs_out || career.talk.mood(id) <= -15 {
                topics.push(About::Staying);
            }
            if career.players.get(&id).is_some_and(|s| s.goals >= 3) {
                topics.push(About::Own);
            }
        }
        if let Some((f, a, b)) = press::last_match(career).filter(|(f, ..)| occ == "Post-match" || f.date.days_until(career.date) <= 2) {
            // Only somebody who was there can say what it was like.
            let played = match g.who {
                Who::Player(id) => f.result.as_ref().is_some_and(|r| r.players.iter().any(|x| x.id() == id && x.minutes() > 0)),
                _ => true,
            };
            if played {
                topics.insert(0, if a > b { About::Won } else { About::Lost });
            }
        }
        if occ != "Post-match" && next_match(career, conv).is_some_and(|f| f.kind != FixtureKind::Friendly && career.date.days_until(f.date) <= 7) {
            topics.insert(0, About::Before);
        }
        topics.extend([About::Room, About::Room]);
    }
    let mut out: Vec<Question> = Vec::new();
    for t in topics {
        let pool: Vec<&(Angle, &str)> = words::questions(g.job, t).iter().filter(|(a, _)| !out.iter().any(|q| q.angle == *a)).collect();
        if pool.is_empty() {
            continue;
        }
        // An unveiling goes by the book; the rest is as it comes.
        let k = if g.signing { 0 } else { rng.range_u32(0, pool.len() as u32 - 1) as usize };
        let (angle, text) = *pool[k];
        let text = fill(world, career, g, opponent(career, conv, t), text);
        out.push(Question { about: Some(g.who), to_guest: true, ..Question::new(0, angle, text) });
    }
    out
}

/// Puts a guest at the table: what the reporters have for them comes between
/// the manager's questions, and there is time for one more.
fn seat(world: &World, career: &Career, conv: &mut Conversation, g: Guest) {
    let mut rng = Rng::new(career.seed ^ hash_str(&format!("press-guest-{}-{}", conv.id, g.who.key())));
    let want = usize::from(if g.signing { QUESTIONS_SIGNING() } else { QUESTIONS() });
    let mut mine: Vec<Question> = questions(world, career, conv, &g, &mut rng).into_iter().take(want).collect();
    let Some(p) = conv.presser.as_mut() else { return };
    // Nobody talks about somebody who sits in front of them.
    p.queue.retain(|q| q.about != Some(g.who));
    if p.current.as_ref().is_some_and(|q| q.about == Some(g.who)) {
        let by = p.current.as_ref().map(|q| q.by).unwrap_or(0);
        if mine.is_empty() {
            p.current.as_mut().unwrap().to_guest = true;
        } else {
            p.current = Some(Question { by, ..mine.remove(0) });
        }
    }
    if g.signing {
        if let Some(q) = p.current.as_mut() {
            q.text = q.text.replace("A new arrival through the door.", &format!("{} is through the door.", g.name));
        }
    }
    // Every second reporter in line turns to the guest.
    let line = press::waiting(p);
    let everybody = p.reporters.len().max(1);
    let extra = mine.len();
    for (k, mut q) in mine.into_iter().enumerate().rev() {
        q.by = line.get(k * 2).or_else(|| line.get(k)).copied().unwrap_or(k % everybody);
        q.text = match p.reporters.get(q.by).map(|r| r.style) {
            Some(Style::Probing) if rng.chance(0.4) => format!("{} And please don't say one game at a time.", q.text),
            Some(Style::Friendly) if rng.chance(0.4) => format!("{} Good to have you here, by the way.", q.text),
            _ => q.text,
        };
        p.queue.insert(0, q);
    }
    let more = if g.signing { 2 } else { 1 };
    p.planned = (usize::from(p.planned) + more.min(extra)).min(8).min(usize::from(p.asked) + p.queue.len()) as u8;
    p.seating = false;
    p.guest = Some(g);
}

/// At an unveiling the signing sits there from the start.
pub(super) fn unveil(world: &World, career: &Career, conv: &mut Conversation, who: Option<Who>) {
    if !conv.presser.as_ref().is_some_and(|p| p.occasion.to_lowercase().contains("unveiling")) {
        return;
    }
    let Some(who) = who.or_else(|| signing(world, career, None)).filter(|w| elsewhere(world, career, *w).is_none()) else { return };
    if let Some(g) = make(world, career, who, true) {
        seat(world, career, conv, g);
    }
}

/// The manager sits down, alone or with somebody. Whoever has fallen out
/// with the manager says no, and the chair stays free.
pub fn sit_down(world: &World, career: &mut Career, conv_id: u32, who: Option<Who>) -> Result<ConversationView, String> {
    let i = career.talk.conversations.iter().position(|c| c.id == conv_id && c.open).ok_or("That press conference has ended.")?;
    let mut conv = career.talk.conversations[i].clone();
    let asked_for = wants_player(world, career, &conv);
    let p = conv.presser.as_mut().ok_or("Not a press conference.")?;
    if !p.seating {
        return Err("The press conference has started already.".into());
    }
    let Some(who) = who else {
        p.seating = false;
        if let Some(cup) = asked_for {
            p.heat = (p.heat + 1).min(10);
            conv.turns.push(press::line(
                None,
                format!("You sit down alone. The {cup} organisers had asked for a player as well, and the reporters grumble about it."),
                Some("room"),
            ));
            // The remark comes before the first question.
            let n = conv.turns.len();
            if n >= 2 {
                conv.turns.swap(n - 1, n - 2);
            }
        }
        career.talk.conversations[i] = conv;
        return Ok(chat::view(world, career, &career.talk.conversations[i]));
    };
    let ours = match who {
        Who::Player(id) => world.squad(career.club_id).any(|p| p.id == id),
        Who::Staff(id) => world.club_staff(career.club_id).any(|s| s.id == id && !matches!(s.role, StaffRole::Manager | StaffRole::NationalCoach)),
        _ => false,
    };
    if !ours || career.seat.person.map(|p| p.who()) == Some(who) {
        return Err("Only your own players and staff can sit beside you.".into());
    }
    let g = make(world, career, who, false).ok_or("Nobody by that name works here.")?;
    if let Some(why) = elsewhere(world, career, who) {
        return Err(format!("{} can't be there: {}.", g.name, why.to_lowercase()));
    }
    if p.declined.contains(&who) {
        return Err(format!("{} has already said no.", g.name));
    }
    if says_no(world, career, who) {
        p.declined.push(who);
        career.talk.conversations[i] = conv;
        return Err(format!("{} would rather not sit beside you at the moment.", g.name));
    }
    let player = matches!(who, Who::Player(_));
    seat(world, career, &mut conv, g);
    conv.turns = conv.presser.as_ref().map(press::opening).unwrap_or_default();
    if let Some(r) = conv.presser.as_ref().and_then(|p| p.asker()) {
        conv.with = Who::Journalist(r.id);
        conv.with_name = r.name.clone();
    }
    if player {
        // A player beside the coach is all the organisers wanted.
        conv.presser.as_mut().unwrap().seating = false;
    }
    career.talk.conversations[i] = conv;
    pleased(world, career, who);
    Ok(chat::view(world, career, &career.talk.conversations[i]))
}

const ASKED_ALONG: &str = "asked me along to a press conference";

/// Being asked along is worth something, though not every week.
fn pleased(world: &World, career: &mut Career, who: Who) {
    let again = career.talk.memory.of(who).iter().any(|m| m.t.contains(ASKED_ALONG) && m.d.days_until(career.date) < LIFT_DAYS());
    if !again {
        relations::adjust(career, who, Who::User, LIFT_TRUST(), 1, 0);
        if let Who::Player(id) = who {
            career.talk.shift_mood(id, LIFT_MOOD());
        }
    }
    memory::note(world, career, who, memory::Kind::Talk, &[Who::User], ASKED_ALONG, 1, 3);
}

// ----------------------------------------------------------------- answers

/// How the guest answers this question, and nothing but that.
fn take(world: &World, career: &Career, conv: &Conversation, g: &Guest, q: &Question, r: &Reporter, heat: i32, rng: &mut Rng) -> Take {
    let p = traits(world, g.who);
    let trust = f64::from(relations::get(world, career, g.who, Who::User).trust) / 50.0;
    let mood = match g.who {
        Who::Player(id) => f64::from(career.talk.mood(id)) / 50.0,
        _ => 0.0,
    };
    let what = about(career, g, q);
    let heat = f64::from(heat) / 10.0;
    let hostile = matches!(r.style, Style::Hostile | Style::Tabloid);
    let young = person(world, g.who).is_some_and(|p| world.age(p) <= 20);
    let yes = |b: bool, v: f64| if b { v } else { 0.0 };
    let has = |t: Take| !words::answers(g.job, what, t).is_empty();
    let mut w = [0.0f64; 7];
    for (k, t) in Take::ALL.iter().enumerate() {
        w[k] = match t {
            Take::Steady => 1.6 + 1.2 * bent(p.professionalism) + 0.9 * bent(p.temperament) + 0.6 * bent(p.pressure),
            Take::Bold => 0.7 + 1.3 * bent(p.self_confidence) + 0.8 * bent(p.competitiveness) + 0.5 * bent(p.controversy) + 0.3 * mood,
            Take::Loyal => 0.7 + 1.0 * bent(p.loyalty) + 0.6 * trust + 0.3 * mood + 0.3 * bent(p.cooperativeness) + yes(what == About::Boss, 0.6),
            Take::Joke => 0.3 + 1.0 * bent(p.extroversion) + 0.5 * bent(p.sociability) - 1.2 * heat - yes(what == About::Lost, 0.8),
            Take::Shaky => {
                -0.2 - 1.4 * bent(p.pressure) - 1.0 * bent(p.self_confidence)
                    + 1.2 * heat
                    + yes(hostile, 0.35)
                    + yes(g.shaken, 0.5)
                    + yes(young, 0.4)
                    + yes(what == About::Lost, 0.2)
            }
            Take::Blunt => {
                -0.1 + 1.2 * bent(p.controversy) - 0.9 * bent(p.temperament) + 0.5 * bent(p.honesty) + 0.4 * bent(p.impulsiveness)
                    - 0.4 * bent(p.loyalty)
                    - 0.5 * mood
                    + yes(what == About::Lost, 0.3)
            }
            // Only somebody who has had enough, and only when it is about that.
            Take::Restless if g.job == Job::Player && !g.signing && matches!(what, About::Staying | About::Room | About::Boss | About::Own) => {
                let unhappy = -(mood * 1.6 + trust * 0.4);
                if unhappy <= 0.2 {
                    0.0
                } else {
                    unhappy + 0.7 * bent(p.ambition) + 0.5 * bent(p.controversy) - 0.8 * bent(p.loyalty) + yes(what == About::Staying, 0.8)
                }
            }
            Take::Restless => 0.0,
        };
        // Much of it gets lost on the way through an interpreter.
        if g.interpreter.is_some() {
            w[k] *= match t {
                Take::Steady => 1.6,
                Take::Joke => 0.2,
                _ => 0.6,
            };
        }
        w[k] = if has(*t) { w[k].max(0.03 * f64::from(u8::from(*t != Take::Restless))) } else { 0.0 };
        // The clearer somebody's character, the surer the answer.
        w[k] = w[k] * w[k];
    }
    let _ = conv;
    Take::ALL[rng.weighted_index(&w)]
}

/// What an answer does.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
struct Effect {
    heat: i32,
    warmth: i32,
    squad: i32,
    board: f32,
    mood: i32,
}

fn effect(t: Take, r: &Reporter, captain: bool) -> Effect {
    let tabloid = r.style == Style::Tabloid;
    match t {
        Take::Steady => Effect { heat: -2, warmth: 1, squad: i32::from(captain), ..Effect::default() },
        Take::Bold => Effect { heat: 1, squad: 1, warmth: i32::from(tabloid), ..Effect::default() },
        Take::Loyal => Effect { heat: -1, squad: 1, board: 0.5, ..Effect::default() },
        Take::Joke => Effect { heat: -2, warmth: 2, ..Effect::default() },
        Take::Shaky => Effect { heat: 1, mood: -SHAKEN_MOOD(), ..Effect::default() },
        Take::Blunt => Effect { heat: 2, squad: -1, warmth: if tabloid { 2 } else { 1 }, ..Effect::default() },
        Take::Restless => Effect { heat: 3, squad: -2, board: -0.5, warmth: if tabloid { 2 } else { 0 }, ..Effect::default() },
    }
}

fn share(v: i32, by: f64) -> i32 {
    (f64::from(v) * by).round() as i32
}

/// The guest's turn, worked out before anything changes, so that the prompt
/// for a model and what happens agree.
struct Turned {
    question: Question,
    reporter: Reporter,
    guest: Guest,
    take: Take,
    words: String,
    dodge: bool,
    follow_up: Option<Question>,
    rng: Rng,
}

fn work_out(world: &World, career: &Career, conv: &Conversation, ask: Ask) -> Result<Turned, String> {
    let p = conv.presser.as_ref().ok_or("Not a press conference.")?;
    let g = p.guest.clone().ok_or("Nobody sits beside you.")?;
    let q = p.current.clone().ok_or("Nobody has asked anything. Call on somebody first.")?;
    let r = p.reporters.get(q.by).cloned().ok_or("Nobody has asked anything.")?;
    if ask == Ask::View && q.viewed {
        return Err(format!("{} has given a view on that already.", g.first));
    }
    if ask == Ask::View && q.to_guest {
        return Err(format!("That question is for {} anyway.", g.first));
    }
    let mut rng = Rng::new(career.seed ^ hash_str(&format!("press-guest-{}-{}", conv.id, conv.turns.len())));
    let t = take(world, career, conv, &g, &q, &r, p.heat, &mut rng);
    let what = about(career, &g, &q);
    let earlier: Vec<&str> = g.said.iter().map(|s| s.text.as_str()).collect();
    let lines = words::answers(g.job, what, t);
    let opp = opponent(career, conv, what);
    let all: Vec<String> = lines.iter().chain(words::answers(g.job, About::Else, t)).map(|l| fill(world, career, &g, opp, l)).collect();
    let fresh: Vec<&String> = all.iter().take(lines.len()).filter(|l| !earlier.contains(&l.as_str())).collect();
    let fresh = if fresh.is_empty() { all.iter().filter(|l| !earlier.contains(&l.as_str())).collect() } else { fresh };
    let words = if fresh.is_empty() { all.first().cloned().unwrap_or_default() } else { fresh[rng.range_u32(0, fresh.len() as u32 - 1) as usize].clone() };
    let dodge = ask == Ask::Answer && for_manager_only(&g, &q);
    let follow_up = if ask == Ask::View { None } else { press_on(p, &g, &q, &r, t, dodge, &mut rng) };
    Ok(Turned { question: q, reporter: r, guest: g, take: t, words, dodge, follow_up, rng })
}

/// Whether somebody presses the point after the guest has answered.
fn press_on(p: &Presser, g: &Guest, q: &Question, r: &Reporter, t: Take, dodge: bool, rng: &mut Rng) -> Option<Question> {
    if p.follow_ups >= press::MAX_FOLLOW_UPS() || q.follow_up {
        return None;
    }
    let sharp = matches!(r.style, Style::Hostile | Style::Probing | Style::Tabloid);
    if dodge {
        // The manager was asked, and the manager is going to answer.
        let c = if sharp {
            0.85
        } else if p.heat >= 3 {
            0.6
        } else {
            0.35
        };
        return rng.chance(c).then(|| {
            let lead = press::pick(
                rng,
                &["Thank you, {g}, but I asked the manager.", "With respect, that was a question for the manager.", "That one was for you, not for {g}."],
            );
            let text = format!("{} {}", lead.replace("{g}", &g.first), press::short_quote(&q.text, 140));
            Question { about: q.about, follow_up: true, ..Question::new(q.by, q.angle, text) }
        });
    }
    let (chance, lines): (f64, &[&str]) = match t {
        Take::Restless => (0.7, &["{g}, are you telling us you want to leave?", "So you might not be here next season, {g}?"]),
        Take::Blunt => (if sharp { 0.55 } else { 0.25 }, &["{g}, who are you talking about?", "{g}, have you said that to them as well?"]),
        Take::Shaky if sharp => (0.5, &["You don't sound sure, {g}. Is something wrong?", "{g}, is the pressure getting to you?"]),
        Take::Bold => (if sharp { 0.35 } else { 0.1 }, &["Is that a promise, {g}?", "{g}, are you sure you want to say that out loud?"]),
        _ => return None,
    };
    rng.chance(chance).then(|| {
        let text = press::pick(rng, lines).replace("{g}", &g.first);
        let angle = if t == Take::Restless { Angle::Future } else { q.angle };
        Question { about: Some(g.who), follow_up: true, to_guest: true, ..Question::new(q.by, angle, text) }
    })
}

fn current(career: &Career, conv_id: u32) -> Result<&Conversation, String> {
    career.talk.conversations.iter().find(|c| c.id == conv_id && c.open).ok_or_else(|| "That press conference has ended.".to_string())
}

/// The prompt for a model to word what the guest says. How they answer is
/// settled already.
pub fn plan(world: &World, career: &Career, conv_id: u32, ask: Ask, rich: u8) -> Result<Plan, String> {
    let conv = current(career, conv_id)?;
    let x = work_out(world, career, conv, ask)?;
    let p = conv.presser.as_ref().ok_or("Not a press conference.")?;
    let g = &x.guest;
    let earlier: Vec<&str> = g.said.iter().map(|s| s.text.as_str()).collect();
    let mut system = prompt::persona_for_conv(world, career, g.who, &earlier);
    let boss = super::user_title(world, career);
    let occ = p.occasion.to_lowercase();
    let occ = if occ.contains("press conference") { occ } else { format!("{occ} press conference") };
    system.push_str(&format!(
        "\nScene: a {occ} on {}. You sit beside {boss}, in front of the cameras. The room is {}.{}\n",
        career.date,
        p.mood().to_lowercase(),
        if g.signing { " You have just signed for the club and are being shown to the press." } else { "" }
    ));
    if let Some(m) = super::relative_match_line(world, career) {
        system.push_str(&format!("Fixture context: {m}\n"));
    }
    let people: Vec<Who> = x.question.about.into_iter().collect();
    let facts =
        prompt::ranked_facts(world, career, g.who, &people, &[career.club_id], &[Topic::Result, Topic::Table, Topic::Transfer, Topic::Injury, Topic::Media]);
    let n = match rich {
        0 => 2,
        1 => 4,
        _ => 6,
    };
    let lines: Vec<String> =
        facts.iter().filter(|(f, _)| f.scope == Scope::Public).take(n).map(|(f, _)| format!("- {}", press::short_quote(&f.text, 140))).collect();
    if !lines.is_empty() {
        system.push_str(&format!("Public facts:\n{}\n", lines.join("\n")));
    }
    let asked = match (ask, x.question.to_guest) {
        (Ask::Answer, true) => "asked you",
        (Ask::Answer, false) => "asked the manager, who passed the question to you",
        (Ask::View, _) => "asked the manager, who wants to hear your view first",
    };
    system.push_str(&format!("{} of {} {asked}: \"{}\"\n", x.reporter.name, x.reporter.outlet, press::short_quote(&x.question.text, 220)));
    system.push_str(&format!(
        "You answer {}. Speak in the first person, to the reporter and not to the manager, in {}. Call the manager \"the manager\" or \"the gaffer\". \
         Stay with the question. Never invent results, fees, injuries, quotes or people beyond the facts, and never announce a decision that is not yours.\n\
         British English, the way people talk at a real press conference. Answer with JSON only: {{\"reply\": \"...\"}}",
        x.take.gist(),
        if ask == Ask::View { "one or two short sentences" } else { "one to three short sentences" }
    ));
    let so_far = transcript(conv, if rich >= 2 { 5 } else { 3 });
    system.push_str(&super::fresh::transcript("The conference so far", &so_far));
    let user = match (ask, x.question.to_guest) {
        (Ask::Answer, true) => "Answer the reporter.".to_string(),
        (Ask::Answer, false) => format!("The manager says: \"{}\" Answer the reporter.", handing(&x.guest, Ask::Answer, x.rng.clone())),
        (Ask::View, _) => format!("The manager says: \"{}\" Give the reporter your view.", handing(&x.guest, Ask::View, x.rng.clone())),
    };
    let tokens = estimate(&system) + estimate(&user) + 12;
    Ok(Plan {
        approach: Approach::Other,
        prompt: Prompt { system: super::grounding::with_rule(system), history: vec![], user, tokens, big: false },
        fallback: x.words,
        led: false,
    })
}

/// The last few lines of a conference with who said them.
pub(super) fn transcript(conv: &Conversation, n: usize) -> Vec<(String, String)> {
    let guest = conv.presser.as_ref().and_then(|p| p.guest.as_ref());
    let mut out: Vec<(String, String)> = conv
        .turns
        .iter()
        .rev()
        .filter(|t| t.tone.as_deref() != Some("room"))
        .take(n)
        .map(|t| {
            let who = match guest {
                _ if t.user => "Manager".to_string(),
                Some(g) if t.speaker_who == Some(g.who) => format!("{} (beside the manager)", g.name),
                _ => "Press".to_string(),
            };
            (who, press::short_quote(&t.text, 200))
        })
        .collect();
    out.reverse();
    out
}

/// How the manager turns to the guest.
fn handing(g: &Guest, ask: Ask, mut rng: Rng) -> String {
    let l: &[&str] = match ask {
        Ask::Answer => &["{g}, you take this one.", "I'll let {g} answer that.", "{g}, over to you."],
        Ask::View => &["What do you think, {g}?", "{g}, how do you see it?", "Let's hear {g} first."],
    };
    press::pick(&mut rng, l).replace("{g}", &g.first)
}

/// The guest speaks. `typed` is what the manager said to hand over, and `ai`
/// a model's words for the answer.
pub fn speak(world: &World, career: &mut Career, conv_id: u32, ask: Ask, typed: Option<&str>, ai: Option<String>) -> Result<ConversationView, String> {
    let i = career.talk.conversations.iter().position(|c| c.id == conv_id && c.open).ok_or("That press conference has ended.")?;
    let conv = career.talk.conversations[i].clone();
    let mut x = work_out(world, career, &conv, ask)?;
    let (g, q, r) = (&x.guest, &x.question, &x.reporter);
    let ai = ai.map(|s| s.trim().trim_matches('"').trim().chars().take(420).collect::<String>()).filter(|s| s.len() >= 4);
    let by_ai = ai.is_some();
    let text = ai.unwrap_or_else(|| x.words.clone());
    let by = if ask == Ask::View { VIEW_SHARE() } else { 1.0 };
    let captain = matches!(g.who, Who::Player(id) if chat::captain(world, career) == Some(id));
    let mut e = effect(x.take, r, captain);
    e = Effect { heat: share(e.heat, by), warmth: share(e.warmth, by), squad: share(e.squad, by), board: e.board * by as f32, mood: e.mood };
    let mut room: Option<String> = None;
    if x.dodge {
        e.heat += 1;
        e.warmth -= 2;
        room = Some(format!("That was a question for you, and the room knows it. {} looks at the table.", g.first));
    } else if ask == Ask::Answer && !q.to_guest && knows_best(g, q) {
        e.warmth += 1;
    }
    let room = room.or_else(|| Some(press::pick(&mut x.rng, words::room(x.take)).to_string()).filter(|s| !s.is_empty() && ask == Ask::Answer));

    let mut notes: Vec<String> = Vec::new();
    // The squad and the board hear it too, inside what one conference can do.
    let cap = press::SQUAD_CONFERENCE();
    let moved = conv.mood_moved;
    let squad = if e.squad >= 0 { e.squad.min((cap - moved).max(0)) } else { e.squad.max((-cap - moved).min(0)) };
    if squad != 0 {
        let ids: Vec<Id> = world.squad(career.club_id).filter(|p| p.squad == SquadRole::Senior && Who::Player(p.id) != g.who).map(|p| p.id).collect();
        for id in ids {
            career.talk.shift_mood(id, squad);
        }
        career.talk.conversations[i].mood_moved += squad;
        notes.push(if squad > 0 { "The dressing room will like that.".into() } else { "That will not go down well in the dressing room.".into() });
    }
    let left = (press::BOARD_CONFERENCE() - conv.presser.as_ref().map(|p| p.board_moved.abs()).unwrap_or(0.0)).max(0.0);
    let board = e.board.clamp(-left, left);
    if board != 0.0 {
        let club = career.club_id;
        crate::career::board::shift_confidence(career, club, board, "What was said at the press conference");
    }
    if let (Who::Player(id), true) = (g.who, e.mood != 0) {
        career.talk.shift_mood(id, e.mood);
        notes.push(format!("{} is rattled. You can answer the next one in their place.", g.first));
    }
    if e.warmth != 0 {
        relations::adjust(career, Who::Journalist(r.id), Who::User, e.warmth, 0, 0);
    }
    if x.take == Take::Restless {
        notes.push("That will be all over the papers.".into());
        restless(world, career, g);
    }

    let (then, last) = match (ask, &x.follow_up) {
        (Ask::View, _) => (None, false),
        (_, Some(f)) => (Some(f.clone()), false),
        _ => press::upcoming(conv.presser.as_ref().unwrap()),
    };
    let c = &mut career.talk.conversations[i];
    if !q.to_guest {
        let said = typed.map(|t| mentions::plain(t).trim().to_string()).filter(|t| !t.is_empty()).unwrap_or_else(|| handing(g, ask, x.rng.clone()));
        c.turns.push(Turn { user: true, ..press::line(None, said, None) });
    }
    c.turns.push(Turn {
        by_ai,
        speaker: Some(format!("{} · {}", g.name, g.role)),
        speaker_who: Some(g.who),
        note: (!notes.is_empty()).then(|| notes.join(" ")),
        ..press::line(None, text.clone(), Some(x.take.tone()))
    });
    // Whoever pushes straight on does not say thank you first.
    if ask == Ask::Answer && x.follow_up.is_none() {
        let thanks = press::pick(&mut x.rng, words::reactions(x.take)).replace("{g}", &g.first);
        c.turns.push(press::line(Some(r), thanks, None));
    }
    if let Some(room) = room {
        c.turns.push(press::line(None, room, Some("room")));
    }
    let pr = c.presser.as_mut().ok_or("Not a press conference.")?;
    pr.seating = false;
    pr.heat = (pr.heat + e.heat).clamp(-10, 10);
    pr.board_moved += board;
    if let Some(rep) = pr.reporters.get_mut(q.by) {
        rep.warmth = (rep.warmth + e.warmth).clamp(-10, 10);
    }
    if let Some(me) = pr.guest.as_mut() {
        me.shaken = x.take == Take::Shaky || me.shaken && x.take != Take::Steady;
        me.said.push(Said { take: x.take, angle: q.angle, text });
    }
    if ask == Ask::View {
        if let Some(cur) = pr.current.as_mut() {
            cur.viewed = true;
        }
        let c = career.talk.conversations[i].clone();
        return Ok(chat::view(world, career, &c));
    }
    press::advance(c, then.as_ref(), last, None, None);
    press::wind_up(world, career, i)
}

/// A player who lets the world hear that he may go makes a story of his own.
fn restless(world: &World, career: &mut Career, g: &Guest) {
    let slot = format!("press-restless-{}", g.who.key());
    let text = format!("{} would not say at a press conference whether he stays at {}.", g.name, press::club_name(world, career.club_id));
    career.talk.add(career.date, Draft::new(Topic::Media, Scope::Public, 3, text).about(g.who).club(career.club_id).slot(slot));
}

/// The manager answers a question that was meant for the guest. Whoever was
/// struggling, or faced a nasty one, is grateful; the reporter less so.
pub(super) fn step_in(world: &World, career: &mut Career, i: usize, q: &Question) -> Option<String> {
    if !q.to_guest {
        return None;
    }
    let p = career.talk.conversations[i].presser.as_ref()?;
    let (g, r) = (p.guest.clone()?, p.reporters.get(q.by).cloned()?);
    let rough =
        g.shaken || p.heat >= 4 || matches!(r.style, Style::Hostile | Style::Tabloid) && matches!(q.angle, Angle::Future | Angle::DressingRoom | Angle::Result);
    let first_time = g.covered == 0;
    if let Some(me) = career.talk.conversations[i].presser.as_mut().and_then(|p| p.guest.as_mut()) {
        me.covered = me.covered.saturating_add(1);
        me.shaken = false;
    }
    if rough {
        relations::adjust(career, g.who, Who::User, 2, 1, 0);
        if let (Who::Player(id), true) = (g.who, g.shaken) {
            career.talk.shift_mood(id, SHAKEN_MOOD());
        }
        if first_time {
            memory::note(world, career, g.who, memory::Kind::Praise, &[Who::User], "stepped in for me in front of the press", 2, 5);
        }
        return Some(format!("{} is glad you stepped in.", g.first));
    }
    // A confident guest could have handled it.
    if bent(traits(world, g.who).self_confidence) >= 0.3 {
        relations::adjust(career, g.who, Who::User, -1, 0, 0);
        return Some(format!("{} would have liked to answer that.", g.first));
    }
    None
}

/// The typed words hand the floor to the guest: "Bukayo, you take this one",
/// "what do you think, Bukayo?".
pub fn called_on(conv: &Conversation, text: &str) -> Option<Ask> {
    let p = conv.presser.as_ref()?;
    let (g, q) = (p.guest.as_ref()?, p.current.as_ref()?);
    let t = mentions::plain(text).to_lowercase();
    let t = t.trim();
    // A long answer that names them is an answer.
    if t.is_empty() || t.split_whitespace().count() > 14 {
        return None;
    }
    let words: Vec<&str> = t.split(|c: char| !c.is_alphanumeric()).filter(|w| !w.is_empty()).collect();
    let full = g.name.to_lowercase();
    let named = words.contains(&g.first.to_lowercase().as_str()) || full.split_whitespace().any(|n| n.chars().count() >= 3 && words.contains(&n));
    if !named {
        return None;
    }
    let has = |l: &[&str]| l.iter().any(|w| t.contains(w));
    if has(&[
        "you take",
        "take this",
        "take that",
        "take it",
        "over to you",
        "you answer",
        "answer that",
        "answer this",
        "let you answer",
        "your turn",
        "go ahead",
        "go on",
        "you can have",
        "one for you",
    ]) {
        return Some(Ask::Answer);
    }
    if has(&[
        "what do you think",
        "what do you say",
        "your view",
        "your thoughts",
        "how do you see",
        "do you agree",
        "what about you",
        "your take",
        "how did you see",
    ]) {
        return Some(if q.to_guest { Ask::Answer } else { Ask::View });
    }
    None
}

// ---------------------------------------------------------------- the papers

/// What the papers make of the guest, if there is a story in it: the
/// headline, and how much of a story it is.
pub(super) fn headline(world: &World, career: &Career, p: &Presser, r: &Reporter) -> Option<(Headline, u8)> {
    let g = p.guest.as_ref()?;
    let best = g.said.iter().max_by_key(|s| s.take.story())?;
    let club = world.club(career.club_id).map(|c| c.short_name.clone()).filter(|s| !s.is_empty()).unwrap_or_else(|| press::club_name(world, career.club_id));
    let n = person(world, g.who).map(|p| if p.last_name.trim().is_empty() { p.display_name() } else { p.last_name.clone() }).unwrap_or_else(|| g.name.clone());
    let quote = press::short_quote(&best.text, 70);
    let tabloid = r.style == Style::Tabloid;
    let (text, tone) = match best.take {
        _ if g.signing && matches!(best.take, Take::Steady | Take::Loyal | Take::Joke | Take::Bold) => (format!("{club} unveil {n}: \"{quote}\""), "glowing"),
        Take::Restless if tabloid => (format!("{} OUT? \"{quote}\"", n.to_uppercase()), "sensational"),
        Take::Restless => (format!("{n} leaves his {club} future open"), "critical"),
        Take::Blunt if tabloid => (format!("{n} LETS RIP: \"{quote}\""), "sensational"),
        Take::Blunt => (format!("{n} speaks out at {club}: \"{quote}\""), "critical"),
        Take::Bold if tabloid => (format!("{n}'s big promise: \"{quote}\""), "sensational"),
        Take::Bold => (format!("{n} backs {club}: \"{quote}\""), "glowing"),
        Take::Shaky => (format!("{n} struggles under questioning"), "critical"),
        Take::Joke => (format!("{n} has the press room laughing"), "glowing"),
        Take::Loyal => (format!("{n}: \"{quote}\""), "glowing"),
        Take::Steady => (format!("{n} keeps calm beside the {club} manager"), "neutral"),
    };
    let h = Headline {
        outlet: r.outlet.clone(),
        medium: r.medium.clone(),
        text,
        tone: tone.into(),
        quote: best.text.clone(),
        by_ai: false,
        by: Some(g.name.clone()),
    };
    Some((h, best.take.story() + if g.signing { 3 } else { 0 }))
}
