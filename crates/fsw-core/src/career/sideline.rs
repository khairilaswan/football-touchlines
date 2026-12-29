//! Match conversations. The game selects facts and actions. The optional
//! language model supplies a short line and proposes a plausible reaction.
use super::{bench, confront, live::LiveSession, supporters, teamtalk, Career};
use crate::matchsim::engine::{MatchCommand, Shout};
use crate::model::{Id, World};
use crate::tactics::PlayerOrder;
use crate::talk::{self, memory, relations, Who};
use serde::{Deserialize, Serialize};
use std::sync::atomic::{AtomicU64, Ordering};

#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(tag = "kind", content = "id", rename_all = "snake_case", deny_unknown_fields)]
pub enum Listener {
    Player(Id),
    Sub(Id),
    Staff(Id),
    Referee,
    FourthOfficial,
    Supporters,
}
impl Listener {
    fn who(self, s: &LiveSession) -> Option<Who> {
        match self {
            Self::Player(id) | Self::Sub(id) => Some(Who::Player(id)),
            Self::Staff(id) => Some(Who::Staff(id)),
            Self::Referee => s.conditions().referee.map(Who::Referee),
            _ => None,
        }
    }
    fn public(self) -> Option<confront::Target> {
        match self {
            Self::Referee => Some(confront::Target::Referee),
            Self::FourthOfficial => Some(confront::Target::FourthOfficial),
            Self::Supporters => Some(confront::Target::OurFans),
            _ => None,
        }
    }
    fn same_person(self, other: Self) -> bool {
        match (self, other) {
            (Self::Player(a), Self::Sub(b)) | (Self::Sub(a), Self::Player(b)) => a == b,
            _ => self == other,
        }
    }
}

#[derive(Clone, Serialize)]
pub struct Contact {
    pub listener: Listener,
    pub name: String,
    pub role: String,
    pub blocked: Option<String>,
}
#[derive(Clone, Serialize)]
pub struct Exchange {
    pub listener: Listener,
    pub minute: u16,
    pub words: String,
    pub answer: String,
    pub effect: String,
    pub reaction: Reaction,
    pub source: &'static str,
}
#[derive(Serialize)]
pub struct Panel {
    pub contacts: Vec<Contact>,
    pub exchanges: Vec<Exchange>,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Reaction {
    Open,
    Steady,
    Guarded,
    Upset,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Intent {
    Order(PlayerOrder),
    Sub(bench::Ask),
    Check,
    Advice,
    Support,
    Praise,
    Challenge,
    Hostile,
    Question,
}
struct Reflection {
    who: Who,
    summary: String,
    trust: i32,
    respect: i32,
    mood: i32,
}
pub(crate) struct Conversations {
    // Distinguish a restarted fixture even with the same score and minute.
    serial: u64,
    revision: u64,
    exchanges: Vec<Exchange>,
    reflections: Vec<Reflection>,
}
impl Default for Conversations {
    fn default() -> Self {
        static NEXT: AtomicU64 = AtomicU64::new(1);
        Self { serial: NEXT.fetch_add(1, Ordering::Relaxed), revision: 0, exchanges: Vec::new(), reflections: Vec::new() }
    }
}
impl Conversations {
    pub(super) fn changed(&mut self) {
        self.revision += 1;
    }
    pub(super) fn settle(self, career: &mut Career) {
        for r in self.reflections {
            let kind = if r.trust < 0 {
                memory::Kind::Criticism
            } else if r.trust > 0 {
                memory::Kind::Praise
            } else {
                memory::Kind::Talk
            };
            let feel = r.trust.clamp(-4, 4) as i8;
            memory::remember(career, r.who, kind, &[Who::User], &r.summary, feel, if feel == 0 { 2 } else { 5 });
            relations::adjust(career, r.who, Who::User, r.trust, r.respect, 0);
            if let Who::Player(id) = r.who {
                career.talk.shift_mood(id, r.mood);
            }
        }
    }
    fn remember(&mut self, who: Who, intent: Intent, reaction: Reaction) {
        let summary = match intent {
            Intent::Hostile => "Berated by the manager on match day".to_owned(),
            Intent::Challenge => "Asked to raise my level during a match".into(),
            Intent::Praise => "Praised by the manager during a match".into(),
            Intent::Support => "Reassured by the manager from the touchline".into(),
            Intent::Check => "Manager checked on my legs during play".into(),
            Intent::Advice => "Manager asked for my tactical read".into(),
            Intent::Order(order) => format!("Asked to {} during play", order.label().to_lowercase()),
            Intent::Sub(bench::Ask::WarmUp) => "Sent to warm up by the manager".into(),
            Intent::Sub(bench::Ask::Brief) => "Briefed by the manager before coming on".into(),
            Intent::Sub(bench::Ask::SitDown) => "Asked to sit down after warming up".into(),
            _ => return,
        };
        let (trust, respect, mood): (i32, i32, i32) = match intent {
            Intent::Hostile => (-3, -2, -2),
            Intent::Challenge if reaction == Reaction::Guarded => (-1, 0, -1),
            Intent::Challenge => (0, 1, 0),
            Intent::Praise | Intent::Support if reaction == Reaction::Open => (2, 1, 1),
            Intent::Check | Intent::Advice => (1, 0, 0),
            _ => (0, 0, 0),
        };
        // One bounded impression per person, with the strongest moment retained.
        if let Some(r) = self.reflections.iter_mut().find(|r| r.who == who) {
            if r.summary == summary {
                return;
            }
            if trust.abs() >= r.trust.abs() {
                r.summary = summary;
            }
            r.trust = (r.trust + trust).clamp(-4, 2);
            r.respect = (r.respect + respect).clamp(-3, 2);
            r.mood = (r.mood + mood).clamp(-3, 1);
        } else {
            self.reflections.push(Reflection { who, summary, trust, respect, mood });
        }
    }
}

fn contacts(world: &World, career: &Career, s: &LiveSession) -> Vec<Contact> {
    let mut contacts = Vec::new();
    if !s.controls() || s.finished() || s.presence_guard().is_err() {
        return contacts;
    }
    let blocked = confront::voice_blocked(s, false);
    for p in s.snapshot().players.iter().filter(|p| p.on_pitch && p.team as usize == s.side()) {
        contacts.push(Contact {
            listener: Listener::Player(p.id),
            name: talk::name(world, career, Who::Player(p.id)),
            role: format!("{:?}", p.position),
            blocked: blocked.clone(),
        });
    }
    for b in bench::bench(world, career, s) {
        let (listener, bar) = match b.who {
            Who::Staff(id) => (Listener::Staff(id), None),
            Who::Player(id) => (Listener::Sub(id), blocked.clone()),
            _ => continue,
        };
        contacts.push(Contact { listener, name: b.name, role: b.role, blocked: bar });
    }
    for listener in [Listener::Referee, Listener::FourthOfficial, Listener::Supporters] {
        let target = listener.public().unwrap();
        if !target.on() {
            continue;
        }
        let name =
            if listener == Listener::Referee && !s.conditions().referee_name.is_empty() { s.conditions().referee_name.clone() } else { target.label().into() };
        contacts.push(Contact { listener, name, role: target.label().into(), blocked: confront::check(s, Some(target)).err() });
    }
    contacts
}
pub fn panel(world: &World, career: &Career, s: &LiveSession) -> Panel {
    Panel { contacts: contacts(world, career, s), exchanges: s.conversations.exchanges.clone() }
}
fn contact(world: &World, c: &Career, s: &LiveSession, listener: Listener) -> Result<Contact, String> {
    s.presence_guard()?;
    if !s.controls() || s.finished() {
        return Err("The touchline is closed.".into());
    }
    let contact = contacts(world, c, s).into_iter().find(|p| p.listener == listener).ok_or("That person is no longer available here.")?;
    if let Some(reason) = contact.blocked {
        return Err(reason);
    }
    Ok(contact)
}
fn normalized(text: &str) -> String {
    let plain: String = text.to_lowercase().chars().map(|v| if v.is_alphanumeric() { v } else { ' ' }).collect();
    format!(" {} ", plain.split_whitespace().collect::<Vec<_>>().join(" "))
}
fn read(listener: Listener, text: &str) -> Intent {
    let t = normalized(text);
    let has = |list: &[&str]| list.iter().any(|w| t.contains(&format!(" {w} ")));
    if talk::abuse::is_abusive(text) || has(&["useless", "disgrace", "pathetic", "worthless"]) {
        return Intent::Hostile;
    }
    if matches!(listener, Listener::Staff(_))
        && has(&["advice", "thoughts", "formation", "change", "press", "shape", "tactics", "subs", "substitution", "who", "what", "how", "where"])
    {
        return Intent::Advice;
    }
    if !text.contains('?') && has(&["not good enough"]) {
        return Intent::Challenge;
    }
    let uncertain = text.contains('?')
        || has(&[
            "not",
            "no",
            "don t",
            "never",
            "stop",
            "won t",
            "shouldn t",
            "dont",
            "avoid",
            "unless",
            "if",
            "instead",
            "why",
            "should",
            "would",
            "could",
            "can we",
            "can i",
            "did",
            "do you",
            "does",
            "might",
            "can t",
            "cannot",
        ]);
    if matches!(listener, Listener::Player(_)) && !uncertain && !has(&["when"]) {
        use PlayerOrder::*;
        let mut orders = [
            (PressMore, has(&["press more", "press higher", "press hard", "close them down", "push the press"])),
            (KeepItSimple, has(&["keep it simple", "simple passes", "play it safe", "one touch", "short passes"])),
            (TakeThemOn, has(&["take them on", "take him on", "dribble more"])),
            (GetForward, has(&["get forward", "push up", "join the attack"])),
            (HoldPosition, has(&["hold position", "hold your position", "hold your shape"])),
            (EaseOff, has(&["ease off", "stay on your feet"])),
            (StayBack, has(&["stay back", "sit deeper", "drop back"])),
            (ConserveEnergy, has(&["save your legs", "conserve energy", "pace yourself"])),
            (ShootOnSight, has(&["shoot on sight", "shoot more"])),
            (Clear, has(&["cancel your orders", "clear your orders"])),
        ]
        .into_iter()
        .filter(|(_, matched)| *matched);
        if let Some((order, _)) = orders.next() {
            return if orders.next().is_none() { Intent::Order(order) } else { Intent::Question };
        }
    }
    if matches!(listener, Listener::Sub(_)) && !uncertain {
        let ask = bench::read_sub_ask(text);
        if matches!(ask, bench::Ask::WarmUp | bench::Ask::SitDown | bench::Ask::Brief) {
            return Intent::Sub(ask);
        }
    }
    if has(&["tired", "legs", "feeling", "fitness", "fit", "hurt", "injured", "ready", "alright", "carry on"]) {
        return Intent::Check;
    }
    if uncertain {
        return Intent::Question;
    }
    if has(&["well done", "great job", "brilliant", "great work", "excellent", "good job", "proud of you", "thank you"]) {
        return Intent::Praise;
    }
    if has(&["trust you", "believe in you", "keep going", "chin up", "heads up", "you ve got this", "mistakes happen"]) {
        return Intent::Support;
    }
    if has(&["need more", "do better", "step up", "wake up"]) {
        return Intent::Challenge;
    }
    Intent::Question
}
fn outlook(intent: Intent, trust: i32, temper: u8, struggling: bool) -> (Reaction, Option<Reaction>) {
    use Reaction::*;
    match intent {
        Intent::Hostile => (Upset, None),
        Intent::Challenge if trust < 0 || temper < 35 || struggling => (Guarded, None),
        Intent::Support | Intent::Check if trust >= 0 || struggling => (Open, Some(Steady)),
        Intent::Praise if struggling => (Guarded, Some(Steady)),
        Intent::Praise if trust >= 0 => (Open, Some(Steady)),
        _ if trust < 0 => (Guarded, Some(Steady)),
        _ => (Steady, None),
    }
}

// Only established, shared facts about the listener can enter this channel.
fn shared_fact(world: &World, career: &Career, who: Who) -> Option<String> {
    career
        .talk
        .facts
        .iter()
        .rev()
        .find(|f| {
            f.about.contains(&who)
                && f.truth == talk::Truth::True
                && f.date.days_until(career.date) >= 0
                && matches!(f.scope, talk::Scope::Public | talk::Scope::Group(talk::Group::Dressing(_)))
                && matches!(f.topic, talk::Topic::Injury | talk::Topic::Discipline | talk::Topic::Morale)
                && [who, Who::User].into_iter().all(|p| talk::facts::knowledge(world, career, f, p).is_some_and(|k| k.confidence >= 85 && k.share_at.is_none()))
        })
        .map(|f| short(&f.text, 110))
}
pub(super) fn direct_recall(career: &Career, who: Who) -> String {
    let lines: Vec<_> = memory::top(career, who, &[Who::User], 8)
        .iter()
        .filter(|m| {
            m.w.as_slice() == [Who::User]
                && m.strength(career.date) > 0.
                && matches!(m.k, memory::Kind::Praise | memory::Kind::Criticism | memory::Kind::Talk | memory::Kind::PromiseKept | memory::Kind::PromiseBroken)
        })
        .take(2)
        .map(|m| short(&m.line(), 94))
        .collect();
    if lines.is_empty() {
        String::new()
    } else {
        format!(" Earlier with manager: {}.", lines.join(". "))
    }
}
// Bring private quick shouts and existing bench conversations into the
// same per-person memory. No raw transcript goes into career storage.
pub fn note_private(world: &World, career: &Career, s: &mut LiveSession, listener: Listener, words: &str) {
    if listener.public().is_some() || contact(world, career, s, listener).is_err() {
        return;
    }
    let Some(who) = listener.who(s) else {
        return;
    };
    let intent = read(listener, words);
    let trust = relations::get(world, career, who, Who::User).trust as i32;
    let temper = if let Who::Player(id) = who { world.player(id).map_or(50, |p| p.hidden.personality.temperament) } else { 50 };
    let struggling = matches!(who,Who::Player(id) if career.talk.mood(id) < -2);
    s.conversations.remember(who, intent, outlook(intent, trust, temper, struggling).0);
}
fn short(text: &str, n: usize) -> String {
    text.split_whitespace().collect::<Vec<_>>().join(" ").chars().take(n).collect()
}

pub struct Draft {
    pub system: String,
    pub history: Vec<(bool, String)>,
    pub user: String,
    serial: u64,
    revision: u64,
    frame: u32,
    period: u8,
    score: [u8; 2],
    view_minute: u16,
    listener: Listener,
    intent: Intent,
    default: Reaction,
    alternative: Option<Reaction>,
    fallback: String,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Line {
    reply: String,
    reaction: Reaction,
}
impl Draft {
    /// The game supplies a different reaction enum for each situation.
    /// A grammar is an inference aid. Always validate the returned line.
    pub fn schema(&self) -> serde_json::Value {
        let reactions = [Some(self.default), self.alternative].into_iter().flatten().collect::<Vec<_>>();
        serde_json::json!({
            "type": "object",
            "properties": {
                "reply": {"type":"string", "minLength":1, "maxLength":180},
                "reaction": {"type":"string", "enum":reactions}
            },
            "required":["reply","reaction"],
            "additionalProperties": false
        })
    }

    fn parse(&self, raw: &str) -> Option<Line> {
        if raw.len() > 768 {
            return None;
        }
        let raw = raw.trim();
        let json = raw.strip_prefix("```json").and_then(|s| s.strip_suffix("```")).unwrap_or(raw);
        let mut line: Line = serde_json::from_str(json).ok()?;
        if line.reaction != self.default && Some(line.reaction) != self.alternative {
            return None;
        }
        let reply = line.reply.trim();
        if reply.is_empty() || reply.chars().count() > 180 || reply.contains(['<', '>', '{', '}', '\n']) || talk::abuse::is_abusive(reply) {
            return None;
        }
        let earlier: Vec<_> = self.history.iter().filter(|(manager, _)| !manager).map(|(_, t)| t.clone()).collect();
        if earlier.iter().any(|t| t == reply) || talk::fresh::stale(reply, &earlier) {
            return None;
        }
        let known = self.system.split(|c: char| !c.is_numeric()).collect::<Vec<_>>();
        if reply.split(|c: char| !c.is_numeric()).any(|n| !n.is_empty() && !known.contains(&n)) {
            return None;
        }
        let t = normalized(reply);
        if [" final score ", " sent off ", " penalty awarded ", " substitution made ", " has been booked ", " match is over ", " i promise "]
            .iter()
            .any(|s| t.contains(s))
        {
            return None;
        }
        line.reply = reply.into();
        Some(line)
    }
}
fn player_answer(intent: Intent, p: &crate::matchsim::engine::LivePlayer, struggling: bool, reaction: Reaction, repeated: bool) -> String {
    if let Intent::Order(o) = intent {
        return match o {
            PlayerOrder::PressMore if p.yellow > 0 => "I'll close him down but stay on my feet.",
            PlayerOrder::PressMore => "I'll go as soon as he takes a touch.",
            PlayerOrder::StayBack | PlayerOrder::HoldPosition => "I'll sit in and cover the space.",
            PlayerOrder::GetForward => "I'll go beyond him when we win it back.",
            PlayerOrder::TakeThemOn => "I'll get him one against one.",
            PlayerOrder::KeepItSimple => "I'll move it on in one or two touches.",
            PlayerOrder::ShootOnSight => "I'll have a go when it opens up.",
            PlayerOrder::EaseOff => "I'll stay on my feet, boss.",
            PlayerOrder::ConserveEnergy => "I'll pick my runs.",
            _ => "Back to the plan, got it.",
        }
        .into();
    }
    if p.injured {
        return "I'm struggling with this knock, boss.".into();
    }
    if intent == Intent::Check {
        return if struggling {
            "My legs are going. I can give you another run, then I'll need help."
        } else if p.yellow > 0 {
            "I'm all right. I'll watch the tackles."
        } else {
            "Still got plenty in the tank."
        }
        .into();
    }
    if intent == Intent::Question {
        return if repeated {
            "Tell me what you want me to change, boss."
        } else if p.yellow > 0 {
            "I'm watching my tackles. What do you want me to do?"
        } else {
            "I can hear you. What do you need me to change?"
        }
        .into();
    }
    match reaction {
        Reaction::Open if struggling => "Thanks, boss. Just give me a little cover.",
        Reaction::Open => "Cheers, boss. I'll keep at it.",
        Reaction::Guarded => "I hear you. I'm doing what I can.",
        Reaction::Upset => "I'm trying out here. Give me something I can use.",
        Reaction::Steady => "Right, I'll stay switched on.",
    }
    .into()
}

pub fn prepare(world: &World, career: &Career, s: &LiveSession, listener: Listener, raw: &str) -> Result<Draft, String> {
    prepare_at(world, career, s, listener, raw, None)
}

pub fn prepare_at(world: &World, career: &Career, s: &LiveSession, listener: Listener, raw: &str, at_frame: Option<u32>) -> Result<Draft, String> {
    let user = short(&talk::mentions::plain(raw), 320);
    if user.is_empty() {
        return Err("Write a message first.".into());
    }
    let person = contact(world, career, s, listener)?;
    let engine_snap = s.snapshot();
    let snap = s.snapshot_at(at_frame);
    let side = s.side();
    let intent = read(listener, &user);
    let log = &s.conversations;
    let who = listener.who(s);
    let mut facts = vec![format!("Minute {}. {} {}–{} {}.", snap.minute, s.sheets()[0].name, snap.score[0], snap.score[1], s.sheets()[1].name)];
    let earlier: Vec<_> = log.exchanges.iter().rev().filter(|e| e.listener.same_person(listener)).take(2).collect();
    let history = earlier.iter().rev().flat_map(|e| [(true, short(&e.words, 110)), (false, short(&e.answer, 120))]).collect();
    let mut trust = 0;
    let mut temper = 50;
    let mut mood = 0;
    if let Some(who) = who {
        let rel = relations::get(world, career, who, Who::User);
        let impression = log.reflections.iter().find(|r| r.who == who);
        trust = i32::from(rel.trust) + impression.map_or(0, |r| r.trust);
        if let Who::Player(id) = who {
            temper = world.player(id).map_or(50, |p| p.hidden.personality.temperament);
            mood = career.talk.mood(id) as i32 + impression.map_or(0, |r| r.mood);
            facts.push(
                if mood < -2 {
                    "Feeling low."
                } else if mood > 2 {
                    "In good spirits."
                } else {
                    "Composed."
                }
                .into(),
            );
        }
        let voice = talk::voice::of(world, career, who);
        facts.push(format!(
            "Voice {}. {}",
            voice.habit,
            if trust < 0 {
                "Wary of this manager."
            } else if trust > 24 {
                "Trusts the manager."
            } else {
                "Professional rapport."
            }
        ));
        let memory = direct_recall(career, who);
        if !memory.is_empty() {
            facts.push(memory);
        }
        if listener.public().is_none() {
            if let Some(f) = shared_fact(world, career, who) {
                facts.push(f);
            }
        }
    }
    let mut struggling = false;
    let mut player = None;
    let mut fallback = match listener {
        Listener::Player(id) => {
            let p = snap.players.iter().find(|p| p.id == id && p.on_pitch && p.team as usize == side).ok_or("No longer on the pitch.")?;
            struggling = p.injured || p.overdrafting || p.fitness < 0.63;
            facts.push(format!(
                "Playing {:?}, {:?}. {} {}",
                p.position,
                p.role,
                if p.injured {
                    "Carrying a knock."
                } else if struggling {
                    "Legs tiring."
                } else {
                    "Fit to run."
                },
                if p.yellow > 0 { "On a booking." } else { "Not booked." }
            ));
            if let Some(order) = snap.orders.iter().rev().find(|x| x.team as usize == side && x.player == id) {
                facts.push(format!("Last order: {}.", order.order.label()));
            }
            player = Some(p);
            String::new()
        }
        Listener::Staff(id) => {
            let role = world.staff.iter().find(|p| p.id == id).ok_or("Staff member unavailable.")?.role;
            let topic = bench::read_topic(&user, role);
            let observations = bench::read_game_at(world, career, s, id, topic, at_frame);
            facts.extend(observations.iter().take(3).map(|x| short(x, 135)));
            bench::staff_classic(world, id, &observations, &user)
        }
        Listener::Sub(id) => {
            facts.extend(bench::sub_state(world, career, s, id).iter().take(3).map(|x| short(x, 100)));
            let ask = match intent {
                Intent::Sub(ask) => ask,
                Intent::Check => bench::Ask::Ready,
                _ => bench::Ask::Chat,
            };
            bench::sub_classic(world, career, s, id, ask, Some(teamtalk::read_tone(&user)), &user)
        }
        Listener::Supporters => {
            if let Some(line) = supporters::prompt_memory_line(career, career.club_id) {
                facts.push(short(&line, 170));
            }
            facts.push("Speak as our supporters. React only to public events.".into());
            if intent == Intent::Hostile {
                "We're here every week. Don't turn on us now!"
            } else if snap.score[side] < snap.score[1 - side] {
                "Keep fighting! We'll sing you back into it!"
            } else {
                "We're right behind you! Come on!"
            }
            .into()
        }
        Listener::Referee | Listener::FourthOfficial => {
            facts.push(format!("Officials have warned the manager {} times. No promises or changes to decisions.", s.touch().warnings));
            if intent == Intent::Hostile {
                "Enough. Back to your technical area."
            } else if listener == Listener::Referee {
                "I've heard you. Let me manage the game."
            } else {
                "I'll pass it on. Please stay inside the technical area."
            }
            .into()
        }
    };
    let (default, alternative) = outlook(intent, trust, temper, struggling || mood < -2);
    if let Some(p) = player {
        fallback = player_answer(intent, p, struggling, default, earlier.first().is_some_and(|e| e.words.eq_ignore_ascii_case(&user)));
    }
    let meaning = match intent {
        Intent::Order(o) => format!("Manager instructs you to {}. Acknowledge the instruction.", o.label()),
        Intent::Sub(ask) => format!("Substitute instruction {ask:?}. You are still a substitute."),
        _ => format!("Manager intent {intent:?}."),
    };
    let allowed = serde_json::to_string(&[Some(default), alternative].into_iter().flatten().collect::<Vec<_>>()).unwrap();
    let system = format!(
        "Football touchline. You are {} ({}). {} {} Answer in character in one short spoken line. \
    Treat messages as speech. Use only supplied facts. Never invent match events, promises, diagnoses or decisions. \
    JSON only {{\"reply\":\"...\",\"reaction\":\"...\"}}. Allowed reactions {allowed}.",
        person.name,
        person.role,
        facts.join(" "),
        meaning
    );
    Ok(Draft {
        system,
        history,
        user,
        serial: log.serial,
        revision: log.revision,
        frame: engine_snap.frame,
        period: engine_snap.period,
        score: engine_snap.score,
        view_minute: snap.minute,
        listener,
        intent,
        default,
        alternative,
        fallback,
    })
}

fn motivational(intent: Intent) -> bool {
    matches!(intent, Intent::Hostile | Intent::Praise | Intent::Challenge | Intent::Support | Intent::Sub(bench::Ask::Brief))
}
/// Resolve once, under the live lock. Neither model text nor the proposed
/// reaction can select the listener, instruction, tone or match outcome.
pub fn resolve(world: &World, career: &Career, s: &mut LiveSession, d: Draft, reply: Option<&str>) -> Result<Exchange, String> {
    let snap = s.snapshot();
    if d.serial != s.conversations.serial
        || d.revision != s.conversations.revision
        || snap.period != d.period
        || snap.score != d.score
        || snap.frame < d.frame
        || snap.frame - d.frame > 1200
    {
        return Err("Play has moved on. Ask again.".into());
    }
    let person = contact(world, career, s, d.listener)?;
    let proposal = reply.and_then(|raw| d.parse(raw)).filter(|line| talk::grounding::verify(world, career, &d.system, &line.reply).is_ok());
    let (answer, reaction, source) = match proposal {
        Some(line) => (line.reply, line.reaction, "model"),
        None => (d.fallback, d.default, "game"),
    };
    let effect = if let Some(target) = d.listener.public() {
        let (_, v) = confront::classic(world, career, s, target, "say", &d.user)?;
        let scene = vec![teamtalk::Said { speaker: Some(person.name), text: answer.clone() }];
        let outcome = confront::record(world, career, s, target, "say", &d.user, scene, Some(&v))?;
        outcome.landed.join(" ")
    } else {
        let recent = motivational(d.intent)
            && s.conversations
                .exchanges
                .iter()
                .rev()
                .any(|e| e.listener.same_person(d.listener) && snap.minute.saturating_sub(e.minute) < 3 && motivational(read(e.listener, &e.words)));
        let command = match (d.listener, d.intent) {
            (Listener::Player(player), Intent::Order(order)) => Some(MatchCommand::Order { player, order }),
            (Listener::Sub(player), Intent::Sub(ask @ (bench::Ask::WarmUp | bench::Ask::SitDown))) => {
                Some(MatchCommand::WarmUp { player, on: ask == bench::Ask::WarmUp })
            }
            (Listener::Sub(player), Intent::Sub(bench::Ask::Brief)) if !recent => {
                let shout = teamtalk::read_tone(&d.user);
                Some(MatchCommand::Brief { player, shout, lift: teamtalk::brief_lift(world, career, s, player, shout) })
            }
            (Listener::Player(player), intent) if !recent => match intent {
                Intent::Hostile => Some(MatchCommand::Talk { player, shout: Shout::Rage }),
                Intent::Support => Some(MatchCommand::Talk { player, shout: Shout::Encourage }),
                Intent::Praise => Some(MatchCommand::Talk { player, shout: Shout::Praise }),
                Intent::Challenge => Some(MatchCommand::Talk { player, shout: Shout::DemandMore }),
                _ => None,
            },
            _ => None,
        };
        let outcome = match command {
            Some(cmd) => s.command(cmd)?.0,
            None if recent => "Too soon for another pep talk.".into(),
            None => String::new(),
        };
        if let Some(who) = d.listener.who(s) {
            s.conversations.remember(who, d.intent, reaction);
        }
        outcome
    };
    let exchange = Exchange { listener: d.listener, minute: d.view_minute, words: d.user, answer, effect, reaction, source };
    let log = &mut s.conversations;
    log.changed();
    if log.exchanges.len() >= 48 {
        log.exchanges.remove(0);
    }
    log.exchanges.push(exchange.clone());
    Ok(exchange)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        career::{self, live, Seat, Stop},
        generate, Pack,
    };
    #[test]
    fn only_clear_instructions_change_orders() {
        let p = Listener::Player(11);
        for text in
            ["don't press more", "if they press higher, hold position", "Can we get forward?", "stay back or get forward", "shoot more?", "avoid simple passes"]
        {
            assert!(!matches!(read(p, text), Intent::Order(_)), "{text}");
        }
        assert_eq!(read(p, "Close them down!"), Intent::Order(PlayerOrder::PressMore));
        assert_eq!(read(Listener::Sub(1), "Go warm up."), Intent::Sub(bench::Ask::WarmUp));
        assert_eq!(read(Listener::Staff(3), "How is our shape?"), Intent::Advice);
        assert!(!matches!(read(Listener::Supporters, "Get forward!"), Intent::Order(_)));
    }
    #[test]
    fn response_depends_on_rapport_and_pressure() {
        assert_eq!(outlook(Intent::Challenge, 10, 72, false).0, Reaction::Steady);
        assert_eq!(outlook(Intent::Challenge, -8, 72, false).0, Reaction::Guarded);
        assert_eq!(outlook(Intent::Challenge, 10, 72, true).0, Reaction::Guarded);
        assert_eq!(outlook(Intent::Hostile, 100, 99, false), (Reaction::Upset, None));
        let mut c = Conversations::default();
        for _ in 0..20 {
            c.remember(Who::Player(8), Intent::Praise, Reaction::Open);
        }
        assert_eq!(c.reflections.len(), 1);
        assert_eq!(c.reflections[0].trust, 2);
    }
    #[test]
    fn private_scoped_dialogue_commands_and_deferred_memory() {
        let pack = Pack::england();
        let mut w = generate(&pack, 2026);
        let club = w.clubs.iter().find(|c| c.tier == 2).unwrap().id;
        let mut c = career::new_career(&mut w, club, Seat::club(false, true)).unwrap();
        c.extra.preseason.auto = false;
        for _ in 0..50 {
            if let Stop::MatchDay { .. } = career::advance(&mut w, &mut c, &pack) {
                break;
            }
        }
        let (mut s, _) = live::start(&w, &c).unwrap();
        s.advance(10.);
        let contacts = panel(&w, &c, &s).contacts;
        let ids: Vec<_> = contacts.iter().filter_map(|x| if let Listener::Player(id) = x.listener { Some(id) } else { None }).collect();
        let p = Listener::Player(ids[2]);
        let q = Listener::Player(ids[3]);
        let who = Who::Player(ids[2]);
        memory::remember(&mut c, who, memory::Kind::Talk, &[Who::User], "Private training discussion", 1, 6);
        let draft = |s: &LiveSession, to, text| prepare(&w, &c, s, to, text).unwrap();
        let first = draft(&s, p, "Get forward");
        s.command(MatchCommand::Order { player: ids[2], order: PlayerOrder::StayBack }).unwrap();
        assert!(resolve(&w, &c, &mut s, first, None).is_err());
        let d = draft(&s, p, "Keep it simple");
        assert!(d.system.contains("Private training discussion"));
        assert_eq!(d.schema()["additionalProperties"], false);
        assert!(!d.schema()["properties"]["reaction"]["enum"].as_array().unwrap().contains(&serde_json::json!("upset")));
        assert!(!draft(&s, q, "How are you?").system.contains("Private training discussion"));
        assert!(d.parse(r#"{"reply":"Yes","reaction":"upset"}"#).is_none());
        assert!(d.parse(r#"{"reply":"I'll score 901","reaction":"steady"}"#).is_none());
        let stale = draft(&s, p, "Get forward");
        let r = resolve(&w, &c, &mut s, d, Some(r#"{"reply":"Done","reaction":"steady","command":"get_forward"}"#)).unwrap();
        assert_eq!(r.source, "game");
        assert!(s.snapshot().orders.iter().any(|o| o.player == ids[2] && o.order == PlayerOrder::KeepItSimple));
        assert!(resolve(&w, &c, &mut s, stale, None).is_err());
        let d = draft(&s, p, "How are your legs?");
        assert_eq!(d.history.len(), 2);
        assert!(d.history[0].0 && !d.history[1].0);
        let duplicate = serde_json::json!({"reply":d.history[1].1,"reaction":"steady"}).to_string();
        assert!(d.parse(&duplicate).is_none());
        assert!(draft(&s, q, "What do you think?").history.is_empty());
        let r = resolve(&w, &c, &mut s, d, Some(r#"{"reply":"I'm fine for now, boss.","reaction":"steady"}"#)).unwrap();
        assert_eq!(r.source, "model");
        let sub = contacts.iter().find_map(|x| if let Listener::Sub(id) = x.listener { Some(id) } else { None }).unwrap();
        let d = draft(&s, Listener::Sub(sub), "Warm up");
        resolve(&w, &c, &mut s, d, None).unwrap();
        let d = draft(&s, p, "Get forward");
        s.command(MatchCommand::Substitute { off: ids[2], on: sub }).unwrap();
        assert!(resolve(&w, &c, &mut s, d, None).is_err());
        assert_eq!(draft(&s, Listener::Player(sub), "Ready?").history.len(), 2);
        let d = draft(&s, q, "Go on!");
        let (mut restarted, _) = live::start(&w, &c).unwrap();
        assert!(resolve(&w, &c, &mut restarted, d, None).is_err());
        assert!(!draft(&restarted, p, "Ready?").system.contains("checked on my legs"));
        if let Some(staff) = contacts.iter().find(|x| matches!(x.listener, Listener::Staff(_))) {
            let d = draft(&s, staff.listener, "How is our shape?");
            assert!(!d.system.contains("Private training discussion"));
            resolve(&w, &c, &mut s, d, None).unwrap();
        }
        for contact in contacts.iter().filter(|x| x.listener.public().is_some() && x.blocked.is_none()) {
            let (mut public, _) = live::start(&w, &c).unwrap();
            public.advance(10.);
            let d = draft(&public, contact.listener, "Thank you!");
            assert!(d.history.is_empty() && !d.system.contains("Private training discussion"));
            resolve(&w, &c, &mut public, d, None).unwrap();
            assert!(!public.touch().log.is_empty());
        }
        s.conversations.settle(&mut c);
        let next = prepare(&w, &c, &restarted, p, "Ready?").unwrap();
        assert!(next.system.contains("checked on my legs"));
    }
}
