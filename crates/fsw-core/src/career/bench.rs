//! The bench during a live match: a word with the staff sitting by the
//! manager (the assistant, a coach, the physio...) and with the substitutes
//! (warm up, are you ready, a word before you go on). The rules read the
//! match and decide what each person knows and how a word lands; the AI,
//! when it is on, only puts it into their own words.

use serde::{Deserialize, Serialize};

use super::live::LiveSession;
use super::teamtalk::{self, Said};
use super::Career;
use crate::matchsim::engine::{LiveSnapshot, Shout};
use crate::matchsim::MatchPlayer;
use crate::model::{Id, Position, StaffRole, World};
use crate::talk::prompt::{self, Prompt};
use crate::talk::{voice, Who};

/// Someone on the bench.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct BenchPerson {
    pub who: Who,
    pub name: String,
    /// "Assistant manager", "Physio", or the player's position.
    pub role: String,
    /// For a substitute: position, shirt number and condition (0 to 1).
    pub position: Option<Position>,
    pub number: Option<u8>,
    pub condition: Option<f32>,
    /// Minutes warming up, while he is.
    pub warming: Option<u16>,
    /// Fully warm.
    pub ready: bool,
    /// Has had his word before going on.
    pub briefed: bool,
    /// How he feels, in a few words (substitutes).
    pub mood: Option<String>,
}

/// Which 3D dugout station a matchday bench staff member occupies.
pub fn staff_station(role: StaffRole) -> &'static str {
    match role {
        StaffRole::AssistantManager => "assistant",
        StaffRole::HeadPhysio | StaffRole::Physio => "physio",
        StaffRole::HeadPerformanceAnalyst | StaffRole::Analyst => "analyst",
        _ => "coach",
    }
}

/// The staff who sit on the bench for a given club: the assistant, the best
/// first-team coach, set-piece coach, goalkeeping coach, fitness coach or
/// sports scientist, physio and analyst, whoever the club has.
pub fn staff_on_bench_for_club(world: &World, club_id: Id) -> Vec<(Id, StaffRole)> {
    use StaffRole::*;
    let groups: [&[StaffRole]; 7] = [
        &[AssistantManager],
        &[Coach],
        &[SetPieceCoach],
        &[GoalkeepingCoach],
        &[FitnessCoach, SportsScientist, HeadOfSportsScience],
        &[HeadPhysio, Physio],
        &[HeadPerformanceAnalyst, Analyst],
    ];
    let mut out = Vec::new();
    for g in groups {
        let best = world.club_staff(club_id).filter(|s| g.contains(&s.role)).max_by_key(|s| {
            (
                g.iter().position(|r| *r == s.role).map(|i| 9 - i).unwrap_or(0),
                u16::from(s.attributes.coaching) + u16::from(s.attributes.tactical) + u16::from(s.attributes.set_pieces) + u16::from(s.attributes.medical),
            )
        });
        if let Some(s) = best {
            out.push((s.id, s.role));
        }
    }
    out
}

/// The staff who sit on the bench: the assistant, the best first-team
/// coach, the goalkeeping coach, a fitness coach or sports scientist, the
/// physio and an analyst, whoever the club has.
pub fn staff_on_bench(world: &World, career: &Career) -> Vec<(Id, StaffRole)> {
    staff_on_bench_for_club(world, career.club_id)
}

fn free_subs(session: &LiveSession) -> Vec<MatchPlayer> {
    let snap = session.snapshot();
    let side = session.side();
    let used: Vec<Id> = snap.players.iter().filter(|p| usize::from(p.team) == side).map(|p| p.id).collect();
    session.sheets()[side].bench.iter().filter(|p| !used.contains(&p.id)).cloned().collect()
}

fn mood_words(m: i8) -> &'static str {
    match m {
        i8::MIN..=-40 => "unhappy",
        -39..=-12 => "a bit fed up",
        -11..=15 => "settled",
        16..=45 => "happy",
        _ => "flying",
    }
}

/// Everyone on the bench now: staff first, then the substitutes still free.
pub fn bench(world: &World, career: &Career, session: &LiveSession) -> Vec<BenchPerson> {
    let snap = session.snapshot();
    let side = session.side();
    let mut out: Vec<BenchPerson> = staff_on_bench(world, career)
        .into_iter()
        .map(|(id, role)| BenchPerson {
            who: Who::Staff(id),
            name: crate::talk::name(world, career, Who::Staff(id)),
            role: role.title().to_string(),
            position: None,
            number: None,
            condition: None,
            warming: None,
            ready: false,
            briefed: false,
            mood: None,
        })
        .collect();
    for p in free_subs(session) {
        let prep = snap.bench_prep.iter().find(|b| usize::from(b.team) == side && b.player == p.id);
        out.push(BenchPerson {
            who: Who::Player(p.id),
            name: crate::talk::name(world, career, Who::Player(p.id)),
            role: format!("{:?}", p.natural_position),
            position: Some(p.natural_position),
            number: Some(p.number),
            condition: Some(p.condition),
            warming: prep.and_then(|b| b.warming),
            ready: prep.is_some_and(|b| b.ready),
            briefed: prep.is_some_and(|b| b.briefed.is_some()),
            mood: Some(mood_words(career.talk.mood(p.id)).to_string()),
        });
    }
    out
}

/// What the manager is asking.
#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum Ask {
    /// A staff member's read of the game, on a topic.
    Advice,
    WarmUp,
    SitDown,
    /// "Are you ready?"
    Ready,
    /// A word before he goes on.
    Brief,
    /// Anything else.
    Chat,
}

/// What a staff member is asked about.
#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum Topic {
    General,
    Subs,
    Shape,
    Fitness,
    Opponent,
    Keeper,
}

fn has(t: &str, words: &[&str]) -> bool {
    words.iter().any(|w| t.contains(w))
}

/// Reads what a line to a substitute asks for.
pub fn read_sub_ask(text: &str) -> Ask {
    let t = format!(" {} ", text.to_lowercase());
    if has(&t, &["sit down", "sit back", "stop warming", "take a seat", "not yet", "cool down"]) {
        Ask::SitDown
    } else if has(
        &t,
        &[
            "going on",
            "you're on",
            "youre on",
            "you are on",
            "coming on",
            "bring you on",
            "putting you on",
            "when you go",
            "when you get on",
            "i need you to",
            "i need a",
            "i want you to",
            "go out and",
            "go on and",
            "get out there",
        ],
    ) {
        Ask::Brief
    } else if has(&t, &["warm up", "warm-up", "warming up", "get warm", "loosen", "start stretching", "get stripped", "get changed"]) {
        Ask::WarmUp
    } else if has(&t, &["ready", "how do you feel", "how are you feeling", "how're you feeling", "feeling ok", "you good", "you alright", "fit to go", "sharp"])
    {
        Ask::Ready
    } else {
        Ask::Chat
    }
}

/// Reads what a staff member is being asked about; the role sets the topic
/// when the question is general.
pub fn read_topic(text: &str, role: StaffRole) -> Topic {
    let t = format!(" {} ", text.to_lowercase());
    let topic = if has(&t, &["sub", "change", "bring on", "bench", "who should", "who'd you", "replace", "fresh legs"]) {
        Topic::Subs
    } else if has(&t, &["tired", "legs", "fitness", "fit ", "injur", "knock", "energy", "fatigue", "hamstring", "cramp"]) {
        Topic::Fitness
    } else if has(&t, &["keeper", "goalkeeper", " gk "]) {
        Topic::Keeper
    } else if has(&t, &[" they ", " them ", " their ", "opponent", "opposition", "the other team"]) {
        Topic::Opponent
    } else if has(&t, &["shape", "tactic", "formation", "press", "defend", "defence", "defense", "attack", "midfield", "width", "instruction", "system"]) {
        Topic::Shape
    } else {
        Topic::General
    };
    if topic != Topic::General {
        return topic;
    }
    use StaffRole::*;
    match role {
        Physio | HeadPhysio | FitnessCoach | SportsScientist | HeadOfSportsScience => Topic::Fitness,
        GoalkeepingCoach => Topic::Keeper,
        Analyst | HeadPerformanceAnalyst => Topic::Opponent,
        Coach => Topic::Shape,
        _ => Topic::General,
    }
}

fn first_name(world: &World, career: &Career, id: Id) -> String {
    let n = crate::talk::name(world, career, Who::Player(id));
    n.split_whitespace().last().unwrap_or(&n).to_string()
}

/// The best free substitute for a position, by ability there and condition.
fn best_for(subs: &[MatchPlayer], pos: Position) -> Option<&MatchPlayer> {
    subs.iter().filter(|p| (pos == Position::GK) == (p.natural_position == Position::GK)).max_by(|a, b| {
        let f = |p: &MatchPlayer| {
            let base = f32::from(crate::worldgen::ability_for(pos, &p.attributes));
            (base - if p.natural_position == pos { 0.0 } else { 6.0 }) * (0.5 + 0.5 * p.condition)
        };
        f(a).total_cmp(&f(b))
    })
}

fn is_forward(p: Position) -> bool {
    use Position::*;
    matches!(p, ST | LW | RW | AM)
}

/// What a staff member can tell from the match so far on a topic, as short
/// plain facts. A poor judge of the game sees less.
pub fn read_game(world: &World, career: &Career, session: &LiveSession, staff: Id, topic: Topic) -> Vec<String> {
    read_game_at(world, career, session, staff, topic, None)
}

pub fn read_game_at(world: &World, career: &Career, session: &LiveSession, staff: Id, topic: Topic, at_frame: Option<u32>) -> Vec<String> {
    let snap: LiveSnapshot = session.snapshot_at(at_frame);
    let side = session.side();
    let (us, them) = (&snap.stats[side], &snap.stats[1 - side]);
    let diff = i32::from(snap.score[side]) - i32::from(snap.score[1 - side]);
    let minute = snap.minute;
    let left = 90i32 - i32::from(minute);
    let mine: Vec<_> = snap.players.iter().filter(|p| usize::from(p.team) == side && p.on_pitch).collect();
    let subs = free_subs(session);
    let name = |id: Id| first_name(world, career, id);
    let mut facts: Vec<String> = Vec::new();
    let score_fact = || match diff.signum() {
        1 if left > 0 => format!("we're {} up with about {left} minutes to go", diff),
        1 => "we're ahead".to_string(),
        -1 if left > 0 => format!("we're {} down with about {left} minutes left", -diff),
        -1 => "we're behind".to_string(),
        _ if minute == 0 => "it's still nil-nil, nothing's happened yet".to_string(),
        _ => format!("it's level at {}-{}", snap.score[side], snap.score[1 - side]),
    };
    let analyst = world.staff.iter().find(|s| s.id == staff).is_some_and(|s| super::analyst::is_analyst(s.role));
    let chances = || {
        if minute < 10 {
            None
        } else if !analyst {
            // Everyone else judges chances by eye, not by the model's numbers.
            Some(
                if them.xg > us.xg + 0.5 {
                    "they've had the better chances"
                } else if us.xg > them.xg + 0.5 {
                    "we're creating the better chances"
                } else {
                    "there's not much in it on chances"
                }
                .to_string(),
            )
        } else if them.xg > us.xg + 0.5 {
            Some(format!("they've had the better chances ({:.1} xG to our {:.1})", them.xg, us.xg))
        } else if us.xg > them.xg + 0.5 {
            Some(format!("we're creating more ({:.1} xG to their {:.1})", us.xg, them.xg))
        } else {
            Some(format!("there's not much in it on chances ({:.1} to {:.1} xG)", us.xg, them.xg))
        }
    };
    // Tiered fatigue: <= 65% (or overdrafting) is urgent; <= 72% after 60' warrants fresh legs (U4.2).
    let tired_bar: f32 = if minute >= 60 { 0.72 } else { 0.65 };
    let mut tired: Vec<_> = mine
        .iter()
        .filter(|p| p.position != Position::GK && (p.fitness <= tired_bar || p.overdrafting))
        .collect();
    tired.sort_by(|a, b| a.fitness.total_cmp(&b.fitness).then(a.energy.total_cmp(&b.energy)));
    let sub_fact = || -> Option<String> {
        if snap.subs_used[side] >= snap.max_subs {
            return Some("we've no changes left".into());
        }
        // 1. Injured player always comes off first.
        if let Some(inj) = mine.iter().find(|p| p.injured) {
            return Some(match best_for(&subs, inj.position) {
                Some(b) => format!("{} is carrying a knock — get {} on for him straight away", name(inj.id), name(b.id)),
                None => format!("{} is carrying a knock and needs to come off", name(inj.id)),
            });
        }
        // 2. Fatigued / overdrafting outfielder.
        if let Some(t) = tired.first() {
            let pos = t.position;
            let pct = (t.fitness * 100.0).round();
            let urgency = if t.fitness <= 0.62 || t.overdrafting { "running on empty" } else { "tiring" };
            return Some(match best_for(&subs, pos) {
                Some(b) => format!("{} is {urgency} ({pct}% fitness); {} could come on for fresh legs", name(t.id), name(b.id)),
                None => format!("{} is {urgency} ({pct}% fitness) — worth bringing fresh legs on", name(t.id)),
            });
        }
        // 3. Chasing a goal from 55'.
        if diff < 0 && minute >= 55 {
            if let Some(f) =
                subs.iter().filter(|p| is_forward(p.natural_position)).max_by_key(|p| crate::worldgen::ability_for(p.natural_position, &p.attributes))
            {
                let weakest = mine.iter().filter(|p| !is_forward(p.position) && p.position != Position::GK).min_by(|a, b| a.rating.total_cmp(&b.rating));
                return Some(match weakest {
                    Some(w) => format!("we need a goal: {} on for {} would give us more up front", name(f.id), name(w.id)),
                    None => format!("we need a goal: get {} on", name(f.id)),
                });
            }
        }
        // 4. Cruising by 3+ from 70' (rest a key player) or protecting a lead from 72'.
        if diff >= 3 && minute >= 70 {
            if let Some(star) = mine.iter().filter(|p| p.position != Position::GK).min_by(|a, b| a.fitness.total_cmp(&b.fitness)) {
                if let Some(b) = best_for(&subs, star.position) {
                    return Some(format!("game's won — we can rest {} ({}% fitness) and give {} minutes", name(star.id), (star.fitness * 100.0).round(), name(b.id)));
                }
            }
        }
        if diff > 0 && minute >= 72 {
            if let Some(d) = subs.iter().filter(|p| matches!(p.natural_position, Position::CB | Position::DM)).max_by_key(|p| p.attributes.tackling) {
                return Some(format!("to see it out, {} would shore us up", name(d.id)));
            }
        }
        // 5. Poor outfielder from 35'.
        if let Some(r) =
            mine.iter().filter(|p| p.position != Position::GK && minute >= 35).min_by(|a, b| a.rating.total_cmp(&b.rating)).filter(|p| p.rating < 6.3)
        {
            return Some(format!("{} is having a poor game ({:.1}); worth thinking about", name(r.id), r.rating));
        }
        // 6. Late game (75'+) with unused subs: always recommend fresh legs for the most fatigued outfielder.
        if minute >= 75 {
            if let Some(low) = mine.iter().filter(|p| p.position != Position::GK).min_by(|a, b| a.fitness.total_cmp(&b.fitness)) {
                let pct = (low.fitness * 100.0).round();
                return Some(match best_for(&subs, low.position) {
                    Some(b) => format!("late on with subs left — {} is down to {pct}% fitness; {} would give us fresh legs", name(low.id), name(b.id)),
                    None => format!("late on with subs left — {} ({pct}% fitness) is the most fatigued outfielder", name(low.id)),
                });
            }
        }
        Some("everyone's still sharp enough; I'd hold the changes for now".into())
    };
    // Smart yellow-card risk (U4.2): defenders/DMs on a yellow are high risk; strikers/wingers rarely get a 2nd yellow unless hot-headed/dirty.
    let booked = || {
        mine.iter()
            .filter(|p| p.yellow > 0 && p.position != Position::GK)
            .find(|p| {
                let is_def = matches!(p.position, Position::CB | Position::DM | Position::LB | Position::RB);
                let is_mid = matches!(p.position, Position::CM);
                let dirty_or_hot = world.player(p.id).is_some_and(|x| x.hidden.dirtiness >= 70 || x.hidden.personality.temperament <= 35);
                is_def || (is_mid && (dirty_or_hot || p.fitness < 0.70)) || dirty_or_hot
            })
            .map(|p| format!("{} is on a yellow in a high-tackle role — one late challenge and we're down to ten", name(p.id)))
    };
    let suggestion = || snap.suggestions[side].first().map(|s| s.text.trim_end_matches('.').to_string());
    match topic {
        Topic::General => {
            facts.push(score_fact());
            facts.extend(chances());
            facts.extend(suggestion());
            facts.extend(sub_fact());
        }
        Topic::Subs => {
            facts.extend(sub_fact());
            facts.extend(booked());
            let warm: Vec<String> = snap.bench_prep.iter().filter(|b| usize::from(b.team) == side && b.warming.is_some()).map(|b| name(b.player)).collect();
            if !warm.is_empty() {
                facts.push(format!("{} warming up already", warm.join(" and ") + if warm.len() == 1 { " is" } else { " are" }));
            }
        }
        Topic::Shape => {
            facts.extend(suggestion());
            let total = (us.possession + them.possession).max(1.0);
            if minute >= 10 {
                facts.push(format!("we've had {:.0}% of the ball", 100.0 * us.possession / total));
            }
            if let Some(b) = mine.iter().filter(|_| minute >= 15).max_by(|a, b| a.rating.total_cmp(&b.rating)) {
                facts.push(format!("{} is our best player so far ({:.1})", name(b.id), b.rating));
            }
            facts.extend(chances());
        }
        Topic::Fitness => {
            for p in tired.iter().take(2) {
                let extra = if p.overdrafting { ", overdrafting" } else { "" };
                facts.push(format!("{} is at {}% fitness ({}% energy{})", name(p.id), (p.fitness * 100.0).round(), (p.energy * 100.0).round(), extra));
            }
            for p in mine.iter().filter(|p| p.overdrafting && p.fitness > tired_bar).take(1) {
                facts.push(format!("{} is redlining on empty energy ({}% fitness)", name(p.id), (p.fitness * 100.0).round()));
            }
            if tired.is_empty() && !mine.iter().any(|p| p.overdrafting) {
                facts.push("everyone's holding up physically".into());
            }
            for p in mine.iter().filter(|p| p.injured) {
                facts.push(format!("{} is carrying a knock", name(p.id)));
            }
            if let Some(p) = subs.iter().find(|p| p.condition < 0.85) {
                facts.push(format!("{} on the bench isn't fully fit ({}%)", name(p.id), (p.condition * 100.0).round()));
            }
            facts.extend(booked());
        }
        Topic::Opponent => {
            if minute < 5 {
                facts.push("too early to say much about them".into());
            } else {
                facts.push(format!("they've had {} shots, {} on target", them.shots, them.on_target));
                facts.extend(chances());
                if them.corners >= 5 {
                    facts.push(format!("they've won {} corners; we need to be switched on at set pieces", them.corners));
                }
                if them.fouls >= 8 {
                    facts.push(format!("they've given away {} fouls; they're trying to break up our rhythm", them.fouls));
                }
            }
        }
        Topic::Keeper => {
            if let Some(gk) = mine.iter().find(|p| p.position == Position::GK) {
                facts.push(format!("{} has a {:.1} rating so far", name(gk.id), gk.rating));
                if gk.injured || gk.rating < 5.5 {
                    if let Some(g) = subs.iter().find(|p| p.natural_position == Position::GK) {
                        facts.push(format!("{} is struggling — {} is ready on the bench if we need to switch keepers", name(gk.id), name(g.id)));
                    }
                } else {
                    facts.push(format!("{} is doing fine in goal, no reason to touch the keeper", name(gk.id)));
                }
            }
            facts.push(format!("they've had {} on target and scored {}", them.on_target, snap.score[1 - side]));
        }
    }
    // Set-piece specialist observations when on the bench.
    let staff_rec = world.staff.iter().find(|s| s.id == staff);
    if staff_rec.is_some_and(|s| s.role == StaffRole::SetPieceCoach || s.attributes.set_pieces >= 68) {
        let our_corners = snap.stats[side].corners;
        if our_corners >= 4 {
            facts.push(format!("we've won {our_corners} corners — keep attacking the near post and second balls"));
        } else if them.corners >= 4 {
            facts.push(format!("they've had {} corners; stay disciplined on our set-piece marking", them.corners));
        }
    }
    // A poor reader of the game only picks up the obvious and leans on his
    // own preferred style rather than what the pitch is actually showing.
    let judge = staff_rec.map(|s| (u16::from(s.attributes.tactical) + u16::from(s.attributes.judging_ability)) / 2).unwrap_or(50);
    if judge < 45 {
        if let Some(s) = staff_rec {
            let bias = match s.preferred_style {
                crate::model::PlayingStyle::Pressing => "instinct says press them harder and get in their faces",
                crate::model::PlayingStyle::Direct => "instinct says get it forward quicker and play off the second ball",
                crate::model::PlayingStyle::Counter => "instinct says drop deeper and hit them on the break",
                crate::model::PlayingStyle::Possession => "instinct says slow it down and keep hold of the ball",
                crate::model::PlayingStyle::Balanced => "instinct says keep our shape and stick to basics",
            };
            facts.insert(0, bias.into());
        }
    }
    let keep = if judge < 40 {
        1
    } else if judge < 60 {
        2
    } else {
        3
    };
    facts.dedup();
    facts.truncate(keep);
    facts
}

fn hash(s: &str) -> u64 {
    s.bytes().fold(0xcbf2_9ce4_8422_2325u64, |h, b| (h ^ u64::from(b)).wrapping_mul(0x100_0000_01b3))
}

fn pick<'a>(opts: &[&'a str], h: u64) -> &'a str {
    opts[(h % opts.len() as u64) as usize]
}

fn v(x: u8) -> i32 {
    if x == 0 {
        50
    } else {
        i32::from(x)
    }
}

/// A staff member's answer when no AI is connected: the facts, said in the
/// way he talks (blunt, hesitant, chatty or measured).
pub fn staff_classic(world: &World, staff: Id, facts: &[String], seed: &str) -> String {
    let h = hash(seed);
    let Some(s) = world.staff.iter().find(|s| s.id == staff) else { return facts.join(". ") };
    let p = &s.personality;
    let (open, close): (&[&str], &[&str]) = if v(p.self_confidence) >= 65 || v(p.independence) >= 70 {
        (&["Straight up, boss:", "I'll be blunt.", "Right."], &["That's what I'd do.", "Your call, but I'm sure of it.", ""])
    } else if v(p.self_confidence) < 40 {
        (&["I might be wrong, but", "Hard to say, gaffer, but", "Er, from here,"], &["Just my view.", "If that helps.", ""])
    } else if v(p.extroversion) >= 65 {
        (&["Ah, boss, funny you ask!", "Here's what I'm seeing,", "Listen,"], &["Come on, we've got this!", "Let's go!", ""])
    } else {
        (&["From what I've seen,", "My read is", "Okay."], &["", "Let's see how it goes.", ""])
    };
    let mut body: Vec<String> = facts.iter().map(|f| f.trim_end_matches('.').to_string()).collect();
    if let Some(first) = body.first_mut() {
        let mut c = first.chars();
        if let Some(ch) = c.next() {
            *first = ch.to_uppercase().collect::<String>() + c.as_str();
        }
    }
    let joined = if body.is_empty() { "nothing much to add yet".to_string() } else { body.join(". ") };
    let o = pick(open, h);
    let c = pick(close, h.rotate_left(17));
    let mid = if o.ends_with(',') || o.ends_with("but") { format!("{o} {}", joined.to_lowercase_first()) } else { format!("{o} {joined}") };
    format!("{mid}.{}", if c.is_empty() { String::new() } else { format!(" {c}") })
}

trait LowerFirst {
    fn to_lowercase_first(&self) -> String;
}

impl LowerFirst for String {
    fn to_lowercase_first(&self) -> String {
        let mut c = self.chars();
        match c.next() {
            Some(ch) => ch.to_lowercase().collect::<String>() + c.as_str(),
            None => String::new(),
        }
    }
}

/// What a substitute knows about himself: warm-up, condition, mood, the
/// score and whether he is likely to come on.
pub fn sub_state(world: &World, career: &Career, session: &LiveSession, player: Id) -> Vec<String> {
    let snap = session.snapshot();
    let side = session.side();
    let mut out = Vec::new();
    let prep = snap.bench_prep.iter().find(|b| usize::from(b.team) == side && b.player == player);
    match prep.and_then(|b| b.warming) {
        Some(m) if prep.is_some_and(|b| b.ready) => out.push(format!("he has been warming up for {m} minutes and is fully loose")),
        Some(m) => out.push(format!("he started warming up {m} minute(s) ago and is not fully loose yet")),
        None => out.push("he has been sitting on the bench, not warmed up".into()),
    }
    if let Some(p) = session.sheets()[side].bench.iter().find(|p| p.id == player) {
        if p.condition < 0.85 {
            out.push(format!("he is not fully fit ({}%)", (p.condition * 100.0).round()));
        }
    }
    out.push(format!("he is {} at the club", mood_words(career.talk.mood(player))));
    let ambition = world.player(player).map(|p| v(p.hidden.personality.ambition)).unwrap_or(50);
    if ambition >= 70 && career.talk.mood(player) < 0 {
        out.push("he feels he should have started".into());
    }
    out.push(format!("the score is {}-{} after {} minutes", snap.score[side], snap.score[1 - side], snap.minute));
    out
}

/// A substitute's answer when no AI is connected, by what was asked and who
/// he is.
pub fn sub_classic(world: &World, career: &Career, session: &LiveSession, player: Id, ask: Ask, tone: Option<Shout>, seed: &str) -> String {
    let snap = session.snapshot();
    let side = session.side();
    let h = hash(&format!("{seed}|{}|{player}", snap.frame));
    let prep = snap.bench_prep.iter().find(|b| usize::from(b.team) == side && b.player == player);
    let warm = prep.and_then(|b| b.warming);
    let ready = prep.is_some_and(|b| b.ready);
    let p = world.player(player);
    let pers = p.map(|p| p.hidden.personality.clone()).unwrap_or_default();
    let unhappy = career.talk.mood(player) < -12;
    let hot = v(pers.temperament) < 35 || v(pers.impulsiveness) > 70;
    let nervous = v(pers.self_confidence) < 35 || v(pers.pressure) < 35;
    let chatty = v(pers.extroversion) >= 62;
    let opts: &[&str] = match ask {
        Ask::WarmUp if warm.is_some() => {
            &["[already jogging] Already on it, boss.", "I'm warm, gaffer. Just say the word.", "[stretching] Been going a while now."]
        }
        Ask::WarmUp if unhappy && hot => &["[sighs, peels off his bib] Finally.", "About time.", "[gets up slowly] Right."],
        Ask::WarmUp if chatty => &["[jumps up] Let's go! Watch this, boss.", "Yes! Been waiting all game for that.", "[grinning] Engine's running, gaffer."],
        Ask::WarmUp if nervous => &["[swallows] Okay. Okay, yeah.", "[gets up quickly] Yes, boss.", "Right, going now."],
        Ask::WarmUp => &["[gets up] On it, boss.", "Yes, gaffer.", "[pulls off his tracksuit top] Going now."],
        Ask::SitDown if unhappy || hot => &["[stops, glares] Seriously?", "[sits down hard] Fine.", "[muttering] Warmed up for nothing."],
        Ask::SitDown => &["[sits back down] No problem, boss.", "Okay, I'll stay loose.", "[nods] Whenever you need me."],
        Ask::Ready if ready && nervous => {
            &["[bouncing on his toes] I think so. Yeah. I'm ready.", "Ready, boss. Bit nervous, but ready.", "[deep breath] Yes."]
        }
        Ask::Ready if ready => &["Ready, boss. Put me on.", "[nods] Good to go.", "Legs are good. Just say when."],
        Ask::Ready if warm.is_some() => {
            &["Couple more minutes, boss. Still tight.", "Nearly. Give me a few more sprints.", "[stretching a hamstring] Getting there."]
        }
        Ask::Ready if hot || unhappy => &["Ready? I've been sat here all game.", "[shrugs] Haven't warmed up, have I?", "Let me warm up first and I will be."],
        Ask::Ready => &["I'd need to warm up first, boss.", "Not warm yet, gaffer. Want me to start?", "Cold, boss. Give me five minutes."],
        Ask::Brief => match tone {
            Some(Shout::DemandMore) if nervous => &["[looks down] Yes, boss. I'll try.", "[quietly] Okay. I won't let you down.", "[nods quickly] Understood."],
            Some(Shout::DemandMore) if hot && unhappy => {
                &["[jaw set] I'll show you what I should've been doing all game.", "Should've started me then.", "[tight-lipped] Fine."]
            }
            Some(Shout::DemandMore) => &["[nods hard] I'll give you everything.", "You'll get it, boss.", "[fist clenched] Leave it to me."],
            Some(Shout::CalmDown) => &["Keep it simple, stay calm. Got it.", "[breathes out] No silly stuff. Understood.", "Composure. Yes, boss."],
            Some(Shout::Focus) => &["Hold my position, do my job. Got it.", "[points to his head] Switched on, boss.", "Shape first. Understood."],
            Some(Shout::FireUp) => &["[slaps his chest] I'll get into them.", "They'll know I'm on, boss.", "Every ball. Let's go."],
            Some(Shout::Praise) => &["[grins] Thanks, boss. I won't waste it.", "Means a lot, gaffer.", "[nods] I'll repay you."],
            _ if nervous => &["[nervous smile] Okay. Okay, let's go.", "Thanks, boss. I needed that.", "[breathes] Right. Yes."],
            _ => &["Let's go, boss.", "[high-fives the coach] Ready.", "I'll make a difference, you'll see."],
        },
        Ask::Advice | Ask::Chat => {
            if unhappy && hot {
                &["[arms folded] I just want to play, boss.", "[not looking at you] Mm.", "Whatever you say."]
            } else if chatty {
                &[
                    "[leaning over] Their left back can't turn, boss. Put me on and I'll show you.",
                    "Big crowd today, eh? Love it.",
                    "[grinning] Bench is comfy, but I'd rather be out there.",
                ]
            } else if nervous {
                &["[quietly] Yes, boss.", "[nods] Okay.", "I'm here if you need me."]
            } else {
                &["Whatever you need, boss.", "[watching the game] We're nearly there.", "I'm ready when you are."]
            }
        }
    };
    pick(opts, h).to_string()
}

/// The prompt for a bench conversation. `facts` is what the rules decided
/// he knows; the model only words it.
#[allow(clippy::too_many_arguments)]
pub fn bench_prompt(
    world: &World,
    career: &Career,
    session: &LiveSession,
    who: Who,
    ask: Ask,
    facts: &[String],
    landed: &str,
    text: &str,
    history: &[(bool, String)],
) -> Prompt {
    bench_prompt_at_with_options(world, career, session, who, ask, facts, landed, text, history, None, None, None)
}

#[allow(clippy::too_many_arguments)]
pub fn bench_prompt_at(
    world: &World,
    career: &Career,
    session: &LiveSession,
    who: Who,
    ask: Ask,
    facts: &[String],
    landed: &str,
    text: &str,
    history: &[(bool, String)],
    at_frame: Option<u32>,
) -> Prompt {
    bench_prompt_at_with_options(world, career, session, who, ask, facts, landed, text, history, None, None, at_frame)
}

/// Like [`bench_prompt`], respecting `budget` and `history_turns` so live-match
/// 2K–4K local windows trim earlier lines and extra observations cleanly.
#[allow(clippy::too_many_arguments)]
pub fn bench_prompt_with_options(
    world: &World,
    career: &Career,
    session: &LiveSession,
    who: Who,
    ask: Ask,
    facts: &[String],
    landed: &str,
    text: &str,
    history: &[(bool, String)],
    budget: Option<u32>,
    history_turns: Option<u32>,
) -> Prompt {
    bench_prompt_at_with_options(world, career, session, who, ask, facts, landed, text, history, budget, history_turns, None)
}

#[allow(clippy::too_many_arguments)]
pub fn bench_prompt_at_with_options(
    world: &World,
    career: &Career,
    session: &LiveSession,
    who: Who,
    ask: Ask,
    facts: &[String],
    landed: &str,
    text: &str,
    history: &[(bool, String)],
    budget: Option<u32>,
    history_turns: Option<u32>,
    at_frame: Option<u32>,
) -> Prompt {
    let snap = session.snapshot_at(at_frame);
    let side = session.side();
    let [home, away] = session.sheets();
    let (us, them) = if side == 0 { (&home.name, &away.name) } else { (&away.name, &home.name) };
    let story = teamtalk::match_story_at(world, career, session, at_frame);
    let name = crate::talk::name(world, career, who);
    let mut fact_vec: Vec<String> = facts.to_vec();
    let mut lines: Vec<(String, String)> = history
        .iter()
        .map(|(theirs, t)| (if *theirs { name.clone() } else { "Manager".to_string() }, crate::talk::fresh::theirs(&[(true, t.clone())]).remove(0)))
        .collect();
    if let Some(ht) = history_turns {
        let keep = (ht as usize).min(lines.len());
        let drop_n = lines.len().saturating_sub(keep);
        lines.drain(..drop_n);
    }
    let user = format!("The manager now says: \"{}\"", crate::talk::mentions::plain(text.trim()));
    let recall = super::sideline::direct_recall(career, who);
    let persona_card = prompt::persona(world, career, who);
    let voice_card = voice::line(&voice::of(world, career, who));
    let assemble = |fv: &[String], lv: &[(String, String)]| {
        let mut system = format!(
            "Scene: the {us} bench during the match against {them}, {}-{} after {} minutes. {} {story}\nYou are {name}. {persona_card} {voice_card}\n",
            snap.score[side],
            snap.score[1 - side],
            snap.minute,
            session.occasion_line(),
        );
        match who {
            Who::Staff(_) => system.push_str(
                "You sit next to the manager in the dugout. He leans over to ask you something. Answer in one to three short spoken sentences, over the noise of the crowd, in your own way. Never suggest substituting a healthy goalkeeper unless he is injured or playing catastrophically (< 5.5). Use only these observations of yours, and do not invent others: ",
            ),
            _ => system.push_str("You are a substitute on the bench. The manager talks to you. Answer as yourself in one or two short spoken sentences; you may start with a short action in square brackets. What you know: "),
        }
        system.push_str(&fv.join("; "));
        system.push_str(&recall);
        system.push('.');
        if !landed.is_empty() {
            system.push_str(&format!(" What happens has been decided: \"{landed}\" Match it."));
        }
        if ask == Ask::Ready {
            system.push_str(" He asks if you're ready: answer directly from what you know about your warm-up and fitness.");
        }
        system.push_str(
            " Answer the manager's newest question itself: pick the observations that fit it, not all of them. Talk like real football people: natural, specific, never generic, and avoid filler openers like 'Honestly'. No narration outside brackets, no lists. Never mention being an AI.",
        );
        system.push_str(&crate::talk::fresh::transcript_with_limit("Earlier on the bench in this match", lv, history_turns.map(|n| n as usize)));
        crate::talk::grounding::with_rule(system)
    };
    let mut system = assemble(&fact_vec, &lines);
    if let Some(limit) = budget {
        let limit = limit.max(600);
        while prompt::estimate(&system) + prompt::estimate(&user) + 24 > limit {
            if !lines.is_empty() {
                lines.remove(0);
            } else if fact_vec.len() > 2 {
                fact_vec.pop();
            } else {
                break;
            }
            system = assemble(&fact_vec, &lines);
        }
    }
    let tokens = prompt::estimate(&system) + prompt::estimate(&user);
    Prompt { system, history: Vec::new(), user, tokens, big: false }
}

/// Cleans a model's bench reply to one speaker's words.
pub fn parse_bench(text: &str, name: &str) -> Option<Said> {
    let r = teamtalk::parse_reply(text, &[name.to_string()]);
    let words: Vec<String> = r.into_iter().map(|s| s.text).collect();
    let joined = words.join(" ");
    let t = joined.trim();
    if t.is_empty() {
        None
    } else {
        Some(Said { speaker: Some(name.to_string()), text: t.chars().take(400).collect() })
    }
}

/// Facts a staff member has not already said in this chat (by the earlier
/// lines in `history`); when everything has been said, one line saying
/// nothing has changed. Keeps the classic replies from repeating.
pub fn unsaid(facts: Vec<String>, history: &[(bool, String)]) -> Vec<String> {
    if !crate::talk::fresh::on() {
        return facts;
    }
    let earlier = crate::talk::fresh::theirs(history).join(" ").to_lowercase();
    let n = facts.len();
    let left: Vec<String> = facts.into_iter().filter(|f| !earlier.contains(&f.to_lowercase())).collect();
    if left.is_empty() && n > 0 {
        return vec!["nothing much has changed since I last said".to_string()];
    }
    left
}
