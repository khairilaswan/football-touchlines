//! Squad dynamics: the dressing-room hierarchy, what makes each player
//! happy or unhappy, the social groups (cliques) inside the squad, and how
//! promises made in conversations spread through those groups.
//!
//! Happiness itself is the mood kept by the talking world
//! (`career.talk.moods`, -100 to 100). This module explains it: each week a
//! player's mood moves a quarter of the way towards the sum of his
//! [`Factor`]s. Hierarchy and cliques are worked out from the world each
//! time they are needed (age, time at the club, leadership, standing in the
//! team, nationality), so they follow the squad as it changes. Only the day
//! each player joined, a short log and a weekly snapshot are saved.
//!
//! Team cohesion feeds into match-day PDS morale/cohesion context via
//! `pds::context`.

use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Serialize};

use super::market::{self, DealKind, Role};
use super::{Career, PastSeason};
use crate::date::Date;
use crate::model::{Id, Player, Position, SquadRole, StaffRole, World};
use crate::rng::{hash_str, Rng};
use crate::talk::{self, events::mood_word, Who};

const KEEP_LOG: usize = 40;
const KEEP_WEEKS: usize = 26;

/// Happiness: the factors that set where each player's mood is heading
/// (it then drifts toward that target every week), squad cohesion, and
/// how promises spread through the dressing room.
pub mod happy {
    crate::knobs! {
        KNOBS in "happiness", group "people", section "Happiness factors";
        /// Share of league games a star, key player, regular, rotation player, backup and prospect expects to play.
        pub SHARE_STAR: f64 = 0.85;
        pub SHARE_KEY: f64 = 0.75;
        pub SHARE_REGULAR: f64 = 0.65;
        pub SHARE_ROTATION: f64 = 0.35;
        pub SHARE_BACKUP: f64 = 0.1;
        pub SHARE_PROSPECT: f64 = 0.05;
        /// Playing time: (share - expected) x 100 x (MINUTES_BASE + ambition / MINUTES_AMBITION).
        pub MINUTES_BASE: f64 = 0.6;
        pub MINUTES_AMBITION: f64 = 250.0;
        /// Results: (points from the last five - FORM_PAR) x FORM_POINT.
        pub FORM_PAR: i32 = 7;
        pub FORM_POINT: i32 = 2;
        /// Each promise kept / broken in the last six months.
        pub PROMISE_KEPT: i32 = 4;
        pub PROMISE_BROKEN: i32 = 12;
        /// Contract running out with nobody talking: -(CONTRACT_EXPIRING + ambition / CONTRACT_AMBITION).
        pub CONTRACT_EXPIRING: i32 = 4;
        pub CONTRACT_AMBITION: f64 = 15.0;
        /// An ambitious player with a year left; talks under way.
        pub CONTRACT_YEAR_LEFT: i32 = 4;
        pub CONTRACT_TALKS: i32 = 3;
        /// Mood under which a player wants out (then the transfer list pleases him).
        pub WANTS_OUT: i8 = -20;
        pub LISTED_WANTED: i32 = 4;
        pub LISTED_UNWANTED: i32 = 15;
        /// Trust in you adds trust / TRUST_DIVISOR.
        pub TRUST_DIVISOR: i32 = 3;
        /// A team leader is pleased with his standing; a star with no say is not.
        pub LEADER_STATUS: i32 = 4;
        pub STAR_NO_SAY: i32 = 5;
        /// His group pulls him: (group mood - squad mood) x CLIQUE_PULL, capped.
        pub CLIQUE_PULL: f64 = 0.3;
        pub CLIQUE_CAP: f64 = 12.0;
        /// The leaders pull everyone else the same way, from LEADERS_MIN points.
        pub LEADERS_PULL: f64 = 0.2;
        pub LEADERS_CAP: f64 = 8.0;
        pub LEADERS_MIN: i32 = 2;
        /// Every week happiness moves this share of the way to its target.
        pub WEEKLY_DRIFT: f64 = 0.25;
        /// Lowest and highest target the factors can add up to.
        pub TARGET_MIN: i32 = -70;
        pub TARGET_MAX: i32 = 50;
    }
    crate::knobs! {
        SQUAD in "happiness.squad", group "people", section "Cohesion and promises";
        /// Cohesion (0-100) = BASE + mood x MOOD + years together x TENURE - clique spread x SPREAD - share outside any group x FRINGE.
        pub COHESION_BASE: f64 = 45.0;
        pub COHESION_MOOD: f64 = 0.4;
        pub COHESION_TENURE: f64 = 4.0;
        pub COHESION_SPREAD: f64 = 0.3;
        pub COHESION_FRINGE: f64 = 15.0;
        /// A kept / broken promise: mood and trust his friends gain / lose.
        pub FRIEND_KEPT: i32 = 2;
        pub FRIEND_BROKEN: i32 = 4;
        pub FRIEND_TRUST_KEPT: i32 = 2;
        pub FRIEND_TRUST_BROKEN: i32 = 3;
        /// A promise broken to a team leader costs every other senior this much mood.
        pub LEADER_GRIEVANCE: i32 = 2;
        /// Mood at or below which a team leader unsettles the squad (staff warn you).
        pub UNSETTLING_LEADER: i8 = -35;
    }
}

fn default_ai_cohesion() -> u8 {
    55
}

/// Persisted dressing-room state for an AI-controlled club.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct AiClubDynamics {
    /// The day each player at this club joined it.
    #[serde(default)]
    pub joined: BTreeMap<Id, Date>,
    /// Latest weekly cohesion (0 to 100).
    #[serde(default = "default_ai_cohesion")]
    pub cohesion: u8,
    /// Latest weekly average senior squad happiness (-100 to 100).
    #[serde(default)]
    pub happiness: i8,
    /// Last date an unrest news story was published for this club.
    #[serde(default)]
    pub last_unrest_news: Option<Date>,
}

impl Default for AiClubDynamics {
    fn default() -> Self {
        AiClubDynamics {
            joined: BTreeMap::new(),
            cohesion: default_ai_cohesion(),
            happiness: 0,
            last_unrest_news: None,
        }
    }
}

/// Saved with the career.
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
pub struct Dynamics {
    /// Club the active user-facing dynamics state belongs to.
    #[serde(default)]
    pub club_id: Id,
    /// The day each player at the club joined it.
    #[serde(default)]
    pub joined: BTreeMap<Id, Date>,
    /// What happened in the dressing room, newest last.
    #[serde(default)]
    pub log: Vec<LogEntry>,
    /// Weekly: average happiness and cohesion.
    #[serde(default)]
    pub weeks: Vec<Week>,
    /// Each player's happiness at the last weekly snapshot, for trends.
    #[serde(default)]
    pub last_moods: BTreeMap<Id, i8>,
    /// When the staff last warned about an unhappy leader.
    #[serde(default)]
    pub warned: BTreeMap<Id, Date>,
    /// Active dressing-room mentoring groups (senior mentor -> youth mentees).
    #[serde(default)]
    pub mentoring: Vec<MentoringGroup>,
    /// Dressing-room state for AI-controlled clubs across the world.
    #[serde(default)]
    pub ai_clubs: BTreeMap<Id, AiClubDynamics>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct MentoringGroup {
    pub id: u32,
    pub mentor_id: Id,
    pub mentee_ids: Vec<Id>,
    pub started: Date,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct MentoringGroupView {
    pub id: u32,
    pub mentor_id: Id,
    pub mentor_name: String,
    pub mentees: Vec<(Id, String, u32)>,
    pub started: Date,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct LogEntry {
    pub date: Date,
    pub text: String,
    /// Positive, negative or neutral (1, -1, 0).
    pub tone: i8,
    #[serde(default)]
    pub player: Option<Id>,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq)]
pub struct Week {
    pub date: Date,
    pub happiness: i8,
    pub cohesion: u8,
}

/// A player's place in the dressing-room pecking order.
#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, PartialOrd, Ord)]
#[serde(rename_all = "snake_case")]
pub enum Tier {
    TeamLeader,
    HighlyInfluential,
    Influential,
    Other,
}

impl Tier {
    pub fn label(self) -> &'static str {
        match self {
            Tier::TeamLeader => "Team leader",
            Tier::HighlyInfluential => "Highly influential",
            Tier::Influential => "Influential",
            Tier::Other => "Other",
        }
    }
}

/// One reason a player is happier or unhappier.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Factor {
    pub key: String,
    pub label: String,
    /// Points towards the happiness he is heading for.
    pub value: i32,
    pub note: String,
}

/// A group of players who stick together.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Clique {
    pub id: usize,
    pub name: String,
    /// What holds them together, for the screen.
    pub bond: String,
    pub leader: Id,
    pub members: Vec<Id>,
    /// Average happiness of the members.
    pub mood: i8,
}

// ------------------------------------------------------------- the squad

/// The players the dynamics cover: the club's senior squad.
fn seniors(world: &World, career: &Career) -> Vec<Id> {
    world.squad(career.club_id).filter(|p| p.squad == SquadRole::Senior).map(|p| p.id).collect()
}

fn active_user_club(career: &Career) -> Option<Id> {
    if career.seat.at_club() && !career.sacked {
        Some(career.club_id)
    } else {
        None
    }
}

/// Archives the current user club's join dates and latest cohesion/happiness into
/// `ai_clubs` so its dressing room keeps evolving under AI management.
fn archive_user_to_ai(career: &mut Career) {
    let old = if career.dynamics.club_id != 0 { career.dynamics.club_id } else { career.club_id };
    if old == 0 || career.dynamics.joined.is_empty() {
        return;
    }
    let joined = std::mem::take(&mut career.dynamics.joined);
    let last = career.dynamics.weeks.last().copied();
    let entry = career.dynamics.ai_clubs.entry(old).or_default();
    entry.joined = joined;
    if let Some(w) = last {
        entry.cohesion = w.cohesion;
        entry.happiness = w.happiness;
    }
    career.dynamics.club_id = 0;
}

/// Switches the user-facing dynamics workspace to the newly joined `career.club_id`,
/// archiving the outgoing club's join dates into `ai_clubs` and promoting the
/// incoming club's existing AI join dates.
pub fn reset_club(career: &mut Career) {
    let new_club = career.club_id;
    let old_club = career.dynamics.club_id;
    let mut ai_clubs = std::mem::take(&mut career.dynamics.ai_clubs);
    let old_joined = std::mem::take(&mut career.dynamics.joined);
    let old_week = career.dynamics.weeks.last().copied();
    let promoted_joined = if old_club == new_club && !old_joined.is_empty() {
        old_joined
    } else {
        if old_club != 0 && !old_joined.is_empty() {
            let entry = ai_clubs.entry(old_club).or_default();
            entry.joined = old_joined;
            if let Some(w) = old_week {
                entry.cohesion = w.cohesion;
                entry.happiness = w.happiness;
            }
        }
        ai_clubs.remove(&new_club).map(|a| a.joined).unwrap_or_default()
    };
    career.dynamics = Dynamics {
        club_id: new_club,
        joined: promoted_joined,
        ai_clubs,
        ..Dynamics::default()
    };
}

/// Records the day new players joined and forgets those who left. On the
/// first call for a club, existing squad members have their join date derived
/// from real pack/career records:
/// 1. Explicit `p.record.joined_club` (if present in a world pack)
/// 2. Latest non-loan arrival in `career.market.history` (`world.transfer_history`)
/// 3. Consecutive trailing seasons at `club` in `career.player_history`
///    (with safe loan bridging, 1-season gap bridging, and mid-season split detection)
/// 4. Academy years since age 16 for continuous homegrown (`youth_club == Some(club)`)
/// 5. Small-capped fallback (`<= 1.5 yrs`) for real-data packs with empty player history,
///    or seeded RNG spread for procedurally generated worlds without history.
pub fn ensure(world: &World, career: &mut Career) {
    let club = career.club_id;
    let today = career.date;
    if career.dynamics.club_id != 0 && career.dynamics.club_id != club && !career.dynamics.joined.is_empty() {
        archive_user_to_ai(career);
    }
    if career.dynamics.joined.is_empty() {
        if let Some(ai) = career.dynamics.ai_clubs.remove(&club) {
            career.dynamics.joined = ai.joined;
        }
    }
    career.dynamics.club_id = club;
    let here: BTreeSet<Id> = world.squad(club).map(|p| p.id).collect();
    career.dynamics.joined.retain(|id, _| here.contains(id));
    let initializing = career.dynamics.joined.is_empty();
    for p in world.squad(club) {
        if career.dynamics.joined.contains_key(&p.id) {
            continue;
        }
        let date = if initializing && p.loan.is_none() {
            resolve_initial_join_date(world, career, p, club)
        } else {
            today
        };
        career.dynamics.joined.insert(p.id, date);
    }
}

/// Ensures an AI club has join dates tracked for its squad.
pub fn ensure_ai_club(world: &World, career: &mut Career, club: Id) {
    if active_user_club(career) == Some(club) {
        return;
    }
    let today = career.date;
    let squad: Vec<&Player> = world.squad(club).collect();
    let here: BTreeSet<Id> = squad.iter().map(|p| p.id).collect();
    let mut joined = career.dynamics.ai_clubs.get(&club).map(|a| a.joined.clone()).unwrap_or_default();
    joined.retain(|id, _| here.contains(id));
    let initializing = joined.is_empty();
    for p in squad {
        if joined.contains_key(&p.id) {
            continue;
        }
        let date = if initializing && p.loan.is_none() {
            resolve_initial_join_date(world, career, p, club)
        } else {
            today
        };
        joined.insert(p.id, date);
    }
    career.dynamics.ai_clubs.entry(club).or_default().joined = joined;
}

/// Computes an academy-inclusive start date (from age 16) for a continuous
/// homegrown player, ensuring at least ~0.5 yrs for young scholars and
/// clamping to `today`.
fn academy_join_date(p: &Player, today: Date) -> Date {
    let age = p.person.birth_date.age_on(today);
    if age <= 16 {
        return today.add_days(-182);
    }
    let scholar_start = Date::new(p.person.birth_date.year + 16, 7, 1);
    let max_back = today.add_days(-20 * 365);
    let min_back = today.add_days(-182);
    scholar_start.max(max_back).min(min_back).min(today)
}

/// Result of walking `career.player_history[player]` backward from the season
/// before `career.season.year`.
struct HistoryTenure {
    /// Confirmed uninterrupted spell at `club` (either direct seasons or
    /// homegrown loans out from `club`).
    confirmed: bool,
    /// Full seasons in the current uninterrupted spell at `club`.
    full_seasons: i32,
    /// True if the spell started mid-season (split season with another club).
    started_mid_season: bool,
    /// True if we hit a permanent (non-loan) season at another club, meaning
    /// the player has not been continuously at `club` since his youth years.
    had_other_permanent_club: bool,
}

fn walk_player_history(seasons: &[PastSeason], club: Id, prev_year: i32, is_homegrown: bool) -> HistoryTenure {
    let mut by_year: BTreeMap<i32, Vec<&PastSeason>> = BTreeMap::new();
    for s in seasons {
        by_year.entry(s.year).or_default().push(s);
    }

    let mut full_seasons: i32 = 0;
    let mut pending_loans: i32 = 0;
    let mut confirmed = false;
    let mut started_mid_season = false;
    let mut had_other_permanent_club = seasons.iter().any(|s| s.year <= prev_year && s.club_id != club && !s.loan);

    let min_year = prev_year - 25;
    let mut y = prev_year;
    while y >= min_year {
        let Some(rows) = by_year.get(&y) else {
            // Bridge at most a single unlogged/injured season if the immediately
            // preceding season was a non-loan season at this club.
            let prev_has_own = by_year
                .get(&(y - 1))
                .is_some_and(|r| r.iter().any(|s| s.club_id == club && !s.loan));
            if prev_has_own {
                pending_loans += 1;
                y -= 1;
                continue;
            }
            break;
        };

        let has_own_non_loan = rows.iter().any(|s| s.club_id == club && !s.loan);
        let has_other_non_loan = rows.iter().any(|s| s.club_id != club && !s.loan);
        let has_other_loan = rows.iter().any(|s| s.club_id != club && s.loan);

        if has_own_non_loan && !has_other_non_loan {
            full_seasons += pending_loans + 1;
            pending_loans = 0;
            confirmed = true;
        } else if has_own_non_loan && has_other_non_loan {
            // Joined mid-season (e.g. January window) from another club.
            full_seasons += pending_loans;
            pending_loans = 0;
            started_mid_season = true;
            confirmed = true;
            had_other_permanent_club = true;
            break;
        } else if has_other_loan && !has_other_non_loan {
            // Spent the season out on loan — hold until an earlier club season
            // or homegrown status confirms he was loaned out by `club`.
            pending_loans += 1;
        } else {
            // Permanent season at another club ends the current spell.
            had_other_permanent_club = true;
            break;
        }
        y -= 1;
    }

    // A homegrown youngster returning from his first loan spell(s) without an
    // earlier senior season at `club` still belongs to the club.
    if pending_loans > 0 && is_homegrown && !had_other_permanent_club {
        full_seasons += pending_loans;
        confirmed = true;
    }

    HistoryTenure {
        confirmed,
        full_seasons,
        started_mid_season,
        had_other_permanent_club,
    }
}

fn resolve_initial_join_date(world: &World, career: &Career, p: &Player, club: Id) -> Date {
    let today = career.date;
    let is_homegrown = p.record.youth_club == Some(club);

    // 1. Explicit pack-provided join date (future-ready).
    if let Some(d) = p.record.joined_club {
        return d.min(today);
    }

    // 2. Latest non-loan transfer in career/world transfer history.
    let latest_non_loan = career
        .market
        .history
        .iter()
        .enumerate()
        .filter(|(_, n)| n.player_id == p.id && n.date <= today && n.kind != DealKind::Loan)
        .max_by_key(|(idx, n)| (n.date, *idx))
        .map(|(_, n)| n);

    if let Some(m) = latest_non_loan {
        if m.to == Some(club) {
            return m.date.min(today);
        }
    }

    // 3. Derive consecutive trailing seasons from player_history.
    let prev_year = career.season.year - 1;
    if let Some(seasons) = career.player_history.get(&p.id).filter(|v| !v.is_empty()) {
        let h = walk_player_history(seasons, club, prev_year, is_homegrown);
        if h.confirmed {
            let history_date = if h.started_mid_season {
                Date::new(career.season.year - h.full_seasons, 1, 15).min(today)
            } else {
                Date::new(career.season.year - h.full_seasons, 7, 1).min(today)
            };
            if is_homegrown && !h.had_other_permanent_club {
                let acad = academy_join_date(p, today);
                return history_date.min(acad);
            }
            return history_date;
        }
        // Player has recorded seasons at other clubs and 0 trailing seasons here:
        // treat as a new arrival (0.0 yrs) unless he is a continuous homegrown player
        // with no permanent spell elsewhere.
        if is_homegrown && !h.had_other_permanent_club {
            return academy_join_date(p, today);
        }
        return today;
    }

    // 4. Homegrown academy player with no senior history logged yet.
    if is_homegrown {
        return academy_join_date(p, today);
    }

    // 5. Fallback when no history exists for this player:
    //    - Real-data world packs: small cap (<= 1.5 yrs) so uncovered leagues
    //      never generate inflated 8-year tenures.
    //    - Procedurally generated worlds: full seeded veteran-to-newcomer spread.
    let age = p.person.birth_date.age_on(today) as f64;
    let mut rng = Rng::new(career.seed ^ hash_str(&format!("joined-{}", p.id)));
    let u = rng.f64();
    if world.has_history() {
        let max_years = (age - 17.0).clamp(0.25, 1.5);
        let days = (u * max_years * 365.0).round() as i64;
        today.add_days(-days)
    } else {
        let max_years = (age - 17.0).clamp(0.5, 10.0);
        let days = (u * u * max_years * 365.0).round() as i64;
        today.add_days(-days)
    }
}

/// Join date recorded for `player` at `club` (user or AI).
pub fn joined_date_of(career: &Career, club: Id, player: Id) -> Option<Date> {
    if (career.dynamics.club_id == club || (career.dynamics.club_id == 0 && career.club_id == club)) && !career.dynamics.joined.is_empty() {
        career.dynamics.joined.get(&player).copied()
    } else {
        career.dynamics.ai_clubs.get(&club).and_then(|a| a.joined.get(&player).copied())
    }
}

/// Years `player` has spent at `club`, as a fraction.
pub fn tenure_years_at(career: &Career, club: Id, player: Id) -> f64 {
    joined_date_of(career, club, player).map(|d| d.days_until(career.date).max(0) as f64 / 365.0).unwrap_or(0.0)
}

/// Years at the career club, as a fraction.
pub fn tenure_years(career: &Career, player: Id) -> f64 {
    tenure_years_at(career, career.club_id, player)
}

/// Latest tracked cohesion (0 to 100) for any club, if simulated.
pub fn club_cohesion(career: &Career, club: Id) -> Option<u8> {
    if active_user_club(career) == Some(club) {
        career.dynamics.weeks.last().map(|w| w.cohesion)
    } else {
        career.dynamics.ai_clubs.get(&club).filter(|a| !a.joined.is_empty()).map(|a| a.cohesion)
    }
}

/// The captain of any club: the explicit tactic captain if still at the club,
/// else for AI clubs the appointed AI captain, else the natural senior leader.
pub fn captain_of(world: &World, career: &Career, club: Id) -> Option<Id> {
    let at_club = |id: &Id| world.player(*id).is_some_and(|p| p.club_id == Some(club));
    if let Some(picked) = career.clubs.get(&club).and_then(|c| c.tactic.takers.captain).filter(at_club) {
        return Some(picked);
    }
    if active_user_club(career) == Some(club) {
        return talk::chat::captain(world, career);
    }
    if let Some(ai_cap) = career.extra.captaincy.ai_clubs.get(&club).and_then(|a| a.captain).filter(at_club) {
        return Some(ai_cap);
    }
    world
        .squad(club)
        .filter(|p| p.squad == SquadRole::Senior)
        .max_by_key(|p| (p.attributes.leadership, world.age(&p.person), std::cmp::Reverse(p.id)))
        .map(|p| p.id)
}

/// The captain: the one picked on the tactics screen, else the most senior.
pub fn captain(world: &World, career: &Career) -> Option<Id> {
    let picked = career.clubs.get(&career.club_id).and_then(|c| c.tactic.takers.captain);
    picked.filter(|id| world.player(*id).is_some_and(|p| p.club_id == Some(career.club_id))).or_else(|| talk::chat::captain(world, career))
}

fn leadership_roles_for(career: &Career, club: Id) -> (Option<Id>, Option<Id>) {
    if active_user_club(career) == Some(club) {
        (career.extra.captaincy.vice, career.extra.captaincy.third)
    } else if let Some(ai) = career.extra.captaincy.ai_clubs.get(&club) {
        (ai.vice, ai.third)
    } else {
        (None, None)
    }
}

/// How much say a player has in his club's dressing room (about 0 to 130).
fn influence_at(world: &World, career: &Career, club: Id, p: &Player, captain: Option<Id>, vice: Option<Id>, third: Option<Id>, role: Role) -> i32 {
    let age = world.age(&p.person) as i32;
    let mut s = (tenure_years_at(career, club, p.id).min(8.0) * 5.0).round() as i32;
    s += ((age - 18).clamp(0, 14)) * 2;
    s += i32::from(p.attributes.leadership) / 4;
    s += i32::from(p.hidden.personality.professionalism) / 10;
    s += match role {
        Role::Star => 20,
        Role::Key => 15,
        Role::Regular => 10,
        Role::Rotation => 3,
        _ => 0,
    };
    if captain == Some(p.id) {
        s += 25;
    } else if vice == Some(p.id) {
        s += 12;
    } else if third == Some(p.id) {
        s += 6;
    }
    if p.loan.is_some() {
        s /= 2;
    }
    s
}

fn hierarchy_for_squad(world: &World, career: &Career, club: Id, squad: &[&Player], roles: Option<&market::RoleIndex>) -> Vec<(Id, Tier, i32)> {
    let cap = captain_of(world, career, club);
    let (vice, third) = leadership_roles_for(career, club);
    let mut v: Vec<(Id, i32)> = squad
        .iter()
        .map(|p| {
            let role = roles.map(|r| r.role(world, club, p)).unwrap_or_else(|| market::role_at(world, club, p));
            (p.id, influence_at(world, career, club, p, cap, vice, third, role))
        })
        .collect();
    v.sort_by_key(|&(id, s)| (std::cmp::Reverse(s), id));
    v.into_iter()
        .enumerate()
        .map(|(i, (id, s))| {
            let tier = match i {
                0..=1 => Tier::TeamLeader,
                2..=5 => Tier::HighlyInfluential,
                6..=11 => Tier::Influential,
                _ => Tier::Other,
            };
            (id, tier, s)
        })
        .collect()
}

/// The hierarchy for any club: every senior player with his tier and influence.
pub fn hierarchy_for(world: &World, career: &Career, club: Id) -> Vec<(Id, Tier, i32)> {
    let squad: Vec<&Player> = world.squad(club).filter(|p| p.squad == SquadRole::Senior).collect();
    hierarchy_for_squad(world, career, club, &squad, None)
}

/// The hierarchy: every senior player with his tier and influence, most
/// influential first. Two team leaders (the captain always one of them),
/// then four highly influential and six influential players.
pub fn hierarchy(world: &World, career: &Career) -> Vec<(Id, Tier, i32)> {
    hierarchy_for(world, career, career.club_id)
}

// --------------------------------------------------------------- cliques

fn line(p: Position) -> u8 {
    match p {
        Position::GK => 0,
        Position::LB | Position::CB | Position::RB => 1,
        Position::DM | Position::CM | Position::AM => 2,
        Position::LW | Position::RW | Position::ST => 3,
    }
}

/// How naturally two players get on (0 to about 10).
pub(super) fn affinity_at(world: &World, career: &Career, club: Id, a: &Player, b: &Player) -> i32 {
    let mut s = 0;
    if a.person.nationality == b.person.nationality {
        s += 3;
    }
    let (aa, ab) = (world.age(&a.person) as i32, world.age(&b.person) as i32);
    if (aa - ab).abs() <= 3 {
        s += 2;
    }
    if aa >= 29 && ab >= 29 {
        s += 1;
    }
    if aa <= 21 && ab <= 21 {
        s += 2;
    }
    let (ta, tb) = (tenure_years_at(career, club, a.id), tenure_years_at(career, club, b.id));
    if ta >= 3.0 && tb >= 3.0 {
        s += 2;
    }
    if ta < 1.0 && tb < 1.0 {
        s += 1;
    }
    if line(a.position) == line(b.position) {
        s += 1;
    }
    s
}

fn cliques_for_order(world: &World, career: &Career, club: Id, order: &[(Id, Tier, i32)], players: &BTreeMap<Id, &Player>) -> Vec<Clique> {
    let mut taken: BTreeSet<Id> = BTreeSet::new();
    let mut out = Vec::new();
    for (seed, tier, _) in order {
        if out.len() >= 5 || taken.contains(seed) || *tier == Tier::Other {
            continue;
        }
        let Some(&a) = players.get(seed) else { continue };
        let mut cands: Vec<(i32, Id)> = order
            .iter()
            .filter(|(id, _, _)| id != seed && !taken.contains(id))
            .filter_map(|(id, _, _)| players.get(id).map(|b| (affinity_at(world, career, club, a, b), *id)))
            .filter(|(s, _)| *s >= 4)
            .collect();
        cands.sort_by_key(|&(s, id)| (std::cmp::Reverse(s), id));
        let mut members = vec![*seed];
        for (_, id) in cands {
            if members.len() >= 6 {
                break;
            }
            let Some(&cand) = players.get(&id) else { continue };
            let avg = members.iter().map(|m| affinity_at(world, career, club, players[m], cand)).sum::<i32>() / members.len() as i32;
            if avg >= 3 {
                members.push(id);
            }
        }
        if members.len() < 3 {
            continue;
        }
        taken.extend(members.iter().copied());
        let ps: Vec<&Player> = members.iter().map(|m| players[m]).collect();
        let (mut name, mut bond) = describe_at(world, career, club, &ps);
        if out.iter().any(|c: &Clique| c.name == name) {
            let lead = ps[0];
            bond = format!("{bond} Gathered around {}.", lead.person.full_name());
            name = format!("{}'s circle", lead.person.last_name);
        }
        let mood = (members.iter().map(|m| i32::from(career.talk.mood(*m))).sum::<i32>() / members.len() as i32) as i8;
        out.push(Clique { id: out.len(), name, bond, leader: *seed, members, mood });
    }
    out
}

/// Social groups for any club's senior squad.
pub fn cliques_for(world: &World, career: &Career, club: Id) -> Vec<Clique> {
    let squad: Vec<&Player> = world.squad(club).filter(|p| p.squad == SquadRole::Senior).collect();
    let order = hierarchy_for_squad(world, career, club, &squad, None);
    let players: BTreeMap<Id, &Player> = squad.into_iter().map(|p| (p.id, p)).collect();
    cliques_for_order(world, career, club, &order, &players)
}

/// The squad's social groups. The most influential players pull in those
/// they get on with best; up to five groups of two to six. Players in no
/// group are on the fringes.
pub fn cliques(world: &World, career: &Career) -> Vec<Clique> {
    cliques_for(world, career, career.club_id)
}

fn describe_at(world: &World, career: &Career, club: Id, ps: &[&Player]) -> (String, String) {
    let n = ps.len() as f64;
    let mut nat: BTreeMap<&str, usize> = BTreeMap::new();
    for p in ps {
        *nat.entry(p.person.nationality.as_str()).or_default() += 1;
    }
    let (top_nat, top_n) = nat.iter().max_by_key(|(_, c)| **c).map(|(k, c)| (*k, *c)).unwrap_or(("", 0));
    let age = ps.iter().map(|p| world.age(&p.person) as f64).sum::<f64>() / n;
    let ten = ps.iter().map(|p| tenure_years_at(career, club, p.id)).sum::<f64>() / n;
    let home = world.club_nation(club);
    let leader = ps[0].person.last_name.clone();
    if top_n * 4 >= ps.len() * 3 && top_nat != home {
        let nation = world.nation_name(top_nat);
        return (format!("The {nation} group"), format!("Mostly from {nation}; they share a language and look after each other."));
    }
    if ten >= 5.0 {
        return ("The old guard".into(), format!("Long-serving players, on average {ten:.0} years at the club."));
    }
    if age <= 22.0 {
        return ("The young lads".into(), format!("Young players, average age {age:.0}, who came through together."));
    }
    if ten < 1.0 {
        return ("The new arrivals".into(), "Players who joined in the last year and are still finding their feet.".into());
    }
    if age >= 29.0 {
        return ("The senior pros".into(), format!("Experienced players, average age {age:.0}."));
    }
    (format!("{leader}'s circle"), format!("Friends around {}; similar age and time at the club.", ps[0].person.full_name()))
}

/// The clique a player belongs to, if any.
pub fn clique_of(cliques: &[Clique], player: Id) -> Option<&Clique> {
    cliques.iter().find(|c| c.members.contains(&player))
}

// ------------------------------------------------------------ happiness

/// League games played and points from the last five.
fn games_and_form(career: &Career) -> (u16, i32) {
    let club = career.club_id;
    let mut played: Vec<&super::Fixture> =
        career.season.fixtures.iter().filter(|f| f.kind == super::FixtureKind::League && f.result.is_some() && (f.home == club || f.away == club)).collect();
    played.sort_by_key(|f| f.date);
    let pts = played
        .iter()
        .rev()
        .take(5)
        .map(|f| {
            let r = f.result.as_ref().unwrap();
            let (gf, ga) = if f.home == club { (r.home_goals, r.away_goals) } else { (r.away_goals, r.home_goals) };
            match gf.cmp(&ga) {
                std::cmp::Ordering::Greater => 3,
                std::cmp::Ordering::Equal => 1,
                std::cmp::Ordering::Less => 0,
            }
        })
        .sum();
    (played.len() as u16, pts)
}

/// How much of the football a player in this role expects.
pub fn expected_share(role: Role) -> f64 {
    match role {
        Role::Star => happy::SHARE_STAR(),
        Role::Key => happy::SHARE_KEY(),
        Role::Regular => happy::SHARE_REGULAR(),
        Role::Rotation => happy::SHARE_ROTATION(),
        Role::Backup => happy::SHARE_BACKUP(),
        Role::Prospect => happy::SHARE_PROSPECT(),
    }
}

fn role_word(role: Role) -> &'static str {
    match role {
        Role::Star => "a star player",
        Role::Key => "a key player",
        Role::Regular => "a regular starter",
        Role::Rotation => "a squad rotation player",
        Role::Backup => "a backup",
        Role::Prospect => "a prospect",
    }
}

/// What the dynamics need, worked out once for the whole squad.
pub struct Context {
    games: u16,
    form: i32,
    tiers: BTreeMap<Id, Tier>,
    cliques: Vec<Clique>,
    leaders_mood: Option<i32>,
    /// Average happiness of the senior squad: groups and leaders pull
    /// players relative to it, so the dynamics spread mood rather than add it.
    squad_mood: i32,
}

impl Context {
    pub fn new(world: &World, career: &Career) -> Context {
        let (games, form) = games_and_form(career);
        let h = hierarchy(world, career);
        let leaders: Vec<i32> = h.iter().filter(|(_, t, _)| *t == Tier::TeamLeader).map(|(id, _, _)| i32::from(career.talk.mood(*id))).collect();
        let leaders_mood = (!leaders.is_empty()).then(|| leaders.iter().sum::<i32>() / leaders.len() as i32);
        let squad_mood = if h.is_empty() { 0 } else { h.iter().map(|(id, _, _)| i32::from(career.talk.mood(*id))).sum::<i32>() / h.len() as i32 };
        Context { games, form, tiers: h.iter().map(|(id, t, _)| (*id, *t)).collect(), cliques: cliques(world, career), leaders_mood, squad_mood }
    }

    pub fn tier(&self, player: Id) -> Tier {
        self.tiers.get(&player).copied().unwrap_or(Tier::Other)
    }

    pub fn cliques(&self) -> &[Clique] {
        &self.cliques
    }
}

fn factor(key: &str, label: &str, value: i32, note: String) -> Factor {
    Factor { key: key.into(), label: label.into(), value, note }
}

/// Why a player feels the way he does. The sum (capped at -70 and 50) is
/// where his happiness is heading.
pub fn factors(world: &World, career: &Career, ctx: &Context, p: &Player) -> Vec<Factor> {
    let id = p.id;
    let today = career.date;
    let mut out = Vec::new();
    // He expects the football his place in the squad earns him, or what
    // his contract promised him if that is more.
    let ranked = market::role_at(world, career.club_id, p);
    let role = p.contract.as_ref().and_then(|c| c.terms.status).map_or(ranked, |promised| promised.min(ranked));
    let ambition = f64::from(p.hidden.personality.ambition);

    // Playing time and results (the long-standing core of the mood).
    let apps = career.players.get(&id).map(|s| s.apps).unwrap_or(0);
    if ctx.games >= 3 {
        let share = f64::from(apps) / f64::from(ctx.games);
        let minutes = ((share - expected_share(role)) * 100.0 * (happy::MINUTES_BASE() + ambition / happy::MINUTES_AMBITION())).round() as i32;
        let note = format!(
            "{apps} appearances in {} league games. He sees himself as {} and expects about {}% of the games.",
            ctx.games,
            role_word(role),
            (expected_share(role) * 100.0).round()
        );
        out.push(factor("playing_time", "Playing time", minutes, note));
        let results = (ctx.form - happy::FORM_PAR()) * happy::FORM_POINT();
        out.push(factor("results", "Team results", results, format!("{} points from the last five league games.", ctx.form)));
    } else {
        out.push(factor("playing_time", "Playing time", 0, "Too early in the season to judge.".into()));
    }

    // Promises made to him.
    let mut kept = 0;
    let mut broken = 0;
    let mut open = 0;
    for c in &career.talk.comms.commitments {
        if c.who != Who::Player(id) || c.kind != talk::comms::CommitKind::Promise {
            continue;
        }
        match c.status {
            talk::comms::CommitStatus::Open => open += 1,
            talk::comms::CommitStatus::Kept if c.made.days_until(today) <= 180 => kept += 1,
            talk::comms::CommitStatus::Broken if c.made.days_until(today) <= 180 => broken += 1,
            _ => {}
        }
    }
    if kept + broken + open > 0 {
        let v = kept * happy::PROMISE_KEPT() - broken * happy::PROMISE_BROKEN();
        let mut parts = Vec::new();
        if open > 0 {
            parts.push(format!("{open} waiting to be kept"));
        }
        if kept > 0 {
            parts.push(format!("{kept} kept"));
        }
        if broken > 0 {
            parts.push(format!("{broken} broken"));
        }
        out.push(factor("promises", "Promises", v, format!("Promises to him: {}.", parts.join(", "))));
    }

    // The role he plays in the tactic, out-of-position discomfort, and
    // tactical familiarity churn.
    if career.seat.manager {
        if let Some((v, note)) = super::tactics_lab::role_factor(career, p) {
            out.push(factor("role", "Tactical role", v, note));
        }
        if let Some(cs) = career.clubs.get(&career.club_id) {
            let slots = cs.tactic.slots();
            if let Some(k) = cs.tactic.lineup.iter().position(|s| *s == Some(id)) {
                if let Some(slot) = slots.get(k) {
                    if slot.position != p.position && p.familiarity_in(slot.position) < 50 {
                        out.push(factor(
                            "out_of_position",
                            "Played out of position",
                            -4,
                            format!("Asked to play {:?} instead of his natural {:?}.", slot.position, p.position),
                        ));
                    }
                }
            }
            let fam = career.training.familiarity.get(&cs.tactic.formation).copied().unwrap_or(1.0);
            if fam < 0.45 {
                out.push(factor(
                    "tactical_churn",
                    "Tactical uncertainty",
                    -3,
                    "Frequent tactical changes have left the squad unsure of its shape.".into(),
                ));
            }
        }
    }

    // Training workload & jadedness.
    if let Some(pt) = career.training.players.get(&id) {
        let heavy = career.training.intensity == super::training::Intensity::Hard || pt.load == super::training::PlayerLoad::Extra;
        if pt.jaded >= 0.65 || (heavy && pt.jaded >= 0.5) {
            let v = if pt.jaded >= 0.72 { -6 } else { -3 };
            out.push(factor("training_load", "Training workload", v, "Carrying heavy legs and feeling overworked in training.".into()));
        }
    }

    // The food at the club.
    let food = super::canteen::morale(world, career, career.club_id);
    if food != 0 {
        let note = if food > 0 { "He likes the food and the canteen here." } else { "The canteen is not what he expects at a club like this." };
        out.push(factor("canteen", "Canteen", food, note.into()));
    }

    // League table stakes: title excitement vs relegation tension.
    let club_id = career.club_id;
    if let Some(league_id) = world.club(club_id).map(|c| c.competition_id) {
        let rows = career.table(league_id);
        let n = rows.len();
        if n >= 6 {
            if let Some(pos) = rows.iter().position(|r| r.club_id == club_id) {
                if rows[pos].played >= 15 {
                    if pos <= 1 && rows[0].points.saturating_sub(rows[pos].points) <= 4 {
                        out.push(factor("table_stakes", "Title race", 2, "Excited to be fighting at the top of the table.".into()));
                    } else if pos >= n.saturating_sub(3) && ambition >= 55.0 {
                        out.push(factor("table_stakes", "Relegation battle", -4, "Worried about the club's relegation fight.".into()));
                    }
                }
            }
        }
    }

    // Contract.
    if let Some(c) = &p.contract {
        let months = today.days_until(c.expires) / 30;
        let talking = career.talk.negotiations.iter().any(|n| n.player == id && n.live());
        if months <= 6 && !talking && p.loan.is_none() {
            let v = -(happy::CONTRACT_EXPIRING() + (ambition / happy::CONTRACT_AMBITION()) as i32);
            out.push(factor("contract", "Contract", v, format!("His deal runs out in {} months and nobody has talked to him about a new one.", months.max(0))));
        } else if months <= 12 && ambition >= 70.0 && !talking && p.loan.is_none() {
            out.push(factor("contract", "Contract", -happy::CONTRACT_YEAR_LEFT(), "Only a year left on his deal; he wants to know where he stands.".into()));
        } else if talking {
            out.push(factor("contract", "Contract", happy::CONTRACT_TALKS(), "Contract talks are under way.".into()));
        }
    }

    // On the transfer list.
    if career.market.listed.contains(&id) {
        let wanted_out = career.talk.mood(id) < happy::WANTS_OUT();
        let v = if wanted_out { happy::LISTED_WANTED() } else { -happy::LISTED_UNWANTED() };
        let note = if wanted_out { "He is on the transfer list, which is what he wanted." } else { "He is on the transfer list and feels unwanted." };
        out.push(factor("listed", "Transfer list", v, note.into()));
    }
    // Head turned by a rejected bid from another club.
    if let Some((buyer, fee, until)) = career.market.head_turned.get(&id) {
        if *until >= today {
            out.push(factor(
                "head_turned",
                "Transfer interest",
                -10,
                format!("His head was turned when the club rejected {buyer}'s {} bid.", market::money(*fee)),
            ));
        }
    }
    // Direct positional competitor just signed ahead of him.
    if let Some((rival_name, until)) = career.market.rival_signed.get(&id) {
        if *until >= today {
            out.push(factor(
                "rival_signed",
                "New competition",
                -6,
                format!("Worried about his place after the arrival of {rival_name}."),
            ));
        }
    }

    // How talks with the manager have gone (changes since he arrived).
    let key = format!("{}>{}", Who::Player(id).key(), Who::User.key());
    if let Some(r) = career.talk.rels.get(&key) {
        let v = i32::from(r.trust) / happy::TRUST_DIVISOR().max(1);
        if v != 0 {
            let note = if v > 0 { "Your talks with him have built trust." } else { "He trusts you less after how you have dealt with him." };
            out.push(factor("manager", "Relationship with you", v, note.into()));
        }
    }
    // What he made of recent talks, and whether you are one of his favoured
    // (or disliked) people. Both come from AI-led chats.
    let glow = i32::from(career.talk.glow.get(&id).copied().unwrap_or(0));
    if glow != 0 {
        let note = if glow > 0 { "Recent talks with you have left him feeling valued." } else { "Recent talks with you have left a sour taste." };
        out.push(factor("talks", "Recent talks", glow, note.into()));
    }
    match career.talk.regard_of(Who::Player(id)) {
        1 => {
            out.push(factor("favoured", "Favoured personnel", crate::talk::verdict::FAVOURED_HAPPINESS(), "He counts you among his favoured personnel.".into()))
        }
        -1 => out.push(factor(
            "disliked",
            "Disliked personnel",
            -crate::talk::verdict::FAVOURED_HAPPINESS(),
            "He counts you among the people he dislikes.".into(),
        )),
        _ => {}
    }

    // Standing in the squad.
    let tier = ctx.tier(id);
    match tier {
        Tier::TeamLeader => {
            out.push(factor("status", "Squad status", happy::LEADER_STATUS(), "One of the team leaders; the dressing room listens to him.".into()))
        }
        Tier::Other if role == Role::Star => out.push(factor(
            "status",
            "Squad status",
            -happy::STAR_NO_SAY(),
            "One of the best players here but has little say in the dressing room yet.".into(),
        )),
        _ => {}
    }

    // His friends in the squad.
    if let Some(c) = clique_of(&ctx.cliques, id) {
        let others: Vec<i32> = c.members.iter().filter(|m| **m != id).map(|m| i32::from(career.talk.mood(*m))).collect();
        if !others.is_empty() {
            let avg = others.iter().sum::<i32>() / others.len() as i32;
            let lead = if c.leader == id { avg } else { i32::from(career.talk.mood(c.leader)) };
            let group = (avg + lead) / 2;
            let v = (f64::from(group - ctx.squad_mood) * happy::CLIQUE_PULL()).round().clamp(-happy::CLIQUE_CAP(), happy::CLIQUE_CAP()) as i32;
            if v != 0 {
                let rel = if v > 0 { "happier than" } else { "less happy than" };
                out.push(factor(
                    "clique",
                    "His group",
                    v,
                    format!("Part of {}; the group is {}, {rel} the squad as a whole.", c.name.to_lowercase(), mood_word(avg as i8)),
                ));
            }
        }
    }

    // The mood the leaders set.
    if tier != Tier::TeamLeader {
        if let Some(l) = ctx.leaders_mood {
            let v = (f64::from(l - ctx.squad_mood) * happy::LEADERS_PULL()).round().clamp(-happy::LEADERS_CAP(), happy::LEADERS_CAP()) as i32;
            if v.abs() >= happy::LEADERS_MIN() {
                let note = if v > 0 {
                    "The team leaders are in better spirits than the squad and it rubs off."
                } else {
                    "The team leaders are unhappier than the rest and it spreads."
                };
                out.push(factor("leaders", "Dressing room leaders", v, note.into()));
            }
        }
    }
    out
}

/// Where each senior player's happiness is heading.
pub fn targets(world: &World, career: &Career) -> BTreeMap<Id, i32> {
    let ctx = Context::new(world, career);
    world
        .squad(career.club_id)
        .filter(|p| p.squad == SquadRole::Senior)
        .map(|p| (p.id, factors(world, career, &ctx, p).iter().map(|f| f.value).sum::<i32>().clamp(happy::TARGET_MIN(), happy::TARGET_MAX())))
        .collect()
}

fn cohesion_for_ids(career: &Career, club: Id, ids: &[Id], cliques: &[Clique]) -> u8 {
    if ids.is_empty() {
        return 50;
    }
    let n = ids.len() as f64;
    let mood = ids.iter().map(|i| f64::from(career.talk.mood(*i))).sum::<f64>() / n;
    let tenure = ids.iter().map(|i| tenure_years_at(career, club, *i).min(5.0)).sum::<f64>() / n;
    let spread = match (cliques.iter().map(|c| c.mood).max(), cliques.iter().map(|c| c.mood).min()) {
        (Some(a), Some(b)) => f64::from(a) - f64::from(b),
        _ => 0.0,
    };
    let fringe = ids.iter().filter(|i| clique_of(cliques, **i).is_none()).count() as f64 / n;
    (happy::COHESION_BASE() + mood * happy::COHESION_MOOD() + tenure * happy::COHESION_TENURE()
        - spread * happy::COHESION_SPREAD()
        - fringe * happy::COHESION_FRINGE())
    .round()
    .clamp(0.0, 100.0) as u8
}

/// 0 to 100: how well any club's senior squad gets on.
pub fn cohesion_for(world: &World, career: &Career, club: Id, cliques: &[Clique]) -> u8 {
    let ids: Vec<Id> = world.squad(club).filter(|p| p.squad == SquadRole::Senior).map(|p| p.id).collect();
    cohesion_for_ids(career, club, &ids, cliques)
}

/// 0 to 100: how well the squad gets on.
pub fn cohesion(world: &World, career: &Career, cliques: &[Clique]) -> u8 {
    let ids = seniors(world, career);
    cohesion_for_ids(career, career.club_id, &ids, cliques)
}

fn log(career: &mut Career, text: String, tone: i8, player: Option<Id>) {
    let date = career.date;
    career.dynamics.log.push(LogEntry { date, text, tone, player });
    let n = career.dynamics.log.len();
    if n > KEEP_LOG {
        career.dynamics.log.drain(0..n - KEEP_LOG);
    }
}

fn player_name(world: &World, id: Id) -> String {
    world.player(id).map(|p| p.person.full_name()).unwrap_or_else(|| "A player".into())
}

/// A promise to a player was kept or broken: his friends notice, and a
/// broken promise to a team leader is felt by the whole squad.
pub fn promise_settled(world: &World, career: &mut Career, player: Id, kept: bool, text: &str) {
    if world.player(player).is_none_or(|p| p.club_id != Some(career.club_id)) {
        return;
    }
    let ctx = Context::new(world, career);
    let name = player_name(world, player);
    let tier = ctx.tier(player);
    let friends: Vec<Id> = clique_of(&ctx.cliques, player).map(|c| c.members.iter().copied().filter(|m| *m != player).collect()).unwrap_or_default();
    let group = clique_of(&ctx.cliques, player).map(|c| c.name.to_lowercase());
    for f in &friends {
        career.talk.shift_mood(*f, if kept { happy::FRIEND_KEPT() } else { -happy::FRIEND_BROKEN() });
        talk::relations::adjust(career, Who::Player(*f), Who::User, if kept { happy::FRIEND_TRUST_KEPT() } else { -happy::FRIEND_TRUST_BROKEN() }, 0, 0);
    }
    if !kept && tier == Tier::TeamLeader {
        for id in seniors(world, career) {
            if id != player && !friends.contains(&id) {
                career.talk.shift_mood(id, -happy::LEADER_GRIEVANCE());
            }
        }
    }
    let what = text.trim_end_matches('.').to_lowercase();
    let text = match (kept, &group) {
        (true, Some(g)) => format!("You kept your promise to {name} ({what}). {} noticed.", capital(g)),
        (true, None) => format!("You kept your promise to {name} ({what})."),
        (false, Some(g)) if tier == Tier::TeamLeader => {
            format!("You broke your promise to {name} ({what}). He is a team leader: {g} and the rest of the squad took it badly.")
        }
        (false, Some(g)) => format!("You broke your promise to {name} ({what}). {} took it badly.", capital(g)),
        (false, None) if tier == Tier::TeamLeader => format!("You broke your promise to {name} ({what}). As a team leader, his grievance spread."),
        (false, None) => format!("You broke your promise to {name} ({what})."),
    };
    log(career, text, if kept { 1 } else { -1 }, Some(player));
}

/// Appends a dressing-room event to the dynamics log.
pub(crate) fn note_event(career: &mut Career, text: String, tone: i8, player: Option<Id>) {
    log(career, text, tone, player);
}

/// Called right before an influential player departs on a permanent move:
/// his clique mates feel the loss and, if he was a Team Leader, another
/// senior figure may ask about the club's ambition.
pub(crate) fn on_leader_sold(world: &World, career: &mut Career, player: Id, buyer_name: &str) {
    if !career.seat.at_club() || career.sacked || world.player(player).is_none_or(|p| p.club_id != Some(career.club_id)) {
        return;
    }
    let ctx = Context::new(world, career);
    let tier = ctx.tier(player);
    if !matches!(tier, Tier::TeamLeader | Tier::HighlyInfluential) {
        return;
    }
    let name = player_name(world, player);
    let friends: Vec<Id> = clique_of(&ctx.cliques, player)
        .map(|c| c.members.iter().copied().filter(|m| *m != player).collect())
        .unwrap_or_default();
    let hit = if tier == Tier::TeamLeader { -5 } else { -3 };
    for f in &friends {
        career.talk.shift_mood(*f, hit);
    }
    if tier == Tier::TeamLeader {
        for id in seniors(world, career) {
            if id != player && !friends.contains(&id) {
                career.talk.shift_mood(id, -2);
            }
        }
        log(career, format!("Selling team leader {name} to {buyer_name} unsettled the dressing room."), -1, Some(player));
        let spokesman = friends
            .first()
            .copied()
            .or_else(|| hierarchy(world, career).into_iter().find(|(id, _, _)| *id != player).map(|(id, _, _)| id));
        if let Some(spokesman) = spokesman {
            let reason = format!("Letting {name} leave for {buyer_name} has rattled a few lads in the dressing room. What's the plan to replace him?");
            talk::initiative::ask(
                world,
                career,
                talk::initiative::Ask::new(Who::Player(spokesman), talk::comms::Subject::Transfer, &reason, format!("leader-sold-{player}")).days(5),
            );
        }
    } else if !friends.is_empty() {
        log(career, format!("{name}'s friends in the squad were sad to see him sold to {buyer_name}."), -1, Some(player));
    }
}

/// Dressing-room morale fallout when an AI club permanently sells one of its
/// senior leaders or highly influential figures.
pub fn on_ai_leader_sold(world: &World, career: &mut Career, club: Id, player: Id) {
    if active_user_club(career) == Some(club) {
        return;
    }
    if world.player(player).is_none_or(|p| p.club_id != Some(club) || p.squad != SquadRole::Senior) {
        return;
    }
    ensure_ai_club(world, career, club);
    let order = hierarchy_for(world, career, club);
    let Some((_, tier, _)) = order.iter().find(|(id, _, _)| *id == player).copied() else { return };
    if !matches!(tier, Tier::TeamLeader | Tier::HighlyInfluential) {
        return;
    }
    let mut groups = cliques_for(world, career, club);
    let friends: Vec<Id> = clique_of(&groups, player)
        .map(|c| c.members.iter().copied().filter(|m| *m != player).collect())
        .unwrap_or_default();
    let hit = if tier == Tier::TeamLeader { -5 } else { -3 };
    for f in &friends {
        career.talk.shift_mood(*f, hit);
    }
    if tier == Tier::TeamLeader {
        for (id, _, _) in &order {
            if *id != player && !friends.contains(id) {
                career.talk.shift_mood(*id, -2);
            }
        }
    }
    // Refresh post-sale clique moods, cached cohesion, and average happiness right away.
    for g in &mut groups {
        g.members.retain(|&m| m != player);
        if !g.members.is_empty() {
            g.mood = (g.members.iter().map(|m| i32::from(career.talk.mood(*m))).sum::<i32>() / g.members.len() as i32) as i8;
        }
    }
    groups.retain(|g| g.members.len() >= 2);
    let remaining: Vec<Id> = order.into_iter().map(|(id, _, _)| id).filter(|id| *id != player).collect();
    if !remaining.is_empty() {
        let happiness = (remaining.iter().map(|i| i32::from(career.talk.mood(*i))).sum::<i32>() / remaining.len() as i32) as i8;
        let coh = cohesion_for_ids(career, club, &remaining, &groups);
        let entry = career.dynamics.ai_clubs.entry(club).or_default();
        entry.happiness = happiness;
        entry.cohesion = coh;
    }
}

fn capital(s: &str) -> String {
    let mut c = s.chars();
    c.next().map(|f| f.to_uppercase().collect::<String>() + c.as_str()).unwrap_or_default()
}

/// Weekly, after the moods move: join dates, the snapshot, a word from
/// the staff when a team leader turns, and AI club dressing-room simulation
/// across the rest of the world.
pub fn weekly(world: &World, career: &mut Career) {
    if active_user_club(career).is_some() {
        ensure(world, career);
        let ctx = Context::new(world, career);
        let today = career.date;
        let ids = seniors(world, career);
        let happiness = if ids.is_empty() { 0 } else { ids.iter().map(|i| i32::from(career.talk.mood(*i))).sum::<i32>() / ids.len() as i32 };
        let coh = cohesion(world, career, &ctx.cliques);
        career.dynamics.weeks.push(Week { date: today, happiness: happiness as i8, cohesion: coh });
        let n = career.dynamics.weeks.len();
        if n > KEEP_WEEKS {
            career.dynamics.weeks.drain(0..n - KEEP_WEEKS);
        }

        // Big swings are worth a line in the log.
        for &id in &ids {
            let now = career.talk.mood(id);
            if let Some(&before) = career.dynamics.last_moods.get(&id) {
                let (a, b) = (mood_word(before), mood_word(now));
                if a != b && (i32::from(now) - i32::from(before)).abs() >= 8 {
                    let tone = if now > before { 1 } else { -1 };
                    log(career, format!("{} went from {a} to {b}.", player_name(world, id)), tone, Some(id));
                }
            }
        }
        career.dynamics.last_moods = ids.iter().map(|i| (*i, career.talk.mood(*i))).collect();

        // Happiness from talks fades unless renewed.
        let fade = f64::from(crate::talk::verdict::HAPPINESS_FADE().clamp(0, 100)) / 100.0;
        career.talk.glow.retain(|_, g| {
            let left = f64::from(*g) * (1.0 - fade);
            *g = left.trunc() as i8;
            *g != 0
        });

        // Mentoring groups: steady morale & maturity lift for younger mentees.
        let groups = career.dynamics.mentoring.clone();
        for g in groups {
            let Some(mentor) = world.player(g.mentor_id) else { continue };
            if mentor.club_id != Some(career.club_id) {
                continue;
            }
            let mentor_mood = career.talk.mood(g.mentor_id);
            if mentor_mood >= -10 {
                for mid in g.mentee_ids {
                    if world.player(mid).is_some_and(|p| p.club_id == Some(career.club_id)) {
                        career.talk.shift_mood(mid, 1);
                    }
                }
            }
        }

        // An unhappy leader is a problem the staff raise, once a month at most.
        let leaders: Vec<Id> = ids.iter().copied().filter(|i| ctx.tier(*i) == Tier::TeamLeader && career.talk.mood(*i) <= happy::UNSETTLING_LEADER()).collect();
        for id in leaders {
            if career.dynamics.warned.get(&id).is_some_and(|d| d.days_until(today) < 28) {
                continue;
            }
            career.dynamics.warned.insert(id, today);
            let name = player_name(world, id);
            let group = clique_of(&ctx.cliques, id).map(|c| format!(" {} follow his lead.", c.name)).unwrap_or_default();
            let staff = world
                .club_staff(career.club_id)
                .find(|s| s.role == StaffRole::AssistantManager)
                .map(|s| format!("{} (assistant manager)", s.person.full_name()))
                .unwrap_or_else(|| "Coaching staff".into());
            let body = format!(
                "{name} is {} and he is one of the voices the dressing room listens to.{group} If this goes on it will spread. A word with him, or with his friends, would help.",
                mood_word(career.talk.mood(id))
            );
            career.message(&staff, &format!("{name} is unsettling the dressing room"), body);
            log(career, format!("{name}, a team leader, is unhappy and unsettling the squad."), -1, Some(id));
        }
    } else if !career.dynamics.joined.is_empty() {
        archive_user_to_ai(career);
    }

    weekly_ai(world, career);
}

/// Weekly AI dressing-room simulation across every AI-controlled club:
/// syncs join dates, computes cliques & hierarchy, drifts senior player moods
/// from playing time/results/table stakes/contracts/jadedness/cliques, updates
/// cached cohesion, and feeds severe unrest into board confidence & world news.
pub fn weekly_ai(world: &World, career: &mut Career) {
    let today = career.date;
    let user = active_user_club(career);
    let user_comp = world.club(career.club_id).map(|c| c.competition_id);

    // 1. Single-pass squad index across all clubs (all players for join dates, seniors for dynamics).
    let mut all_by_club: BTreeMap<Id, Vec<&Player>> = BTreeMap::new();
    let mut seniors_by_club: BTreeMap<Id, Vec<&Player>> = BTreeMap::new();
    for p in &world.players {
        let Some(c) = p.club_id else { continue };
        if Some(c) == user {
            continue;
        }
        all_by_club.entry(c).or_default().push(p);
        if p.squad == SquadRole::Senior {
            seniors_by_club.entry(c).or_default().push(p);
        }
    }

    // 2. Single-pass league games & recent 5-match form per club.
    let mut league_results: BTreeMap<Id, Vec<(Date, i32)>> = BTreeMap::new();
    for f in &career.season.fixtures {
        if f.kind != super::FixtureKind::League {
            continue;
        }
        let Some(r) = &f.result else { continue };
        let (hp, ap) = match r.home_goals.cmp(&r.away_goals) {
            std::cmp::Ordering::Greater => (3, 0),
            std::cmp::Ordering::Equal => (1, 1),
            std::cmp::Ordering::Less => (0, 3),
        };
        if Some(f.home) != user {
            league_results.entry(f.home).or_default().push((f.date, hp));
        }
        if Some(f.away) != user {
            league_results.entry(f.away).or_default().push((f.date, ap));
        }
    }
    let mut form_by_club: BTreeMap<Id, (u16, i32)> = BTreeMap::new();
    for (club, mut list) in league_results {
        list.sort_by_key(|x| x.0);
        let games = list.len() as u16;
        let pts: i32 = list.iter().rev().take(5).map(|x| x.1).sum();
        form_by_club.insert(club, (games, pts));
    }

    // 3. Single-pass table stakes (title race vs relegation fight) per league.
    let mut stakes_by_club: BTreeMap<Id, (bool, bool)> = BTreeMap::new();
    for &comp in career.season.leagues.keys() {
        let rows = career.table(comp);
        let n = rows.len();
        if n < 6 {
            continue;
        }
        let top_pts = rows[0].points;
        for (pos, row) in rows.iter().enumerate() {
            if row.played < 15 {
                continue;
            }
            let title = pos <= 1 && top_pts.saturating_sub(row.points) <= 4;
            let drop = pos >= n.saturating_sub(3);
            if title || drop {
                stakes_by_club.insert(row.club_id, (title, drop));
            }
        }
    }

    let roles = market::RoleIndex::new(world);
    let club_ids: Vec<Id> = world.clubs.iter().map(|c| c.id).filter(|&id| Some(id) != user).collect();
    let mut news_posted = 0usize;

    for club in club_ids {
        // Sync join dates for every player at this AI club.
        if let Some(all) = all_by_club.get(&club) {
            let here: BTreeSet<Id> = all.iter().map(|p| p.id).collect();
            let mut joined = career.dynamics.ai_clubs.get(&club).map(|a| a.joined.clone()).unwrap_or_default();
            joined.retain(|id, _| here.contains(id));
            let initializing = joined.is_empty();
            for p in all {
                if joined.contains_key(&p.id) {
                    continue;
                }
                let date = if initializing && p.loan.is_none() {
                    resolve_initial_join_date(world, career, p, club)
                } else {
                    today
                };
                joined.insert(p.id, date);
            }
            career.dynamics.ai_clubs.entry(club).or_default().joined = joined;
        }

        let Some(seniors) = seniors_by_club.get(&club) else { continue };
        if seniors.is_empty() {
            continue;
        }

        let order = hierarchy_for_squad(world, career, club, seniors, Some(&roles));
        let tiers: BTreeMap<Id, Tier> = order.iter().map(|(id, t, _)| (*id, *t)).collect();
        let players_map: BTreeMap<Id, &Player> = seniors.iter().map(|&p| (p.id, p)).collect();
        let mut groups = cliques_for_order(world, career, club, &order, &players_map);

        let leaders: Vec<i32> = order.iter().filter(|(_, t, _)| *t == Tier::TeamLeader).map(|(id, _, _)| i32::from(career.talk.mood(*id))).collect();
        let leaders_mood = (!leaders.is_empty()).then(|| leaders.iter().sum::<i32>() / leaders.len() as i32);
        let squad_mood = order.iter().map(|(id, _, _)| i32::from(career.talk.mood(*id))).sum::<i32>() / order.len() as i32;
        let (games, form) = form_by_club.get(&club).copied().unwrap_or((0, happy::FORM_PAR()));
        let (title_race, drop_battle) = stakes_by_club.get(&club).copied().unwrap_or((false, false));

        let food = super::canteen::morale(world, career, club);

        // Compute target moods first against the pre-drift snapshot, then apply weekly drift.
        let mut next_moods: Vec<(Id, i8)> = Vec::with_capacity(seniors.len());
        for &p in seniors {
            let id = p.id;
            let ranked = roles.role(world, club, p);
            let role = p.contract.as_ref().and_then(|c| c.terms.status).map_or(ranked, |promised| promised.min(ranked));
            let ambition = f64::from(p.hidden.personality.ambition);
            let mut target = food;

            // Playing time & results.
            if games >= 3 {
                let apps = career.players.get(&id).map(|s| s.apps).unwrap_or(0);
                let share = f64::from(apps) / f64::from(games);
                target += ((share - expected_share(role)) * 100.0 * (happy::MINUTES_BASE() + ambition / happy::MINUTES_AMBITION())).round() as i32;
                target += (form - happy::FORM_PAR()) * happy::FORM_POINT();
            }

            // Table stakes.
            if title_race {
                target += 2;
            } else if drop_battle && ambition >= 55.0 {
                target -= 4;
            }

            // Jadedness / workload (linked with Phase 1 AI fatigue).
            if let Some(st) = career.players.get(&id) {
                if st.jaded >= 0.72 {
                    target -= 6;
                } else if st.jaded >= 0.65 {
                    target -= 3;
                }
            }

            // Contract expiry anxiety.
            if let Some(con) = &p.contract {
                if p.loan.is_none() {
                    let months = today.days_until(con.expires) / 30;
                    if months <= 6 {
                        target -= happy::CONTRACT_EXPIRING() + (ambition / happy::CONTRACT_AMBITION()) as i32;
                    } else if months <= 12 && ambition >= 70.0 {
                        target -= happy::CONTRACT_YEAR_LEFT();
                    }
                }
            }

            // Transfer interest & positional rival arrival.
            if career.market.head_turned.get(&id).is_some_and(|(_, _, until)| *until >= today) {
                target -= 10;
            }
            if career.market.rival_signed.get(&id).is_some_and(|(_, until)| *until >= today) {
                target -= 6;
            }

            // Dressing-room standing.
            let tier = tiers.get(&id).copied().unwrap_or(Tier::Other);
            match tier {
                Tier::TeamLeader => target += happy::LEADER_STATUS(),
                Tier::Other if role == Role::Star => target -= happy::STAR_NO_SAY(),
                _ => {}
            }

            // Clique pull.
            if let Some(c) = clique_of(&groups, id) {
                let mut sum = 0i32;
                let mut cnt = 0i32;
                for &m in &c.members {
                    if m != id {
                        sum += i32::from(career.talk.mood(m));
                        cnt += 1;
                    }
                }
                if cnt > 0 {
                    let avg = sum / cnt;
                    let lead = if c.leader == id { avg } else { i32::from(career.talk.mood(c.leader)) };
                    let group = (avg + lead) / 2;
                    target += (f64::from(group - squad_mood) * happy::CLIQUE_PULL()).round().clamp(-happy::CLIQUE_CAP(), happy::CLIQUE_CAP()) as i32;
                }
            }

            // Leaders' mood pull.
            if tier != Tier::TeamLeader {
                if let Some(l) = leaders_mood {
                    let v = (f64::from(l - squad_mood) * happy::LEADERS_PULL()).round().clamp(-happy::LEADERS_CAP(), happy::LEADERS_CAP()) as i32;
                    if v.abs() >= happy::LEADERS_MIN() {
                        target += v;
                    }
                }
            }

            let clamped = target.clamp(happy::TARGET_MIN(), happy::TARGET_MAX());
            let now = f64::from(career.talk.mood(id));
            let next = (now + (f64::from(clamped) - now) * happy::WEEKLY_DRIFT()).round().clamp(-100.0, 100.0) as i8;
            next_moods.push((id, next));
        }

        for (id, next) in next_moods {
            career.talk.moods.insert(id, next);
        }

        // Refresh clique moods and store cohesion + average happiness.
        for g in &mut groups {
            if !g.members.is_empty() {
                g.mood = (g.members.iter().map(|m| i32::from(career.talk.mood(*m))).sum::<i32>() / g.members.len() as i32) as i8;
            }
        }
        let ids: Vec<Id> = seniors.iter().map(|p| p.id).collect();
        let happiness = (ids.iter().map(|i| i32::from(career.talk.mood(*i))).sum::<i32>() / ids.len() as i32) as i8;
        let coh = cohesion_for_ids(career, club, &ids, &groups);
        let unhappy_leader = order
            .iter()
            .find(|(id, t, _)| *t == Tier::TeamLeader && career.talk.mood(*id) <= happy::UNSETTLING_LEADER())
            .map(|(id, _, _)| *id);

        let last_news = {
            let entry = career.dynamics.ai_clubs.entry(club).or_default();
            entry.cohesion = coh;
            entry.happiness = happiness;
            entry.last_unrest_news
        };

        // Severe dressing-room unrest puts pressure on the AI manager's board confidence.
        if happiness <= -25 || (coh <= 35 && unhappy_leader.is_some()) {
            if let Some(cs) = career.clubs.get_mut(&club) {
                cs.board_confidence = (cs.board_confidence - 1.5).max(5.0);
            }
            let can_report = last_news.is_none_or(|d| d.days_until(today) >= 90);
            if can_report && news_posted < 2 {
                if let Some(c) = world.club(club) {
                    let same_league = Some(c.competition_id) == user_comp;
                    if same_league || c.tier == 1 {
                        let cname = c.name.clone();
                        let body = if let Some(lid) = unhappy_leader {
                            format!(
                                "Reports from inside the {cname} dressing room point to growing unrest, with senior figure {} among the players understood to be deeply unhappy.",
                                player_name(world, lid)
                            )
                        } else {
                            format!("Morale in the {cname} dressing room has sunk sharply, increasing pressure on the coaching staff.")
                        };
                        super::news::statement(career, super::news::Category::Club, club, format!("Dressing-room unrest at {cname}"), body, if same_league { 3 } else { 2 });
                        career.dynamics.ai_clubs.entry(club).or_default().last_unrest_news = Some(today);
                        news_posted += 1;
                    }
                }
            }
        }
    }
}

/// A line for an NPC's own briefing (and the assistant): his standing and
/// his friends. Only for players at the career's club.
pub fn briefing(world: &World, career: &Career, player: Id) -> Option<String> {
    let p = world.player(player)?;
    if p.club_id != Some(career.club_id) || p.squad != SquadRole::Senior {
        return None;
    }
    let ctx = Context::new(world, career);
    let mut s = match ctx.tier(player) {
        Tier::TeamLeader => "one of the team leaders".to_string(),
        Tier::HighlyInfluential => "highly influential in the dressing room".to_string(),
        Tier::Influential => "influential in the dressing room".to_string(),
        Tier::Other => "not one of the senior voices in the dressing room".to_string(),
    };
    if let Some(c) = clique_of(&ctx.cliques, player) {
        let friends: Vec<String> = c.members.iter().filter(|m| **m != player).take(3).filter_map(|m| world.player(*m).map(|x| x.person.full_name())).collect();
        if !friends.is_empty() {
            s.push_str(&format!(", and close to {}", join_names(&friends)));
        }
    }
    Some(s)
}

fn join_names(v: &[String]) -> String {
    match v.len() {
        0 => String::new(),
        1 => v[0].clone(),
        n => format!("{} and {}", v[..n - 1].join(", "), v[n - 1]),
    }
}

// ------------------------------------------------------------------ view

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct PlayerView {
    pub id: Id,
    pub name: String,
    pub position: Position,
    pub age: u32,
    pub number: Option<u8>,
    pub tier: Tier,
    pub influence: i32,
    pub captain: bool,
    pub years_at_club: f32,
    pub happiness: i8,
    pub mood_word: String,
    /// Change since the last weekly snapshot.
    pub trend: i8,
    /// Where his happiness is heading.
    pub heading: i32,
    pub factors: Vec<Factor>,
    pub clique: Option<usize>,
    pub role: String,
    pub on_loan: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct PromiseView {
    pub id: u32,
    pub player: Id,
    pub name: String,
    pub text: String,
    pub made: Date,
    pub due: Option<Date>,
    pub status: talk::comms::CommitStatus,
    /// How it is going, for open promises.
    pub progress: Option<String>,
    pub tier: Tier,
    /// Others who will notice if it is broken.
    pub watchers: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct DynamicsView {
    pub available: bool,
    pub happiness: i8,
    pub mood_word: String,
    pub cohesion: u8,
    pub cohesion_word: String,
    pub captain: Option<Id>,
    pub players: Vec<PlayerView>,
    pub cliques: Vec<Clique>,
    /// Players in no group.
    pub fringe: Vec<Id>,
    pub promises: Vec<PromiseView>,
    /// Players who have asked for a word and not been answered.
    pub asking: Vec<(Id, String, String)>,
    #[serde(default)]
    pub mentoring: Vec<MentoringGroupView>,
    #[serde(default)]
    pub mentoring_delegated: bool,
    #[serde(default)]
    pub mentoring_staff: Option<String>,
    pub weeks: Vec<Week>,
    pub log: Vec<LogEntry>,
}

fn cohesion_word(c: u8) -> &'static str {
    match c {
        70.. => "Very tight",
        55..=69 => "Good",
        40..=54 => "Mixed",
        25..=39 => "Fractured",
        _ => "Divided",
    }
}

pub fn view(world: &World, career: &Career) -> DynamicsView {
    let available = career.seat.at_club() && career.seat.person.is_none();
    let ctx = Context::new(world, career);
    let h = hierarchy(world, career);
    let cap = captain(world, career);
    let mut players = Vec::new();
    for (id, tier, inf) in &h {
        let Some(p) = world.player(*id) else { continue };
        let factors = factors(world, career, &ctx, p);
        let heading = factors.iter().map(|f| f.value).sum::<i32>().clamp(-70, 50);
        let mood = career.talk.mood(*id);
        let before = career.dynamics.last_moods.get(id).copied().unwrap_or(mood);
        players.push(PlayerView {
            id: *id,
            name: p.person.full_name(),
            position: p.position,
            age: world.age(&p.person),
            number: p.contract.as_ref().and_then(|c| c.squad_number),
            tier: *tier,
            influence: *inf,
            captain: cap == Some(*id),
            years_at_club: tenure_years(career, *id) as f32,
            happiness: mood,
            mood_word: mood_word(mood).into(),
            trend: (i32::from(mood) - i32::from(before)).clamp(-100, 100) as i8,
            heading,
            factors,
            clique: clique_of(&ctx.cliques, *id).map(|c| c.id),
            role: role_word(market::role_at(world, career.club_id, p)).trim_start_matches("a ").to_string(),
            on_loan: p.loan.is_some(),
        });
    }
    let fringe: Vec<Id> = players.iter().filter(|p| p.clique.is_none()).map(|p| p.id).collect();
    let happiness = if players.is_empty() { 0 } else { (players.iter().map(|p| i32::from(p.happiness)).sum::<i32>() / players.len() as i32) as i8 };
    let coh = cohesion(world, career, &ctx.cliques);

    let mut promises = Vec::new();
    for c in career.talk.comms.commitments.iter().rev() {
        let Who::Player(pid) = c.who else { continue };
        if c.kind != talk::comms::CommitKind::Promise {
            continue;
        }
        if c.status != talk::comms::CommitStatus::Open && c.made.days_until(career.date) > 120 {
            continue;
        }
        let progress = (c.status == talk::comms::CommitStatus::Open).then(|| progress(career, pid, &c.text, c.due)).flatten();
        let watchers: Vec<String> = clique_of(&ctx.cliques, pid)
            .map(|g| g.members.iter().filter(|m| **m != pid).filter_map(|m| world.player(*m).map(|x| x.person.full_name())).collect())
            .unwrap_or_default();
        promises.push(PromiseView {
            id: c.id,
            player: pid,
            name: c.who_name.clone(),
            text: c.text.clone(),
            made: c.made,
            due: c.due,
            status: c.status,
            progress,
            tier: ctx.tier(pid),
            watchers,
        });
    }
    let asking: Vec<(Id, String, String)> = career
        .talk
        .comms
        .requests
        .iter()
        .filter(|r| r.answered.is_none())
        .filter_map(|r| match r.from {
            Who::Player(p) if world.player(p).is_some_and(|x| x.club_id == Some(career.club_id)) => Some((p, r.from_name.clone(), r.reason.clone())),
            _ => None,
        })
        .collect();
    let mut log = career.dynamics.log.clone();
    log.reverse();
    let mentoring: Vec<MentoringGroupView> = career
        .dynamics
        .mentoring
        .iter()
        .filter_map(|g| {
            let mentor = world.player(g.mentor_id)?;
            if mentor.club_id != Some(career.club_id) {
                return None;
            }
            let mentees: Vec<(Id, String, u32)> = g
                .mentee_ids
                .iter()
                .filter_map(|&mid| {
                    let m = world.player(mid)?;
                    (m.club_id == Some(career.club_id)).then(|| (mid, m.person.full_name(), world.age(&m.person)))
                })
                .collect();
            Some(MentoringGroupView {
                id: g.id,
                mentor_id: g.mentor_id,
                mentor_name: mentor.person.full_name(),
                mentees,
                started: g.started,
            })
        })
        .collect();
    let (mentoring_delegated, mentoring_staff) = super::duties::mentoring_delegate_info(world, career);
    DynamicsView {
        available,
        happiness,
        mood_word: mood_word(happiness).into(),
        cohesion: coh,
        cohesion_word: cohesion_word(coh).into(),
        captain: cap,
        players,
        cliques: ctx.cliques,
        fringe,
        promises,
        asking,
        mentoring,
        mentoring_delegated,
        mentoring_staff,
        weeks: career.dynamics.weeks.clone(),
        log,
    }
}

/// Creates or updates a dressing-room mentoring group (senior mentor + 1..3 younger mentees).
pub fn add_mentoring(world: &World, career: &mut Career, mentor_id: Id, mentee_ids: Vec<Id>) -> Result<String, String> {
    if !career.seat.at_club() || career.sacked {
        return Err("You must be managing a club.".into());
    }
    let mentor = world.player(mentor_id).ok_or("Mentor not found.")?;
    if mentor.club_id != Some(career.club_id) {
        return Err("Mentor must belong to your club.".into());
    }
    let mentees: Vec<Id> = mentee_ids
        .into_iter()
        .filter(|&id| id != mentor_id && world.player(id).is_some_and(|p| p.club_id == Some(career.club_id)))
        .take(3)
        .collect();
    if mentees.is_empty() {
        return Err("Pick at least one younger player from your squad to mentor.".into());
    }
    career.dynamics.mentoring.retain(|g| g.mentor_id != mentor_id);
    let next_id = career.dynamics.mentoring.iter().map(|g| g.id).max().unwrap_or(0) + 1;
    career.dynamics.mentoring.push(MentoringGroup {
        id: next_id,
        mentor_id,
        mentee_ids: mentees.clone(),
        started: career.date,
    });
    career.talk.shift_mood(mentor_id, 2);
    for &mid in &mentees {
        career.talk.shift_mood(mid, 2);
        crate::talk::life::resolve_arc(world, career, mid, crate::talk::life::ArcIntervention::Mentor);
    }
    let msg = format!("{} is now mentoring {} squadmate(s).", mentor.person.full_name(), mentees.len());
    log(career, msg.clone(), 1, Some(mentor_id));
    Ok(msg)
}

pub fn remove_mentoring(career: &mut Career, group_id: u32) -> Result<String, String> {
    let before = career.dynamics.mentoring.len();
    career.dynamics.mentoring.retain(|g| g.id != group_id);
    if career.dynamics.mentoring.len() == before {
        return Err("Mentoring group not found.".into());
    }
    Ok("Mentoring group disbanded.".into())
}

/// How an open promise is going.
pub(crate) fn progress(career: &Career, player: Id, text: &str, due: Option<Date>) -> Option<String> {
    if text.starts_with("More football") {
        let (apps_then, games_then) = career.talk.promises.get(&player).copied()?;
        let (games, _) = games_and_form(career);
        let apps = career.players.get(&player).map(|s| s.apps).unwrap_or(0);
        let gone = games.saturating_sub(games_then);
        let got = apps.saturating_sub(apps_then);
        return Some(format!("{got} appearances in {gone} of 4 league games; he needs at least 2."));
    }
    let due = due?;
    let days = career.date.days_until(due);
    if text.starts_with("A new contract") {
        return Some(format!("Open contract talks with him within {} days.", days.max(0)));
    }
    if text.starts_with("Not to sell") {
        return Some(format!("Keep him until {} ({} days).", talk::day_text(due), days.max(0)));
    }
    Some(format!("Due in {} days.", days.max(0)))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::career::{new_career, Seat};
    use crate::Pack;

    fn setup() -> (World, Career) {
        let pack = Pack::england();
        let mut world = crate::generate(&pack, 7);
        let club = world.competitions.iter().find(|c| c.tier == Some(1)).unwrap().club_ids[0];
        let career = new_career(&mut world, club, Seat::club(false, true)).unwrap();
        (world, career)
    }

    #[test]
    fn hierarchy_and_cliques_are_stable_and_sensible() {
        let (world, mut career) = setup();
        ensure(&world, &mut career);
        let h = hierarchy(&world, &career);
        assert!(h.len() >= 12);
        assert_eq!(h.iter().filter(|(_, t, _)| *t == Tier::TeamLeader).count(), 2);
        let cap = captain(&world, &career).unwrap();
        assert!(h.iter().any(|(id, t, _)| *id == cap && *t == Tier::TeamLeader), "the captain leads");
        let a = cliques(&world, &career);
        let b = cliques(&world, &career);
        assert_eq!(a, b, "deterministic");
        assert!(!a.is_empty());
        let mut seen = BTreeSet::new();
        for c in &a {
            assert!(c.members.len() >= 3 && c.members.len() <= 6);
            assert_eq!(c.members[0], c.leader);
            for m in &c.members {
                assert!(seen.insert(*m), "a player is in one group only");
            }
        }
    }

    #[test]
    fn join_dates_follow_the_squad() {
        let (mut world, mut career) = setup();
        ensure(&world, &mut career);
        let squad: Vec<Id> = world.squad(career.club_id).map(|p| p.id).collect();
        assert!(squad.iter().all(|p| career.dynamics.joined.contains_key(p)));
        // A player arrives: he joined today.
        let newcomer = world.players.iter().find(|p| p.club_id != Some(career.club_id) && p.club_id.is_some()).unwrap().id;
        world.players.iter_mut().find(|p| p.id == newcomer).unwrap().club_id = Some(career.club_id);
        ensure(&world, &mut career);
        assert_eq!(career.dynamics.joined[&newcomer], career.date);
        assert_eq!(tenure_years(&career, newcomer), 0.0);
    }

    #[test]
    fn a_broken_promise_spreads_through_the_group() {
        let (world, mut career) = setup();
        ensure(&world, &mut career);
        let groups = cliques(&world, &career);
        let g = groups.iter().find(|c| c.members.len() >= 3).unwrap().clone();
        let victim = g.members[1];
        let friend = g.members[2];
        let outsider = seniors(&world, &career).into_iter().find(|i| clique_of(&groups, *i).is_none());
        let before_friend = career.talk.mood(friend);
        let before_out = outsider.map(|o| career.talk.mood(o));
        promise_settled(&world, &mut career, victim, false, "More football");
        assert!(career.talk.mood(friend) < before_friend);
        if let (Some(o), Some(b)) = (outsider, before_out) {
            if hierarchy(&world, &career).iter().find(|(id, _, _)| *id == victim).unwrap().1 != Tier::TeamLeader {
                assert_eq!(career.talk.mood(o), b, "outsiders don't care unless he leads the room");
            }
        }
        assert!(career.dynamics.log.last().unwrap().text.contains("broke your promise"));
    }

    #[test]
    fn factors_explain_happiness_and_view_builds() {
        let (world, mut career) = setup();
        ensure(&world, &mut career);
        let p = world.squad(career.club_id).find(|p| p.squad == SquadRole::Senior).unwrap().id;
        career.market.listed.insert(p);
        let ctx = Context::new(&world, &career);
        let f = factors(&world, &career, &ctx, world.player(p).unwrap());
        assert!(f.iter().any(|x| x.key == "listed" && x.value < 0));
        let t = targets(&world, &career);
        assert!(t[&p] < 0);
        weekly(&world, &mut career);
        let v = view(&world, &career);
        assert!(v.available);
        assert_eq!(v.weeks.len(), 1);
        assert!(v.players.iter().any(|x| x.id == p && x.factors.iter().any(|f| f.key == "listed")));
        assert!(briefing(&world, &career, p).is_some());
    }

    #[test]
    fn initial_join_dates_follow_history_transfers_and_academy_years() {
        let (mut world, mut career) = setup();
        let club = career.club_id;
        let other = world.clubs.iter().find(|c| c.id != club).unwrap().id;
        let prev = career.season.year - 1;
        let today = career.date;

        // Mark world as a real-data pack with history so real-pack fallback rules apply.
        world.player_history.insert(999_999, Vec::new());

        let squad_ids: Vec<Id> = world.squad(club).filter(|p| p.loan.is_none()).map(|p| p.id).take(7).collect();
        assert!(squad_ids.len() >= 7);
        let [p_explicit, p_transfer, p_new_signing, p_veteran, p_jan_arrival, p_homegrown_loan, p_empty_uncovered] =
            [squad_ids[0], squad_ids[1], squad_ids[2], squad_ids[3], squad_ids[4], squad_ids[5], squad_ids[6]];

        // Clear any existing youth_club on these test players first for clean assertions.
        for &pid in &squad_ids {
            if let Some(p) = world.players.iter_mut().find(|p| p.id == pid) {
                p.record.youth_club = None;
                p.record.joined_club = None;
            }
        }

        // 1. Explicit joined_club overrides everything (and future date clamps to today).
        let explicit_date = Date::new(career.season.year - 4, 8, 10);
        world.players.iter_mut().find(|p| p.id == p_explicit).unwrap().record.joined_club = Some(explicit_date);

        // 2. Transfer history permanent arrival gives exact date.
        let transfer_date = Date::new(career.season.year - 3, 8, 14);
        career.market.history.push(market::News {
            date: transfer_date,
            player_id: p_transfer,
            player_name: "Transfer Signing".into(),
            from: Some(other),
            to: Some(club),
            kind: DealKind::Permanent,
            fee: 50_000_000,
            text: String::new(),
        });

        // 3. New summer arrival whose prev_year was at another club -> 0.0 yrs.
        career.player_history.insert(
            p_new_signing,
            vec![PastSeason { year: prev, club_id: other, ..Default::default() }],
        );

        // 4. Multi-season player with a mid-spell loan out -> bridges loan and counts 3 seasons.
        career.player_history.insert(
            p_veteran,
            vec![
                PastSeason { year: prev - 2, club_id: club, ..Default::default() },
                PastSeason { year: prev - 1, club_id: other, loan: true, ..Default::default() },
                PastSeason { year: prev, club_id: club, ..Default::default() },
            ],
        );

        // 5. Mid-season (January) arrival -> ~0.5 yrs, does not walk earlier.
        career.player_history.insert(
            p_jan_arrival,
            vec![
                PastSeason { year: prev - 1, club_id: other, ..Default::default() },
                PastSeason { year: prev, club_id: other, ..Default::default() },
                PastSeason { year: prev, club_id: club, ..Default::default() },
            ],
        );

        // 6. Continuous homegrown player who spent prev_year on loan -> includes academy years from age 16.
        {
            let p = world.players.iter_mut().find(|p| p.id == p_homegrown_loan).unwrap();
            p.record.youth_club = Some(club);
            p.person.birth_date = Date::new(career.season.year - 23, 2, 15);
        }
        career.player_history.insert(
            p_homegrown_loan,
            vec![PastSeason { year: prev, club_id: other, loan: true, ..Default::default() }],
        );

        // 7. Uncovered-league player with empty history -> small cap (<= 1.5 yrs).
        career.player_history.remove(&p_empty_uncovered);

        // Re-run initial derivation.
        career.dynamics.joined.clear();
        ensure(&world, &mut career);

        assert_eq!(career.dynamics.joined[&p_explicit], explicit_date);
        assert_eq!(career.dynamics.joined[&p_transfer], transfer_date);
        assert_eq!(career.dynamics.joined[&p_new_signing], today);
        assert_eq!(tenure_years(&career, p_new_signing), 0.0);
        assert_eq!(career.dynamics.joined[&p_veteran], Date::new(career.season.year - 3, 7, 1).min(today));
        assert_eq!(career.dynamics.joined[&p_jan_arrival], Date::new(career.season.year, 1, 15).min(today));
        assert!(tenure_years(&career, p_homegrown_loan) >= 6.5, "homegrown includes academy years since 16");
        assert!(tenure_years(&career, p_empty_uncovered) <= 1.55, "real-pack empty history uses small cap");
    }
}
