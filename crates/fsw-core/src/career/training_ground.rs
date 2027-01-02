//! What somebody at the training ground sees today of the first team, the
//! U21s or the U18s, on the pitch and in the gym: every hour of the plan, who takes part, how each player
//! feels, and a practice match of the real squad in the match engine.
//! Reading only. Watching changes nothing in the career, so nobody loses
//! anything by not watching.

use serde::{Deserialize, Serialize};

use super::training::{self, Freshness, Session, HOUR_STARTS};
use super::agenda::{self, Kind, Place};
use super::{academy, bench, facilities, sheets, youth, Career, DugoutStaff, MatchBrand};
use crate::date::Date;
use crate::matchsim::engine::LiveMatch;
use crate::matchsim::{AiCoach, EventKind, MatchConditions, MatchPlayer, RefereeStyle, Replay, SheetKit, TeamSheet, Weather, NEUTRAL_PITCH};
use crate::model::{Appearance, Id, Player, Position, SquadRole, StaffRole, World};
use crate::rng::hash_str;
use crate::tactics::{slot_rating, Tactic};
use crate::talk::whereabouts::{current_minute, is_squad_rest_day, whereabouts_on};
use crate::talk::Who;

/// The training pitch of the club estate, in metres.
const PITCH: (f32, f32) = (100.0, 65.0);
/// Minutes of the practice match that are played, before the picture starts again.
const PRACTICE_MINUTES: f32 = 12.0;

/// What there is to see in one hour of the plan.
#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum Scene {
    /// Work with the ball: a warm-up, then a game.
    Ball,
    /// Eleven against eleven.
    Match,
    Endurance,
    Speed,
    Recovery,
    Gym,
    /// In the meeting room, or at a club without a gym.
    Indoors,
    /// No session.
    Break,
}

impl Scene {
    fn of(session: Session) -> Scene {
        match session {
            Session::Rest | Session::FreeEasy | Session::StaffBriefing => Scene::Break,
            Session::Recovery => Scene::Recovery,
            Session::Endurance => Scene::Endurance,
            Session::Speed => Scene::Speed,
            Session::MatchPractice => Scene::Match,
            Session::Power => Scene::Gym,
            Session::GameReading | Session::OpponentReview | Session::TeamBonding => Scene::Indoors,
            s if s.is_meeting() => Scene::Indoors,
            _ => Scene::Ball,
        }
    }

    /// Whether somebody can watch it.
    fn open(self) -> bool {
        !matches!(self, Scene::Indoors | Scene::Break)
    }
}

/// What one player does in one hour.
#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum Task {
    Train,
    /// Light work apart from the others.
    Recover,
    Physio,
    Away,
}

#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct GroundSession {
    /// Minutes after midnight.
    pub start: u16,
    pub session: Session,
    pub name: String,
    pub scene: Scene,
    /// Why there is nobody to watch, if so.
    pub empty: Option<String>,
    /// What each of the `players` does, and where he is if he is not training.
    pub tasks: Vec<(Task, String)>,
}

#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct GroundPlayer {
    pub player: MatchPlayer,
    pub look: Appearance,
    pub sharpness: f32,
    pub freshness: Freshness,
    /// -100 to 100, and the word for it.
    pub mood: i8,
    pub mood_word: String,
    pub injury_days: u16,
}

#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct TrainingGround {
    pub club_id: Id,
    pub name: String,
    pub date: Date,
    /// The time now, in minutes after midnight.
    pub minute: u16,
    /// Why there is no training all day, if so.
    pub closed: Option<String>,
    /// Level of the gym. 0 when the club has none.
    pub gym: u8,
    pub sessions: Vec<GroundSession>,
    pub players: Vec<GroundPlayer>,
    pub staff: Vec<DugoutStaff>,
    pub kit_primary: String,
    pub kit_secondary: String,
    pub kit: SheetKit,
    pub brand: Option<MatchBrand>,
}

/// The team that a player trains with: some youngsters train with the first team.
fn trains_with(career: &Career, p: &Player) -> SquadRole {
    if p.squad == SquadRole::Youth && !academy::trains_in_academy(career, p) {
        SquadRole::Senior
    } else {
        p.squad
    }
}

pub(super) fn squad<'a>(world: &'a World, career: &'a Career, team: SquadRole) -> impl Iterator<Item = &'a Player> {
    world.squad(career.club_id).filter(move |p| trains_with(career, p) == team)
}

/// The staff who take the session: those of the bench, or the youth coaches with a physio.
fn staff(world: &World, career: &Career, team: SquadRole) -> Vec<(Id, StaffRole)> {
    let club = career.club_id;
    let mut list = bench::staff_on_bench_for_club(world, club);
    if team != SquadRole::Senior {
        list.retain(|(_, role)| role.base() == StaffRole::Physio);
        let mut youth: Vec<_> = world.club_staff(club).filter(|s| s.role.base() == StaffRole::YouthCoach).map(|s| (s.id, s.role)).collect();
        youth.sort_by_key(|(id, role)| (*role != StaffRole::HeadOfYouthDevelopment, *id));
        list.extend(youth);
    } else if !career.seat.manager {
        // Somebody else picks the team when the user is the owner or a director.
        list.extend(world.club_staff(club).find(|s| s.role == StaffRole::Manager).map(|s| (s.id, s.role)));
    }
    list
}

pub(super) fn person(career: &Career, p: &Player, number: usize) -> GroundPlayer {
    let state = career.players.get(&p.id);
    let mood = career.talk.mood(p.id);
    GroundPlayer {
        player: sheets::match_player(p, sheets::condition(career, p.id), number.min(99) as u8),
        look: p.appearance.clone(),
        sharpness: training::player_sharpness(career, p.id),
        freshness: Freshness::of(training::player_jaded(career, p.id)),
        mood,
        mood_word: crate::talk::events::mood_word(mood).to_string(),
        injury_days: state.map_or(0, |s| s.injury_days),
    }
}

/// With his national team, or on leave.
fn missing(career: &Career, id: Id) -> bool {
    career.intl.is_away(id, career.date) || crate::talk::comms::on_leave(career, id)
}

/// What a player does at `minute`, by the same rules as everywhere else in the game.
fn task(world: &World, career: &Career, team: SquadRole, plan: &training::DayPlan, id: Id, session: Session, minute: u16) -> (Task, String) {
    let place = if team == SquadRole::Youth { Place::Academy } else { Place::TrainingGround };
    match whereabouts_on(world, career, Who::Player(id), minute, Some(plan)) {
        Some(w) if w.at != Some(place) => return (Task::Away, w.doing),
        // The academy teams also train on the day of a first-team match, when nobody has a place.
        None if missing(career, id) => return (Task::Away, "Away from the club".to_string()),
        _ => {}
    }
    if career.players.get(&id).is_some_and(|s| s.injury_days > 0) {
        return (Task::Physio, "Treatment with the physio".to_string());
    }
    let played = career.training.players.get(&id).is_some_and(|t| t.played_on == Some(plan.date.add_days(-1)));
    if training::only_recovers(career, id, plan, played) {
        return (Task::Recover, if session == Session::Recovery { String::new() } else { "Only light work today".to_string() });
    }
    if session == Session::Recovery {
        // The day after a match, those who hardly played do more.
        return if plan.after_match && plan.non_starter_topup {
            (Task::Train, "Extra work, he hardly played".to_string())
        } else {
            (Task::Recover, String::new())
        };
    }
    (Task::Train, String::new())
}

/// The level of the gym. 0 when the club has none.
fn gym(world: &World, career: &Career) -> u8 {
    let usual = || world.club(career.club_id).map_or(0, |c| facilities::tier_level(facilities::Kind::Gym, c.tier));
    facilities::facility_of(career, career.club_id, facilities::Kind::Gym).map_or_else(usual, |f| f.level)
}

/// What there is to see of a session at this club.
fn scene(session: Session, gym: u8) -> Scene {
    match Scene::of(session) {
        Scene::Gym if gym == 0 => Scene::Indoors,
        scene => scene,
    }
}

fn sessions(world: &World, career: &Career, team: SquadRole, plan: &training::DayPlan, players: &[Id]) -> Vec<GroundSession> {
    let now = current_minute(career);
    let gym = gym(world, career);
    plan.hourly
        .iter()
        .zip(HOUR_STARTS)
        .map(|(&session, start)| {
            let mut scene = scene(session, gym);
            // Halfway through the hour, unless it is on now.
            let minute = if (start..start + 60).contains(&now) { now } else { start + 30 };
            let tasks: Vec<(Task, String)> =
                if scene.open() { players.iter().map(|&id| task(world, career, team, plan, id, session, minute)).collect() } else { Vec::new() };
            // The day after a match the players go home at noon, whatever the plan says.
            let empty = if scene.open() && tasks.iter().all(|(t, _)| matches!(t, Task::Away | Task::Physio)) {
                scene = Scene::Break;
                Some(tasks.iter().find(|(t, _)| *t == Task::Away).map_or_else(|| "Nobody can train".to_string(), |(_, note)| note.clone()))
            } else {
                match scene {
                    Scene::Indoors if session == Session::Power => Some("The club has no gym. The squad does its strength work in a hall".to_string()),
                    Scene::Indoors => Some("The squad is indoors".to_string()),
                    Scene::Break => Some("No session".to_string()),
                    _ => None,
                }
            };
            GroundSession { start, session, name: session.name().to_string(), scene, empty, tasks }
        })
        .collect()
}

pub fn view(world: &World, career: &Career, team: SquadRole) -> Result<TrainingGround, String> {
    let club = world.club(career.club_id).ok_or("No club.")?;
    let plan = training::team_day_plan(world, career, team, career.date);
    let players: Vec<GroundPlayer> = squad(world, career, team).enumerate().map(|(i, p)| person(career, p, i + 1)).collect();
    let ids: Vec<Id> = players.iter().map(|p| p.player.id).collect();
    let closed = match &plan.match_today {
        Some(opponent) => Some(format!("Match day against {opponent}")),
        None if is_squad_rest_day(&plan) => Some("Squad rest day".to_string()),
        None => None,
    };
    let staff = staff(world, career, team)
        .into_iter()
        .filter_map(|(id, role)| {
            let s = world.staff.iter().find(|s| s.id == id)?;
            Some(DugoutStaff {
                id,
                name: s.person.full_name(),
                role: role.title().to_string(),
                station: if role == StaffRole::Manager { "manager" } else { bench::staff_station(role) }.to_string(),
                look: Some(s.appearance.clone()),
            })
        })
        // Analysts watch on a screen.
        .filter(|s| s.station != "analyst")
        .collect();
    Ok(TrainingGround {
        club_id: club.id,
        name: career.facilities.training_ground.clone(),
        date: career.date,
        minute: current_minute(career),
        sessions: if closed.is_some() { Vec::new() } else { sessions(world, career, team, &plan, &ids) },
        closed,
        gym: gym(world, career),
        players,
        staff,
        kit_primary: club.home_kit.primary.clone(),
        kit_secondary: club.home_kit.secondary.clone(),
        kit: SheetKit::of(&club.home_kit, &super::kit_design::keeper(club), crate::model::crest_seed32(club.crest_seed)),
        brand: MatchBrand::of(world, career, club.id, career.date),
    })
}

/// An hour in which a team is on the pitch or in the gym and the user is free to watch.
#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct VisitHour {
    pub date: Date,
    /// Minutes after midnight.
    pub minute: u16,
    pub name: String,
    pub scene: Scene,
}

/// When the user can watch an academy team in the next two weeks.
pub fn visit_hours(world: &World, career: &Career, team: SquadRole) -> Vec<VisitHour> {
    let gym = gym(world, career);
    training::team_days(world, career, team, career.date..=career.date.add_days(13))
        .iter()
        .filter(|day| day.match_today.is_none())
        .flat_map(|day| day.hourly.iter().zip(HOUR_STARTS).map(|(&session, minute)| (day.date, session, minute)))
        .filter(|&(date, session, minute)| scene(session, gym).open() && agenda::check_time(career, date, minute, Kind::Academy, false).is_ok())
        .map(|(date, session, minute)| VisitHour { date, minute, name: session.name().to_string(), scene: scene(session, gym) })
        .collect()
}

/// Two elevens of the squad, ready to play.
pub struct Sides {
    home: TeamSheet,
    away: TeamSheet,
    guests: Vec<GroundPlayer>,
    seed: u64,
}

/// A practice match for the 3D view. It counts for nothing.
#[derive(Debug, Clone, Serialize)]
pub struct Practice {
    pub home: TeamSheet,
    pub away: TeamSheet,
    /// Players of the other academy teams who make up the numbers.
    pub guests: Vec<GroundPlayer>,
    pub replay: Replay,
}

/// The first eleven against the best of the rest, from those who take part in the session at `start`.
pub fn sides(world: &World, career: &Career, team: SquadRole, start: u16) -> Result<Sides, String> {
    const TOO_FEW: &str = "There are too few fit players for eleven against eleven.";
    let plan = training::team_day_plan(world, career, team, career.date);
    let club = world.club(career.club_id).ok_or("No club.")?;
    let regulars: Vec<&Player> = squad(world, career, team).collect();
    let ids: Vec<Id> = regulars.iter().map(|p| p.id).collect();
    let session = sessions(world, career, team, &plan, &ids)
        .into_iter()
        .find(|s| s.start == start && matches!(s.scene, Scene::Ball | Scene::Match))
        .ok_or("There is no practice match in this session.")?;
    let mut pool: Vec<&Player> = regulars.iter().zip(&session.tasks).filter(|(_, (t, _))| *t == Task::Train).map(|(p, _)| *p).collect();
    let keepers = |pool: &[&Player]| pool.iter().filter(|p| p.position == Position::GK).count();
    // The U21s help out first, then the U18s, the best of each. The first team helps nobody.
    let mut others: Vec<&Player> = world
        .squad(club.id)
        .filter(|p| !ids.contains(&p.id) && trains_with(career, p) != SquadRole::Senior)
        .filter(|p| career.players.get(&p.id).is_none_or(|s| s.injury_days == 0) && !missing(career, p.id))
        .collect();
    others.sort_by_key(|p| (p.squad == SquadRole::Youth, std::cmp::Reverse(p.ability)));
    let mut guests = Vec::new();
    for p in others {
        let keeper = p.position == Position::GK;
        // Two places are for keepers. Outfield players fill the other twenty.
        let short = if keeper { keepers(&pool) < 2 } else { pool.len() - keepers(&pool) < 20 };
        if short {
            guests.push(person(career, p, 40 + guests.len()));
            pool.push(p);
        }
    }
    if keepers(&pool) < 2 || pool.len() - keepers(&pool) < 20 {
        return Err(TOO_FEW.to_string());
    }

    let mut home = if team == SquadRole::Senior {
        first_eleven(world, career, &pool)?
    } else {
        let age = if team == SquadRole::Youth { "u18" } else { "u21" };
        youth::play::sheet(world, career, club.id, age, &pool.iter().map(|p| p.id).collect::<Vec<_>>())
    };
    home.bench.clear();
    let tactic = Tactic::new(&home.formation, home.instructions.clone());
    let rest: Vec<Id> = pool.iter().map(|p| p.id).filter(|id| !home.starters.iter().any(|s| s.id == *id)).collect();
    let mut away = sheets::squad_sheet(
        world,
        career,
        (&club.name, &club.short_name, club.id),
        &rest,
        tactic,
        AiCoach::default(),
        (&club.away_kit.primary, &club.away_kit.secondary),
        &[],
    );
    away.bench.clear();
    if home.starters.len() < 11 || away.starters.len() < 11 {
        return Err(TOO_FEW.to_string());
    }
    // The second side gets its real shirt numbers back.
    for (i, p) in away.starters.iter_mut().enumerate() {
        let number = world.player(p.id).and_then(|q| q.contract.as_ref()).and_then(|c| c.squad_number);
        p.number = number.unwrap_or(40 + i as u8);
    }
    Ok(Sides { home, away, guests, seed: hash_str(&format!("{}-practice-{}-{start}", career.seed, career.date)) })
}

/// The side that would start tomorrow, with others from `pool` for those who are missing today.
fn first_eleven(world: &World, career: &Career, pool: &[&Player]) -> Result<TeamSheet, String> {
    let mut sheet = sheets::build_sheet(world, career, career.club_id, false);
    if sheet.slots.len() < 11 {
        return Err("There is no first eleven to pick.".to_string());
    }
    let mut free: Vec<&Player> = pool.iter().copied().filter(|p| !sheet.starters.iter().any(|s| s.id == p.id)).collect();
    for (slot, starter) in sheet.slots.iter().zip(&mut sheet.starters) {
        if pool.iter().any(|p| p.id == starter.id) {
            continue;
        }
        let best = (0..free.len()).max_by(|&a, &b| slot_rating(free[a], slot.position).total_cmp(&slot_rating(free[b], slot.position)));
        let p = free.swap_remove(best.ok_or("There is no first eleven to pick.")?);
        *starter = sheets::match_player(p, sheets::condition(career, p.id), starter.number);
    }
    Ok(sheet)
}

impl Sides {
    /// Play in the match engine, as in a real match. Nobody is hurt or sent
    /// off, because nothing here may differ from the state of the squad:
    /// a game with an injury or a red card is not shown, but another one.
    pub fn play(self) -> Result<Practice, String> {
        let Sides { home, away, guests, seed } = self;
        for k in 0..12 {
            let cond = MatchConditions {
                pitch_length: PITCH.0,
                pitch_width: PITCH.1,
                weather: Weather::Clear,
                home_advantage: false,
                referee_strictness: 30,
                referee: RefereeStyle::default(),
                pitch: NEUTRAL_PITCH,
                temperature: 14,
                knockout: false,
                seed: seed.wrapping_add(k),
                aggregate: [0; 2],
            };
            let mut m = LiveMatch::new(home.clone(), away.clone(), cond, [false; 2]);
            let played = m.advance(PRACTICE_MINUTES * 60.0);
            let spoilt = played
                .events
                .iter()
                .any(|e| matches!(e.kind, EventKind::Injury { .. } | EventKind::Red { .. } | EventKind::Yellow { .. } | EventKind::Substitution { .. }));
            if spoilt {
                continue;
            }
            let replay = Replay {
                fps: m.fps(),
                pitch_length: PITCH.0,
                pitch_width: PITCH.1,
                frames: played.frames,
                fine: played.fine,
                frame_len: m.frame_len(),
                slot_players: home.starters.iter().chain(&away.starters).map(|p| p.id).collect(),
                periods: played.periods,
                ball_state: played.ball_state,
                motion: played.motion,
                condition: played.condition,
                moves: played.moves,
                scans: played.scans,
            };
            return Ok(Practice { home, away, guests, replay });
        }
        Err("The practice match was called off.".to_string())
    }
}
