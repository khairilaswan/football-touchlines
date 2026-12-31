//! The player's match, played live: the engine runs a little at a time so the
//! manager can make substitutions, change tactics and shout from the
//! touchline, while the day's other scores come in.

use serde::{Deserialize, Serialize};

use super::{conclude_fixture, finish_matchday, other_fixtures_today, prepare_fixture, Career, PlayedMatch, Prepared};
use crate::matchsim::engine::{LiveChunk, LiveMatch, LiveSnapshot, MatchCommand, Shout};
use crate::matchsim::{self, EventKind, MatchOutcome, TeamSheet, Weather};
use crate::model::{Id, World};
use crate::pack::Pack;

/// A match in progress. Lives in memory only; leaving the app mid-match
/// simply replays it from kick-off next time (the seed is fixed).
pub struct LiveSession {
    prep: Prepared,
    live: LiveMatch,
    /// 0 when the player's club is at home, 1 away.
    side: usize,
    /// Whether the player may change things (manager seat).
    controls: bool,
    others: Vec<(Prepared, MatchOutcome)>,
    /// Talks given after the final whistle: (player, or everyone who played
    /// when `None`; mood change), applied when the match is wrapped up.
    post_talks: Vec<(Option<Id>, i32)>,
    /// How much more each dressing-room audience will listen to, by
    /// "phase:audience"; filled on first use.
    patience: std::collections::HashMap<String, i32>,
    /// Breaks at which someone else has already spoken to the team.
    guests: Vec<(super::teamtalk::Phase, u8)>,
    /// Players singled out by name in a team talk, per break.
    singled: Vec<(super::teamtalk::Phase, u8, Id)>,
    /// Other mood changes after the final whistle (someone else's speech,
    /// talking on too long), applied with the talks.
    post_moods: Vec<(Option<Id>, i32)>,
    /// What words have done to men who are not on the pitch. They take it
    /// with them if they come on.
    lifts: std::collections::HashMap<Id, f32>,
    /// How far AI-led talks have moved each thing at each break, by
    /// "period:what"; the per-break caps are measured against it.
    led: std::collections::HashMap<String, f32>,
    /// What kind of match this is, in words ("a friendly (...)", "a cup
    /// tie in the ..."), for everyone who talks about it.
    occasion: String,
    /// Colour commentary lines already used in this match.
    colour_said: Vec<String>,
    /// What the manager did at the final whistle, applied when the match
    /// is wrapped up (see `whistle`).
    whistle: Vec<super::whistle::Done>,
    /// The manager's touchline record in this match: warnings, cards,
    /// confrontations (see `confront`).
    pub(crate) conversations: super::sideline::Conversations,
    touch: super::confront::Touch,
    /// Whether the manager made it to the ground on time, arrived late, or missed kick-off.
    presence: super::agenda::MatchdayPresence,
    /// True once the manager is at the ground (false while absent or before a late arrival).
    arrived: bool,
    /// Snapshot history recorded at kick-off and after each advance(), for playback-accurate queries.
    snaps: Vec<LiveSnapshot>,
    /// Match replay frames per match second.
    fps: f32,
}

/// Another match today, revealed minute by minute in the scores ticker.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct OtherMatch {
    pub fixture_id: u32,
    pub competition_id: Id,
    pub competition: String,
    pub home_id: Id,
    pub away_id: Id,
    pub home: String,
    pub away: String,
    /// (minute, team) of each goal, in order.
    pub goals: Vec<(u16, u8)>,
    pub penalties: Option<(u8, u8)>,
    /// Kick-off, "17:30".
    #[serde(default)]
    pub kickoff: String,
    /// Minutes on the clock between this match's kick-off and the user's
    /// (positive: it started earlier), so the ticker shows it as of now.
    #[serde(default)]
    pub offset: i32,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct LiveStart {
    #[serde(default)]
    pub visuals: Option<super::MatchVisuals>,
    pub fixture_id: u32,
    pub competition_id: Id,
    pub competition: String,
    /// Whether the competition has a league table (for the live table).
    pub league: bool,
    pub home: TeamSheet,
    pub away: TeamSheet,
    pub side: u8,
    pub controls: bool,
    pub stadium: String,
    #[serde(default)]
    pub attendance: u32,
    #[serde(default)]
    pub away_attendance: u32,
    pub weather: Weather,
    /// Weather, pitch, temperature and the referee.
    pub conditions: super::extra::conditions::Conditions,
    pub fps: f32,
    pub frame_len: usize,
    pub pitch_length: f32,
    pub pitch_width: f32,
    /// Player id in each of the 22 replay slots at kick-off.
    pub slot_players: Vec<Id>,
    pub others: Vec<OtherMatch>,
    pub snapshot: LiveSnapshot,
    /// The manager is serving a touchline ban: he watches from the stands.
    #[serde(default)]
    pub touchline_ban: bool,
    /// Manager matchday presence from the diary (at ground, late, or absent).
    #[serde(default)]
    pub presence: super::agenda::MatchdayPresence,
    /// Match atmosphere intensity: "normal", "heated", "electric", or "cauldron".
    #[serde(default)]
    pub atmosphere: String,
    /// Short note explaining why the ground is buzzing (e.g. "Local derby", "Cup Final").
    #[serde(default)]
    pub atmosphere_note: Option<String>,
    /// Assistant manager / tactical advisor name for pre-match team news notes.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub assistant_name: Option<String>,
}

/// Kicks off today's match for the player's club.
pub fn start(world: &World, career: &Career) -> Result<(LiveSession, LiveStart), String> {
    let idx = career
        .season
        .fixtures
        .iter()
        .position(|f| f.date == career.date && f.result.is_none() && (f.home == career.club_id || f.away == career.club_id))
        .ok_or("no match today")?;
    let prep = prepare_fixture(world, career, idx);
    let fixture = career.season.fixtures[idx].clone();
    let side = usize::from(fixture.away == career.club_id);
    let controls = career.manages(career.club_id);
    let manual = prep.manual;

    let comp_name = |id: Id| world.competitions.iter().find(|c| c.id == id).map(|c| c.name.clone()).unwrap_or_default();
    let club_name = |id: Id| world.club(id).map(|c| c.short_name.clone()).unwrap_or_default();
    let other_indices = other_fixtures_today(career);
    let others: Vec<(Prepared, MatchOutcome)> = crate::model::squad_index::with(world, || {
        crate::par::map(&other_indices, 2, |&i| {
            let lvl = super::speed::level(world, career, &career.season.fixtures[i]);
            let light = lvl == super::speed::Level::Light;
            let p = super::prepare_fixture_at(world, career, i, light);
            let can_engine = p.home.starters.len() >= 11 && p.away.starters.len() >= 11;
            let outcome = if lvl == super::speed::Level::Engine && can_engine {
                matchsim::engine::simulate_managed(&p.home, &p.away, &p.cond, false, [false, false])
            } else {
                matchsim::quick::simulate(&p.home, &p.away, &p.cond)
            };
            (p, outcome)
        })
    });
    let mut ticker = Vec::with_capacity(others.len());
    for (p, outcome) in &others {
        let f = &career.season.fixtures[p.idx];
        let goals = outcome
            .events
            .iter()
            .filter_map(|e| match e.kind {
                EventKind::Goal { .. } => Some((e.minute, e.team)),
                _ => None,
            })
            .collect();
        ticker.push(OtherMatch {
            fixture_id: f.id,
            competition_id: f.competition_id,
            competition: comp_name(f.competition_id),
            home_id: f.home,
            away_id: f.away,
            home: club_name(f.home),
            away: club_name(f.away),
            goals,
            penalties: outcome.penalties,
            kickoff: super::tv::clock(f.ko()),
            offset: i32::from(career.season.fixtures[idx].ko()) - i32::from(f.ko()),
        });
    }
    // The player's own competition first.
    ticker.sort_by_key(|o| (o.competition_id != fixture.competition_id, o.competition_id, -o.offset, o.fixture_id));

    let mut live = LiveMatch::new(prep.home.clone(), prep.away.clone(), prep.cond.clone(), manual);
    let presence = if controls {
        super::agenda::matchday_presence(world, career, &fixture)
    } else {
        super::agenda::MatchdayPresence::AtGround
    };
    let absent = matches!(presence, super::agenda::MatchdayPresence::Absent { .. });
    let arrived = matches!(presence, super::agenda::MatchdayPresence::AtGround);
    if controls && !arrived {
        let _ = live.command(side, MatchCommand::Delegate { on: true });
    }
    let controls = controls && !absent;
    let banned = controls && super::confront::banned_today(career, fixture.kind);
    let is_derby = world.club(fixture.home).is_some_and(|c| c.rival_ids.contains(&fixture.away))
        || world.club(fixture.away).is_some_and(|c| c.rival_ids.contains(&fixture.home));
    let round_lc = fixture.round_name.to_ascii_lowercase();
    let is_final = round_lc.contains("final") && !round_lc.contains("quarter") && !round_lc.contains("semi");
    let is_semi = round_lc.contains("semi");
    let abroad = career.season.euro.iter().find(|e| e.competition_id == fixture.competition_id);
    let is_euro = abroad.is_some();
    let (atmosphere, atmosphere_note) = if is_final {
        ("cauldron".to_string(), Some("Cup Final atmosphere — deafening noise from both ends".to_string()))
    } else if is_derby {
        ("cauldron".to_string(), Some("Fierce derby rivalry — the stadium is a cauldron".to_string()))
    } else if is_euro && (fixture.knockout || is_semi) {
        ("electric".to_string(), Some(if abroad.is_some_and(|e| e.european()) { "European knockout night under the lights" } else { "Continental knockout night under the lights" }.to_string()))
    } else if is_semi {
        ("electric".to_string(), Some("Semi-final tension fills the ground".to_string()))
    } else if is_euro {
        ("heated".to_string(), Some("Continental night atmosphere".to_string()))
    } else if fixture.kind == super::FixtureKind::Friendly {
        ("normal".to_string(), Some("Relaxed pre-season friendly atmosphere".to_string()))
    } else {
        let cap = world.club(fixture.home).and_then(|c| world.stadium(c.stadium_id)).map(|s| s.available()).unwrap_or(10_000).max(1);
        let fill = prep.attendance as f32 / cap as f32;
        let home_is_us = fixture.home == career.club_id;
        let fan_mood = if home_is_us { career.kickfeed.fan_mood } else { 0 };
        let credit = if home_is_us { super::supporters::credit_in_the_bank(career, career.club_id) } else { 0 };
        if home_is_us && (fan_mood >= 55 || (fan_mood >= 30 && credit >= 15)) && fill >= 0.80 {
            ("electric".to_string(), Some("The stands are rocking — supporters are firmly behind the side".to_string()))
        } else if home_is_us && fan_mood <= -50 {
            ("heated".to_string(), Some("Restless, unforgiving home crowd — pressure is high from the stands".to_string()))
        } else if fill >= 0.92 {
            let note = if home_is_us {
                "Packed house — lively home support".to_string()
            } else {
                format!("Packed house — lively {} support", prep.home.short_name)
            };
            ("heated".to_string(), Some(note))
        } else {
            ("normal".to_string(), None)
        }
    };
    let assistant_name = world
        .club_staff(career.club_id)
        .find(|s| s.role == crate::model::StaffRole::AssistantManager)
        .or_else(|| super::tactics_lab::tactical_advisor(world, career.club_id).0)
        .map(|s| s.person.full_name());
    let start = LiveStart {
        visuals: Some(prep.visuals(world, career, &fixture)),
        fixture_id: fixture.id,
        competition_id: fixture.competition_id,
        competition: if fixture.kind == super::FixtureKind::Friendly { "Friendly".to_string() } else { comp_name(fixture.competition_id) },
        league: world.competitions.iter().any(|c| c.id == fixture.competition_id && c.kind == crate::model::CompetitionKind::League),
        home: prep.home.clone(),
        away: prep.away.clone(),
        side: side as u8,
        controls,
        stadium: prep.stadium.clone(),
        attendance: prep.attendance,
        away_attendance: prep.away_attendance,
        weather: prep.weather,
        conditions: prep.conditions.clone(),
        fps: live.fps(),
        frame_len: live.frame_len(),
        pitch_length: prep.cond.pitch_length,
        pitch_width: prep.cond.pitch_width,
        slot_players: prep.home.starters.iter().chain(&prep.away.starters).map(|p| p.id).collect(),
        others: ticker,
        snapshot: live.snapshot(),
        touchline_ban: banned,
        presence: presence.clone(),
        atmosphere,
        atmosphere_note,
        assistant_name,
    };
    Ok((
        LiveSession {
            prep,
            live,
            side,
            controls,
            others,
            post_talks: Vec::new(),
            patience: Default::default(),
            guests: Vec::new(),
            singled: Vec::new(),
            post_moods: Vec::new(),
            lifts: std::collections::HashMap::new(),
            led: Default::default(),
            occasion: fixture.occasion(world),
            colour_said: Vec::new(),
            whistle: Vec::new(),
            conversations: Default::default(),
            touch: super::confront::Touch { banned, ..Default::default() },
            presence,
            arrived,
            snaps: vec![start.snapshot.clone()],
            fps: start.fps,
        },
        start,
    ))
}

impl LiveSession {
    pub fn advance(&mut self, seconds: f32) -> LiveChunk {
        let chunk = self.live.advance(seconds);
        if !self.arrived {
            if let super::agenda::MatchdayPresence::Late { minutes, .. } = &self.presence {
                if self.live.snapshot().minute >= *minutes {
                    self.arrived = true;
                    let _ = self.live.command(self.side, MatchCommand::Delegate { on: false });
                }
            }
        }
        self.snaps.push(chunk.snapshot.clone());
        if self.snaps.len() > 600 {
            self.snaps.remove(1);
        }
        chunk
    }

    pub fn presence(&self) -> &super::agenda::MatchdayPresence {
        &self.presence
    }

    /// The analysis so far, for the touchline's analysis view.
    pub fn analysis(&self) -> super::tactics_lab::AnalysisView {
        let [home, away] = self.live.sheets();
        let snap = self.live.snapshot();
        let club = if self.side == 0 { home.club_id } else { away.club_id };
        super::tactics_lab::analysis_view(home, away, snap.score, &self.live.analysis(), club)
    }

    pub(crate) fn presence_guard(&self) -> Result<(), String> {
        match &self.presence {
            super::agenda::MatchdayPresence::Absent { .. } => {
                Err("You are not at the ground — your assistant is in charge of the match.".into())
            }
            super::agenda::MatchdayPresence::Late { minutes, .. } if !self.arrived => Err(format!(
                "You have not arrived at the ground yet (expected around minute {minutes}) — your assistant is running the touchline."
            )),
            _ => Ok(()),
        }
    }

    pub fn command(&mut self, cmd: MatchCommand) -> Result<(String, LiveSnapshot), String> {
        self.presence_guard()?;
        if !self.controls {
            return Err("only the manager can change things during the match".into());
        }
        if matches!(cmd, MatchCommand::Shout { .. } | MatchCommand::Brief { .. } | MatchCommand::Grate { .. }) {
            if let Some(why) = super::confront::voice_blocked(self, false) {
                return Err(why);
            }
        }
        // As the match engine takes them.
        let words: Vec<(Id, f32)> = match &cmd {
            MatchCommand::Brief { player, lift, .. } => vec![(*player, lift.clamp(-0.5, 0.6))],
            MatchCommand::Grate { player: Some(player) } => vec![(*player, -0.1)],
            MatchCommand::Verdict { players, .. } => {
                let power = self.live.sheets()[self.side].pds.talk_power.clamp(0.5, 1.5);
                players.iter().map(|&(id, d)| (id, d.clamp(-1.0, 1.0) * power)).collect()
            }
            _ => Vec::new(),
        };
        let line = self.live.command(self.side, cmd)?;
        // A delayed conversational order cannot supersede a newer change.
        self.conversations.changed();
        let snap = self.live.snapshot();
        for (id, d) in words {
            if d.is_finite() && !snap.players.iter().any(|p| p.id == id && p.on_pitch) {
                let lift = self.lifts.entry(id).or_default();
                *lift = (*lift + d).clamp(-0.6, 0.7);
            }
        }
        Ok((line, snap))
    }

    /// How everybody in the manager's matchday squad feels after what has
    /// been said today, -1 to 1: the mood of the team, his own, and what was
    /// said after the final whistle. For the view of the dressing room; the
    /// match itself never reads it.
    pub fn feelings(&self) -> Vec<(Id, f32)> {
        let snap = self.live.snapshot();
        let sheet = &self.live.sheets()[self.side];
        let mine = |id: Id| snap.players.iter().find(|p| p.id == id && usize::from(p.team) == self.side);
        let mut ids: Vec<Id> = snap.players.iter().filter(|p| usize::from(p.team) == self.side).map(|p| p.id).collect();
        for p in sheet.starters.iter().chain(&sheet.bench) {
            if !ids.contains(&p.id) {
                ids.push(p.id);
            }
        }
        ids.into_iter()
            .map(|id| {
                let me = mine(id);
                let own = match me {
                    Some(p) if p.on_pitch => p.mood,
                    Some(p) => p.mood + self.lifts.get(&id).copied().unwrap_or(0.0),
                    None => self.lifts.get(&id).copied().unwrap_or(0.0),
                };
                // Words to the team after the match only count for those who played: see `finish`.
                let played = me.is_some_and(|p| p.minutes > 0);
                let after: i32 = self
                    .post_talks
                    .iter()
                    .chain(&self.post_moods)
                    .filter(|(who, _)| if who.is_none() { played } else { *who == Some(id) })
                    .map(|(_, d)| d)
                    .sum();
                (id, (snap.mood[self.side] + own + after as f32 / 10.0).clamp(-1.0, 1.0))
            })
            .collect()
    }

    /// The manager's touchline record in this match.
    pub fn touch(&self) -> &super::confront::Touch {
        &self.touch
    }

    pub(crate) fn touch_mut(&mut self) -> &mut super::confront::Touch {
        &mut self.touch
    }

    /// Logs a touchline yellow/red card for the human manager into match stats and ticker.
    pub(crate) fn record_manager_card(&mut self, red: bool, manager_name: &str) {
        self.live.record_manager_card(self.side, red, manager_name);
    }

    /// A touchline moment moves a side's mood, fire and focus (already
    /// capped); `team` 0 home, 1 away.
    pub(crate) fn nudge(&mut self, team: usize, change: [f32; 3]) -> Result<(), String> {
        self.presence_guard()?;
        if !self.controls {
            return Err("only the manager can change things during the match".into());
        }
        self.live.command(team, super::confront::nudge_command(change)).map(|_| ())
    }

    /// 0 when the player's club is at home, 1 away.
    pub fn side(&self) -> usize {
        self.side
    }

    pub fn sheets(&self) -> &[TeamSheet; 2] {
        self.live.sheets()
    }

    pub fn snapshot(&self) -> LiveSnapshot {
        self.live.snapshot()
    }

    /// Events revealed up to `at_frame` (or all events when `None`).
    pub fn events_until(&self, at_frame: Option<u32>) -> Vec<crate::matchsim::MatchEvent> {
        match at_frame {
            None => self.live.events().to_vec(),
            Some(f) => self.live.events().iter().filter(|e| e.frame <= f).cloned().collect(),
        }
    }

    /// A snapshot as of playback frame `at_frame` (or the live frontier when `None`).
    /// Recomputes score, clock, shots, xG, cards, and player tallies from revealed
    /// events so lookahead pre-simulation never spoils unplayed highlights.
    pub fn snapshot_at(&self, at_frame: Option<u32>) -> LiveSnapshot {
        let live = self.live.snapshot();
        let Some(f) = at_frame else {
            return live;
        };
        if f >= live.frame {
            return live;
        }
        let mut prev = self.snaps.first().unwrap_or(&live);
        let mut next: Option<&LiveSnapshot> = None;
        for s in &self.snaps {
            if s.frame <= f {
                prev = s;
            } else {
                next = Some(s);
                break;
            }
        }
        let mut snap = prev.clone();
        snap.frame = f;
        if self.fps > 0.0 && f > prev.frame {
            let extra_min = ((f - prev.frame) as f32 / self.fps / 60.0).floor() as u16;
            let mut est = prev.minute.saturating_add(extra_min);
            if let Some(n) = next.filter(|n| n.period == prev.period) {
                est = est.min(n.minute);
            }
            snap.minute = est.min(live.minute);
        }
        let mut score = [0u8; 2];
        let mut shots = [0u16; 2];
        let mut on_target = [0u16; 2];
        let mut xg = [0.0f32; 2];
        let mut yellow = [0u16; 2];
        let mut red = [0u16; 2];
        for p in &mut snap.players {
            p.goals = 0;
            p.assists = 0;
            p.yellow = 0;
            p.red = false;
            p.injured = false;
        }
        for e in self.live.events().iter().filter(|e| e.frame <= f) {
            let t = usize::from(e.team);
            match &e.kind {
                EventKind::Goal { scorer, assist, own_goal, .. } => {
                    if t < 2 {
                        score[t] = score[t].saturating_add(1);
                    }
                    if !own_goal {
                        if let Some(p) = snap.players.iter_mut().find(|p| p.id == *scorer) {
                            p.goals = p.goals.saturating_add(1);
                        }
                        if let Some(aid) = assist {
                            if let Some(p) = snap.players.iter_mut().find(|p| p.id == *aid) {
                                p.assists = p.assists.saturating_add(1);
                            }
                        }
                    }
                }
                EventKind::Shot { on_target: ot, xg: sxg, .. } => {
                    if t < 2 {
                        shots[t] = shots[t].saturating_add(1);
                        if *ot {
                            on_target[t] = on_target[t].saturating_add(1);
                        }
                        xg[t] += *sxg;
                    }
                }
                EventKind::Yellow { player } => {
                    if t < 2 {
                        yellow[t] = yellow[t].saturating_add(1);
                    }
                    if let Some(p) = snap.players.iter_mut().find(|p| p.id == *player) {
                        p.yellow = p.yellow.saturating_add(1).min(2);
                    }
                }
                EventKind::Red { player } => {
                    if t < 2 {
                        red[t] = red[t].saturating_add(1);
                    }
                    if let Some(p) = snap.players.iter_mut().find(|p| p.id == *player) {
                        p.red = true;
                        p.on_pitch = false;
                    }
                }
                EventKind::Injury { player } => {
                    if let Some(p) = snap.players.iter_mut().find(|p| p.id == *player) {
                        p.injured = true;
                    }
                }
                _ => {}
            }
        }
        snap.score = score;
        for t in 0..2 {
            snap.stats[t].shots = shots[t];
            snap.stats[t].on_target = on_target[t];
            snap.stats[t].xg = (xg[t] * 100.0).round() / 100.0;
            snap.stats[t].yellow = yellow[t];
            snap.stats[t].red = red[t];
        }
        snap
    }

    /// Goals, cards, injuries and changes so far.
    pub fn events(&self) -> &[crate::matchsim::MatchEvent] {
        self.live.events()
    }

    /// What kind of match this is, in words for prompts and lines: "a
    /// friendly (...)", "a league match in the ...", "a cup tie in the ...".
    pub fn occasion(&self) -> &str {
        &self.occasion
    }

    /// One prompt line saying what kind of match this is, so nobody calls a
    /// friendly a cup tie.
    pub fn occasion_line(&self) -> String {
        format!("This match is {}. Describe it only as that.", self.occasion)
    }

    /// Colour commentary lines used so far in this match.
    pub fn colour_said(&self) -> &[String] {
        &self.colour_said
    }

    /// Remembers colour commentary lines (the last 24).
    pub fn note_colour(&mut self, lines: impl IntoIterator<Item = String>) {
        self.colour_said.extend(lines);
        let n = self.colour_said.len();
        if n > 24 {
            self.colour_said.drain(..n - 24);
        }
    }

    pub fn stadium(&self) -> &str {
        &self.prep.stadium
    }

    pub fn weather(&self) -> Weather {
        self.prep.weather
    }

    pub fn finished(&self) -> bool {
        self.live.finished()
    }

    /// A talk after the final whistle, to the whole team or one player. It
    /// changes moods in the career once the match is wrapped up; one talk to
    /// the team and one to each player.
    pub fn post_talk(&mut self, shout: Shout, player: Option<Id>) -> Result<String, String> {
        if matches!(self.presence, super::agenda::MatchdayPresence::Absent { .. }) {
            return Err("You are not at the ground — your assistant handles the dressing room.".into());
        }
        if !self.controls {
            return Err("only the manager gives the team talk".into());
        }
        if !self.live.finished() {
            return Err("the match is not over yet".into());
        }
        if self.post_talks.iter().any(|(p, _)| *p == player) {
            return Err(if player.is_some() { "you have already spoken to that player" } else { "you have already given the team talk" }.into());
        }
        let snap = self.live.snapshot();
        let diff = i32::from(snap.score[self.side]) - i32::from(snap.score[1 - self.side]);
        let rating = match player {
            Some(p) => {
                snap.players.iter().find(|x| x.id == p && usize::from(x.team) == self.side).map(|x| x.rating).ok_or("that player is not in your squad today")?
            }
            None => 6.8,
        };
        let (delta, line) = super::teamtalk::after_match(shout, diff, rating, player.is_some());
        self.post_talks.push((player, delta));
        Ok(line.to_string())
    }

    /// Spends `cost` of an audience's patience (starting from `start` the
    /// first time). Returns what was left before and after.
    pub fn listen(&mut self, key: &str, start: i32, cost: i32) -> (i32, i32) {
        // Each break has its own talk (half time, before extra time).
        let key = format!("{}:{key}", self.period());
        let left = self.patience.entry(key).or_insert(start);
        let before = *left;
        *left = (*left - cost).max(0);
        (before, *left)
    }

    /// Patience left for an audience, if it has been spoken to.
    pub fn patience_left(&self, key: &str) -> Option<i32> {
        self.patience.get(&format!("{}:{key}", self.period())).copied()
    }

    fn period(&self) -> u8 {
        self.live.snapshot().period
    }

    /// Whether someone else has spoken to the team at this break.
    pub fn guest_spoke(&self, phase: super::teamtalk::Phase) -> bool {
        self.guests.contains(&(phase, self.period()))
    }

    pub fn mark_guest(&mut self, phase: super::teamtalk::Phase) {
        let p = self.period();
        self.guests.push((phase, p));
    }

    /// Marks a player singled out by name at this break; false if he
    /// already was.
    pub fn single_out(&mut self, phase: super::teamtalk::Phase, player: Id) -> bool {
        let p = self.period();
        if self.singled.contains(&(phase, p, player)) {
            return false;
        }
        self.singled.push((phase, p, player));
        true
    }

    /// A mood change after the final whistle that is not the manager's own
    /// talk (someone else's speech, or talking on too long).
    pub fn post_mood(&mut self, player: Option<Id>, delta: i32) -> Result<(), String> {
        if !self.controls {
            return Err("only the manager runs the dressing room".into());
        }
        if !self.live.finished() {
            return Err("the match is not over yet".into());
        }
        self.post_moods.push((player, delta));
        Ok(())
    }

    /// How much of `want` an AI-led talk may still move `key` at this break:
    /// at most `line` per line, and `total` over the whole break either
    /// way. Records what it allows.
    pub fn allow(&mut self, key: &str, want: f32, line: f32, total: f32) -> f32 {
        if !want.is_finite() || want == 0.0 {
            return 0.0;
        }
        let key = format!("{}:{key}", self.period());
        let so_far = self.led.get(&key).copied().unwrap_or(0.0);
        let x = want.clamp(-line, line).clamp(-total - so_far, total - so_far);
        // Already past the cap one way: nothing more that way.
        let x = if (so_far >= total && x > 0.0) || (so_far <= -total && x < 0.0) { 0.0 } else { x };
        if x != 0.0 {
            *self.led.entry(key).or_default() += x;
        }
        x
    }

    /// Like `allow`, but over the whole match rather than one break.
    pub fn allow_match(&mut self, key: &str, want: f32, line: f32, total: f32) -> f32 {
        if !want.is_finite() || want == 0.0 {
            return 0.0;
        }
        let key = format!("match:{key}");
        let so_far = self.led.get(&key).copied().unwrap_or(0.0);
        let x = want.clamp(-line, line).clamp(-total - so_far, total - so_far);
        let x = if (so_far >= total && x > 0.0) || (so_far <= -total && x < 0.0) { 0.0 } else { x };
        if x != 0.0 {
            *self.led.entry(key).or_default() += x;
        }
        x
    }

    /// Mood changes after the final whistle from an AI-led talk (already
    /// capped), applied when the match is wrapped up.
    pub fn post_verdict(&mut self, team: i32, players: &[(Id, i32)]) -> Result<(), String> {
        if !self.controls {
            return Err("only the manager runs the dressing room".into());
        }
        if !self.live.finished() {
            return Err("the match is not over yet".into());
        }
        if team != 0 {
            self.post_moods.push((None, team));
        }
        for &(p, d) in players {
            if d != 0 {
                self.post_moods.push((Some(p), d));
            }
        }
        Ok(())
    }

    /// Whether the manager has already given this post-match talk.
    pub fn post_talk_given(&self, player: Option<Id>) -> bool {
        self.post_talks.iter().any(|(p, _)| *p == player)
    }

    pub fn controls(&self) -> bool {
        self.controls
    }

    /// Today's fixture.
    pub fn fixture<'a>(&self, career: &'a Career) -> &'a super::Fixture {
        &career.season.fixtures[self.prep.idx]
    }

    /// Weather, pitch and the referee.
    pub fn conditions(&self) -> &super::extra::conditions::Conditions {
        &self.prep.conditions
    }

    /// Full-time actions taken so far.
    pub fn whistle(&self) -> &[super::whistle::Done] {
        &self.whistle
    }

    pub fn whistle_done(&self, act: super::whistle::Act) -> bool {
        self.whistle.iter().any(|d| d.act == act)
    }

    pub(crate) fn push_whistle(&mut self, d: super::whistle::Done) {
        self.whistle.push(d);
    }

    pub fn fixture_id(&self, career: &Career) -> u32 {
        career.season.fixtures[self.prep.idx].id
    }
}

/// Plays out whatever is left, applies every result and ends the day.
pub fn finish(world: &mut World, career: &mut Career, pack: &Pack, session: LiveSession) -> PlayedMatch {
    let LiveSession { prep, live, others, side, mut post_talks, post_moods, whistle, touch, presence, conversations, .. } = session;
    conversations.settle(career);
    let kind = career.season.fixtures[prep.idx].kind;
    let referee = prep.conditions.referee;
    post_talks.extend(post_moods);
    let played_ids: Vec<Id> = live.snapshot().players.iter().filter(|p| usize::from(p.team) == side && p.minutes > 0).map(|p| p.id).collect();
    if !post_talks.is_empty() {
        for (who, delta) in post_talks {
            match who {
                Some(p) => {
                    career.talk.shift_mood(p, delta);
                    if delta <= -5 {
                        crate::talk::memory::remember(
                            career,
                            crate::talk::Who::Player(p),
                            crate::talk::memory::Kind::Criticism,
                            &[crate::talk::Who::User],
                            "torn into by the boss in the dressing room after the match",
                            -4,
                            6,
                        );
                    }
                }
                None => {
                    for &p in &played_ids {
                        career.talk.shift_mood(p, delta);
                        if delta <= -6 {
                            crate::talk::memory::remember(
                                career,
                                crate::talk::Who::Player(p),
                                crate::talk::memory::Kind::Criticism,
                                &[crate::talk::Who::User],
                                "on the end of a dressing-room hairdryer from the boss",
                                -3,
                                5,
                            );
                        }
                    }
                }
            }
        }
    }
    career.statlab.pending_talks = live.snapshot().shouts;
    let scandals: Vec<_> = live.scandal_orders().iter().filter(|s| usize::from(s.team) == side).cloned().collect();
    let outcome = live.finish();
    let red_ids: Vec<Id> = outcome
        .events
        .iter()
        .filter_map(|e| match e.kind {
            crate::matchsim::EventKind::Red { player } => Some(player),
            _ => None,
        })
        .collect();
    let injured_ids: Vec<Id> = outcome
        .events
        .iter()
        .filter_map(|e| match e.kind {
            crate::matchsim::EventKind::Injury { player } => Some(player),
            _ => None,
        })
        .collect();
    let played = conclude_fixture(world, career, prep, outcome);
    career.last_match = Some(played.clone());
    finish_matchday(world, career, pack, others);
    let f = &played.fixture;
    let opponent = if f.home == career.club_id { f.away } else { f.home };
    if !whistle.is_empty() {
        super::whistle::apply(world, career, f.id, opponent, &played_ids, whistle);
    }
    if !touch.log.is_empty() {
        let rival = super::pds::club_manager(world, opponent).map(|s| s.id);
        super::confront::apply(world, career, f.id, opponent, touch, kind, referee, rival);
    }
    if !scandals.is_empty() {
        settle_scandal_orders(world, career, f.id, opponent, &played_ids, &scandals, &red_ids, &injured_ids);
    }
    super::agenda::settle_matchday_presence(world, career, f, &presence);
    played
}

/// Evaluates extreme dark-arts orders ("reckless hunt") after full-time: if a
/// disgusted player refused & leaked it, or the order led to a red card or an
/// opponent injury, the FA opens a disciplinary charge with a touchline ban,
/// club fine, board confidence hit, press story, and KickFeed controversy.
#[allow(clippy::too_many_arguments)]
fn settle_scandal_orders(
    world: &mut World,
    career: &mut Career,
    fixture: u32,
    opponent: Id,
    played_ids: &[Id],
    scandals: &[crate::matchsim::engine::ScandalOrder],
    red_ids: &[Id],
    injured_ids: &[Id],
) {
    use super::kickfeed::{self, Author, Draft, PostKind, Tone};
    let Some(s) = scandals
        .iter()
        .find(|s| s.refused || red_ids.contains(&s.player) || injured_ids.contains(&s.target))
    else {
        return;
    };
    let pname = world.player(s.player).map(|p| p.person.full_name()).unwrap_or_else(|| "a player".into());
    let tname = world.player(s.target).map(|p| p.person.full_name()).unwrap_or_else(|| "an opponent".into());
    let opp_name = world.club(opponent).map(|c| c.name.clone()).unwrap_or_else(|| "the opposition".into());
    let severe = red_ids.contains(&s.player) || injured_ids.contains(&s.target);
    let ban: u8 = if severe { 2 } else { 1 };
    let fine: i64 = if severe { 40_000 } else { 20_000 };

    // Apply touchline ban, club fine, and board confidence drop.
    career.extra.touchline.bans_left = career.extra.touchline.bans_left.saturating_add(ban);
    career.extra.touchline.fines += fine;
    let club = career.club_id;
    if let Some(c) = world.clubs.iter_mut().find(|c| c.id == club) {
        c.finances.balance -= fine;
    }
    if let Some(cs) = career.clubs.get_mut(&club) {
        cs.ledger.fees_and_bonuses += fine;
    }
    crate::career::board::shift_confidence(career, club, if severe { -5.0 } else { -3.0 }, "Fined for the touchline incident");

    // High-professionalism teammates lose respect/morale over the scandal.
    for &pid in played_ids {
        if world.player(pid).is_some_and(|p| p.hidden.personality.professionalism >= 70) {
            career.talk.shift_mood(pid, -4);
        }
    }

    let (headline, body, kf_text) = if s.refused {
        (
            format!("Dressing-room leak: manager accused of ordering reckless foul on {tname}"),
            format!(
                "Reports have emerged after the clash with {opp_name} that {pname} refused a touchline instruction to recklessly target {tname} in the {}th minute. The FA Disciplinary Panel has issued a {ban}-match touchline ban and a {} fine for bringing the game into disrepute.",
                s.minute,
                super::market::money(fine)
            ),
            format!("Huge scandal after the {opp_name} match — word is {pname} refused a touchline order to go after {tname}. FA have slapped the boss with a {ban}-match ban!"),
        )
    } else {
        (
            format!("FA charge & {ban}-match ban after ugly {opp_name} incident"),
            format!(
                "Touchline audio and match footage from the {opp_name} match showed instructions to target {tname} before {pname}'s reckless challenge. The FA Disciplinary Panel has handed down a {ban}-match touchline ban and fined the club {}.",
                super::market::money(fine)
            ),
            format!("Absolute chaos after {opp_name} — {pname} sent out to hunt {tname} and now the FA have hit us with a {ban}-match touchline ban and fine."),
        )
    };

    career.message("FA Disciplinary Panel", "Misconduct charge & touchline ban", body.clone());
    super::news::club_story(&*world, career, super::news::Category::Discipline, &headline, &body, 4);
    let fans = kickfeed::fans_of(&*world, career, career.club_id);
    if let Some(&fan) = fans.first() {
        kickfeed::publish(
            &*world,
            career,
            Draft::new(Author::Fan(fan), PostKind::FanTalk, Tone::Critical, kf_text, 4).topic("discipline").fixture(fixture),
        );
    }
}
