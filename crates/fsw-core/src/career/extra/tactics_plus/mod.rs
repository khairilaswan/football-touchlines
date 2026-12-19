//! The tactics pack's career side: the club's role library and share codes,
//! the head-to-head preview and counter-tactic builder, what AI managers
//! remember about your plans, how the board and fans judge your playing
//! style and how a style becomes famous, staff disagreeing about tactics,
//! role statistics and "best in the league" honours, coaches who specialise
//! in roles, legend roles from retired players and players complaining
//! about their roles.
//!
//! Two pages: "Playing style" (identity, verdicts, reputation, debates,
//! managers who have your number) and "Roles and legends" (role stats, the
//! best in the league, role coaches, legend roles and your role library).

use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::career::pages::Page;
use crate::career::{Career, Fixture};
use crate::matchsim::{MatchOutcome, TeamSheet};
use crate::model::{Id, World};

pub mod complaints;
pub mod debate;
pub mod legends;
pub mod library;
pub mod matchup;
pub mod memory;
pub mod pages;
pub mod rolestats;
pub mod style;

/// Everything this pack keeps in the save.
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct TacticsPlus {
    /// The club's own custom roles.
    pub roles: Vec<crate::tactics::CustomRole>,
    /// Roles named after retired players (any club's).
    pub legends: Vec<crate::tactics::CustomRole>,
    pub next_id: u32,
    pub memory: memory::Memory,
    pub style: style::StyleState,
    pub debate: debate::Debates,
    pub stats: rolestats::RoleStats,
    pub coaches: rolestats::Coaches,
    pub complaints: complaints::Complaints,
}

/// Clears what belongs to the club the career has just left (the legends
/// and the style's fame go with the manager).
pub fn reset_club(career: &mut Career) {
    let t = &mut career.extra.tactics_plus;
    t.memory = Default::default();
    t.debate = Default::default();
    t.coaches = Default::default();
    t.complaints = Default::default();
    t.style.tally = Default::default();
}

// ------------------------------------------------------------ hooks

/// Every day.
pub fn daily(world: &mut World, career: &mut Career) {
    if !career.seat.at_club() {
        return;
    }
    rolestats::coach_day(world, career);
    if career.date.weekday() == 0 {
        debate::weekly(world, career);
        complaints::weekly(world, career);
    }
    if career.date.day == 1 {
        style::monthly(world, career);
        rolestats::monthly(world, career);
    }
}

/// After every fixture in the world (role statistics).
pub fn record(world: &World, career: &mut Career, fixture: &Fixture, home: &TeamSheet, away: &TeamSheet, outcome: &MatchOutcome) {
    rolestats::record(world, career, fixture, home, away, outcome);
}

/// After the career club's competitive match.
pub fn after_match(world: &mut World, career: &mut Career, fixture: &Fixture, home: &TeamSheet, away: &TeamSheet, outcome: &MatchOutcome) {
    let ours = if home.club_id == career.club_id { home } else { away };
    style::after_match(world, career, fixture, ours, outcome);
    memory::after_match(world, career, fixture, ours, outcome);
}

/// On the last day of the season.
pub fn season_end(world: &mut World, career: &mut Career) {
    style::season_end(world, career);
    rolestats::season_end(world, career);
}

/// Players retiring this summer (before they leave the world).
pub fn retiring(world: &World, career: &mut Career, retired: &[Id]) {
    legends::retiring(world, career, retired);
}

/// Before a match: an AI manager who remembers your plan, or knows your
/// famous style, sets up against it.
pub fn before_match(world: &World, career: &Career, sheet: &mut TeamSheet, other: &TeamSheet) {
    memory::apply(world, career, sheet, other);
}

/// Recent form in words, for staff and fans.
pub(crate) fn rolestats_form(career: &Career) -> String {
    let last: Vec<i8> = career.statlab.matches.iter().rev().filter(|m| m.club_id == career.club_id).take(5).map(|m| m.outcome()).collect();
    if last.is_empty() {
        return String::new();
    }
    let won = last.iter().filter(|&&o| o > 0).count();
    let lost = last.iter().filter(|&&o| o < 0).count();
    format!("We've won {won} and lost {lost} of the last {}.", last.len())
}

// ------------------------------------------------------------ pages

pub fn page(world: &World, career: &Career, key: &str, args: &Value) -> Result<Page, String> {
    match key {
        "style" => Ok(pages::style_page(world, career, args)),
        "roles" => Ok(pages::roles_page(world, career, args)),
        _ => Err(format!("There is no page called {key}.")),
    }
}

pub fn run(world: &mut World, career: &mut Career, key: &str, command: &str, args: &Value) -> Result<String, String> {
    match (key, command) {
        ("style", "debate") => debate::answer(world, career, args),
        ("roles", "coach_role") => rolestats::set_coach_role(world, career, args),
        ("roles", "delete_role") => library::delete_role(career, crate::career::pages::arg_str(args, "id")?).map(|_| "Role deleted.".into()),
        ("roles", "copy_legend") => library::copy_legend(career, crate::career::pages::arg_str(args, "id")?),
        _ => Err("That cannot be done here.".into()),
    }
}

pub fn badge_style(career: &Career) -> usize {
    usize::from(career.extra.tactics_plus.debate.open.is_some())
}

fn to<T: Serialize>(v: Result<T, String>) -> Result<Value, String> {
    v.and_then(|x| serde_json::to_value(x).map_err(|e| e.to_string()))
}

/// The screens' one door into this pack (tactics screen, Lab, Workshop).
pub fn call(world: &mut World, career: &mut Career, action: &str, args: &Value) -> Result<Value, String> {
    use crate::career::pages::arg_str;
    match action {
        "roles" => to(Ok(library::roles(career))),
        "save_role" => {
            let role: crate::tactics::CustomRole =
                serde_json::from_value(args.get("role").cloned().unwrap_or_default()).map_err(|e| format!("The role could not be read: {e}"))?;
            to(library::save_role(career, role))
        }
        "delete_role" => to(library::delete_role(career, arg_str(args, "id")?)),
        "role_code" => to(library::role_code(career, arg_str(args, "id")?)),
        "import_role" => to(library::import_role(career, arg_str(args, "code")?)),
        "tactic_code" => to(library::tactic_code(career, args.get("name").and_then(|v| v.as_str()).unwrap_or(""))),
        "peek_code" => to(library::peek_code(arg_str(args, "code")?)),
        "import_tactic" => to(library::import_tactic_code(career, arg_str(args, "code")?, args.get("save").and_then(|v| v.as_bool()).unwrap_or(false))),
        "lean" => to(library::lean(career, arg_str(args, "side")?, args.get("save").and_then(|v| v.as_bool()).unwrap_or(false))),
        "matchup" => {
            let opp = args.get("club").and_then(|v| v.as_u64()).map(|v| v as Id);
            to(matchup::preview(world, career, opp))
        }
        "counter" => {
            let opp = args.get("club").and_then(|v| v.as_u64()).map(|v| v as Id);
            let keep: Option<Vec<String>> = args.get("keys").and_then(|v| serde_json::from_value(v.clone()).ok());
            let save = args.get("save").and_then(|v| v.as_bool()).unwrap_or(false);
            to(matchup::build_counter(world, career, opp, keep, save))
        }
        "clips" => to(Ok(pages::last_clips(career))),
        _ => Err(format!("Unknown action {action}.")),
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use crate::career::{new_career, Seat};
    use crate::Pack;

    pub(crate) fn setup() -> (World, Career) {
        let pack = Pack::england();
        let mut world = crate::generate(&pack, 7);
        let club = world.competitions.iter().find(|c| c.tier == Some(1)).unwrap().club_ids[0];
        let career = new_career(&mut world, club, Seat::club(false, true)).unwrap();
        (world, career)
    }

    #[test]
    fn a_season_start_feeds_every_part() {
        use crate::career::{advance, play_match, Stop};
        let pack = Pack::england();
        let (mut world, mut career) = setup();
        let mut played = 0;
        while played < 6 {
            match advance(&mut world, &mut career, &pack) {
                Stop::MatchDay { .. } => {
                    play_match(&mut world, &mut career, &pack, false).unwrap();
                    played += 1;
                }
                Stop::Sacked | Stop::SeasonEnd { .. } => break,
                Stop::Week { .. } => {}
                Stop::IntlMatchDay { .. } => {}
            }
        }
        let tp = &career.extra.tactics_plus;
        // Role statistics for the whole league, measured in our matches.
        assert!(tp.stats.players.len() > 100, "league players recorded: {}", tp.stats.players.len());
        let ours = tp.stats.players.values().filter(|p| p.club == career.club_id).flat_map(|p| p.roles.iter()).map(|(_, l)| l.measured).sum::<u16>();
        assert!(ours > 0, "our matches are counted by the engine");
        assert!(tp.style.tally.iter().sum::<u16>() > 0);
        assert!(!tp.memory.clubs.is_empty());
        for key in ["style", "roles"] {
            let p = page(&world, &career, key, &Value::Null).unwrap();
            assert!(!p.tabs.is_empty());
            serde_json::to_string(&p).unwrap();
        }
        // The old-save path: a career without the pack loads.
        let mut v = serde_json::to_value(&career).unwrap();
        v["extra"].as_object_mut().unwrap().remove("tactics_plus");
        let back: Career = serde_json::from_value(v).unwrap();
        assert!(back.extra.tactics_plus.roles.is_empty());
    }
}
