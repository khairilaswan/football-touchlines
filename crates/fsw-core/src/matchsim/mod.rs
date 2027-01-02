//! Match simulation.
//!
//! [`engine`] simulates all 22 players and the ball and records a replay; it is
//! used for matches the player watches. [`quick`] is a fast statistical model
//! for every other fixture. Both read the same [`TeamSheet`]s and return the
//! same [`MatchOutcome`], so results feed the season identically.

pub mod analysis;
pub mod engine;
pub mod physics;
pub mod presentation;
pub mod quick;
pub mod realism;
mod replay_codec;

use serde::{Deserialize, Serialize};

use crate::model::{Attributes, Id, Kit, KitDetails, KitPattern, Position};
use crate::tactics::{Instructions, MatchPlan, OppInstruction, SetPieceTakers, SetPieces, Slot, SlotPlan};

pub use analysis::MatchAnalysis;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct MatchPlayer {
    pub id: Id,
    pub name: String,
    pub number: u8,
    pub natural_position: Position,
    /// Overall player ability (1–99; 0 when synthetic/unset, falling back to attributes).
    #[serde(default)]
    pub ability: u8,
    pub attributes: Attributes,
    /// Match fitness at kick-off, 0 to 1.
    pub condition: f32,
    pub injury_proneness: u8,
    pub height_cm: u8,
    /// Ability with each foot, 1 to 100; 0 when unknown.
    #[serde(default)]
    pub left_foot: u8,
    #[serde(default)]
    pub right_foot: u8,
    /// How faithfully the player sticks to instructions, 1 to 100, from
    /// personality; 0 when unknown (plays them as told).
    #[serde(default)]
    pub discipline: u8,
    /// Things the player likes to do on the pitch, whatever his role says.
    #[serde(default)]
    pub traits: Vec<crate::model::PlayerTrait>,
    /// Performance Dynamics: how easily he is swept up and the states he
    /// brings into the match (already applied to `attributes`).
    #[serde(default)]
    pub pds: MatchPds,
    /// Player reacts badly to being substituted early (from `will::Refuse::SubReluctance`).
    #[serde(default)]
    pub sub_reluctant: bool,
    /// Short-term behavioral imprints from post-match film-room coaching.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub imprints: Vec<CoachingImprint>,
}

/// Short-term behavioral adjustment picked up from post-match film-room coaching.
/// Decays after each match until `matches_left == 0`.
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct CoachingImprint {
    /// Optional teammate the player was coached to look for more often.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub target: Option<Id>,
    /// Multiplier shift on pass utility to `target` (or general passing when `target` is None).
    pub pass_bias: f32,
    /// Multiplier shift on low-xG / long-shot utility (negative = shoot less rashly).
    pub shot_bias: f32,
    /// Extra decision hesitation noise from over-coaching flair players (0.0 = none).
    pub hesitation: f32,
    /// Off-ball tracking/workrate boost when coached on defensive lapses.
    pub track_bias: f32,
    /// Matches remaining before this imprint fades out.
    pub matches_left: u8,
    /// Human-readable coaching note (e.g. "Look for Sánchez in space").
    pub label: String,
    /// Fixture ID where this imprint originated, if any.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub source_fixture: Option<u32>,
}

/// What the Performance Dynamics System brings to a match for one player.
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
pub struct MatchPds {
    /// How easily he is swept up, 0.35 to 1.65; 0 means average.
    #[serde(default)]
    pub sensitivity: f32,
    /// States he carries into the match.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub states: Vec<StateTag>,
    /// His attributes before any state, when states changed them.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub base: Option<Attributes>,
    /// His first senior match, or first for the club on a big stage.
    #[serde(default)]
    pub debut: bool,
    /// A hothead: a booking winds him up rather than calming him.
    #[serde(default)]
    pub hothead: bool,
}

impl MatchPds {
    pub fn sens(&self) -> f32 {
        if self.sensitivity <= 0.0 {
            1.0
        } else {
            self.sensitivity
        }
    }
}

/// A state as a match sees it.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct StateTag {
    pub kind: crate::pds::Kind,
    /// The human player knows about it.
    #[serde(default)]
    pub known: bool,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub cause: String,
}

/// A side's Performance Dynamics settings for a match.
#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct SidePds {
    /// How hard the manager's talks and shouts land (1 = normal).
    pub talk_power: f32,
}

impl Default for SidePds {
    fn default() -> Self {
        SidePds { talk_power: 1.0 }
    }
}

/// A state that started or ended during a match.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct PdsMark {
    pub minute: u16,
    pub team: u8,
    pub player: Id,
    pub kind: crate::pds::Kind,
    /// Started (true) or ended (false).
    pub on: bool,
}

impl MatchPlayer {
    /// How good a foot is, 0 to 1 (unknown feet count as decent).
    pub fn foot(&self, left: bool) -> f32 {
        let v = if left { self.left_foot } else { self.right_foot };
        if v == 0 {
            0.7
        } else {
            f32::from(v) / 100.0
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct TeamSheet {
    pub club_id: Id,
    pub name: String,
    pub short_name: String,
    pub kit_primary: String,
    pub kit_secondary: String,
    /// The rest of the kit the side wears today, for the 3D match view.
    /// Older sheets have none: the view falls back to plain shirts.
    #[serde(default)]
    pub kit: SheetKit,
    pub formation: String,
    pub instructions: Instructions,
    /// The eleven formation slots, in the same order as `starters`.
    pub slots: Vec<Slot>,
    pub starters: Vec<MatchPlayer>,
    pub bench: Vec<MatchPlayer>,
    /// Role, duty and instructions for each slot, in the same order as
    /// `slots`. Empty means every slot plays its default role.
    #[serde(default)]
    pub plans: Vec<SlotPlan>,
    /// Slot position defaults (without starter personalized overrides), used
    /// when a substitute without a personalized override enters a slot.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub position_plans: Vec<SlotPlan>,
    /// FM-style personalized role/instruction overrides by `(player, position)`.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub personalized: Vec<crate::tactics::PersonalizedPlan>,
    #[serde(default)]
    pub takers: SetPieceTakers,
    /// Where each slot stands out of possession, in slot order; empty means
    /// the same shape as in possession.
    #[serde(default)]
    pub oop_slots: Vec<Slot>,
    #[serde(default)]
    pub set_pieces: SetPieces,
    #[serde(default)]
    pub opposition: Vec<OppInstruction>,
    /// In-match changes decided before kick-off.
    #[serde(default)]
    pub match_plan: MatchPlan,
    /// How well drilled the side is in its tactic.
    #[serde(default)]
    pub drill: Drill,
    #[serde(default)]
    pub pds: SidePds,
    /// AI manager tactical profile for live match reading (default = average).
    #[serde(default)]
    pub ai: AiCoach,
    /// Tactical instructions refused by starters before kick-off (`(player_id, label)`).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub refused_orders: Vec<(Id, String)>,
    /// Head coach / manager display name for pre-match team news and broadcast graphics.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub manager_name: Option<String>,
    /// Matchday on-pitch captain player id, when designated.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub captain_id: Option<Id>,
    /// Starter names brought into the XI compared to the club's previous match.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub changes_in: Vec<String>,
    /// Starter names dropped from the XI compared to the club's previous match.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub changes_out: Vec<String>,
}

/// Pattern, shorts, socks, crest and goalkeeper kit of a side's kit for the
/// day. The shirt colours are `kit_primary` and `kit_secondary`.
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
pub struct SheetKit {
    pub pattern: Option<KitPattern>,
    pub shorts: String,
    pub socks: String,
    pub keeper_primary: String,
    pub keeper_secondary: String,
    pub crest: u32,
    /// How the outfield kit is cut and printed.
    #[serde(default, skip_serializing_if = "KitDetails::is_usual")]
    pub details: KitDetails,
    /// The whole goalkeeper kit. Older recordings have only its two colours.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub keeper: Option<Kit>,
}

impl SheetKit {
    /// The outfield kit `kit` and goalkeeper kit `keeper` of a club.
    pub fn of(kit: &Kit, keeper: &Kit, crest: u32) -> SheetKit {
        SheetKit {
            pattern: Some(kit.pattern),
            shorts: kit.shorts_colour().to_string(),
            socks: kit.socks_colour().to_string(),
            keeper_primary: keeper.primary.clone(),
            keeper_secondary: keeper.secondary.clone(),
            crest,
            details: kit.details.clone(),
            keeper: Some(keeper.clone()),
        }
    }
}

/// How an AI manager reads and adapts during a live match.
#[derive(Debug, Clone, Copy, Default, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct AiCoach {
    /// Manager tactical knowledge, 0..=100 (0 means average / 50).
    pub tactical: u8,
    /// Risk appetite, 0.0..=1.0 (0.0 with `tactical == 0` means 0.5).
    pub risk: f32,
    /// Tactical flexibility, 0.0..=1.0 (0.0 with `tactical == 0` means 0.5).
    pub flexibility: f32,
    /// Match stakes: +1 must win (e.g. title/relegation push), -1 happy with a draw, 0 normal.
    pub stakes: i8,
}

impl AiCoach {
    pub fn tactical_skill(&self) -> u8 {
        if self.tactical == 0 { 50 } else { self.tactical }
    }
    pub fn risk_level(&self) -> f32 {
        if self.tactical == 0 && self.risk == 0.0 { 0.5 } else { self.risk.clamp(0.0, 1.0) }
    }
    pub fn flex_level(&self) -> f32 {
        if self.tactical == 0 && self.flexibility == 0.0 { 0.5 } else { self.flexibility.clamp(0.0, 1.0) }
    }
}

/// How well drilled a side is in each part of its tactic, 0 to 1. A fully
/// drilled side (the default) plays the tactic exactly as designed; less
/// drilled sides are a step slow to press, hold shape and move.
#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct Drill {
    pub in_possession: f32,
    pub out_of_possession: f32,
    pub pressing: f32,
    pub build_up: f32,
    pub transition: f32,
    pub set_pieces: f32,
}

impl Default for Drill {
    fn default() -> Self {
        Drill { in_possession: 1.0, out_of_possession: 1.0, pressing: 1.0, build_up: 1.0, transition: 1.0, set_pieces: 1.0 }
    }
}

impl TeamSheet {
    /// The out-of-possession spot of slot `k`.
    pub fn oop_slot(&self, k: usize) -> Slot {
        match self.oop_slots.get(k) {
            Some(s) if self.oop_slots.len() == self.slots.len() => *s,
            _ => self.slots[k],
        }
    }
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum Weather {
    Clear,
    Overcast,
    Rain,
    Wind,
    Hot,
    Snow,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct MatchConditions {
    pub pitch_length: f32,
    pub pitch_width: f32,
    pub weather: Weather,
    /// False at a neutral venue (finals, play-off finals).
    pub home_advantage: bool,
    pub referee_strictness: u8,
    /// How the referee runs the game beyond strictness. Older saves and
    /// tools get the neutral referee (50 everywhere).
    #[serde(default)]
    pub referee: RefereeStyle,
    /// The state of the pitch, 0 (a bog or frozen) to 100 (perfect).
    /// 75 is a normal, good pitch and changes nothing.
    #[serde(default = "good_pitch")]
    pub pitch: u8,
    /// Degrees Celsius at kick-off (shown to the player; heat is `Weather::Hot`).
    #[serde(default = "mild")]
    pub temperature: i8,
    /// Draws go to extra time and penalties.
    pub knockout: bool,
    pub seed: u64,
    /// Goals the home and away sides carry from a first leg; a knockout
    /// second leg goes to extra time when the aggregate is level.
    #[serde(default)]
    pub aggregate: [u8; 2],
}

fn good_pitch() -> u8 {
    NEUTRAL_PITCH
}

fn mild() -> i8 {
    14
}

/// A pitch in this state plays as every match did before pitches mattered.
pub const NEUTRAL_PITCH: u8 = 75;

/// How a referee runs a match, each 0 to 100. 50 is the neutral referee
/// every match had before referees had a personality.
#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
pub struct RefereeStyle {
    /// How readily he blows for contact (high: a fussy whistle, low: lets it go).
    #[serde(default = "fifty")]
    pub whistle: u8,
    /// How often he lets play go on after a foul when the fouled side is attacking.
    #[serde(default = "fifty")]
    pub advantage: u8,
    /// How alike his decisions are (low: cards are a lottery).
    #[serde(default = "fifty")]
    pub consistency: u8,
    /// How often he gets penalty calls right.
    #[serde(default = "fifty")]
    pub accuracy: u8,
    /// Above 50 the home crowd gets to him; below 50 he leans the other way.
    #[serde(default = "fifty")]
    pub home_bias: u8,
    /// Video review: 0 when the competition has none, otherwise how well the
    /// VAR team uses it (1 to 99). It checks goals for offside and fouls in
    /// the build-up, and penalty shouts the referee waved away.
    #[serde(default, skip_serializing_if = "is_zero")]
    pub var: u8,
}

fn is_zero(v: &u8) -> bool {
    *v == 0
}

fn fifty() -> u8 {
    50
}

impl Default for RefereeStyle {
    fn default() -> Self {
        RefereeStyle { whistle: 50, advantage: 50, consistency: 50, accuracy: 50, home_bias: 50, var: 0 }
    }
}

impl MatchConditions {
    /// Whether the tie is level with these goals in this match.
    pub fn tie_level(&self, home: u8, away: u8) -> bool {
        u16::from(home) + u16::from(self.aggregate[0]) == u16::from(away) + u16::from(self.aggregate[1])
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum EventKind {
    Kickoff,
    Goal { scorer: Id, assist: Option<Id>, penalty: bool, own_goal: bool },
    Shot { player: Id, on_target: bool, xg: f32 },
    Save { keeper: Id },
    Yellow { player: Id },
    Red { player: Id },
    Injury { player: Id },
    Substitution { off: Id, on: Id },
    HalfTime,
    FullTime,
    ExtraTime,
    Penalties { home: u8, away: u8 },
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct MatchEvent {
    /// Match minute as shown on a scoreboard (stoppage time adds to `stoppage`).
    pub minute: u16,
    pub stoppage: u16,
    /// 0 = home, 1 = away, 2 = neither.
    pub team: u8,
    /// Replay frame this happened on (0 when there is no replay).
    pub frame: u32,
    pub kind: EventKind,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
pub struct TeamStats {
    pub possession: f32,
    pub shots: u16,
    pub on_target: u16,
    pub xg: f32,
    pub passes: u16,
    pub passes_completed: u16,
    pub tackles: u16,
    pub fouls: u16,
    pub corners: u16,
    pub yellow: u16,
    pub red: u16,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct PlayerMatchStats {
    pub id: Id,
    pub team: u8,
    pub minutes: u16,
    pub rating: f32,
    pub goals: u8,
    pub assists: u8,
    pub yellow: u8,
    pub red: bool,
    /// Days out injured, when injured in this match.
    pub injury_days: Option<u16>,
    pub condition_after: f32,
}

/// Positions sampled at a fixed rate. Each frame is ball x, y, height, then
/// x, y for the 22 player slots (home 0 to 10, away 11 to 21), all in
/// decimetres. A slot whose player has left the pitch is at x = -1.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Replay {
    pub fps: f32,
    pub pitch_length: f32,
    pub pitch_width: f32,
    #[serde(with = "replay_codec::positions")]
    pub frames: Vec<i16>,
    /// Three centimetre samples (ball xyz + 22 player xy pairs) ending on
    /// each legacy frame. Empty on recordings made before this track.
    #[serde(default, skip_serializing_if = "Vec::is_empty", with = "replay_codec::positions")]
    pub fine: Vec<i16>,
    pub frame_len: usize,
    /// Player id in each slot at kick-off; substitutions arrive as events.
    pub slot_players: Vec<Id>,
    /// Where each period starts, for showing the match clock.
    #[serde(default)]
    pub periods: Vec<PeriodMark>,
    /// The ball's state in each frame: the low two bits are 0 when a player
    /// has it, 1 when it is loose or in flight and 2 when it is dead; bit 2
    /// is the side in possession (0 home, 1 away). Bits 3..7 hold the
    /// carrier slot plus one (zero for no carrier or legacy state).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[serde(with = "replay_codec::possession")]
    pub ball_state: Vec<u8>,
    /// For each frame, 22 triples of bearing, vx and vy (signed dm/s).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[serde(with = "replay_codec::motion")]
    pub motion: Vec<u8>,
    /// Every ten frames, fitness and remaining burst as percentages of
    /// capacity for each slot. Bit 7 of burst indicates overdraft.
    #[serde(default, skip_serializing_if = "Vec::is_empty", with = "replay_codec::condition")]
    pub condition: Vec<u8>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub moves: Vec<presentation::Move>,
    /// Shoulder checks as [frame, observer slot, observed slot].
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub scans: Vec<[u32; 3]>,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq)]
pub struct PeriodMark {
    pub frame: u32,
    /// Minutes already played when the period starts (0, 45, 90 or 105).
    pub start_minute: u16,
    pub length_minutes: u16,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct MatchOutcome {
    pub home_goals: u8,
    pub away_goals: u8,
    pub extra_time: bool,
    pub penalties: Option<(u8, u8)>,
    pub events: Vec<MatchEvent>,
    pub stats: [TeamStats; 2],
    pub players: Vec<PlayerMatchStats>,
    pub replay: Option<Replay>,
    /// Positions, passes, shots and actions for analysis (full engine only).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub analysis: Option<Box<MatchAnalysis>>,
    /// Performance Dynamics states that started and ended during the match.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub pds: Vec<PdsMark>,
    /// Commentary notes (fouls, set pieces, offsides), for a saved match's
    /// commentary and offside replays. Only recorded matches have them.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub notes: Vec<engine::Note>,
    /// Players who clashed on the touchline after being hooked early (`SubReluctance`).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub sub_clashes: Vec<Id>,
}

impl MatchOutcome {
    /// 0 home win, 1 away win, `None` for a draw (after penalties if any).
    pub fn winner(&self) -> Option<usize> {
        if self.home_goals != self.away_goals {
            return Some(usize::from(self.away_goals > self.home_goals));
        }
        self.penalties.map(|(h, a)| usize::from(a > h))
    }
}

pub(crate) mod injury {
    crate::knobs! {
        KNOBS in "medical.injury", group "medical", section "Injury length";
        /// Shortest lay-off from a match or training injury, in days.
        pub MIN_DAYS: f64 = 3.0;
        /// Extra days for the worst injuries: MIN_DAYS + severity^SHAPE x this, severity drawn 0 to 1.
        pub SPREAD_DAYS: f64 = 90.0;
        /// How rare long injuries are: higher keeps most injuries short.
        pub SHAPE: i32 = 3;
    }
}

/// Days out for an injury, from a 0 to 1 severity roll.
pub(crate) fn injury_days(severity: f64) -> u16 {
    (injury::MIN_DAYS() + severity.powi(injury::SHAPE()) * injury::SPREAD_DAYS()).round() as u16
}
