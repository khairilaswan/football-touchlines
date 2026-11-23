//! What AI managers remember about your plans. Beat the same manager with
//! the same plan (shape and approach) again and again and he stops being
//! surprised: from the second time he sets his side up against it with the
//! counter-tactic builder's own changes, as hard as his tactical knowledge
//! allows. Change your plan and he has to learn it all over again.
//!
//! A famous style (see `style`) is known to every manager, so the sharpest
//! of them prepare for it even before you have beaten them.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::career::{Career, Fixture};
use crate::matchsim::{MatchOutcome, TeamSheet};
use crate::model::{Id, StaffRole, World};
use crate::tactics::{Instructions, Tactic};

crate::knobs! {
    KNOBS in "tactics.memory", group "tactics", section "AI managers remember your plans";
    /// Wins with the same plan against a manager before he sets up against it.
    pub REMEMBER_AFTER: u8 = 2 => [1, 6];
    /// Tactical knowledge (1 to 100) a manager needs to counter a plan he remembers.
    pub MIN_TACTICAL: u8 = 45 => [1, 100];
    /// How hard a manager with perfect tactical knowledge counters a remembered plan (1 = the full counter).
    pub STRENGTH: f32 = 1.0 => [0.0, 1.5];
    /// How hard managers prepare for a famous style they have not faced.
    pub FAMOUS_STRENGTH: f32 = 0.5 => [0.0, 1.5];
    /// Tactical knowledge a manager needs to prepare for a famous style.
    pub FAMOUS_TACTICAL: u8 = 60 => [1, 100];
}

/// One manager's memory of your plan.
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct PlanMemory {
    /// Fingerprint of the plan he remembers.
    pub sig: u64,
    /// The plan in words ("4-3-3, high press, short passing").
    pub plan: String,
    /// Wins in a row with this plan against him.
    pub beaten: u8,
    /// Meetings with this plan, all results.
    pub met: u8,
    pub manager: String,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct Memory {
    pub clubs: BTreeMap<Id, PlanMemory>,
}

fn bucket(v: u8, lo: &'static str, mid: &'static str, hi: &'static str) -> &'static str {
    match v {
        0..=38 => lo,
        39..=62 => mid,
        _ => hi,
    }
}

/// A plan in words: the shape and the main ideas.
pub fn describe(formation: &str, i: &Instructions) -> String {
    format!(
        "{formation}, {}, {}, {}",
        bucket(i.pressing.max(i.engagement), "low block", "mid press", "high press"),
        bucket(i.directness, "short passing", "mixed passing", "direct"),
        bucket(i.mentality, "cautious", "balanced", "attacking")
    )
}

/// A plan's fingerprint: the same words make the same plan.
pub fn sig(formation: &str, i: &Instructions) -> u64 {
    crate::rng::hash_str(&describe(formation, i)).max(1)
}

pub fn sig_of(t: &Tactic) -> u64 {
    sig(&t.formation, &t.instructions)
}

fn manager_of(world: &World, club: Id) -> Option<&crate::model::Staff> {
    world.club_staff(club).find(|s| s.role == StaffRole::Manager)
}

/// After the career club's match against an AI side.
pub fn after_match(world: &mut World, career: &mut Career, fixture: &Fixture, ours: &TeamSheet, outcome: &MatchOutcome) {
    let me = career.club_id;
    let opp = if fixture.home == me { fixture.away } else { fixture.home };
    if career.manages(opp) || fixture.kind == crate::career::FixtureKind::Friendly {
        return;
    }
    let (s, plan) = (sig(&ours.formation, &ours.instructions), describe(&ours.formation, &ours.instructions));
    let us_home = fixture.home == me;
    let (gf, ga) = if us_home { (outcome.home_goals, outcome.away_goals) } else { (outcome.away_goals, outcome.home_goals) };
    let manager = manager_of(world, opp).map(|s| s.person.full_name()).unwrap_or_default();
    let e = career.extra.tactics_plus.memory.clubs.entry(opp).or_default();
    if e.sig != s || e.manager != manager {
        *e = PlanMemory { sig: s, plan, beaten: 0, met: 0, manager };
    }
    e.met = e.met.saturating_add(1);
    match gf.cmp(&ga) {
        std::cmp::Ordering::Greater => e.beaten = e.beaten.saturating_add(1),
        std::cmp::Ordering::Less => e.beaten = 0,
        std::cmp::Ordering::Equal => {}
    }
}

/// The counter an AI manager prepares against the career club, if any:
/// the strength (0 to 1.5) and why.
pub fn planned(world: &World, career: &Career, club: Id, against: &str, i: &Instructions) -> Option<(f32, String)> {
    let m = manager_of(world, club)?;
    let know = m.attributes.tactical;
    let skill = |min: u8| (f32::from(know.saturating_sub(min)) / f32::from(100u8.saturating_sub(min).max(1))).clamp(0.0, 1.0);
    if let Some(e) = career.extra.tactics_plus.memory.clubs.get(&club) {
        if e.sig == sig(against, i) && e.beaten >= REMEMBER_AFTER() && know >= MIN_TACTICAL() && e.manager == m.person.full_name() {
            let k = 0.5 + 0.5 * skill(MIN_TACTICAL());
            return Some((STRENGTH() * k, format!("{} has lost to your {} {} times running and has prepared for it.", m.person.full_name(), e.plan, e.beaten)));
        }
    }
    let st = &career.extra.tactics_plus.style;
    if let Some(f) = &st.famous {
        if know >= FAMOUS_TACTICAL() && super::style::classify(i) == f.style {
            let k = 0.5 + 0.5 * skill(FAMOUS_TACTICAL());
            return Some((FAMOUS_STRENGTH() * k, format!("{} knows all about {} and has prepared for it.", m.person.full_name(), f.name)));
        }
    }
    None
}

/// Before a match: an AI side facing the career club sets up against a
/// plan its manager remembers.
pub fn apply(world: &World, career: &Career, sheet: &mut TeamSheet, other: &TeamSheet) {
    if other.club_id != career.club_id || career.manages(sheet.club_id) {
        return;
    }
    let Some((strength, _)) = planned(world, career, sheet.club_id, &other.formation, &other.instructions) else { return };
    if strength <= 0.0 {
        return;
    }
    for c in super::matchup::counters(&other.instructions, Some(other)) {
        super::matchup::apply(&mut sheet.instructions, &mut sheet.opposition, &c.key, strength);
    }
}

/// For the opposition report and the head-to-head preview.
pub fn note(world: &World, career: &Career, club: Id) -> Option<String> {
    let cs = career.clubs.get(&career.club_id)?;
    if let Some((_, why)) = planned(world, career, club, &cs.tactic.formation, &cs.tactic.instructions) {
        return Some(format!("{why} Change the plan and he has to learn it again."));
    }
    let e = career.extra.tactics_plus.memory.clubs.get(&club)?;
    if e.beaten > 0 && e.sig == sig_of(&cs.tactic) {
        let left = REMEMBER_AFTER().saturating_sub(e.beaten);
        return Some(if left == 0 {
            format!("You have beaten {} with this plan {} times running; he does not yet know enough to counter it.", e.manager, e.beaten)
        } else {
            format!(
                "You beat {} with this plan last time. Win with it {left} more time{} and he will set up against it.",
                e.manager,
                if left == 1 { "" } else { "s" }
            )
        });
    }
    None
}

/// The managers who now have your number, for the Playing style page.
pub fn wise_to_you(world: &World, career: &Career) -> Vec<(Id, String, String, u8)> {
    career
        .extra
        .tactics_plus
        .memory
        .clubs
        .iter()
        .filter(|(_, e)| e.beaten >= 1)
        .map(|(&club, e)| (club, world.club(club).map(|c| c.short_name.clone()).unwrap_or_default(), e.plan.clone(), e.beaten))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn plans_have_words_and_fingerprints() {
        let mut i = Instructions::balanced();
        let a = describe("4-3-3", &i);
        i.pressing = 90;
        assert_ne!(describe("4-3-3", &i), a);
        assert!(describe("4-3-3", &i).contains("high press"));
        assert_eq!(sig("4-3-3", &i), sig("4-3-3", &i.clone()));
    }
}
