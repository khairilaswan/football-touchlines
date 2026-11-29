//! Watching every frame so you don't have to: bookmarks for odd moments
//! and a detector for impossible ones.
//!
//! Both read the public replay frames, events and commentary notes as a
//! match plays, so they work at any speed (Fastest included) and over whole
//! series in the background. Each mark is a frame of a seeded match, so one
//! click re-plays it.

use serde::{Deserialize, Serialize};

use crate::matchsim::engine::{LivePlayer, Note, NoteKind};
use crate::matchsim::{EventKind, MatchEvent, MatchOutcome, PeriodMark, TeamSheet};
use crate::model::{Id, Position};

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, PartialOrd, Ord)]
#[serde(rename_all = "snake_case")]
pub enum Severity {
    /// Worth a look (a goal from a corner, a red card).
    Info,
    /// Odd: real football rarely does this.
    Odd,
    /// Impossible: a bug.
    Impossible,
}

/// A rule the lab can watch for.
#[derive(Debug, Clone, Serialize)]
pub struct RuleDef {
    pub id: &'static str,
    pub label: &'static str,
    pub severity: Severity,
    /// Part of the impossible-event detector rather than a bookmark.
    pub detector: bool,
    /// On unless switched off.
    pub default_on: bool,
    pub doc: &'static str,
}

const fn rule(id: &'static str, label: &'static str, severity: Severity, detector: bool, default_on: bool, doc: &'static str) -> RuleDef {
    RuleDef { id, label, severity, detector, default_on, doc }
}

use Severity::{Impossible, Info, Odd};

pub static RULES: &[RuleDef] = &[
    // Bookmarks: moments worth a look.
    rule("goal_from_corner", "Goal from a corner", Info, false, true, "A goal within 20 s of a corner."),
    rule("goal_long_range", "Long-range goal", Info, false, true, "A goal from a shot taken more than 25 m out."),
    rule("big_chance_missed", "Big chance missed", Info, false, true, "A shot worth 0.45 xG or more that was not scored."),
    rule("late_goal", "Late go-ahead goal", Info, false, true, "A goal from the 88th minute on that puts a side ahead."),
    rule("own_goal", "Own goal", Info, false, true, "An own goal."),
    rule("red_card", "Red card", Info, false, true, "A sending-off."),
    rule("penalty", "Penalty", Info, false, true, "A penalty given."),
    rule("var", "VAR disallowed", Info, false, true, "A goal struck off after a review."),
    rule("woodwork", "Woodwork", Info, false, false, "A shot off the post or bar."),
    rule("injury", "Injury", Info, false, false, "A player injured."),
    rule("keeper_up", "Keeper up for a corner", Info, false, true, "A trailing keeper goes up for a late corner."),
    rule("keeper_far", "Keeper far off his line", Odd, false, true, "Keeper more than 25 m from his line while the other side has the ball."),
    rule("keeper_wander", "Keeper out of his box", Odd, false, true, "Keeper outside his box for 3 s while the ball is more than 45 m away."),
    rule("striker_own_box", "Striker in his own box", Odd, false, true, "A striker in his own box for 2 s while the other side has the ball."),
    rule("swarm", "Swarm round the ball", Odd, false, true, "Six or more outfielders of one side within 10 m of the ball for a second."),
    rule("same_spot", "Two players on one spot", Odd, false, true, "Two team-mates within 30 cm of each other for 2 s while the ball is in play."),
    rule("frozen", "Player frozen in play", Odd, false, true, "An outfielder standing still for 20 s while the ball is in play."),
    rule("ball_stuck", "Ball stuck", Odd, false, true, "The ball does not move for two minutes (longer than any stoppage should take)."),
    rule("lost_own_third", "Ball lost in own third", Info, false, false, "Possession lost in the side's own third (many a match)."),
    // The detector: things that cannot happen.
    rule("off_pitch", "Player off the pitch", Impossible, true, true, "A player more than 5 m outside the lines for a second while the ball is in play."),
    rule("superhuman", "Superhuman speed", Impossible, true, true, "Running above 12.5 m/s for 0.3 s by a player whose pace and acceleration are 100 or less."),
    rule("teleport", "Player jumped", Impossible, true, true, "A player moved more than 3 m in one frame (0.1 s) while the ball was in play."),
    rule(
        "nan_position",
        "Lost position",
        Impossible,
        true,
        true,
        "A player sat exactly on the corner of the pitch for 3 frames, far from the ball (a NaN position).",
    ),
    rule("ball_out_far", "Ball far out of play", Impossible, true, true, "The ball more than 15 m beyond the lines."),
    rule("ball_too_fast", "Ball too fast", Impossible, true, true, "The ball moving faster than 45 m/s for two frames."),
    rule("ball_too_high", "Ball too high", Impossible, true, true, "The ball more than 40 m up."),
    rule(
        "sent_off_playing",
        "Sent-off player still on",
        Impossible,
        true,
        true,
        "A sent-off player still on the pitch 25 s later (walking off takes a few seconds).",
    ),
    rule("score_mismatch", "Score does not add up", Impossible, true, true, "The final score differs from the goals in the events."),
    rule(
        "bad_numbers",
        "Broken numbers",
        Impossible,
        true,
        true,
        "A fitness, energy or rating that is not a number or out of range, or possession that does not add to 100.",
    ),
    rule("goal_fest", "Ten or more goals", Odd, true, true, "A match with ten goals or more."),
    rule("no_shots", "No shots at all", Odd, true, true, "A whole match without a shot."),
    rule("passing_extreme", "Passing out of this world", Odd, true, true, "A side completing more than 97% or fewer than 45% of 100 or more passes."),
];

pub fn rule_def(id: &str) -> Option<&'static RuleDef> {
    RULES.iter().find(|r| r.id == id)
}

/// A dashboard metric crossing a line, checked as the match plays.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct MetricRule {
    pub id: String,
    pub label: String,
    pub metric: String,
    /// "home", "away", "match" or "diff".
    #[serde(default = "match_scope")]
    pub scope: String,
    /// True: fires above `value`; false: below.
    #[serde(default)]
    pub above: bool,
    pub value: f64,
    /// Not before this minute (rates are noisy early on).
    #[serde(default)]
    pub after_minute: u16,
}

fn match_scope() -> String {
    "match".into()
}

/// Which rules are on, and which pause a watched match.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct Rules {
    /// Rule ids switched off (from their default).
    pub off: Vec<String>,
    /// Rule ids switched on that are off by default.
    pub on: Vec<String>,
    /// Rule ids (and metric rule ids) that pause a watched match.
    pub pause_on: Vec<String>,
    pub metric_rules: Vec<MetricRule>,
}

impl Default for Rules {
    fn default() -> Self {
        Rules { off: Vec::new(), on: Vec::new(), pause_on: Vec::new(), metric_rules: Vec::new() }
    }
}

impl Rules {
    pub fn enabled(&self, id: &str) -> bool {
        match rule_def(id) {
            Some(r) if r.default_on => !self.off.iter().any(|x| x == id),
            Some(_) => self.on.iter().any(|x| x == id),
            None => self.metric_rules.iter().any(|m| m.id == id),
        }
    }
}

/// A bookmarked or detected moment.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Mark {
    pub rule: String,
    pub label: String,
    pub severity: Severity,
    /// Replay frame.
    pub frame: u32,
    pub minute: u16,
    pub team: Option<u8>,
    pub player: Option<Id>,
    pub text: String,
}

#[derive(Debug, Clone, Copy, Default)]
struct Episode {
    run: u32,
    fired: bool,
}

impl Episode {
    /// True on the frame the condition has held for `min` frames.
    fn step(&mut self, on: bool, min: u32) -> bool {
        if !on {
            self.run = 0;
            self.fired = false;
            return false;
        }
        self.run += 1;
        if !self.fired && self.run >= min {
            self.fired = true;
            return true;
        }
        false
    }
}

const RING: usize = 400;

/// Watches one match.
#[derive(Debug, Clone)]
pub struct Tracker {
    rules: Rules,
    on: Vec<bool>,
    l: f32,
    w: f32,
    fps: f32,
    frame_len: usize,
    /// Who is in each of the 22 replay slots now, and his position.
    slot_player: [Id; 22],
    slot_pos: [Position; 22],
    /// Players allowed to run faster than a human (pace or acceleration above 100).
    fast: Vec<Id>,
    team: Vec<(Id, u8)>,
    ring: Vec<Vec<i16>>,
    frame: u32,
    periods: Vec<PeriodMark>,
    still_ball: u32,
    poss: Option<usize>,
    gk_far: [Episode; 2],
    gk_wander: [Episode; 2],
    st_box: [Episode; 2],
    swarm: [Episode; 2],
    stuck: Episode,
    ball_out: Episode,
    ball_high: Episode,
    ball_fast: u32,
    off: [Episode; 22],
    quick: [Episode; 22],
    frozen: [Episode; 22],
    nan: [Episode; 22],
    pairs: Vec<(usize, usize, Episode)>,
    reds: Vec<(Id, u32)>,
    /// Players sent off or injured, from the frame it happened: they may
    /// walk to the touchline before their slot shows them off the pitch.
    leaving: Vec<(Id, u32)>,
    corners: Vec<(u8, u32)>,
    shots: Vec<(Id, u8, u32, f32, f32)>,
    score: [u8; 2],
    last: Vec<(String, Option<u8>, u32)>,
    marks: Vec<Mark>,
    pub total: usize,
}

impl Tracker {
    pub fn new(rules: &Rules, sheets: &[TeamSheet; 2], pitch: (f32, f32), fps: f32, frame_len: usize) -> Self {
        let mut slot_player = [0; 22];
        let mut slot_pos = [Position::CM; 22];
        let mut fast = Vec::new();
        let mut team = Vec::new();
        for (t, s) in sheets.iter().enumerate() {
            for (k, p) in s.starters.iter().enumerate().take(11) {
                slot_player[t * 11 + k] = p.id;
                slot_pos[t * 11 + k] = s.slots.get(k).map(|x| x.position).unwrap_or(p.natural_position);
            }
            for p in s.starters.iter().chain(&s.bench) {
                if p.attributes.pace > 100 || p.attributes.acceleration > 100 {
                    fast.push(p.id);
                }
                team.push((p.id, t as u8));
            }
        }
        let on = RULES.iter().map(|r| rules.enabled(r.id)).collect();
        Tracker {
            rules: rules.clone(),
            on,
            l: pitch.0,
            w: pitch.1,
            fps: if fps > 0.0 { fps } else { 10.0 },
            frame_len: frame_len.max(47),
            slot_player,
            slot_pos,
            fast,
            team,
            ring: Vec::new(),
            frame: 0,
            periods: Vec::new(),
            still_ball: 0,
            poss: None,
            gk_far: Default::default(),
            gk_wander: Default::default(),
            st_box: Default::default(),
            swarm: Default::default(),
            stuck: Default::default(),
            ball_out: Default::default(),
            ball_high: Default::default(),
            ball_fast: 0,
            off: [Episode::default(); 22],
            quick: [Episode::default(); 22],
            frozen: [Episode::default(); 22],
            nan: [Episode::default(); 22],
            pairs: (0..2).flat_map(|t| (1..11).flat_map(move |a| ((a + 1)..11).map(move |b| (t * 11 + a, t * 11 + b, Episode::default())))).collect(),
            reds: Vec::new(),
            leaving: Vec::new(),
            corners: Vec::new(),
            shots: Vec::new(),
            score: [0, 0],
            last: Vec::new(),
            marks: Vec::new(),
            total: 0,
        }
    }

    pub fn rules(&self) -> &Rules {
        &self.rules
    }

    fn on(&self, id: &str) -> bool {
        RULES.iter().position(|r| r.id == id).map(|i| self.on[i]).unwrap_or(false)
    }

    /// The match minute of a frame.
    pub fn minute(&self, frame: u32) -> u16 {
        let mut m = None;
        for p in &self.periods {
            if p.frame <= frame {
                m = Some(p);
            }
        }
        match m {
            Some(p) => p.start_minute + ((frame - p.frame) as f32 / self.fps / 60.0) as u16 + 1,
            None => (frame as f32 / self.fps / 60.0) as u16 + 1,
        }
    }

    fn team_of(&self, id: Id) -> Option<u8> {
        self.team.iter().find(|(p, _)| *p == id).map(|(_, t)| *t)
    }

    fn mark(&mut self, id: &str, frame: u32, team: Option<u8>, player: Option<Id>, text: String) {
        if !self.on(id) {
            return;
        }
        // One mark per rule and side every 10 seconds; odd shapes and
        // positions (which last) once a minute, so they do not flood the list.
        let odd_shape = rule_def(id).is_some_and(|d| d.severity == Odd && !d.detector);
        let gap = ((if odd_shape { 60.0 } else { 10.0 }) * self.fps) as u32;
        if let Some(l) = self.last.iter_mut().find(|(r, t, _)| r == id && *t == team) {
            if frame < l.2 + gap && frame >= l.2 {
                return;
            }
            l.2 = frame;
        } else {
            self.last.push((id.to_string(), team, frame));
        }
        let def = rule_def(id);
        self.total += 1;
        self.marks.push(Mark {
            rule: id.to_string(),
            label: def.map(|d| d.label.to_string()).unwrap_or_else(|| id.to_string()),
            severity: def.map(|d| d.severity).unwrap_or(Odd),
            frame,
            minute: self.minute(frame),
            team,
            player,
            text,
        });
    }

    /// Marks made since the last call.
    pub fn take(&mut self) -> Vec<Mark> {
        std::mem::take(&mut self.marks)
    }

    /// Whether any of these marks should pause a watched match.
    pub fn pauses(&self, marks: &[Mark]) -> Option<Mark> {
        marks.iter().find(|m| self.rules.pause_on.iter().any(|p| *p == m.rule)).cloned()
    }

    /// Who is in each slot now (after substitutions and changes of shape).
    pub fn set_players(&mut self, players: &[LivePlayer]) {
        for p in players {
            if let Some(s) = p.slot {
                let s = usize::from(s);
                if s < 22 {
                    self.slot_player[s] = p.id;
                    self.slot_pos[s] = p.position;
                }
            }
        }
    }

    pub fn add_periods(&mut self, periods: &[PeriodMark]) {
        self.periods.extend_from_slice(periods);
    }

    fn at(&self, frame: u32) -> Option<&Vec<i16>> {
        let back = self.frame.checked_sub(frame + 1)? as usize;
        if back < self.ring.len() {
            self.ring.get(self.ring.len() - 1 - back)
        } else {
            None
        }
    }

    /// Reads new frames, then the events and notes that came with them.
    pub fn feed(&mut self, frames: &[i16], events: &[MatchEvent], notes: &[Note]) {
        // Who leaves the pitch in these frames is known before reading them,
        // so a long step checks a sent-off or injured player from the right frame.
        // Substitutions are known the same way, so a moment after one names
        // the player who came on, however long the step.
        let mut subs = Vec::new();
        for e in events {
            match &e.kind {
                EventKind::Red { player } => {
                    self.reds.push((*player, e.frame));
                    self.leaving.push((*player, e.frame));
                }
                EventKind::Injury { player } => self.leaving.push((*player, e.frame)),
                EventKind::Substitution { off, on } => subs.push((e.frame, *off, *on)),
                _ => {}
            }
        }
        subs.sort_by_key(|s| s.0);
        let mut next = 0;
        for f in frames.chunks_exact(self.frame_len) {
            while let Some(&(_, off, on)) = subs.get(next).filter(|s| s.0 <= self.frame) {
                if let Some(s) = self.slot_player.iter_mut().find(|id| **id == off) {
                    *s = on;
                }
                next += 1;
            }
            self.read_frame(f);
        }
        for n in notes {
            self.read_note(n);
        }
        for e in events {
            self.read_event(e);
        }
        self.settle_shots(false);
    }

    fn read_frame(&mut self, f: &[i16]) {
        let frame = self.frame;
        let (l, w, fps) = (self.l, self.w, self.fps);
        let b = (f32::from(f[0]) / 10.0, f32::from(f[1]) / 10.0, f32::from(f[2]) / 10.0);
        // A slot whose player has left the pitch is written as (-1, -1).
        let p = |k: usize| -> Option<(f32, f32)> {
            let (x, y) = (f[3 + 2 * k], f[4 + 2 * k]);
            if x == -1 && y == -1 {
                None
            } else {
                Some((f32::from(x) / 10.0, f32::from(y) / 10.0))
            }
        };
        let prev = self.ring.last().cloned();
        if let Some(pv) = &prev {
            if pv[0] == f[0] && pv[1] == f[1] && f[2] == 0 {
                self.still_ball += 1;
            } else {
                self.still_ball = 0;
            }
        }
        let live = self.still_ball == 0 && prev.is_some();
        // Possession, as the probe reads it.
        if b.2 < 1.0 {
            let mut best = (9.0f32, usize::MAX);
            for k in 0..22 {
                if let Some(q) = p(k) {
                    let d = ((q.0 - b.0).powi(2) + (q.1 - b.1).powi(2)).sqrt();
                    if d < best.0 {
                        best = (d, k);
                    }
                }
            }
            if best.0 < 1.2 {
                let t = best.1 / 11;
                if let Some(old) = self.poss.filter(|x| *x != t) {
                    let depth = if old == 0 { b.0 } else { l - b.0 };
                    if depth < l / 3.0 {
                        self.mark("lost_own_third", frame, Some(old as u8), None, "Lost the ball in their own third.".into());
                    }
                }
                self.poss = Some(t);
            }
        }

        // The ball.
        let out = b.0 < -15.0 || b.0 > l + 15.0 || b.1 < -15.0 || b.1 > w + 15.0;
        if self.ball_out.step(out, 1) {
            self.mark("ball_out_far", frame, None, None, format!("The ball is at ({:.0}, {:.0}) m, far outside the pitch.", b.0, b.1));
        }
        if self.ball_high.step(b.2 > 40.0, 1) {
            self.mark("ball_too_high", frame, None, None, format!("The ball is {:.0} m up.", b.2));
        }
        // Players are put back in place for a new period's kick-off, and the
        // ball too: it can be placed for a restart on the half's last frame
        // and then on the centre spot, two jumps that are not a flight.
        let period_start = self.periods.iter().any(|pm| frame >= pm.frame && frame < pm.frame + 3);
        if period_start {
            self.ball_fast = 0;
        } else if let Some(pv) = &prev {
            let v = ((f32::from(f[0] - pv[0])).powi(2) + (f32::from(f[1] - pv[1])).powi(2) + (f32::from(f[2] - pv[2])).powi(2)).sqrt() / 10.0 * fps;
            if v > 45.0 {
                self.ball_fast += 1;
                if self.ball_fast == 2 {
                    self.mark("ball_too_fast", frame, None, None, format!("The ball is moving at {:.0} m/s ({:.0} km/h).", v, v * 3.6));
                }
            } else {
                self.ball_fast = 0;
            }
        }
        if self.stuck.step(self.still_ball > 0, (120.0 * fps) as u32) {
            self.mark("ball_stuck", frame, None, None, "The ball has not moved for two minutes.".into());
        }

        // Players.
        for k in 0..22 {
            let Some(q) = p(k) else {
                self.off[k] = Episode::default();
                continue;
            };
            let id = self.slot_player[k];
            let team = Some((k / 11) as u8);
            // Walking off after a red card or an injury is not "off the pitch" or "frozen".
            let walk = (30.0 * fps) as u32;
            let walking_off = self.leaving.iter().any(|(who, at)| *who == id && frame >= *at && frame < at + walk);
            let outside = q.0 < -5.0 || q.0 > l + 5.0 || q.1 < -5.0 || q.1 > w + 5.0;
            if self.off[k].step(live && outside && !walking_off, fps as u32) {
                self.mark("off_pitch", frame, team, Some(id), format!("At ({:.0}, {:.0}) m, outside the pitch.", q.0, q.1));
            }
            let far_from_ball = ((q.0 - b.0).powi(2) + (q.1 - b.1).powi(2)).sqrt() > 3.0;
            if self.nan[k].step(f[3 + 2 * k] == 0 && f[4 + 2 * k] == 0 && far_from_ball, 3) {
                self.mark("nan_position", frame, team, Some(id), "Sitting exactly on the corner of the pitch: the position was lost (NaN).".into());
            }
            if let Some(pv) = &prev {
                let (x0, y0) = (pv[3 + 2 * k], pv[4 + 2 * k]);
                if x0 == -1 && y0 == -1 {
                    continue;
                }
                let d = (f32::from(f[3 + 2 * k] - x0).powi(2) + f32::from(f[4 + 2 * k] - y0).powi(2)).sqrt() / 10.0;
                let v = d * fps;
                // A jump in open play (restarts reposition players on purpose).
                let ball_moving_before = self.at(frame.saturating_sub(2)).zip(Some(pv)).is_some_and(|(a, b)| a[0] != b[0] || a[1] != b[1]);
                if live && !period_start && ball_moving_before && d > 3.0 {
                    self.mark("teleport", frame, team, Some(id), format!("Moved {d:.1} m in a tenth of a second."));
                }
                let allowed = self.fast.contains(&id);
                if self.quick[k].step(!allowed && v > 12.5 && d <= 2.0, 3) {
                    self.mark("superhuman", frame, team, Some(id), format!("Running at {v:.1} m/s ({:.0} km/h).", v * 3.6));
                }
                if k % 11 != 0 && self.frozen[k].step(live && v < 0.05 && !walking_off, (20.0 * fps) as u32) {
                    self.mark("frozen", frame, team, Some(id), "Has not moved for 20 seconds while the ball is in play.".into());
                }
            }
        }
        // Pairs of team-mates on one spot.
        if self.on("same_spot") {
            let mut hits = Vec::new();
            for (i, (a, b2, ep)) in self.pairs.iter_mut().enumerate() {
                let (Some(qa), Some(qb)) = (p(*a), p(*b2)) else {
                    *ep = Episode::default();
                    continue;
                };
                let close = ((qa.0 - qb.0).powi(2) + (qa.1 - qb.1).powi(2)).sqrt() < 0.3;
                if ep.step(live && close, (2.0 * fps) as u32) {
                    hits.push(i);
                }
            }
            for i in hits {
                let (a, b2, _) = self.pairs[i];
                let (ia, ib) = (self.slot_player[a], self.slot_player[b2]);
                self.mark("same_spot", frame, Some((a / 11) as u8), Some(ia), format!("Two team-mates on one spot (players {ia} and {ib})."));
            }
        }
        // Shape oddities.
        if let Some(att) = self.poss {
            for team in 0..2 {
                let depth = |q: (f32, f32)| if team == 0 { q.0 } else { l - q.0 };
                let ball_depth = depth((b.0, b.1));
                let defending = att != team;
                if let Some(g) = p(team * 11) {
                    let d = depth(g);
                    let far = defending && d > 25.0;
                    if self.gk_far[team].step(far, 5) {
                        self.mark(
                            "keeper_far",
                            frame,
                            Some(team as u8),
                            Some(self.slot_player[team * 11]),
                            format!("{d:.0} m off his line while the other side has the ball."),
                        );
                    }
                    let out_box = d > 16.5 || (g.1 - w / 2.0).abs() > 20.15;
                    if self.gk_wander[team].step(ball_depth > 45.0 && out_box, (3.0 * fps) as u32) {
                        self.mark("keeper_wander", frame, Some(team as u8), Some(self.slot_player[team * 11]), "Out of his box with the ball far away.".into());
                    }
                }
                let mut in_box = None;
                let mut near = 0;
                for k in 1..11 {
                    let s = team * 11 + k;
                    if let Some(q) = p(s) {
                        if self.slot_pos[s] == Position::ST && depth(q) < 16.5 && (q.1 - w / 2.0).abs() < 20.15 {
                            in_box = Some(self.slot_player[s]);
                        }
                        if ((q.0 - b.0).powi(2) + (q.1 - b.1).powi(2)).sqrt() < 10.0 {
                            near += 1;
                        }
                    }
                }
                if self.st_box[team].step(defending && in_box.is_some(), (2.0 * fps) as u32) {
                    self.mark("striker_own_box", frame, Some(team as u8), in_box, "A striker deep in his own box.".into());
                }
                // Only in play: a wall or markers at a set piece crowd the ball by design.
                if self.swarm[team].step(defending && live && near >= 6, fps as u32) {
                    self.mark("swarm", frame, Some(team as u8), None, format!("{near} outfielders within 10 m of the ball."));
                }
            }
        }
        // A sent-off player still on (he may take a few seconds to walk off).
        let gap = (25.0 * fps) as u32;
        let due: Vec<Id> = self.reds.iter().filter(|(_, at)| *at + gap == frame).map(|(id, _)| *id).collect();
        for id in due {
            if let Some(k) = self.slot_player.iter().position(|x| *x == id) {
                if p(k).is_some() {
                    self.mark("sent_off_playing", frame, Some((k / 11) as u8), Some(id), "Still on the pitch 25 seconds after a red card.".into());
                }
            }
        }

        if self.ring.len() >= RING {
            self.ring.remove(0);
        }
        self.ring.push(f.to_vec());
        self.frame += 1;
    }

    fn read_note(&mut self, n: &Note) {
        let t = Some(n.team.min(1));
        match &n.kind {
            NoteKind::Corner { .. } => self.corners.push((n.team, n.frame)),
            NoteKind::Penalty { taker } => self.mark("penalty", n.frame, t, Some(*taker), "Penalty.".into()),
            NoteKind::VarDisallowed { scorer, reason } => {
                self.mark("var", n.frame, self.team_of(*scorer), Some(*scorer), format!("Goal disallowed: {reason}."))
            }
            NoteKind::Woodwork { player, bar } => {
                self.mark("woodwork", n.frame, self.team_of(*player), Some(*player), if *bar { "Off the bar.".into() } else { "Off the post.".into() })
            }
            NoteKind::KeeperUp { keeper } => self.mark("keeper_up", n.frame, t, Some(*keeper), "The keeper goes up for a corner.".into()),
            _ => {}
        }
    }

    fn read_event(&mut self, e: &MatchEvent) {
        let t = (e.team < 2).then_some(e.team);
        match &e.kind {
            EventKind::Goal { scorer, own_goal, .. } => {
                let Some(team) = t else { return };
                let before = self.score;
                self.score[usize::from(team)] += 1;
                if *own_goal {
                    self.mark("own_goal", e.frame, t, Some(*scorer), "Own goal.".into());
                }
                let window = (20.0 * self.fps) as u32;
                if self.corners.iter().any(|(ct, f)| *ct == team && *f <= e.frame && e.frame - f <= window) {
                    self.mark("goal_from_corner", e.frame, t, Some(*scorer), "Scored within 20 s of a corner.".into());
                }
                if let Some(&(_, _, _, dist, _)) = self.shots.iter().rev().find(|s| s.0 == *scorer && s.2 <= e.frame) {
                    if dist > 25.0 && !own_goal {
                        self.mark("goal_long_range", e.frame, t, Some(*scorer), format!("Scored from {dist:.0} m."));
                    }
                }
                // The goal settles any big chance it came from.
                self.shots.retain(|s| s.1 != team || e.frame.saturating_sub(s.2) > (6.0 * self.fps) as u32);
                let (us, them) = (usize::from(team), 1 - usize::from(team));
                if e.minute >= 88 && before[us] == before[them] {
                    self.mark("late_goal", e.frame, t, Some(*scorer), format!("Puts them ahead in the {}th minute.", e.minute));
                }
            }
            EventKind::Shot { player, xg, .. } => {
                let team = self.team_of(*player).unwrap_or(e.team.min(1));
                let k = self.slot_player.iter().position(|x| x == player);
                let dist = k
                    .and_then(|k| {
                        let f = self.at(e.frame)?;
                        let (x, y) = (f32::from(f[3 + 2 * k]) / 10.0, f32::from(f[4 + 2 * k]) / 10.0);
                        let gx = if team == 0 { self.l } else { 0.0 };
                        Some(((gx - x).powi(2) + (self.w / 2.0 - y).powi(2)).sqrt())
                    })
                    .unwrap_or(0.0);
                self.shots.push((*player, team, e.frame, dist, *xg));
            }
            EventKind::Red { player } => self.mark("red_card", e.frame, self.team_of(*player), Some(*player), "Sent off.".into()),
            EventKind::Injury { player } => self.mark("injury", e.frame, self.team_of(*player), Some(*player), "Injured.".into()),
            _ => {}
        }
    }

    /// Big chances that were not scored, once enough time has passed (or at the end).
    fn settle_shots(&mut self, all: bool) {
        let wait = (6.0 * self.fps) as u32;
        let now = self.frame;
        let (done, keep): (Vec<_>, Vec<_>) = self.shots.drain(..).partition(|s| all || now > s.2 + wait);
        self.shots = keep;
        for (player, team, frame, _, xg) in done {
            if xg >= 0.45 {
                self.mark("big_chance_missed", frame, Some(team), Some(player), format!("A {xg:.2} xG chance missed."));
            }
        }
    }

    /// Metric rules, checked against the latest measurements.
    pub fn check_metrics(&mut self, values: &super::metrics::Values, minute: u16) {
        let rules = self.rules.metric_rules.clone();
        for r in rules {
            if minute < r.after_minute {
                continue;
            }
            let Some(i) = super::metrics::index(&r.metric) else { continue };
            let v = super::metrics::scoped_value(values, i, &r.scope);
            let hit = if r.above { v > r.value } else { v < r.value };
            let fired = self.last.iter().any(|(id, _, _)| *id == r.id);
            if hit && !fired {
                self.last.push((r.id.clone(), None, self.frame));
                self.total += 1;
                self.marks.push(Mark {
                    rule: r.id.clone(),
                    label: r.label.clone(),
                    severity: Odd,
                    frame: self.frame.saturating_sub(1),
                    minute,
                    team: match r.scope.as_str() {
                        "home" => Some(0),
                        "away" => Some(1),
                        _ => None,
                    },
                    player: None,
                    text: format!("{} is {:.2} ({} {}).", r.metric, v, if r.above { "above" } else { "below" }, r.value),
                });
            }
        }
    }

    /// The checks that need the whole match.
    pub fn finish(&mut self, o: &MatchOutcome) {
        self.settle_shots(true);
        let end = self.frame.saturating_sub(1);
        let goals = o.events.iter().filter(|e| matches!(e.kind, EventKind::Goal { .. })).fold([0u8; 2], |mut g, e| {
            if e.team < 2 {
                g[usize::from(e.team)] += 1;
            }
            g
        });
        if goals != [o.home_goals, o.away_goals] {
            self.mark(
                "score_mismatch",
                end,
                None,
                None,
                format!("The score is {}-{} but the events have {}-{}.", o.home_goals, o.away_goals, goals[0], goals[1]),
            );
        }
        let total = u32::from(o.home_goals) + u32::from(o.away_goals);
        if total >= 10 {
            self.mark("goal_fest", end, None, None, format!("{total} goals."));
        }
        if o.stats[0].shots + o.stats[1].shots == 0 {
            self.mark("no_shots", end, None, None, "Not one shot in the whole match.".into());
        }
        for (t, s) in o.stats.iter().enumerate() {
            if s.passes >= 100 {
                let pc = f32::from(s.passes_completed) / f32::from(s.passes) * 100.0;
                if !(45.0..=97.0).contains(&pc) {
                    self.mark("passing_extreme", end, Some(t as u8), None, format!("{pc:.0}% of {} passes completed.", s.passes));
                }
            }
        }
        let poss = o.stats[0].possession + o.stats[1].possession;
        let mut broken = Vec::new();
        if (poss - 100.0).abs() > 2.0 {
            broken.push(format!("possession adds up to {poss:.0}"));
        }
        for p in &o.players {
            if !p.rating.is_finite() || !(0.0..=10.0).contains(&p.rating) {
                broken.push(format!("player {} rated {}", p.id, p.rating));
            }
            if !p.condition_after.is_finite() || !(0.0..=1.01).contains(&p.condition_after) {
                broken.push(format!("player {} ends with fitness {}", p.id, p.condition_after));
            }
        }
        if !broken.is_empty() {
            self.mark("bad_numbers", end, None, None, broken.join("; "));
        }
    }

    /// Checks the live players' numbers (fitness and energy must be numbers in range).
    pub fn check_players(&mut self, players: &[LivePlayer]) {
        let bad: Vec<String> = players
            .iter()
            .filter(|p| !p.fitness.is_finite() || !p.energy.is_finite() || p.fitness < -0.01 || p.fitness > 1.01 || p.energy < -0.01 || p.energy > 2.01)
            .map(|p| format!("player {} fitness {} energy {}", p.id, p.fitness, p.energy))
            .collect();
        if !bad.is_empty() {
            let f = self.frame.saturating_sub(1);
            self.mark("bad_numbers", f, None, None, bad.join("; "));
        }
    }
}
