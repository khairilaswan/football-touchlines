//! Player roles and individual instructions.
//!
//! A role belongs to a formation slot, not to a player: whoever stands in the
//! slot plays it. Each slot has a role in possession and a role out of
//! possession. Some roles only exist in one phase (a sweeper keeper is about
//! defending, a ball-playing keeper about the ball); the standard role of
//! each position works in both. There are no duties: what a duty used to say
//! ("get forward more", "stay back") is now part of the role itself, and old
//! saves have their duty folded into a role when they load.
//!
//! Each plan turns into a [`Behaviour`] the match engines read. Every
//! position's default plan gives a neutral behaviour, so a tactic left on its
//! defaults plays exactly as the engine did before roles existed.

use serde::{Deserialize, Serialize};

use crate::model::{Attributes, Id, Player, Position};
use Position::*;

/// The old duty system. Kept only so older saves load; a duty is folded into
/// the role (see [`SlotPlan::valid_for`]) and never read by the engine.
#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Hash)]
#[serde(rename_all = "snake_case")]
pub enum Duty {
    Defend,
    Support,
    Attack,
}

impl Duty {
    fn level(self) -> i8 {
        match self {
            Duty::Defend => 0,
            Duty::Support => 1,
            Duty::Attack => 2,
        }
    }
}

/// Phase-specific in-possession duty: tunes attacking posture, forward runs,
/// and rest-defence discipline without altering the out-of-possession shape.
#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Hash)]
#[serde(rename_all = "snake_case")]
pub enum IpDuty {
    Defend,
    Support,
    Attack,
    Automatic,
}

impl IpDuty {
    /// Resolves `Automatic` against Team Mentality (0..=100).
    pub fn resolve(self, mentality: u8) -> IpDuty {
        match self {
            IpDuty::Automatic => {
                if mentality < 40 {
                    IpDuty::Defend
                } else if mentality > 60 {
                    IpDuty::Attack
                } else {
                    IpDuty::Support
                }
            }
            other => other,
        }
    }

    fn step(self) -> i8 {
        match self {
            IpDuty::Defend => 0,
            IpDuty::Support | IpDuty::Automatic => 1,
            IpDuty::Attack => 2,
        }
    }
}

/// Targeted out-of-possession duty for roles where defensive posture naturally
/// splits inside the role (centre-backs: Defend / Stopper / Cover; sweeper
/// keeper: Defend / Support / Attack).
#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Hash)]
#[serde(rename_all = "snake_case")]
pub enum OopDuty {
    Defend,
    Stopper,
    Cover,
    Support,
    Attack,
}

/// Which phase of play a role is for.
#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Hash)]
#[serde(rename_all = "snake_case")]
pub enum Phase {
    /// The standard role of a position: works in and out of possession.
    Both,
    InPossession,
    OutOfPossession,
}

macro_rules! roles {
    ($($role:ident),* $(,)?) => {
        #[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Hash, PartialOrd, Ord)]
        #[serde(rename_all = "snake_case")]
        pub enum Role {
            $($role,)*
        }

        impl Role {
            pub const ALL: &'static [Role] = &[$(Role::$role),*];
        }
    };
}

// The serialised names of the first 36 roles are from older saves and must
// not change; new roles go after them.
roles!(
    // Goalkeepers
    Goalkeeper,
    SweeperKeeper,
    PlaymakingKeeper,
    // Centre-backs
    CentreBack,
    Stopper,
    CoveringDefender,
    BallPlayingDefender,
    WideCentreBack,
    // Full-backs
    FullBack,
    WingBack,
    InvertedFullBack,
    HoldingFullBack,
    // Defensive midfield
    DefensiveMidfielder,
    Anchor,
    DeepPlaymaker,
    BallWinner,
    DroppingPivot,
    // Central midfield
    CentralMidfielder,
    BoxToBox,
    Playmaker,
    Carrier,
    ChannelRunner,
    HoldingMidfielder,
    // Attacking midfield
    AttackingMidfielder,
    Creator,
    SecondStriker,
    Roamer,
    // Wide
    Winger,
    InsideForward,
    WidePlaymaker,
    WideWorker,
    // Forwards
    Striker,
    Poacher,
    TargetForward,
    FalseNine,
    PressingForward,
    AllRoundForward,
    // ----- added with separate in- and out-of-possession roles -----
    NoNonsenseKeeper,
    LineHoldingKeeper,
    NoNonsenseDefender,
    OverlappingCentreBack,
    InsideFullBack,
    AdvancedWingBack,
    PlaymakingWingBack,
    PressingFullBack,
    PressingMidfielder,
    DroppingMidfielder,
    MidfieldPlaymaker,
    TrackingAttackingMidfielder,
    CentralOutlet,
    InvertedWinger,
    WideForward,
    WideOutlet,
    AdvancedForward,
    DeepLyingForward,
    ChannelForward,
    TrackingForward,
    // ----- added with the advanced roles catalogue -----
    Libero,
    Fluidificante,
    Regista,
    SegundoVolante,
    Mezzala,
    Carrilero,
    BoxMidfielder,
    Enganche,
    Trequartista,
    Raumdeuter,
    DriftingWinger,
    WideTargetForward,
    PontaDeLanca,
);

/// Display facts about a role.
#[derive(Debug, Clone, Serialize)]
pub struct RoleInfo {
    pub role: Role,
    pub name: &'static str,
    pub description: &'static str,
    pub phase: Phase,
    /// The attributes that matter most, best first.
    pub key: Vec<&'static str>,
    /// Individual instructions this role allows (field names of
    /// [`PlayerInstructions`]); the rest are part of the role already.
    pub allows: Vec<&'static str>,
    /// What you will see the player do on the pitch, in plain words.
    pub movement: &'static str,
    /// Typical movements for the tactics board: (forward, outward, kind) in
    /// pitch fractions, where outward is towards the near touchline and
    /// kind is "ball" (with the ball) or "def" (without it).
    pub arrows: Vec<(f32, f32, &'static str)>,
    /// Built-in role tendencies per instruction key ("-1"/"0"/"1" or enum name)
    /// so the tactics UI can outline which option is the role's default.
    pub defaults: std::collections::BTreeMap<&'static str, String>,
    /// Allowed in-possession duties for this role.
    pub ip_duties: Vec<IpDuty>,
    /// Default in-possession duty (neutral baseline for the role).
    pub default_ip_duty: Option<IpDuty>,
    /// Targeted out-of-possession duties (CBs and Sweeper Keeper only).
    pub oop_duties: Vec<OopDuty>,
    /// Default out-of-possession duty when `oop_duties` is non-empty.
    pub default_oop_duty: Option<OopDuty>,
}

/// Which family of slot a position belongs to.
fn family(position: Position) -> u8 {
    match position {
        GK => 0,
        CB => 1,
        LB | RB => 2,
        DM => 3,
        CM => 4,
        AM => 5,
        LW | RW => 6,
        ST => 7,
    }
}

/// How a role takes a player's state of mind: creative roles run with a
/// good spell and keep trying when rattled; disciplined roles stay on the
/// job when flying and simplify more when rattled.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Temperament {
    Creative,
    AllRound,
    Disciplined,
}

impl Temperament {
    pub fn index(self) -> usize {
        match self {
            Temperament::Creative => 0,
            Temperament::AllRound => 1,
            Temperament::Disciplined => 2,
        }
    }
    pub fn label(self) -> &'static str {
        match self {
            Temperament::Creative => "creative",
            Temperament::AllRound => "all-round",
            Temperament::Disciplined => "disciplined",
        }
    }
}

impl Role {
    /// How the role takes a peak or a rattled state of mind.
    pub fn temperament(self) -> Temperament {
        use Role::*;
        match self {
            PlaymakingKeeper | BallPlayingDefender | Libero | PlaymakingWingBack | InvertedFullBack | DeepPlaymaker | Regista | Playmaker
            | MidfieldPlaymaker | Mezzala | Carrier | Creator | Enganche | Trequartista | Roamer | SecondStriker | FalseNine | InsideForward
            | WidePlaymaker | InvertedWinger | Raumdeuter | DriftingWinger | PontaDeLanca => Temperament::Creative,
            Goalkeeper
            | SweeperKeeper
            | NoNonsenseKeeper
            | LineHoldingKeeper
            | CentreBack
            | Stopper
            | CoveringDefender
            | NoNonsenseDefender
            | HoldingFullBack
            | Anchor
            | HoldingMidfielder
            | BallWinner
            | Carrilero
            | WideWorker
            | TrackingForward
            | TrackingAttackingMidfielder
            | DroppingPivot
            | PressingFullBack
            | PressingMidfielder => Temperament::Disciplined,
            _ => Temperament::AllRound,
        }
    }

    pub fn family(self) -> u8 {
        use Role::*;
        match self {
            Goalkeeper | SweeperKeeper | PlaymakingKeeper | NoNonsenseKeeper | LineHoldingKeeper => 0,
            CentreBack | Stopper | CoveringDefender | BallPlayingDefender | WideCentreBack | NoNonsenseDefender | OverlappingCentreBack | Libero => 1,
            FullBack | WingBack | InvertedFullBack | HoldingFullBack | InsideFullBack | AdvancedWingBack | PlaymakingWingBack | PressingFullBack
            | Fluidificante => 2,
            DefensiveMidfielder | Anchor | DeepPlaymaker | BallWinner | DroppingPivot | DroppingMidfielder | Regista | SegundoVolante => 3,
            CentralMidfielder | BoxToBox | Playmaker | Carrier | ChannelRunner | HoldingMidfielder | PressingMidfielder | MidfieldPlaymaker | Mezzala
            | Carrilero | BoxMidfielder => 4,
            AttackingMidfielder | Creator | SecondStriker | Roamer | TrackingAttackingMidfielder | CentralOutlet | Enganche | Trequartista => 5,
            Winger | InsideForward | WidePlaymaker | WideWorker | InvertedWinger | WideForward | WideOutlet | Raumdeuter | DriftingWinger
            | WideTargetForward => 6,
            Striker | Poacher | TargetForward | FalseNine | PressingForward | AllRoundForward | AdvancedForward | DeepLyingForward | ChannelForward
            | TrackingForward | PontaDeLanca => 7,
        }
    }

    pub fn phase(self) -> Phase {
        use Role::*;
        match self {
            Goalkeeper | CentreBack | FullBack | DefensiveMidfielder | CentralMidfielder | AttackingMidfielder | Winger | Striker | BallWinner
            | PressingForward | Libero | Carrilero | Trequartista | DriftingWinger => Phase::Both,
            SweeperKeeper
            | LineHoldingKeeper
            | Stopper
            | CoveringDefender
            | HoldingFullBack
            | PressingFullBack
            | Anchor
            | PressingMidfielder
            | DroppingMidfielder
            | HoldingMidfielder
            | TrackingAttackingMidfielder
            | CentralOutlet
            | WideWorker
            | WideOutlet
            | TrackingForward => Phase::OutOfPossession,
            _ => Phase::InPossession,
        }
    }

    /// Whether the role can be played in possession.
    pub fn in_possession(self) -> bool {
        self.phase() != Phase::OutOfPossession
    }

    /// Whether the role can be played out of possession.
    pub fn out_of_possession(self) -> bool {
        self.phase() != Phase::InPossession
    }

    /// Whether the role can be played from a slot.
    pub fn fits(self, position: Position) -> bool {
        use Role::*;
        let f = self.family();
        let slot = family(position);
        // Some roles also work one line up or down.
        f == slot
            || matches!((self, position), (Playmaker | BallWinner | BoxToBox | Carrier | PressingMidfielder, DM))
            || matches!((self, position), (DeepPlaymaker | BallWinner | Anchor | DroppingPivot, CM))
            || matches!((self, position), (Playmaker | Carrier, AM))
            || matches!((self, position), (SecondStriker | FalseNine | CentralOutlet, ST))
            || matches!((self, position), (InsideForward | PressingForward | Poacher | WideForward, LW | RW))
            || matches!((self, position), (WingBack | AdvancedWingBack, LW | RW))
            || matches!((self, position), (WideCentreBack | OverlappingCentreBack, LB | RB))
            || matches!((self, position), (Regista | SegundoVolante, CM))
            || matches!((self, position), (BoxMidfielder | Mezzala, AM))
            || matches!((self, position), (Trequartista | Enganche, ST))
            || matches!((self, position), (Raumdeuter | WideTargetForward, ST))
            || matches!((self, position), (Fluidificante, LW | RW))
    }

    /// Curated in-possession duties available for this role.
    pub fn allowed_ip_duties(self) -> Vec<IpDuty> {
        use IpDuty::*;
        use Role::*;
        if !self.in_possession() {
            return Vec::new();
        }
        match self {
            Goalkeeper | NoNonsenseKeeper => vec![Defend],
            PlaymakingKeeper => vec![Defend, Support],
            CentreBack | NoNonsenseDefender | InsideFullBack | DroppingPivot => vec![Defend],
            BallPlayingDefender | Libero | DefensiveMidfielder | DeepPlaymaker | BallWinner => vec![Defend, Support],
            WideCentreBack | OverlappingCentreBack | PressingForward => vec![Defend, Support, Attack],
            FullBack | WingBack | InvertedFullBack | CentralMidfielder => vec![Defend, Support, Attack, Automatic],
            Regista | Carrilero | BoxToBox | Enganche | FalseNine => vec![Support],
            SecondStriker | Roamer | Trequartista | Raumdeuter | AdvancedForward | Poacher | PontaDeLanca => vec![Attack],
            _ => vec![Support, Attack],
        }
    }

    /// Default in-possession duty matching this role's neutral baseline.
    pub fn default_ip_duty(self) -> Option<IpDuty> {
        use IpDuty::*;
        use Role::*;
        if !self.in_possession() {
            return None;
        }
        let duty = match self {
            Goalkeeper
            | NoNonsenseKeeper
            | PlaymakingKeeper
            | CentreBack
            | BallPlayingDefender
            | NoNonsenseDefender
            | WideCentreBack
            | Libero
            | InsideFullBack
            | DefensiveMidfielder
            | DeepPlaymaker
            | BallWinner
            | DroppingPivot => Defend,
            OverlappingCentreBack
            | AdvancedWingBack
            | Fluidificante
            | BoxMidfielder
            | SecondStriker
            | Roamer
            | Trequartista
            | InsideForward
            | WideForward
            | Raumdeuter
            | Striker
            | AdvancedForward
            | Poacher
            | ChannelForward
            | PontaDeLanca => Attack,
            _ => Support,
        };
        Some(duty)
    }

    /// Targeted out-of-possession duties (only where defensive posture splits
    /// cleanly inside a single role: centre-backs and sweeper keepers).
    pub fn allowed_oop_duties(self) -> Vec<OopDuty> {
        use OopDuty::*;
        match self {
            Role::CentreBack | Role::Libero => vec![Defend, Stopper, Cover],
            Role::SweeperKeeper => vec![Defend, Support, Attack],
            _ => Vec::new(),
        }
    }

    /// Default out-of-possession duty when `allowed_oop_duties` is non-empty.
    pub fn default_oop_duty(self) -> Option<OopDuty> {
        match self {
            Role::CentreBack | Role::Libero => Some(OopDuty::Defend),
            Role::SweeperKeeper => Some(OopDuty::Support),
            _ => None,
        }
    }

    pub fn info(self) -> RoleInfo {
        use Role::*;
        let (name, description, key): (&str, &str, &[&str]) = match self {
            Goalkeeper => (
                "Goalkeeper",
                "Stops shots and keeps things simple with the ball.",
                &["reflexes", "handling", "gk_positioning", "one_on_ones", "command_of_area"],
            ),
            SweeperKeeper => (
                "Sweeper keeper",
                "Stands high behind the defence and rushes out to clear balls played over the top.",
                &["rushing_out", "one_on_ones", "acceleration", "anticipation", "decisions"],
            ),
            PlaymakingKeeper => (
                "Ball-playing keeper",
                "Starts attacks with short, accurate passes and is happy on the ball under pressure.",
                &["kicking", "passing", "composure", "vision", "first_touch"],
            ),
            NoNonsenseKeeper => (
                "No-nonsense keeper",
                "Takes no risks: the ball goes long and away from danger.",
                &["kicking", "handling", "decisions", "command_of_area", "reflexes"],
            ),
            LineHoldingKeeper => (
                "Line-holding keeper",
                "Stays on the line and trusts the defence to deal with balls in behind.",
                &["reflexes", "gk_positioning", "handling", "concentration", "aerial_reach"],
            ),
            CentreBack => {
                ("Centre-back", "Holds the line, wins headers and tackles, and passes simply.", &["marking", "tackling", "heading", "positioning", "strength"])
            }
            Stopper => (
                "Stopping centre-back",
                "Steps out of the line to meet attackers early and win the ball before they turn.",
                &["tackling", "aggression", "strength", "anticipation", "bravery"],
            ),
            CoveringDefender => (
                "Covering centre-back",
                "Drops off the line to sweep up behind the other defenders.",
                &["positioning", "pace", "anticipation", "concentration", "marking"],
            ),
            BallPlayingDefender => (
                "Ball-playing centre-back",
                "Defends first, then looks for passes that break the opponents' lines.",
                &["passing", "vision", "composure", "technique", "marking"],
            ),
            NoNonsenseDefender => (
                "No-nonsense centre-back",
                "Clears the danger at the first chance and never dwells on the ball.",
                &["heading", "tackling", "strength", "marking", "bravery"],
            ),
            WideCentreBack => (
                "Wide centre-back",
                "Steps out wide with the ball and supports the wide players in the channel.",
                &["dribbling", "pace", "passing", "tackling", "stamina"],
            ),
            OverlappingCentreBack => (
                "Overlapping centre-back",
                "In a back three, runs past the wide player on the outside to cross.",
                &["stamina", "pace", "crossing", "dribbling", "off_ball"],
            ),
            FullBack => ("Full-back", "Defends the flank and supports attacks when it is safe.", &["tackling", "marking", "pace", "stamina", "crossing"]),
            WingBack => ("Wing-back", "Covers the whole flank, gets forward and delivers crosses.", &["stamina", "pace", "crossing", "work_rate", "dribbling"]),
            InvertedFullBack => (
                "Inverted wing-back",
                "Steps inside into midfield in possession to add a passer in the middle.",
                &["passing", "decisions", "composure", "first_touch", "technique"],
            ),
            InsideFullBack => (
                "Inside full-back",
                "Tucks in beside the centre-backs in possession, making a back three behind the ball.",
                &["positioning", "tackling", "passing", "marking", "composure"],
            ),
            AdvancedWingBack => (
                "Advanced wing-back",
                "Plays almost as a winger: pushes high and wide and lives in the final third.",
                &["stamina", "crossing", "dribbling", "pace", "off_ball"],
            ),
            PlaymakingWingBack => (
                "Playmaking wing-back",
                "Comes inside from the flank to receive and pick passes; teammates look for them.",
                &["passing", "vision", "first_touch", "technique", "decisions"],
            ),
            HoldingFullBack => (
                "Holding full-back",
                "Stays at home out of possession and tucks in to protect the centre-backs.",
                &["marking", "tackling", "positioning", "concentration", "strength"],
            ),
            PressingFullBack => (
                "Pressing full-back",
                "Steps up aggressively to close down the opposing winger early.",
                &["work_rate", "tackling", "acceleration", "aggression", "stamina"],
            ),
            DefensiveMidfielder => {
                ("Defensive midfielder", "Screens the defence and recycles possession.", &["positioning", "tackling", "passing", "decisions", "work_rate"])
            }
            Anchor => (
                "Screening midfielder",
                "Sits in front of the defence out of possession and blocks the passing lanes into it.",
                &["positioning", "anticipation", "concentration", "marking", "tackling"],
            ),
            DeepPlaymaker => (
                "Deep-lying playmaker",
                "Dictates play from deep; the team looks for them first.",
                &["passing", "vision", "composure", "decisions", "technique"],
            ),
            BallWinner => {
                ("Ball-winning midfielder", "Hunts the ball and closes down aggressively.", &["tackling", "work_rate", "aggression", "stamina", "bravery"])
            }
            DroppingPivot => (
                "Half-back",
                "Drops between the centre-backs in possession to build from the back.",
                &["passing", "positioning", "composure", "decisions", "tackling"],
            ),
            PressingMidfielder => (
                "Pressing midfielder",
                "Jumps out of the midfield line to press the ball whenever it comes near.",
                &["work_rate", "stamina", "aggression", "tackling", "acceleration"],
            ),
            DroppingMidfielder => (
                "Dropping midfielder",
                "Drops into the back line out of possession to make an extra defender.",
                &["positioning", "marking", "tackling", "heading", "concentration"],
            ),
            CentralMidfielder => (
                "Central midfielder",
                "Links defence and attack and does a bit of everything.",
                &["passing", "decisions", "work_rate", "tackling", "first_touch"],
            ),
            BoxToBox => (
                "Box-to-box midfielder",
                "Runs between both boxes, arriving late in attack and tracking back.",
                &["stamina", "work_rate", "off_ball", "tackling", "passing"],
            ),
            Playmaker => (
                "Advanced playmaker",
                "Finds pockets between the lines and tries to unlock the defence.",
                &["vision", "passing", "first_touch", "technique", "decisions"],
            ),
            MidfieldPlaymaker => (
                "Midfield playmaker",
                "Controls the tempo from the middle of the pitch with short and long passes.",
                &["passing", "vision", "decisions", "composure", "teamwork"],
            ),
            Carrier => ("Ball carrier", "Drives forward with the ball at their feet.", &["dribbling", "balance", "agility", "pace", "first_touch"]),
            ChannelRunner => (
                "Wide central midfielder",
                "Drifts wide into the half-space and runs into the channels.",
                &["off_ball", "dribbling", "pace", "passing", "crossing"],
            ),
            HoldingMidfielder => (
                "Screening central midfielder",
                "Holds the middle out of possession instead of chasing the ball.",
                &["positioning", "tackling", "concentration", "teamwork", "anticipation"],
            ),
            AttackingMidfielder => (
                "Attacking midfielder",
                "Works between the lines, links up and shoots when it opens.",
                &["passing", "first_touch", "vision", "long_shots", "off_ball"],
            ),
            Creator => (
                "Number ten",
                "Finds pockets of space behind the forwards and makes the final pass.",
                &["vision", "passing", "first_touch", "composure", "flair"],
            ),
            SecondStriker => (
                "Shadow striker",
                "Plays off the striker and arrives in the box to score.",
                &["off_ball", "finishing", "composure", "anticipation", "acceleration"],
            ),
            Roamer => ("Free role", "Drifts anywhere to find the ball and run at defenders.", &["dribbling", "vision", "flair", "off_ball", "first_touch"]),
            TrackingAttackingMidfielder => (
                "Tracking attacking midfielder",
                "Drops back to follow the opposing midfield runner out of possession.",
                &["work_rate", "stamina", "positioning", "tackling", "teamwork"],
            ),
            CentralOutlet => (
                "Central outlet",
                "Stays high out of possession to be ready for the counter-attack.",
                &["off_ball", "pace", "first_touch", "acceleration", "anticipation"],
            ),
            Winger => ("Winger", "Hugs the touchline, beats the full-back and crosses.", &["crossing", "dribbling", "pace", "acceleration", "agility"]),
            InvertedWinger => (
                "Inverted winger",
                "Starts wide and comes inside onto the stronger foot to pass and shoot.",
                &["dribbling", "passing", "technique", "vision", "long_shots"],
            ),
            InsideForward => ("Inside forward", "Cuts in from the flank to shoot.", &["dribbling", "finishing", "pace", "off_ball", "long_shots"]),
            WideForward => (
                "Wide forward",
                "A forward who starts wide and attacks the space behind the full-back.",
                &["off_ball", "finishing", "pace", "acceleration", "dribbling"],
            ),
            WidePlaymaker => ("Wide playmaker", "Comes inside from the flank to create.", &["passing", "vision", "first_touch", "dribbling", "decisions"]),
            WideWorker => (
                "Tracking winger",
                "Follows the opposing full-back back and helps out the defender behind.",
                &["work_rate", "stamina", "tackling", "positioning", "teamwork"],
            ),
            WideOutlet => {
                ("Wide outlet", "Stays high and wide out of possession, ready to break.", &["pace", "acceleration", "off_ball", "dribbling", "anticipation"])
            }
            Striker => {
                ("Centre forward", "Leads the line, runs in behind and finishes chances.", &["finishing", "off_ball", "composure", "first_touch", "pace"])
            }
            AdvancedForward => (
                "Advanced forward",
                "Plays on the last defender's shoulder and attacks the space in behind.",
                &["off_ball", "pace", "finishing", "acceleration", "composure"],
            ),
            DeepLyingForward => (
                "Deep-lying forward",
                "Drops to link play, holds it up and brings others into the game.",
                &["first_touch", "passing", "strength", "decisions", "finishing"],
            ),
            Poacher => (
                "Poacher",
                "Lives on the last defender's shoulder and in the six-yard box.",
                &["finishing", "off_ball", "composure", "anticipation", "acceleration"],
            ),
            TargetForward => (
                "Target forward",
                "A focal point for long balls who holds it up and wins headers.",
                &["strength", "heading", "jumping", "first_touch", "bravery"],
            ),
            FalseNine => {
                ("False nine", "Drops off the line into midfield to drag defenders out.", &["passing", "vision", "first_touch", "dribbling", "technique"])
            }
            PressingForward => {
                ("Pressing forward", "Harries defenders from the front and works the channels.", &["work_rate", "stamina", "aggression", "pace", "finishing"])
            }
            ChannelForward => (
                "Channel forward",
                "Pulls wide into the channels to stretch the back line and cross.",
                &["off_ball", "pace", "dribbling", "crossing", "stamina"],
            ),
            AllRoundForward => {
                ("All-round forward", "Can do everything: hold up, link, dribble and score.", &["finishing", "first_touch", "dribbling", "strength", "passing"])
            }
            TrackingForward => (
                "Tracking centre forward",
                "Drops into midfield out of possession to shield the opposing pivot.",
                &["work_rate", "positioning", "stamina", "teamwork", "tackling"],
            ),
            Libero => (
                "Libero",
                "Sweeps up behind the other centre-backs without the ball, then steps out into midfield with it to start attacks.",
                &["passing", "composure", "anticipation", "vision", "positioning"],
            ),
            Fluidificante => (
                "Fluidificante",
                "The Italian flowing full-back: bombs up and down the whole flank and overlaps every time the ball is on their side.",
                &["stamina", "pace", "crossing", "work_rate", "off_ball"],
            ),
            Regista => (
                "Regista",
                "The conductor: drops between the centre-backs to collect the ball and plays every kind of pass. Everything goes through them.",
                &["passing", "vision", "composure", "technique", "decisions"],
            ),
            SegundoVolante => (
                "Segundo volante",
                "Starts as a holding midfielder, then charges forward late to arrive at the edge of the box and shoot.",
                &["off_ball", "stamina", "long_shots", "work_rate", "tackling"],
            ),
            Mezzala => (
                "Mezzala",
                "A central midfielder who drifts out into the half-space and runs into the channel beside the full-back.",
                &["off_ball", "dribbling", "passing", "stamina", "vision"],
            ),
            Carrilero => (
                "Carrilero",
                "The shuttler: slides across to the side the ball is on, covers the wide areas and keeps passes simple.",
                &["stamina", "work_rate", "teamwork", "positioning", "passing"],
            ),
            BoxMidfielder => (
                "Box midfielder",
                "Pushes up to stand next to the striker whenever the ball is in the final third, adding a body in the box.",
                &["off_ball", "finishing", "heading", "composure", "anticipation"],
            ),
            Enganche => (
                "Enganche",
                "The classic hook: stays still in the middle between the lines, waits for the ball and picks the final pass. Never runs beyond.",
                &["vision", "passing", "first_touch", "composure", "technique"],
            ),
            Trequartista => (
                "Trequartista",
                "A free spirit behind or beside the striker: goes wherever the ball is and does not track back.",
                &["flair", "vision", "dribbling", "first_touch", "technique"],
            ),
            Raumdeuter => (
                "Raumdeuter",
                "The space investigator: starts wide but hunts the gaps between defenders and turns up in the box.",
                &["off_ball", "anticipation", "finishing", "composure", "concentration"],
            ),
            DriftingWinger => (
                "Drifting winger",
                "Drifts inside into the half-space with the ball, and drops back to the touchline to track the full-back without it.",
                &["dribbling", "passing", "work_rate", "off_ball", "stamina"],
            ),
            WideTargetForward => (
                "Wide target forward",
                "A tall forward stationed on the flank to win long balls and headers against the full-back.",
                &["heading", "jumping", "strength", "first_touch", "bravery"],
            ),
            PontaDeLanca => (
                "Ponta de lança",
                "The Brazilian spearhead: slips into the gap between the centre-backs and finishes everything near goal.",
                &["finishing", "off_ball", "anticipation", "composure", "acceleration"],
            ),
        };
        RoleInfo {
            role: self,
            name,
            description,
            phase: self.phase(),
            key: key.to_vec(),
            allows: self.allows(),
            movement: self.movement_text(),
            arrows: self.arrows(),
            defaults: self.instruction_defaults(),
            ip_duties: self.allowed_ip_duties(),
            default_ip_duty: self.default_ip_duty(),
            oop_duties: self.allowed_oop_duties(),
            default_oop_duty: self.default_oop_duty(),
        }
    }

    /// Computes this role's built-in instruction tendencies from its actual
    /// match-engine `Behaviour` profile so the tactics UI can outline which
    /// option is the role's default.
    pub fn instruction_defaults(self) -> std::collections::BTreeMap<&'static str, String> {
        let pos = match self.family() {
            0 => GK,
            1 => CB,
            2 => LB,
            3 => DM,
            4 => CM,
            5 => AM,
            6 => LW,
            _ => ST,
        };
        let base = Behaviour::neutral(pos);
        let mut b = base;
        if self.in_possession() {
            in_possession(self, &mut b);
        }
        if self.out_of_possession() {
            out_of_possession(self, &mut b);
        }
        let mut out = std::collections::BTreeMap::new();
        let lean = |val: f32, hi: f32, lo: f32| -> String {
            if val > hi {
                "1".into()
            } else if val < lo {
                "-1".into()
            } else {
                "0".into()
            }
        };
        if self.in_possession() {
            out.insert("shooting", lean(b.shoot, 1.12, 0.88));
            out.insert("dribbling", lean(b.dribble, 1.12, 0.88));
            let pass = if b.risk > 1.12 {
                "1"
            } else if b.short > 1.12 || b.risk < 0.88 {
                "-1"
            } else {
                "0"
            };
            out.insert("passing", pass.into());
            out.insert("crossing", lean(b.cross, 1.12, 0.88));
            let fwd = if b.runs > base.runs + 0.15 || b.advance > 0.06 {
                "1"
            } else if b.stay_back || b.runs < base.runs - 0.15 || b.advance < -0.04 {
                "-1"
            } else {
                "0"
            };
            out.insert("forward_runs", fwd.into());
            out.insert("width", lean(b.width, 0.04, -0.04));
            out.insert("through_balls", lean(b.through, 1.12, 0.88));
            let dd = if b.cut_inside > 0.2 {
                "cut_inside"
            } else if b.cut_inside < -0.2 {
                "run_wide"
            } else {
                "standard"
            };
            out.insert("dribble_direction", dd.into());
            let cf = if b.cross_from > 0.15 {
                "byline"
            } else if b.cross_from < -0.15 {
                "deep"
            } else {
                "standard"
            };
            out.insert("cross_from", cf.into());
            if b.hold_up {
                out.insert("hold_up", "true".into());
            }
            if b.roam >= 0.05 {
                out.insert("roam", "true".into());
            }
            if b.stay_back || b.max_x <= 0.45 {
                out.insert("stay_back", "true".into());
            }
            if matches!(self, Role::ChannelRunner | Role::ChannelForward | Role::AdvancedForward | Role::Mezzala) {
                out.insert("channels", "true".into());
            }
        }
        if self.out_of_possession() {
            out.insert("pressing", lean(b.press, 0.12, -0.12));
            out.insert("tackling", lean(b.tackle, 1.12, 0.88));
            if b.mark_tight {
                out.insert("mark_tightly", "true".into());
            }
            if b.outlet {
                out.insert("stay_forward", "true".into());
            }
        }
        out.insert("effort", b.effort.to_string());
        out
    }

    /// The individual instructions that make sense for the role.
    pub fn allows(self) -> Vec<&'static str> {
        let mut v = Vec::new();
        if self.in_possession() {
            match self.family() {
                0 => v.extend(["passing"]),
                1 => v.extend(["passing", "dribbling", "forward_runs"]),
                _ => v.extend(["shooting", "dribbling", "dribble_direction", "passing", "forward_runs", "width", "channels", "freedom"]),
            }
            if matches!(self.family(), 2 | 4 | 5 | 6 | 7) || matches!(self, Role::WideCentreBack | Role::OverlappingCentreBack) {
                v.extend(["crossing", "cross_from", "cross_target"]);
            }
            if self.family() == 7 || matches!(self, Role::Creator | Role::SecondStriker | Role::AttackingMidfielder) {
                v.push("hold_up");
            }
            if self.family() != 0 {
                v.extend(["through_balls", "zone", "run"]);
            }
            if matches!(self.family(), 1 | 2 | 3) {
                v.push("stay_back");
            }
            if matches!(self.family(), 2 | 4 | 5 | 6 | 7) {
                v.extend(["attack_space", "third_man", "weak_side", "drop_deeper"]);
            }
            if matches!(self.family(), 2 | 6) || matches!(self, Role::WideCentreBack | Role::OverlappingCentreBack) {
                v.push("cutbacks");
            }
        }
        if self.out_of_possession() && self.family() != 0 {
            v.extend(["pressing", "tackling", "mark_tightly", "mark", "press_player", "protect"]);
            if matches!(self.family(), 3 | 4 | 5) {
                v.push("shadow_playmaker");
            }
            if matches!(self.family(), 3 | 4 | 6) {
                v.push("cover_full_back");
            }
            if matches!(self.family(), 5 | 6 | 7) {
                v.push("stay_forward");
            }
        }
        if self.family() != 0 {
            v.push("effort");
        }
        v
    }
}

/// A movement pattern the 2D engine plays out for a role. Each one moves
/// the player somewhere you can see on the pitch, depending on where the
/// ball is.
#[derive(Debug, Clone, Copy, Default, Serialize, Deserialize, PartialEq, Eq, Hash)]
#[serde(rename_all = "snake_case")]
pub enum Movement {
    #[default]
    None,
    /// Drops between the centre-backs while the team builds from the back.
    DropBetweenCentreBacks,
    /// A defender who steps up into midfield once the ball is past halfway.
    StepIntoMidfield,
    /// Drifts into the half-space and runs into the channel.
    HalfSpaceRun,
    /// Slides across towards the side the ball is on.
    Shuttle,
    /// Holds back during build-up, then arrives at the edge of the box.
    LateBoxRun,
    /// Steps up beside the striker when the ball reaches the final third.
    BoxCrash,
    /// Stays still in the middle, between the opponent's lines.
    StayCentral,
    /// Goes wherever the ball is.
    FreeRoam,
    /// Hunts the biggest gap in the opponent's back line.
    HuntSpace,
    /// Runs past on the outside whenever the ball is on their flank.
    Overlap,
    /// Comes inside into the half-space once the ball is in the opponent's half.
    InsideDrift,
    /// Holds the touchline high up for long balls.
    StayWide,
}

/// Where a role goes without the ball, beyond its spot in the shape.
#[derive(Debug, Clone, Copy, Default, Serialize, Deserialize, PartialEq, Eq, Hash)]
#[serde(rename_all = "snake_case")]
pub enum DefMovement {
    #[default]
    None,
    /// Sits a few yards behind the defensive line to sweep up.
    Sweep,
    /// Slides across to cover the flank on the ball's side.
    CoverWide,
}

impl Role {
    /// The movement pattern a role plays with the ball.
    pub fn movement(self) -> Movement {
        use Role::*;
        match self {
            Regista | DroppingPivot => Movement::DropBetweenCentreBacks,
            Libero => Movement::StepIntoMidfield,
            Mezzala => Movement::HalfSpaceRun,
            Carrilero => Movement::Shuttle,
            SegundoVolante => Movement::LateBoxRun,
            BoxMidfielder => Movement::BoxCrash,
            Enganche => Movement::StayCentral,
            Trequartista => Movement::FreeRoam,
            Raumdeuter | PontaDeLanca => Movement::HuntSpace,
            Fluidificante => Movement::Overlap,
            DriftingWinger => Movement::InsideDrift,
            WideTargetForward => Movement::StayWide,
            _ => Movement::None,
        }
    }

    /// The movement pattern a role plays without the ball.
    pub fn def_movement(self) -> DefMovement {
        match self {
            Role::Libero => DefMovement::Sweep,
            Role::Carrilero => DefMovement::CoverWide,
            _ => DefMovement::None,
        }
    }

    /// What you will see the player do, in plain words.
    pub fn movement_text(self) -> &'static str {
        use Role::*;
        match self {
            Goalkeeper => "Stays on a normal line and keeps it simple.",
            SweeperKeeper => "Stands well off the line and races out to balls played in behind.",
            PlaymakingKeeper => "Offers short passes to the defenders and plays out from the back.",
            NoNonsenseKeeper => "Kicks long whenever the ball comes back to them.",
            LineHoldingKeeper => "Stays on the goal line.",
            CentreBack => "Holds the line with the other centre-back.",
            Stopper => "Steps out of the line to meet the forward who drops short.",
            CoveringDefender => "Drops a yard behind the line to cover.",
            BallPlayingDefender => "Stays in the line but looks for long passes forward.",
            NoNonsenseDefender => "Stays in the line and clears it first time.",
            WideCentreBack => "Steps out wide into the channel with the ball.",
            OverlappingCentreBack => "Runs past the wide player on the outside.",
            Libero => "Without the ball, sits behind the other centre-backs. With it, steps up into midfield.",
            FullBack => "Gets forward a little when the ball is safe.",
            WingBack => "Pushes high and wide down the flank.",
            InvertedFullBack => "Moves inside into midfield when the team has the ball.",
            InsideFullBack => "Tucks in beside the centre-backs to make a back three.",
            AdvancedWingBack => "Lives high up the flank, almost as a winger.",
            PlaymakingWingBack => "Comes inside from the flank to receive.",
            HoldingFullBack => "Stays back and tucks in.",
            PressingFullBack => "Jumps up to press the winger early.",
            Fluidificante => "Overlaps all the way to the byline whenever the ball is on their flank.",
            DefensiveMidfielder => "Sits in front of the defence.",
            Anchor => "Stays in front of the defence and blocks passing lanes.",
            DeepPlaymaker => "Stays deep and asks for the ball.",
            BallWinner => "Leaves position to hunt the ball.",
            DroppingPivot => "Drops between the centre-backs, who split wide, while the team builds up.",
            DroppingMidfielder => "Drops into the back line without the ball.",
            Regista => "Drops between the centre-backs to collect the ball, then steps up as play moves forward.",
            SegundoVolante => "Stays deep while the team builds up, then bursts forward to the edge of the box.",
            CentralMidfielder => "Moves with play between the boxes.",
            BoxToBox => "Runs up and down between both boxes.",
            Playmaker => "Drifts into pockets between the lines.",
            MidfieldPlaymaker => "Drifts around the middle to collect the ball.",
            Carrier => "Drives forward with the ball.",
            ChannelRunner => "Drifts wide into the half-space.",
            HoldingMidfielder => "Holds the centre without the ball.",
            PressingMidfielder => "Jumps out of the line to press.",
            Mezzala => "Drifts out into the half-space, then runs into the channel beside the full-back.",
            Carrilero => "Slides across to the ball's side and covers the flank.",
            BoxMidfielder => "Steps up beside the striker whenever the ball is in the final third.",
            AttackingMidfielder => "Moves between the lines and arrives late.",
            Creator => "Finds pockets behind the forwards.",
            SecondStriker => "Runs beyond the striker into the box.",
            Roamer => "Drifts wherever the space is.",
            TrackingAttackingMidfielder => "Drops back to follow the runner.",
            CentralOutlet => "Stays high without the ball.",
            Enganche => "Stands still in the middle between the opponent's lines and waits for the ball.",
            Trequartista => "Goes wherever the ball is and stays up when it is lost.",
            Winger => "Hugs the touchline.",
            InvertedWinger => "Starts wide and comes inside.",
            InsideForward => "Cuts inside towards goal.",
            WideForward => "Runs in behind the full-back.",
            WidePlaymaker => "Comes inside to create.",
            WideWorker => "Tracks the full-back all the way back.",
            WideOutlet => "Stays high and wide without the ball.",
            Raumdeuter => "Leaves the flank to find the biggest gap in the back line.",
            DriftingWinger => "Drifts inside into the half-space with the ball, back to the touchline without it.",
            WideTargetForward => "Holds the touchline high up as a target for long balls.",
            Striker => "Leads the line and runs in behind.",
            Poacher => "Stays on the last defender's shoulder.",
            TargetForward => "Holds the ball up with their back to goal.",
            FalseNine => "Drops off the line into midfield.",
            PressingForward => "Chases the defenders.",
            AllRoundForward => "Mixes dropping short and running in behind.",
            AdvancedForward => "Plays on the last defender's shoulder.",
            DeepLyingForward => "Drops short to link play.",
            ChannelForward => "Pulls wide into the channels.",
            TrackingForward => "Drops into midfield without the ball.",
            PontaDeLanca => "Slips into the gap between the centre-backs.",
        }
    }

    /// Arrows for the tactics board, from the role's movement (see
    /// [`RoleInfo::arrows`]).
    pub fn arrows(self) -> Vec<(f32, f32, &'static str)> {
        use Role::*;
        let mut v: Vec<(f32, f32, &'static str)> = match self.movement() {
            Movement::DropBetweenCentreBacks => vec![(-0.14, -0.2, "ball")],
            Movement::StepIntoMidfield => vec![(0.16, -0.05, "ball")],
            Movement::HalfSpaceRun => vec![(0.06, 0.1, "ball"), (0.16, 0.12, "ball")],
            Movement::Shuttle => vec![(0.0, 0.14, "ball"), (0.0, -0.14, "ball")],
            Movement::LateBoxRun => vec![(0.22, -0.05, "ball")],
            Movement::BoxCrash => vec![(0.2, -0.03, "ball")],
            Movement::StayCentral => vec![(0.03, -0.12, "ball")],
            Movement::FreeRoam => vec![(0.06, 0.15, "ball"), (0.06, -0.15, "ball")],
            Movement::HuntSpace => vec![(0.1, -0.18, "ball")],
            Movement::Overlap => vec![(0.3, 0.04, "ball")],
            Movement::InsideDrift => vec![(0.04, -0.16, "ball")],
            Movement::StayWide => vec![(0.06, 0.06, "ball")],
            Movement::None => match self {
                WingBack | AdvancedWingBack | OverlappingCentreBack => vec![(0.18, 0.04, "ball")],
                InvertedFullBack | InsideFullBack | PlaymakingWingBack => vec![(0.05, -0.2, "ball")],
                WideCentreBack => vec![(0.06, 0.1, "ball")],
                BoxToBox | SecondStriker => vec![(0.15, 0.0, "ball")],
                ChannelRunner | ChannelForward => vec![(0.06, 0.1, "ball")],
                InsideForward | InvertedWinger | WidePlaymaker => vec![(0.06, -0.14, "ball")],
                WideForward | AdvancedForward | Poacher => vec![(0.1, 0.0, "ball")],
                FalseNine | DeepLyingForward => vec![(-0.12, 0.0, "ball")],
                Roamer | Playmaker | Creator => vec![(0.04, 0.12, "ball")],
                Carrier => vec![(0.12, 0.0, "ball")],
                _ => vec![],
            },
        };
        match self.def_movement() {
            DefMovement::Sweep => v.push((-0.06, -0.05, "def")),
            DefMovement::CoverWide => v.push((-0.03, 0.14, "def")),
            DefMovement::None => match self {
                Stopper | PressingFullBack | PressingMidfielder | BallWinner | PressingForward => v.push((0.08, 0.0, "def")),
                CoveringDefender => v.push((-0.04, 0.0, "def")),
                DroppingMidfielder | TrackingForward | TrackingAttackingMidfielder | WideWorker => v.push((-0.1, 0.0, "def")),
                CentralOutlet | WideOutlet | Trequartista => v.push((0.06, 0.0, "def")),
                DriftingWinger => v.push((-0.08, 0.06, "def")),
                SweeperKeeper => v.push((0.06, 0.0, "def")),
                _ => {}
            },
        }
        v
    }
}

/// Default role for a slot position; it plays exactly like the engine's
/// position baseline, in and out of possession.
pub fn default_role(position: Position) -> Role {
    match position {
        GK => Role::Goalkeeper,
        CB => Role::CentreBack,
        LB | RB => Role::FullBack,
        DM => Role::DefensiveMidfielder,
        CM => Role::CentralMidfielder,
        AM => Role::AttackingMidfielder,
        LW | RW => Role::Winger,
        ST => Role::Striker,
    }
}

/// The duty an old save's default role had at a position.
fn legacy_duty(position: Position) -> Duty {
    match position {
        GK | CB | DM => Duty::Defend,
        LB | RB | CM | AM => Duty::Support,
        LW | RW | ST => Duty::Attack,
    }
}

/// The in-possession roles a slot offers.
pub fn roles_for(position: Position) -> Vec<Role> {
    Role::ALL.iter().copied().filter(|r| r.fits(position) && r.in_possession()).collect()
}

/// The out-of-possession roles a slot offers.
pub fn oop_roles_for(position: Position) -> Vec<Role> {
    Role::ALL.iter().copied().filter(|r| r.fits(position) && r.out_of_possession()).collect()
}

/// Less (-1), default (0) or more (1).
pub type Lean = i8;

macro_rules! pick {
    ($(#[$m:meta])* $name:ident { $first:ident $(, $rest:ident)* $(,)? }) => {
        $(#[$m])*
        #[derive(Debug, Clone, Copy, Default, Serialize, Deserialize, PartialEq, Eq, Hash)]
        #[serde(rename_all = "snake_case")]
        pub enum $name {
            #[default]
            $first,
            $($rest,)*
        }
    };
}

pick!(
    /// Which way to carry the ball.
    DribbleDirection { Standard, CutInside, RunWide }
);
pick!(
    /// Where to cross from.
    CrossFrom { Standard, Byline, Deep }
);
pick!(
    /// Where to aim crosses.
    CrossTarget { Any, NearPost, Centre, FarPost, TargetForward }
);
pick!(
    /// The space a player attacks in possession.
    AttackSpace { Auto, HalfSpace, Wide, Box }
);

/// A box on the pitch a player stays inside in possession, in the team's
/// frame (x from own goal 0 to the opponent's goal 1, y from the left
/// touchline 0 to the right 1).
#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq)]
pub struct MoveZone {
    pub x0: f32,
    pub x1: f32,
    pub y0: f32,
    pub y1: f32,
}

impl MoveZone {
    /// The zone with its corners in order and a sensible minimum size.
    pub fn cleaned(self) -> Self {
        let (x0, x1) = (self.x0.min(self.x1).clamp(0.05, 0.95), self.x0.max(self.x1).clamp(0.05, 0.95));
        let (y0, y1) = (self.y0.min(self.y1).clamp(0.0, 1.0), self.y0.max(self.y1).clamp(0.0, 1.0));
        MoveZone { x0, x1: x1.max(x0 + 0.1).min(0.98), y0, y1: y1.max(y0 + 0.1).min(1.0) }
    }
}

/// Individual instructions on top of the roles.
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct PlayerInstructions {
    // ----- in possession -----
    pub shooting: Lean,
    pub dribbling: Lean,
    /// Take fewer (-1) or more (1) risks with passes.
    pub passing: Lean,
    pub crossing: Lean,
    pub forward_runs: Lean,
    /// Sit narrower (-1) or stay wider (1).
    pub width: Lean,
    /// Move into the channels between full-back and centre-back.
    pub channels: bool,
    /// Follow the tactical position strictly (freedom of movement).
    pub hold_position: bool,
    /// Roam from position.
    pub roam: bool,
    pub dribble_direction: DribbleDirection,
    /// Hold the ball up and wait for support.
    pub hold_up: bool,
    pub cross_from: CrossFrom,
    pub cross_target: CrossTarget,
    // ----- out of possession -----
    pub pressing: Lean,
    /// Ease off (-1) or tackle harder (1).
    pub tackling: Lean,
    pub mark_tightly: bool,
    /// Man-mark whoever plays in this opposition position.
    pub mark_position: Option<Position>,
    /// Man-mark this opposition player when they play.
    pub mark_player: Option<Id>,
    // ----- added later; all default to no change -----
    /// Never leave the defensive position to join attacks.
    pub stay_back: bool,
    pub attack_space: AttackSpace,
    /// Fewer (-1) or more (1) passes in behind for runners.
    pub through_balls: Lean,
    /// Pull the ball back from the byline instead of crossing.
    pub cutbacks: bool,
    /// Drift to the side away from the ball, ready for a switch.
    pub weak_side: bool,
    /// Run beyond when a teammate lays the ball off.
    pub third_man: bool,
    /// Stay up the pitch when the team loses the ball.
    pub stay_forward: bool,
    /// Come short to receive, and drop off when defending.
    pub drop_deeper: bool,
    /// Close down this opposition player whenever they have the ball.
    pub press_player: Option<Id>,
    /// Cover the teammate in this formation slot when defending.
    pub protect: Option<u8>,
    /// Stay close to the opponent's playmaker.
    pub shadow_playmaker: bool,
    /// Drop into the full-back's spot when they are caught upfield.
    pub cover_full_back: bool,
    /// Stay inside this area in possession.
    pub zone: Option<MoveZone>,
    /// A run the manager drew on the board.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub run: Option<super::custom::CustomRun>,
    // ----- live dark-arts & targeting directives -----
    /// Wind up and seek 1v1 contact with this opponent (e.g. a booked player) to draw fouls / 2nd yellow.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub provoke_player: Option<Id>,
    /// Heavy physical treatment on this opponent (rattles composure & stamina, raises foul/card risk).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub rough_up_player: Option<Id>,
    /// Extreme reckless targeting on this opponent (personality-gated; huge red-card, VAR & scandal risk).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub reckless_player: Option<Id>,
    /// Funnel attacks and dribbles directly at this weak, tired, or booked opponent.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub isolate_player: Option<Id>,
    /// Seek contact and go down easily in dangerous areas to win free kicks or penalties (risks diving yellow).
    pub draw_fouls: bool,
    /// Shield the ball near corners and run down the clock late in games (risks time-wasting yellow).
    pub time_waste: bool,
    /// Energy effort lean: conserve (-1), automatic (0), or push hard / burst (1).
    pub effort: Lean,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct SlotPlan {
    /// The role in possession.
    pub role: Role,
    /// The role out of possession; `None` keeps the in-possession role when
    /// it works in both phases, else the position's standard role.
    #[serde(default)]
    pub oop_role: Option<Role>,
    /// Phase-specific in-possession duty; `None` uses the role's default duty.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ip_duty: Option<IpDuty>,
    /// Targeted out-of-possession duty (CBs and Sweeper Keeper); `None` uses default.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub oop_duty: Option<OopDuty>,
    /// Only in saves from before duties were dropped; folded into the roles.
    #[serde(default, skip_serializing)]
    pub duty: Option<Duty>,
    #[serde(default)]
    pub instructions: PlayerInstructions,
    /// A custom role (the manager's own, or a legend's) built on `role`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub custom: Option<super::custom::CustomRole>,
}

impl SlotPlan {
    pub fn default_for(position: Position) -> Self {
        SlotPlan {
            role: default_role(position),
            oop_role: None,
            ip_duty: None,
            oop_duty: None,
            duty: None,
            instructions: PlayerInstructions::default(),
            custom: None,
        }
    }

    pub fn new(role: Role, oop_role: Option<Role>) -> Self {
        SlotPlan {
            role,
            oop_role,
            ip_duty: None,
            oop_duty: None,
            duty: None,
            instructions: PlayerInstructions::default(),
            custom: None,
        }
    }

    /// The role played out of possession in a slot.
    pub fn oop(&self, oop_position: Position) -> Role {
        match self.oop_role {
            Some(r) => r,
            None if self.role.out_of_possession() && self.role.fits(oop_position) => self.role,
            None => default_role(oop_position),
        }
    }

    /// Effective in-possession duty for this slot (resolving `Automatic` via mentality).
    pub fn effective_ip_duty(&self, mentality: u8) -> Option<IpDuty> {
        let allowed = self.role.allowed_ip_duties();
        let chosen = self.ip_duty.filter(|d| allowed.contains(d)).or_else(|| self.role.default_ip_duty())?;
        Some(chosen.resolve(mentality))
    }

    /// Effective out-of-possession duty for this slot when the OOP role supports duties.
    pub fn effective_oop_duty(&self, oop_position: Position) -> Option<OopDuty> {
        let oop = self.oop(oop_position);
        let allowed = oop.allowed_oop_duties();
        if allowed.is_empty() {
            return None;
        }
        self.oop_duty.filter(|d| allowed.contains(d)).or_else(|| oop.default_oop_duty())
    }

    /// This plan if it suits the slot, else the nearest plan that does.
    pub fn valid_for(&self, position: Position) -> Self {
        self.valid_for_shape(position, position)
    }

    /// As [`valid_for`](Self::valid_for) for a slot whose position differs
    /// between the in- and out-of-possession shapes.
    pub fn valid_for_shape(&self, position: Position, oop_position: Position) -> Self {
        let mut plan = self.clone();
        plan.fold_duty(position);
        if !plan.role.fits(position) {
            return SlotPlan { instructions: plan.instructions, ..SlotPlan::default_for(position) }.valid_for_shape(position, oop_position);
        }
        if !plan.role.in_possession() {
            // An out-of-possession role saved as the main role (older saves).
            plan.oop_role = plan.oop_role.or(Some(plan.role));
            plan.role = default_role(position);
        }
        if let Some(r) = plan.oop_role {
            if !r.fits(oop_position) || !r.out_of_possession() {
                plan.oop_role = None;
            }
        }
        if let Some(d) = plan.ip_duty {
            if !plan.role.allowed_ip_duties().contains(&d) {
                plan.ip_duty = None;
            }
        }
        if let Some(d) = plan.oop_duty {
            let oop = plan.oop(oop_position);
            if !oop.allowed_oop_duties().contains(&d) {
                plan.oop_duty = None;
            }
        }
        let pi = &mut plan.instructions;
        for v in
            [&mut pi.shooting, &mut pi.dribbling, &mut pi.passing, &mut pi.crossing, &mut pi.forward_runs, &mut pi.width, &mut pi.pressing, &mut pi.tackling, &mut pi.effort]
        {
            *v = (*v).clamp(-1, 1);
        }
        if pi.hold_position && pi.roam {
            pi.roam = false;
        }
        if pi.stay_back {
            if pi.forward_runs > 0 {
                pi.forward_runs = 0;
            }
            pi.stay_forward = false;
            if pi.attack_space == AttackSpace::Box {
                pi.attack_space = AttackSpace::Auto;
            }
        }
        if pi.stay_forward {
            pi.drop_deeper = false;
            pi.cover_full_back = false;
            pi.shadow_playmaker = false;
        }
        if pi.cutbacks && pi.cross_from == CrossFrom::Deep {
            pi.cutbacks = false;
        }
        pi.run = pi.run.map(super::custom::CustomRun::cleaned);
        if plan.custom.as_ref().is_some_and(|c| c.base != plan.role) {
            plan.custom = None;
        }
        plan
    }

    /// The role's name as the screens show it: the custom role's when there is one.
    pub fn role_name(&self) -> String {
        match &self.custom {
            Some(c) => c.name.clone(),
            None => self.role.info().name.to_string(),
        }
    }

    /// Turns an old duty into roles. Duties no longer exist; what a duty
    /// asked for is a role of its own now.
    fn fold_duty(&mut self, position: Position) {
        use Role::*;
        let Some(duty) = self.duty.take() else { return };
        let shift = duty.level() - legacy_duty_for(self.role, position).level();
        if shift == 0 {
            return;
        }
        let up = shift > 0;
        let (role, oop) = match (self.role, up) {
            (FullBack, true) => (WingBack, None),
            (FullBack, false) => (FullBack, Some(HoldingFullBack)),
            (WingBack, true) => (AdvancedWingBack, None),
            (WingBack, false) => (WingBack, Some(HoldingFullBack)),
            (CentralMidfielder, true) => (BoxToBox, None),
            (CentralMidfielder, false) => (CentralMidfielder, Some(HoldingMidfielder)),
            (DefensiveMidfielder, false) => (DefensiveMidfielder, Some(Anchor)),
            (AttackingMidfielder, true) => (SecondStriker, None),
            (AttackingMidfielder, false) => (AttackingMidfielder, Some(TrackingAttackingMidfielder)),
            (Playmaker, false) => (MidfieldPlaymaker, None),
            (Winger | InsideForward | WidePlaymaker, false) => (self.role, Some(WideWorker)),
            (Striker, false) => (DeepLyingForward, None),
            (Striker, true) => (AdvancedForward, None),
            (PressingForward, false) => (PressingForward, Some(TrackingForward)),
            (CentreBack, true) => (BallPlayingDefender, None),
            (SweeperKeeper, true) => (PlaymakingKeeper, Some(SweeperKeeper)),
            (r, _) => (r, None),
        };
        self.role = role;
        if self.oop_role.is_none() {
            self.oop_role = oop;
        }
    }
}

/// The duty an old save used as neutral for a non-default role.
fn legacy_duty_for(role: Role, position: Position) -> Duty {
    use Role::*;
    match role {
        Stopper | CoveringDefender | HoldingFullBack | Anchor | DroppingPivot | HoldingMidfielder | Goalkeeper => Duty::Defend,
        SecondStriker | Poacher => Duty::Attack,
        BoxToBox | FalseNine | PlaymakingKeeper => Duty::Support,
        _ => legacy_duty(position),
    }
}

/// What the match engine reads for one player. Fractions are of the pitch
/// length (x) or width (y); multipliers are 1 for no change.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Behaviour {
    // ----- in possession -----
    /// How far up the pitch to stand in possession.
    pub advance: f32,
    /// Towards the touchline (+) or inside (-), in possession.
    pub width: f32,
    /// Size of forward runs off the ball.
    pub runs: f32,
    /// Never goes further forward than this in possession (team fraction).
    pub max_x: f32,
    /// Random drift around the slot.
    pub roam: f32,
    pub shoot: f32,
    pub dribble: f32,
    pub cross: f32,
    /// Weight on forward, line-breaking passes.
    pub risk: f32,
    /// Weight on short, safe passes.
    pub short: f32,
    /// Teammates' preference for passing to this player.
    pub target: f32,
    /// Pressure the player tolerates before clearing (lower clears sooner).
    pub composure: f32,
    /// Carries inside (+) or down the line (-).
    pub cut_inside: f32,
    /// Holds the ball up for support.
    pub hold_up: bool,
    /// Where crosses start: deeper (-) or nearer the byline (+).
    pub cross_from: f32,
    pub cross_target: CrossTarget,
    // ----- out of possession -----
    pub defend_x: f32,
    /// Towards the touchline (+) or inside (-), out of possession.
    pub defend_width: f32,
    /// Added to the team's pressing when choosing who closes down.
    pub press: f32,
    /// Tackle attempt and foul multiplier.
    pub tackle: f32,
    /// Goalkeeper only: how far off the line.
    pub sweep: f32,
    pub mark_tight: bool,
    /// Stays forward out of possession instead of getting goal-side.
    pub outlet: bool,
    pub mark_position: Option<Position>,
    pub mark_player: Option<Id>,
    /// Weight on passes played in behind for runners.
    pub through: f32,
    pub cutback: bool,
    pub weak_side: bool,
    pub third_man: bool,
    /// Stays behind the ball in possession.
    pub stay_back: bool,
    /// Pulls towards the space between full-back and centre-back.
    pub half_space: bool,
    pub press_player: Option<Id>,
    pub protect: Option<u8>,
    pub shadow_playmaker: bool,
    pub cover_full_back: bool,
    pub zone: Option<MoveZone>,
    /// The role's movement pattern with the ball.
    pub movement: Movement,
    /// The role's movement pattern without the ball.
    pub def_movement: DefMovement,
    /// A run the manager drew for this player.
    pub run: Option<super::custom::CustomRun>,
    pub provoke_player: Option<Id>,
    pub rough_up_player: Option<Id>,
    pub reckless_player: Option<Id>,
    pub isolate_player: Option<Id>,
    pub draw_fouls: bool,
    pub time_waste: bool,
    /// Energy effort lean: -1 conserve, 0 auto, 1 push hard.
    pub effort: i8,
}

impl Behaviour {
    /// The engine's baseline for a slot.
    pub fn neutral(position: Position) -> Self {
        Behaviour {
            advance: 0.0,
            width: 0.0,
            runs: if matches!(position, ST | LW | RW | AM) { 1.0 } else { 0.0 },
            max_x: 1.0,
            roam: 0.0,
            shoot: 1.0,
            dribble: 1.0,
            cross: 1.0,
            risk: 1.0,
            short: 1.0,
            target: 1.0,
            composure: 1.0,
            cut_inside: 0.0,
            hold_up: false,
            cross_from: 0.0,
            cross_target: CrossTarget::Any,
            defend_x: 0.0,
            defend_width: 0.0,
            press: 0.0,
            tackle: 1.0,
            sweep: 0.0,
            mark_tight: false,
            outlet: false,
            mark_position: None,
            mark_player: None,
            through: 1.0,
            cutback: false,
            weak_side: false,
            third_man: false,
            stay_back: false,
            half_space: false,
            press_player: None,
            protect: None,
            shadow_playmaker: false,
            cover_full_back: false,
            zone: None,
            movement: Movement::None,
            def_movement: DefMovement::None,
            run: None,
            provoke_player: None,
            rough_up_player: None,
            reckless_player: None,
            isolate_player: None,
            draw_fouls: false,
            time_waste: false,
            effort: 0,
        }
    }

    pub fn from_plan(position: Position, plan: &SlotPlan) -> Self {
        Behaviour::for_shape(position, position, plan)
    }

    /// The behaviour of a slot at `position` in possession and at
    /// `oop_position` out of possession.
    pub fn for_shape(position: Position, oop_position: Position, plan: &SlotPlan) -> Self {
        Behaviour::for_shape_with_mentality(position, oop_position, plan, 50)
    }

    /// As [`for_shape`](Self::for_shape), resolving `IpDuty::Automatic` against
    /// the team's mentality (0..=100).
    pub fn for_shape_with_mentality(position: Position, oop_position: Position, plan: &SlotPlan, mentality: u8) -> Self {
        let mut b = Behaviour::neutral(position);
        in_possession(plan.role, &mut b);
        if let Some(duty) = plan.ip_duty {
            if plan.role.allowed_ip_duties().contains(&duty) {
                apply_ip_duty(plan.role, duty.resolve(mentality), &mut b);
            }
        }
        if let Some(c) = plan.custom.as_ref().filter(|c| c.base == plan.role) {
            c.tweaks.apply(&mut b);
        }
        let oop = plan.oop(oop_position);
        out_of_possession(oop, &mut b);
        b.movement = plan.role.movement();
        b.def_movement = oop.def_movement();
        if let Some(duty) = plan.oop_duty {
            if oop.allowed_oop_duties().contains(&duty) {
                apply_oop_duty(oop, duty, &mut b);
            }
        }
        b.apply(&plan.instructions);
        b
    }

    fn apply(&mut self, pi: &PlayerInstructions) {
        let b = self;
        let lean = |v: Lean, less: f32, more: f32| match v.signum() {
            -1 => less,
            1 => more,
            _ => 1.0,
        };
        b.shoot *= lean(pi.shooting, 0.7, 1.35);
        b.dribble *= lean(pi.dribbling, 0.7, 1.35);
        b.risk *= lean(pi.passing, 0.8, 1.25);
        b.short *= lean(pi.passing, 1.15, 0.9);
        b.cross *= lean(pi.crossing, 0.6, 1.4);
        b.runs *= lean(pi.forward_runs, 0.4, 1.0);
        if pi.forward_runs > 0 {
            b.runs += 0.6;
        }
        b.advance += 0.03 * f32::from(pi.forward_runs.signum());
        b.width += 0.1 * f32::from(pi.width.signum());
        if pi.channels {
            // Between full-back and centre-back: a little narrower than a
            // winger, a little wider than a striker, and running.
            b.width = if b.width > 0.0 { b.width * 0.5 } else { b.width + 0.08 };
            b.runs += 0.3;
        }
        match pi.dribble_direction {
            DribbleDirection::Standard => {}
            DribbleDirection::CutInside => b.cut_inside += 0.6,
            DribbleDirection::RunWide => b.cut_inside -= 0.6,
        }
        if pi.hold_up {
            b.hold_up = true;
        }
        match pi.cross_from {
            CrossFrom::Standard => {}
            CrossFrom::Byline => b.cross_from += 0.08,
            CrossFrom::Deep => b.cross_from -= 0.1,
        }
        if pi.cross_target != CrossTarget::Any {
            b.cross_target = pi.cross_target;
        }
        b.press += 0.3 * f32::from(pi.pressing.signum());
        b.tackle *= lean(pi.tackling, 0.75, 1.3);
        if pi.hold_position {
            b.roam = 0.0;
            b.runs *= 0.5;
            b.advance = b.advance.min(0.0);
        }
        if pi.roam {
            b.roam += 0.08;
        }
        if pi.mark_tightly {
            b.mark_tight = true;
        }
        b.mark_position = pi.mark_position;
        b.mark_player = pi.mark_player;
        if pi.stay_back {
            b.stay_back = true;
            b.runs = 0.0;
            b.advance = b.advance.min(-0.03);
            b.max_x = b.max_x.min(0.5);
            b.outlet = false;
        }
        match pi.attack_space {
            AttackSpace::Auto => {}
            AttackSpace::HalfSpace => b.half_space = true,
            AttackSpace::Wide => b.width = b.width.max(0.0) + 0.12,
            AttackSpace::Box => {
                b.advance += 0.05;
                b.runs += 0.4;
                b.width -= 0.12;
            }
        }
        b.through *= lean(pi.through_balls, 0.75, 1.3);
        b.cutback = pi.cutbacks;
        b.weak_side = pi.weak_side;
        b.third_man = pi.third_man;
        if pi.stay_forward {
            b.outlet = true;
        }
        if pi.drop_deeper {
            b.advance -= 0.07;
            b.defend_x -= 0.04;
            b.max_x = b.max_x.min(0.82);
        }
        b.press_player = pi.press_player;
        b.protect = pi.protect.filter(|&k| k < 11);
        b.shadow_playmaker = pi.shadow_playmaker;
        b.cover_full_back = pi.cover_full_back;
        b.zone = pi.zone.map(MoveZone::cleaned);
        b.run = pi.run.map(super::custom::CustomRun::cleaned);
        b.provoke_player = pi.provoke_player;
        b.rough_up_player = pi.rough_up_player;
        b.reckless_player = pi.reckless_player;
        b.isolate_player = pi.isolate_player;
        b.draw_fouls = pi.draw_fouls;
        b.time_waste = pi.time_waste;
        b.effort = pi.effort.signum();
    }
}

/// What a role does with the ball. Only in-possession fields are touched.
fn in_possession(role: Role, b: &mut Behaviour) {
    use Role::*;
    match role {
        PlaymakingKeeper => {
            b.short = 1.25;
            b.risk = 1.1;
            b.composure = 1.3;
        }
        NoNonsenseKeeper => {
            b.short = 0.6;
            b.composure = 0.5;
        }
        BallPlayingDefender => {
            b.risk = 1.3;
            b.target = 1.1;
            b.composure = 1.2;
        }
        NoNonsenseDefender => {
            b.risk = 0.8;
            b.dribble = 0.6;
            b.composure = 0.6;
        }
        WideCentreBack => {
            b.advance = 0.06;
            b.width = 0.08;
            b.dribble = 1.3;
            b.cross = 1.2;
        }
        OverlappingCentreBack => {
            b.advance = 0.12;
            b.width = 0.14;
            b.runs = 0.6;
            b.cross = 1.3;
        }
        WingBack => {
            b.advance = 0.08;
            b.width = 0.06;
            b.cross = 1.3;
            b.runs = 0.6;
        }
        AdvancedWingBack => {
            b.advance = 0.13;
            b.width = 0.08;
            b.cross = 1.4;
            b.runs = 1.0;
        }
        InvertedFullBack => {
            b.width = -0.28;
            b.advance = 0.05;
            b.short = 1.15;
            b.cross = 0.6;
        }
        InsideFullBack => {
            b.width = -0.22;
            b.advance = -0.04;
            b.max_x = 0.45;
            b.cross = 0.5;
            b.short = 1.1;
        }
        PlaymakingWingBack => {
            b.width = -0.1;
            b.advance = 0.06;
            b.target = 1.3;
            b.risk = 1.2;
        }
        DeepPlaymaker => {
            b.target = 1.4;
            b.risk = 1.3;
        }
        DroppingPivot => {
            b.advance = -0.12;
            b.max_x = 0.4;
            b.short = 1.15;
            b.target = 1.15;
        }
        BoxToBox => {
            b.runs = 0.8;
            b.advance = 0.03;
        }
        Playmaker => {
            b.target = 1.4;
            b.risk = 1.2;
            b.roam = 0.04;
        }
        MidfieldPlaymaker => {
            b.target = 1.35;
            b.risk = 1.1;
            b.short = 1.1;
            b.roam = 0.03;
        }
        Carrier => {
            b.dribble = 1.5;
            b.advance = 0.02;
        }
        ChannelRunner => {
            b.width = 0.12;
            b.advance = 0.05;
            b.runs = 0.7;
        }
        Creator => {
            b.target = 1.4;
            b.risk = 1.3;
            b.roam = 0.04;
        }
        SecondStriker => {
            b.advance = 0.06;
            b.runs = 1.4;
            b.shoot = 1.25;
        }
        Roamer => {
            b.roam = 0.1;
            b.dribble = 1.2;
            b.target = 1.2;
        }
        InsideForward => {
            b.width = -0.15;
            b.shoot = 1.3;
            b.dribble = 1.2;
            b.cross = 0.6;
            b.cut_inside = 0.5;
        }
        InvertedWinger => {
            b.width = -0.08;
            b.dribble = 1.1;
            b.risk = 1.15;
            b.cross = 0.85;
            b.cut_inside = 0.4;
        }
        WideForward => {
            b.advance = 0.05;
            b.runs = 1.3;
            b.shoot = 1.15;
            b.cross = 0.8;
        }
        WidePlaymaker => {
            b.width = -0.08;
            b.advance = -0.03;
            b.target = 1.3;
            b.risk = 1.2;
            b.cross = 0.9;
        }
        Poacher => {
            b.shoot = 1.3;
            b.runs = 1.4;
            b.target = 0.9;
        }
        AdvancedForward => {
            b.advance = 0.03;
            b.runs = 1.5;
            b.shoot = 1.1;
        }
        DeepLyingForward => {
            b.advance = -0.07;
            b.runs = 0.5;
            b.target = 1.2;
            b.risk = 1.1;
            b.hold_up = true;
        }
        TargetForward => {
            b.target = 1.25;
            b.runs = 0.6;
            b.dribble = 0.8;
            b.hold_up = true;
        }
        FalseNine => {
            b.advance = -0.1;
            b.roam = 0.05;
            b.risk = 1.2;
            b.target = 1.25;
            b.runs = 0.5;
        }
        ChannelForward => {
            b.width = 0.12;
            b.runs = 1.3;
            b.cross = 1.1;
        }
        AllRoundForward => {
            b.dribble = 1.15;
            b.shoot = 1.1;
            b.target = 1.1;
        }
        Libero => {
            b.risk = 1.25;
            b.target = 1.15;
            b.composure = 1.2;
            b.dribble = 1.15;
        }
        Fluidificante => {
            b.advance = 0.1;
            b.width = 0.08;
            b.cross = 1.35;
            b.runs = 0.9;
        }
        Regista => {
            b.target = 1.5;
            b.risk = 1.4;
            b.short = 1.05;
            b.composure = 1.25;
        }
        SegundoVolante => {
            b.shoot = 1.25;
            b.runs = 0.6;
        }
        Mezzala => {
            b.runs = 0.8;
            b.dribble = 1.15;
            b.cross = 1.1;
        }
        Carrilero => {
            b.short = 1.2;
            b.risk = 0.85;
            b.runs = 0.0;
        }
        BoxMidfielder => {
            b.runs = 0.9;
            b.shoot = 1.2;
        }
        Enganche => {
            b.target = 1.5;
            b.risk = 1.35;
            b.runs = 0.0;
            b.through = 1.2;
        }
        Trequartista => {
            b.roam = 0.06;
            b.dribble = 1.3;
            b.target = 1.3;
            b.risk = 1.25;
        }
        Raumdeuter => {
            b.shoot = 1.3;
            b.runs = 1.2;
            b.target = 0.85;
            b.dribble = 0.8;
            b.cross = 0.6;
        }
        DriftingWinger => {
            b.dribble = 1.1;
            b.risk = 1.1;
            b.cross = 0.9;
            b.cut_inside = 0.3;
        }
        WideTargetForward => {
            b.target = 1.2;
            b.hold_up = true;
            b.dribble = 0.7;
            b.cross = 0.8;
        }
        PontaDeLanca => {
            b.shoot = 1.3;
            b.runs = 1.3;
            b.target = 1.05;
        }
        _ => {}
    }
}

/// What a role does without the ball. Only out-of-possession fields are
/// touched.
fn out_of_possession(role: Role, b: &mut Behaviour) {
    use Role::*;
    match role {
        SweeperKeeper => b.sweep = 0.6,
        LineHoldingKeeper => b.sweep = -0.5,
        Stopper => {
            b.defend_x = 0.03;
            b.tackle = 1.3;
            b.mark_tight = true;
        }
        CoveringDefender => {
            b.defend_x = -0.03;
            b.tackle = 0.85;
        }
        HoldingFullBack => {
            b.defend_x = -0.02;
            b.defend_width = -0.04;
            b.tackle = 0.95;
        }
        PressingFullBack => {
            b.defend_x = 0.03;
            b.press = 0.35;
            b.tackle = 1.15;
        }
        Anchor => {
            b.defend_x = -0.03;
            b.defend_width = -0.05;
            b.press = -0.2;
        }
        DroppingMidfielder => {
            b.defend_x = -0.08;
            b.press = -0.2;
        }
        HoldingMidfielder => {
            b.defend_x = -0.03;
            b.press = -0.15;
        }
        PressingMidfielder => {
            b.press = 0.4;
            b.defend_x = 0.02;
            b.tackle = 1.15;
        }
        BallWinner => {
            b.press = 0.35;
            b.tackle = 1.35;
        }
        TrackingAttackingMidfielder => {
            b.defend_x = -0.05;
            b.press = 0.1;
        }
        CentralOutlet => {
            b.defend_x = 0.08;
            b.press = -0.4;
            b.outlet = true;
        }
        WideWorker => {
            b.press = 0.2;
            b.defend_x = -0.05;
        }
        WideOutlet => {
            b.defend_x = 0.08;
            b.defend_width = 0.04;
            b.press = -0.4;
            b.outlet = true;
        }
        PressingForward => {
            b.press = 0.45;
            b.tackle = 1.2;
        }
        TrackingForward => {
            b.defend_x = -0.08;
            b.press = 0.1;
        }
        Libero => {
            b.defend_x = -0.04;
            b.tackle = 0.85;
        }
        Carrilero => {
            b.press = 0.1;
        }
        Trequartista => {
            b.defend_x = 0.06;
            b.press = -0.4;
            b.outlet = true;
        }
        DriftingWinger => {
            b.defend_x = -0.05;
            b.defend_width = 0.04;
            b.press = 0.1;
        }
        _ => {}
    }
}

/// Applies an explicit in-possession duty delta relative to the role's default
/// duty. Selecting the role's default duty leaves `Behaviour` untouched.
fn apply_ip_duty(role: Role, duty: IpDuty, b: &mut Behaviour) {
    let Some(base) = role.default_ip_duty() else { return };
    let delta = duty.step() - base.step();
    if delta == 0 {
        return;
    }
    let up = delta > 0;
    let mag = delta.unsigned_abs() as f32;
    if up {
        b.advance += 0.04 * mag;
        b.runs += 0.35 * mag;
        b.risk *= 1.0 + 0.08 * mag;
        b.shoot *= 1.0 + 0.07 * mag;
        b.dribble *= 1.0 + 0.06 * mag;
        if matches!(role.family(), 2 | 6) || matches!(role, Role::WideCentreBack | Role::OverlappingCentreBack) {
            b.cross *= 1.0 + 0.08 * mag;
            b.cross_from += 0.05 * mag;
        }
    } else {
        b.advance -= 0.04 * mag;
        b.runs = (b.runs - 0.35 * mag).max(0.0);
        b.risk *= 1.0 - 0.08 * mag;
        b.short *= 1.0 + 0.08 * mag;
        if duty == IpDuty::Defend && matches!(role.family(), 1 | 2 | 3 | 4) {
            b.stay_back = true;
            b.max_x = b.max_x.min(if role.family() <= 2 { 0.52 } else { 0.62 });
        }
        if matches!(role.family(), 2) {
            b.cross_from -= 0.06 * mag;
        }
        if role.family() == 7 {
            b.hold_up = true;
        }
    }
}

/// Applies targeted out-of-possession duties (CB: Defend / Stopper / Cover;
/// Sweeper Keeper: Defend / Support / Attack).
fn apply_oop_duty(oop_role: Role, duty: OopDuty, b: &mut Behaviour) {
    if Some(duty) == oop_role.default_oop_duty() {
        return;
    }
    match (oop_role, duty) {
        (Role::CentreBack | Role::Libero, OopDuty::Stopper) => {
            b.defend_x += 0.03;
            b.tackle *= 1.25;
            b.mark_tight = true;
            b.press += 0.15;
        }
        (Role::CentreBack | Role::Libero, OopDuty::Cover) => {
            b.defend_x -= 0.035;
            b.tackle *= 0.85;
            b.def_movement = DefMovement::Sweep;
        }
        (Role::SweeperKeeper, OopDuty::Defend) => {
            b.sweep = 0.3;
        }
        (Role::SweeperKeeper, OopDuty::Attack) => {
            b.sweep = 0.85;
            b.advance += 0.03;
            b.risk *= 1.1;
        }
        _ => {}
    }
}

/// Roles a player does not like to play, from personality and attributes:
/// a player with flair and ambition hates being told to stand still and
/// screen, a player who will not run hates the pressing and shuttling
/// roles. Empty when the personality is unknown.
pub fn dislikes(player: &Player) -> Vec<Role> {
    use Role::*;
    let c = &player.hidden.personality;
    let a = &player.attributes;
    if c.ambition == 0 && c.independence == 0 {
        return Vec::new();
    }
    let mut v = Vec::new();
    if a.flair >= 70 && (c.ambition >= 65 || c.independence >= 65) {
        v.extend([Anchor, HoldingMidfielder, DroppingMidfielder, WideWorker, TrackingForward, HoldingFullBack, InsideFullBack, NoNonsenseDefender, Carrilero]);
    }
    if a.work_rate < 40 {
        v.extend([
            PressingForward,
            PressingMidfielder,
            BallWinner,
            PressingFullBack,
            WideWorker,
            TrackingForward,
            TrackingAttackingMidfielder,
            Fluidificante,
            BoxToBox,
            Carrilero,
        ]);
    }
    if c.ambition >= 75 && matches!(player.position, ST) {
        v.extend([DeepLyingForward, TrackingForward, WideTargetForward]);
    }
    v.retain(|r| !player.record.preferred_roles.contains(r));
    v.sort();
    v.dedup();
    v
}

/// How well a player suits a role, 1 to 100, from the role's key attributes.
pub fn role_rating(player: &Player, role: Role) -> u8 {
    rating_from(&player.attributes, role)
}

pub fn rating_from(attributes: &Attributes, role: Role) -> u8 {
    let info = role.info();
    let values: Vec<u8> = attributes.values();
    let get = |name: &str| Attributes::NAMES.iter().position(|n| *n == name).map(|i| f32::from(values[i]).max(1.0)).unwrap_or(50.0);
    let (mut sum, mut weight) = (0.0f32, 0.0f32);
    for (k, name) in info.key.iter().enumerate() {
        let w = 1.6 - 0.2 * k as f32;
        sum += w * get(name);
        weight += w;
    }
    // A little of the general game.
    for name in ["decisions", "composure", "first_touch"] {
        sum += 0.4 * get(name);
        weight += 0.4;
    }
    (sum / weight).round().clamp(1.0, 99.0) as u8
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn defaults_are_neutral_and_every_slot_has_roles() {
        for p in Position::ALL {
            let plan = SlotPlan::default_for(p);
            assert!(plan.role.fits(p));
            assert_eq!(Behaviour::from_plan(p, &plan), Behaviour::neutral(p), "{p:?}");
            assert!(roles_for(p).len() >= 3, "{p:?} in possession");
            assert!(oop_roles_for(p).len() >= 2, "{p:?} out of possession");
        }
        for r in Role::ALL {
            assert!(Position::ALL.iter().any(|&p| r.fits(p)), "{r:?} fits nowhere");
            for k in r.info().key {
                assert!(Attributes::NAMES.contains(&k), "{r:?} key {k}");
            }
        }
    }

    #[test]
    fn invalid_plans_fall_back() {
        let bad = SlotPlan::new(Role::Poacher, None);
        assert_eq!(bad.valid_for(CB).role, Role::CentreBack);
        // An out-of-possession role as the main role moves to its own phase.
        let anchor = SlotPlan::new(Role::Anchor, None).valid_for(DM);
        assert_eq!((anchor.role, anchor.oop_role), (Role::DefensiveMidfielder, Some(Role::Anchor)));
        // An in-possession role is not allowed out of possession.
        let wrong = SlotPlan::new(Role::DefensiveMidfielder, Some(Role::DeepPlaymaker)).valid_for(DM);
        assert_eq!(wrong.oop_role, None);
    }

    #[test]
    fn old_duties_fold_into_roles() {
        let load = |json: &str, pos: Position| serde_json::from_str::<SlotPlan>(json).unwrap().valid_for(pos);
        let p = load(r#"{"role":"full_back","duty":"attack"}"#, LB);
        assert_eq!(p.role, Role::WingBack);
        let p = load(r#"{"role":"striker","duty":"support"}"#, ST);
        assert_eq!(p.role, Role::DeepLyingForward);
        let p = load(r#"{"role":"central_midfielder","duty":"support"}"#, CM);
        assert_eq!((p.role, p.oop_role), (Role::CentralMidfielder, None), "the old default duty changes nothing");
        assert!(serde_json::to_string(&p).unwrap().find("duty").is_none());
    }

    #[test]
    fn roles_split_by_phase() {
        let plan = SlotPlan::new(Role::DeepPlaymaker, Some(Role::PressingMidfielder));
        let b = Behaviour::from_plan(DM, &plan);
        assert!(b.target > 1.0 && b.press > 0.3, "deep playmaker on the ball, presses without it");
        let alone = Behaviour::from_plan(DM, &SlotPlan::new(Role::DeepPlaymaker, None));
        assert_eq!(alone.press, 0.0, "the default out-of-possession role is neutral");
        let bw = Behaviour::from_plan(CM, &SlotPlan::new(Role::BallWinner, None));
        assert!(bw.press > 0.0, "a role for both phases keeps its pressing");
    }

    #[test]
    fn hybrid_ip_and_targeted_oop_duties() {
        // General IP roles expose Defend / Support / Attack / Automatic.
        assert_eq!(Role::FullBack.allowed_ip_duties(), vec![IpDuty::Defend, IpDuty::Support, IpDuty::Attack, IpDuty::Automatic]);
        assert_eq!(Role::Poacher.allowed_ip_duties(), vec![IpDuty::Attack]);
        // Only CB and SweeperKeeper expose targeted OOP duties.
        assert_eq!(Role::CentreBack.allowed_oop_duties(), vec![OopDuty::Defend, OopDuty::Stopper, OopDuty::Cover]);
        assert_eq!(Role::SweeperKeeper.allowed_oop_duties(), vec![OopDuty::Defend, OopDuty::Support, OopDuty::Attack]);
        assert!(Role::WideWorker.allowed_oop_duties().is_empty());

        let mut fb_atk = SlotPlan::new(Role::FullBack, None);
        fb_atk.ip_duty = Some(IpDuty::Attack);
        let mut fb_def = SlotPlan::new(Role::FullBack, None);
        fb_def.ip_duty = Some(IpDuty::Defend);
        let b_atk = Behaviour::from_plan(LB, &fb_atk);
        let b_def = Behaviour::from_plan(LB, &fb_def);
        assert!(b_atk.advance > b_def.advance && b_atk.runs > b_def.runs);
        assert!(b_def.stay_back);

        let mut cb_cover = SlotPlan::new(Role::CentreBack, None);
        cb_cover.oop_duty = Some(OopDuty::Cover);
        let b_cov = Behaviour::from_plan(CB, &cb_cover);
        assert_eq!(b_cov.def_movement, DefMovement::Sweep);
        assert!(b_cov.defend_x < 0.0);
    }
}
