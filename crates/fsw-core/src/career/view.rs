//! Read-only views of a career for the UI.

use serde::Serialize;

use crate::date::Date;
use crate::model::{CompetitionKind, Id, Position, SquadRole, StaffRole, World};
use crate::tactics::{Slot, Tactic, FORMATIONS};

use super::{Career, Fixture, FixtureKind, Ledger, Message, PlayedMatch, Seat};

#[derive(Debug, Clone, Serialize)]
pub struct KitView {
    pub primary: String,
    pub secondary: String,
    pub pattern: crate::model::KitPattern,
    /// Seed for the procedural crest (fits a JavaScript number).
    pub crest: u32,
    pub code: String,
    #[serde(skip_serializing_if = "crate::model::KitDetails::is_usual")]
    pub details: crate::model::KitDetails,
}

impl KitView {
    /// A plain shirt in two colours, as national teams wear.
    pub fn plain(primary: String, secondary: String, crest: u32, code: String) -> KitView {
        KitView { primary, secondary, pattern: crate::model::KitPattern::Plain, crest, code, details: Default::default() }
    }
}

#[derive(Debug, Clone, Serialize)]
pub struct FixtureRow {
    pub id: u32,
    pub date: Date,
    pub competition_id: Id,
    pub competition: String,
    pub kind: FixtureKind,
    pub round_name: String,
    /// Matchweek (league) or round number.
    pub round: u16,
    pub home_id: Id,
    pub home: String,
    pub home_kit: KitView,
    pub away_id: Id,
    pub away: String,
    pub away_kit: KitView,
    pub neutral: bool,
    pub venue: String,
    pub home_goals: Option<u8>,
    pub away_goals: Option<u8>,
    pub penalties: Option<(u8, u8)>,
    pub extra_time: bool,
    pub attendance: Option<u32>,
    pub away_attendance: Option<u32>,
    /// 1 or 2 for the legs of a two-legged tie.
    pub leg: u8,
    /// Aggregate score after a second leg (home side's, away side's).
    pub aggregate: Option<(u16, u16)>,
    /// Kick-off time, "15:00".
    pub kickoff: String,
    /// False while the league has still to confirm the time (TV picks come
    /// about five weeks ahead).
    pub kickoff_set: bool,
}

#[derive(Debug, Clone, Serialize)]
pub struct CareerHeader {
    pub career_uid: String,
    pub date: Date,
    pub weekday: u8,
    pub season: i32,
    pub club_id: Id,
    pub club: String,
    pub short_name: String,
    pub kit: KitView,
    pub seat: Seat,
    pub competition_id: Id,
    pub competition: String,
    pub position: Option<u8>,
    pub played: u16,
    pub points: u16,
    pub expected_position: u8,
    pub board_confidence: f32,
    pub balance: i64,
    pub unread: usize,
    pub next_fixture: Option<FixtureRow>,
    pub match_today: bool,
    pub sacked: bool,
    pub window_open: bool,
    /// AI bids for the player's own players waiting for an answer.
    pub bids_waiting: usize,
    pub editor_used: bool,
    /// A press conference is waiting after the last match.
    pub press_due: bool,
    /// "Chief scout", "Owner and manager".
    pub seat_title: String,
    /// The person the player is, for a person seat.
    pub person_name: Option<String>,
    /// Offers waiting for the player's answer as a footballer or agent.
    pub decisions: usize,
    /// Unread news stories about the career's club.
    pub news_unread: usize,
    /// Kickfeed notifications not yet seen.
    #[serde(default)]
    pub kickfeed_unread: usize,
    /// Sponsorship offers waiting for the owner.
    pub sponsor_offers: usize,
    /// Staff proposals waiting for the player's approval.
    pub duty_proposals: usize,
    /// Decisions of every kind waiting in the inbox.
    pub inbox_decisions: usize,
    /// Budget requests to answer, or a running ultimatum.
    pub board_alerts: usize,
    /// Facility problems waiting for an answer.
    pub facility_alerts: usize,
    /// The sections the core describes itself (see `career::pages`).
    pub pages: Vec<super::pages::PageInfo>,
    /// A manager between jobs.
    pub out_of_work: bool,
    /// True when the player retired and is watching the world in Spectator Mode.
    #[serde(default)]
    pub retired_spectator: bool,
}

#[derive(Debug, Clone, Serialize)]
pub struct TableRowView {
    pub position: u8,
    pub club_id: Id,
    pub club: String,
    pub played: u16,
    pub won: u16,
    pub drawn: u16,
    pub lost: u16,
    pub goals_for: u16,
    pub goals_against: u16,
    pub goal_difference: i32,
    pub points: u16,
    pub form: String,
    /// "promotion", "playoff", "relegation" or "".
    pub zone: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct TableView {
    pub competition_id: Id,
    pub name: String,
    pub rows: Vec<TableRowView>,
}

#[derive(Debug, Clone, Serialize)]
pub struct CupRoundView {
    pub name: String,
    pub date: Date,
    pub fixtures: Vec<FixtureRow>,
}

#[derive(Debug, Clone, Serialize)]
pub struct GroupView {
    pub name: String,
    pub rows: Vec<TableRowView>,
}

#[derive(Debug, Clone, Serialize)]
pub struct CupView {
    pub competition_id: Id,
    /// Nation code and name of the cup's country.
    pub nation: String,
    pub nation_name: String,
    pub name: String,
    pub format: String,
    pub rounds: Vec<CupRoundView>,
    pub winner: Option<String>,
    pub winner_id: Option<Id>,
    pub user_alive: bool,
    /// A continental competition (groups, then knockouts).
    pub continental: bool,
    /// Continental group tables; zone "promotion" marks the two going through.
    pub groups: Vec<GroupView>,
    /// Where the final is played, when known.
    pub final_venue: Option<String>,
    /// European competitions: 1 Supereuro, 2 Premieuro, 3 Segundoeuro (0
    /// for national cups and the old format).
    #[serde(default)]
    pub level: u8,
    /// The league phase table; zone "champions" for 1st-8th (round of 16),
    /// "playoff" for 9th-24th, "relegation" for those out.
    pub league: Vec<TableRowView>,
    /// The four league phase pots, once drawn.
    pub pots: Vec<Vec<ClubRef>>,
    /// Where the player's club stands in this competition, in words.
    pub user_path: Option<String>,
    /// The association ranking behind the places (European competitions).
    pub ranking: Vec<NationCoefficient>,
    /// The UEFA-style five-season club coefficient leaderboard (European competitions).
    pub club_ranking: Vec<ClubCoefficient>,
}

#[derive(Debug, Clone, Serialize)]
pub struct ClubRef {
    pub id: Id,
    pub name: String,
    pub nation: String,
}

/// One association in the European ranking.
#[derive(Debug, Clone, Serialize)]
pub struct NationCoefficient {
    pub rank: u8,
    pub code: String,
    pub name: String,
    /// Five-season coefficient.
    pub coefficient: f32,
    /// Points of the last seasons played, oldest first.
    pub seasons: Vec<f32>,
    /// What the rank earns next season, in words.
    pub places: String,
}

/// One club in the European club coefficient ranking.
#[derive(Debug, Clone, Serialize)]
pub struct ClubCoefficient {
    pub rank: u16,
    pub club_id: Id,
    pub name: String,
    pub nation: String,
    pub coefficient: f32,
    pub seasons: Vec<f32>,
    pub floor_active: bool,
    pub pot: Option<u8>,
}

#[derive(Debug, Clone, Serialize)]
pub struct SquadRow {
    pub id: Id,
    pub name: String,
    pub number: Option<u8>,
    pub position: Position,
    pub other_positions: Vec<Position>,
    pub age: u32,
    pub ability: u8,
    pub potential_hint: String,
    pub condition: f32,
    /// Fresh, tiring or jaded.
    pub freshness: super::training::Freshness,
    pub injury_days: u16,
    pub suspended: u8,
    pub yellows: u8,
    pub apps: u16,
    pub goals: u16,
    pub assists: u16,
    pub average_rating: Option<f32>,
    pub wage: i64,
    pub contract_expires: Option<Date>,
    pub youth: bool,
    /// True when this youth player is assigned to train with the first team.
    pub with_first_team: bool,
    pub squad_role: SquadRole,
    pub value: i64,
    pub listed: bool,
    pub loan_listed: bool,
    /// Here on loan from this club.
    pub loan_from: Option<String>,
    /// Out on loan at this club.
    pub loaned_to: Option<String>,
    pub release_clause: Option<i64>,
    /// Signed a pre-contract elsewhere and leaves in the summer.
    pub leaving: bool,
    /// Formatted return date when the player is currently away on granted leave.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub on_leave_until: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
pub struct TacticView {
    pub tactic: Tactic,
    /// How well each squad player suits each role, 1 to 100.
    pub role_ratings: std::collections::BTreeMap<Id, std::collections::BTreeMap<crate::tactics::Role, u8>>,
    pub formations: Vec<String>,
    /// In-possession spot of each slot.
    pub slots: Vec<Slot>,
    /// Out-of-possession spot of each slot.
    pub oop_slots: Vec<Slot>,
    /// The line-up the next match would use (slot order), and bench.
    pub lineup: Vec<Option<Id>>,
    pub bench: Vec<Id>,
    pub editable: bool,
    /// Team familiarity with the shapes, 0 to 1.
    pub familiarity: f32,
    /// Each line-up player's familiarity with their in- and
    /// out-of-possession roles, 0 to 1, by slot.
    pub role_familiarity: Vec<Option<(f32, f32)>>,
    /// Names of the saved tactics.
    pub saved: Vec<String>,
    /// The next opponent's squad, for opposition instructions.
    pub opponent: Option<OpponentView>,
    /// Good and bad role pairings in the tactic.
    pub chemistry: Vec<crate::tactics::chemistry::Link>,
    /// Instructions line-up players will not follow.
    pub objections: Vec<super::will::Objection>,
    /// The squad fit check: who suits each slot's roles.
    pub fit: Vec<SlotFit>,
    /// Roles each squad player likes and dislikes.
    pub likes: std::collections::BTreeMap<Id, Vec<crate::tactics::Role>>,
    pub dislikes: std::collections::BTreeMap<Id, Vec<crate::tactics::Role>>,
    /// Familiarity by part of the tactic (shape, pressing, passing, set pieces), 0 to 100.
    pub areas: super::familiarity::FamiliarityView,
    /// The club's own roles and the legend roles, for the role picker.
    pub custom_roles: Vec<crate::tactics::CustomRole>,
    /// Tactical profiles for squad players (attributes, traits, foot, look, role stats)
    /// used by the FM-style Roles & Fit screen.
    pub player_profiles: std::collections::BTreeMap<Id, TacticalPlayerProfile>,
}

/// One player's season stats in a given role for the Roles & Fit view.
#[derive(Debug, Clone, Serialize)]
pub struct TacticalRoleStat {
    pub role: crate::tactics::Role,
    pub apps: u16,
    pub goals: u16,
    pub assists: u16,
    pub avg_rating: f32,
}

/// Attributes, traits, preferred foot, appearance and role stats for a squad player.
#[derive(Debug, Clone, Serialize)]
pub struct TacticalPlayerProfile {
    pub attributes: crate::model::Attributes,
    pub foot: crate::model::Foot,
    pub left_foot: u8,
    pub right_foot: u8,
    pub traits: Vec<String>,
    pub appearance: crate::model::Appearance,
    pub role_stats: Vec<TacticalRoleStat>,
}

/// One slot of the squad fit check.
#[derive(Debug, Clone, Serialize)]
pub struct SlotFit {
    pub slot: u8,
    pub role: crate::tactics::Role,
    pub oop_role: crate::tactics::Role,
    /// The player in the slot now.
    pub current: Option<FitCandidate>,
    /// The best fits in the squad, best first.
    pub best: Vec<FitCandidate>,
    /// A short warning when the slot is a weak spot.
    pub warning: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
pub struct FitCandidate {
    pub id: Id,
    pub name: String,
    pub position: Position,
    /// Average fit for the two roles, 1 to 100.
    pub fit: u8,
    /// How well he knows the roles, 0 to 1.
    pub familiarity: f32,
    pub likes: bool,
    pub dislikes: bool,
    pub available: bool,
}

#[derive(Debug, Clone, Serialize)]
pub struct OpponentView {
    pub club_id: Id,
    pub name: String,
    pub formation: String,
    pub players: Vec<OpponentPlayer>,
}

#[derive(Debug, Clone, Serialize)]
pub struct OpponentPlayer {
    pub id: Id,
    pub name: String,
    pub position: Position,
    pub ability: u8,
    pub foot: crate::model::Foot,
}

#[derive(Debug, Clone, Serialize)]
pub struct ManagerOption {
    pub id: Id,
    pub name: String,
    pub reputation: u8,
    pub formation: String,
    pub style: String,
    pub age: u32,
}

#[derive(Debug, Clone, Serialize)]
pub struct FinanceView {
    pub balance: i64,
    pub wage_budget_weekly: i64,
    pub transfer_budget: i64,
    pub player_wages_weekly: i64,
    pub staff_wages_weekly: i64,
    pub commercial_wages_weekly: i64,
    pub ticket_price: i64,
    pub normal_ticket_price: i64,
    pub stadium: String,
    pub capacity: u32,
    pub owner_name: String,
    pub owner_wealth: i64,
    pub season: Ledger,
    pub last_season: Option<Ledger>,
    pub manager: Option<ManagerOption>,
    /// Unattached managers, for an owner who does not manage.
    pub available_managers: Vec<ManagerOption>,
    pub board_confidence: f32,
    pub expected_position: u8,
}

#[derive(Debug, Clone, Serialize)]
pub struct HistoryView {
    pub year: i32,
    pub competition: String,
    pub position: u8,
    pub champions: Vec<(String, String)>,
    pub cup_winners: Vec<(String, String)>,
}

pub fn kit(world: &World, id: Id, away: bool) -> KitView {
    world
        .club(id)
        .map(|c| {
            let k = if away { &c.away_kit } else { &c.home_kit };
            KitView {
                primary: k.primary.clone(),
                secondary: k.secondary.clone(),
                pattern: k.pattern,
                crest: crate::model::crest_seed32(c.crest_seed),
                code: c.code.clone(),
                details: k.details.clone(),
            }
        })
        .unwrap_or_else(|| KitView::plain("#888".into(), "#fff".into(), 0, String::new()))
}

pub fn fixture_row(world: &World, f: &Fixture) -> FixtureRow {
    let name = |id: Id| world.club(id).map(|c| c.name.clone()).unwrap_or_default();
    let venue = if f.neutral {
        super::neutral_venue(world, f)
    } else {
        world.club(f.home).and_then(|c| world.stadium(c.stadium_id)).map(|s| s.name.clone()).unwrap_or_default()
    };
    FixtureRow {
        id: f.id,
        date: f.date,
        competition_id: f.competition_id,
        competition: world.competition(f.competition_id).map(|c| c.short_name.clone()).unwrap_or_else(|| f.round_name.clone()),
        kind: f.kind,
        round_name: f.round_name.clone(),
        round: f.round,
        home_id: f.home,
        home: name(f.home),
        home_kit: kit(world, f.home, false),
        away_id: f.away,
        away: name(f.away),
        away_kit: kit(world, f.away, true),
        neutral: f.neutral,
        venue,
        home_goals: f.result.as_ref().map(|r| r.home_goals),
        away_goals: f.result.as_ref().map(|r| r.away_goals),
        penalties: f.result.as_ref().and_then(|r| r.penalties),
        extra_time: f.result.as_ref().map(|r| r.extra_time).unwrap_or(false),
        attendance: f.result.as_ref().map(|r| r.attendance),
        away_attendance: f.result.as_ref().map(|r| r.away_attendance),
        leg: f.leg,
        aggregate: None,
        kickoff: super::tv::clock(f.ko()),
        kickoff_set: f.kickoff > 0 || f.result.is_some(),
    }
}

/// A fixture row with the aggregate of a two-legged tie filled in.
pub fn fixture_row_in(world: &World, career: &Career, f: &Fixture) -> FixtureRow {
    let mut row = fixture_row(world, f);
    row.aggregate = f.aggregate(&career.season.fixtures);
    row
}

pub fn header(world: &World, career: &Career) -> CareerHeader {
    let club = world.club(career.club_id).expect("career club");
    let table = career.table(club.competition_id);
    let pos = table.iter().position(|r| r.club_id == club.id);
    let row = pos.map(|p| &table[p]);
    let cs = &career.clubs[&club.id];
    let next = career.next_fixture();
    CareerHeader {
        career_uid: format!("{:016x}", if career.career_uid != 0 { career.career_uid } else { career.seed }),
        date: career.date,
        weekday: career.date.weekday(),
        season: career.season.year,
        club_id: club.id,
        club: club.name.clone(),
        short_name: club.short_name.clone(),
        kit: kit(world, club.id, false),
        seat: career.seat,
        competition_id: club.competition_id,
        competition: world.competition(club.competition_id).map(|c| c.name.clone()).unwrap_or_default(),
        position: pos.map(|p| p as u8 + 1),
        played: row.map(|r| r.played).unwrap_or(0),
        points: row.map(|r| r.points).unwrap_or(0),
        expected_position: cs.expected_position,
        board_confidence: cs.board_confidence,
        balance: club.finances.balance,
        unread: career.inbox.iter().filter(|m| !m.read).count(),
        match_today: next.map(|f| f.date == career.date).unwrap_or(false) && super::roles::follows_matches(career),
        next_fixture: next.map(|f| fixture_row(world, f)),
        sacked: career.sacked,
        window_open: super::market::window_closes_now(career).is_some(),
        bids_waiting: career.market.deals.iter().filter(|d| d.stage == super::market::Stage::AwaitingUser).count(),
        editor_used: career.editor_used,
        press_due: career.talk.press_due.is_some()
            && career.seat.manager
            && !super::duties::delegated(career, super::duties::Duty::PressConferences),
        seat_title: career.seat.title().to_string(),
        person_name: super::roles::me(career).map(|w| crate::talk::name(world, career, w)).or_else(|| career.profile.name()),
        decisions: super::roles::view::role_view(world, career).offers.len(),
        news_unread: super::news::unread_ours(career),
        kickfeed_unread: career.kickfeed.unread(),
        sponsor_offers: if career.seat.owner { career.commercial.offers.len() } else { 0 },
        duty_proposals: super::duties::waiting(career),
        inbox_decisions: super::inbox::waiting(world, career),
        board_alerts: super::board::alerts(career),
        facility_alerts: career.facilities.situations.len(),
        pages: super::pages::list(world, career),
        out_of_work: super::extra::jobs::out_of_work(career),
        retired_spectator: career.retired_spectator,
    }
}

pub fn club_fixtures(world: &World, career: &Career, club_id: Id) -> Vec<FixtureRow> {
    let mut v: Vec<&Fixture> = career.season.fixtures.iter().filter(|f| f.home == club_id || f.away == club_id).collect();
    v.sort_by_key(|f| (f.date, f.id));
    v.into_iter().map(|f| fixture_row(world, f)).collect()
}

/// Results and fixtures for one competition on and around a date.
pub fn competition_fixtures(world: &World, career: &Career, competition_id: Id) -> Vec<FixtureRow> {
    let mut v: Vec<&Fixture> = career.season.fixtures.iter().filter(|f| f.competition_id == competition_id).collect();
    v.sort_by_key(|f| (f.date, f.ko(), f.id));
    v.into_iter().map(|f| fixture_row_in(world, career, f)).collect()
}

pub fn table(world: &World, career: &Career, competition_id: Id) -> Option<TableView> {
    let comp = world.competition(competition_id)?;
    if comp.kind != CompetitionKind::League {
        return None;
    }
    let rows = career.table(competition_id);
    let n = rows.len() as u8;
    let auto = comp.auto_promotion;
    let rel = comp.relegation;
    let playoff = comp.playoff_places;
    let champions_only = comp.tier == Some(1);
    let out = rows
        .iter()
        .enumerate()
        .map(|(i, r)| {
            let pos = i as u8 + 1;
            let zone = if champions_only && pos == 1 {
                "champions"
            } else if pos <= auto {
                "promotion"
            } else if playoff.map(|(a, b)| pos >= a && pos <= b).unwrap_or(false) {
                "playoff"
            } else if pos > n.saturating_sub(rel) {
                "relegation"
            } else {
                ""
            };
            TableRowView {
                position: pos,
                club_id: r.club_id,
                club: world.club(r.club_id).map(|c| c.name.clone()).unwrap_or_default(),
                played: r.played,
                won: r.won,
                drawn: r.drawn,
                lost: r.lost,
                goals_for: r.goals_for,
                goals_against: r.goals_against,
                goal_difference: i32::from(r.goals_for) - i32::from(r.goals_against),
                points: r.points,
                form: r.form.iter().collect(),
                zone: zone.into(),
            }
        })
        .collect();
    Some(TableView { competition_id, name: comp.name.clone(), rows: out })
}

/// Every cup, those of the player's own nation first.
pub fn cups(world: &World, career: &Career) -> Vec<CupView> {
    cups_for(world, career, None)
}

/// Every cup, but with rounds, fixtures and groups filled in only for the
/// cups of one nation (by its display name; None: the first listed, the
/// player's own). The others come as names only, so the screen gets what it
/// shows and loads another nation's cups when it is picked.
pub fn cups_for(world: &World, career: &Career, nation: Option<&str>) -> Vec<CupView> {
    let mut out = Vec::new();
    let own = world.club_nation(career.club_id).to_string();
    let mut comps: Vec<&crate::model::Competition> = world.competitions.iter().filter(|c| c.kind == CompetitionKind::Cup).collect();
    // Own nation, then the continental competitions, then the rest.
    comps.sort_by_key(|c| (c.nation != own, c.nation != crate::model::CONTINENTAL));
    let shown = nation.map(str::to_string).or_else(|| comps.first().map(|c| world.nation_name(&c.nation)));
    for comp in comps {
        if shown.as_deref().is_some_and(|n| n != world.nation_name(&comp.nation)) {
            let state = career.season.cups.iter().find(|c| c.competition_id == comp.id);
            let cont = career.season.continental.iter().find(|c| c.competition_id == comp.id);
            out.push(CupView {
                competition_id: comp.id,
                nation: comp.nation.clone(),
                nation_name: world.nation_name(&comp.nation),
                name: comp.name.clone(),
                format: String::new(),
                rounds: Vec::new(),
                winner: state.and_then(|s| s.winner).or(cont.and_then(|s| s.winner)).and_then(|id| world.club(id)).map(|c| c.name.clone()),
                winner_id: None,
                user_alive: false,
                continental: comp.is_continental(),
                groups: Vec::new(),
                final_venue: None,
                level: if super::continents::european(comp) { comp.level } else { 0 },
                league: Vec::new(),
                pots: Vec::new(),
                user_path: None,
                ranking: Vec::new(),
                club_ranking: Vec::new(),
            });
            continue;
        }
        let fixtures: Vec<&Fixture> = career.season.fixtures.iter().filter(|f| f.competition_id == comp.id).collect();
        let mut rounds: Vec<CupRoundView> = Vec::new();
        let mut round_nos: Vec<u16> = fixtures.iter().map(|f| f.round).collect();
        round_nos.sort_unstable();
        round_nos.dedup();
        for r in round_nos {
            let mut fs: Vec<&&Fixture> = fixtures.iter().filter(|f| f.round == r).collect();
            fs.sort_by_key(|f| f.id);
            let first = fs[0];
            // Continental group matchdays cover every group.
            let euro = career.season.euro.iter().any(|c| c.competition_id == comp.id);
            let name = if euro {
                // Paths share a round: name it by the stage and leg alone.
                first.round_name.replace(" (Champions Path)", "").replace(" (League Path)", "")
            } else if comp.is_continental() && r <= super::continental::GROUP_ROUNDS {
                format!("Group matchday {r}")
            } else {
                first.round_name.clone()
            };
            rounds.push(CupRoundView { name, date: first.date, fixtures: fs.iter().map(|f| fixture_row_in(world, career, f)).collect() });
        }
        let cont = career.season.continental.iter().find(|c| c.competition_id == comp.id);
        if let Some(st) = cont {
            for r in st.rounds.iter().filter(|r| !r.drawn) {
                for (i, d) in r.dates.iter().enumerate() {
                    let name = match (r.dates.len(), i) {
                        (2, 0) => format!("{}, first leg", r.name),
                        (2, _) => format!("{}, second leg", r.name),
                        _ => r.name.clone(),
                    };
                    rounds.push(CupRoundView { name, date: *d, fixtures: Vec::new() });
                }
            }
        }
        let eu = career.season.euro.iter().find(|c| c.competition_id == comp.id);
        if let Some(cup) = eu {
            // Rounds still to come, so the whole schedule is visible.
            let mut seen: Vec<super::euro::Stage> = Vec::new();
            for r in cup.qualifying.iter().filter(|r| !r.drawn) {
                if seen.contains(&r.stage) || cup.qualifying.iter().any(|x| x.stage == r.stage && x.drawn) {
                    continue;
                }
                seen.push(r.stage);
                rounds.push(CupRoundView { name: format!("{}, first leg", round_label(r)), date: r.dates[0], fixtures: Vec::new() });
                rounds.push(CupRoundView { name: format!("{}, second leg", round_label(r)), date: r.dates[1], fixtures: Vec::new() });
            }
            if !cup.league_drawn {
                for (i, d) in cup.league_dates.iter().enumerate() {
                    let what = if cup.european() { "League phase" } else { "Matches" };
                    rounds.push(CupRoundView { name: format!("{what}, matchday {}", i + 1), date: *d, fixtures: Vec::new() });
                }
            }
            for r in cup.knockout.iter().filter(|r| !r.drawn) {
                if r.two_legged() {
                    rounds.push(CupRoundView { name: format!("{}, first leg", round_label(r)), date: r.dates[0], fixtures: Vec::new() });
                    rounds.push(CupRoundView { name: format!("{}, second leg", round_label(r)), date: r.dates[1], fixtures: Vec::new() });
                } else {
                    rounds.push(CupRoundView { name: round_label(r), date: r.dates[0], fixtures: Vec::new() });
                }
            }
            rounds.sort_by_key(|r| r.date);
        }
        let state = career.season.cups.iter().find(|c| c.competition_id == comp.id);
        // Rounds still to be drawn, so the whole schedule is visible.
        if let Some(st) = state {
            let last = st.rounds.len().saturating_sub(1);
            for (ri, r) in st.rounds.iter().enumerate().filter(|(_, r)| !r.drawn) {
                let name = if ri == last { "Final".to_string() } else { format!("Round {}", ri + 1) };
                rounds.push(CupRoundView { name, date: r.date, fixtures: Vec::new() });
            }
        }
        let winner = state.and_then(|s| s.winner).or(cont.and_then(|s| s.winner)).or(eu.and_then(|s| s.winner)).or_else(|| {
            // The Shield is a single fixture.
            comp.is_super_cup().then(|| fixtures.first().and_then(|f| f.result.as_ref().map(|r| if r.winner() == Some(1) { f.away } else { f.home }))).flatten()
        });
        let user = career.club_id;
        let user_alive = match state {
            Some(s) => {
                s.winner.is_none()
                    && (s.alive.contains(&user)
                        || fixtures.iter().any(|f| f.result.is_none() && (f.home == user || f.away == user))
                        || s.rounds.iter().any(|r| !r.drawn && r.entrants.contains(&user)))
            }
            None => match (cont, eu) {
                (Some(st), _) => super::continental::still_in(career, st, user),
                (_, Some(cup)) => super::euro::still_in(career, cup, user),
                _ => fixtures.iter().any(|f| f.result.is_none() && (f.home == user || f.away == user)),
            },
        };
        let groups: Vec<GroupView> = cont
            .map(|st| {
                (0..st.groups.len())
                    .map(|g| {
                        let table = super::continental::group_table(career, st, g);
                        let rows = table
                            .iter()
                            .enumerate()
                            .map(|(i, r)| TableRowView {
                                position: i as u8 + 1,
                                club_id: r.club_id,
                                club: world.club(r.club_id).map(|c| c.name.clone()).unwrap_or_default(),
                                played: r.played,
                                won: r.won,
                                drawn: r.drawn,
                                lost: r.lost,
                                goals_for: r.goals_for,
                                goals_against: r.goals_against,
                                goal_difference: i32::from(r.goals_for) - i32::from(r.goals_against),
                                points: r.points,
                                form: r.form.iter().collect(),
                                zone: if i < 2 { "promotion".into() } else { String::new() },
                            })
                            .collect();
                        GroupView { name: format!("Group {}", ["A", "B", "C", "D"].get(g).copied().unwrap_or("?")), rows }
                    })
                    .collect()
            })
            .or(eu.filter(|c| !c.european()).map(|c| abroad_groups(world, career, c)))
            .unwrap_or_default();
        let final_venue = cont.map(|st| world.national_stadium(&st.host)).or(eu.filter(|c| !c.host.is_empty()).map(|c| world.national_stadium(&c.host))).or_else(|| {
            if comp.is_continental_super() {
                fixtures.first().and_then(|f| f.venue.clone())
            } else {
                None
            }
        });
        out.push(CupView {
            competition_id: comp.id,
            nation: comp.nation.clone(),
            nation_name: world.nation_name(&comp.nation),
            name: comp.name.clone(),
            format: comp.format.clone(),
            rounds,
            winner: winner.and_then(|w| world.club(w).map(|c| c.name.clone())),
            winner_id: winner,
            user_alive,
            continental: comp.nation == crate::model::CONTINENTAL,
            groups,
            final_venue,
            level: if super::continents::european(comp) { comp.level } else { 0 },
            league: eu.filter(|c| c.european()).map(|c| euro_league_rows(world, career, c)).unwrap_or_default(),
            pots: eu
                .map(|c| {
                    c.pots
                        .iter()
                        .map(|p| p.iter().map(|&id| ClubRef { id, name: world.club(id).map(|x| x.name.clone()).unwrap_or_default(), nation: world.club_nation(id).to_string() }).collect())
                        .collect()
                })
                .unwrap_or_default(),
            user_path: eu.and_then(|c| euro_user_path(world, career, c)),
            ranking: if super::continents::european(comp) && comp.nation == crate::model::CONTINENTAL { euro_ranking(world) } else { Vec::new() },
            club_ranking: if super::continents::european(comp) && comp.nation == crate::model::CONTINENTAL { euro_club_ranking(world, career) } else { Vec::new() },
        });
    }
    out
}

/// A round's name without its qualifying path.
fn round_label(r: &super::euro::Round) -> String {
    if r.name.is_empty() {
        r.stage.name().to_string()
    } else {
        r.name.clone()
    }
}

/// The groups (or zone tables) of a cup outside Europe.
fn abroad_groups(world: &World, career: &Career, cup: &super::euro::EuroCup) -> Vec<GroupView> {
    (0..cup.groups.len())
        .map(|g| {
            let group = &cup.groups[g];
            let through = match group.clubs.len() {
                0..=4 => 2,
                16 => 8,
                _ => 4,
            };
            let rows = super::continents::group_table(career, cup, g)
                .iter()
                .enumerate()
                .map(|(i, r)| TableRowView {
                    position: i as u8 + 1,
                    club_id: r.club_id,
                    club: world.club(r.club_id).map(|c| c.name.clone()).unwrap_or_default(),
                    played: r.played,
                    won: r.won,
                    drawn: r.drawn,
                    lost: r.lost,
                    goals_for: r.goals_for,
                    goals_against: r.goals_against,
                    goal_difference: i32::from(r.goals_for) - i32::from(r.goals_against),
                    points: r.points,
                    form: r.form.iter().collect(),
                    zone: if i < through { "promotion".into() } else { String::new() },
                })
                .collect();
            let name = if group.zone.is_empty() || group.name.starts_with(&group.zone) { group.name.clone() } else { format!("{} ({})", group.name, group.zone) };
            GroupView { name, rows }
        })
        .collect()
}

/// Where the player's club stands in a cup outside Europe.
fn abroad_user_path(world: &World, career: &Career, cup: &super::euro::EuroCup) -> Option<String> {
    let user = career.club_id;
    if !cup.entrants.contains(&user) {
        return None;
    }
    let name = world.club(user).map(|c| c.name.clone()).unwrap_or_default();
    if cup.winner == Some(user) {
        return Some(format!("{name} won it."));
    }
    if let Some(r) = cup.knockout.iter().chain(&cup.qualifying).find(|r| r.losers.contains(&user)) {
        return Some(format!("{name} went out in the {}.", round_label(r).to_lowercase()));
    }
    if super::euro::still_in(career, cup, user) {
        return Some(match cup.groups.iter().find(|g| g.clubs.contains(&user)) {
            Some(g) => format!("{name} are still in it, from {}.", g.name),
            None => format!("{name} are still in it."),
        });
    }
    Some(match cup.groups.iter().find_map(|g| g.clubs.iter().position(|&c| c == user).map(|p| (g, p))) {
        Some((g, p)) => format!("{name} finished {} in {} and are out.", super::ordinal(p as u8 + 1), g.name),
        None => format!("{name} are out."),
    })
}

/// The league phase table with its zones.
fn euro_league_rows(world: &World, career: &Career, cup: &super::euro::EuroCup) -> Vec<TableRowView> {
    if !cup.league_drawn {
        return Vec::new();
    }
    super::euro::league_table(career, cup)
        .iter()
        .enumerate()
        .map(|(i, r)| TableRowView {
            position: i as u8 + 1,
            club_id: r.club_id,
            club: world.club(r.club_id).map(|c| c.name.clone()).unwrap_or_default(),
            played: r.played,
            won: r.won,
            drawn: r.drawn,
            lost: r.lost,
            goals_for: r.goals_for,
            goals_against: r.goals_against,
            goal_difference: i32::from(r.goals_for) - i32::from(r.goals_against),
            points: r.points,
            form: r.form.iter().collect(),
            zone: match i {
                0..=7 => "champions".into(),
                8..=23 => "playoff".into(),
                _ => "relegation".into(),
            },
        })
        .collect()
}

/// Where the player's club stands in a European competition.
fn euro_user_path(world: &World, career: &Career, cup: &super::euro::EuroCup) -> Option<String> {
    if !cup.european() {
        return abroad_user_path(world, career, cup);
    }
    let user = career.club_id;
    if !cup.entrants.contains(&user) {
        return None;
    }
    let name = world.club(user).map(|c| c.name.clone()).unwrap_or_default();
    if cup.winner == Some(user) {
        return Some(format!("{name} won it."));
    }
    if let Some(pos) = cup.league_position(user) {
        let out = cup.knockout.iter().find(|r| r.losers.contains(&user)).map(|r| format!(" Knocked out in the {}.", r.stage.name().to_lowercase())).unwrap_or_default();
        let next = match pos {
            1..=8 => "straight into the round of 16",
            9..=24 => "into the knockout play-offs",
            _ => "out",
        };
        return Some(format!("{name} finished {} in the league phase and went {next}.{out}", super::ordinal(pos as u8)));
    }
    if cup.league_clubs.contains(&user) {
        return Some(format!("{name} are in the league phase."));
    }
    for r in cup.qualifying.iter().rev() {
        if r.losers.contains(&user) {
            return Some(format!("{name} went out in the {}.", r.title().to_lowercase()));
        }
        if r.entrants.contains(&user) {
            return Some(format!("{name} are in the {}.", r.title().to_lowercase()));
        }
    }
    Some(format!("{name} dropped into the {} from the competition above.", world.competition(cup.competition_id).map(|c| c.name.clone()).unwrap_or_default()))
}

/// The association ranking with what each place is worth.
pub fn euro_ranking(world: &World) -> Vec<NationCoefficient> {
    super::euro::ranking(world)
        .iter()
        .enumerate()
        .map(|(i, code)| {
            let n = world.nations.iter().find(|n| &n.code == code);
            let hist: Vec<f32> = n.map(|n| n.record.profile.coefficient_history.iter().rev().take(5).rev().map(|h| h.1).collect()).unwrap_or_default();
            NationCoefficient {
                rank: i as u8 + 1,
                code: code.clone(),
                name: world.nation_name(code),
                coefficient: super::euro::nation_coefficient(world, code),
                seasons: hist,
                places: super::euro::places_text(i + 1),
            }
        })
        .collect()
}

/// The UEFA-style five-season club coefficient leaderboard (top 80 clubs).
pub fn euro_club_ranking(world: &World, career: &Career) -> Vec<ClubCoefficient> {
    let ranked_nations = super::euro::ranking(world);
    let recent: Vec<i32> = career.euro_record.seasons.iter().rev().take(5).copied().collect();
    let mut rows: Vec<(Id, String, String, f32, Vec<f32>, bool)> = world
        .clubs
        .iter()
        .filter(|c| !world.is_reserve_club(c.id) && (ranked_nations.is_empty() || ranked_nations.contains(&c.nation)))
        .map(|c| {
            let total = super::euro::club_coefficient(world, career, c.id);
            let floor = super::euro::nation_coefficient(world, &c.nation) * 0.2;
            let pts_vec = career.euro_record.club_points.get(&c.id);
            let own: f32 = pts_vec.map(|v| v.iter().filter(|(y, _)| recent.contains(y)).map(|(_, p)| *p).sum()).unwrap_or(0.0);
            let missing = 5usize.saturating_sub(recent.len()) as f32;
            let base = (f32::from(c.reputation) - 45.0).max(0.0) * 1.6 * missing / 5.0;
            let floor_active = floor > own + base + 0.001;
            let seasons: Vec<f32> = pts_vec
                .map(|v| v.iter().filter(|(y, _)| recent.contains(y)).map(|(_, p)| *p).collect())
                .unwrap_or_default();
            (c.id, c.name.clone(), c.nation.clone(), total, seasons, floor_active)
        })
        .collect();
    rows.sort_by(|a, b| b.3.total_cmp(&a.3).then(a.0.cmp(&b.0)));
    rows.into_iter()
        .take(80)
        .enumerate()
        .map(|(i, (club_id, name, nation, coefficient, seasons, floor_active))| ClubCoefficient {
            rank: (i + 1) as u16,
            club_id,
            name,
            nation,
            coefficient,
            seasons,
            floor_active,
            pot: match i {
                0..=8 => Some(1),
                9..=17 => Some(2),
                18..=26 => Some(3),
                27..=35 => Some(4),
                _ => None,
            },
        })
        .collect()
}

fn potential_hint(ability: u8, potential: u8, age: u32, pos: crate::model::Position) -> String {
    let room = potential.saturating_sub(ability);
    let (peak_start, peak_end) = match pos {
        crate::model::Position::GK => (26, 33),
        crate::model::Position::CB => (25, 31),
        crate::model::Position::LW | crate::model::Position::RW => (23, 29),
        _ => (24, 30),
    };
    if age > peak_end && room <= 2 {
        "Past their peak".into()
    } else if age <= 23 && room >= 15 {
        "Could become much better".into()
    } else if age <= 24 && room >= 6 {
        "Still improving".into()
    } else if room <= 3 && age >= peak_start && age <= peak_end {
        "At their peak".into()
    } else if room == 0 && age < peak_start {
        "At their peak".into()
    } else {
        "Near their peak".into()
    }
}

pub fn squad(world: &World, career: &Career, club_id: Id) -> Vec<SquadRow> {
    let name = |id: Id| world.club(id).map(|c| c.name.clone());
    let mut rows: Vec<SquadRow> = world
        .players
        .iter()
        .filter(|p| p.club_id == Some(club_id) || p.loan.as_ref().map(|l| l.parent_id == club_id).unwrap_or(false))
        .map(|p| {
            let s = career.players.get(&p.id).cloned().unwrap_or_default();
            let age = world.age(&p.person);
            SquadRow {
                id: p.id,
                name: p.person.full_name(),
                number: p.contract.as_ref().and_then(|c| c.squad_number),
                position: p.position,
                other_positions: p.other_positions.clone(),
                age,
                ability: p.ability,
                potential_hint: potential_hint(p.ability, p.hidden.potential, age, p.position),
                condition: s.condition,
                freshness: super::training::Freshness::of(super::training::player_jaded(career, p.id)),
                injury_days: s.injury_days,
                suspended: s.any_bans_left(),
                yellows: s.yellows,
                apps: s.apps,
                goals: s.goals,
                assists: s.assists,
                average_rating: (s.apps > 0).then(|| (s.rating_sum / f32::from(s.apps) * 10.0).round() / 10.0),
                wage: p.contract.as_ref().map(|c| c.wage_weekly).unwrap_or(0),
                contract_expires: p.contract.as_ref().map(|c| c.expires),
                youth: p.squad == SquadRole::Youth,
                with_first_team: p.club_id == Some(career.club_id)
                    && p.squad == SquadRole::Youth
                    && career.academy.with_first_team.contains(&p.id),
                squad_role: p.squad,
                value: p.value,
                listed: career.market.listed.contains(&p.id),
                loan_listed: career.market.loan_listed.contains(&p.id),
                loan_from: p.loan.as_ref().filter(|_| p.club_id == Some(club_id)).and_then(|l| name(l.parent_id)),
                loaned_to: p.loan.as_ref().filter(|l| l.parent_id == club_id).and_then(|_| p.club_id.and_then(name)),
                release_clause: p.contract.as_ref().and_then(|c| c.release_clause),
                leaving: super::market::has_pre_contract(career, p.id),
                on_leave_until: career
                    .talk
                    .comms
                    .leave
                    .get(&p.id)
                    .filter(|&&d| d > career.date)
                    .map(|&d| crate::talk::day_text(d)),
            }
        })
        .collect();
    rows.sort_by(|a, b| {
        a.loaned_to
            .is_some()
            .cmp(&b.loaned_to.is_some())
            .then(a.youth.cmp(&b.youth))
            .then(pos_order(a.position).cmp(&pos_order(b.position)))
            .then(b.ability.cmp(&a.ability))
    });
    rows
}

pub fn squad_for(world: &World, career: &Career, club_id: Id, team: Option<&str>) -> Vec<SquadRow> {
    let all = squad(world, career, club_id);
    match team {
        Some("reserve") => all
            .into_iter()
            .filter(|r| r.loaned_to.is_none() && (r.squad_role == SquadRole::Reserve || (club_id == career.club_id && career.extra.develop.u21_available.contains(&r.id))))
            .collect(),
        Some("youth") => all.into_iter().filter(|r| r.loaned_to.is_none() && r.squad_role == SquadRole::Youth).collect(),
        _ => all,
    }
}

fn pos_order(p: Position) -> u8 {
    Position::ALL.iter().position(|x| *x == p).unwrap_or(0) as u8
}

pub fn tactic(world: &World, career: &Career) -> TacticView {
    tactic_for(world, career, None)
}

pub fn tactic_for(world: &World, career: &Career, team: Option<&str>) -> TacticView {
    let club = career.club_id;
    let role_filter = match team {
        Some("reserve") => Some(SquadRole::Reserve),
        Some("youth") => Some(SquadRole::Youth),
        _ => None,
    };

    let (mut tactic, lineup, bench, squad_pool): (crate::tactics::Tactic, Vec<Option<Id>>, Vec<Id>, Vec<&crate::model::Player>) = match role_filter {
        None => {
            let tactic = super::sheets::club_tactic(world, career, club);
            let sheet = super::sheets::build_sheet(world, career, club, false);
            let slots = tactic.slots();
            let mut lineup: Vec<Option<Id>> = vec![None; slots.len()];
            let mut used = vec![false; sheet.slots.len()];
            for (i, slot) in slots.iter().enumerate() {
                if let Some(k) = (0..sheet.slots.len()).find(|&k| !used[k] && sheet.slots[k] == *slot) {
                    used[k] = true;
                    lineup[i] = Some(sheet.starters[k].id);
                }
            }
            let squad: Vec<&crate::model::Player> = world.squad(club).filter(|p| p.club_id == Some(club)).collect();
            (tactic, lineup, sheet.bench.iter().map(|p| p.id).collect(), squad)
        }
        Some(role) => {
            let stored = if role == SquadRole::Reserve {
                &career.extra.develop.u21_tactic
            } else {
                &career.extra.develop.u18_tactic
            };
            let mirror = if role == SquadRole::Reserve {
                career.extra.develop.u21_config.mirror_tactic
            } else {
                career.extra.develop.u18_config.mirror_tactic
            };
            let mut tactic = if let Some(t) = stored {
                t.clone()
            } else {
                let mut base = super::sheets::club_tactic(world, career, club);
                base.lineup.clear();
                base.bench.clear();
                base.auto_select = true;
                if !mirror {
                    let form = if role == SquadRole::Reserve {
                        &career.extra.develop.u21_config.formation
                    } else {
                        &career.extra.develop.u18_config.formation
                    };
                    if FORMATIONS.contains(&form.as_str()) {
                        base.formation = form.clone();
                    }
                }
                base
            };
            let mut pool: Vec<&crate::model::Player> = world
                .squad(club)
                .filter(|p| {
                    p.club_id == Some(club)
                        && (p.squad == role || (role == SquadRole::Reserve && career.extra.develop.u21_available.contains(&p.id)))
                })
                .collect();
            pool.sort_by(|a, b| b.ability.cmp(&a.ability).then(a.id.cmp(&b.id)));
            let slots = tactic.slots();
            let mut lineup: Vec<Option<Id>> = vec![None; slots.len()];
            let mut used: std::collections::BTreeSet<Id> = std::collections::BTreeSet::new();
            for (i, slot_pick) in tactic.lineup.iter().enumerate() {
                if i < lineup.len() {
                    if let Some(pid) = slot_pick {
                        if pool.iter().any(|p| p.id == *pid) && used.insert(*pid) {
                            lineup[i] = Some(*pid);
                        }
                    }
                }
            }
            for (i, slot) in slots.iter().enumerate() {
                if lineup[i].is_some() {
                    continue;
                }
                if let Some(p) = pool.iter().copied().filter(|p| !used.contains(&p.id)).max_by_key(|p| {
                    let fit: i32 = if p.position == slot.position {
                        300
                    } else if p.other_positions.contains(&slot.position) {
                        200
                    } else if (p.position == Position::GK) == (slot.position == Position::GK) {
                        50
                    } else {
                        -200
                    };
                    (fit + i32::from(p.ability), std::cmp::Reverse(p.id))
                }) {
                    used.insert(p.id);
                    lineup[i] = Some(p.id);
                }
            }
            let mut bench: Vec<Id> = Vec::new();
            for &pid in &tactic.bench {
                if bench.len() < 7 && pool.iter().any(|p| p.id == pid) && used.insert(pid) {
                    bench.push(pid);
                }
            }
            for p in &pool {
                if bench.len() >= 7 {
                    break;
                }
                if used.insert(p.id) {
                    bench.push(p.id);
                }
            }
            tactic.lineup = lineup.clone();
            tactic.bench = bench.clone();
            (tactic, lineup, bench, pool)
        }
    };

    let slots = tactic.slots();
    tactic.plans = tactic.slot_plans();
    let oop_slots = tactic.oop_slots();
    let effective_plans = tactic.effective_plans(&lineup);
    let role_ratings =
        squad_pool.iter().map(|p| (p.id, crate::tactics::Role::ALL.iter().map(|&r| (r, crate::tactics::roles::role_rating(p, r))).collect())).collect();
    let t = &career.training;
    let familiarity = super::training::team_familiarity(t, &tactic.formation, tactic.oop_formation.as_deref());
    let role_familiarity = lineup
        .iter()
        .enumerate()
        .map(|(k, id)| {
            let p = world.player((*id)?)?;
            let plan = effective_plans.get(k)?;
            let f = |r| super::training::role_familiarity(t, p.id, p.position, r);
            Some((f(plan.role), f(plan.oop(oop_slots[k].position))))
        })
        .collect();
    let opponent = career.next_fixture().map(|f| if f.home == club { f.away } else { f.home }).and_then(|opp| {
        let c = world.club(opp)?;
        let mut players: Vec<OpponentPlayer> = world
            .squad(opp)
            .filter(|p| role_filter.map(|r| p.squad == r).unwrap_or(true))
            .map(|p| OpponentPlayer {
                id: p.id,
                name: p.person.full_name(),
                position: p.position,
                ability: super::market::known_ability(world, career, p).0,
                foot: p.foot,
            })
            .collect();
        players.sort_by_key(|p| (p.position as u8, std::cmp::Reverse(p.ability)));
        Some(OpponentView { club_id: opp, name: c.name.clone(), formation: super::sheets::club_tactic(world, career, opp).formation, players })
    });
    let chemistry = crate::tactics::chemistry::links(&slots, &oop_slots, &effective_plans);
    let objections = super::will::objections(world, career, club, &slots, &effective_plans, &tactic.instructions, &tactic.takers, &lineup);
    let likes = squad_pool.iter().map(|p| (p.id, p.record.preferred_roles.clone())).collect();
    let dislikes = squad_pool.iter().map(|p| (p.id, crate::tactics::roles::dislikes(p))).collect();
    let fit = squad_fit(world, career, &slots, &oop_slots, &effective_plans, &lineup, &squad_pool);
    let player_profiles = squad_pool
        .iter()
        .map(|p| {
            let role_stats = career
                .extra
                .tactics_plus
                .stats
                .players
                .get(&p.id)
                .map(|pr| {
                    let mut rows: Vec<TacticalRoleStat> = pr
                        .roles
                        .iter()
                        .filter(|(_, l)| l.apps > 0)
                        .map(|(role, l)| TacticalRoleStat {
                            role: *role,
                            apps: l.apps,
                            goals: l.goals,
                            assists: l.assists,
                            avg_rating: (l.rating() * 100.0).round() / 100.0,
                        })
                        .collect();
                    rows.sort_by(|a, b| b.apps.cmp(&a.apps));
                    rows
                })
                .unwrap_or_default();
            (
                p.id,
                TacticalPlayerProfile {
                    attributes: p.attributes.clone(),
                    foot: p.foot,
                    left_foot: p.left_foot,
                    right_foot: p.right_foot,
                    traits: p.traits.iter().map(|tr| tr.label().to_string()).collect(),
                    appearance: p.appearance.clone(),
                    role_stats,
                },
            )
        })
        .collect();
    TacticView {
        chemistry,
        objections,
        fit,
        likes,
        dislikes,
        saved: career.clubs[&club].saved_tactics.iter().map(|s| s.name.clone()).collect(),
        tactic,
        role_ratings,
        formations: FORMATIONS.iter().map(|s| s.to_string()).collect(),
        slots,
        oop_slots,
        lineup,
        bench,
        editable: career.seat.manager,
        familiarity,
        role_familiarity,
        opponent,
        areas: super::familiarity::view(career),
        custom_roles: super::extra::tactics_plus::library::roles(career),
        player_profiles,
    }
}

/// The squad fit check: for each slot, how well the player there suits its
/// roles and who in the squad would suit them best.
fn squad_fit(
    _world: &World,
    career: &Career,
    slots: &[Slot],
    oop: &[Slot],
    plans: &[crate::tactics::SlotPlan],
    lineup: &[Option<Id>],
    squad: &[&crate::model::Player],
) -> Vec<SlotFit> {
    use crate::tactics::roles::{dislikes, role_rating};
    let t = &career.training;
    let mut out = Vec::new();
    for (k, slot) in slots.iter().enumerate() {
        let Some(plan) = plans.get(k) else { continue };
        let oop_role = plan.oop(oop.get(k).unwrap_or(slot).position);
        let keeper = slot.position == Position::GK;
        let candidate = |p: &crate::model::Player| {
            let fit = if keeper || oop_role == plan.role {
                role_rating(p, plan.role)
            } else {
                ((u16::from(role_rating(p, plan.role)) + u16::from(role_rating(p, oop_role))) / 2) as u8
            };
            let fam = |r| super::training::role_familiarity(t, p.id, p.position, r);
            FitCandidate {
                id: p.id,
                name: p.person.full_name(),
                position: p.position,
                fit,
                familiarity: fam(plan.role).min(fam(oop_role)),
                likes: p.record.preferred_roles.contains(&plan.role),
                dislikes: {
                    let d = dislikes(p);
                    d.contains(&plan.role) || d.contains(&oop_role)
                },
                available: super::sheets::available_for_senior(career, p),
            }
        };
        let mut best: Vec<FitCandidate> = squad.iter().filter(|p| (p.position == Position::GK) == keeper).map(|p| candidate(p)).collect();
        best.sort_by(|a, b| b.fit.cmp(&a.fit).then(b.familiarity.total_cmp(&a.familiarity)));
        best.truncate(3);
        let current = lineup.get(k).copied().flatten().and_then(|id| squad.iter().find(|p| p.id == id)).map(|p| candidate(p));
        let top = best.first().map(|c| c.fit).unwrap_or(0);
        let warning = match &current {
            None => Some("Nobody is picked here.".to_string()),
            Some(c) if c.dislikes => Some(format!("{} dislikes this role.", c.name)),
            Some(c) if top < 50 => Some(format!("Nobody in the squad really suits this role; {} is the best you have.", c.name)),
            Some(c) if top >= c.fit + 8 => best.first().map(|b| format!("{} suits it better ({} against {}).", b.name, b.fit, c.fit)),
            Some(c) if c.familiarity < 0.6 => Some(format!("{} is still learning this role.", c.name)),
            _ => None,
        };
        out.push(SlotFit { slot: k as u8, role: plan.role, oop_role, current, best, warning });
    }
    out
}

fn manager_option(world: &World, s: &crate::model::Staff) -> ManagerOption {
    ManagerOption {
        id: s.id,
        name: s.person.full_name(),
        reputation: s.reputation,
        formation: s.preferred_formation.clone(),
        style: format!("{:?}", s.preferred_style),
        age: world.age(&s.person),
    }
}

pub fn finances(world: &World, career: &Career) -> FinanceView {
    let club = world.club(career.club_id).expect("career club");
    let cs = &career.clubs[&club.id];
    let stadium = world.stadium(club.stadium_id);
    let owner = world.owner(club.owner_id);
    let (player_wages, staff_wages) = super::market::weekly_wages(world, club.id);
    let manager = world.club_staff(club.id).find(|s| s.role == StaffRole::Manager).map(|s| manager_option(world, s));
    let mut available: Vec<ManagerOption> = if (career.seat.owner || career.seat.director) && !career.seat.manager {
        world.staff.iter().filter(|s| s.club_id.is_none() && s.role == StaffRole::Manager).map(|s| manager_option(world, s)).collect()
    } else {
        Vec::new()
    };
    available.sort_by_key(|m| std::cmp::Reverse(m.reputation));
    available.truncate(25);
    FinanceView {
        balance: club.finances.balance,
        wage_budget_weekly: club.finances.wage_budget_weekly,
        transfer_budget: club.finances.transfer_budget,
        player_wages_weekly: player_wages,
        staff_wages_weekly: staff_wages,
        commercial_wages_weekly: super::commercial::wages(career),
        ticket_price: cs.ticket_price,
        normal_ticket_price: super::economy::normal_ticket(world, club.id),
        stadium: stadium.map(|s| s.name.clone()).unwrap_or_default(),
        capacity: stadium.map(|s| s.capacity).unwrap_or(0),
        owner_name: owner.map(|o| o.person.full_name()).unwrap_or_default(),
        owner_wealth: owner.map(|o| o.wealth).unwrap_or(0),
        season: cs.ledger.clone(),
        last_season: career
            .history
            .last()
            .filter(|h| h.user_club == club.id || (h.user_club == 0 && career.extra.jobs.spells.len() <= 1))
            .map(|h| h.ledger.clone()),
        manager,
        available_managers: available,
        board_confidence: cs.board_confidence,
        expected_position: cs.expected_position,
    }
}

pub fn inbox(career: &Career) -> Vec<Message> {
    let mut v = career.inbox.clone();
    v.reverse();
    v
}

pub fn history(world: &World, career: &Career) -> Vec<HistoryView> {
    let name = |id: Id| world.club(id).map(|c| c.name.clone()).unwrap_or_default();
    let comp = |id: Id| world.competition(id).map(|c| c.name.clone()).unwrap_or_default();
    career
        .history
        .iter()
        .rev()
        .map(|h| HistoryView {
            year: h.year,
            competition: comp(h.user_competition),
            position: h.user_position,
            champions: h.champions.iter().map(|(c, w)| (comp(*c), name(*w))).collect(),
            cup_winners: h.cup_winners.iter().map(|(c, w)| (comp(*c), name(*w))).collect(),
        })
        .collect()
}

/// The last played match with everything the viewer needs.
pub fn last_match(career: &Career) -> Option<&PlayedMatch> {
    career.last_match.as_ref()
}

// ----- league statistics -------------------------------------------------------

#[derive(Debug, Clone, Serialize)]
pub struct LeaguePlayerLine {
    pub player_id: Id,
    pub name: String,
    pub club_id: Id,
    pub club: String,
    pub position: Position,
    pub age: u32,
    pub apps: u16,
    pub starts: u16,
    pub minutes: u32,
    pub goals: u16,
    pub assists: u16,
    pub average_rating: Option<f32>,
    pub yellow: u16,
    pub red: u16,
    pub clean_sheets: u16,
    pub best: u16,
    #[serde(default)]
    pub overall: u8,
}

#[derive(Debug, Clone, Serialize)]
pub struct TeamLine {
    pub club_id: Id,
    pub club: String,
    pub played: u16,
    pub goals_for: u16,
    pub goals_against: u16,
    pub clean_sheets: u16,
    pub failed_to_score: u16,
    pub yellow: u16,
    pub red: u16,
    pub biggest_win: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
pub struct LeagueStats {
    pub competition_id: Id,
    pub name: String,
    pub players: Vec<LeaguePlayerLine>,
    pub teams: Vec<TeamLine>,
    pub home: Vec<TableRowView>,
    pub away: Vec<TableRowView>,
    /// Table of the last six league matches only.
    pub form: Vec<TableRowView>,
}

fn table_rows(world: &World, rows: Vec<super::TableRow>) -> Vec<TableRowView> {
    rows.into_iter()
        .enumerate()
        .map(|(i, r)| TableRowView {
            position: i as u8 + 1,
            club_id: r.club_id,
            club: world.club(r.club_id).map(|c| c.name.clone()).unwrap_or_default(),
            played: r.played,
            won: r.won,
            drawn: r.drawn,
            lost: r.lost,
            goals_for: r.goals_for,
            goals_against: r.goals_against,
            goal_difference: i32::from(r.goals_for) - i32::from(r.goals_against),
            points: r.points,
            form: r.form.iter().collect(),
            zone: String::new(),
        })
        .collect()
}

/// Statistics for a league or cup this season: player numbers, team numbers
/// and (for leagues) home, away and form tables.
pub fn league_stats(world: &World, career: &Career, competition_id: Id) -> Option<LeagueStats> {
    let comp = world.competition(competition_id)?;
    let club_name = |id: Id| world.club(id).map(|c| c.name.clone()).unwrap_or_default();
    let empty = std::collections::BTreeMap::new();
    let lines = career.season.stats.get(&competition_id).unwrap_or(&empty);
    let mut players: Vec<LeaguePlayerLine> = lines
        .iter()
        .filter_map(|(&id, l)| {
            let p = world.player(id)?;
            Some(LeaguePlayerLine {
                player_id: id,
                name: p.person.full_name(),
                club_id: l.club_id,
                club: club_name(l.club_id),
                position: p.position,
                age: world.age(&p.person),
                apps: l.apps,
                starts: l.starts,
                minutes: l.minutes,
                goals: l.goals,
                assists: l.assists,
                average_rating: (l.apps > 0).then(|| (l.rating_sum / f32::from(l.apps) * 100.0).round() / 100.0),
                yellow: l.yellow,
                red: l.red,
                clean_sheets: l.clean_sheets,
                best: l.best,
                overall: p.ability,
            })
        })
        .collect();
    players.sort_by(|a, b| b.goals.cmp(&a.goals).then(b.assists.cmp(&a.assists)));

    let fixtures: Vec<&Fixture> = career.season.fixtures.iter().filter(|f| f.competition_id == competition_id && f.result.is_some()).collect();
    let clubs: Vec<Id> = career.season.leagues.get(&competition_id).cloned().unwrap_or_else(|| {
        let mut v: Vec<Id> = fixtures.iter().flat_map(|f| [f.home, f.away]).collect();
        v.sort_unstable();
        v.dedup();
        v
    });
    let mut teams: Vec<TeamLine> = clubs
        .iter()
        .map(|&c| TeamLine {
            club_id: c,
            club: club_name(c),
            played: 0,
            goals_for: 0,
            goals_against: 0,
            clean_sheets: 0,
            failed_to_score: 0,
            yellow: 0,
            red: 0,
            biggest_win: None,
        })
        .collect();
    let mut margins: std::collections::BTreeMap<Id, i32> = std::collections::BTreeMap::new();
    for f in &fixtures {
        let r = f.result.as_ref().unwrap();
        for (club, opp, gf, ga) in [(f.home, f.away, r.home_goals, r.away_goals), (f.away, f.home, r.away_goals, r.home_goals)] {
            let Some(t) = teams.iter_mut().find(|t| t.club_id == club) else { continue };
            t.played += 1;
            t.goals_for += u16::from(gf);
            t.goals_against += u16::from(ga);
            t.clean_sheets += u16::from(ga == 0);
            t.failed_to_score += u16::from(gf == 0);
            let m = i32::from(gf) - i32::from(ga);
            if m > 0 && m > *margins.get(&club).unwrap_or(&0) {
                margins.insert(club, m);
                t.biggest_win = Some(format!("{gf}-{ga} v {}", world.club(opp).map(|c| c.short_name.clone()).unwrap_or_default()));
            }
        }
    }
    for l in lines.values() {
        if let Some(t) = teams.iter_mut().find(|t| t.club_id == l.club_id) {
            t.yellow += l.yellow;
            t.red += l.red;
        }
    }
    teams.sort_by(|a, b| b.goals_for.cmp(&a.goals_for).then(a.goals_against.cmp(&b.goals_against)));

    let (home, away, form) = if comp.kind == CompetitionKind::League {
        let all: Vec<Fixture> = career.season.fixtures.clone();
        let side_only = |home_side: bool| -> Vec<Fixture> {
            // Count only one side of each match by blanking the other club.
            all.iter()
                .cloned()
                .map(|mut f| {
                    if home_side {
                        f.away = Id::MAX;
                    } else {
                        f.home = Id::MAX;
                    }
                    f
                })
                .collect()
        };
        let home = super::league_table(&side_only(true), competition_id, &clubs);
        let away = super::league_table(&side_only(false), competition_id, &clubs);
        // Form: each club's last six league results.
        let mut recent: Vec<Fixture> = Vec::new();
        for &c in &clubs {
            let mut mine: Vec<&Fixture> = all
                .iter()
                .filter(|f| f.competition_id == competition_id && f.kind == FixtureKind::League && f.result.is_some() && (f.home == c || f.away == c))
                .collect();
            mine.sort_by_key(|f| (f.date, f.id));
            for f in mine.iter().rev().take(6) {
                let mut f = (*f).clone();
                if f.home == c {
                    f.away = Id::MAX;
                } else {
                    f.home = Id::MAX;
                }
                recent.push(f);
            }
        }
        let form = super::league_table(&recent, competition_id, &clubs);
        (table_rows(world, home), table_rows(world, away), table_rows(world, form))
    } else {
        (Vec::new(), Vec::new(), Vec::new())
    };
    Some(LeagueStats { competition_id, name: comp.name.clone(), players, teams, home, away, form })
}

// ----- player profile ------------------------------------------------------------

#[derive(Debug, Clone, Serialize)]
pub struct CompetitionLine {
    pub competition_id: Id,
    pub competition: String,
    pub apps: u16,
    pub starts: u16,
    pub minutes: u32,
    pub goals: u16,
    pub assists: u16,
    pub average_rating: Option<f32>,
    pub yellow: u16,
    pub red: u16,
    pub clean_sheets: u16,
    pub best: u16,
}

#[derive(Debug, Clone, Serialize)]
pub struct HistoryLine {
    pub year: i32,
    pub club_id: Id,
    pub club: String,
    pub apps: u16,
    pub goals: u16,
    pub assists: u16,
    pub average_rating: Option<f32>,
    /// Ability and potential at the end of that season (known for your own players).
    pub ability: Option<u8>,
    pub potential: Option<u8>,
}

#[derive(Debug, Clone, Serialize)]
pub struct RoleFit {
    pub role: crate::tactics::Role,
    pub name: &'static str,
    pub rating: u8,
}

#[derive(Debug, Clone, Serialize)]
pub struct PlayerProfile {
    pub detail: crate::summary::PlayerDetail,
    /// The player plays for (or is loaned out by) the career club.
    pub own: bool,
    pub condition: f32,
    pub injury_days: u16,
    pub suspended: u8,
    pub season: Vec<CompetitionLine>,
    pub history: Vec<HistoryLine>,
    /// Suitability for every position, 1 to 100.
    pub positions: Vec<(Position, u8)>,
    /// The best roles, best first.
    pub roles: Vec<RoleFit>,
    pub strengths: Vec<&'static str>,
    pub weaknesses: Vec<&'static str>,
    /// Short descriptions of the player's character.
    pub personality: Vec<String>,
    pub potential_hint: String,
    pub listed: bool,
    pub loan_listed: bool,
    /// How well the club knows the player, 0 to 100.
    pub knowledge: u8,
    /// Attribute ranges by name while the club does not know the player
    /// well; `detail.player.attributes` then holds their middles, and the
    /// positions, roles and ability are estimates from them.
    pub attribute_ranges: Option<std::collections::BTreeMap<&'static str, (u8, u8)>>,
    pub ability_range: Option<(u8, u8)>,
    pub potential_range: Option<(u8, u8)>,
    /// Player traits with their labels.
    pub traits: Vec<(crate::model::PlayerTrait, &'static str)>,
    /// Hidden attributes and character are known (own player or scouted well).
    pub hidden_known: bool,
    /// Pending single-player scout report due date, if scouting is currently underway.
    pub scout_ready: Option<Date>,
    /// True once the club has a completed scout report/opinion on this player.
    pub has_scout_report: bool,
    /// True if this non-own player is on the user's recruitment shortlist.
    pub shortlisted: bool,
    /// Recent per-attribute training trend (-2..=+2) for FM-style progress arrows.
    pub training_deltas: std::collections::BTreeMap<&'static str, i8>,
    /// Youth international caps earned in U17/U19/Spring tournaments.
    pub youth_caps: u16,
    /// Career monthly + seasonal individual awards won.
    pub awards_won: u16,
    /// Today's chronological club + personal schedule (only surfaced in UI when the player enables the profile schedule option).
    pub day_schedule: Vec<crate::talk::life::NpcScheduleBlock>,
    /// Date that `day_schedule` applies to.
    pub schedule_date: Date,
}

/// Everything the player profile shows, from the career's point of view.
pub fn player_profile(world: &World, career: &Career, player_id: Id) -> Option<PlayerProfile> {
    let mut detail = crate::summary::player_detail(world, player_id)?;
    detail.background.extend(super::chronicle::player_facts(world, career, player_id));
    let real = world.player(player_id)?;
    let knowledge = super::recruit::knowledge(world, career, real);
    let ranges = super::recruit::attribute_ranges(world, career, real);
    let (ability_lo, ability_hi, potential_range) = super::recruit::estimate(world, career, real);
    let fogged = ranges.is_some();
    if fogged {
        // Show what the club's scouts can see, not the true numbers.
        detail.player.attributes = super::recruit::seen_attributes(world, career, real);
        detail.player.ability = ((u16::from(ability_lo) + u16::from(ability_hi)) / 2) as u8;
        detail.player.hidden.potential = potential_range.map(|(a, b)| ((u16::from(a) + u16::from(b)) / 2) as u8).unwrap_or(detail.player.ability);
    }
    let attribute_ranges = ranges.map(|r| crate::model::Attributes::NAMES.iter().copied().zip(r).collect::<std::collections::BTreeMap<_, _>>());
    let p = &detail.player;
    let own = p.club_id == Some(career.club_id) || p.loan.as_ref().map(|l| l.parent_id == career.club_id).unwrap_or(false);
    let state = career.players.get(&player_id).cloned().unwrap_or_default();
    let comp_name = |id: Id| world.competition(id).map(|c| c.name.clone()).unwrap_or_default();
    let season = career
        .season
        .stats
        .iter()
        .filter_map(|(&comp, lines)| {
            let l = lines.get(&player_id)?;
            Some(CompetitionLine {
                competition_id: comp,
                competition: comp_name(comp),
                apps: l.apps,
                starts: l.starts,
                minutes: l.minutes,
                goals: l.goals,
                assists: l.assists,
                average_rating: (l.apps > 0).then(|| (l.rating_sum / f32::from(l.apps) * 100.0).round() / 100.0),
                yellow: l.yellow,
                red: l.red,
                clean_sheets: l.clean_sheets,
                best: l.best,
            })
        })
        .collect();
    let own_now = own;
    let history = career
        .player_history
        .get(&player_id)
        .map(|v| {
            v.iter()
                .rev()
                .map(|h| HistoryLine {
                    year: h.year,
                    club_id: h.club_id,
                    club: world.club(h.club_id).map(|c| c.name.clone()).unwrap_or_default(),
                    apps: h.apps,
                    goals: h.goals,
                    assists: h.assists,
                    average_rating: h.average_rating,
                    ability: h.ability.filter(|_| own_now),
                    potential: h.potential.filter(|_| own_now),
                })
                .collect()
        })
        .unwrap_or_default();
    let positions = Position::ALL.iter().map(|&pos| (pos, crate::tactics::slot_rating(p, pos).clamp(1.0, 99.0) as u8)).collect();
    let mut roles: Vec<RoleFit> = crate::tactics::Role::ALL
        .iter()
        .filter(|r| r.fits(p.position) || p.other_positions.iter().any(|&o| r.fits(o)))
        .map(|&r| RoleFit { role: r, name: r.info().name, rating: crate::tactics::roles::role_rating(p, r) })
        .collect();
    roles.sort_by_key(|r| std::cmp::Reverse(r.rating));
    roles.truncate(6);

    // Strengths and weaknesses among the attributes that matter for the
    // player's best role.
    let key: Vec<&'static str> = roles.first().map(|r| r.role.info().key).unwrap_or_default();
    let values = p.attributes.values();
    let get = |n: &str| crate::model::Attributes::NAMES.iter().position(|x| *x == n).map(|i| values[i]).unwrap_or(0);
    let mut relevant: Vec<&'static str> = key.clone();
    for n in ["decisions", "composure", "first_touch", "passing", "pace", "stamina", "work_rate", "strength"] {
        if !relevant.contains(&n) && (p.position != Position::GK || !matches!(n, "pace")) {
            relevant.push(n);
        }
    }
    let mut sorted = relevant.clone();
    sorted.sort_by_key(|n| std::cmp::Reverse(get(n)));
    let strengths: Vec<&'static str> = sorted.iter().copied().filter(|n| get(n) >= 60).take(3).collect();
    let weaknesses: Vec<&'static str> = sorted.iter().rev().copied().filter(|n| get(n) < 50).take(3).collect();

    let h = &p.hidden;
    let mut personality = Vec::new();
    let pick = |v: u8, hi: &str, lo: &str| -> Option<String> {
        if v >= 70 {
            Some(hi.into())
        } else if v <= 30 {
            Some(lo.into())
        } else {
            None
        }
    };
    // Your own staff know the dressing room; others once scouted well enough.
    let hidden_known = own || knowledge >= super::recruit::POTENTIAL_SHOWS();
    if hidden_known {
        personality.extend(pick(h.personality.professionalism, "Model professional", "Casual about training"));
        personality.extend(pick(h.personality.ambition, "Driven to reach the top", "Content where they are"));
        personality.extend(pick(h.personality.temperament, "Keeps a cool head", "Hot-headed"));
        personality.extend(pick(h.personality.loyalty, "Loyal to the club", "Always has an eye on a move"));
        personality.extend(pick(h.consistency, "Reliable week to week", "Blows hot and cold"));
        personality.extend(pick(h.injury_proneness, "Picks up knocks easily", "Rarely injured"));
        personality.extend(pick(h.important_matches, "Rises to the big occasion", "Shrinks on the big occasion"));
        personality.extend(pick(h.personality.pressure, "Thrives under pressure", "Feels the pressure"));
        personality.extend(pick(h.personality.sportsmanship, "A model sportsman", "Will bend the rules"));
        personality.extend(pick(h.dirtiness, "Dirty player", "Plays it clean"));
        personality.extend(pick(h.personality.controversy, "Courts controversy", "Stays out of the headlines"));
        personality.extend(pick(h.personality.adaptability, "Settles anywhere", "Struggles to settle somewhere new"));
        personality.extend(pick(h.versatility, "Happy in any position", "Uncomfortable out of position"));
        if personality.is_empty() {
            personality.push("A balanced personality".into());
        }
    } else {
        personality.push("Scout the player to learn about their character".into());
    }
    let traits = p.traits.iter().map(|t| (*t, t.label())).collect();
    let potential_hint = if fogged && potential_range.is_none() {
        "Potential unknown until scouted".into()
    } else {
        potential_hint(p.ability, p.hidden.potential, detail.age, p.position)
    };
    if !hidden_known {
        // Character is not shown until scouted, so it is not sent either.
        let hd = &mut detail.player.hidden;
        hd.personality = crate::model::Personality::default();
        hd.important_matches = 0;
        hd.dirtiness = 0;
        hd.versatility = 0;
        hd.consistency = 0;
        hd.injury_proneness = 0;
    }
    let scout_ready = career
        .market
        .scouting
        .iter()
        .find(|r| r.player_id == player_id && r.ready > career.date)
        .map(|r| r.ready);
    let has_scout_report = !own
        && (career.scouting.opinions.iter().any(|o| o.player == player_id)
            || career.recruit.reports.iter().any(|r| r.player_id == player_id)
            || knowledge >= 100);
    let mut training_deltas = std::collections::BTreeMap::new();
    if own {
        if let Some(pt) = career.training.players.get(&player_id) {
            for (&attr_name, &prog) in crate::model::Attributes::NAMES.iter().zip(pt.progress.iter()) {
                let d: i8 = if prog >= 0.45 {
                    2
                } else if prog >= 0.12 {
                    1
                } else if prog <= -0.45 {
                    -2
                } else if prog <= -0.12 {
                    -1
                } else {
                    0
                };
                if d != 0 {
                    training_deltas.insert(attr_name, d);
                }
            }
        }
    }
    Some(PlayerProfile {
        traits,
        hidden_known,
        scout_ready,
        has_scout_report,
        shortlisted: !own && career.market.shortlist.contains(&player_id),
        training_deltas,
        youth_caps: career.extra.develop.youth_caps.get(&player_id).copied().unwrap_or(0),
        awards_won: super::extra::awards::player_awards_count(world, career, player_id),
        potential_hint,
        knowledge,
        attribute_ranges,
        ability_range: fogged.then_some((ability_lo, ability_hi)),
        potential_range: if own { None } else { potential_range },
        listed: career.market.listed.contains(&player_id),
        loan_listed: career.market.loan_listed.contains(&player_id),
        own,
        condition: state.condition,
        injury_days: state.injury_days,
        suspended: state.any_bans_left(),
        season,
        history,
        positions,
        roles,
        strengths,
        weaknesses,
        personality,
        day_schedule: if own && real.squad == crate::model::SquadRole::Senior && real.loan.is_none() {
            crate::talk::life::player_day_schedule(world, career, player_id, career.date)
        } else {
            Vec::new()
        },
        schedule_date: career.date,
        detail,
    })
}

// ------------------------------------------------------------ Rule #14: Competition details

#[derive(Debug, Clone, Serialize)]
pub struct CompStatRow {
    pub player_id: Id,
    pub player: String,
    pub club_id: Option<Id>,
    pub club: String,
    pub nation: String,
    pub value: f32,
    pub apps: u16,
}

#[derive(Debug, Clone, Serialize)]
pub struct IntlStandingRow {
    pub position: usize,
    pub code: String,
    pub name: String,
    pub played: u16,
    pub won: u16,
    pub drawn: u16,
    pub lost: u16,
    pub goal_difference: i16,
    pub points: u16,
}

#[derive(Debug, Clone, Serialize)]
pub struct IntlCompGroup {
    pub name: String,
    pub rows: Vec<IntlStandingRow>,
}

#[derive(Debug, Clone, Serialize)]
pub struct PastWinnerRow {
    pub season: i32,
    pub winner: String,
    pub club_id: Option<Id>,
    pub nation_code: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
pub struct CompetitionOvrLeader {
    pub bucket: String,
    pub player_id: Id,
    pub name: String,
    pub club_id: Option<Id>,
    pub club: String,
    pub position: Position,
    pub overall: u8,
}

fn position_bucket_key(pos: Position) -> &'static str {
    match pos {
        Position::GK => "gk",
        Position::LB | Position::CB | Position::RB => "def",
        Position::ST => "fwd",
        _ => "mid",
    }
}

fn compute_ovr_leaders_for_clubs(world: &World, club_ids: &std::collections::HashSet<Id>) -> Vec<CompetitionOvrLeader> {
    if club_ids.is_empty() {
        return Vec::new();
    }
    let mut best: [Option<&crate::model::Player>; 4] = [None, None, None, None];
    for p in &world.players {
        let Some(cid) = p.club_id else { continue };
        if !club_ids.contains(&cid) {
            continue;
        }
        let idx = match position_bucket_key(p.position) {
            "gk" => 0,
            "def" => 1,
            "mid" => 2,
            _ => 3,
        };
        if best[idx].is_none_or(|cur| (p.ability, p.reputation.current) > (cur.ability, cur.reputation.current)) {
            best[idx] = Some(p);
        }
    }
    let keys = ["gk", "def", "mid", "fwd"];
    best.into_iter()
        .enumerate()
        .filter_map(|(i, opt)| {
            let p = opt?;
            let club = p.club_id.and_then(|cid| world.club(cid)).map(|c| c.name.clone()).unwrap_or_else(|| "Free agent".into());
            Some(CompetitionOvrLeader {
                bucket: keys[i].into(),
                player_id: p.id,
                name: p.person.full_name(),
                club_id: p.club_id,
                club,
                position: p.position,
                overall: p.ability,
            })
        })
        .collect()
}

fn compute_ovr_leaders_for_nations(world: &World, nations: &std::collections::HashSet<String>) -> Vec<CompetitionOvrLeader> {
    if nations.is_empty() {
        return Vec::new();
    }
    let mut best: [Option<&crate::model::Player>; 4] = [None, None, None, None];
    for p in &world.players {
        if !nations.contains(&p.person.nationality) {
            continue;
        }
        let idx = match position_bucket_key(p.position) {
            "gk" => 0,
            "def" => 1,
            "mid" => 2,
            _ => 3,
        };
        if best[idx].is_none_or(|cur| (p.ability, p.reputation.current) > (cur.ability, cur.reputation.current)) {
            best[idx] = Some(p);
        }
    }
    let keys = ["gk", "def", "mid", "fwd"];
    best.into_iter()
        .enumerate()
        .filter_map(|(i, opt)| {
            let p = opt?;
            let club = p.club_id.and_then(|cid| world.club(cid)).map(|c| c.name.clone()).unwrap_or_else(|| world.nation_name(&p.person.nationality));
            Some(CompetitionOvrLeader {
                bucket: keys[i].into(),
                player_id: p.id,
                name: p.person.full_name(),
                club_id: p.club_id,
                club,
                position: p.position,
                overall: p.ability,
            })
        })
        .collect()
}

#[derive(Debug, Clone, Serialize)]
pub struct CompetitionDetail {
    pub title: String,
    pub subtitle: String,
    pub kind: String,
    pub nation: String,
    pub nation_name: String,
    pub intl_key: Option<String>,
    pub competition_id: Option<Id>,
    pub rules: Vec<(String, String)>,
    pub table: Option<TableView>,
    pub cup: Option<CupView>,
    pub fixtures: Vec<FixtureRow>,
    pub intl_groups: Vec<IntlCompGroup>,
    pub intl_fixtures: Vec<FixtureRow>,
    pub top_scorers: Vec<CompStatRow>,
    pub top_assists: Vec<CompStatRow>,
    pub top_rated: Vec<CompStatRow>,
    pub past_winners: Vec<PastWinnerRow>,
    pub ovr_leaders: Vec<CompetitionOvrLeader>,
}

/// Rule #14: full details (tables, groups, fixtures, stats, rules and past
/// winners) for any club competition (league, domestic cup, Supereuro,
/// Premieuro, Segundoeuro) or international edition (Globe Cup, Euro Crown,
/// Euro Nations Series).
pub fn competition_detail(world: &World, career: &Career, competition_id: Option<Id>, intl_key: Option<&str>) -> Option<CompetitionDetail> {
    if let Some(key) = intl_key.filter(|k| !k.is_empty()) {
        if key == "club_friendlies" {
            let mut fixtures: Vec<FixtureRow> = career
                .season
                .fixtures
                .iter()
                .filter(|f| f.kind == FixtureKind::Friendly)
                .map(|f| {
                    let r = f.result.as_ref();
                    FixtureRow {
                        id: f.id,
                        date: f.date,
                        competition_id: f.competition_id,
                        competition: "Club Friendly".into(),
                        kind: f.kind,
                        round_name: if f.neutral { "Exhibition".into() } else { "Friendly".into() },
                        round: f.round,
                        home_id: f.home,
                        home: world.club(f.home).map(|c| c.name.clone()).unwrap_or_default(),
                        home_kit: kit(world, f.home, false),
                        away_id: f.away,
                        away: world.club(f.away).map(|c| c.name.clone()).unwrap_or_default(),
                        away_kit: kit(world, f.away, true),
                        neutral: f.neutral,
                        venue: world.stadium(f.home).map(|s| s.name.clone()).unwrap_or_default(),
                        home_goals: r.map(|r| r.home_goals),
                        away_goals: r.map(|r| r.away_goals),
                        penalties: r.and_then(|r| r.penalties),
                        extra_time: r.is_some_and(|r| r.extra_time),
                        attendance: r.map(|r| r.attendance),
                        away_attendance: r.map(|r| r.away_attendance),
                        leg: f.leg,
                        aggregate: None,
                        kickoff: "15:00".into(),
                        kickoff_set: false,
                    }
                })
                .collect();
            fixtures.sort_by_key(|f| (f.date, f.id));
            return Some(CompetitionDetail {
                title: "Club Friendlies & Testimonials".into(),
                subtitle: "Pre-season exhibitions, testimonials & mid-season friendlies".into(),
                kind: "friendly".into(),
                nation: String::new(),
                nation_name: "Club Other".into(),
                intl_key: Some("club_friendlies".into()),
                competition_id: None,
                rules: vec![
                    ("Category".into(), "Club · Other Competitions".into()),
                    ("Format".into(), "Single exhibition matches & pre-season friendlies".into()),
                    ("Substitutions".into(), "Unlimited fitness rotation allowed".into()),
                    ("Matches this season".into(), fixtures.len().to_string()),
                ],
                table: None,
                cup: None,
                fixtures,
                intl_groups: Vec::new(),
                intl_fixtures: Vec::new(),
                top_scorers: Vec::new(),
                top_assists: Vec::new(),
                top_rated: Vec::new(),
                past_winners: Vec::new(),
                ovr_leaders: Vec::new(),
            });
        }
        if key == "world_club" {
            // World Club Championship: dynamic Global Club Elo Top 16 & reigning continental holders.
            let ranked_elo = super::elo::ranked(world, career);
            let elite: Vec<(&crate::model::Club, f32)> = ranked_elo
                .into_iter()
                .take(16)
                .filter_map(|(cid, elo_val)| world.club(cid).map(|c| (c, elo_val)))
                .collect();
            let rows: Vec<TableRowView> = elite
                .iter()
                .enumerate()
                .map(|(i, (c, elo_val))| {
                    let s = career.season.fixtures.iter().filter(|f| f.result.is_some() && (f.home == c.id || f.away == c.id)).fold(
                        (0u16, 0u16, 0u16, 0u16, 0u16, 0u16),
                        |(p, w, d, l, gf, ga), f| {
                            let r = f.result.as_ref().unwrap();
                            let (g_for, g_ag) = if f.home == c.id { (r.home_goals, r.away_goals) } else { (r.away_goals, r.home_goals) };
                            (
                                p + 1,
                                w + u16::from(g_for > g_ag),
                                d + u16::from(g_for == g_ag),
                                l + u16::from(g_for < g_ag),
                                gf + u16::from(g_for),
                                ga + u16::from(g_ag),
                            )
                        },
                    );
                    TableRowView {
                        position: (i + 1) as u8,
                        club_id: c.id,
                        club: format!("{} (Elo {:.0})", c.name, elo_val),
                        played: s.0,
                        won: s.1,
                        drawn: s.2,
                        lost: s.3,
                        goals_for: s.4,
                        goals_against: s.5,
                        goal_difference: i32::from(s.4) - i32::from(s.5),
                        points: s.1 * 3 + s.2,
                        form: String::new(),
                        zone: if i < 4 { "promotion".into() } else { String::new() },
                    }
                })
                .collect();
            let past_winners: Vec<PastWinnerRow> = career
                .history
                .iter()
                .rev()
                .filter_map(|h| {
                    let cid = h.cup_winners.iter().find(|(cid, _)| world.competition(*cid).is_some_and(|c| super::continents::european(c) && c.level == 1)).map(|(_, club)| *club)?;
                    Some(PastWinnerRow {
                        season: h.year,
                        winner: world.club(cid).map(|c| c.name.clone()).unwrap_or_default(),
                        club_id: Some(cid),
                        nation_code: None,
                    })
                })
                .collect();
            let elite_ids: std::collections::HashSet<Id> = elite.iter().map(|(c, _)| c.id).collect();
            let ovr_leaders = compute_ovr_leaders_for_clubs(world, &elite_ids);
            return Some(CompetitionDetail {
                title: if world.competitions.iter().any(|c| c.key == super::continents::WORLD) { "World Club Ranking".into() } else { "World Club Championship".into() },
                subtitle: "Global Club Elo Top 16 & Continental Champions".into(),
                kind: "global".into(),
                nation: String::new(),
                nation_name: "World".into(),
                intl_key: Some("world_club".into()),
                competition_id: None,
                rules: vec![
                    ("Scope".into(), "Global · Live Club Elo Top 16".into()),
                    ("Qualification".into(), "Top 16 clubs worldwide by match-by-match Club Elo".into()),
                    ("Format".into(), "Dynamic global club power ranking (full Top 100 in World Hub → Club Elo)".into()),
                ],
                table: Some(TableView {
                    competition_id: 0,
                    name: "Global Club Elo — Top 16 Seeds".into(),
                    rows,
                }),
                cup: None,
                fixtures: Vec::new(),
                intl_groups: Vec::new(),
                intl_fixtures: Vec::new(),
                top_scorers: Vec::new(),
                top_assists: Vec::new(),
                top_rated: Vec::new(),
                past_winners,
                ovr_leaders,
            });
        }
        if key == "intl_friendlies" {
            let kit = |code: &str| {
                let (p, s) = super::intl::data::colours(code);
                KitView::plain(p, s, (crate::rng::hash_str(code) & 0xffff_ffff) as u32, code.into())
            };
            let mut intl_fixtures: Vec<FixtureRow> = career
                .intl
                .fixtures
                .iter()
                .filter(|f| f.edition.is_empty() || f.edition.contains("friendly"))
                .map(|f| {
                    let r = f.result.as_ref();
                    FixtureRow {
                        id: f.id,
                        date: f.date,
                        competition_id: 0,
                        competition: "International Friendly".into(),
                        kind: FixtureKind::Friendly,
                        round_name: if f.label.is_empty() { "Friendly".into() } else { f.label.clone() },
                        round: 0,
                        home_id: 0,
                        home: super::intl::play::nation_name(world, &f.home),
                        home_kit: kit(&f.home),
                        away_id: 0,
                        away: super::intl::play::nation_name(world, &f.away),
                        away_kit: kit(&f.away),
                        neutral: f.neutral,
                        venue: f.venue.clone(),
                        home_goals: r.map(|r| r.home_goals),
                        away_goals: r.map(|r| r.away_goals),
                        penalties: r.and_then(|r| r.penalties),
                        extra_time: r.is_some_and(|r| r.extra_time),
                        attendance: r.map(|r| r.attendance),
                        away_attendance: r.map(|r| r.away_attendance),
                        leg: f.leg,
                        aggregate: None,
                        kickoff: "20:00".into(),
                        kickoff_set: true,
                    }
                })
                .collect();
            intl_fixtures.sort_by_key(|f| (f.date, f.id));
            return Some(CompetitionDetail {
                title: "International Friendlies".into(),
                subtitle: "National team friendly matches during international breaks".into(),
                kind: "international".into(),
                nation: String::new(),
                nation_name: "International".into(),
                intl_key: Some("intl_friendlies".into()),
                competition_id: None,
                rules: vec![
                    ("Category".into(), "Nation Competitions · Friendlies".into()),
                    ("Fixtures".into(), intl_fixtures.len().to_string()),
                ],
                table: None,
                cup: None,
                fixtures: Vec::new(),
                intl_groups: Vec::new(),
                intl_fixtures,
                top_scorers: Vec::new(),
                top_assists: Vec::new(),
                top_rated: Vec::new(),
                past_winners: Vec::new(),
                ovr_leaders: Vec::new(),
            });
        }
        let intl = &career.intl;
        let ed = intl.edition(key).or_else(|| intl.editions.iter().rev().find(|e| e.comp == key))?;
        let mut intl_groups = Vec::new();
        for st in &ed.stages {
            for (gi, g) in st.groups.iter().enumerate() {
                let rows = super::intl::table(intl, &ed.key, &st.key, gi as u8, &g.teams)
                    .into_iter()
                    .enumerate()
                    .map(|(i, r)| IntlStandingRow {
                        position: i + 1,
                        code: r.code.clone(),
                        name: super::intl::play::nation_name(world, &r.code),
                        played: r.played,
                        won: r.won,
                        drawn: r.drawn,
                        lost: r.lost,
                        goal_difference: r.goals_for as i16 - r.goals_against as i16,
                        points: r.points,
                    })
                    .collect();
                let label = if st.name.is_empty() { g.name.clone() } else { format!("{} · {}", st.name, g.name) };
                intl_groups.push(IntlCompGroup { name: label, rows });
            }
        }
        let kit = |code: &str| {
            let (p, s) = super::intl::data::colours(code);
            KitView::plain(p, s, (crate::rng::hash_str(code) & 0xffff_ffff) as u32, code.into())
        };
        let mut intl_fixtures: Vec<FixtureRow> = intl
            .fixtures
            .iter()
            .filter(|f| f.edition == ed.key)
            .map(|f| {
                let r = f.result.as_ref();
                FixtureRow {
                    id: f.id,
                    date: f.date,
                    competition_id: 0,
                    competition: ed.name.clone(),
                    kind: if f.knockout { FixtureKind::Cup } else { FixtureKind::League },
                    round_name: f.label.clone(),
                    round: 0,
                    home_id: 0,
                    home: super::intl::play::nation_name(world, &f.home),
                    home_kit: kit(&f.home),
                    away_id: 0,
                    away: super::intl::play::nation_name(world, &f.away),
                    away_kit: kit(&f.away),
                    neutral: f.neutral,
                    venue: f.venue.clone(),
                    home_goals: r.map(|r| r.home_goals),
                    away_goals: r.map(|r| r.away_goals),
                    penalties: r.and_then(|r| r.penalties),
                    extra_time: r.is_some_and(|r| r.extra_time),
                    attendance: r.map(|r| r.attendance),
                    away_attendance: r.map(|r| r.away_attendance),
                    leg: f.leg,
                    aggregate: None,
                    kickoff: "20:45".into(),
                    kickoff_set: true,
                }
            })
            .collect();
        intl_fixtures.sort_by_key(|f| (f.date, f.id));
        // Stats across this international edition.
        let mut goals_by: std::collections::HashMap<Id, (u16, u16, u16, f32)> = std::collections::HashMap::new();
        for f in intl.fixtures.iter().filter(|f| f.edition == ed.key) {
            let Some(r) = &f.result else { continue };
            for p in &r.players {
                if p.5 > 0 {
                    let e = goals_by.entry(p.0).or_default();
                    e.2 += 1;
                    e.3 += f32::from(p.6) / 10.0;
                }
            }
            for g in &r.goals {
                if !g.own_goal {
                    goals_by.entry(g.player).or_default().0 += 1;
                }
                if let Some(a) = g.assist {
                    goals_by.entry(a).or_default().1 += 1;
                }
            }
        }
        let make_stat = |pid: Id, val: f32, apps: u16| {
            let p = world.player(pid);
            CompStatRow {
                player_id: pid,
                player: career.player_name(world, pid),
                club_id: p.and_then(|x| x.club_id),
                club: p.and_then(|x| x.club_id).and_then(|c| world.club(c)).map(|c| c.name.clone()).unwrap_or_else(|| "Free agent".into()),
                nation: p.map(|x| x.person.nationality.clone()).unwrap_or_default(),
                value: val,
                apps,
            }
        };
        let mut top_scorers: Vec<CompStatRow> = goals_by.iter().filter(|(_, v)| v.0 > 0).map(|(&id, v)| make_stat(id, f32::from(v.0), v.2)).collect();
        top_scorers.sort_by(|a, b| b.value.partial_cmp(&a.value).unwrap_or(std::cmp::Ordering::Equal).then(a.apps.cmp(&b.apps)));
        top_scorers.truncate(15);
        let mut top_assists: Vec<CompStatRow> = goals_by.iter().filter(|(_, v)| v.1 > 0).map(|(&id, v)| make_stat(id, f32::from(v.1), v.2)).collect();
        top_assists.sort_by(|a, b| b.value.partial_cmp(&a.value).unwrap_or(std::cmp::Ordering::Equal).then(a.apps.cmp(&b.apps)));
        top_assists.truncate(15);
        let mut top_rated: Vec<CompStatRow> = goals_by
            .iter()
            .filter(|(_, v)| v.2 >= 2)
            .map(|(&id, v)| make_stat(id, (v.3 / f32::from(v.2) * 100.0).round() / 100.0, v.2))
            .collect();
        top_rated.sort_by(|a, b| b.value.partial_cmp(&a.value).unwrap_or(std::cmp::Ordering::Equal));
        top_rated.truncate(15);
        let past_winners: Vec<PastWinnerRow> = intl
            .editions
            .iter()
            .filter(|e| e.comp == ed.comp && e.winner.is_some())
            .map(|e| {
                let code = e.winner.clone().unwrap();
                PastWinnerRow { season: e.year, winner: super::intl::play::nation_name(world, &code), club_id: None, nation_code: Some(code) }
            })
            .collect();
        let mut rules = vec![("Edition".into(), ed.name.clone()), ("Year".into(), ed.year.to_string())];
        if !ed.hosts.is_empty() {
            let hosts: Vec<String> = ed.hosts.iter().map(|c| super::intl::play::nation_name(world, c)).collect();
            rules.push(("Hosts".into(), hosts.join(", ")));
        }
        if let Some(w) = &ed.winner {
            rules.push(("Winner".into(), super::intl::play::nation_name(world, w)));
        }
        let mut ed_nations: std::collections::HashSet<String> = std::collections::HashSet::new();
        for g in &intl_groups {
            for r in &g.rows {
                ed_nations.insert(r.code.clone());
            }
        }
        for f in intl.fixtures.iter().filter(|f| f.edition == ed.key) {
            ed_nations.insert(f.home.clone());
            ed_nations.insert(f.away.clone());
        }
        let ovr_leaders = compute_ovr_leaders_for_nations(world, &ed_nations);
        return Some(CompetitionDetail {
            title: ed.name.clone(),
            subtitle: "International competition".into(),
            kind: "international".into(),
            nation: String::new(),
            nation_name: "International".into(),
            intl_key: Some(ed.key.clone()),
            competition_id: None,
            rules,
            table: None,
            cup: None,
            fixtures: Vec::new(),
            intl_groups,
            intl_fixtures,
            top_scorers,
            top_assists,
            top_rated,
            past_winners,
            ovr_leaders,
        });
    }

    let id = competition_id?;
    let comp = world.competition(id)?;
    let nation_name = world.nation_name(&comp.nation);
    let table_view = (comp.kind == CompetitionKind::League).then(|| table(world, career, id)).flatten();
    let cup_view = (comp.kind == CompetitionKind::Cup).then(|| cups_for(world, career, Some(&nation_name)).into_iter().find(|c| c.competition_id == id)).flatten();
    let fixtures = competition_fixtures(world, career, id);

    // Aggregate competition-specific player stats from played fixtures.
    let mut stats: std::collections::HashMap<Id, (u16, u16, u16, f32)> = std::collections::HashMap::new();
    for f in career.season.fixtures.iter().filter(|f| f.competition_id == id) {
        let Some(r) = &f.result else { continue };
        for p in &r.players {
            if p.5 > 0 {
                let e = stats.entry(p.0).or_default();
                e.2 += 1;
                e.3 += f32::from(p.6) / 10.0;
            }
        }
        for g in &r.goals {
            if !g.own_goal {
                stats.entry(g.player).or_default().0 += 1;
            }
            if let Some(a) = g.assist {
                stats.entry(a).or_default().1 += 1;
            }
        }
    }
    let make_stat = |pid: Id, val: f32, apps: u16| {
        let p = world.player(pid);
        CompStatRow {
            player_id: pid,
            player: career.player_name(world, pid),
            club_id: p.and_then(|x| x.club_id),
            club: p.and_then(|x| x.club_id).and_then(|c| world.club(c)).map(|c| c.name.clone()).unwrap_or_else(|| "Free agent".into()),
            nation: p.map(|x| x.person.nationality.clone()).unwrap_or_default(),
            value: val,
            apps,
        }
    };
    let mut top_scorers: Vec<CompStatRow> = stats.iter().filter(|(_, v)| v.0 > 0).map(|(&pid, v)| make_stat(pid, f32::from(v.0), v.2)).collect();
    top_scorers.sort_by(|a, b| b.value.partial_cmp(&a.value).unwrap_or(std::cmp::Ordering::Equal).then(a.apps.cmp(&b.apps)));
    top_scorers.truncate(20);
    let mut top_assists: Vec<CompStatRow> = stats.iter().filter(|(_, v)| v.1 > 0).map(|(&pid, v)| make_stat(pid, f32::from(v.1), v.2)).collect();
    top_assists.sort_by(|a, b| b.value.partial_cmp(&a.value).unwrap_or(std::cmp::Ordering::Equal).then(a.apps.cmp(&b.apps)));
    top_assists.truncate(20);
    let mut top_rated: Vec<CompStatRow> = stats
        .iter()
        .filter(|(_, v)| v.2 >= 3)
        .map(|(&pid, v)| make_stat(pid, (v.3 / f32::from(v.2) * 100.0).round() / 100.0, v.2))
        .collect();
    top_rated.sort_by(|a, b| b.value.partial_cmp(&a.value).unwrap_or(std::cmp::Ordering::Equal));
    top_rated.truncate(20);

    let mut rules = vec![
        ("Nation / Scope".into(), nation_name.clone()),
        ("Kind".into(), format!("{:?}", comp.kind)),
    ];
    if comp.kind == CompetitionKind::League {
        if let Some(t) = comp.tier {
            rules.push(("Tier".into(), t.to_string()));
        }
        if let Some(sz) = comp.size {
            rules.push(("Clubs".into(), sz.to_string()));
        }
        if comp.auto_promotion > 0 {
            rules.push(("Automatic promotion".into(), format!("Top {}", comp.auto_promotion)));
        }
        if let Some((a, b)) = comp.playoff_places {
            rules.push(("Play-off places".into(), format!("{a}–{b}")));
        }
        if comp.relegation > 0 {
            rules.push(("Relegation".into(), format!("Bottom {}", comp.relegation)));
        }
    } else if comp.is_continental() {
        rules.push(("Format".into(), super::continents::rules(&comp.key).unwrap_or("36-club League Phase + Knockouts").into()));
        if let Some(sz) = comp.size.filter(|_| !super::continents::european(comp)) {
            rules.push(("Clubs".into(), sz.to_string()));
        }
    } else {
        rules.push(("Format".into(), format!("{:?}", comp.format)));
    }

    let past_winners: Vec<PastWinnerRow> = career
        .history
        .iter()
        .rev()
        .filter_map(|h| {
            let cid = h
                .champions
                .iter()
                .chain(h.cup_winners.iter())
                .find(|(comp_id, _)| *comp_id == id)
                .map(|(_, club_id)| *club_id)?;
            Some(PastWinnerRow {
                season: h.year,
                winner: world.club(cid).map(|c| c.name.clone()).unwrap_or_else(|| "Unknown".into()),
                club_id: Some(cid),
                nation_code: None,
            })
        })
        .collect();

    let subtitle = if comp.is_continental() {
        format!("{} club competition", super::continents::continent_word(&comp.key))
    } else if comp.kind == CompetitionKind::League {
        format!("{nation_name} · Tier {}", comp.tier.unwrap_or(1))
    } else {
        format!("{nation_name} · Cup")
    };
    let mut comp_club_ids: std::collections::HashSet<Id> = career
        .season
        .leagues
        .get(&id)
        .map(|v| v.iter().copied().collect())
        .unwrap_or_default();
    if comp_club_ids.is_empty() {
        for f in career.season.fixtures.iter().filter(|f| f.competition_id == id) {
            comp_club_ids.insert(f.home);
            comp_club_ids.insert(f.away);
        }
    }
    let ovr_leaders = compute_ovr_leaders_for_clubs(world, &comp_club_ids);
    Some(CompetitionDetail {
        title: comp.name.clone(),
        subtitle,
        kind: if comp.is_continental() {
            "continental".into()
        } else if comp.kind == CompetitionKind::League {
            "league".into()
        } else {
            "cup".into()
        },
        nation: comp.nation.clone(),
        nation_name,
        intl_key: None,
        competition_id: Some(id),
        rules,
        table: table_view,
        cup: cup_view,
        fixtures,
        intl_groups: Vec::new(),
        intl_fixtures: Vec::new(),
        top_scorers,
        top_assists,
        top_rated,
        past_winners,
        ovr_leaders,
    })
}

#[derive(Debug, Clone, Serialize)]
pub struct CompetitionHubEntry {
    pub competition_id: Option<Id>,
    pub intl_key: Option<String>,
    pub name: String,
    pub subtitle: String,
    pub nation: String,
    pub nation_name: String,
    pub kind: String,
    pub tier: Option<u8>,
    pub level: u8,
    pub holder: Option<String>,
    pub user_in: bool,
    pub matches_played: u32,
}

#[derive(Debug, Clone, Serialize)]
pub struct CompetitionsHubView {
    pub own_nation: String,
    pub club_domestic: Vec<CompetitionHubEntry>,
    pub club_continental: Vec<CompetitionHubEntry>,
    pub club_global: Vec<CompetitionHubEntry>,
    pub club_other: Vec<CompetitionHubEntry>,
    pub nation_continental: Vec<CompetitionHubEntry>,
    pub nation_world: Vec<CompetitionHubEntry>,
    pub nation_other: Vec<CompetitionHubEntry>,
}

/// Categorized Competitions Hub: Club competitions (Domestic, Continental,
/// Global, Other) and National Team competitions (Continental, World, Other).
pub fn competitions_hub(world: &World, career: &Career) -> CompetitionsHubView {
    let own = world.club_nation(career.club_id).to_string();
    let mut club_domestic = Vec::new();
    let mut club_continental = Vec::new();

    for c in &world.competitions {
        let nation_name = world.nation_name(&c.nation);
        let played = career.season.fixtures.iter().filter(|f| f.competition_id == c.id && f.result.is_some()).count() as u32;
        let user_in = career
            .season
            .fixtures
            .iter()
            .any(|f| f.competition_id == c.id && (f.home == career.club_id || f.away == career.club_id))
            || world.club(career.club_id).is_some_and(|cl| cl.competition_id == c.id);
        let holder = career
            .history
            .last()
            .and_then(|h| {
                h.champions
                    .iter()
                    .chain(h.cup_winners.iter())
                    .find(|(cid, _)| *cid == c.id)
                    .and_then(|(_, club_id)| world.club(*club_id))
                    .map(|cl| cl.name.clone())
            });
        if c.key == super::continents::WORLD {
            continue;
        }
        if c.is_continental() || (c.is_continental_super() && super::continents::format_of(&c.key).is_some()) {
            club_continental.push(CompetitionHubEntry {
                competition_id: Some(c.id),
                intl_key: None,
                name: c.name.clone(),
                subtitle: match c.level {
                    _ if !super::continents::european(c) => {
                        format!("{} club competition · {}", super::continents::continent_word(&c.key), super::continents::rules(&c.key).unwrap_or("Knockout"))
                    }
                    1 => "Europe's premier club league & knockout".into(),
                    2 => "Second-tier European club competition".into(),
                    3 => "Third-tier European club competition".into(),
                    4 => "European Super Cup · Champions clash".into(),
                    _ => "European club competition".into(),
                },
                nation: c.nation.clone(),
                nation_name,
                kind: "continental".into(),
                tier: None,
                // The European marks only on the European cups.
                level: if super::continents::european(c) { c.level } else { 0 },
                holder,
                user_in,
                matches_played: played,
            });
        } else {
            let subtitle = if c.kind == CompetitionKind::League {
                format!("{nation_name} · Tier {}", c.tier.unwrap_or(1))
            } else {
                format!("{nation_name} · Domestic Cup")
            };
            club_domestic.push(CompetitionHubEntry {
                competition_id: Some(c.id),
                intl_key: None,
                name: c.name.clone(),
                subtitle,
                nation: c.nation.clone(),
                nation_name,
                kind: if c.kind == CompetitionKind::League { "league".into() } else { "cup".into() },
                tier: c.tier,
                level: 0,
                holder,
                user_in,
                matches_played: played,
            });
        }
    }

    club_domestic.sort_by_key(|e| (e.nation != own, e.nation_name.clone(), e.kind != "league", e.tier.unwrap_or(99), e.name.clone()));
    club_continental.sort_by_key(|e| (e.level, e.name.clone()));

    let top_euro_holder = career.history.last().and_then(|h| {
        h.cup_winners
            .iter()
            .find(|(cid, _)| world.competition(*cid).is_some_and(|c| super::continents::european(c) && c.level == 1))
            .and_then(|(_, cl)| world.club(*cl))
            .map(|c| c.name.clone())
    });
    // The Club World Cup itself, where the world has one; the ranking page
    // stands beside it.
    let world_cup = world.competitions.iter().find(|c| c.key == super::continents::WORLD);
    let mut club_global: Vec<CompetitionHubEntry> = Vec::new();
    if let Some(c) = world_cup {
        let year = (career.season.year + 1..).find(|y| super::continents::world_cup_season(y - 1)).unwrap_or_default();
        club_global.push(CompetitionHubEntry {
            competition_id: Some(c.id),
            intl_key: None,
            name: c.name.clone(),
            subtitle: format!("32 clubs from every continent · next in June {year}"),
            nation: "INT".into(),
            nation_name: "World".into(),
            kind: "global".into(),
            tier: None,
            level: 1,
            holder: career.history.iter().rev().find_map(|h| h.cup_winners.iter().find(|(id, _)| *id == c.id).and_then(|(_, w)| world.club(*w)).map(|c| c.name.clone())),
            user_in: career.season.euro.iter().any(|e| e.competition_id == c.id && e.entrants.contains(&career.club_id)),
            matches_played: career.season.fixtures.iter().filter(|f| f.competition_id == c.id && f.result.is_some()).count() as u32,
        });
    }
    club_global.push(CompetitionHubEntry {
        competition_id: None,
        intl_key: Some("world_club".into()),
        name: if world_cup.is_some() { "World Club Ranking".into() } else { "World Club Championship".into() },
        subtitle: "Global club standings & reigning continental champions".into(),
        nation: "INT".into(),
        nation_name: "World".into(),
        kind: "global".into(),
        tier: None,
        level: 1,
        holder: top_euro_holder,
        user_in: false,
        matches_played: 0,
    });

    let friendly_played = career.season.fixtures.iter().filter(|f| f.kind == FixtureKind::Friendly && f.result.is_some()).count() as u32;
    let club_other = vec![CompetitionHubEntry {
        competition_id: None,
        intl_key: Some("club_friendlies".into()),
        name: "Friendlies & Testimonials".into(),
        subtitle: "Pre-season tours, testimonials & exhibition matches".into(),
        nation: String::new(),
        nation_name: "Club Exhibitions".into(),
        kind: "friendly".into(),
        tier: None,
        level: 0,
        holder: None,
        user_in: career.season.fixtures.iter().any(|f| f.kind == FixtureKind::Friendly && (f.home == career.club_id || f.away == career.club_id)),
        matches_played: friendly_played,
    }];

    // National team competitions grouped into Continental (Euro Crown / Nations Series), World (Globe Cup), and Other (Friendlies).
    let mut nation_continental = Vec::new();
    let mut nation_world = Vec::new();
    let mut seen_comp = std::collections::HashSet::new();
    for ed in career.intl.editions.iter().rev() {
        if !seen_comp.insert(ed.comp.clone()) {
            continue;
        }
        let played = career.intl.fixtures.iter().filter(|f| f.edition == ed.key && f.result.is_some()).count() as u32;
        let holder = ed.winner.as_deref().map(|code| super::intl::play::nation_name(world, code)).or_else(|| {
            career
                .intl
                .editions
                .iter()
                .rev()
                .find(|x| x.comp == ed.comp && x.winner.is_some())
                .and_then(|x| x.winner.as_deref())
                .map(|code| super::intl::play::nation_name(world, code))
        });
        let user_in = career
            .intl
            .user_nation
            .as_deref()
            .is_some_and(|un| career.intl.fixtures.iter().any(|f| f.edition == ed.key && (f.home == un || f.away == un)));
        let region = super::intl::crowns::region_label(&ed.comp);
        let is_world = region.0 == "INT";
        let entry = CompetitionHubEntry {
            competition_id: None,
            intl_key: Some(ed.key.clone()),
            name: ed.name.clone(),
            subtitle: if ed.comp.contains("_q") {
                format!("Qualifying campaign · {}", ed.year)
            } else {
                format!("Major international tournament · {}", ed.year)
            },
            nation: region.0.into(),
            nation_name: region.1.into(),
            kind: "international".into(),
            tier: if ed.comp.contains("_q") { Some(2) } else { Some(1) },
            level: 0,
            holder,
            user_in,
            matches_played: played,
        };
        if is_world {
            nation_world.push(entry);
        } else {
            nation_continental.push(entry);
        }
    }
    nation_continental.sort_by_key(|e| (e.tier.unwrap_or(9), e.name.clone()));
    nation_world.sort_by_key(|e| (e.tier.unwrap_or(9), e.name.clone()));

    let intl_fr_played = career
        .intl
        .fixtures
        .iter()
        .filter(|f| (f.edition.is_empty() || f.edition.contains("friendly")) && f.result.is_some())
        .count() as u32;
    let nation_other = vec![CompetitionHubEntry {
        competition_id: None,
        intl_key: Some("intl_friendlies".into()),
        name: "International Friendlies".into(),
        subtitle: "Senior national team friendly matches".into(),
        nation: "INT".into(),
        nation_name: "International".into(),
        kind: "friendly".into(),
        tier: None,
        level: 0,
        holder: None,
        user_in: career.intl.user_nation.is_some(),
        matches_played: intl_fr_played,
    }];

    CompetitionsHubView {
        own_nation: own,
        club_domestic,
        club_continental,
        club_global,
        club_other,
        nation_continental,
        nation_world,
        nation_other,
    }
}

/// External players currently tracked by the user's club (for FM-style yellow name highlights).
#[derive(Debug, Clone, Serialize)]
pub struct PlayerInterestMarkers {
    pub scouted: Vec<Id>,
    pub scouting_active: Vec<Id>,
    pub shortlisted: Vec<Id>,
    pub active_bid: Vec<Id>,
}

/// Returns external player IDs that are scouted (including as soon as a scout
/// is assigned), actively being watched right now, shortlisted, or have an open bid.
pub fn player_interest_markers(world: &World, career: &Career) -> PlayerInterestMarkers {
    let club = career.club_id;
    let today = career.date;
    let is_ext = |pid: Id| world.player(pid).is_some_and(|p| p.club_id != Some(club));
    let mut scouted = std::collections::BTreeSet::new();
    let mut scouting_active = std::collections::BTreeSet::new();
    for r in &career.market.scouting {
        if is_ext(r.player_id) {
            scouted.insert(r.player_id);
            if r.ready > today {
                scouting_active.insert(r.player_id);
            }
        }
    }
    for r in &career.recruit.reports {
        if is_ext(r.player_id) {
            scouted.insert(r.player_id);
        }
    }
    for o in &career.scouting.opinions {
        if is_ext(o.player) {
            scouted.insert(o.player);
        }
    }
    let shortlisted: Vec<Id> = career.market.shortlist.iter().copied().filter(|&id| is_ext(id)).collect();
    let active_bid: Vec<Id> = career
        .market
        .deals
        .iter()
        .filter(|d| d.open() && d.to == club && is_ext(d.player_id))
        .map(|d| d.player_id)
        .collect();
    PlayerInterestMarkers {
        scouted: scouted.into_iter().collect(),
        scouting_active: scouting_active.into_iter().collect(),
        shortlisted,
        active_bid,
    }
}

#[derive(Debug, Clone, Serialize)]
pub struct CalendarSessionBlock {
    pub label: String,
    pub tone: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct CalendarMatchTile {
    pub opponent: String,
    pub competition: String,
    pub venue: String,
    pub opp_id: Id,
    pub opp_primary: String,
    pub opp_secondary: String,
    pub opp_crest: u32,
    pub opp_code: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct CalendarNewsCard {
    pub headline: String,
    pub tag: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct CalendarDayView {
    pub date: String,
    pub day_num: u8,
    pub weekday: String,
    pub month_year: String,
    pub is_today: bool,
    pub is_past: bool,
    pub sessions: Vec<CalendarSessionBlock>,
    pub first_team_match: Option<CalendarMatchTile>,
    pub notes: Vec<String>,
    pub world_news: Option<CalendarNewsCard>,
}

#[derive(Debug, Clone, Serialize)]
pub struct CalendarNextMatch {
    pub when_label: String,
    pub competition: String,
    pub home_id: Id,
    pub away_id: Id,
    pub home_name: String,
    pub away_name: String,
    pub home_primary: String,
    pub home_secondary: String,
    pub home_crest: u32,
    pub home_code: String,
    pub away_primary: String,
    pub away_secondary: String,
    pub away_crest: u32,
    pub away_code: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct ProcessingCalendarView {
    pub today: String,
    pub next_match: Option<CalendarNextMatch>,
    pub days: Vec<CalendarDayView>,
    pub stat_fact: String,
    pub hint: String,
}

/// 7-day FM-style processing calendar view (yesterday through +5 days).
pub fn processing_calendar(world: &World, career: &Career) -> ProcessingCalendarView {
    const WEEKDAYS: [&str; 7] = ["MON", "TUE", "WED", "THU", "FRI", "SAT", "SUN"];
    const MONTHS: [&str; 12] = ["JANUARY", "FEBRUARY", "MARCH", "APRIL", "MAY", "JUNE", "JULY", "AUGUST", "SEPTEMBER", "OCTOBER", "NOVEMBER", "DECEMBER"];
    let club_id = career.club_id;
    let today = career.date;

    let comp_name = |f: &super::Fixture| -> String {
        match f.kind {
            super::FixtureKind::League => world
                .competitions
                .iter()
                .find(|cp| cp.id == f.competition_id)
                .map(|cp| cp.name.clone())
                .unwrap_or_else(|| "League".into()),
            _ => f.kind_word().to_string(),
        }
    };

    let kit_of = |cid: Id| -> (String, String, String, u32, String) {
        if let Some(cl) = world.club(cid) {
            (
                cl.name.clone(),
                cl.home_kit.primary.clone(),
                cl.home_kit.secondary.clone(),
                cl.id,
                cl.short_name.clone(),
            )
        } else {
            ("Unknown".into(), "#334155".into(), "#ffffff".into(), cid, "???".into())
        }
    };

    let next_match = career.next_fixture().map(|f| {
        let days_away = today.days_until(f.date);
        let when_label = match days_away {
            d if d <= 0 => "Today".into(),
            1 => "Tomorrow".into(),
            d => format!("In {d} days"),
        };
        let (hn, hp, hs, hc, hcode) = kit_of(f.home);
        let (an, ap, as_, ac, acode) = kit_of(f.away);
        CalendarNextMatch {
            when_label,
            competition: comp_name(f),
            home_id: f.home,
            away_id: f.away,
            home_name: hn,
            away_name: an,
            home_primary: hp,
            home_secondary: hs,
            home_crest: hc,
            home_code: hcode,
            away_primary: ap,
            away_secondary: as_,
            away_crest: ac,
            away_code: acode,
        }
    });

    let session_tone = |s: super::training::Session| -> &'static str {
        use super::training::Session as S;
        match s {
            S::Rest => "rest",
            S::Recovery => "recovery",
            S::Shape | S::GameReading | S::OpponentReview | S::MatchPractice => "tactical",
            S::SetPieces => "setpiece",
            S::Endurance | S::Power | S::Speed => "physical",
            _ => "ball",
        }
    };

    let latest_news = career.news.items.last().map(|n| CalendarNewsCard {
        headline: n.headline.clone(),
        tag: "World News".into(),
    });

    let mut days = Vec::with_capacity(7);
    for offset in -1..=5_i64 {
        let d = today.add_days(offset);
        let wd = usize::from(d.weekday());
        let mut sessions = Vec::new();
        for s in career.training.schedule[wd] {
            sessions.push(CalendarSessionBlock {
                label: s.name().to_string(),
                tone: session_tone(s).to_string(),
            });
        }
        let first_team_match = career
            .season
            .fixtures
            .iter()
            .find(|f| f.date == d && (f.home == club_id || f.away == club_id))
            .map(|f| {
                let is_home = f.home == club_id;
                let opp = if is_home { f.away } else { f.home };
                let (oname, op, os, oc, ocode) = kit_of(opp);
                CalendarMatchTile {
                    opponent: oname,
                    competition: comp_name(f),
                    venue: if is_home { "Home".into() } else { "Away".into() },
                    opp_id: opp,
                    opp_primary: op,
                    opp_secondary: os,
                    opp_crest: oc,
                    opp_code: ocode,
                }
            });

        let mut notes: Vec<String> = career
            .agenda
            .entries
            .iter()
            .filter(|e| e.date == d && e.status == super::agenda::Status::Planned)
            .take(3)
            .map(|e| format!("{} ({})", e.kind.title(), super::agenda::clock(e.start())))
            .collect();

        if wd == 5 && first_team_match.is_none() {
            notes.push("U18 League matchday".into());
        } else if wd == 2 {
            notes.push("U21 / Reserves fixture window".into());
        }

        days.push(CalendarDayView {
            date: d.to_string(),
            day_num: d.day,
            weekday: WEEKDAYS[wd].to_string(),
            month_year: format!("{} {}", MONTHS[(d.month.saturating_sub(1) as usize).min(11)], d.year),
            is_today: offset == 0,
            is_past: offset < 0,
            sessions,
            first_team_match,
            notes,
            world_news: if offset == 0 { latest_news.clone() } else { None },
        });
    }

    let top_scorer = world
        .players
        .iter()
        .filter_map(|p| {
            let g = career.players.get(&p.id).map(|ps| ps.goals).unwrap_or(0);
            if g > 0 {
                Some((
                    g,
                    p.person.full_name(),
                    p.club_id.and_then(|cid| world.club(cid)).map(|cl| cl.name.as_str()).unwrap_or(""),
                ))
            } else {
                None
            }
        })
        .max_by_key(|(g, _, _)| *g);
    let stat_fact = match top_scorer {
        Some((g, pname, cname)) => format!("{pname} ({cname}) leads the scoring charts with {g} goals so far this season."),
        None => {
            let cname = world.club(club_id).map(|cl| cl.name.as_str()).unwrap_or("Your club");
            format!("{cname} are preparing for the upcoming fixture list across all competitions.")
        }
    };

    const HINTS: [&str; 6] = [
        "Right-click any of your club's players to quickly move them between First Team, U21/Reserves, and U18.",
        "Click the top-bar clock to wait 15m, 30m, 1h, or jump directly to your next scheduled meeting today.",
        "Scouted, shortlisted, and bid-on external players appear in yellow across tables and profiles.",
        "High tactical familiarity comes from keeping a consistent shape — tweak roles and instructions before tearing up your formation.",
        "Give substitutes a personal word before they come on; their personality decides whether fire or calm lifts them.",
        "Big derby wins, trophies, and marquee signings build supporter credit in the bank that helps steady the terraces through tough spells.",
    ];
    let hint = HINTS[(today.to_days().unsigned_abs() as usize) % HINTS.len()].to_string();

    ProcessingCalendarView {
        today: today.to_string(),
        next_match,
        days,
        stat_fact,
        hint,
    }
}

