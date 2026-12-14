//! Every PDS number in one place: the catalogue of states (strength, length,
//! stacking, visibility, trigger chance) and the system-wide knobs (caps,
//! floor, sensitivity, catalysts, revealing, peaks).
//!
//! These are first values, chosen to be sensible, not balanced. The
//! Developer Studio's tuning file is meant to take them over.

use super::Area::{self, *};
use super::Length::{self, *};
use super::Scope::{self, *};
use super::Vis::{self, *};
use super::{Def, Kind, When};

// ------------------------------------------------------------------ knobs

crate::knobs! {
    KNOBS in "pds", group "pds", section "Caps and stacking";
    /// Highest an attribute can go with states on top, by family.
    pub CAP_PHYSICAL: f32 = 120.0;
    /// Highest an attribute can go with states on top, by family.
    pub CAP_MENTAL: f32 = 130.0;
    /// Highest an attribute can go with states on top, by family.
    pub CAP_TECHNICAL: f32 = 125.0;
    /// Highest an attribute can go with states on top, by family.
    pub CAP_KEEPING: f32 = 125.0;
    /// The last this many points below a cap count half (diminishing returns).
    pub SOFT_ZONE: f32 = 5.0;
    /// States never take an attribute below this share of its base value.
    pub FLOOR: f32 = 0.40;
    /// Each extra stack of a self-stacking state adds this share of the one before.
    pub STACK_DECAY: f32 = 0.6;
    /// A state's strength is its catalogue effect times a power, kept in this range.
    pub POWER_MIN: f32 = 0.5;
}
pub const POWER_MAX: f32 = 1.6;

/// Personal sensitivity (how easily states start and how hard they hit).
pub mod sens {
    crate::knobs! {
        KNOBS in "pds.sens", group "pds", section "Personal sensitivity";
        /// Weights of the personality traits that make someone sensitive.
        pub PRESSURE: f32 = 0.30;
        /// Weights of the personality traits that make someone sensitive.
        pub IMPULSIVE: f32 = 0.25;
        /// Weights of the personality traits that make someone sensitive.
        pub TEMPER: f32 = 0.20;
        /// Weights of the personality traits that make someone sensitive.
        pub UNPROFESSIONAL: f32 = 0.15;
        /// Weights of the personality traits that make someone sensitive.
        pub FRAGILE: f32 = 0.10;
        /// Range of the result.
        pub LOW: f32 = 0.35;
        /// Range of the result.
        pub HIGH: f32 = 1.65;
        /// Veterans are a little steadier, youngsters a little more volatile.
        pub VETERAN_AGE: u32 = 31;
        /// Veterans are a little steadier, youngsters a little more volatile.
        pub VETERAN: f32 = 0.85;
        /// Veterans are a little steadier, youngsters a little more volatile.
        pub YOUNG_AGE: u32 = 20;
        /// Veterans are a little steadier, youngsters a little more volatile.
        pub YOUNG: f32 = 1.15;
        /// Lifts come easier to competitive players, drops to fragile ones:
        /// chance x (BASE + SPAN x trait).
        pub TRAIT_BASE: f32 = 0.85;
        /// Lifts come easier to competitive players, drops to fragile ones:
        /// chance x (BASE + SPAN x trait).
        pub TRAIT_SPAN: f32 = 0.3;
    }
}

/// Catalysts and healers: managers, captains and leaders.
pub mod catalyst {
    crate::knobs! {
        KNOBS in "pds.catalyst", group "pds", section "Catalysts and healers";
        /// A talk's chance to start a lift: x (BASE + MANAGER x (man management +
        /// motivation)/200).
        pub BASE: f32 = 0.6;
        /// A talk's chance to start a lift: x (BASE + MANAGER x (man management +
        /// motivation)/200).
        pub MANAGER: f32 = 0.8;
        /// The captain's leadership adds this much to lifts that spread through
        /// the dressing room, and to curing drops.
        pub CAPTAIN: f32 = 0.5;
        /// Leadership a captain needs to calm others during a match.
        pub LEADER_SHOUT_MIN: u8 = 68;
        /// Minutes before a leader's shout can lift the side again.
        pub LEADER_SHOUT_GAP: f32 = 20.0;
        /// Leadership below which a side panics when a key player is rattled.
        pub FEAR_BELOW: u8 = 60;
        /// Daily chance a curable drop is talked away, before the healers:
        /// BASE + CAPTAIN x leadership + MANAGER x man management (each /100).
        pub HEAL_BASE: f32 = 0.02;
        /// Daily chance a curable drop is talked away, before the healers:
        /// BASE + CAPTAIN x leadership + MANAGER x man management (each /100).
        pub HEAL_CAPTAIN: f32 = 0.06;
        /// Daily chance a curable drop is talked away, before the healers:
        /// BASE + CAPTAIN x leadership + MANAGER x man management (each /100).
        pub HEAL_MANAGER: f32 = 0.05;
        /// Trust in the manager makes his talks land harder: x (1 + TRUST x trust/100).
        pub TRUST: f32 = 0.3;
        /// A bad influence (controversy at least this, professionalism at most
        /// BAD_PRO) spreads drops to his friends: daily chance.
        pub BAD_CONTROVERSY: u8 = 70;
        /// A bad influence (controversy at least this, professionalism at most
        /// BAD_PRO) spreads drops to his friends: daily chance.
        pub BAD_PRO: u8 = 35;
        /// A bad influence (controversy at least this, professionalism at most
        /// BAD_PRO) spreads drops to his friends: daily chance.
        pub BAD_SPREAD: f32 = 0.03;
    }
}

/// Who finds out about hidden states, and how.
pub mod reveal {
    crate::knobs! {
        KNOBS in "pds.reveal", group "pds", section "Revealing hidden states";
        /// Trust a player needs in the manager before he shows close states.
        pub CLOSE_TRUST: i32 = 25;
        /// Daily chance a team-mate or member of staff tells the manager about a
        /// hidden state, x the teller's trust in him (0 to 1, minimum 0.2).
        pub TOLD: f32 = 0.06;
        /// Daily chance a reporter breaks a newsworthy hidden state.
        pub REPORTER: f32 = 0.025;
        /// Talking with a player face to face shows his close states; private
        /// ones at this trust or more.
        pub CHAT_PRIVATE_TRUST: i32 = 45;
        /// Minimum trust in the manager for a player to open up when spoken to;
        /// below this he brushes you off.
        pub CHAT_OPEN_TRUST: i32 = 10;
        /// Teammate trust in the player above which he may cover for his mate
        /// unless he trusts the manager even more.
        pub COVERUP_TRUST: i32 = 55;
        /// Daily base chance a skilled staff member notices a soft clue.
        pub STAFF_CLUE: f32 = 0.14;
        /// Daily base chance a skilled staff member confirms a state from a clue.
        pub STAFF_CONFIRM: f32 = 0.08;
        /// Minimum scout/analyst quality (0-100) to uncover hidden opponent states.
        pub SCOUT_MIN_QUALITY: f32 = 55.0;
    }
}

/// Peak nights, flops and form.
pub mod peak {
    crate::knobs! {
        KNOBS in "pds.peak", group "pds", section "Peak nights and form";
        /// A match rating at least this is "the game of his life".
        pub RATING: f32 = 8.6;
        /// A rating at least this is worth a line after the match.
        pub STANDOUT: f32 = 7.9;
        /// A match rating at or below this is worth a post-match flop/nightmare line.
        pub FLOP: f32 = 5.6;
        /// Lifts (separate states, the team's counting as one) a player needs
        /// before a Legend Night can start; one fewer on a big occasion, one
        /// more for every drop he carries.
        pub LEGEND_LIFTS: usize = 3;
        /// Chance of a Legend Night when he has enough lifts, x sensitivity
        /// (and half as much again for each extra lift).
        pub LEGEND_CHANCE: f32 = 0.05;
        /// Extra chance on a big occasion.
        pub LEGEND_BIG: f32 = 0.04;
        /// A match-day form swing from consistency: chance (1 - consistency) x this.
        pub FORM_SWING: f32 = 0.35;
        /// Cup matches rated at least this make a Tournament Hero after two.
        pub TOURNAMENT_RATING: f32 = 7.8;
    }
}

/// Thresholds for results-based states.
pub mod form {
    crate::knobs! {
        KNOBS in "pds.form", group "pds", section "Result triggers";
        /// Wins in a row that give a side Momentum.
        pub MOMENTUM_WINS: u8 = 3;
        /// Defeats in a row that put a side in a Slump.
        pub SLUMP_LOSSES: u8 = 4;
        /// Unbeaten home games in a row that make the ground a Fortress.
        pub FORTRESS_HOME: u8 = 8;
        /// Match rating that gives a player a Confidence boost.
        pub CONFIDENCE_RATING: f32 = 8.0;
        /// Reputation gap below an opponent that makes a side the Underdog.
        pub UNDERDOG_GAP: i32 = 18;
        /// Reputation gap above an opponent that can make a side Complacent.
        pub COMPLACENT_GAP: i32 = 22;
        /// League games left when the Run-in pressure starts.
        pub RUN_IN: usize = 8;
        /// Games left with nothing to play for before minds drift to the holidays.
        pub HOLIDAY_LEFT: usize = 5;
        /// Days without a match that leave players Rested.
        pub REST_DAYS: i64 = 11;
        /// Days out that count as a long injury (rusty on return).
        pub LONG_INJURY: u16 = 42;
        /// Days left on a contract when a player starts playing for one.
        pub CONTRACT_DAYS: i64 = 183;
        /// Days after a move abroad during which a player can get homesick.
        pub HOMESICK_DAYS: i64 = 120;
        /// Minutes in BURNOUT_DAYS that can burn a player out.
        pub BURNOUT_MINUTES: u32 = 600;
        /// Window, in days, for counting burnout minutes.
        pub BURNOUT_DAYS: i64 = 28;
        /// Transfer fee that weighs on a new signing (price-tag pressure).
        pub PRESSURE_FEE: i64 = 15_000_000;
        /// Appearances before the price-tag pressure can lift.
        pub PRESSURE_APPS: u16 = 6;
        /// Happiness at or below which a player is Unsettled.
        pub UNSETTLED_MOOD: i32 = -40;
        /// Happiness at or above which a player is Buzzing.
        pub BUZZING_MOOD: i32 = 45;
        /// Happiness at or below which a dropped player is Frustrated.
        pub FRUSTRATED_MOOD: i32 = -15;
        /// Trust between two players that makes them a partnership.
        pub PARTNER_TRUST: i32 = 45;
        /// Rivalry between two players that becomes a feud.
        pub FEUD_RIVALRY: i32 = 25;
        /// Squad cohesion below which the dressing room is Divided.
        pub DIVIDED_COHESION: f32 = 0.35;
        /// Squad cohesion above which the dressing room is United.
        pub UNITED_COHESION: f32 = 0.8;
        /// Academy graduates in the first team that make a Golden generation.
        pub GOLDEN_GENERATION: usize = 5;
    }
}

/// During a match.
pub mod live {
    crate::knobs! {
        KNOBS in "pds.live", group "pds", section "During a match";
        /// Chance per player a good team talk inspires him, x sensitivity x talk power.
        pub TALK_INSPIRE: f32 = 0.25;
        /// Team mood a talk must add (after scaling) to inspire anyone.
        pub TALK_GOOD: f32 = 0.3;
        /// Chance a scorer gets an adrenaline rush / goes into the zone.
        pub RUSH: f32 = 0.45;
        /// Chance a scorer gets an adrenaline rush / goes into the zone.
        pub ZONE: f32 = 0.3;
        /// Match rating a player needs before he can go into the zone.
        pub ZONE_RATING: f32 = 7.4;
        /// Chance a missed penalty, an own goal or a costly foul rattles him.
        pub RATTLE: f32 = 0.7;
        /// Goals behind before a side's determined players dig in, after this minute.
        pub COMEBACK_MINUTE: f32 = 65.0;
        /// Goals behind before a side's determined players dig in, after this minute.
        pub COMEBACK_DETERMINATION: u8 = 70;
        /// Lead at which a side gets complacent.
        pub COMPLACENT_LEAD: i32 = 3;
        /// Goal after this minute gives the scoring side a second wind.
        pub SECOND_WIND_MINUTE: f32 = 75.0;
        /// Goal after this minute gives the scoring side a second wind.
        pub SECOND_WIND_ENERGY: f32 = 0.06;
        /// Fatigue: an exhausted player keeps FATIGUE_KEEP of his level; high
        /// determination softens the loss by up to DETERMINATION_SOFTEN.
        pub DETERMINATION_SOFTEN: f32 = 0.35;
        /// Late in a match low concentration adds this much decision noise.
        pub LAPSE: f32 = 0.9;
        /// Below this teamwork a player drifts from the shape more.
        pub TEAMWORK_DRIFT: f32 = 0.6;
        /// Freedom a player in the zone (or on song) takes from his role: above 1 roams and gambles more.
        pub ROLE_FREE: f32 = 1.15 => [1.0, 1.6];
        /// Freedom a rattled or nervous player takes from his role: below 1 sticks to his spot and plays safe.
        pub ROLE_TIGHT: f32 = 0.8 => [0.4, 1.0];
    }
}

/// On-pitch behavioral modifiers beyond raw attribute shifts.
pub mod behavior {
    crate::knobs! {
        KNOBS in "pds.behavior", group "pds", section "On-pitch behavior";
        /// Extra shooting appetite for selfish/headline-hunting states (PointToProve, ContractYear, MediaDarling).
        pub SHOT_GREED: f32 = 1.26 => [1.0, 1.8];
        /// Extra dribble appetite when hunting headlines or flying (PointToProve, InTheZone, LegendNight).
        pub DRIBBLE_GREED: f32 = 1.22 => [1.0, 1.7];
        /// Passing appetite multiplier when playing selfishly (slightly below 1).
        pub SELFISH_PASS: f32 = 0.90 => [0.6, 1.0];
        /// Duel/tackle commitment multiplier when carrying FearOfInjury or BookedAndCareful.
        pub DUEL_CAUTION: f32 = 0.68 => [0.3, 1.0];
        /// Extra tackle attempt multiplier when SeeingRed or RevengeMatch.
        pub RECKLESS_TACKLE: f32 = 1.32 => [1.0, 2.0];
        /// Extra foul risk multiplier when SeeingRed, RevengeMatch, or DerbyFever.
        pub RECKLESS_FOUL: f32 = 1.45 => [1.0, 2.5];
        /// Defensive recovery speed multiplier when Complacent, ComplacentLead, or HolidayMode.
        pub LAZY_TRACK: f32 = 0.82 => [0.5, 1.0];
    }
}

// ------------------------------------------------------------ catalogue

const fn d(
    kind: Kind,
    name: &'static str,
    icon: &'static str,
    scope: Scope,
    good: bool,
    group: &'static str,
    effects: &'static [(Area, f32)],
    length: Length,
    vis: Vis,
) -> Def {
    Def {
        kind,
        name,
        icon,
        scope,
        good,
        group,
        max_stacks: 1,
        effects,
        flat: 0.0,
        length,
        vis,
        when: When::Always,
        chance: 1.0,
        talk: 1.0,
        healable: false,
        blurb: "",
    }
}

impl Def {
    const fn stacks(mut self, n: u8) -> Self {
        self.max_stacks = n;
        self
    }
    const fn flat(mut self, v: f32) -> Self {
        self.flat = v;
        self
    }
    const fn when(mut self, w: When) -> Self {
        self.when = w;
        self
    }
    const fn chance(mut self, c: f32) -> Self {
        self.chance = c;
        self
    }
    const fn talk(mut self, t: f32) -> Self {
        self.talk = t;
        self
    }
    const fn heal(mut self) -> Self {
        self.healable = true;
        self
    }
    const fn blurb(mut self, b: &'static str) -> Self {
        self.blurb = b;
        self
    }
}

use Kind as K;

pub static DEFS: &[Def] = &[
    // ---------------------------------------------------------- players: lifts
    d(K::Inspired, "Inspired", "spark", Player, true, "motivation", &[(Mental, 0.06), (Physical, 0.02)], Matches(1), Staff)
        .chance(0.35)
        .blurb("Fired up by something he heard: a talk, a speech, a word from a leader."),
    d(
        K::ConfidenceBoost,
        "Confidence boost",
        "up",
        Player,
        true,
        "confidence",
        &[(A("composure"), 0.06), (A("decisions"), 0.04), (A("finishing"), 0.05), (A("dribbling"), 0.03), (A("first_touch"), 0.03), (A("passing"), 0.03)],
        Days(14),
        Staff,
    )
    .chance(0.6)
    .blurb("Playing well and believing it."),
    d(
        K::Motivated,
        "Motivated",
        "flag",
        Player,
        true,
        "drive",
        &[(A("work_rate"), 0.08), (A("determination"), 0.08), (A("off_ball"), 0.03)],
        Matches(2),
        Staff,
    )
    .chance(0.45)
    .blurb("Something to play for this week."),
    d(
        K::PointToProve,
        "Point to prove",
        "fist",
        Player,
        true,
        "drive",
        &[(A("work_rate"), 0.08), (A("determination"), 0.10), (A("aggression"), 0.04)],
        Matches(3),
        Staff,
    )
    .chance(0.55)
    .blurb("Dropped, criticised or facing an old club: he wants to show someone they were wrong."),
    d(
        K::ContractYear,
        "Contract year",
        "pen",
        Player,
        true,
        "contract",
        &[(A("work_rate"), 0.05), (A("off_ball"), 0.04), (A("determination"), 0.05)],
        While,
        Private,
    )
    .blurb("Six months left and playing for a new deal."),
    d(K::SettledIn, "Settled in", "home", Player, true, "settling", &[(A("teamwork"), 0.04), (A("decisions"), 0.03)], Days(120), Close)
        .blurb("Feels at home at the club now."),
    d(K::FanFavourite, "Fan favourite", "heart", Player, true, "crowd", &[(A("composure"), 0.05), (A("determination"), 0.03)], Days(30), Public)
        .when(When::Home)
        .chance(0.5)
        .blurb("The crowd sings his name, and he grows when they do."),
    d(
        K::BigGameBuzz,
        "Big game buzz",
        "star",
        Player,
        true,
        "occasion",
        &[(A("composure"), 0.07), (A("anticipation"), 0.05), (A("determination"), 0.05), (A("decisions"), 0.03)],
        Match,
        Staff,
    )
    .blurb("Rises to the big occasion."),
    d(K::FreshLegs, "Fresh legs", "leaf", Player, true, "legs", &[(A("pace"), 0.04), (A("acceleration"), 0.05), (A("stamina"), 0.04)], Match, Staff)
        .blurb("Rested for a week and raring to go."),
    d(
        K::CaptainsArmband,
        "Captain's armband",
        "armband",
        Player,
        true,
        "armband",
        &[(A("leadership"), 0.08), (A("composure"), 0.03), (A("determination"), 0.03)],
        While,
        Public,
    )
    .blurb("Leads the side and plays like it."),
    d(K::ProudFather, "Proud father", "baby", Player, true, "joy", &[(A("determination"), 0.08), (A("work_rate"), 0.04)], Days(14), Close)
        .chance(0.8)
        .blurb("A new baby at home and walking on air."),
    d(K::HatTrickHero, "Hat-trick hero", "ball", Player, true, "confidence", &[(A("finishing"), 0.08), (A("composure"), 0.08)], Matches(1), Public)
        .blurb("Scored three last time out."),
    d(
        K::RevengeMatch,
        "Revenge match",
        "target",
        Player,
        true,
        "revenge",
        &[(A("aggression"), 0.08), (A("work_rate"), 0.06), (A("determination"), 0.06)],
        Match,
        Close,
    )
    .blurb("This opponent hurt him or his club before."),
    d(K::LegendNight, "Legend night", "crown", Player, true, "peak", &[(Technical, 0.18), (Mental, 0.20), (Physical, 0.08), (Keeping, 0.18)], Match, Private)
        .flat(6.0)
        .blurb("Everything clicks: the night an ordinary player plays like the best in the world."),
    d(K::TournamentHero, "Tournament hero", "trophy", Player, true, "tournament", &[(Mental, 0.08), (Technical, 0.06), (Keeping, 0.06)], While, Public)
        .when(When::Cup)
        .blurb("On a breakout cup run and playing out of his skin."),
    d(K::LastDance, "Last dance", "sunset", Player, true, "legacy", &[(A("determination"), 0.08), (A("leadership"), 0.04)], While, Public)
        .blurb("A veteran in his final season, going out on his terms."),
    d(K::HometownHero, "Hometown hero", "pin", Player, true, "hometown", &[(A("composure"), 0.05), (A("determination"), 0.04)], While, Public)
        .when(When::Home)
        .blurb("A local lad playing for his boyhood club."),
    d(K::FaithRestored, "Faith restored", "sun", Player, true, "confidence", &[(A("composure"), 0.05), (A("finishing"), 0.04)], Days(21), Public)
        .blurb("The first goal for the club is in; the weight is off."),
    d(K::OnSong, "On song", "note", Player, true, "form", &[(All, 0.04)], Match, Private).blurb("One of those days when it all comes off."),
    d(K::MentorsWord, "Mentor's word", "speech", Player, true, "nerves", &[(A("composure"), 0.06), (A("decisions"), 0.03)], Match, Staff)
        .chance(0.35)
        .blurb("A senior pro took the youngster aside before kick-off."),
    d(K::Buzzing, "Buzzing", "smile", Player, true, "happiness", &[(Mental, 0.03)], While, Staff).blurb("Delighted at the club, and it shows on the pitch."),
    d(K::MediaDarling, "Media darling", "camera", Player, true, "media", &[(A("composure"), 0.04), (A("concentration"), -0.05)], Days(21), Public)
        .chance(0.5)
        .blurb("Everyone wants a piece of him: full of himself, a little distracted."),
    // ---------------------------------------------------------- players: drops
    d(
        K::Distracted,
        "Distracted",
        "cloud",
        Player,
        false,
        "focus",
        &[(A("concentration"), -0.10), (A("decisions"), -0.06), (A("composure"), -0.03)],
        Days(10),
        Close,
    )
    .chance(0.6)
    .heal()
    .blurb("His mind is elsewhere: a move, his agent, family."),
    d(
        K::Homesick,
        "Homesick",
        "plane",
        Player,
        false,
        "settling",
        &[(A("teamwork"), -0.06), (A("determination"), -0.06), (A("concentration"), -0.04)],
        While,
        Close,
    )
    .heal()
    .blurb("New country, nobody who speaks his language, missing home."),
    d(
        K::Hungover,
        "Hungover",
        "glass",
        Player,
        false,
        "night",
        &[(A("stamina"), -0.08), (A("pace"), -0.05), (A("acceleration"), -0.05), (A("concentration"), -0.08), (A("decisions"), -0.04)],
        Matches(1),
        Private,
    )
    .blurb("A late night before a match."),
    d(
        K::Frustrated,
        "Frustrated",
        "storm",
        Player,
        false,
        "frustration",
        &[(A("teamwork"), -0.06), (A("aggression"), 0.08), (A("decisions"), -0.03)],
        While,
        Staff,
    )
    .chance(0.6)
    .heal()
    .blurb("Benched, or a promise broken: sulking and snapping into tackles."),
    d(K::Burnout, "Burnout", "battery", Player, false, "legs", &[(A("stamina"), -0.08), (A("determination"), -0.06), (A("pace"), -0.03)], Days(14), Staff)
        .chance(0.35)
        .blurb("Too many minutes, too little rest."),
    d(
        K::FearOfInjury,
        "Fear of injury",
        "bandage",
        Player,
        false,
        "courage",
        &[(A("bravery"), -0.10), (A("tackling"), -0.05), (A("aggression"), -0.06)],
        Matches(4),
        Staff,
    )
    .chance(0.6)
    .heal()
    .blurb("Back from a long lay-off and holding back in challenges."),
    d(K::Complacent, "Complacent", "sofa", Player, false, "complacency", &[(A("work_rate"), -0.07), (A("concentration"), -0.08)], Match, Staff)
        .chance(0.4)
        .blurb("Thinks the job is done before kick-off."),
    d(
        K::Scapegoat,
        "Scapegoat",
        "finger",
        Player,
        false,
        "confidence",
        &[(A("composure"), -0.08), (A("decisions"), -0.04), (A("finishing"), -0.04)],
        Days(14),
        Public,
    )
    .chance(0.6)
    .heal()
    .blurb("Blamed in public, and he has heard it."),
    d(
        K::FamilyWorries,
        "Family worries",
        "house",
        Player,
        false,
        "grief",
        &[(A("concentration"), -0.10), (A("determination"), -0.06), (A("composure"), -0.05)],
        Days(14),
        Close,
    )
    .blurb("Someone at home is ill."),
    d(
        K::WantsOut,
        "Wants out",
        "door",
        Player,
        false,
        "unsettled",
        &[(A("work_rate"), -0.08), (A("teamwork"), -0.08), (A("determination"), -0.05)],
        While,
        Staff,
    )
    .blurb("Has his heart set on leaving."),
    d(K::Exiled, "Frozen out", "snow", Player, false, "unsettled", &[(Mental, -0.06)], While, Public).blurb("Listed and out of the picture; why bother."),
    d(K::PressureCooker, "Pressure cooker", "kettle", Player, false, "pressure", &[(A("composure"), -0.08), (A("finishing"), -0.05)], While, Public)
        .blurb("Big fee, no goals yet: every miss gets louder."),
    d(K::Unsettled, "Unsettled", "wave", Player, false, "happiness", &[(Mental, -0.04)], While, Close).heal().blurb("Very unhappy at the club."),
    d(K::OffDay, "Off day", "fog", Player, false, "form", &[(All, -0.04)], Match, Private).blurb("Nothing goes right today."),
    d(K::BigGameNerves, "Big game nerves", "knees", Player, false, "occasion", &[(A("composure"), -0.07), (A("decisions"), -0.04)], Match, Close)
        .blurb("Shrinks when the stakes are high."),
    d(K::ToxicInfluence, "Bad influence", "skull", Player, false, "influence", &[(A("work_rate"), -0.04), (A("concentration"), -0.04)], Days(14), Private)
        .heal()
        .blurb("Spending his time with the wrong crowd in the squad."),
    // ---------------------------------------------------------- pairs
    d(K::Partnership, "Partnership", "link", Pair, true, "partner", &[(A("passing"), 0.05), (A("positioning"), 0.04), (A("teamwork"), 0.06)], While, Staff)
        .blurb("Knows where his partner will be without looking (when both play)."),
    d(K::Feud, "Feud", "bolt", Pair, false, "feud", &[(A("teamwork"), -0.08), (A("passing"), -0.04)], While, Close)
        .heal()
        .blurb("Not speaking to a team-mate, and it shows when they play together."),
    // ---------------------------------------------------------- team
    d(K::Momentum, "Momentum", "arrow", Team, true, "team_form", &[(Mental, 0.02)], While, Public).stacks(3).blurb("A winning run: each win adds a little."),
    d(
        K::LosingSlump,
        "Losing slump",
        "down",
        Team,
        false,
        "team_form",
        &[(A("composure"), -0.05), (A("determination"), -0.04), (A("decisions"), -0.03)],
        While,
        Public,
    )
    .blurb("Four defeats running: heads drop."),
    d(K::FortressHome, "Fortress", "castle", Team, true, "home_form", &[(A("composure"), 0.04), (A("determination"), 0.03)], While, Public)
        .when(When::Home)
        .blurb("Unbeaten at home for weeks."),
    d(K::DerbyFever, "Derby fever", "fire", Team, true, "derby", &[(A("aggression"), 0.08), (A("work_rate"), 0.06), (A("composure"), -0.03)], Match, Public)
        .blurb("A derby: more fight, more fouls, less calm."),
    d(K::SiegeMentality, "Siege mentality", "shield", Team, true, "team_spirit", &[(A("determination"), 0.06), (A("teamwork"), 0.06)], Matches(2), Staff)
        .blurb("Us against the world after a hard week."),
    d(
        K::NewManagerBounce,
        "New manager bounce",
        "whistle",
        Team,
        true,
        "new_manager",
        &[(A("work_rate"), 0.06), (A("determination"), 0.06)],
        Matches(4),
        Public,
    )
    .blurb("Everyone wants to impress the new boss."),
    d(K::RelegationNerves, "Relegation nerves", "cliff", Team, false, "table", &[(A("composure"), -0.06), (A("decisions"), -0.04)], While, Public)
        .blurb("In the bottom places with the end in sight."),
    d(K::HolidayMode, "Holiday mode", "palm", Team, false, "table", &[(A("work_rate"), -0.06), (A("concentration"), -0.05)], While, Staff)
        .blurb("Nothing left to play for."),
    d(K::TitlePressure, "Title pressure", "weight", Team, false, "table", &[(A("composure"), -0.05), (A("determination"), 0.06)], While, Public)
        .blurb("A title race in the run-in: more fight, less calm."),
    d(K::CupRunBelief, "Cup run belief", "cup", Team, true, "cup", &[(A("determination"), 0.06), (A("composure"), 0.03)], While, Public)
        .when(When::Cup)
        .blurb("Knocked out a bigger side and believes."),
    d(K::DividedDressingRoom, "Divided dressing room", "split", Team, false, "team_spirit", &[(A("teamwork"), -0.08), (A("positioning"), -0.03)], While, Staff)
        .blurb("Cliques pulling in different directions."),
    d(K::UnitedDressingRoom, "United dressing room", "hands", Team, true, "team_spirit", &[(A("teamwork"), 0.06), (A("determination"), 0.03)], While, Staff)
        .blurb("A happy, tight squad."),
    d(K::EuropeanHangover, "Midweek hangover", "moon", Team, false, "legs_team", &[(A("stamina"), -0.05), (A("pace"), -0.03)], Match, Public)
        .blurb("Away in a continental tie a few days ago."),
    d(K::GoldenGeneration, "Golden generation", "seed", Team, true, "generation", &[(A("teamwork"), 0.05)], Match, Public)
        .blurb("Five or more of the club's own academy in the side."),
    d(K::CaptainLost, "Captain lost", "empty", Team, false, "leadership", &[(A("teamwork"), -0.05), (A("composure"), -0.03)], Days(21), Staff)
        .blurb("The captain is out or gone."),
    d(
        K::UnderdogSpirit,
        "Underdog spirit",
        "dog",
        Team,
        true,
        "occasion_team",
        &[(A("determination"), 0.08), (A("bravery"), 0.06), (A("work_rate"), 0.05)],
        Match,
        Public,
    )
    .blurb("Nobody gives them a chance."),
    d(K::RivalMindGames, "Rattled by mind games", "brain", Team, false, "mind_games", &[(A("composure"), -0.05)], Matches(1), Public)
        .blurb("The other manager got into their heads in the press."),
    d(K::RivalFiredUp, "Fired up by mind games", "brain", Team, true, "mind_games", &[(A("determination"), 0.06)], Matches(1), Public)
        .blurb("The other manager's words gave them extra motivation."),
    d(K::ElectricAtmosphere, "Electric atmosphere", "bolt", Team, true, "atmosphere", &[(A("composure"), 0.04), (A("determination"), 0.03)], Match, Public)
        .when(When::Home)
        .blurb("A packed, roaring home crowd."),
    d(K::HostileCrowd, "Hostile crowd", "noise", Team, false, "atmosphere", &[(A("composure"), -0.04)], Match, Public)
        .when(When::Away)
        .blurb("A roaring crowd against them."),
    d(K::ToxicCrowd, "Toxic crowd", "boo", Team, false, "atmosphere", &[(A("composure"), -0.05)], While, Public)
        .when(When::Home)
        .blurb("Their own fans are on their backs."),
    // ---------------------------------------------------------- the manager
    d(K::Honeymoon, "Honeymoon", "ring", Manager, true, "standing", &[], Days(75), Public).talk(1.15).blurb("New in the job: people listen."),
    d(K::UnderPressure, "Under pressure", "gauge", Manager, false, "pressure_mgr", &[], While, Public)
        .talk(0.9)
        .blurb("Results are bad and everyone knows it."),
    d(K::RespectedVoice, "Respected voice", "medal", Manager, true, "standing", &[], Days(300), Public)
        .talk(1.2)
        .blurb("A trophy behind you: your word carries."),
    d(K::CredibilityHit, "Credibility hit", "crack", Manager, false, "credibility", &[], Days(28), Public)
        .talk(0.8)
        .blurb("Broken promises and contradictions: they are not sure what you say means anything."),
    // ---------------------------------------------------------- live (match only)
    d(
        K::Rattled,
        "Rattled",
        "shake",
        Live,
        false,
        "live_nerves",
        &[(A("composure"), -0.12), (A("decisions"), -0.08), (A("first_touch"), -0.05)],
        Minutes(0),
        Public,
    )
    .heal()
    .blurb("A miss or a mistake is eating at him."),
    d(
        K::NervousDebut,
        "Nervous debut",
        "knees",
        Live,
        false,
        "live_nerves",
        &[(A("composure"), -0.12), (A("first_touch"), -0.08), (A("decisions"), -0.06)],
        Minutes(25),
        Public,
    )
    .heal()
    .blurb("A first big game: heavy legs and a nervous first touch."),
    d(
        K::AdrenalineRush,
        "Adrenaline rush",
        "zap",
        Live,
        true,
        "live_rush",
        &[(A("pace"), 0.05), (A("acceleration"), 0.06), (A("strength"), 0.04)],
        Minutes(10),
        Public,
    )
    .blurb("Just scored or saved something big: flying."),
    d(
        K::InTheZone,
        "In the zone",
        "eye",
        Live,
        true,
        "live_zone",
        &[
            (A("composure"), 0.10),
            (A("decisions"), 0.08),
            (A("finishing"), 0.08),
            (A("passing"), 0.06),
            (A("first_touch"), 0.06),
            (A("dribbling"), 0.06),
            (Keeping, 0.08),
        ],
        Minutes(20),
        Public,
    )
    .blurb("Everything he touches works."),
    d(K::SecondWind, "Second wind", "wind", Live, true, "live_legs", &[(A("work_rate"), 0.08), (A("stamina"), 0.06)], Minutes(0), Public)
        .blurb("A late goal: tired legs find more."),
    d(K::BookedAndCareful, "Booked and careful", "card", Live, false, "live_card", &[(A("aggression"), -0.25), (A("tackling"), -0.06)], Minutes(0), Public)
        .blurb("On a yellow: holding back in the tackle."),
    d(K::SeeingRed, "Seeing red", "angry", Live, false, "live_card", &[(A("aggression"), 0.15), (A("composure"), -0.08)], Minutes(0), Public)
        .heal()
        .blurb("A hothead on a booking, wound up."),
    d(K::LeadersShout, "Leader's shout", "speech", Live, true, "live_lead", &[(A("concentration"), 0.08), (A("composure"), 0.06)], Minutes(12), Public)
        .blurb("The captain gathered them after the goal."),
    d(K::ContagiousFear, "Contagious fear", "ghost", Live, false, "live_fear", &[(A("composure"), -0.06), (A("decisions"), -0.04)], Minutes(15), Public)
        .heal()
        .blurb("A key man is rattled and nobody steadies the side."),
    d(K::ComplacentLead, "Taking it easy", "sofa", Live, false, "live_ease", &[(A("work_rate"), -0.08), (A("concentration"), -0.08)], Minutes(0), Public)
        .blurb("Three goals up and switching off."),
    d(
        K::ComebackMentality,
        "Comeback mentality",
        "climb",
        Live,
        true,
        "live_fight",
        &[(A("work_rate"), 0.08), (A("determination"), 0.08), (A("off_ball"), 0.04), (A("composure"), 0.03)],
        Minutes(0),
        Public,
    )
    .blurb("Behind, and refusing to accept it."),
    d(K::FreshLegsSub, "Fresh legs", "leaf", Live, true, "live_legs", &[(A("pace"), 0.04), (A("acceleration"), 0.05)], Minutes(15), Public)
        .blurb("Just on, and the legs are fresh."),
    d(K::CrowdSurge, "Crowd surge", "noise", Live, true, "live_crowd", &[(A("composure"), 0.04), (A("determination"), 0.04)], Minutes(8), Public)
        .when(When::Home)
        .blurb("A home goal and the stadium is rocking."),
    d(K::InspiredTalk, "Inspired", "spark", Live, true, "live_talk", &[(Mental, 0.05), (Physical, 0.02)], Minutes(30), Public)
        .blurb("The team talk got through to him."),
    d(K::Deflated, "Deflated", "down", Live, false, "live_talk", &[(Mental, -0.04)], Minutes(20), Public).heal().blurb("The team talk went down badly."),
];

/// The catalogue entry for a state.
pub fn def(kind: Kind) -> &'static Def {
    DEFS.iter().find(|d| d.kind == kind).expect("every state has a catalogue entry")
}
