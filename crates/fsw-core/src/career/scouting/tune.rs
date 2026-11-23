//! Every scouting number, registered with the Developer Studio. These are
//! first values; no balancing pass has been run.

/// What the club knows of nations and regions.
pub mod area {
    crate::knobs! {
        KNOBS in "scouting.area", group "scouting", section "Network knowledge";
        /// Knowledge of the club's own nation when the network is first set up (0 to 100).
        pub HOME_NATION: f32 = 55.0 => [0.0, 100.0];
        /// Knowledge of the club's own region when the network is first set up.
        pub HOME_REGION: f32 = 70.0 => [0.0, 100.0];
        /// Knowledge a nation gains for each week a scout works there.
        pub WEEKLY_GAIN: f32 = 5.0;
        /// Knowledge a region gains for each week a scout works there.
        pub REGION_GAIN: f32 = 8.0;
        /// Knowledge lost each week by a nation or region nobody works in.
        pub DECAY: f32 = 0.35;
        /// Nothing falls below this share of where it started.
        pub FLOOR_SHARE: f32 = 0.6 => [0.0, 1.0];
        /// Weekly knowledge a partner club adds to its nation.
        pub PARTNER_GAIN: f32 = 2.5;
        /// How much of a nation's knowledge every player there starts with
        /// (a share; 0.4 of 60 is 24 of 100).
        pub PLAYER_BASE: f32 = 0.4 => [0.0, 1.0];
        /// Familiarity a scout has with his home nation.
        pub SCOUT_HOME: f32 = 80.0;
        /// Familiarity a scout has with the one other nation he knows.
        pub SCOUT_SECOND: f32 = 45.0;
        /// Familiarity a scout gains each week he works in a nation.
        pub SCOUT_GAIN: f32 = 3.0;
    }
}

/// The scouting budget and what things cost.
pub mod money {
    crate::knobs! {
        KNOBS in "scouting.money", group "scouting", section "Budget and costs";
        /// Season scouting budget by the club's division (top flight first).
        pub BUDGET: [i64; 5] = [900_000, 300_000, 110_000, 40_000, 12_000] => labels ["Tier 1", "Tier 2", "Tier 3", "Tier 4", "Tier 5"];
        /// Cost of one scout working one week in the club's own nation, by division.
        pub WEEK_HOME: [i64; 5] = [6_000, 2_500, 1_000, 400, 150] => labels ["Tier 1", "Tier 2", "Tier 3", "Tier 4", "Tier 5"];
        /// A week abroad costs this many times a week at home.
        pub ABROAD: f64 = 2.5;
        /// A data pack for one league for the season, by the club's division.
        pub DATA_PACK: [i64; 5] = [60_000, 25_000, 10_000, 4_000, 1_500] => labels ["Tier 1", "Tier 2", "Tier 3", "Tier 4", "Tier 5"];
        /// Going to watch a match in person (travel and a ticket), by division.
        pub TRIP: [i64; 5] = [4_000, 1_500, 700, 300, 100] => labels ["Tier 1", "Tier 2", "Tier 3", "Tier 4", "Tier 5"];
        /// A week's trial for a player, by division.
        pub TRIAL: [i64; 5] = [20_000, 8_000, 3_000, 1_200, 400] => labels ["Tier 1", "Tier 2", "Tier 3", "Tier 4", "Tier 5"];
        /// A medical check by the club's doctors before signing, by division.
        pub MEDICAL: [i64; 5] = [8_000, 3_000, 1_200, 500, 150] => labels ["Tier 1", "Tier 2", "Tier 3", "Tier 4", "Tier 5"];
        /// Asking around for character references, by division.
        pub REFERENCES: [i64; 5] = [3_000, 1_200, 500, 200, 80] => labels ["Tier 1", "Tier 2", "Tier 3", "Tier 4", "Tier 5"];
        /// A partner club agreement, each season, by division.
        pub PARTNER: [i64; 5] = [150_000, 60_000, 25_000, 10_000, 3_000] => labels ["Tier 1", "Tier 2", "Tier 3", "Tier 4", "Tier 5"];
        /// Running the schools network for a month, per level, by division.
        pub SCHOOLS: [i64; 5] = [8_000, 3_000, 1_200, 500, 150] => labels ["Tier 1", "Tier 2", "Tier 3", "Tier 4", "Tier 5"];
        /// Scouts stop working abroad once spending passes this share of the budget.
        pub ABROAD_STOP: f64 = 1.0;
    }
}

/// How a scout forms a view of a player.
pub mod judge {
    crate::knobs! {
        KNOBS in "scouting.judge", group "scouting", section "Scout judgement";
        /// Spread (standard deviation, ability points) of a scout's guess at
        /// current ability with judging ability 50 and nothing known.
        pub NOISE: f64 = 7.0;
        /// Spread of the guess at potential with judging potential 50.
        pub POT_NOISE: f64 = 9.0;
        /// Each judging point above 50 takes this share off the spread.
        pub JUDGE_CUT: f64 = 0.012;
        /// Knowing the player completely takes this share off the spread.
        pub KNOWLEDGE_CUT: f64 = 0.6 => [0.0, 1.0];
        /// Working in an unfamiliar nation widens the spread by up to this share.
        pub ABROAD_WIDEN: f64 = 0.5;
        /// Seeing him play in person takes this share off the spread.
        pub IN_PERSON_CUT: f64 = 0.2 => [0.0, 1.0];
        /// Chance a scout has a bias (overrating fast wingers, his own
        /// countrymen, youngsters, and so on).
        pub BIAS_CHANCE: f64 = 0.65 => [0.0, 1.0];
        /// Ability points a bias adds to the guess.
        pub BIAS_POINTS: f64 = 4.0;
        /// Half stars two reports must differ by to count as a disagreement.
        pub DISAGREE: u8 = 2;
        /// Days before a call can be judged for the scout's track record.
        pub CALL_DAYS: i64 = 180;
        /// Reports kept (the oldest unshortlisted go first).
        pub MAX_OPINIONS: usize = 900;
    }
}

/// The recruitment meeting, focuses and the head of recruitment.
pub mod meet {
    crate::knobs! {
        KNOBS in "scouting.meet", group "scouting", section "Meetings and focuses";
        /// Day of the week of the recruitment meeting (0 Monday to 6 Sunday).
        pub DAY: u32 = 4 => [0.0, 6.0];
        /// Players the head of recruitment brings to a meeting.
        pub ITEMS: usize = 5;
        /// Players a delegated head of recruitment shortlists each week.
        pub DELEGATE_PICKS: usize = 3;
        /// Players the network checks for each active focus each week.
        pub FOCUS_WATCH: usize = 2;
        /// Knowledge gained on a player checked for a focus.
        pub FOCUS_GAIN: u8 = 18;
        /// Most focuses the club can run at once.
        pub MAX_FOCUSES: usize = 6;
        /// Players kept on a focus list.
        pub FOCUS_LIST: usize = 25;
    }
}

/// Things that happen around scouting: agents, tips, the press and rivals.
pub mod intel {
    crate::knobs! {
        KNOBS in "scouting.intel", group "scouting", section "Agents, rumours and rivals";
        /// Weekly chance an agent offers the club one of his players.
        pub AGENT_OFFER: f64 = 0.3 => [0.0, 1.0];
        /// Weekly chance a shady agent offers a tip for a fee.
        pub TIP: f64 = 0.08 => [0.0, 1.0];
        /// Base chance a paid tip is a scam (more for manipulative agents).
        pub SCAM: f64 = 0.35 => [0.0, 1.0];
        /// Weekly chance each well-connected scout hears something
        /// (scales with his contacts).
        pub CONTACT_TIP: f64 = 0.15 => [0.0, 1.0];
        /// Weekly chance the press finds out about a player the club is
        /// watching closely.
        pub LEAK: f64 = 0.1 => [0.0, 1.0];
        /// Asking prices rise by this share for each level of press heat.
        pub HEAT_PRICE: f64 = 0.04;
        /// Most press heat a player can have.
        pub HEAT_MAX: u8 = 3;
        /// Days press heat lasts.
        pub HEAT_DAYS: i64 = 45;
        /// Days a decoy keeps the press and rivals busy.
        pub DECOY_DAYS: i64 = 30;
        /// Weekly chance another club starts scouting a player on the shortlist.
        pub RIVAL: f64 = 0.06 => [0.0, 1.0];
        /// Weeks a rival club watches before it may bid (in a window).
        pub RIVAL_WEEKS: u8 = 3;
        /// Weekly chance a shortlisted player leaves a clue on Kickfeed.
        pub KICKFEED_CLUE: f64 = 0.12 => [0.0, 1.0];
        /// Weekly chance a scout's trip turns into a story.
        pub STORY: f64 = 0.07 => [0.0, 1.0];
        /// Weekly chance another club tries to poach one of the scouts.
        pub POACH: f64 = 0.01 => [0.0, 1.0];
        /// Intel items kept.
        pub KEEP: usize = 60;
    }
}

/// Watching in person, trials, references and medical checks.
pub mod deep {
    crate::knobs! {
        KNOBS in "scouting.deep", group "scouting", section "Watching, trials and checks";
        /// Knowledge gained when you watch a player in person.
        pub WATCH_ME: u8 = 20;
        /// Knowledge gained when a scout watches him in person.
        pub WATCH_SCOUT: u8 = 30;
        /// Extra knowledge when you go together with a scout.
        pub WATCH_TOGETHER: u8 = 15;
        /// How far ahead the next match can be to book a watch, in days.
        pub WATCH_AHEAD: i64 = 21;
        /// How long a trial lasts, in days.
        pub TRIAL_DAYS: i64 = 7;
        /// How long asking around for references takes, in days.
        pub REFERENCE_DAYS: i64 = 5;
        /// Knowledge needed for each layer of hidden information:
        /// attributes, personality, form states, private life.
        pub LAYERS: [u8; 4] = [25, 50, 75, 90] => labels ["Attributes", "Personality", "States", "Private life"];
        /// Days a scout spends stuck when a trip goes wrong.
        pub STUCK_DAYS: i64 = 7;
    }
}

/// Partner clubs, the schools network and recruitment results.
pub mod club {
    crate::knobs! {
        KNOBS in "scouting.club", group "scouting", section "Partners, schools and results";
        /// Most partner clubs at once.
        pub MAX_PARTNERS: usize = 3;
        /// Young players a partner club puts forward each month.
        pub PARTNER_PICKS: usize = 2;
        /// Highest schools network level.
        pub SCHOOL_LEVELS: u8 = 3;
        /// Extra youngsters the schools network adds to an intake, per level.
        pub SCHOOL_INTAKE: f64 = 0.5;
        /// Potential points the schools network adds to intake youngsters, per level.
        pub SCHOOL_POTENTIAL: f64 = 1.5;
        /// Months a schools find takes to be ready for the academy.
        pub SCHOOL_MONTHS: u8 = 12;
        /// Minutes share (of the possible) that counts a signing as a regular.
        pub REGULAR_SHARE: f64 = 0.5 => [0.0, 1.0];
    }
}
