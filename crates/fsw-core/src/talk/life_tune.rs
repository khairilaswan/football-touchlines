//! Every number behind people's own time and where they are during the day,
//! in one place for the future tuning file. No balancing pass has been run
//! on these: they are sensible first values.

/// Times of day, in minutes after midnight.
pub mod clock {
    crate::knobs! {
        KNOBS in "life.clock", group "life", section "Clock";
        /// Players and coaches are in from this time.
        pub TRAINING_IN: u16 = 8 * 60;
        /// The working day at the training ground ends (the evening starts).
        pub EVENING: u16 = 17 * 60 + 30;
        /// The day after a match the squad only does a morning recovery session.
        pub RECOVERY_DAY_OUT: u16 = 12 * 60 + 30;
        /// Office, boardroom and press-room hours.
        pub OFFICE_IN: u16 = 8 * 60 + 30;
        /// Office, boardroom and press-room hours.
        pub OFFICE_OUT: u16 = 18 * 60;
        /// Extra training, the gym and treatment in the evening end at these times.
        pub EXTRA_TRAINING_END: u16 = 19 * 60 + 30;
        /// Extra training, the gym and treatment in the evening end at these times.
        pub GYM_END: u16 = 19 * 60;
        /// Extra training, the gym and treatment in the evening end at these times.
        pub TREATMENT_END: u16 = 19 * 60;
        /// Staff working late stay until.
        pub LATE_WORK_END: u16 = 21 * 60 + 30;
        /// Nights out start in town at.
        pub NIGHT_OUT_FROM: u16 = 20 * 60;
    }
}

crate::knobs! {
    KNOBS in "life", group "life", section "Away from training";
    /// Chance a scout is away watching games on a weekday.
    pub SCOUT_AWAY: f64 = 0.35;
}

/// The gym (players).
pub mod gym {
    crate::knobs! {
        KNOBS in "life.gym", group "life", section "Gym";
        /// Condition after a hard session (a small cost, unlike rest).
        pub CONDITION: f32 = -0.01;
        /// Training progress added to one physical attribute.
        pub PROGRESS: f32 = 0.04;
        /// Strain chance per session, times (1 + 2 x tiredness) and injury proneness.
        pub STRAIN: f64 = 0.0025;
        /// A fitness coach at the club halves it.
        pub FITNESS_COACH_CUT: f64 = 0.5;
        /// Days out with a gym strain.
        pub STRAIN_DAYS: (u32, u32) = (2, 7);
        /// Staff notice.
        pub NOTICED: f64 = 0.4;
    }
}

/// Extra training on a tired body.
pub mod overwork {
    crate::knobs! {
        KNOBS in "life.overwork", group "life", section "Overwork";
        /// Below this condition, extra work can lead to a knock.
        pub TIRED: f32 = 0.85;
        /// Below this condition, extra work can lead to a knock.
        pub KNOCK: f64 = 0.006;
        /// Below this condition, extra work can lead to a knock.
        pub DAYS: (u32, u32) = (3, 10);
    }
}

/// Nights out (on top of the trouble and the hangover rules in `life`).
pub mod night {
    crate::knobs! {
        KNOBS in "life.night", group "life", section "Night";
        /// Late for training the next morning: times (1 - professionalism) squared.
        /// Nobody with professionalism 75+ is late, nor after a match (the morning is free).
        pub LATE: f64 = 0.06;
        /// The night before a match makes it more likely.
        pub LATE_BEFORE_MATCH: f64 = 1.6;
        /// Hurt on a night out: base chance plus risk (impulsiveness, controversy, temper) times this.
        pub INJURY_BASE: f64 = 0.003;
        /// Hurt on a night out: base chance plus risk (impulsiveness, controversy, temper) times this.
        pub INJURY_RISK: f64 = 0.012;
        /// Hurt on a night out: base chance plus risk (impulsiveness, controversy, temper) times this.
        pub INJURY_DAYS: (u32, u32) = (3, 15);
        /// The board's view of a player in the papers after a night out.
        pub BOARD_HIT: f32 = 0.5;
        /// How likely a night out is (times his party-going): on a match night, when the next morning is free.
        pub AFTER_MATCH: f64 = 1.4;
        /// ... on a normal night with training in the morning.
        pub TRAINING_NEXT: f64 = 0.12;
        /// ... the night before a match.
        pub BEFORE_MATCH: f64 = 0.02;
        /// ... the night before a match, for the very impulsive and unprofessional.
        pub BEFORE_MATCH_WILD: f64 = 0.2;
    }
    /// A row on a night out also counts as a bust-up for discipline.
    pub const ROW_IS_INCIDENT: bool = true;
}

/// Staff evenings.
pub mod staff {
    crate::knobs! {
        KNOBS in "life.staff", group "life", section "Staff";
        /// Working late, by role: what comes of it.
        /// Physio: chance one injured player is a day closer to fitness.
        pub PHYSIO_DAY_OFF: f64 = 0.35;
        /// Coach: a one-to-one with a player (training progress, and trust both ways).
        pub COACH_PROGRESS: f32 = 0.03;
        /// Fitness coach: condition for a few tired players.
        pub FITNESS_CONDITION: f32 = 0.01;
        /// Fitness coach: condition for a few tired players.
        pub FITNESS_PLAYERS: usize = 3;
        /// Scout: knowledge of a player on his list.
        pub SCOUT_KNOWLEDGE: u8 = 6;
        /// Analyst: chance he sends the manager a note on the next opponent.
        pub ANALYST_NOTE: f64 = 0.25;
        /// A drink with a colleague: chance it ends in a disagreement (times 1 - temperament).
        pub SOCIAL_ROW: f64 = 0.08;
        /// Family evening for staff with a poor working week: trust in you lifts a little.
        pub FAMILY_SETTLES: f64 = 0.1;
    }
}

/// Variety: people do not do the same thing every evening.
pub mod variety {
    crate::knobs! {
        KNOBS in "life.variety", group "life", section "Variety";
        /// Each time he did an activity in the last week, its chance is times this.
        pub REPEAT: f64 = 0.45;
        /// A pastime done in the last this many days is rarely picked again.
        pub PASTIME_DAYS: i64 = 21;
        /// Monday's roll for the least professional being late (times how slack the squad is).
        pub MONDAY_LATE: f64 = 0.005;
    }
}
