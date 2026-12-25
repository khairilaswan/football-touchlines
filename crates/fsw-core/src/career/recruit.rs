//! Recruitment: scouting assignments and reports, how well the club knows
//! each player, and the staff search with hiring and releasing staff.
//!
//! Scouts work on assignments (a competition, a club, a region, free agents
//! or young players everywhere) with a brief (position, age, price, level).
//! Each week every assigned scout watches a few players who fit, and the
//! club's knowledge of them rises. Knowledge narrows the ability range shown
//! in searches and on the player screen, reveals potential and personality,
//! and the report grades the player against the club's own squad.

use std::collections::{BTreeMap, HashMap, HashSet};
use std::io::Write;

use serde::{Deserialize, Serialize};

use crate::date::Date;
use crate::model::{Id, Player, Position, SquadRole, Staff, StaffAttributes, StaffRole, World};
use crate::rng::{hash_str, Rng};

use super::market;
use super::Career;

crate::knobs! {
    KNOBS in "recruit", group "transfers", section "Scouting knowledge";
    /// Knowledge at which a player's ability is known exactly.
    pub KNOWN: u8 = 75;
    /// Knowledge at which potential and personality show.
    pub POTENTIAL_SHOWS: u8 = 50;
    /// Knowledge needed before the scouts grade a player.
    pub GRADED: u8 = 25;
}
const MAX_REPORTS: usize = 400;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Focus {
    /// Every club in one competition.
    Competition { id: Id },
    /// One club's squad and academy.
    Club { id: Id },
    /// Clubs in one region of the country.
    Region { name: String },
    /// Players without a club.
    FreeAgents,
    /// Players aged 19 or under anywhere.
    Youth,
    /// Anyone, anywhere.
    Everywhere,
    /// Every club in one nation's leagues.
    Nation { code: String },
    /// One match: the scout goes to the ground and reports on everyone who plays.
    Match { fixture: u32 },
    /// A tournament: a cup ("comp:<id>") or a youth tournament ("u19", "u17", "spring").
    Tournament {
        key: String,
        #[serde(default)]
        nation: Option<String>,
    },
}

/// How good a player must look to be worth a report.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Target {
    /// Better than the current first eleven.
    FirstTeam,
    /// Good enough for the squad.
    #[default]
    Squad,
    /// Young, with the potential to grow into the side.
    Prospect,
    /// Anyone who fits the brief.
    Any,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Brief {
    #[serde(default)]
    pub position: Option<Position>,
    #[serde(default)]
    pub min_age: Option<u8>,
    #[serde(default)]
    pub max_age: Option<u8>,
    /// Most the player may be worth, in pounds.
    #[serde(default)]
    pub max_value: Option<i64>,
    /// Most the player may earn a week.
    #[serde(default)]
    pub max_wage: Option<i64>,
    #[serde(default)]
    pub target: Target,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Assignment {
    pub id: u32,
    pub scout_id: Id,
    pub focus: Focus,
    pub brief: Brief,
    pub started: Date,
    /// None runs until cancelled.
    pub until: Option<Date>,
    /// Players watched so far.
    pub watched: u32,
}

/// The club's latest report on a player.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Report {
    pub player_id: Id,
    pub scout_id: Option<Id>,
    pub scout: String,
    pub date: Date,
    pub assignment: Option<u32>,
    /// Not opened since it last changed.
    pub new: bool,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Recruitment {
    pub assignments: Vec<Assignment>,
    pub next_id: u32,
    /// Player -> 0 to 100.
    pub knowledge: BTreeMap<Id, u8>,
    pub reports: Vec<Report>,
    pub staff_shortlist: Vec<Id>,
}

// ------------------------------------------------------------- knowledge

/// How well the club knows a player, 0 to 100.
pub fn knowledge(world: &World, career: &Career, p: &Player) -> u8 {
    let club = career.club_id;
    if p.club_id == Some(club) || p.loan.as_ref().is_some_and(|l| l.parent_id == club) {
        return 100;
    }
    let base = match (world.club(club), p.club_id.and_then(|c| world.club(c))) {
        (Some(mine), Some(theirs)) if mine.competition_id == theirs.competition_id => 25,
        (Some(mine), Some(theirs)) if mine.region == theirs.region => 15,
        _ => 5,
    };
    // What the club knows of the nation and region he plays in.
    let base = base.max(super::scouting::area_base(world, career, p));
    career.recruit.knowledge.get(&p.id).copied().unwrap_or(0).max(base)
}

/// The best judge of ability and of potential among the club's scouts (or
/// the manager when there are none).
pub fn judges(world: &World, club: Id) -> (u8, u8) {
    let staff = world
        .club_staff(club)
        .filter(|s| super::scouting::people::is_scout(s) || matches!(s.role.base(), StaffRole::Manager | StaffRole::AssistantManager));
    staff.fold((40, 40), |(a, p), s| (a.max(s.attributes.judging_ability), p.max(s.attributes.judging_potential)))
}

/// Stack-buffered FNV-1a hash matching `hash_str(&format!("{prefix}-{a}-{b}-{c}"))`
/// with zero heap allocations.
fn hash_label3(prefix: &str, a: Id, b: Id, c: i32) -> u64 {
    let mut buf = [0u8; 80];
    let mut cur = std::io::Cursor::new(&mut buf[..]);
    let _ = write!(cur, "{prefix}-{a}-{b}-{c}");
    let len = cur.position() as usize;
    hash_str(std::str::from_utf8(&buf[..len]).unwrap_or(""))
}

/// Precomputed club-level lookups shared across every player in a search or
/// scouting list, avoiding repeated O(staff) / O(players) scans per row.
pub(crate) struct EstimateCtx<'a> {
    pub(crate) club: Id,
    pub(crate) judge_a: u8,
    pub(crate) judge_p: u8,
    pub(crate) squad_level: f64,
    known_at: u8,
    pot_shows: u8,
    graded_at: u8,
    shortlist: HashSet<Id>,
    reports_by_player: HashMap<Id, &'a Report>,
    club_base_knowledge: HashMap<Id, u8>,
}

impl<'a> EstimateCtx<'a> {
    pub(crate) fn new(world: &World, career: &'a Career) -> Self {
        let club = career.club_id;
        let (judge_a, judge_p) = judges(world, club);
        let squad_level = market::first_eleven_level(world, club);
        let mine = world.club(club);
        let mine_comp = mine.map(|c| c.competition_id);
        let mine_region = mine.map(|c| c.region.as_str());
        let mut club_base_knowledge = HashMap::with_capacity(world.clubs.len());
        for c in &world.clubs {
            let rel_base: u8 = if mine_comp == Some(c.competition_id) {
                25
            } else if mine_region == Some(c.region.as_str()) {
                15
            } else {
                5
            };
            let area = super::scouting::area_base_for_club(world, career, c);
            club_base_knowledge.insert(c.id, rel_base.max(area));
        }
        let shortlist: HashSet<Id> = career.market.shortlist.iter().copied().collect();
        let mut reports_by_player: HashMap<Id, &'a Report> = HashMap::with_capacity(career.recruit.reports.len());
        for r in &career.recruit.reports {
            reports_by_player.entry(r.player_id).or_insert(r);
        }
        Self {
            club,
            judge_a,
            judge_p,
            squad_level,
            known_at: KNOWN(),
            pot_shows: POTENTIAL_SHOWS(),
            graded_at: GRADED(),
            shortlist,
            reports_by_player,
            club_base_knowledge,
        }
    }

    pub(crate) fn is_shortlisted(&self, player_id: Id) -> bool {
        self.shortlist.contains(&player_id)
    }

    pub(crate) fn knowledge(&self, career: &Career, p: &Player) -> u8 {
        if p.club_id == Some(self.club) || p.loan.as_ref().is_some_and(|l| l.parent_id == self.club) {
            return 100;
        }
        let base = match p.club_id {
            Some(cid) => self.club_base_knowledge.get(&cid).copied().unwrap_or(5),
            None => 5u8.max(super::scouting::area_base_for_nation(career, &p.person.nationality)),
        };
        career.recruit.knowledge.get(&p.id).copied().unwrap_or(0).max(base)
    }

    pub(crate) fn estimate_with(&self, world: &World, p: &Player, k: u8) -> (u8, u8, Option<(u8, u8)>) {
        let club = self.club;
        let own = p.club_id == Some(club) || p.loan.as_ref().is_some_and(|l| l.parent_id == club);
        let peaked = world.age(&p.person) >= 29;
        let pot = if peaked { p.ability } else { p.hidden.potential.max(p.ability) };
        let pot_range = |width: i32| {
            let width = if peaked { width.min(2) } else { width };
            let off = (hash_label3("pot", p.id, club, width) % (width as u64 + 1)) as i32;
            let lo = (i32::from(pot) - off).clamp(i32::from(p.ability), 99);
            (lo as u8, (lo + width).clamp(lo, 100) as u8)
        };
        if own {
            return (p.ability, p.ability, Some(pot_range(6)));
        }
        if k >= self.known_at {
            let width = (4 + i32::from(100 - self.judge_p.min(100)) / 10 - i32::from(k - self.known_at) / 8).max(2);
            return (p.ability, p.ability, Some(pot_range(width)));
        }
        let full = 4 + i32::from(100u8.saturating_sub(self.judge_a)) / 12;
        let width = ((full * i32::from(100 - k)) / 90).max(2);
        let off = (hash_label3("fog", p.id, club, width) % (width as u64 + 1)) as i32;
        let lo = (i32::from(p.ability) - off).clamp(1, 99);
        let hi = (lo + width).min(100);
        let potential = (k >= self.pot_shows).then(|| {
            if peaked {
                return (lo as u8, hi as u8);
            }
            let w = 8 + i32::from(100u8.saturating_sub(self.judge_p)) / 8;
            let (a, b) = pot_range(w);
            (a.max(lo as u8), b.max(lo as u8))
        });
        (lo as u8, hi as u8, potential)
    }

    pub(crate) fn estimate(&self, world: &World, career: &Career, p: &Player) -> (u8, u8, Option<(u8, u8)>) {
        let k = self.knowledge(career, p);
        self.estimate_with(world, p, k)
    }

    pub(crate) fn seen_attributes_with(&self, p: &Player, k: u8) -> crate::model::Attributes {
        if k >= self.known_at {
            return p.attributes.clone();
        }
        let club = self.club;
        let full = 12 + i32::from(100u8.saturating_sub(self.judge_a)) / 6;
        let width = ((full * i32::from(self.known_at - k)) / i32::from(self.known_at)).max(2);
        let vals: Vec<u8> = crate::model::Attributes::NAMES
            .iter()
            .zip(p.attributes.values())
            .map(|(n, v)| {
                let off = (hash_str(&format!("attr-{}-{}-{}-{}", p.id, club, n, width)) % (width as u64 + 1)) as i32;
                let lo = (i32::from(v) - off).max(1);
                let hi = (lo + width).min(100).max(i32::from(v));
                ((lo + hi) / 2) as u8
            })
            .collect();
        crate::model::Attributes::from_values(&vals)
    }

    fn grade_with(&self, age: u32, lo: u8, hi: u8, pot: Option<(u8, u8)>) -> (Grade, u8, u8) {
        let level = self.squad_level;
        let now = (f64::from(lo) + f64::from(hi)) / 2.0;
        let future = pot.map(|(a, b)| (f64::from(a) + f64::from(b)) / 2.0).unwrap_or(now);
        let g = if now >= level + 5.0 {
            Grade::A
        } else if now >= level - 1.0 {
            Grade::B
        } else if now >= level - 7.0 || (age <= 21 && future >= level + 3.0) {
            Grade::C
        } else {
            Grade::D
        };
        (g, stars(now, level), stars(future, level))
    }

    pub(crate) fn report_row_from(
        &self,
        world: &World,
        career: &Career,
        p: &Player,
        k: u8,
        est: (u8, u8, Option<(u8, u8)>),
        shown_value: i64,
    ) -> ReportRow {
        let player = market::market_player_with(world, career, p, est, shown_value, self.shortlist.contains(&p.id));
        let (g, now, future) = self.grade_with(player.age, player.ability_lo, player.ability_hi, player.potential);
        let rep = self.reports_by_player.get(&p.id).copied();
        ReportRow {
            knowledge: k,
            graded: k >= self.graded_at || rep.is_some(),
            grade: g,
            grade_text: g.text(),
            current_stars: now,
            potential_stars: future,
            scout: rep.map(|r| r.scout.clone()).unwrap_or_default(),
            date: rep.map(|r| r.date).unwrap_or(career.date),
            new: rep.is_some_and(|r| r.new),
            player,
        }
    }

    pub(crate) fn report_row(&self, world: &World, career: &Career, p: &Player) -> ReportRow {
        let k = self.knowledge(career, p);
        let est = self.estimate_with(world, p, k);
        let shown = market::seen_value(world, career, p, est);
        self.report_row_from(world, career, p, k, est, shown)
    }
}

/// Ability range, and potential range once known well enough, as the club
/// sees a player. Exact for its own players.
pub fn estimate(world: &World, career: &Career, p: &Player) -> (u8, u8, Option<(u8, u8)>) {
    let club = career.club_id;
    let k = knowledge(world, career, p);
    let own = p.club_id == Some(club) || p.loan.as_ref().is_some_and(|l| l.parent_id == club);
    let (judge_a, judge_p) = judges(world, club);
    // Players of 29 and over have stopped growing.
    let peaked = world.age(&p.person) >= 29;
    let pot = if peaked { p.ability } else { p.hidden.potential.max(p.ability) };
    let pot_range = |width: i32| {
        let width = if peaked { width.min(2) } else { width };
        let off = (hash_label3("pot", p.id, club, width) % (width as u64 + 1)) as i32;
        let lo = (i32::from(pot) - off).clamp(i32::from(p.ability), 99);
        (lo as u8, (lo + width).clamp(lo, 100) as u8)
    };
    if own {
        return (p.ability, p.ability, Some(pot_range(6)));
    }
    if k >= KNOWN() {
        let width = (4 + i32::from(100 - judge_p.min(100)) / 10 - i32::from(k - KNOWN()) / 8).max(2);
        return (p.ability, p.ability, Some(pot_range(width)));
    }
    let full = 4 + i32::from(100u8.saturating_sub(judge_a)) / 12;
    let width = ((full * i32::from(100 - k)) / 90).max(2);
    let off = (hash_label3("fog", p.id, club, width) % (width as u64 + 1)) as i32;
    let lo = (i32::from(p.ability) - off).clamp(1, 99);
    let hi = (lo + width).min(100);
    let potential = (k >= POTENTIAL_SHOWS()).then(|| {
        if peaked {
            // At his peak: the potential is what he is now.
            return (lo as u8, hi as u8);
        }
        let w = 8 + i32::from(100u8.saturating_sub(judge_p)) / 8;
        let (a, b) = pot_range(w);
        (a.max(lo as u8), b.max(lo as u8))
    });
    (lo as u8, hi as u8, potential)
}

/// Each attribute as the club sees it, in `Attributes::NAMES` order: `None`
/// when the club knows the player well enough to see exact numbers (its
/// own players, or knowledge of [`KNOWN`] and more). Otherwise every range
/// holds the true value and narrows as knowledge grows; better judges of
/// ability start with narrower ranges.
pub fn attribute_ranges(world: &World, career: &Career, p: &Player) -> Option<Vec<(u8, u8)>> {
    let k = knowledge(world, career, p);
    if k >= KNOWN() {
        return None;
    }
    let club = career.club_id;
    let (judge_a, _) = judges(world, club);
    let full = 12 + i32::from(100u8.saturating_sub(judge_a)) / 6;
    let width = ((full * i32::from(KNOWN() - k)) / i32::from(KNOWN())).max(2);
    let ranges = crate::model::Attributes::NAMES
        .iter()
        .zip(p.attributes.values())
        .map(|(n, v)| {
            let off = (hash_str(&format!("attr-{}-{}-{}-{}", p.id, club, n, width)) % (width as u64 + 1)) as i32;
            let lo = (i32::from(v) - off).max(1);
            let hi = (lo + width).min(100).max(i32::from(v));
            (lo as u8, hi as u8)
        })
        .collect();
    Some(ranges)
}

/// The middle of each range from [`attribute_ranges`], or the true values
/// when the club knows them: what searches and ratings work from.
pub fn seen_attributes(world: &World, career: &Career, p: &Player) -> crate::model::Attributes {
    match attribute_ranges(world, career, p) {
        None => p.attributes.clone(),
        Some(r) => crate::model::Attributes::from_values(&r.iter().map(|(lo, hi)| ((u16::from(*lo) + u16::from(*hi)) / 2) as u8).collect::<Vec<u8>>()),
    }
}

pub(crate) fn learn(career: &mut Career, player: Id, gain: u8) {
    let k = career.recruit.knowledge.entry(player).or_insert(0);
    *k = k.saturating_add(gain).min(100);
}

// --------------------------------------------------------------- grading

/// A report's verdict on a player against the club's own squad.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, PartialOrd, Ord)]
pub enum Grade {
    A,
    B,
    C,
    D,
}

impl Grade {
    pub fn text(self) -> &'static str {
        match self {
            Grade::A => "Sign him: would walk into the side",
            Grade::B => "Good signing: a first-team player",
            Grade::C => "Squad player or one for the future",
            Grade::D => "Not good enough for us",
        }
    }
}

/// Stars out of five in half steps (2 = one star), relative to the club's
/// first eleven, as the stars in a scouting report.
pub(crate) fn stars(value: f64, level: f64) -> u8 {
    // Three stars is the level of the first eleven; each half star is two
    // points of ability.
    (6.0 + (value - level) / 2.0).round().clamp(1.0, 10.0) as u8
}

fn grade(world: &World, career: &Career, p: &Player, lo: u8, hi: u8, pot: Option<(u8, u8)>) -> (Grade, u8, u8) {
    let level = market::first_eleven_level(world, career.club_id);
    let now = (f64::from(lo) + f64::from(hi)) / 2.0;
    let future = pot.map(|(a, b)| (f64::from(a) + f64::from(b)) / 2.0).unwrap_or(now);
    let age = world.age(&p.person);
    let g = if now >= level + 5.0 {
        Grade::A
    } else if now >= level - 1.0 {
        Grade::B
    } else if now >= level - 7.0 || (age <= 21 && future >= level + 3.0) {
        Grade::C
    } else {
        Grade::D
    };
    (g, stars(now, level), stars(future, level))
}

// -------------------------------------------------------------- the week

/// Whether a player is inside an assignment's area (before the brief).
pub(crate) fn in_focus(world: &World, focus: &Focus, p: &Player) -> bool {
    let club = p.club_id.and_then(|c| world.club(c));
    match focus {
        Focus::Competition { id } => club.is_some_and(|c| c.competition_id == *id),
        Focus::Club { id } => p.club_id == Some(*id),
        Focus::Region { name } => club.is_some_and(|c| &c.region == name),
        Focus::FreeAgents => p.club_id.is_none(),
        Focus::Youth => world.age(&p.person) <= 19,
        Focus::Everywhere => true,
        Focus::Nation { code } => club.is_some_and(|c| &c.nation == code) || (p.club_id.is_none() && &p.person.nationality == code),
        // Watched at the match itself.
        Focus::Match { .. } => false,
        Focus::Tournament { key, nation } => super::scouting::view::in_tournament(world, key, nation.as_deref(), p),
    }
}

fn focus_matches(world: &World, focus: &Focus, p: &Player) -> bool {
    in_focus(world, focus, p)
}

fn brief_matches(world: &World, career: &Career, brief: &Brief, p: &Player, level: f64) -> bool {
    let age = world.age(&p.person) as u8;
    let value = (p.value as f64 * career.market.inflation) as i64;
    let pos_ok = brief.position.is_none_or(|pos| p.position == pos || p.other_positions.contains(&pos));
    let ab = f64::from(p.ability);
    // Scouts judge with their own eyes, so the cut-off is on true ability
    // with some slack; the report then shows the club's estimate.
    let level_ok = match brief.target {
        Target::FirstTeam => ab >= level - 2.0,
        Target::Squad => ab >= level - 9.0,
        Target::Prospect => age <= 21 && f64::from(p.hidden.potential) >= level - 2.0,
        Target::Any => true,
    };
    let wage_ok = brief.max_wage.is_none_or(|w| p.contract.as_ref().is_none_or(|c| c.wage_weekly <= w));
    pos_ok
        && level_ok
        && wage_ok
        && brief.min_age.is_none_or(|a| age >= a)
        && brief.max_age.is_none_or(|a| age <= a)
        && brief.max_value.is_none_or(|v| value <= v)
}

fn focus_text(world: &World, focus: &Focus) -> String {
    match focus {
        Focus::Competition { id } => world.competition(*id).map(|c| c.name.clone()).unwrap_or_else(|| "a league".into()),
        Focus::Club { id } => world.club(*id).map(|c| c.name.clone()).unwrap_or_else(|| "a club".into()),
        Focus::Region { name } => format!("the {name} region"),
        Focus::FreeAgents => "free agents".into(),
        Focus::Youth => "young players".into(),
        Focus::Everywhere => "the whole country".into(),
        Focus::Nation { code } => world.nation_name(code),
        Focus::Match { .. } => "one match".into(),
        Focus::Tournament { key, nation } => super::scouting::view::tournament_name(world, key, nation.as_deref()),
    }
}

fn staff_of(world: &World, id: Id) -> Option<&Staff> {
    world.staff.iter().find(|s| s.id == id)
}

/// Daily recruitment upkeep: weekly scouting and finished single reports.
pub fn daily(world: &World, career: &mut Career) {
    let today = career.date;
    let club = career.club_id;
    // Targeted single-player checks (from Player Profile, ReportDialog "Second look", or chat):
    // grant incremental knowledge and remove finished entries so the queue stays bounded.
    let mut ready = Vec::new();
    career.market.scouting.retain(|r| {
        if r.ready <= today {
            ready.push((r.player_id, r.scout_id));
            false
        } else {
            true
        }
    });
    let (_, deeper) = career.scouting.philosophy.work();
    for (id, assigned) in ready {
        let Some(p) = world.player(id) else { continue };
        let scout = assigned
            .and_then(|sid| staff_of(world, sid).filter(|s| s.club_id == Some(club) && super::scouting::people::is_scout(s)))
            .or_else(|| world.club_staff(club).filter(|s| super::scouting::people::is_scout(s)).max_by_key(|s| (s.attributes.judging_ability, s.id)));
        let (judge, fam) = match scout {
            Some(s) => (
                s.attributes.judging_ability,
                super::scouting::people::familiarity(world, career, s, &super::scouting::nation_of(world, p)),
            ),
            None => (45, 30.0),
        };
        let raw_gain = f64::from(24 + judge / 4) + f64::from(fam) * 0.12;
        let gain = (raw_gain * deeper).round().clamp(20.0, 50.0) as u8;
        // Start from at least current effective knowledge (including area base) so the check always moves the needle.
        let cur = knowledge(world, career, p);
        let next = cur.saturating_add(gain).min(100);
        let entry = career.recruit.knowledge.entry(id).or_insert(0);
        *entry = (*entry).max(next);
        put_report(career, id, scout.map(|s| (s.id, s.person.full_name())), None);
        super::scouting::opinion::form(world, career, scout.map(|s| s.id), p, false, &[]);
        if let Some(s) = scout {
            super::scouting::network::learn_area(world, career, s.id, &super::scouting::nation_of(world, p), p);
        }
    }
    // Scouts who left the club drop their assignments; finished ones end.
    let mut ended = Vec::new();
    career.recruit.assignments.retain(|a| {
        let here = staff_of(world, a.scout_id).is_some_and(|s| s.club_id == Some(club));
        let over = a.until.is_some_and(|u| u < today);
        if !here || over {
            ended.push((a.scout_id, a.watched, here));
        }
        here && !over
    });
    for (scout, watched, here) in ended {
        if !here {
            super::scouting::on_scout_left(career, scout);
        }
        let name = staff_of(world, scout).map(|s| s.person.full_name()).unwrap_or_default();
        let why = if here { "has finished the assignment" } else { "has left the club, so the assignment is closed" };
        career.message("Chief scout", "Assignment over", format!("{name} {why} after watching {watched} players."));
    }
    if today.weekday() != 0 || career.recruit.assignments.is_empty() {
        return;
    }
    let level = market::first_eleven_level(world, club);
    let mut rng = Rng::new(career.seed ^ hash_str(&format!("recruit-{today}")));
    let mut lines = Vec::new();
    let assignments = career.recruit.assignments.clone();
    let home = super::scouting::home_nation(world, career);
    let abroad_ok = super::scouting::network::abroad_allowed(career);
    let (more, deeper) = career.scouting.philosophy.work();
    let mut out_of_money = Vec::new();
    for a in assignments {
        let Some(s) = staff_of(world, a.scout_id) else { continue };
        if matches!(a.focus, Focus::Match { .. }) || career.scouting.stuck.contains_key(&s.id) {
            continue;
        }
        let nations = super::scouting::work::focus_nations(world, &a.focus);
        if !abroad_ok && nations.iter().any(|n| !n.is_empty() && *n != home) {
            out_of_money.push(s.person.full_name());
            continue;
        }
        let domestic_only = !abroad_ok && matches!(a.focus, Focus::Everywhere | Focus::FreeAgents | Focus::Youth);
        let judge = s.attributes.judging_ability;
        let mut pool: Vec<&Player> = world
            .players
            .iter()
            .filter(|p| p.club_id != Some(club) && !p.loan.as_ref().is_some_and(|l| l.parent_id == club))
            .filter(|p| !domestic_only || super::scouting::nation_of(world, p) == home)
            .filter(|p| focus_matches(world, &a.focus, p))
            .filter(|p| brief_matches(world, career, &a.brief, p, level))
            .filter(|p| career.recruit.knowledge.get(&p.id).copied().unwrap_or(0) < 100)
            .collect();
        // Least-known first, with some chance in the order.
        rng.shuffle(&mut pool);
        pool.sort_by_key(|p| career.recruit.knowledge.get(&p.id).copied().unwrap_or(0) / 25);
        // Tournaments and youth work: the best young talents stand out first.
        if matches!(a.focus, Focus::Tournament { .. }) {
            pool.sort_by_key(|p| std::cmp::Reverse(p.hidden.potential / 6));
        }
        let count = 2 + usize::from(judge >= 55) + usize::from(s.personality.adaptability >= 60) + usize::from(rng.chance(0.4));
        let count = ((count as f64) * more).round().max(1.0) as usize;
        let gain = ((f64::from((30 + judge / 3).min(70)) * deeper).round() as u8).clamp(1, 90);
        let mut seen = 0;
        for p in pool.into_iter().take(count) {
            learn(career, p.id, gain);
            put_report(career, p.id, Some((s.id, s.person.full_name())), Some(a.id));
            let mut tags = Vec::new();
            if matches!(a.focus, Focus::Tournament { .. }) {
                tags.push(super::scouting::Tag::Tournament);
            }
            // Lower leagues the data packs miss: adaptable scouts dig out gems.
            let low = p.club_id.and_then(|c| world.club(c)).is_some_and(|c| c.tier >= 3 || world.competition(c.competition_id).is_some_and(|x| !x.playable));
            if low && s.personality.adaptability >= 60 && (f64::from(p.ability) >= level - 3.0 || f64::from(p.hidden.potential) >= level + 2.0) {
                tags.push(super::scouting::Tag::HiddenGem);
            }
            super::scouting::on_watch(world, career, s.id, p, &tags);
            let (lo, hi, pot) = estimate(world, career, p);
            let (g, _, _) = grade(world, career, p, lo, hi, pot);
            if g <= Grade::B {
                lines.push(format!("{} ({}, {}) graded {:?}", p.person.full_name(), crate::talk::position_word(p.position), world.age(&p.person), g));
            }
            seen += 1;
        }
        if let Some(x) = career.recruit.assignments.iter_mut().find(|x| x.id == a.id) {
            x.watched += seen;
        }
    }
    if career.recruit.reports.len() > MAX_REPORTS {
        let shortlist = career.market.shortlist.clone();
        let mut excess = career.recruit.reports.len() - MAX_REPORTS;
        career.recruit.reports.retain(|r| {
            if excess > 0 && !shortlist.contains(&r.player_id) {
                excess -= 1;
                false
            } else {
                true
            }
        });
    }
    if !out_of_money.is_empty() {
        career.message(
            "Chief scout",
            "Scouting budget spent",
            format!("The scouting budget is spent, so {} stayed at home this week instead of travelling abroad.", out_of_money.join(", ")),
        );
    }
    if !lines.is_empty() {
        career.message("Chief scout", "Scouting reports", format!("This week's best finds: {}. See Recruitment for the full reports.", lines.join("; ")));
    }
}

pub(crate) fn put_report(career: &mut Career, player_id: Id, scout: Option<(Id, String)>, assignment: Option<u32>) {
    let date = career.date;
    career.recruit.reports.retain(|r| r.player_id != player_id);
    let (scout_id, scout) = scout.map(|(i, n)| (Some(i), n)).unwrap_or((None, "Scouting network".into()));
    career.recruit.reports.push(Report { player_id, scout_id, scout, date, assignment, new: true });
}

// --------------------------------------------------------------- actions

fn trades(career: &Career) -> Result<Id, String> {
    if career.sacked {
        return Err("the career is over".into());
    }
    if !career.seat.trades() {
        return Err("the manager or director runs recruitment".into());
    }
    Ok(career.club_id)
}

pub fn assign(world: &World, career: &mut Career, scout_id: Id, focus: Focus, brief: Brief, months: Option<u8>) -> Result<(), String> {
    assign_days(world, career, scout_id, focus, brief, months.map(|m| u16::from(m.clamp(1, 12)) * 30))
}

/// [`assign`] with the length in days (7 for a week, up to a season);
/// `None` runs until cancelled.
pub fn assign_days(world: &World, career: &mut Career, scout_id: Id, focus: Focus, brief: Brief, days: Option<u16>) -> Result<(), String> {
    let club = trades(career)?;
    let s = staff_of(world, scout_id).ok_or("unknown scout")?;
    if s.club_id != Some(club) || !super::scouting::people::is_scout(s) {
        return Err("only your own scouts take assignments".into());
    }
    match &focus {
        Focus::Competition { id } => {
            world.competition(*id).ok_or("unknown competition")?;
        }
        Focus::Club { id } => {
            if *id == club {
                return Err("your scouts already know your own squad".into());
            }
            world.club(*id).ok_or("unknown club")?;
        }
        Focus::Region { name } if !world.clubs.iter().any(|c| &c.region == name) => return Err("no clubs in that region".into()),
        Focus::Nation { code } if !world.nations.iter().any(|n| &n.code == code) => return Err("unknown nation".into()),
        Focus::Match { fixture } => {
            let f = career.season.fixtures.iter().find(|f| f.id == *fixture).ok_or("unknown match")?;
            if f.result.is_some() || f.date <= career.date {
                return Err("That match has been played.".into());
            }
            if f.home == club || f.away == club {
                return Err("Your scouts already watch your own matches.".into());
            }
        }
        Focus::Tournament { key, nation } => super::scouting::view::tournament_open(world, career, key, nation.as_deref())?,
        _ => {}
    }
    if let (Some(a), Some(b)) = (brief.min_age, brief.max_age) {
        if a > b {
            return Err("the youngest age is above the oldest".into());
        }
    }
    let until = match &focus {
        Focus::Match { fixture } => career.season.fixtures.iter().find(|f| f.id == *fixture).map(|f| f.date),
        _ => days.map(|d| career.date.add_days(i64::from(d.clamp(7, 366)))),
    };
    career.recruit.assignments.retain(|a| a.scout_id != scout_id);
    career.recruit.next_id += 1;
    let id = career.recruit.next_id;
    career.recruit.assignments.push(Assignment { id, scout_id, focus, brief, started: career.date, until, watched: 0 });
    Ok(())
}

pub fn cancel(career: &mut Career, assignment: u32) -> Result<(), String> {
    trades(career)?;
    let before = career.recruit.assignments.len();
    career.recruit.assignments.retain(|a| a.id != assignment);
    if before == career.recruit.assignments.len() {
        return Err("no such assignment".into());
    }
    Ok(())
}

pub fn mark_seen(career: &mut Career, player_id: Option<Id>) {
    for r in career.recruit.reports.iter_mut().filter(|r| player_id.is_none_or(|p| p == r.player_id)) {
        r.new = false;
    }
}

pub fn toggle_staff_shortlist(career: &mut Career, staff_id: Id) {
    let list = &mut career.recruit.staff_shortlist;
    if let Some(i) = list.iter().position(|&s| s == staff_id) {
        list.remove(i);
    } else {
        list.push(staff_id);
    }
}

// ----------------------------------------------------------------- views

#[derive(Debug, Clone, Serialize)]
pub struct ScoutView {
    pub id: Id,
    pub name: String,
    pub age: u32,
    pub judging_ability: u8,
    pub judging_potential: u8,
    pub adaptability: u8,
    pub assignment: Option<AssignmentView>,
}

#[derive(Debug, Clone, Serialize)]
pub struct AssignmentView {
    #[serde(flatten)]
    pub assignment: Assignment,
    pub focus_text: String,
    pub scout: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct ReportRow {
    pub player: market::MarketPlayer,
    pub knowledge: u8,
    /// False until the scouts have seen enough to give a grade.
    pub graded: bool,
    pub grade: Grade,
    pub grade_text: &'static str,
    /// Half stars, 1 to 10.
    pub current_stars: u8,
    pub potential_stars: u8,
    pub scout: String,
    pub date: Date,
    pub new: bool,
}

#[derive(Debug, Clone, Serialize)]
pub struct RecruitView {
    pub can_act: bool,
    pub scouts: Vec<ScoutView>,
    pub assignments: Vec<AssignmentView>,
    pub reports: Vec<ReportRow>,
    pub new_reports: usize,
    pub shortlist: Vec<ReportRow>,
    /// Single-player reports still being written: (player, name, ready).
    pub pending: Vec<(Id, String, Date)>,
    pub competitions: Vec<(Id, String)>,
    pub regions: Vec<String>,
    pub squad_level: u8,
    pub judging: (u8, u8),
}

fn assignment_view(world: &World, a: &Assignment) -> AssignmentView {
    AssignmentView {
        focus_text: focus_text(world, &a.focus),
        scout: staff_of(world, a.scout_id).map(|s| s.person.full_name()).unwrap_or_default(),
        assignment: a.clone(),
    }
}

pub fn report_row(world: &World, career: &Career, p: &Player) -> ReportRow {
    let player = market::market_player(world, career, p);
    let (g, now, future) = grade(world, career, p, player.ability_lo, player.ability_hi, player.potential);
    let rep = career.recruit.reports.iter().find(|r| r.player_id == p.id);
    let k = knowledge(world, career, p);
    ReportRow {
        knowledge: k,
        graded: k >= GRADED() || rep.is_some(),
        grade: g,
        grade_text: g.text(),
        current_stars: now,
        potential_stars: future,
        scout: rep.map(|r| r.scout.clone()).unwrap_or_default(),
        date: rep.map(|r| r.date).unwrap_or(career.date),
        new: rep.is_some_and(|r| r.new),
        player,
    }
}

pub fn view(world: &World, career: &Career) -> RecruitView {
    crate::model::squad_index::with(world, || {
        let club = career.club_id;
        let ctx = EstimateCtx::new(world, career);
        let assignments: Vec<AssignmentView> = career.recruit.assignments.iter().map(|a| assignment_view(world, a)).collect();
        let scouts = world
            .club_staff(club)
            .filter(|s| super::scouting::people::is_scout(s))
            .map(|s| ScoutView {
                id: s.id,
                name: s.person.full_name(),
                age: world.age(&s.person),
                judging_ability: s.attributes.judging_ability,
                judging_potential: s.attributes.judging_potential,
                adaptability: s.personality.adaptability,
                assignment: assignments.iter().find(|a| a.assignment.scout_id == s.id).cloned(),
            })
            .collect();
        let mut reports: Vec<ReportRow> = career
            .recruit
            .reports
            .iter()
            .rev()
            .filter_map(|r| world.player(r.player_id))
            .filter(|p| p.club_id != Some(club))
            .map(|p| ctx.report_row(world, career, p))
            .collect();
        reports.sort_by(|a, b| b.new.cmp(&a.new).then(a.grade.cmp(&b.grade)).then(b.date.cmp(&a.date)));
        let shortlist = career.market.shortlist.iter().filter_map(|&id| world.player(id)).map(|p| ctx.report_row(world, career, p)).collect();
        let mut regions: Vec<String> = world.clubs.iter().map(|c| c.region.clone()).collect();
        regions.sort();
        regions.dedup();
        let mut competitions: Vec<(Id, u8, String)> =
            world.competitions.iter().filter(|c| c.kind == crate::model::CompetitionKind::League).map(|c| (c.id, c.tier.unwrap_or(9), c.name.clone())).collect();
        competitions.sort_by_key(|c| (c.1, c.0));
        RecruitView {
            can_act: career.seat.trades() && !career.sacked,
            scouts,
            new_reports: reports.iter().filter(|r| r.new).count(),
            assignments,
            reports,
            shortlist,
            pending: career
                .market
                .scouting
                .iter()
                .filter(|r| r.ready > career.date)
                .filter_map(|r| world.player(r.player_id).map(|p| (p.id, p.person.full_name(), r.ready)))
                .collect(),
            competitions: competitions.into_iter().map(|(id, _, n)| (id, n)).collect(),
            regions,
            squad_level: ctx.squad_level.round() as u8,
            judging: (ctx.judge_a, ctx.judge_p),
        }
    })
}

/// A full scouting report on one player.
#[derive(Debug, Clone, Serialize)]
pub struct FullReport {
    #[serde(flatten)]
    pub row: ReportRow,
    pub nationality: String,
    pub foot: crate::model::Foot,
    pub height_cm: u8,
    pub other_positions: Vec<Position>,
    pub pros: Vec<String>,
    pub cons: Vec<String>,
    pub personality: Vec<String>,
    pub verdict: String,
    pub asking_price: Option<i64>,
    pub interest: Option<String>,
    pub expected_wage: Option<i64>,
    pub season: Option<(u16, u16, u16, Option<f32>)>,
}

pub fn full_report(world: &World, career: &Career, player_id: Id) -> Result<FullReport, String> {
    let p = world.player(player_id).ok_or("unknown player")?;
    let row = report_row(world, career, p);
    let k = row.knowledge;
    let values = seen_attributes(world, career, p).values();
    let names = crate::model::Attributes::NAMES;
    let keeper = p.position == Position::GK;
    let relevant = |n: &str| {
        let gk = crate::model::Attributes::is_goalkeeping(n);
        n != "aggression" && (gk == keeper || matches!(n, "decisions" | "composure" | "concentration" | "work_rate"))
    };
    let mut ranked: Vec<(&str, u8)> = names.iter().zip(values.iter()).filter(|(n, _)| relevant(n)).map(|(n, v)| (*n, *v)).collect();
    ranked.sort_by(|a, b| b.1.cmp(&a.1).then(a.0.cmp(b.0)));
    // The more the club knows, the more the scout says.
    let say = 1 + usize::from(k >= 40) + usize::from(k >= KNOWN());
    let word = |n: &str| n.replace('_', " ");
    let mut pros: Vec<String> = ranked.iter().filter(|(_, v)| *v >= 62).take(say).map(|(n, _)| format!("Strong {}", word(n))).collect();
    let mut cons: Vec<String> = ranked.iter().rev().filter(|(_, v)| *v < 45).take(say).map(|(n, _)| format!("Weak {}", word(n))).collect();
    let age = world.age(&p.person);
    let today = career.date;
    if let Some(c) = &p.contract {
        let months = today.days_until(c.expires) / 30;
        if months <= 12 {
            pros.push(format!("Contract ends {} ({} months)", c.expires, months.max(0)));
        }
    } else {
        pros.push("Free agent: no fee".into());
    }
    if age >= 31 {
        cons.push(format!("Aged {age}: few years left at this level"));
    } else if age <= 21 && row.potential_stars > row.current_stars + 1 {
        pros.push("Young with room to grow".into());
    }
    let mut personality = Vec::new();
    if k >= POTENTIAL_SHOWS() {
        let h = &p.hidden;
        let pick = |v: u8, hi: &str, lo: &str| {
            if v >= 70 {
                Some(hi.to_string())
            } else if v <= 30 {
                Some(lo.to_string())
            } else {
                None
            }
        };
        personality.extend(pick(h.personality.professionalism, "Model professional", "Casual about training"));
        personality.extend(pick(h.personality.ambition, "Driven to reach the top", "Content where he is"));
        personality.extend(pick(h.personality.temperament, "Keeps a cool head", "Hot-headed"));
        personality.extend(pick(h.consistency, "Reliable week to week", "Blows hot and cold"));
        if k >= KNOWN() {
            personality.extend(pick(h.injury_proneness, "Picks up knocks easily", "Rarely injured"));
            personality.extend(pick(h.personality.loyalty, "Loyal to his club", "Always has an eye on a move"));
        }
        if personality.is_empty() {
            personality.push("A balanced personality".into());
        }
    } else {
        personality.push("The scouts need to see more of him to judge his character".into());
    }
    let enquiry = if career.seat.trades() && p.club_id != Some(career.club_id) { market::enquire(world, career, player_id).ok() } else { None };
    let season = {
        let lines: Vec<_> = career.season.stats.values().filter_map(|c| c.get(&player_id)).collect();
        let apps: u16 = lines.iter().map(|l| l.apps).sum();
        let rating: f32 = lines.iter().map(|l| l.rating_sum).sum();
        (!lines.is_empty()).then(|| {
            (
                apps,
                lines.iter().map(|l| l.goals).sum(),
                lines.iter().map(|l| l.assists).sum(),
                (apps > 0).then(|| (rating / f32::from(apps) * 10.0).round() / 10.0),
            )
        })
    };
    let verdict = match row.grade {
        Grade::A => format!("{} would be one of our best players straight away.", p.person.full_name()),
        Grade::B => format!("{} is good enough to start for us.", p.person.full_name()),
        Grade::C if age <= 21 => format!("{} could grow into a first-team player here.", p.person.full_name()),
        Grade::C => format!("{} would add depth to the squad.", p.person.full_name()),
        Grade::D => format!("{} is below the level of our squad.", p.person.full_name()),
    };
    let verdict = if k < 40 { format!("{verdict} (Early view: the scouts have seen little of him.)") } else { verdict };
    Ok(FullReport {
        nationality: p.person.nationality.clone(),
        foot: p.foot,
        height_cm: p.appearance.height_cm,
        other_positions: p.other_positions.clone(),
        pros,
        cons,
        personality,
        verdict,
        asking_price: enquiry.as_ref().map(|e| e.asking_price),
        interest: enquiry.as_ref().map(|e| e.interest_note.clone()),
        expected_wage: enquiry.as_ref().map(|e| e.expected_wage),
        season,
        row,
    })
}

// ----------------------------------------------------------- staff search

#[derive(Debug, Clone, Default, Deserialize)]
pub struct StaffSearch {
    #[serde(default)]
    pub name: Option<String>,
    #[serde(default)]
    pub role: Option<StaffRole>,
    #[serde(default)]
    pub free_only: bool,
    #[serde(default)]
    pub shortlist: bool,
    #[serde(default)]
    pub min_rating: Option<u8>,
    #[serde(default)]
    pub max_age: Option<u32>,
}

#[derive(Debug, Clone, Serialize)]
pub struct StaffCandidate {
    pub id: Id,
    pub name: String,
    pub age: u32,
    pub nationality: String,
    pub role: StaffRole,
    pub reputation: u8,
    /// The attributes that matter for the role, averaged.
    pub rating: u8,
    pub attributes: StaffAttributes,
    pub adaptability: u8,
    pub club_id: Option<Id>,
    pub club: String,
    pub wage: Option<i64>,
    pub contract_expires: Option<Date>,
    pub demand: i64,
    pub compensation: i64,
    pub willing: bool,
    pub note: String,
    pub shortlisted: bool,
    pub own: bool,
    pub preferred_formation: String,
    pub preferred_style: crate::model::PlayingStyle,
}

/// The attributes that make someone good at a staff job.
pub fn role_rating(role: StaffRole, a: &StaffAttributes) -> u8 {
    use StaffRole::*;
    let avg = |v: &[u8]| (v.iter().map(|&x| u32::from(x)).sum::<u32>() / v.len() as u32) as u8;
    // A role's own rating, with older saves (specialisms not yet filled) read as before.
    let or = |v: u8, fallback: u8| if v == 0 { fallback } else { v };
    match role {
        Manager | NationalCoach => avg(&[a.tactical, a.man_management, a.motivation, or(a.authority, a.man_management)]),
        AssistantManager => avg(&[a.coaching, a.man_management, a.tactical]),
        Coach => avg(&[a.coaching, a.tactical]),
        GoalkeepingCoach => avg(&[or(a.goalkeeping(), a.coaching), a.coaching, a.discipline]),
        FitnessCoach => avg(&[a.fitness, a.discipline]),
        Physio => avg(&[a.medical, a.fitness]),
        Scout => avg(&[a.judging_ability, a.judging_potential]),
        Analyst => avg(&[or(a.analysing_data, a.tactical), or(a.judging_team_data, a.tactical), or(a.presenting_data, a.judging_ability), a.tactical]),
        YouthCoach => avg(&[a.youth_development, a.coaching]),
        DirectorOfFootball => avg(&[a.judging_ability, or(a.judging_staff, a.judging_ability), or(a.negotiating, a.man_management), a.man_management]),
        TechnicalDirector => avg(&[a.tactical, a.coaching, or(a.judging_staff, a.judging_ability), a.youth_development]),
        HeadOfYouthDevelopment => avg(&[a.youth_development, a.coaching, a.judging_potential, a.man_management]),
        LoanManager => avg(&[or(a.negotiating, a.man_management), a.judging_ability, a.man_management]),
        ChiefScout => avg(&[a.judging_ability, a.judging_potential, or(a.judging_staff, a.judging_ability)]),
        RecruitmentAnalyst => avg(&[or(a.analysing_data, a.tactical), or(a.judging_player_data, a.judging_ability), a.judging_potential]),
        HeadPerformanceAnalyst => avg(&[or(a.analysing_data, a.tactical), or(a.judging_team_data, a.tactical), or(a.presenting_data, a.man_management)]),
        SetPieceCoach => avg(&[or(a.set_pieces, a.coaching), a.tactical]),
        SportsScientist => avg(&[or(a.sports_science, a.fitness), a.medical]),
        HeadOfSportsScience => avg(&[or(a.sports_science, a.fitness), a.fitness, a.man_management]),
        HeadPhysio => avg(&[a.medical, or(a.sports_science, a.fitness), a.man_management]),
        ViceChairman | NonExecutiveDirector => avg(&[a.man_management, or(a.negotiating, a.man_management)]),
        ChiefExecutive => avg(&[a.man_management, or(a.negotiating, a.man_management), a.discipline]),
        FinanceDirector => avg(&[or(a.negotiating, a.man_management), a.discipline]),
        CommercialDirector => avg(&[or(a.negotiating, a.man_management), or(a.presenting_data, a.man_management)]),
    }
}

/// Most of each job a club may employ.
pub fn role_limit(role: StaffRole) -> usize {
    use StaffRole::*;
    match role {
        Manager | AssistantManager | NationalCoach => 1,
        Coach | Scout => 8,
        GoalkeepingCoach => 2,
        FitnessCoach | Analyst | YouthCoach => 3,
        Physio => 4,
        SportsScientist | RecruitmentAnalyst => 2,
        DirectorOfFootball
        | TechnicalDirector
        | HeadOfYouthDevelopment
        | LoanManager
        | ChiefScout
        | HeadPerformanceAnalyst
        | SetPieceCoach
        | HeadOfSportsScience
        | HeadPhysio
        | ViceChairman
        | ChiefExecutive
        | FinanceDirector
        | CommercialDirector => 1,
        NonExecutiveDirector => 3,
    }
}

/// Expiry date for a new staff contract of `years` seasons starting on `today`.
pub(crate) fn staff_contract_end(today: Date, years: u8) -> Date {
    Date::new(today.year + i32::from(years.clamp(1, 4)), 6, 30)
}

/// Weekly wage multiplier for coaching qualifications on roles that use badges.
pub(crate) fn badge_wage_mult(s: &Staff) -> f64 {
    if s.role == StaffRole::Manager || super::extra::staffroom::is_coaching_role(s.role) {
        1.0 + f64::from(s.profile.badge.level()) * 0.03
    } else {
        1.0
    }
}

/// Weekly wage a staff member asks of a club.
pub fn staff_demand(world: &World, club: Id, s: &Staff) -> i64 {
    let tier = world.club(club).map(|c| c.tier).unwrap_or(4);
    let base = [40_000.0, 9_000.0, 3_500.0, 1_800.0, 500.0][crate::worldgen::tier_index(tier)];
    let mut w = base * s.role.wage_share() * (0.6 + f64::from(s.reputation) / 100.0) * badge_wage_mult(s);
    if let Some(c) = &s.contract {
        w = w.max(c.wage_weekly as f64 * 1.15);
    }
    ((w / 50.0).round() as i64 * 50).max(100)
}

/// What a club wants for releasing an employed staff member.
pub fn compensation(today: Date, s: &Staff) -> i64 {
    match (&s.contract, s.club_id) {
        (Some(c), Some(_)) => {
            let weeks = (today.days_until(c.expires) / 7).max(4);
            (c.wage_weekly * weeks / 2 / 1000).max(1) * 1000
        }
        _ => 0,
    }
}

fn willing_with_tolerance(world: &World, club: Id, s: &Staff, tolerance: i32) -> Result<(), String> {
    let Some(me) = world.club(club) else { return Err("unknown club".into()) };
    let name = s.person.full_name();
    if i32::from(s.reputation) > i32::from(me.reputation) + 25 + tolerance {
        return Err(format!("{name} thinks the job is beneath him."));
    }
    if let Some(theirs) = s.club_id.and_then(|c| world.club(c)) {
        if i32::from(theirs.reputation) > i32::from(me.reputation) + 8 + tolerance {
            return Err(format!("{name} is happy at {}, a bigger club.", theirs.name));
        }
    }
    Ok(())
}

fn willing(world: &World, club: Id, s: &Staff) -> Result<(), String> {
    willing_with_tolerance(world, club, s, 0)
}

fn candidate(world: &World, career: &Career, s: &Staff) -> StaffCandidate {
    let club = career.club_id;
    let w = willing(world, club, s);
    let own = s.club_id == Some(club);
    StaffCandidate {
        id: s.id,
        name: s.person.full_name(),
        age: world.age(&s.person),
        nationality: s.person.nationality.clone(),
        role: s.role,
        reputation: s.reputation,
        rating: role_rating(s.role, &s.attributes),
        attributes: s.attributes.clone(),
        adaptability: s.personality.adaptability,
        club_id: s.club_id,
        club: s.club_id.and_then(|c| world.club(c)).map(|c| c.name.clone()).unwrap_or_else(|| "Unattached".into()),
        wage: s.contract.as_ref().map(|c| c.wage_weekly),
        contract_expires: s.contract.as_ref().map(|c| c.expires),
        demand: staff_demand(world, club, s),
        compensation: if own { 0 } else { compensation(career.date, s) },
        willing: own || w.is_ok(),
        note: if own { "Works for you".into() } else { w.err().unwrap_or_else(|| "Open to talks".into()) },
        shortlisted: career.recruit.staff_shortlist.contains(&s.id),
        own,
        preferred_formation: s.preferred_formation.clone(),
        preferred_style: s.preferred_style,
    }
}

/// The player's own staff seat cannot be hired or sacked from here.
fn my_staff_id(career: &Career) -> Option<Id> {
    match career.seat.person {
        Some(super::roles::PersonSeat::Staff { id, .. }) => Some(id),
        _ => None,
    }
}

pub fn staff_search(world: &World, career: &Career, q: &StaffSearch) -> Vec<StaffCandidate> {
    let name = q.name.as_ref().map(|n| n.to_lowercase()).filter(|n| !n.is_empty());
    let mut out: Vec<StaffCandidate> = world
        .staff
        .iter()
        .filter(|s| s.club_id != Some(career.club_id) && s.role.is_backroom())
        .filter(|s| q.role.is_none_or(|r| s.role == r))
        .filter(|s| !q.free_only || s.club_id.is_none())
        .filter(|s| !q.shortlist || career.recruit.staff_shortlist.contains(&s.id))
        .filter(|s| q.max_age.is_none_or(|a| world.age(&s.person) <= a))
        .filter(|s| name.as_ref().is_none_or(|n| s.person.full_name().to_lowercase().contains(n.as_str())))
        .map(|s| candidate(world, career, s))
        .filter(|c| q.min_rating.is_none_or(|m| c.rating >= m))
        .collect();
    out.sort_by(|a, b| b.rating.cmp(&a.rating).then(b.reputation.cmp(&a.reputation)).then(a.id.cmp(&b.id)));
    out.truncate(200);
    out
}

pub fn my_staff(world: &World, career: &Career) -> Vec<StaffCandidate> {
    let mut v: Vec<StaffCandidate> = world.club_staff(career.club_id).map(|s| candidate(world, career, s)).collect();
    v.sort_by_key(|c| (c.role as u8, std::cmp::Reverse(c.rating)));
    v
}

fn can_hire(career: &Career) -> Result<Id, String> {
    if career.sacked {
        return Err("the career is over".into());
    }
    if !career.seat.at_club() {
        return Err("only the club's owner, director or manager hires staff".into());
    }
    Ok(career.club_id)
}

fn check_hireable(world: &World, career: &Career, club: Id, s: &Staff) -> Result<(), String> {
    if s.club_id == Some(club) {
        return Err("already works for you".into());
    }
    if s.role == StaffRole::Manager {
        return Err("Managers are appointed from the Club screen.".into());
    }
    if !s.role.is_backroom() {
        return Err("Board directors and national team coaches cannot be hired as backroom staff.".into());
    }
    if Some(s.id) == my_staff_id(career) {
        return Err("that is you".into());
    }
    let have = world.club_staff(club).filter(|x| x.role == s.role).count();
    if have >= role_limit(s.role) {
        return Err(format!("You already have {have}, the most the club can employ in that job. Release one first."));
    }
    Ok(())
}

fn finalize_hire(world: &mut World, career: &mut Career, club: Id, s: &Staff, wage: i64, years: u8) -> Result<(Date, i64), String> {
    if wage > market::wage_room(world, club) {
        return Err(format!("That would break the wage budget: only {} a week is free.", market::money(market::wage_room(world, club).max(0))));
    }
    let comp = compensation(career.date, s);
    let balance = world.club(club).map(|c| c.finances.balance).unwrap_or(0);
    if comp > 0 && comp > balance {
        return Err(format!(
            "{} wants {} in compensation, more than the club has.",
            s.club_id.and_then(|c| world.club(c)).map(|c| c.name.clone()).unwrap_or_default(),
            market::money(comp)
        ));
    }
    let from = s.club_id;
    let expires = staff_contract_end(career.date, years);
    if let Some(x) = world.staff.iter_mut().find(|x| x.id == s.id) {
        x.club_id = Some(club);
        x.contract = Some(crate::model::Contract { wage_weekly: wage, expires, squad_number: None, release_clause: None, terms: Default::default() });
    }
    if let Some(from) = from {
        if comp > 0 {
            if let Some(c) = world.clubs.iter_mut().find(|c| c.id == club) {
                c.finances.balance -= comp;
            }
            if let Some(cs) = career.clubs.get_mut(&club) {
                cs.ledger.fees_and_bonuses += comp;
            }
            if let Some(c) = world.clubs.iter_mut().find(|c| c.id == from) {
                c.finances.balance += comp;
            }
            if let Some(cs) = career.clubs.get_mut(&from) {
                cs.ledger.transfers_in += comp;
            }
        }
        backfill(world, career, from, s.role);
    }
    career.recruit.staff_shortlist.retain(|&x| x != s.id);
    Ok((expires, comp))
}

/// Hires a staff member on `wage` a week for `years`; an employed one costs
/// compensation to their club.
pub fn hire_staff(world: &mut World, career: &mut Career, staff_id: Id, wage: i64, years: u8) -> Result<String, String> {
    let club = can_hire(career)?;
    let s = staff_of(world, staff_id).ok_or("unknown staff member")?.clone();
    check_hireable(world, career, club, &s)?;
    willing(world, club, &s)?;
    let demand = staff_demand(world, club, &s);
    if wage * 10 < demand * 9 {
        return Err(format!("{} wants at least {} a week.", s.person.full_name(), market::money(demand * 9 / 10)));
    }
    let (expires, comp) = finalize_hire(world, career, club, &s, wage, years)?;
    let role = label(s.role);
    let text = if comp > 0 {
        format!("{} joins as {role} on {} a week until {expires}, after {} compensation.", s.person.full_name(), market::money(wage), market::money(comp))
    } else {
        format!("{} joins as {role} on {} a week until {expires}.", s.person.full_name(), market::money(wage))
    };
    career.message("Club secretary", "Staff appointment", text.clone());
    Ok(text)
}

/// Invites a loyal former colleague or high-trust contact through backroom loyalty.
/// Enforces every club hiring rule (role guard, role limits, wage room, contract,
/// compensation, and rival backfill), while offering a softer willingness check
/// and a 10% loyalty wage discount.
pub(crate) fn hire_loyal_staff(world: &mut World, career: &mut Career, staff_id: Id, former: bool, trust: i8) -> Result<String, String> {
    let club = can_hire(career)?;
    let s = staff_of(world, staff_id).ok_or("Staff member not found.")?.clone();
    check_hireable(world, career, club, &s)?;
    if !former && trust < 15 {
        return Err(format!("{} does not have a strong enough personal connection to follow you here.", s.person.full_name()));
    }
    // Loyalty softens the reputation gap so trusted colleagues can follow you down a level.
    let tolerance = i32::from(trust.max(0)) / 2 + if former { 10 } else { 0 };
    willing_with_tolerance(world, club, &s, tolerance.min(30))?;
    let demand = staff_demand(world, club, &s);
    let wage = ((demand as f64 * 0.90) / 50.0).round() as i64 * 50;
    let wage = wage.max(100);
    let (expires, comp) = finalize_hire(world, career, club, &s, wage, 2)?;
    crate::talk::relations::adjust(career, crate::talk::Who::Staff(staff_id), crate::talk::Who::User, 6, 4, 0);
    let role = label(s.role);
    let text = if comp > 0 {
        format!(
            "{} accepted your personal invitation and joins as {role} on {} a week until {expires}, after {} compensation.",
            s.person.full_name(),
            market::money(wage),
            market::money(comp)
        )
    } else {
        format!("{} accepted your personal invitation and joins as {role} on {} a week until {expires}.", s.person.full_name(), market::money(wage))
    };
    career.message("Club secretary", "Staff appointment", text.clone());
    Ok(text)
}

/// A club that lost a staff member hires the best unattached one in the job.
fn backfill(world: &mut World, career: &Career, club: Id, role: StaffRole) {
    let badge_counts = role == StaffRole::Manager || super::extra::staffroom::is_coaching_role(role);
    let Some(pick) = world
        .staff
        .iter()
        .filter(|s| s.club_id.is_none() && s.role == role)
        .max_by_key(|s| {
            let badge_edge = if badge_counts { u16::from(s.profile.badge.level()) * 2 } else { 0 };
            (u16::from(s.reputation) + badge_edge, std::cmp::Reverse(s.id))
        })
        .map(|s| s.id)
    else {
        return;
    };
    let wage = staff_of(world, pick).map(|s| staff_demand(world, club, s)).unwrap_or(500);
    let expires = staff_contract_end(career.date, 2);
    if let Some(s) = world.staff.iter_mut().find(|s| s.id == pick) {
        s.club_id = Some(club);
        s.contract = Some(crate::model::Contract {
            wage_weekly: wage,
            expires,
            squad_number: None,
            release_clause: None,
            terms: Default::default(),
        });
    }
}

/// Releases a member of staff, paying half the rest of the contract.
pub fn release_staff(world: &mut World, career: &mut Career, staff_id: Id) -> Result<String, String> {
    let club = can_hire(career)?;
    let s = staff_of(world, staff_id).ok_or("unknown staff member")?.clone();
    if s.club_id != Some(club) {
        return Err("not one of your staff".into());
    }
    if s.role == StaffRole::Manager {
        return Err("The manager's job is handled from the Club screen.".into());
    }
    if !s.role.is_backroom() {
        return Err("Board directors and national team coaches cannot be released here.".into());
    }
    if Some(staff_id) == my_staff_id(career) {
        return Err("You cannot sack yourself.".into());
    }
    let pay = compensation(career.date, &s);
    if let Some(c) = world.clubs.iter_mut().find(|c| c.id == club) {
        c.finances.balance -= pay;
    }
    if let Some(cs) = career.clubs.get_mut(&club) {
        cs.ledger.fees_and_bonuses += pay;
    }
    if let Some(x) = world.staff.iter_mut().find(|x| x.id == staff_id) {
        x.club_id = None;
        x.contract = None;
    }
    super::staffing::on_staff_departed(world, career, staff_id);
    let text = format!("{} has left the club. The settlement cost {}.", s.person.full_name(), market::money(pay));
    career.message("Club secretary", "Staff released", text.clone());
    Ok(text)
}

/// Removes references to retired or departed players from recruitment state.
pub(crate) fn prune_players(career: &mut Career, live: &std::collections::BTreeSet<Id>) {
    career.recruit.knowledge.retain(|id, _| live.contains(id));
    career.recruit.reports.retain(|r| live.contains(&r.player_id));
}

fn label(role: StaffRole) -> String {
    role.title().to_lowercase()
}

// --------------------------------------------------------- player search

/// The recruitment search: the transfer search plus scouting filters.
#[derive(Debug, Clone, Default, Deserialize)]
pub struct PlayerSearch {
    #[serde(flatten)]
    pub base: market::Search,
    #[serde(default)]
    pub nationality: Option<String>,
    #[serde(default)]
    pub foot: Option<crate::model::Foot>,
    /// Include players who can play the position, not just those for whom it is the main one.
    #[serde(default)]
    pub any_position: bool,
    #[serde(default)]
    pub max_wage: Option<i64>,
    /// Contract ending within this many months.
    #[serde(default)]
    pub contract_months: Option<i64>,
    #[serde(default)]
    pub min_potential: Option<u8>,
    #[serde(default)]
    pub min_knowledge: Option<u8>,
    #[serde(default)]
    pub youth: bool,
    /// Only players currently eligible for a Bosman pre-contract.
    #[serde(default)]
    pub bosman_only: bool,
    #[serde(default)]
    pub competition_id: Option<Id>,
    #[serde(default)]
    pub club_id: Option<Id>,
    /// A minimum for one attribute, e.g. ("pace", 70).
    #[serde(default)]
    pub attribute: Option<(String, u8)>,
    /// Minimums for several attributes; a player must meet them all.
    #[serde(default)]
    pub attributes: Vec<(String, u8)>,
    /// Any of these positions (picked on the pitch). Empty means any.
    #[serde(default)]
    pub positions: Vec<Position>,
    /// Include your own players.
    #[serde(default)]
    pub include_own: bool,
    /// Only players who would come and whom the club can afford (see [`market::realistic`]).
    #[serde(default)]
    pub realistic: bool,
}

#[derive(Debug, Clone, Serialize)]
pub struct SearchRow {
    #[serde(flatten)]
    pub row: ReportRow,
    pub nationality: String,
    pub other_positions: Vec<Position>,
    pub squad: SquadRole,
}

/// Lightweight candidate produced during player search so we only construct
/// full `SearchRow` structs (with string/vec clones) for the visible page.
struct SearchCand {
    idx: usize,
    id: Id,
    lo: u8,
    hi: u8,
    pot: Option<(u8, u8)>,
    age: u32,
    value: i64,
    wage: i64,
    contract_expires: Option<Date>,
    knowledge: u8,
}

fn search_candidates(world: &World, career: &Career, q: &PlayerSearch, ctx: &EstimateCtx) -> Vec<SearchCand> {
    let s = &q.base;
    let name_lower = s.name.as_ref().map(|n| n.to_lowercase()).filter(|n| !n.is_empty());
    let attrs: Vec<(usize, u8)> = q
        .attribute
        .iter()
        .chain(q.attributes.iter())
        .filter_map(|(n, v)| crate::model::Attributes::NAMES.iter().position(|x| x == n).map(|i| (i, *v)))
        .collect();
    let money = if q.realistic { Some(market::Spending::of(world, career)) } else { None };
    let mut ranks = BTreeMap::new();
    let mut out = Vec::new();
    for (idx, p) in world.players.iter().enumerate() {
        if !player_matches_with(world, career, q, p, name_lower.as_deref(), ctx) {
            continue;
        }
        let age = world.age(&p.person);
        if s.min_age.is_some_and(|a| age < a) || s.max_age.is_some_and(|a| age > a) {
            continue;
        }
        let k = ctx.knowledge(career, p);
        if q.min_knowledge.is_some_and(|mk| k < mk) {
            continue;
        }
        if !attrs.is_empty() {
            let seen = ctx.seen_attributes_with(p, k).values();
            if !attrs.iter().all(|&(i, v)| seen[i] >= v) {
                continue;
            }
        }
        let est = ctx.estimate_with(world, p, k);
        if s.min_ability.is_some_and(|a| est.1 < a) {
            continue;
        }
        if q.min_potential.is_some_and(|a| !est.2.is_some_and(|(_, hi)| hi >= a)) {
            continue;
        }
        let value = market::seen_value(world, career, p, est);
        if s.max_value.is_some_and(|v| value > v) {
            continue;
        }
        if let Some(ref m) = money {
            if !market::realistic(world, career, p, m, &mut ranks) {
                continue;
            }
        }
        out.push(SearchCand {
            idx,
            id: p.id,
            lo: est.0,
            hi: est.1,
            pot: est.2,
            age,
            value,
            wage: p.contract.as_ref().map(|c| c.wage_weekly).unwrap_or(0),
            contract_expires: p.contract.as_ref().map(|c| c.expires),
            knowledge: k,
        });
    }
    out
}

fn materialize_search_row(world: &World, career: &Career, ctx: &EstimateCtx, c: &SearchCand) -> SearchRow {
    let p = &world.players[c.idx];
    SearchRow {
        row: ctx.report_row_from(world, career, p, c.knowledge, (c.lo, c.hi, c.pot), c.value),
        nationality: p.person.nationality.clone(),
        other_positions: p.other_positions.clone(),
        squad: p.squad,
    }
}

pub fn player_search(world: &World, career: &Career, q: &PlayerSearch) -> Vec<SearchRow> {
    crate::model::squad_index::with(world, || {
        let ctx = EstimateCtx::new(world, career);
        let mut cands = search_candidates(world, career, q, &ctx);
        cands.sort_unstable_by(|a, b| {
            (u16::from(b.lo) + u16::from(b.hi)).cmp(&(u16::from(a.lo) + u16::from(a.hi))).then(a.id.cmp(&b.id))
        });
        cands.truncate(250);
        cands.iter().map(|c| materialize_search_row(world, career, &ctx, c)).collect()
    })
}

/// The filters both searches share that need only the player's record
/// (not what the scouts know): club, league, nation, foot, contract, wage...
pub fn player_matches(world: &World, career: &Career, q: &PlayerSearch, p: &crate::model::Player) -> bool {
    let name = q.base.name.as_ref().map(|n| n.to_lowercase()).filter(|n| !n.is_empty());
    let shortlisted = !q.base.shortlist || career.market.shortlist.contains(&p.id);
    shortlisted && player_matches_core(world, career, q, p, name.as_deref())
}

fn player_matches_with(world: &World, career: &Career, q: &PlayerSearch, p: &crate::model::Player, name_lower: Option<&str>, ctx: &EstimateCtx) -> bool {
    (!q.base.shortlist || ctx.is_shortlisted(p.id)) && player_matches_core(world, career, q, p, name_lower)
}

fn player_matches_core(world: &World, career: &Career, q: &PlayerSearch, p: &crate::model::Player, name: Option<&str>) -> bool {
    let s = &q.base;
    let today = career.date;
    (q.include_own || p.club_id != Some(career.club_id))
        && (!s.free_agents || p.club_id.is_none())
        && (!s.listed_only || career.market.listed.contains(&p.id) || career.market.loan_listed.contains(&p.id))
        && s.position.is_none_or(|pos| p.position == pos || (q.any_position && p.other_positions.contains(&pos)))
        && (q.positions.is_empty() || q.positions.iter().any(|pos| p.position == *pos || (q.any_position && p.other_positions.contains(pos))))
        && s.tier.is_none_or(|t| p.club_id.and_then(|c| world.club(c)).is_some_and(|c| c.tier == t))
        && q.competition_id.is_none_or(|id| p.club_id.and_then(|c| world.club(c)).is_some_and(|c| c.competition_id == id))
        && q.club_id.is_none_or(|id| p.club_id == Some(id))
        && q.nationality.as_ref().is_none_or(|n| n.is_empty() || &p.person.nationality == n)
        && q.foot.is_none_or(|f| p.foot == f || p.foot == crate::model::Foot::Both)
        && (!q.youth || matches!(p.squad, SquadRole::Youth | SquadRole::Reserve))
        && (!q.bosman_only || market::pre_contract_allowed_for(world, p, career.club_id, today))
        && q.max_wage.is_none_or(|w| p.contract.as_ref().is_none_or(|c| c.wage_weekly <= w))
        && q.contract_months.is_none_or(|m| p.contract.as_ref().is_none_or(|c| today.days_until(c.expires) <= m * 31))
        && name.is_none_or(|n| p.person.full_name().to_lowercase().contains(n))
}

/// How a paged search is sorted.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default)]
pub struct Paging {
    /// Page number from 0.
    pub page: u32,
    /// Rows a page (200 when not given).
    pub per_page: Option<u32>,
    /// "ability" (default), "potential", "age", "value", "wage", "name", "contract", "knowledge".
    pub sort: Option<String>,
    /// Lowest first.
    pub asc: bool,
}

impl Paging {
    pub fn size(&self) -> usize {
        self.per_page.unwrap_or(200).clamp(20, 500) as usize
    }
}

/// One page of results and how many there are in all.
#[derive(Debug, Clone, Serialize)]
pub struct Page<T> {
    pub rows: Vec<T>,
    pub total: usize,
    pub page: u32,
    pub per_page: usize,
}

pub fn page_of<T>(mut all: Vec<T>, paging: &Paging) -> Page<T> {
    let total = all.len();
    let per = paging.size();
    let pages = total.div_ceil(per).max(1);
    let page = (paging.page as usize).min(pages - 1);
    let rows: Vec<T> = all.drain((page * per).min(total)..((page + 1) * per).min(total)).collect();
    Page { rows, total, page: page as u32, per_page: per }
}

/// The recruitment search, a page at a time and sorted by any column.
#[derive(Debug, Clone, Default, Deserialize)]
pub struct PagedSearch {
    #[serde(flatten)]
    pub q: PlayerSearch,
    #[serde(default)]
    pub paging: Paging,
}

pub fn player_search_page(world: &World, career: &Career, q: &PagedSearch) -> Page<SearchRow> {
    crate::model::squad_index::with(world, || {
        let ctx = EstimateCtx::new(world, career);
        let mut cands = search_candidates(world, career, &q.q, &ctx);
        let key = q.paging.sort.as_deref().unwrap_or("ability");
        let asc = q.paging.asc;
        if key == "name" {
            let mut named: Vec<(String, SearchCand)> =
                cands.into_iter().map(|c| (world.players[c.idx].person.full_name(), c)).collect();
            named.sort_unstable_by(|(na, a), (nb, b)| {
                let o = na.cmp(nb);
                let o = if asc { o } else { o.reverse() };
                o.then(a.id.cmp(&b.id))
            });
            let total = named.len();
            let per = q.paging.size();
            let pages = total.div_ceil(per).max(1);
            let page = (q.paging.page as usize).min(pages - 1);
            let start = (page * per).min(total);
            let end = ((page + 1) * per).min(total);
            let rows = named[start..end].iter().map(|(_, c)| materialize_search_row(world, career, &ctx, c)).collect();
            return Page { rows, total, page: page as u32, per_page: per };
        }
        cands.sort_unstable_by(|a, b| {
            let o = match key {
                "potential" => a.pot.map(|p| p.1).cmp(&b.pot.map(|p| p.1)),
                "age" => a.age.cmp(&b.age),
                "value" => a.value.cmp(&b.value),
                "wage" => a.wage.cmp(&b.wage),
                "contract" => a.contract_expires.cmp(&b.contract_expires),
                "knowledge" => a.knowledge.cmp(&b.knowledge),
                _ => (u16::from(a.lo) + u16::from(a.hi)).cmp(&(u16::from(b.lo) + u16::from(b.hi))),
            };
            let o = if asc { o } else { o.reverse() };
            o.then(a.id.cmp(&b.id))
        });
        let total = cands.len();
        let per = q.paging.size();
        let pages = total.div_ceil(per).max(1);
        let page = (q.paging.page as usize).min(pages - 1);
        let start = (page * per).min(total);
        let end = ((page + 1) * per).min(total);
        let rows = cands[start..end].iter().map(|c| materialize_search_row(world, career, &ctx, c)).collect();
        Page { rows, total, page: page as u32, per_page: per }
    })
}

/// Nationalities present in the world, for the search filter.
pub fn nationalities(world: &World) -> Vec<String> {
    let mut v: Vec<String> = world.players.iter().map(|p| p.person.nationality.clone()).collect();
    v.sort();
    v.dedup();
    v
}
