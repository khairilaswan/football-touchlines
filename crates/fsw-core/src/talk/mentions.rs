//! @mentions in chat: search the world for people, clubs and nations, and
//! read mentions back out of a message.
//!
//! The chat box stores a mention as `@[Adam Smith](player:12)`. The label
//! is what the player sees; the target after it is what the rules use.

use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};

use super::{name, position_word, role_text, staff_word, Who};
use crate::career::Career;
use crate::model::{Id, Person, World};

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, PartialOrd, Ord, Hash)]
#[serde(rename_all = "snake_case")]
pub enum MentionKind {
    Player,
    Club,
    Nation,
    Agent,
    Staff,
    Owner,
    Journalist,
    Referee,
    Competition,
}

impl MentionKind {
    fn tag(self) -> &'static str {
        match self {
            MentionKind::Player => "player",
            MentionKind::Club => "club",
            MentionKind::Nation => "nation",
            MentionKind::Agent => "agent",
            MentionKind::Staff => "staff",
            MentionKind::Owner => "owner",
            MentionKind::Journalist => "journalist",
            MentionKind::Referee => "referee",
            MentionKind::Competition => "competition",
        }
    }
    fn from_tag(s: &str) -> Option<MentionKind> {
        Some(match s {
            "player" => MentionKind::Player,
            "club" => MentionKind::Club,
            "nation" => MentionKind::Nation,
            "agent" => MentionKind::Agent,
            "staff" => MentionKind::Staff,
            "owner" => MentionKind::Owner,
            "journalist" => MentionKind::Journalist,
            "referee" => MentionKind::Referee,
            "competition" => MentionKind::Competition,
            _ => return None,
        })
    }
}

/// One thing that can be mentioned.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct Mention {
    pub kind: MentionKind,
    /// The record id; nations use `code` instead.
    pub id: Id,
    #[serde(default)]
    pub code: Option<String>,
    pub label: String,
    /// "Striker at Swindon FC", "England", "Agent at Northgate Sports".
    #[serde(default)]
    pub detail: String,
}

impl Mention {
    /// The target written into a message: "player:12", "nation:ENG".
    pub fn target(&self) -> String {
        match &self.code {
            Some(c) => format!("{}:{c}", self.kind.tag()),
            None => format!("{}:{}", self.kind.tag(), self.id),
        }
    }
    /// The markup for a message.
    pub fn markup(&self) -> String {
        format!("@[{}]({})", self.label, self.target())
    }
    /// The person this mention names, if it is a person.
    pub fn who(&self) -> Option<Who> {
        Some(match self.kind {
            MentionKind::Player => Who::Player(self.id),
            MentionKind::Staff => Who::Staff(self.id),
            MentionKind::Agent => Who::Agent(self.id),
            MentionKind::Owner => Who::Owner(self.id),
            MentionKind::Journalist => Who::Journalist(self.id),
            MentionKind::Referee => Who::Referee(self.id),
            _ => return None,
        })
    }
}

pub fn of_who(world: &World, career: &Career, who: Who) -> Option<Mention> {
    let (kind, id) = match who {
        Who::User | Who::Guardian(_) => return None,
        Who::Player(i) => (MentionKind::Player, i),
        Who::Staff(i) => (MentionKind::Staff, i),
        Who::Owner(i) => (MentionKind::Owner, i),
        Who::Agent(i) => (MentionKind::Agent, i),
        Who::Journalist(i) => (MentionKind::Journalist, i),
        Who::Referee(i) => (MentionKind::Referee, i),
    };
    Some(Mention { kind, id, code: None, label: name(world, career, who), detail: capitalise(&role_text(world, career, who)) })
}

fn score(label: &str, q: &str) -> Option<u32> {
    let l = label.to_lowercase();
    if l == q {
        return Some(0);
    }
    if l.starts_with(q) {
        return Some(1);
    }
    if l.split([' ', '-', '\'']).any(|w| w.starts_with(q)) {
        return Some(2);
    }
    if l.contains(q) {
        return Some(3);
    }
    None
}

/// Finds things to mention. An empty query lists the people closest to the
/// player: their own squad and staff first. `kinds` limits the search.
pub fn search(world: &World, career: &Career, query: &str, kinds: &[MentionKind], limit: usize) -> Vec<Mention> {
    let q = query.trim().trim_start_matches('@').to_lowercase();
    let want = |k: MentionKind| kinds.is_empty() || kinds.contains(&k);
    let mut hits: Vec<(u32, u32, Mention)> = Vec::new();
    let club = career.club_id;
    let mut add = |rank: u32, local: bool, m: Mention| {
        let s = if q.is_empty() { Some(1) } else { score(&m.label, &q) };
        if let Some(s) = s {
            hits.push((s * 10 + rank, if local { 0 } else { 1 }, m));
        }
    };
    let quick = q.is_empty();
    if want(MentionKind::Player) {
        for p in &world.players {
            let local = p.club_id == Some(club);
            if quick && !local {
                continue;
            }
            let label = p.person.full_name();
            if !quick && score(&label, &q).is_none() {
                continue;
            }
            add(0, local, Mention { kind: MentionKind::Player, id: p.id, code: None, label, detail: capitalise(&role_text(world, career, Who::Player(p.id))) });
        }
    }
    if want(MentionKind::Staff) {
        for s in &world.staff {
            let local = s.club_id == Some(club);
            if quick && !local {
                continue;
            }
            let label = s.person.full_name();
            if !quick && score(&label, &q).is_none() {
                continue;
            }
            add(1, local, Mention { kind: MentionKind::Staff, id: s.id, code: None, label, detail: capitalise(&role_text(world, career, Who::Staff(s.id))) });
        }
    }
    if want(MentionKind::Club) {
        for c in &world.clubs {
            let local = c.id == club;
            if quick && !local {
                continue;
            }
            let comp = world.competition(c.competition_id).map(|x| x.name.clone()).unwrap_or_default();
            add(2, local, Mention { kind: MentionKind::Club, id: c.id, code: None, label: c.name.clone(), detail: format!("Club, {comp}") });
        }
    }
    if want(MentionKind::Owner) {
        for o in &world.owners {
            let local = world.club(club).is_some_and(|c| c.owner_id == o.id);
            if quick && !local {
                continue;
            }
            add(
                3,
                local,
                Mention {
                    kind: MentionKind::Owner,
                    id: o.id,
                    code: None,
                    label: o.person.full_name(),
                    detail: capitalise(&role_text(world, career, Who::Owner(o.id))),
                },
            );
        }
    }
    if !quick {
        if want(MentionKind::Nation) {
            for n in &world.nations {
                add(4, false, Mention { kind: MentionKind::Nation, id: 0, code: Some(n.code.clone()), label: n.name.clone(), detail: "Nation".into() });
            }
        }
        if want(MentionKind::Competition) {
            for c in &world.competitions {
                add(5, false, Mention { kind: MentionKind::Competition, id: c.id, code: None, label: c.name.clone(), detail: "Competition".into() });
            }
        }
        if want(MentionKind::Agent) {
            for a in &world.agents {
                add(
                    3,
                    false,
                    Mention {
                        kind: MentionKind::Agent,
                        id: a.id,
                        code: None,
                        label: a.person.full_name(),
                        detail: capitalise(&role_text(world, career, Who::Agent(a.id))),
                    },
                );
            }
        }
        if want(MentionKind::Journalist) {
            for j in &world.journalists {
                add(
                    4,
                    false,
                    Mention {
                        kind: MentionKind::Journalist,
                        id: j.id,
                        code: None,
                        label: j.person.full_name(),
                        detail: capitalise(&role_text(world, career, Who::Journalist(j.id))),
                    },
                );
            }
        }
        if want(MentionKind::Referee) {
            for r in &world.referees {
                add(6, false, Mention { kind: MentionKind::Referee, id: r.id, code: None, label: r.person.full_name(), detail: "Referee".into() });
            }
        }
    }
    hits.sort_by(|a, b| a.0.cmp(&b.0).then(a.1.cmp(&b.1)).then(a.2.label.cmp(&b.2.label)));
    hits.into_iter().take(limit.clamp(1, 50)).map(|(_, _, m)| m).collect()
}

/// Mentions in a message, in order, each once.
pub fn parse(world: &World, career: &Career, text: &str) -> Vec<Mention> {
    let mut out: Vec<Mention> = Vec::new();
    for (label, target) in scan(text) {
        let Some((tag, rest)) = target.split_once(':') else { continue };
        let Some(kind) = MentionKind::from_tag(tag) else { continue };
        let m = if kind == MentionKind::Nation {
            world.nations.iter().find(|n| n.code == rest).map(|n| Mention {
                kind,
                id: 0,
                code: Some(n.code.clone()),
                label: n.name.clone(),
                detail: "Nation".into(),
            })
        } else {
            let Ok(id) = rest.parse::<Id>() else { continue };
            resolve(world, career, kind, id, &label)
        };
        if let Some(m) = m {
            if !out.contains(&m) {
                out.push(m);
            }
        }
    }
    out
}

fn resolve(world: &World, career: &Career, kind: MentionKind, id: Id, label: &str) -> Option<Mention> {
    let exists = match kind {
        MentionKind::Player => world.player(id).is_some(),
        MentionKind::Staff => world.staff.iter().any(|s| s.id == id),
        MentionKind::Agent => world.agents.iter().any(|a| a.id == id),
        MentionKind::Owner => world.owner(id).is_some(),
        MentionKind::Journalist => world.journalists.iter().any(|j| j.id == id),
        MentionKind::Referee => world.referees.iter().any(|r| r.id == id),
        MentionKind::Club => world.club(id).is_some(),
        MentionKind::Competition => world.competition(id).is_some(),
        MentionKind::Nation => false,
    };
    if !exists {
        return None;
    }
    let m = Mention { kind, id, code: None, label: label.to_string(), detail: String::new() };
    match m.who() {
        Some(w) => of_who(world, career, w),
        None => {
            let label = match kind {
                MentionKind::Club => world.club(id).map(|c| c.name.clone()),
                MentionKind::Competition => world.competition(id).map(|c| c.name.clone()),
                _ => None,
            }
            .unwrap_or(m.label.clone());
            Some(Mention { label, detail: if kind == MentionKind::Club { "Club".into() } else { "Competition".into() }, ..m })
        }
    }
}

/// (label, target) pairs of `@[label](target)` markup.
fn scan(text: &str) -> Vec<(String, String)> {
    let mut out = Vec::new();
    let mut rest = text;
    while let Some(at) = rest.find("@[") {
        let after = &rest[at + 2..];
        let Some(close) = after.find("](") else { break };
        let label = &after[..close];
        let tail = &after[close + 2..];
        let Some(end) = tail.find(')') else { break };
        let target = &tail[..end];
        if !label.contains('\n') && label.len() <= 80 && target.len() <= 40 {
            out.push((label.to_string(), target.to_string()));
        }
        rest = &tail[end + 1..];
    }
    out
}

/// The message with markup turned into plain names: "@[Adam Smith](player:12)" becomes "Adam Smith".
pub fn plain(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    loop {
        let Some(at) = rest.find("@[") else {
            out.push_str(rest);
            break;
        };
        let after = &rest[at + 2..];
        let parsed = after.find("](").and_then(|close| after[close + 2..].find(')').map(|end| (close, end)));
        match parsed {
            Some((close, end)) => {
                out.push_str(&rest[..at]);
                out.push_str(&after[..close]);
                rest = &after[close + 2 + end + 1..];
            }
            None => {
                out.push_str(rest);
                break;
            }
        }
    }
    out
}

/// Short lines about what was mentioned, for the NPC's prompt and for
/// staff reports.
pub fn briefing(world: &World, career: &Career, m: &Mention) -> String {
    briefing_for_slot(world, career, m, None)
}

/// Like [`briefing`], optionally including the player's fit for a currently
/// selected slot on the Tactics board.
pub fn briefing_for_slot(world: &World, career: &Career, m: &Mention, focused_slot: Option<usize>) -> String {
    match m.kind {
        MentionKind::Player => {
            let Some(p) = world.player(m.id) else { return String::new() };
            let mut s = format!("{}: {}, {}", p.person.full_name(), world.age(&p.person), role_text(world, career, Who::Player(p.id)));
            if p.club_id == Some(career.club_id) {
                if let Some(fit) = super::screen::player_tactic_fit_note(world, career, p, focused_slot) {
                    s.push_str(&format!("; {fit}"));
                } else {
                    s.push_str(&format!("; {}", super::screen::positions_summary(p)));
                }
                let st = career.players.get(&p.id);
                if let Some(st) = st {
                    if st.apps > 0 {
                        s.push_str(&format!("; {} games, {} goals, average rating {:.1}", st.apps, st.goals, st.rating_sum / f32::from(st.apps)));
                    }
                    if st.injury_days > 0 {
                        s.push_str(&format!("; injured for {} more days", st.injury_days));
                    }
                    s.push_str(&format!("; fitness {}%", (st.condition * 100.0).round()));
                }
                s.push_str(&format!("; {}", super::events::mood_word(career.talk.mood(p.id))));
                if let Some(lm) = super::role_brief::last_match_player_note(world, career, p.id) {
                    s.push_str(&format!("; {lm}"));
                }
                if let Some(t) = career.training.players.get(&p.id) {
                    s.push_str(&format!("; match sharpness {}%", (t.sharpness * 100.0).round()));
                    match crate::career::training::Freshness::of(t.jaded) {
                        crate::career::training::Freshness::Jaded => s.push_str("; jaded, needs a rest"),
                        crate::career::training::Freshness::Tiring => s.push_str("; tiring from all the games"),
                        _ => {}
                    }
                }
            } else {
                if !p.other_positions.is_empty() {
                    s.push_str(&format!("; {}", super::screen::positions_summary(p)));
                }
                if p.caps > 0 {
                    s.push_str(&format!("; {} intl caps", p.caps));
                }
                let rep_tier = match p.reputation.world.max(p.reputation.current) {
                    80.. => "world-class rep",
                    62..=79 => "continental rep",
                    42..=61 => "national rep",
                    22..=41 => "regional rep",
                    _ => "local rep",
                };
                let mut econ: Vec<String> = Vec::new();
                if p.value > 0 {
                    econ.push(format!("est. value {}", fmt_money_short(p.value)));
                }
                if let Some(c) = &p.contract {
                    if c.wage_weekly > 0 {
                        econ.push(format!("wage {}/wk", fmt_money_short(c.wage_weekly)));
                    }
                }
                econ.push(rep_tier.into());
                let their_club = p.club_id.and_then(|cid| world.club(cid));
                if let Some(tc) = their_club {
                    if let Some(comp) = world.competition(tc.competition_id) {
                        econ.push(comp.name.clone());
                    }
                }
                s.push_str(&format!("; {}", econ.join(", ")));
                if let Some(uc) = world.club(career.club_id) {
                    let budget = uc.finances.transfer_budget.max(0);
                    let wr = crate::career::market::wage_room(world, career.club_id).max(0);
                    let wage = p.contract.as_ref().map(|c| c.wage_weekly).unwrap_or(0);
                    let club_rep_gap = their_club.map(|tc| i32::from(tc.reputation) - i32::from(uc.reputation)).unwrap_or(0);
                    let player_rep_gap = i32::from(p.reputation.world.max(p.reputation.current)) - i32::from(uc.reputation);
                    let way_too_expensive = (p.value > 0 && p.value > budget.saturating_mul(3).max(250_000))
                        || (wage > 0 && wage > wr.saturating_mul(2).max(5_000));
                    let way_above_level = club_rep_gap >= 20 || player_rep_gap >= 20;
                    if way_too_expensive || way_above_level {
                        s.push_str(&format!(
                            "; NOTE: far beyond {}'s budget/stature (our transfer budget {}, spare wage {}/wk)",
                            uc.name,
                            fmt_money_short(budget),
                            fmt_money_short(wr)
                        ));
                    } else if p.value > budget && budget > 0 {
                        s.push_str(&format!(
                            "; stretches {}'s budget ({} transfer budget, {}/wk wage room)",
                            uc.name,
                            fmt_money_short(budget),
                            fmt_money_short(wr)
                        ));
                    }
                }
            }
            s
        }
        MentionKind::Club => world
            .club(m.id)
            .map(|c| {
                let comp = world.competition(c.competition_id).map(|x| x.name.clone()).unwrap_or_default();
                format!("{}: a club in {comp}, reputation {}", c.name, c.reputation)
            })
            .unwrap_or_default(),
        MentionKind::Nation => format!("{}: a nation", m.label),
        MentionKind::Competition => format!("{}: a competition", m.label),
        _ => m.who().map(|w| format!("{}: {}", name(world, career, w), role_text(world, career, w))).unwrap_or_default(),
    }
}

fn fmt_money_short(n: i64) -> String {
    let a = n.abs();
    let sign = if n < 0 { "-" } else { "" };
    if a >= 1_000_000 {
        format!("{sign}£{:.1}m", a as f64 / 1_000_000.0)
    } else if a >= 1_000 {
        format!("{sign}£{}k", (a as f64 / 1_000.0).round() as i64)
    } else {
        format!("{sign}£{a}")
    }
}

fn capitalise(s: &str) -> String {
    let mut c = s.chars();
    match c.next() {
        Some(f) => f.to_uppercase().collect::<String>() + c.as_str(),
        None => String::new(),
    }
}

/// A person or club the chat can link in plain text.
#[derive(Debug, Clone, Serialize)]
pub struct NameRef {
    pub name: String,
    pub kind: MentionKind,
    pub id: Id,
    pub detail: String,
    pub aliases: Vec<String>,
    pub code: Option<String>,
    pub local: bool,
}

fn push_unique_alias(aliases: &mut Vec<String>, candidate: &str) {
    let trimmed = candidate.trim();
    if trimmed.is_empty() {
        return;
    }
    if !aliases.iter().any(|existing| existing == trimmed) {
        aliases.push(trimmed.to_owned());
    }
}

fn person_names(person: &Person, kind: MentionKind, id: Id, detail: String, local: bool) -> NameRef {
    let mut aliases = Vec::with_capacity(person.aliases.len() + 3);
    for a in &person.aliases {
        push_unique_alias(&mut aliases, a);
    }
    push_unique_alias(&mut aliases, &person.first_name);
    push_unique_alias(&mut aliases, &person.last_name);
    if let Some(first) = person.first_name.split_whitespace().next() {
        push_unique_alias(&mut aliases, first);
        if let Some(initial) = first.chars().next().filter(|_| !person.last_name.is_empty()) {
            let init = format!("{initial} {}", person.last_name);
            push_unique_alias(&mut aliases, &init);
        }
    }
    NameRef { name: person.full_name(), kind, id, detail, aliases, code: None, local }
}

/// The current world's name directory, including duplicate names for disambiguation.
/// On large worlds (>8,000 players), scopes remote low-tier players/staff to
/// active leagues, the user's nation, top-tier clubs, global stars, and
/// everyone referenced in scouting, market or talk state so IPC payloads and
/// client indexing stay fast without missing any relevant mention.
pub fn names(world: &World, career: &Career) -> Vec<NameRef> {
    let clubs: HashMap<Id, &crate::model::Club> = world.clubs.iter().map(|c| (c.id, c)).collect();
    let competitions: HashMap<Id, &str> = world.competitions.iter().map(|c| (c.id, c.name.as_str())).collect();
    let owner_club: HashMap<Id, (Id, &str)> = world.clubs.iter().map(|c| (c.owner_id, (c.id, c.name.as_str()))).collect();
    let agencies: HashMap<Id, &str> = world.agencies.iter().map(|g| (g.id, g.name.as_str())).collect();
    let outlets: HashMap<Id, &str> = world.media_outlets.iter().map(|o| (o.id, o.name.as_str())).collect();

    let home = Some(career.club_id);
    let home_nation = clubs.get(&career.club_id).map(|c| c.nation.as_str());

    let scoped = world.players.len() > 8_000;
    let mut relevant_clubs: HashSet<Id> = HashSet::new();
    let mut relevant_players: HashSet<Id> = HashSet::new();
    let mut relevant_staff: HashSet<Id> = HashSet::new();
    let mut relevant_owners: HashSet<Id> = HashSet::new();

    if scoped {
        let active_leagues: HashSet<Id> = career.active_leagues.iter().copied().collect();
        relevant_clubs.insert(career.club_id);
        for c in &world.clubs {
            if c.tier <= 1
                || (!active_leagues.is_empty() && active_leagues.contains(&c.competition_id))
                || home_nation.is_some_and(|n| c.nation == n)
            {
                relevant_clubs.insert(c.id);
            }
        }
        for &id in &career.market.shortlist {
            relevant_players.insert(id);
        }
        for d in &career.market.deals {
            relevant_players.insert(d.player_id);
        }
        for n in &career.market.news {
            relevant_players.insert(n.player_id);
        }
        for r in &career.recruit.reports {
            relevant_players.insert(r.player_id);
        }
        for o in &career.scouting.opinions {
            relevant_players.insert(o.player);
        }
        let mut mark_who = |w: Who| match w {
            Who::Player(id) => {
                relevant_players.insert(id);
            }
            Who::Staff(id) => {
                relevant_staff.insert(id);
            }
            Who::Owner(id) => {
                relevant_owners.insert(id);
            }
            _ => {}
        };
        for cv in &career.talk.conversations {
            mark_who(cv.with);
        }
        for ng in &career.talk.negotiations {
            mark_who(Who::Player(ng.player));
            mark_who(ng.rep);
        }
    }

    let mut out = Vec::with_capacity(if scoped { 16_000 } else { world.players.len() + world.clubs.len() + world.staff.len() + 256 });

    // Emit clubs and nations early so they are available in the very first client indexing slice.
    for c in &world.clubs {
        let competition = competitions.get(&c.competition_id).copied().unwrap_or("");
        let detail = if competition.is_empty() { c.town.clone() } else { format!("{competition} · {}", c.town) };
        let mut aliases = Vec::with_capacity(3);
        push_unique_alias(&mut aliases, &c.short_name);
        push_unique_alias(&mut aliases, &c.nickname);
        if let Some(stripped) = c.nickname.strip_prefix("The ") {
            push_unique_alias(&mut aliases, stripped);
        }
        out.push(NameRef {
            name: c.name.clone(),
            kind: MentionKind::Club,
            id: c.id,
            detail,
            aliases,
            code: Some(c.code.clone()),
            local: Some(c.id) == home,
        });
    }
    for n in &world.nations {
        out.push(NameRef {
            name: n.name.clone(),
            kind: MentionKind::Nation,
            id: 0,
            detail: "Nation".into(),
            aliases: Vec::new(),
            code: Some(n.code.clone()),
            local: home_nation == Some(n.code.as_str()),
        });
    }

    for p in &world.players {
        let local = p.club_id == home;
        if scoped
            && !local
            && p.ability < 72
            && !relevant_players.contains(&p.id)
            && !p.club_id.is_some_and(|cid| relevant_clubs.contains(&cid))
        {
            continue;
        }
        let position = position_word(p.position);
        let detail = match p.club_id.and_then(|id| clubs.get(&id)) {
            Some(club) => format!("{position} at {}", club.name),
            None => format!("{position} without a club"),
        };
        out.push(person_names(&p.person, MentionKind::Player, p.id, detail, local));
    }
    for s in &world.staff {
        let local = s.club_id == home;
        if scoped && !local && !relevant_staff.contains(&s.id) && !s.club_id.is_some_and(|cid| relevant_clubs.contains(&cid)) {
            continue;
        }
        let club = s.club_id.and_then(|id| clubs.get(&id)).map(|c| c.name.as_str()).unwrap_or("no club");
        let detail = format!("{} at {club}", staff_word(s.role));
        out.push(person_names(&s.person, MentionKind::Staff, s.id, detail, local));
    }
    let mine = clubs.get(&career.club_id).map(|c| c.owner_id).filter(|_| career.seat.owner);
    for o in &world.owners {
        // When the player owns the club, its owner is the player, not someone to link.
        if Some(o.id) == mine {
            continue;
        }
        let club = owner_club.get(&o.id).copied();
        let local = club.map(|(cid, _)| cid) == home;
        if scoped && !local && !relevant_owners.contains(&o.id) && !club.is_some_and(|(cid, _)| relevant_clubs.contains(&cid)) {
            continue;
        }
        let detail = format!("owner of {}", club.map(|(_, name)| name).unwrap_or("a club"));
        out.push(person_names(&o.person, MentionKind::Owner, o.id, detail, local));
    }
    for a in &world.agents {
        let agency = agencies.get(&a.agency_id).copied().unwrap_or("a small agency");
        let detail = format!("players' agent at {agency}");
        out.push(person_names(&a.person, MentionKind::Agent, a.id, detail, false));
    }
    for j in &world.journalists {
        let outlet = outlets.get(&j.outlet_id).copied().unwrap_or("a local paper");
        let detail = format!("football reporter for {outlet}");
        out.push(person_names(&j.person, MentionKind::Journalist, j.id, detail, false));
    }
    for r in &world.referees {
        out.push(person_names(&r.person, MentionKind::Referee, r.id, "Referee".into(), false));
    }
    out
}
