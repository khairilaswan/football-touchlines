//! What the analysts keep from each match beyond the Stat Finder's line-ups
//! and goal minutes: shots, minute-by-minute pressure, every player's
//! numbers, the passing network, defensive actions, set pieces, talks and
//! shouts, Performance Dynamics marks and short 2D clips of the key moments.
//!
//! Everything is stored from the club's own side: index 0 (or `us: true`)
//! is the club, 1 the opponent. Pitch positions are in the acting team's
//! frame (x 0 own goal to 1 opponent's goal). Heat maps and clips are heavy,
//! so only the latest matches keep them.

use serde::{Deserialize, Serialize};

use crate::career::Career;
use crate::date::Date;
use crate::matchsim::analysis::{ActionKind, Phase};
use crate::matchsim::engine::ShoutMark;
use crate::matchsim::{EventKind, MatchOutcome, TeamSheet};
use crate::model::{Id, World};

/// Matches that keep heat maps.
pub const KEEP_HEAT: usize = 12;
/// Matches that keep their clips.
pub const KEEP_CLIPS: usize = 6;
/// Weekly snapshots kept (about three seasons).
pub const KEEP_WEEKS: usize = 160;

const CLIP_BEFORE: f32 = 6.0;
const CLIP_AFTER: f32 = 3.0;
const MAX_CLIPS: usize = 8;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct DShot {
    pub us: bool,
    pub player: Id,
    pub minute: u16,
    pub x: f32,
    pub y: f32,
    pub xg: f32,
    pub on_target: bool,
    pub goal: bool,
    #[serde(default)]
    pub header: bool,
    #[serde(default)]
    pub phase: Phase,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct DPlayer {
    pub id: Id,
    pub us: bool,
    /// Where he lined up ("" for a substitute who came on).
    pub pos: String,
    pub minutes: u16,
    pub rating: f32,
    pub goals: u8,
    pub assists: u8,
    pub touches: u16,
    pub passes: u16,
    pub passes_completed: u16,
    pub tackles: u16,
    pub interceptions: u16,
    pub shots: u16,
    pub xg: f32,
    pub distance: f32,
    pub sprints: u16,
    pub avg_in: (f32, f32),
    pub avg_out: (f32, f32),
    pub yellow: u8,
    pub red: bool,
    pub condition_after: f32,
    pub injured: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct DAction {
    pub us: bool,
    pub player: Id,
    pub minute: u16,
    pub x: f32,
    pub y: f32,
    pub kind: ActionKind,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct DSetPiece {
    pub us: bool,
    /// "corner", "free_kick" or "throw_in".
    pub kind: String,
    pub routine: Option<String>,
    pub shot: bool,
    pub goal: bool,
    pub xg: f32,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct DTeam {
    pub possession: f32,
    pub shots: u16,
    pub on_target: u16,
    pub xg: f32,
    pub passes: u16,
    pub passes_completed: u16,
    pub tackles: u16,
    pub fouls: u16,
    pub corners: u16,
    pub zones: [f32; 3],
    pub directions: [u16; 3],
    pub crosses: u16,
    pub cutbacks: u16,
    pub switches: u16,
    pub through_balls: u16,
    pub offsides: u16,
    pub counter_press_wins: u16,
    pub high_turnovers: u16,
    pub build_passes: u16,
    /// Share of the final-third time (percent).
    pub field_tilt: f32,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct DHeat {
    /// Team heat maps with and without the ball: [us, them].
    pub team_in: [Vec<u16>; 2],
    pub team_out: [Vec<u16>; 2],
    /// Each of our players: (id, with the ball, without it).
    pub players: Vec<(Id, Vec<u16>, Vec<u16>)>,
}

/// A shout, a team talk or a word with one player.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct DTalk {
    pub minute: u16,
    /// The tone: "encourage", "praise", "demand_more", "fire_up", "calm_down", "focus".
    pub tone: String,
    pub player: Option<Id>,
    pub team_talk: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct DPds {
    pub minute: u16,
    pub us: bool,
    pub player: Id,
    pub kind: crate::pds::Kind,
    pub on: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct DClip {
    pub label: String,
    pub minute: u16,
    pub us: bool,
    /// Index into `shots` when the moment was a shot.
    pub shot: Option<usize>,
    pub frames: Vec<i16>,
    pub key_frame: usize,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct DClips {
    pub fps: f32,
    pub frame_len: usize,
    pub pitch_length: f32,
    pub pitch_width: f32,
    /// We were the home side (slots 0 to 10).
    pub home: bool,
    pub home_colour: String,
    pub away_colour: String,
    pub clips: Vec<DClip>,
}

/// Everything the analysts keep from one match.
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct MatchDetail {
    pub shots: Vec<DShot>,
    /// Seconds each minute: [our ball, their ball, our final third, their final third].
    pub minutes: Vec<[f32; 4]>,
    pub players: Vec<DPlayer>,
    pub network: Vec<(Id, Id, u16)>,
    pub opp_network: Vec<(Id, Id, u16)>,
    pub actions: Vec<DAction>,
    pub set_pieces: Vec<DSetPiece>,
    pub teams: [DTeam; 2],
    pub heat: Option<DHeat>,
    pub talks: Vec<DTalk>,
    pub pds: Vec<DPds>,
    /// The opponent's substitutions: (minute, off, on).
    pub opp_subs: Vec<(u16, Id, Id)>,
    /// Days since the previous match (None for the first one in the book).
    pub rest_days: Option<u16>,
    /// The saved tactic used, or the shape and style.
    pub tactic: String,
    pub mentality: u8,
    pub opp_mentality: u8,
    pub opp_style: Option<String>,
    pub opp_manager: Option<Id>,
    pub clips: Option<DClips>,
}

impl MatchDetail {
    pub fn player(&self, id: Id) -> Option<&DPlayer> {
        self.players.iter().find(|p| p.id == id)
    }

    /// Passes the side allowed per defensive action in its pressing zone
    /// (PPDA): low means an intense press. `us` is the pressing side.
    pub fn ppda(&self, us: bool) -> Option<f32> {
        let (pressing, building) = if us { (0, 1) } else { (1, 0) };
        let passes = f32::from(self.teams[building].build_passes);
        let acts = self.actions.iter().filter(|a| a.us == (pressing == 0) && a.x >= 0.4).count() as f32;
        (acts > 0.0).then(|| (passes / acts * 10.0).round() / 10.0)
    }
}

/// A weekly snapshot of the squad, for trends.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Snapshot {
    pub date: Date,
    pub season: i32,
    pub fan_mood: i8,
    pub cohesion: u8,
    pub players: Vec<SnapPlayer>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct SnapPlayer {
    pub id: Id,
    pub value: i64,
    pub ability: u8,
    pub potential: u8,
    pub mood: i8,
    pub condition: f32,
}

fn tone(s: &crate::matchsim::engine::Shout) -> String {
    serde_json::to_value(s).ok().and_then(|v| v.as_str().map(str::to_string)).unwrap_or_else(|| format!("{s:?}").to_lowercase())
}

/// The kept match detail. `side` is 0 when the club was at home.
pub(crate) fn build(
    world: &World,
    career: &Career,
    home: &TeamSheet,
    away: &TeamSheet,
    outcome: &MatchOutcome,
    side: u8,
    talks: &[ShoutMark],
) -> Option<MatchDetail> {
    let a = outcome.analysis.as_deref()?;
    let s = usize::from(side);
    let us = |team: u8| team == side;
    let (our_sheet, their_sheet) = if side == 0 { (home, away) } else { (away, home) };
    let our_club = our_sheet.club_id;
    let opp = their_sheet.club_id;

    let shots: Vec<DShot> = a
        .shots
        .iter()
        .map(|r| DShot {
            us: us(r.team),
            player: r.player,
            minute: r.minute,
            x: r.x,
            y: r.y,
            xg: (r.xg * 1000.0).round() / 1000.0,
            on_target: r.on_target,
            goal: r.goal,
            header: r.header,
            phase: r.phase,
        })
        .collect();
    let minutes = a
        .minutes
        .iter()
        .map(|m| {
            let r = |v: f32| (v * 10.0).round() / 10.0;
            [r(m.ball[s]), r(m.ball[1 - s]), r(m.final_third[s]), r(m.final_third[1 - s])]
        })
        .collect();
    let pos_of = |sheet: &TeamSheet, id: Id| -> String {
        sheet.starters.iter().position(|m| m.id == id).and_then(|i| sheet.slots.get(i)).map(|sl| format!("{:?}", sl.position)).unwrap_or_default()
    };
    let mut players: Vec<DPlayer> = Vec::new();
    for l in &outcome.players {
        if l.minutes == 0 {
            continue;
        }
        let pa = a.players.iter().find(|p| p.id == l.id);
        let sheet = if us(l.team) { our_sheet } else { their_sheet };
        players.push(DPlayer {
            id: l.id,
            us: us(l.team),
            pos: pos_of(sheet, l.id),
            minutes: l.minutes,
            rating: l.rating,
            goals: l.goals,
            assists: l.assists,
            touches: pa.map(|p| p.touches).unwrap_or(0),
            passes: pa.map(|p| p.passes).unwrap_or(0),
            passes_completed: pa.map(|p| p.passes_completed).unwrap_or(0),
            tackles: pa.map(|p| p.tackles).unwrap_or(0),
            interceptions: pa.map(|p| p.interceptions).unwrap_or(0),
            shots: pa.map(|p| p.shots).unwrap_or(0),
            xg: pa.map(|p| p.xg).unwrap_or(0.0),
            distance: pa.map(|p| p.distance).unwrap_or(0.0),
            sprints: pa.map(|p| p.sprints).unwrap_or(0),
            avg_in: pa.map(|p| p.avg_in).unwrap_or_default(),
            avg_out: pa.map(|p| p.avg_out).unwrap_or_default(),
            yellow: l.yellow,
            red: l.red,
            condition_after: (l.condition_after * 100.0).round() / 100.0,
            injured: l.injury_days.is_some(),
        });
    }
    let actions = a.actions.iter().map(|r| DAction { us: us(r.team), player: r.player, minute: r.minute, x: r.x, y: r.y, kind: r.kind }).collect();
    let set_pieces = a
        .set_pieces
        .iter()
        .map(|r| DSetPiece {
            us: us(r.team),
            kind: serde_json::to_value(r.kind).ok().and_then(|v| v.as_str().map(str::to_string)).unwrap_or_default(),
            routine: r.routine.clone(),
            shot: r.shot,
            goal: r.goal,
            xg: (r.xg * 100.0).round() / 100.0,
        })
        .collect();
    let team = |t: usize| {
        let st = &outcome.stats[t];
        let ta = &a.teams[t];
        DTeam {
            possession: st.possession,
            shots: st.shots,
            on_target: st.on_target,
            xg: st.xg,
            passes: st.passes,
            passes_completed: st.passes_completed,
            tackles: st.tackles,
            fouls: st.fouls,
            corners: st.corners,
            zones: ta.zones,
            directions: ta.directions,
            crosses: ta.crosses,
            cutbacks: ta.cutbacks,
            switches: ta.switches,
            through_balls: ta.through_balls,
            offsides: ta.offsides,
            counter_press_wins: ta.counter_press_wins,
            high_turnovers: ta.high_turnovers,
            build_passes: ta.build_passes,
            field_tilt: if t == 0 { a.field_tilt } else { 100.0 - a.field_tilt },
        }
    };
    let heat = DHeat {
        team_in: [a.teams[s].heat_in.clone(), a.teams[1 - s].heat_in.clone()],
        team_out: [a.teams[s].heat_out.clone(), a.teams[1 - s].heat_out.clone()],
        players: a.players.iter().filter(|p| p.team == side).map(|p| (p.id, p.heat_in.clone(), p.heat_out.clone())).collect(),
    };
    let fps = outcome.replay.as_ref().map(|r| r.fps).unwrap_or(10.0);
    let minute_of = |frame: u32| -> u16 {
        if let Some(r) = outcome.replay.as_ref() {
            if let Some(p) = r.periods.iter().rev().find(|p| p.frame <= frame) {
                return p.start_minute + ((frame - p.frame) as f32 / fps / 60.0) as u16;
            }
        }
        (frame as f32 / fps / 60.0) as u16
    };
    let talks = talks
        .iter()
        .filter(|t| t.team == side)
        .map(|t| DTalk { minute: minute_of(t.frame), tone: tone(&t.shout), player: t.player, team_talk: t.team_talk })
        .collect();
    let pds = outcome.pds.iter().map(|m| DPds { minute: m.minute, us: us(m.team), player: m.player, kind: m.kind, on: m.on }).collect();
    let opp_subs = outcome
        .events
        .iter()
        .filter_map(|e| match &e.kind {
            EventKind::Substitution { off, on } if !us(e.team) => Some((e.minute, *off, *on)),
            _ => None,
        })
        .collect();
    let rest_days = super::ours(career).filter(|m| m.date < career.date).map(|m| m.date).max().map(|d| (career.date.to_days() - d.to_days()).max(0) as u16);
    let cs = career.clubs.get(&our_club);
    let tactic = cs.and_then(|c| c.saved_tactics.iter().find(|t| t.tactic == c.tactic).map(|t| t.name.clone())).unwrap_or_else(|| {
        match cs.and_then(|c| c.tactic.style.clone()) {
            Some(st) => format!("{} {}", our_sheet.formation, st),
            None => our_sheet.formation.clone(),
        }
    });
    let opp_style = career.clubs.get(&opp).and_then(|c| c.tactic.style.clone());
    let opp_manager = world.staff.iter().find(|st| st.club_id == Some(opp) && st.role == crate::model::StaffRole::Manager).map(|st| st.id);
    let clips = cut_clips(outcome, side, home, away, &shots);

    Some(MatchDetail {
        shots,
        minutes,
        players,
        network: a.teams[s].network.clone(),
        opp_network: a.teams[1 - s].network.clone(),
        actions,
        set_pieces,
        teams: [team(s), team(1 - s)],
        heat: Some(heat),
        talks,
        pds,
        opp_subs,
        rest_days,
        tactic,
        mentality: our_sheet.instructions.mentality,
        opp_mentality: their_sheet.instructions.mentality,
        opp_style,
        opp_manager,
        clips,
    })
}

/// The key moments as short 2D clips: goals, big chances and saves.
fn cut_clips(outcome: &MatchOutcome, side: u8, home: &TeamSheet, away: &TeamSheet, shots: &[DShot]) -> Option<DClips> {
    let r = outcome.replay.as_ref()?;
    let fl = r.frame_len.max(1);
    let total = r.frames.len() / fl;
    if total == 0 {
        return None;
    }
    let fps = r.fps;
    // (frame, minute, label, us, priority, shot index)
    let mut moments: Vec<(u32, u16, String, bool, u8, Option<usize>)> = Vec::new();
    let shot_of = |team: u8, player: Id, minute: u16| shots.iter().position(|s| s.us == (team == side) && s.player == player && s.minute.abs_diff(minute) <= 1);
    for e in &outcome.events {
        if e.team > 1 {
            continue;
        }
        let ours = e.team == side;
        match &e.kind {
            EventKind::Goal { scorer, own_goal, penalty, .. } => {
                let label = if *own_goal {
                    "Own goal".to_string()
                } else if *penalty {
                    "Penalty goal".to_string()
                } else {
                    "Goal".to_string()
                };
                moments.push((e.frame, e.minute, label, ours, 0, shot_of(e.team, *scorer, e.minute)));
            }
            EventKind::Shot { player, xg, on_target } if *xg >= 0.18 => {
                let label = if *on_target { "Big chance saved" } else { "Big chance missed" };
                moments.push((e.frame, e.minute, label.to_string(), ours, 1, shot_of(e.team, *player, e.minute)));
            }
            EventKind::Red { .. } => moments.push((e.frame, e.minute, "Red card".into(), ours, 2, None)),
            _ => {}
        }
    }
    moments.sort_by_key(|m| (m.4, m.0));
    let mut chosen: Vec<(u32, u16, String, bool, u8, Option<usize>)> = Vec::new();
    for m in moments {
        if chosen.iter().any(|c| (i64::from(c.0) - i64::from(m.0)).abs() < (fps * 8.0) as i64) {
            continue;
        }
        chosen.push(m);
        if chosen.len() >= MAX_CLIPS {
            break;
        }
    }
    chosen.sort_by_key(|m| m.0);
    let clips = chosen
        .into_iter()
        .filter(|m| (m.0 as usize) < total)
        .map(|(frame, minute, label, us, _, shot)| {
            let start = (frame as i64 - (CLIP_BEFORE * fps) as i64).max(0) as usize;
            let end = ((frame as usize) + (CLIP_AFTER * fps) as usize).min(total);
            DClip { label, minute, us, shot, frames: r.frames[start * fl..end * fl].to_vec(), key_frame: frame as usize - start }
        })
        .collect();
    Some(DClips {
        fps,
        frame_len: fl,
        pitch_length: r.pitch_length,
        pitch_width: r.pitch_width,
        home: side == 0,
        home_colour: home.kit_primary.clone(),
        away_colour: away.kit_primary.clone(),
        clips,
    })
}

/// Drops heat maps and clips from older matches.
pub(crate) fn prune(career: &mut Career) {
    let club = career.club_id;
    let mut seen = 0usize;
    for m in career.statlab.matches.iter_mut().rev().filter(|m| m.club_id == club) {
        if let Some(d) = m.detail.as_mut() {
            seen += 1;
            if seen > KEEP_HEAT {
                d.heat = None;
            }
            if seen > KEEP_CLIPS {
                d.clips = None;
            }
        }
    }
}

/// Once a week: values, ability, moods and the fans, for trend lines.
pub(crate) fn weekly(world: &World, career: &mut Career) {
    let club = career.club_id;
    let players = world
        .players
        .iter()
        .filter(|p| p.club_id == Some(club))
        .map(|p| SnapPlayer {
            id: p.id,
            value: p.value,
            ability: p.ability,
            potential: p.hidden.potential,
            mood: career.talk.mood(p.id),
            condition: career.players.get(&p.id).map(|s| (s.condition * 100.0).round() / 100.0).unwrap_or(1.0),
        })
        .collect();
    let cohesion = career.dynamics.weeks.last().map(|w| w.cohesion).unwrap_or(50);
    let snap = Snapshot { date: career.date, season: career.season.year, fan_mood: career.kickfeed.fan_mood, cohesion, players };
    let weeks = &mut career.statlab.weeks;
    weeks.push(snap);
    if weeks.len() > KEEP_WEEKS {
        let n = weeks.len() - KEEP_WEEKS;
        weeks.drain(0..n);
    }
    if career.statlab.weeks.len() % 2 == 0 {
        watch_values(world, career);
    }
}

/// Points kept per watched player (about a year and a half, every other week).
pub const KEEP_WATCHED: usize = 40;
/// Players watched at most.
const MAX_WATCHED: usize = 400;

/// Records the market value of the players the club is watching from
/// outside: its shortlist, its scouts' reports and its live deals.
pub(crate) fn watch_values(world: &World, career: &mut Career) {
    let club = career.club_id;
    let mut ids: Vec<Id> = career.market.shortlist.clone();
    ids.extend(career.market.deals.iter().map(|d| d.player_id));
    ids.extend(career.recruit.reports.iter().rev().map(|r| r.player_id));
    let mut seen = std::collections::BTreeSet::new();
    ids.retain(|id| seen.insert(*id));
    ids.truncate(MAX_WATCHED);
    let date = career.date;
    let log = &mut career.statlab.watched;
    log.retain(|id, _| seen.contains(id));
    for id in ids {
        let Some(p) = world.player(id) else { continue };
        if p.club_id == Some(club) {
            continue;
        }
        let v = log.entry(id).or_default();
        if v.last().is_some_and(|(d, _)| *d == date) {
            continue;
        }
        v.push((date, p.value));
        if v.len() > KEEP_WATCHED {
            v.remove(0);
        }
    }
}
