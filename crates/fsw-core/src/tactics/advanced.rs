//! Detailed team instructions, match plans and conditional changes.
//!
//! Every setting here defaults to "no change", so tactics saved before these
//! existed, and AI clubs that never touch them, play exactly as before.

use serde::{Deserialize, Serialize};

use super::{choice, Amount, Instructions, Lean, Patience, Reception};
use crate::model::Id;

choice!(
    /// Where to crowd players in possession to outnumber the opponent.
    Overload { None, Left, Centre, Right }
);
choice!(
    /// Which post crosses and runners attack.
    PostFocus { Any, NearPost, FarPost }
);
choice!(
    /// Where on the pitch to press hardest.
    PressZone { Everywhere, Wide, Central }
);
choice!(
    /// How the team marks in open play.
    MarkingScheme { Mixed, Zonal, Man }
);
choice!(
    /// The area the team protects first when defending.
    DefendZone { Balanced, Centre, Flanks, Box }
);

choice!(
    /// How the team plays the ball in its own penalty area.
    OwnBox { Balanced, PlayOut, Clear }
);

/// The detailed team instructions. Each one is read by the match engine and
/// the quick model; the default changes nothing.
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct Advanced {
    // ----- in possession -----
    /// Long, diagonal balls from one flank to the other.
    pub switch_play: Amount,
    /// Midfielders and forwards look for the spaces between full-back and
    /// centre-back.
    pub half_spaces: bool,
    /// A third player runs beyond as soon as the ball is laid off.
    pub third_man_runs: bool,
    /// Crowd one area to outnumber the opponent there.
    pub overload: Overload,
    /// From the byline, pull the ball back to the edge of the box.
    pub cutbacks: bool,
    /// Midfielders arrive late in the box rather than standing in it.
    pub late_runs: bool,
    /// How many players attack the box when the ball is wide.
    pub box_presence: Amount,
    /// Which post crosses aim for (unless a player is told otherwise).
    pub post_focus: PostFocus,
    /// Win corners and free kicks: take players on near the box and put
    /// crosses where they get blocked out.
    pub play_for_set_pieces: bool,
    /// How hard to waste time when it is on (Less, Standard or More).
    pub waste_level: Amount,
    /// The keeper joins the build-up as an extra passer.
    pub keeper_in_build_up: bool,
    /// A midfielder drops between the centre-backs to build from the back.
    pub drop_midfielder: bool,
    // ----- out of possession -----
    /// Narrower (1) or wider (-1) across the pitch.
    pub compactness: Lean,
    /// Shorter (1) or longer (-1) distance between the lines.
    pub vertical_compactness: Lean,
    /// The back line defends narrower (-1) or wider (1).
    pub defensive_width: Lean,
    /// Players who stay behind the ball in possession; 0 lets the roles decide.
    pub rest_defence: u8,
    pub press_zone: PressZone,
    /// Press harder the moment the opponent passes backwards.
    pub trigger_back_pass: bool,
    /// Press harder when the ball goes to a player near the touchline.
    pub trigger_touchline: bool,
    /// Press harder when a player takes a heavy touch.
    pub trigger_poor_touch: bool,
    /// Seconds of counter-pressing after losing the ball; 0 is the default.
    pub counter_press_secs: u8,
    pub marking: MarkingScheme,
    /// Send a second player to a winger who has the ball.
    pub double_wide: bool,
    /// Track late runners, far-post runs and cutbacks.
    pub track_runners: bool,
    pub defend_zone: DefendZone,
    // ----- added with the advanced tactics -----
    /// Press harder when the opponent passes square across the pitch.
    pub trigger_sideways: bool,
    /// Press harder the moment the ball reaches one of their full-backs.
    pub trigger_full_back: bool,
    /// Pairs of players who work together (by formation slot).
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub partnerships: Vec<Partnership>,
    /// Zones painted on the pitch: where to press, what to protect.
    #[serde(skip_serializing_if = "super::zones::Painted::is_empty")]
    pub painted: super::zones::Painted,
    /// How aggressively players spend short-burst energy (Less = Conserve, Standard = Auto, More = All-out).
    pub energy_effort: Amount,
    /// In your own box: play it out, clear it, or let the players judge.
    pub own_box: OwnBox,
}

choice!(
    /// How two linked players work together.
    PartnerKind { OneTwo, SwitchFlanks, DropAndRun, Overlap, CoverPair }
);

impl PartnerKind {
    pub const ALL: [PartnerKind; 5] = [PartnerKind::OneTwo, PartnerKind::SwitchFlanks, PartnerKind::DropAndRun, PartnerKind::Overlap, PartnerKind::CoverPair];

    pub fn label(self) -> &'static str {
        match self {
            PartnerKind::OneTwo => "Play off each other",
            PartnerKind::SwitchFlanks => "Swap flanks",
            PartnerKind::DropAndRun => "One drops, one runs",
            PartnerKind::Overlap => "Overlap partners",
            PartnerKind::CoverPair => "Step up and cover",
        }
    }

    pub fn description(self) -> &'static str {
        match self {
            PartnerKind::OneTwo => "They look for each other first and move closer when the other has the ball.",
            PartnerKind::SwitchFlanks => "Two wide players swap sides every few minutes to confuse their markers.",
            PartnerKind::DropAndRun => "The first drops short to receive while the second runs in behind.",
            PartnerKind::Overlap => "When the ball is on their side, the first runs outside and the second comes inside.",
            PartnerKind::CoverPair => "Without the ball the first steps up to the attacker and the second drops behind to cover.",
        }
    }

    /// Which positions each partner should play, for the screen's hints.
    pub fn suits(self, a: crate::model::Position, b: crate::model::Position) -> bool {
        use crate::model::Position::*;
        let wide = |p| matches!(p, LB | RB | LW | RW);
        let front = |p| matches!(p, ST | AM | LW | RW);
        match self {
            PartnerKind::OneTwo => a != GK && b != GK,
            PartnerKind::SwitchFlanks => matches!(a, LW | RW | AM | ST) && matches!(b, LW | RW | AM | ST) && (wide(a) || wide(b)),
            PartnerKind::DropAndRun => front(a) && front(b),
            PartnerKind::Overlap => wide(a) && wide(b) || matches!((a, b), (LB | RB, CM | AM) | (CM | AM, LW | RW)),
            PartnerKind::CoverPair => matches!(a, CB | DM | LB | RB) && matches!(b, CB | DM | LB | RB),
        }
    }
}

/// Two players linked in the tactic, by formation slot.
#[derive(Debug, Clone, Copy, Default, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct Partnership {
    pub a: u8,
    pub b: u8,
    pub kind: PartnerKind,
}

impl Advanced {
    pub(crate) fn clean(&mut self) {
        if self.rest_defence != 0 {
            self.rest_defence = self.rest_defence.clamp(2, 6);
        }
        if self.counter_press_secs != 0 {
            self.counter_press_secs = self.counter_press_secs.clamp(2, 12);
        }
        for v in [&mut self.compactness, &mut self.vertical_compactness, &mut self.defensive_width] {
            *v = (*v).clamp(-1, 1);
        }
        // Each player takes part in at most two partnerships; no pair twice.
        let mut seen: Vec<(u8, u8)> = Vec::new();
        self.partnerships.retain(|p| {
            let key = (p.a.min(p.b), p.a.max(p.b));
            let ok = p.a != p.b && p.a < 11 && p.b < 11 && !seen.contains(&key);
            seen.push(key);
            ok
        });
        self.partnerships.truncate(6);
        self.painted.clean();
    }

    /// How many settings differ from the default, for the complexity of a tactic.
    pub fn changed(&self) -> usize {
        let d = Advanced::default();
        let mut n = 0;
        n += usize::from(self.switch_play != d.switch_play);
        n += usize::from(self.half_spaces);
        n += usize::from(self.third_man_runs);
        n += usize::from(self.overload != d.overload);
        n += usize::from(self.cutbacks);
        n += usize::from(self.late_runs);
        n += usize::from(self.box_presence != d.box_presence);
        n += usize::from(self.post_focus != d.post_focus);
        n += usize::from(self.play_for_set_pieces);
        n += usize::from(self.keeper_in_build_up);
        n += usize::from(self.drop_midfielder);
        n += usize::from(self.compactness != 0);
        n += usize::from(self.vertical_compactness != 0);
        n += usize::from(self.defensive_width != 0);
        n += usize::from(self.rest_defence != 0);
        n += usize::from(self.press_zone != d.press_zone);
        n += usize::from(self.trigger_back_pass) + usize::from(self.trigger_touchline) + usize::from(self.trigger_poor_touch);
        n += usize::from(self.counter_press_secs != 0);
        n += usize::from(self.marking != d.marking);
        n += usize::from(self.double_wide);
        n += usize::from(self.track_runners);
        n += usize::from(self.defend_zone != d.defend_zone);
        n += usize::from(self.trigger_sideways) + usize::from(self.trigger_full_back);
        n += self.partnerships.len();
        n += usize::from(!self.painted.press.is_empty()) + usize::from(!self.painted.protect.is_empty());
        n += usize::from(self.energy_effort != d.energy_effort);
        n
    }
}

// ---------------------------------------------------------------- match plans

choice!(
    /// The score a plan rule waits for.
    ScoreState { Any, Winning, Drawing, Losing, WinningBy2, LosingBy2, NotWinning, NotLosing }
);
choice!(
    /// Players on the pitch compared with the opponent.
    MenState { Any, FewerMen, MoreMen }
);
choice!(
    /// A ready-made in-match change.
    PlanPreset { None, ProtectLead, ChaseGoal, TenMen, OpponentTenMen, ExtraTime, KeepBall, SitDeep, PressHigh }
);

impl ScoreState {
    /// Whether a goal difference (ours minus theirs) matches.
    pub fn holds(self, diff: i16) -> bool {
        match self {
            ScoreState::Any => true,
            ScoreState::Winning => diff > 0,
            ScoreState::Drawing => diff == 0,
            ScoreState::Losing => diff < 0,
            ScoreState::WinningBy2 => diff >= 2,
            ScoreState::LosingBy2 => diff <= -2,
            ScoreState::NotWinning => diff <= 0,
            ScoreState::NotLosing => diff >= 0,
        }
    }
}

impl MenState {
    pub fn holds(self, ours: usize, theirs: usize) -> bool {
        match self {
            MenState::Any => true,
            MenState::FewerMen => ours < theirs,
            MenState::MoreMen => ours > theirs,
        }
    }
}

impl PlanPreset {
    pub fn label(self) -> &'static str {
        match self {
            PlanPreset::None => "No preset",
            PlanPreset::ProtectLead => "Protect the lead",
            PlanPreset::ChaseGoal => "Chase a goal",
            PlanPreset::TenMen => "Down to ten men",
            PlanPreset::OpponentTenMen => "Opponent down to ten",
            PlanPreset::ExtraTime => "Extra time: save legs",
            PlanPreset::KeepBall => "Keep the ball",
            PlanPreset::SitDeep => "Sit deep and counter",
            PlanPreset::PressHigh => "Press high",
        }
    }

    /// The preset applied on top of a set of instructions.
    pub fn apply(self, ins: &mut Instructions) {
        let up = |v: u8, d: i16| (i16::from(v) + d).clamp(0, 100) as u8;
        match self {
            PlanPreset::None => {}
            PlanPreset::ProtectLead => {
                ins.mentality = ins.mentality.min(25);
                ins.engagement = up(ins.engagement, -15);
                ins.line_height = up(ins.line_height, -10);
                ins.time_wasting = true;
                ins.advanced.rest_defence = ins.advanced.rest_defence.max(5);
                ins.advanced.compactness = 1;
                ins.advanced.energy_effort = Amount::Less;
            }
            PlanPreset::ChaseGoal => {
                ins.mentality = ins.mentality.max(85);
                ins.directness = up(ins.directness, 15);
                ins.shots = Amount::More;
                ins.pressing = up(ins.pressing, 10);
                ins.time_wasting = false;
                ins.advanced.box_presence = Amount::More;
                ins.advanced.rest_defence = 0;
                ins.advanced.energy_effort = Amount::More;
            }
            PlanPreset::TenMen => {
                ins.mentality = up(ins.mentality, -10);
                ins.pressing = up(ins.pressing, -15);
                ins.width = up(ins.width, -10);
                ins.advanced.compactness = 1;
                ins.advanced.vertical_compactness = 1;
            }
            PlanPreset::OpponentTenMen => {
                ins.mentality = up(ins.mentality, 10);
                ins.width = up(ins.width, 15);
                ins.advanced.switch_play = Amount::More;
            }
            PlanPreset::ExtraTime => {
                ins.pressing = up(ins.pressing, -20);
                ins.tempo = up(ins.tempo, -10);
                ins.advanced.energy_effort = Amount::Less;
            }
            PlanPreset::KeepBall => {
                ins.tempo = ins.tempo.min(25);
                ins.directness = ins.directness.min(20);
                ins.patience = Patience::WorkIntoBox;
                ins.reception = Reception::Feet;
            }
            PlanPreset::SitDeep => {
                ins.engagement = ins.engagement.min(25);
                ins.line_height = ins.line_height.min(30);
                ins.on_win = super::OnWin::Counter;
                ins.advanced.compactness = 1;
            }
            PlanPreset::PressHigh => {
                ins.engagement = ins.engagement.max(80);
                ins.pressing = ins.pressing.max(80);
                ins.line_height = ins.line_height.max(70);
                ins.on_loss = super::OnLoss::CounterPress;
                ins.advanced.energy_effort = Amount::More;
            }
        }
    }
}

/// When a plan rule fires.
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct PlanWhen {
    /// From this minute (0 = kick-off).
    pub from_minute: u8,
    /// Until this minute; 0 means to the end.
    pub to_minute: u8,
    pub score: ScoreState,
    pub men: MenState,
    /// Only when the team's average energy is below this share (0 = never mind).
    pub tired_below: u8,
    /// Only in this weather (the weather's name; empty = any).
    pub weather: String,
    /// Only when the opponent plays this formation (empty = any).
    pub opponent_formation: String,
}

/// What a plan rule changes.
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct PlanAction {
    pub preset: PlanPreset,
    /// A new mentality slider value.
    pub mentality: Option<u8>,
    /// Switch to this formation (players move to the nearest spots).
    pub formation: Option<String>,
    /// Switch to this saved tactic (Plan B, Plan C): its shape, team
    /// instructions and roles. Players keep their places.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub tactic: Option<String>,
    /// The saved tactic itself, filled in for the match from `tactic`.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub switch: Option<Box<TacticSwitch>>,
}

/// What a match switches to when a plan rule names a saved tactic.
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct TacticSwitch {
    pub name: String,
    pub formation: String,
    pub instructions: Instructions,
    /// The roles of each slot of the saved tactic's shape.
    pub slots: Vec<super::Slot>,
    pub plans: Vec<super::SlotPlan>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct PlanRule {
    pub name: String,
    pub when: PlanWhen,
    pub then: PlanAction,
    /// Go back to the instructions from before the rule once it no longer holds.
    pub revert: bool,
}

/// A substitution decided before the match.
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct PlannedSub {
    pub minute: u8,
    pub off: Option<Id>,
    pub on: Option<Id>,
    pub score: ScoreState,
}

/// Everything decided before kick-off about how the match should change.
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct MatchPlan {
    pub rules: Vec<PlanRule>,
    pub subs: Vec<PlannedSub>,
    /// The assistant manager runs the touchline: tactical changes and
    /// substitutions as an AI manager would make them.
    pub delegate: bool,
    /// Switched off: the plan is kept but nothing in it is used in matches.
    pub off: bool,
    /// Jobs the manager hands to the bench while still running the
    /// touchline: substitutions, shouts and the half-time talk. Set by the
    /// career for each match from the staff duties; never saved with a tactic.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub touchline: Option<Touchline>,
}

/// What the bench does on the manager's behalf during a match, and within
/// which limits. Only used for a side a human manages.
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct Touchline {
    /// Who does it, for the commentary ("Your assistant").
    pub who: String,
    /// How well they read a match, 1 to 100.
    pub skill: u8,
    /// Substitutions for tired players, and for injured ones at once.
    pub subs: bool,
    /// No change for tiredness before this minute.
    pub from_minute: u8,
    /// Replace a player whose energy falls below this percentage.
    pub tired_below: u8,
    /// Most substitutions the bench may make.
    pub max_subs: u8,
    /// Keep one change back for an injury until late on.
    pub keep_one: bool,
    /// -1 cautious (like for like only), 0 balanced, 1 bold (a forward on
    /// early when behind).
    pub boldness: i8,
    /// Players the bench never takes off.
    pub protect: Vec<crate::model::Id>,
    /// Shouts from the touchline by the score and the run of play.
    pub shouts: bool,
    /// The half-time team talk.
    pub talks: bool,
}

impl MatchPlan {
    /// The plan a match uses: nothing at all when it is switched off.
    pub fn in_use(&self) -> MatchPlan {
        if self.off {
            MatchPlan { off: true, ..MatchPlan::default() }
        } else {
            self.clone()
        }
    }

    pub const MAX_RULES: usize = 8;
    pub const MAX_SUBS: usize = 5;

    pub(crate) fn clean(&mut self) {
        // The bench's jobs come from the staff duties for each match.
        self.touchline = None;
        self.rules.truncate(Self::MAX_RULES);
        self.subs.truncate(Self::MAX_SUBS);
        for r in &mut self.rules {
            r.when.from_minute = r.when.from_minute.min(120);
            r.when.to_minute = r.when.to_minute.min(120);
            r.when.tired_below = r.when.tired_below.min(100);
            if let Some(f) = &r.then.formation {
                if !super::FORMATIONS.contains(&f.as_str()) {
                    r.then.formation = None;
                }
            }
            if let Some(m) = r.then.mentality.as_mut() {
                *m = (*m).min(100);
            }
        }
        self.subs.retain(|s| s.off.is_some() && s.on.is_some() && s.off != s.on);
        for s in &mut self.subs {
            s.minute = s.minute.clamp(1, 120);
        }
    }

    pub fn is_empty(&self) -> bool {
        self.rules.is_empty() && self.subs.is_empty() && !self.delegate
    }

    /// The standard plan of rules a manager can start from.
    pub fn templates() -> Vec<PlanRule> {
        let rule = |name: &str, from: u8, score: ScoreState, men: MenState, preset: PlanPreset| PlanRule {
            name: name.into(),
            when: PlanWhen { from_minute: from, score, men, ..PlanWhen::default() },
            then: PlanAction { preset, ..PlanAction::default() },
            revert: true,
        };
        vec![
            rule("Protect a late lead", 75, ScoreState::Winning, MenState::Any, PlanPreset::ProtectLead),
            rule("Chase the game", 65, ScoreState::Losing, MenState::Any, PlanPreset::ChaseGoal),
            rule("Down to ten", 0, ScoreState::Any, MenState::FewerMen, PlanPreset::TenMen),
            rule("They are down to ten", 0, ScoreState::Any, MenState::MoreMen, PlanPreset::OpponentTenMen),
            rule("Extra time", 91, ScoreState::Any, MenState::Any, PlanPreset::ExtraTime),
        ]
    }
}

/// An AI manager's match plan, from how much risk they take and how
/// readily they change things. Score rules revert cleanly if the game
/// swings back, so an AI side never stays stuck time-wasting after
/// conceding an equaliser.
pub fn ai_plan(risk: f32, flexibility: f32) -> MatchPlan {
    let early = (60.0 - 15.0 * (flexibility - 0.5)).round().clamp(45.0, 70.0) as u8;
    let late = (78.0 - 10.0 * (flexibility - 0.5)).round().clamp(68.0, 85.0) as u8;
    let mut rules = vec![
        PlanRule {
            name: "Push on".into(),
            when: PlanWhen { from_minute: early, to_minute: late, score: ScoreState::Losing, ..PlanWhen::default() },
            then: PlanAction { mentality: Some((65.0 + 15.0 * (risk - 0.5)).round().clamp(55.0, 80.0) as u8), ..PlanAction::default() },
            revert: true,
        },
        PlanRule {
            name: "All out".into(),
            when: PlanWhen { from_minute: late, score: ScoreState::Losing, ..PlanWhen::default() },
            then: PlanAction { preset: PlanPreset::ChaseGoal, ..PlanAction::default() },
            revert: true,
        },
        PlanRule {
            name: "Sit on it".into(),
            when: PlanWhen { from_minute: late, score: ScoreState::Winning, ..PlanWhen::default() },
            then: PlanAction { preset: PlanPreset::ProtectLead, ..PlanAction::default() },
            revert: true,
        },
        PlanRule {
            name: "Ten men".into(),
            when: PlanWhen { men: MenState::FewerMen, ..PlanWhen::default() },
            then: PlanAction { preset: PlanPreset::TenMen, ..PlanAction::default() },
            revert: true,
        },
        PlanRule {
            name: "Extra time".into(),
            when: PlanWhen { from_minute: 91, ..PlanWhen::default() },
            then: PlanAction { preset: PlanPreset::ExtraTime, ..PlanAction::default() },
            revert: true,
        },
    ];
    if risk < 0.45 {
        rules.push(PlanRule {
            name: "Careful with a lead".into(),
            when: PlanWhen { from_minute: early, to_minute: late, score: ScoreState::Winning, ..PlanWhen::default() },
            then: PlanAction { mentality: Some(40), ..PlanAction::default() },
            revert: true,
        });
    }
    if flexibility > 0.5 {
        rules.push(PlanRule {
            name: "Extra man".into(),
            when: PlanWhen { men: MenState::MoreMen, score: ScoreState::NotWinning, ..PlanWhen::default() },
            then: PlanAction { preset: PlanPreset::OpponentTenMen, ..PlanAction::default() },
            revert: true,
        });
    }
    MatchPlan { rules, subs: Vec::new(), delegate: false, off: false, touchline: None }
}
