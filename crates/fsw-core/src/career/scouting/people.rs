//! Scouts as people: where they come from, what they know, their blind
//! spots, who they know, and how often they have been right.

use serde::{Deserialize, Serialize};

use crate::model::{Id, Player, Position, Staff, StaffRole, World};
use crate::rng::hash_str;

use super::tune::{area, judge};
use super::{Call, Career, Rec};

/// A scout's blind spot: what he tends to overrate (or underrate).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Bias {
    /// Overrates fast wide players and strikers.
    Pace,
    /// Favours players from his own country.
    Countrymen,
    /// Too optimistic about youngsters' potential.
    Youth,
    /// Likes big, strong players.
    Physical,
    /// Falls for skill and flair.
    Flair,
    /// Marks everyone down a little.
    Cautious,
    /// Marks everyone up a little.
    Generous,
}

impl Bias {
    const ALL: [Bias; 7] = [Bias::Pace, Bias::Countrymen, Bias::Youth, Bias::Physical, Bias::Flair, Bias::Cautious, Bias::Generous];

    pub fn label(self) -> &'static str {
        match self {
            Bias::Pace => "Loves pace",
            Bias::Countrymen => "Favours his countrymen",
            Bias::Youth => "Optimistic about youngsters",
            Bias::Physical => "Likes big, strong players",
            Bias::Flair => "Falls for flair",
            Bias::Cautious => "Cautious marker",
            Bias::Generous => "Generous marker",
        }
    }

    pub fn blurb(self) -> &'static str {
        match self {
            Bias::Pace => "Tends to overrate fast wingers and strikers.",
            Bias::Countrymen => "Rates players from his own country a little too highly.",
            Bias::Youth => "Sees more potential in young players than is really there.",
            Bias::Physical => "Gives tall, strong players extra credit.",
            Bias::Flair => "Gets carried away by tricks and technique.",
            Bias::Cautious => "Rarely gets excited: his stars run a little low.",
            Bias::Generous => "Easily impressed: his stars run a little high.",
        }
    }

    /// Ability points this bias adds to the view of `p` (current, potential).
    pub fn lean(self, world: &World, scout: &Staff, p: &Player) -> (f64, f64) {
        let b = judge::BIAS_POINTS();
        let a = &p.attributes;
        let age = world.age(&p.person);
        match self {
            Bias::Pace if a.pace >= 72 && matches!(p.position, Position::RW | Position::LW | Position::ST | Position::RB | Position::LB) => (b, b * 0.5),
            Bias::Countrymen if p.person.nationality == scout.person.nationality => (b * 0.75, b * 0.75),
            Bias::Youth if age <= 21 => (0.0, b * 1.5),
            Bias::Physical if a.strength >= 70 || p.appearance.height_cm >= 188 => (b * 0.75, b * 0.5),
            Bias::Flair if a.dribbling.max(a.flair) >= 72 => (b * 0.75, b * 0.75),
            Bias::Cautious => (-b * 0.5, -b * 0.5),
            Bias::Generous => (b * 0.5, b * 0.5),
            _ => (0.0, 0.0),
        }
    }
}

/// What the club knows about one of its scouts.
#[derive(Debug, Clone, Serialize)]
pub struct Profile {
    pub id: Id,
    pub name: String,
    pub age: u32,
    pub role: StaffRole,
    pub nationality: String,
    pub nation_name: String,
    pub judging_ability: u8,
    pub judging_potential: u8,
    pub adaptability: u8,
    /// 0 to 100: how many people in the game he knows.
    pub contacts: u8,
    pub bias: Option<Bias>,
    pub bias_label: Option<&'static str>,
    pub bias_blurb: Option<&'static str>,
    /// Nations he knows, best first: (code, name, familiarity).
    pub knows: Vec<(String, String, u8)>,
    /// Calls judged right and judged in all.
    pub calls_right: u32,
    pub calls_judged: u32,
    pub calls_open: u32,
    /// A one-line summary of his record.
    pub record_text: String,
    /// Report quality, 1 to 5 stars in halves.
    pub quality: u8,
}

/// Staff who scout for the club (excludes LoanManager, whose base role is
/// Scout only for department grouping).
pub fn is_scout(s: &Staff) -> bool {
    matches!(s.role, StaffRole::Scout | StaffRole::ChiefScout | StaffRole::RecruitmentAnalyst)
}

/// The scout's blind spot, if he has one. Fixed for each person.
pub fn bias(s: &Staff) -> Option<Bias> {
    let h = hash_str(&format!("scout-bias-{}", s.id));
    let roll = (h % 1000) as f64 / 1000.0;
    // Better judges have fewer blind spots.
    let chance = judge::BIAS_CHANCE() * (1.25 - f64::from(s.attributes.judging_ability) / 200.0);
    (roll < chance).then(|| Bias::ALL[((h >> 12) % Bias::ALL.len() as u64) as usize])
}

/// How many people a scout knows, 0 to 100: years in the game, reputation
/// and how sociable he is.
pub fn contacts(world: &World, s: &Staff) -> u8 {
    let age = world.age(&s.person) as f64;
    let years = ((age - 25.0) * 1.4).clamp(0.0, 40.0);
    let social = f64::from(s.personality.sociability.max(s.personality.extroversion)) * 0.3;
    let h = (hash_str(&format!("scout-contacts-{}", s.id)) % 15) as f64;
    (years + f64::from(s.reputation) * 0.35 + social + h).clamp(5.0, 99.0) as u8
}

/// The second nation a scout knows well (besides his own).
fn second_nation(world: &World, s: &Staff) -> Option<String> {
    let nations: Vec<String> = world.league_nations().into_iter().filter(|n| *n != s.person.nationality && !n.is_empty()).collect();
    if nations.is_empty() {
        return None;
    }
    let i = (hash_str(&format!("scout-second-{}", s.id)) % nations.len() as u64) as usize;
    Some(nations[i].clone())
}

/// How familiar a scout is with a nation, 0 to 100.
pub fn familiarity(world: &World, career: &Career, s: &Staff, nation: &str) -> f32 {
    let base = if s.person.nationality == nation {
        area::SCOUT_HOME()
    } else if second_nation(world, s).as_deref() == Some(nation) {
        area::SCOUT_SECOND()
    } else {
        10.0 + f32::from(s.personality.adaptability) * 0.15
    };
    let learned = career.scouting.scout_areas.get(&s.id).and_then(|m| m.get(nation)).copied().unwrap_or(0.0);
    (base + learned).min(100.0)
}

/// Nations the scout knows, best first.
pub fn known_nations(world: &World, career: &Career, s: &Staff) -> Vec<(String, String, u8)> {
    let mut v: Vec<(String, String, u8)> =
        world.league_nations().into_iter().map(|n| (n.clone(), world.nation_name(&n), familiarity(world, career, s, &n).round() as u8)).collect();
    v.sort_by(|a, b| b.2.cmp(&a.2).then(a.0.cmp(&b.0)));
    v
}

/// Report quality, 1 to 10 half stars.
pub fn quality(s: &Staff) -> u8 {
    let q = f64::from(s.attributes.judging_ability) * 0.45 + f64::from(s.attributes.judging_potential) * 0.4 + f64::from(s.personality.adaptability) * 0.15;
    ((q / 10.0).round() as u8).clamp(1, 10)
}

/// A scout's record: (right, judged, still open).
pub fn record(career: &Career, scout: Id) -> (u32, u32, u32) {
    let mine = career.scouting.calls.iter().filter(|c| c.scout == Some(scout));
    let (mut right, mut judged, mut open) = (0, 0, 0);
    for c in mine {
        match c.right {
            Some(true) => {
                right += 1;
                judged += 1
            }
            Some(false) => judged += 1,
            None => open += 1,
        }
    }
    (right, judged, open)
}

pub fn record_text(right: u32, judged: u32, open: u32) -> String {
    if judged == 0 {
        if open == 0 {
            "No calls yet".into()
        } else {
            format!("{open} calls waiting to be judged")
        }
    } else {
        format!("{right} of {judged} calls right ({}%)", right * 100 / judged)
    }
}

pub fn profile(world: &World, career: &Career, s: &Staff) -> Profile {
    let b = bias(s);
    let (right, judged, open) = record(career, s.id);
    Profile {
        id: s.id,
        name: s.person.full_name(),
        age: world.age(&s.person),
        role: s.role,
        nationality: s.person.nationality.clone(),
        nation_name: world.nation_name(&s.person.nationality),
        judging_ability: s.attributes.judging_ability,
        judging_potential: s.attributes.judging_potential,
        adaptability: s.personality.adaptability,
        contacts: contacts(world, s),
        bias: b,
        bias_label: b.map(Bias::label),
        bias_blurb: b.map(Bias::blurb),
        knows: known_nations(world, career, s).into_iter().take(4).collect(),
        calls_right: right,
        calls_judged: judged,
        calls_open: open,
        record_text: record_text(right, judged, open),
        quality: quality(s),
    }
}

/// Judges calls old enough: a "sign" or "consider" was right when the player
/// is now at the squad's level (or grew a lot); an "avoid" was right when he
/// is still below it.
pub fn judge_calls(world: &World, career: &mut Career) {
    let today = career.date;
    let level = super::market::first_eleven_level(world, career.club_id);
    for c in career.scouting.calls.iter_mut().filter(|c| c.right.is_none() && c.date.days_until(today) >= judge::CALL_DAYS()) {
        let Some(p) = world.player(c.player) else {
            c.right = Some(false);
            continue;
        };
        let now = f64::from(p.ability);
        let grew = i32::from(p.ability) - i32::from(c.ability_then);
        c.right = Some(match c.rec {
            Rec::Sign => now >= level - 1.0,
            Rec::Consider => now >= level - 5.0 || grew >= 4,
            Rec::Monitor => grew >= 3 || now >= level - 3.0,
            Rec::Avoid => now < level - 3.0,
        });
        c.now_ability = Some(p.ability);
    }
}

/// Makes a call for the track record (one per scout and player).
pub fn note_call(career: &mut Career, scout: Option<Id>, player: &Player, rec: Rec) {
    if scout.is_none() || career.scouting.calls.iter().any(|c| c.scout == scout && c.player == player.id) {
        return;
    }
    career.scouting.calls.push(Call { scout, player: player.id, date: career.date, rec, ability_then: player.ability, right: None, now_ability: None });
    if career.scouting.calls.len() > 600 {
        career.scouting.calls.remove(0);
    }
}
