//! Facts and who knows them (the Johari window model).
//!
//! Every piece of world news is a [`Fact`] with a scope. Public facts are
//! known to everyone; group facts to the members of a group (a dressing
//! room, a board, an agency, a newsroom); private facts only to the people
//! listed in `known`. A holder may keep a fact to themselves until they trust
//! the person asking enough (`share_at`).

use serde::{Deserialize, Serialize};

use super::{club_of, Talk, Who};
use crate::career::Career;
use crate::date::Date;
use crate::model::{Id, World};

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, PartialOrd, Ord, Hash)]
#[serde(rename_all = "snake_case")]
pub enum Topic {
    Result,
    /// The next match: open knowledge for everyone.
    Fixture,
    Table,
    Transfer,
    Contract,
    Injury,
    Discipline,
    Morale,
    Board,
    Finance,
    Media,
    Scouting,
    Conversation,
    Promise,
    /// Youth academy news: intakes, previews, building work, promotions.
    Academy,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum Truth {
    True,
    Rumour,
    False,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(tag = "kind", content = "id", rename_all = "snake_case")]
pub enum Group {
    /// Players and staff of a club (and the career's manager seat there).
    Dressing(Id),
    /// The owner of a club (and the career's owner seat there).
    Board(Id),
    /// Everyone at a club.
    Club(Id),
    Agency(Id),
    Outlet(Id),
    /// Every journalist.
    Press,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(tag = "kind", content = "group", rename_all = "snake_case")]
pub enum Scope {
    Public,
    Group(Group),
    Private,
}

/// One person's hold on a fact.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Knows {
    pub who: Who,
    /// 0 to 100.
    pub confidence: u8,
    /// Where they learned it.
    pub source: String,
    /// The trust they need in someone before telling them; None shares freely.
    pub share_at: Option<i8>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Fact {
    pub id: u32,
    pub date: Date,
    pub topic: Topic,
    /// One sentence.
    pub text: String,
    pub about: Vec<Who>,
    pub clubs: Vec<Id>,
    /// 1 to 5.
    pub importance: u8,
    pub truth: Truth,
    pub scope: Scope,
    /// Holders beyond the scope (or the only holders of a private fact).
    pub known: Vec<Knows>,
    /// Group members keep a group fact to themselves below this trust.
    #[serde(default)]
    pub group_share_at: Option<i8>,
    /// A fact with the same slot replaces this one (weekly tables, moods).
    #[serde(default)]
    pub slot: Option<String>,
}

/// What a new fact says; [`Talk::add`] fills in the id and date.
#[derive(Debug, Clone)]
pub struct Draft {
    pub topic: Topic,
    pub text: String,
    pub about: Vec<Who>,
    pub clubs: Vec<Id>,
    pub importance: u8,
    pub truth: Truth,
    pub scope: Scope,
    pub known: Vec<Knows>,
    pub group_share_at: Option<i8>,
    pub slot: Option<String>,
}

impl Draft {
    pub fn new(topic: Topic, scope: Scope, importance: u8, text: impl Into<String>) -> Draft {
        Draft { topic, text: text.into(), about: vec![], clubs: vec![], importance, truth: Truth::True, scope, known: vec![], group_share_at: None, slot: None }
    }
    pub fn about(mut self, who: Who) -> Self {
        self.about.push(who);
        self
    }
    pub fn club(mut self, id: Id) -> Self {
        if !self.clubs.contains(&id) {
            self.clubs.push(id);
        }
        self
    }
    pub fn holder(mut self, who: Who, source: &str, share_at: Option<i8>) -> Self {
        self.known.push(Knows { who, confidence: 100, source: source.into(), share_at });
        self
    }
    pub fn secret(mut self, share_at: i8) -> Self {
        self.group_share_at = Some(share_at);
        self
    }
    pub fn slot(mut self, slot: impl Into<String>) -> Self {
        self.slot = Some(slot.into());
        self
    }
    pub fn truth(mut self, t: Truth) -> Self {
        self.truth = t;
        self
    }
}

/// Most facts kept at once; the oldest unimportant ones go first.
const MAX_FACTS: usize = 4000;

impl Talk {
    pub fn add(&mut self, date: Date, d: Draft) -> u32 {
        if let Some(slot) = &d.slot {
            self.facts.retain(|f| f.slot.as_ref() != Some(slot));
        }
        let id = self.next_fact;
        self.next_fact += 1;
        self.facts.push(Fact {
            id,
            date,
            topic: d.topic,
            text: d.text,
            about: d.about,
            clubs: d.clubs,
            importance: d.importance.clamp(1, 5),
            truth: d.truth,
            scope: d.scope,
            known: d.known,
            group_share_at: d.group_share_at,
            slot: d.slot,
        });
        id
    }

    pub fn fact(&self, id: u32) -> Option<&Fact> {
        self.facts.iter().find(|f| f.id == id)
    }

    /// Someone learns a fact (disclosure, feedback, discovery).
    pub fn learn(&mut self, id: u32, who: Who, confidence: u8, source: &str) {
        if let Some(f) = self.facts.iter_mut().find(|f| f.id == id) {
            if let Some(k) = f.known.iter_mut().find(|k| k.who == who) {
                k.confidence = k.confidence.max(confidence);
            } else {
                f.known.push(Knows { who, confidence, source: source.into(), share_at: None });
            }
        }
    }

    /// A journalist's story makes a fact public, true or not.
    pub fn publish(&mut self, id: u32) {
        if let Some(f) = self.facts.iter_mut().find(|f| f.id == id) {
            f.scope = Scope::Public;
            f.group_share_at = None;
        }
    }

    /// Drops old facts: unimportant ones after 120 days, the rest after two
    /// seasons, and the oldest small ones if the store is still too big.
    pub fn prune(&mut self, today: Date) {
        self.facts.retain(|f| {
            let age = f.date.days_until(today);
            match f.importance {
                1 => age <= 60,
                2 => age <= 120,
                3 => age <= 365,
                _ => age <= 730,
            }
        });
        if self.facts.len() > MAX_FACTS {
            let mut order: Vec<(u8, Date, u32)> = self.facts.iter().map(|f| (f.importance, f.date, f.id)).collect();
            order.sort();
            let drop: std::collections::BTreeSet<u32> = order.iter().take(self.facts.len() - MAX_FACTS).map(|x| x.2).collect();
            self.facts.retain(|f| !drop.contains(&f.id));
        }
    }
}

/// Is `who` a member of `g`?
pub fn in_group(world: &World, career: &Career, who: Who, g: Group) -> bool {
    match g {
        Group::Dressing(c) => match who {
            Who::User => career.club_id == c && career.seat.manager,
            Who::Player(_) | Who::Staff(_) => club_of(world, career, who) == Some(c),
            _ => false,
        },
        Group::Board(c) => match who {
            Who::User => career.club_id == c && career.seat.owner,
            Who::Owner(o) => world.club(c).map(|cl| cl.owner_id) == Some(o),
            _ => false,
        },
        Group::Club(c) => {
            in_group(world, career, who, Group::Dressing(c)) || in_group(world, career, who, Group::Board(c)) || (who == Who::User && career.club_id == c)
        }
        Group::Agency(a) => matches!(who, Who::Agent(i) if world.agents.iter().any(|x| x.id == i && x.agency_id == a)),
        Group::Outlet(o) => matches!(who, Who::Journalist(i) if world.journalists.iter().any(|x| x.id == i && x.outlet_id == o)),
        Group::Press => matches!(who, Who::Journalist(_)),
    }
}

pub fn group_name(world: &World, g: Group) -> String {
    let club = |c: Id| world.club(c).map(|c| c.name.clone()).unwrap_or_default();
    match g {
        Group::Dressing(c) => format!("{} dressing room", club(c)),
        Group::Board(c) => format!("{} board", club(c)),
        Group::Club(c) => club(c),
        Group::Agency(a) => world.agencies.iter().find(|x| x.id == a).map(|x| x.name.clone()).unwrap_or_default(),
        Group::Outlet(o) => world.media_outlets.iter().find(|x| x.id == o).map(|x| x.name.clone()).unwrap_or_default(),
        Group::Press => "the press".into(),
    }
}

/// How `who` knows `f`, if at all.
pub fn knowledge(world: &World, career: &Career, f: &Fact, who: Who) -> Option<Knows> {
    if let Some(k) = f.known.iter().find(|k| k.who == who) {
        return Some(k.clone());
    }
    match f.scope {
        Scope::Public => Some(Knows { who, confidence: 100, source: "public".into(), share_at: None }),
        Scope::Group(g) if in_group(world, career, who, g) => Some(Knows { who, confidence: 90, source: group_name(world, g), share_at: f.group_share_at }),
        _ => None,
    }
}

/// The four Johari quadrants as seen from one person.
#[derive(Debug, Clone, Default, Serialize)]
pub struct Quadrants {
    /// Known to them and to others.
    pub open: Vec<FactLine>,
    /// Known to others (and about them or their club), not to them.
    pub blind: Vec<FactLine>,
    /// Known to them and kept from others.
    pub hidden: Vec<FactLine>,
    /// Truths only the simulation holds.
    pub unknown: Vec<String>,
}

#[derive(Debug, Clone, Serialize)]
pub struct FactLine {
    pub id: u32,
    pub date: Date,
    pub topic: Topic,
    pub text: String,
    pub importance: u8,
    pub truth: Truth,
    pub scope: String,
    /// Trust needed before they share it.
    pub share_at: Option<i8>,
    pub holders: usize,
}

fn line(world: &World, f: &Fact, share_at: Option<i8>, holders: usize) -> FactLine {
    let scope = match f.scope {
        Scope::Public => "public".to_string(),
        Scope::Group(g) => group_name(world, g),
        Scope::Private => "private".into(),
    };
    FactLine { id: f.id, date: f.date, topic: f.topic, text: f.text.clone(), importance: f.importance, truth: f.truth, scope, share_at, holders }
}

/// Holders of a fact who are named or can be counted cheaply.
fn holder_count(world: &World, career: &Career, f: &Fact) -> usize {
    let group = match f.scope {
        Scope::Public => return usize::MAX,
        Scope::Group(Group::Dressing(c)) | Scope::Group(Group::Club(c)) => world.squad(c).count() + world.club_staff(c).count(),
        Scope::Group(Group::Board(_)) => 1 + usize::from(career.seat.owner),
        Scope::Group(Group::Agency(a)) => world.agents.iter().filter(|x| x.agency_id == a).count(),
        Scope::Group(Group::Outlet(o)) => world.journalists.iter().filter(|x| x.outlet_id == o).count(),
        Scope::Group(Group::Press) => world.journalists.len(),
        Scope::Private => 0,
    };
    group + f.known.len()
}

pub fn quadrants(world: &World, career: &Career, talk: &Talk, me: Who) -> Quadrants {
    let mut q = Quadrants::default();
    let my_club = club_of(world, career, me);
    for f in talk.facts.iter().rev() {
        let holders = holder_count(world, career, f);
        match knowledge(world, career, f, me) {
            Some(k) => {
                if k.share_at.is_some() || holders <= 1 {
                    q.hidden.push(line(world, f, k.share_at, holders));
                } else {
                    q.open.push(line(world, f, None, holders));
                }
            }
            None => {
                let about_me = f.about.contains(&me) || (me == Who::User && my_club.is_some_and(|c| f.clubs.contains(&c)));
                if about_me && holders > 0 {
                    q.blind.push(line(world, f, f.group_share_at, holders));
                }
            }
        }
    }
    q.unknown = unknown_truths(world, career, me);
    q
}

/// Things only the simulation knows about a person.
fn unknown_truths(world: &World, career: &Career, me: Who) -> Vec<String> {
    match me {
        Who::Player(i) => world
            .player(i)
            .map(|p| {
                vec![
                    format!("True potential {} (ability now {})", p.hidden.potential, p.ability),
                    format!("Injury proneness {}", p.hidden.injury_proneness),
                    format!(
                        "Consistency {}, professionalism {}, ambition {}, loyalty {}",
                        p.hidden.consistency, p.hidden.personality.professionalism, p.hidden.personality.ambition, p.hidden.personality.loyalty
                    ),
                ]
            })
            .unwrap_or_default(),
        Who::User => {
            let mut v: Vec<String> = world
                .squad(career.club_id)
                .filter(|p| p.hidden.potential >= p.ability + 15)
                .take(5)
                .map(|p| format!("{} could reach {} (now {})", p.person.full_name(), p.hidden.potential, p.ability))
                .collect();
            v.insert(0, "How your youngsters will develop:".into());
            v
        }
        Who::Owner(i) => world
            .owner(i)
            .map(|o| vec![format!("Wealth {}", crate::career::market::money(o.wealth)), format!("Patience {}", o.personality.patience)])
            .unwrap_or_default(),
        Who::Agent(i) => {
            world.agents.iter().find(|a| a.id == i).map(|a| vec![format!("Honesty {}, greed {}", a.personality.honesty, a.greed)]).unwrap_or_default()
        }
        Who::Journalist(i) => {
            world.journalists.iter().find(|j| j.id == i).map(|j| vec![format!("Credibility {}, contacts {}", j.credibility, j.contacts)]).unwrap_or_default()
        }
        _ => vec![],
    }
}
