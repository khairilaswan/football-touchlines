//! Every Kickfeed number in one place (Developer Studio > Kickfeed).
//! What your own words and clicks can move in a day is capped in
//! [`super::led`]'s day knobs, for the classic rules and the AI alike.

/// Posts kept in the save (oldest dropped first; your own are kept longest).
pub const KEEP_POSTS: usize = 700;
/// Notifications kept.
pub const KEEP_NOTES: usize = 120;

/// How often people post: base chance an event becomes a post, times
/// (0.35 + 0.9 x extroversion + 0.3 x controversy - 0.25 x professionalism).
pub mod rate {
    crate::knobs! {
        KNOBS in "kickfeed.rate", group "kickfeed", section "Post chances";
        pub NIGHT_OUT: f64 = 0.35;
        pub SOCIAL: f64 = 0.45;
        pub CHARITY: f64 = 0.6;
        pub GYM: f64 = 0.09;
        pub EXTRA_TRAINING: f64 = 0.12;
        pub FAMILY: f64 = 0.08;
        pub HOBBY: f64 = 0.06;
        /// Free time out and about (a pastime): its own post and photo.
        pub LEISURE: f64 = 0.3;
        pub MEDIA: f64 = 0.6;
        pub INJURY: f64 = 0.7;
        /// After scoring, after a great game, after a bad one.
        pub GOAL: f64 = 0.85;
        /// After scoring, after a great game, after a bad one.
        pub GREAT_GAME: f64 = 0.55;
        /// After scoring, after a great game, after a bad one.
        pub BAD_GAME: f64 = 0.25;
        /// Dropped, when unhappy: a cryptic post.
        pub DROPPED: f64 = 0.3;
        /// A hidden state shows in a post (per day it starts).
        pub STATE_HINT: f64 = 0.45;
        /// Fans of the career's club posting on a normal day (each of up to `FAN_POSTS`).
        pub FAN_DAY: f64 = 0.35;
        /// Fans of the career's club posting on a normal day (each of up to `FAN_POSTS`).
        pub FAN_POSTS: usize = 3;
        /// A journalist posting a transfer rumour or story from the news.
        pub JOURNALIST: f64 = 0.6;
        /// A rival manager's mind games before a big match against you.
        pub MIND_GAMES: f64 = 0.35;
        /// Controversial players (70+) posting something they delete the next day.
        pub RANT: f64 = 0.25;
    }
}

crate::knobs! {
    KNOBS in "kickfeed", group "kickfeed", section "Feed";
    /// Ratings that count as a great or a bad game.
    pub GREAT_RATING: f32 = 7.8;
    /// Ratings that count as a great or a bad game.
    pub BAD_RATING: f32 = 5.7;
    /// Importance at or above which a post is worded by the AI (when allowed),
    /// gets an automatic picture (when allowed) and counts as a big moment.
    pub AI_WORDS_FROM: u8 = 6;
    /// Importance at or above which a post is worded by the AI (when allowed),
    /// gets an automatic picture (when allowed) and counts as a big moment.
    pub AUTO_PICTURE_FROM: u8 = 7;
    /// Importance at or above which a post is worded by the AI (when allowed),
    /// gets an automatic picture (when allowed) and counts as a big moment.
    pub BIG_MOMENT: u8 = 8;
    /// Days before a big moment you ignored is held against you.
    pub IGNORE_DAYS: i64 = 2;
    /// AI words a day by AI intensity (low, normal, rich).
    pub WORDS_A_DAY: [u8; 3] = [2, 6, 12];
    /// Automatic pictures a day by AI intensity (low, normal, rich).
    pub PICTURES_A_DAY: [u8; 3] = [1, 3, 6];
}

/// Followers.
pub mod followers {
    crate::knobs! {
        KNOBS in "kickfeed.followers", group "kickfeed", section "Followers";
        /// Player: base + ability^2 x this, x club reputation factor, x (0.6 + extroversion).
        pub PLAYER_BASE: f64 = 800.0;
        /// Player: base + ability^2 x this, x club reputation factor, x (0.6 + extroversion).
        pub PLAYER_PER_ABILITY2: f64 = 22.0;
        /// Club: fan base x this.
        pub CLUB_PER_FAN: f64 = 2.2;
        /// The human player starts from reputation x this.
        pub USER_PER_REP: f64 = 900.0;
    }
}

crate::knobs! {
    KNOBS_2 in "kickfeed", group "kickfeed", section "Feed";
    /// Fan likes: followers x this x (importance / 10) x mood factor.
    pub LIKE_RATE: f64 = 0.012;
    /// Likes on your comment: the post author's followers x this, plus your own followers x `COMMENT_OWN`, times the tone fit.
    pub COMMENT_REACH: f64 = 0.0006;
    /// Likes on your comment from your own followers.
    pub COMMENT_OWN: f64 = 0.004;
}

/// Fan mood for the career's club, -100 to 100.
pub mod mood {
    crate::knobs! {
        KNOBS in "kickfeed.mood", group "kickfeed", section "Fan mood";
        pub WIN: i32 = 12;
        pub DRAW: i32 = -3;
        pub LOSS: i32 = -15;
        /// Extra for a big win or a heavy defeat (3+ goals).
        pub BIG: i32 = 8;
        /// A new signing announced.
        pub SIGNING: i32 = 6;
        /// Moves this share of the way back to 0 each day.
        pub DRIFT: f32 = 0.04;
        /// At or below this before a home match: a toxic crowd; at or above: electric.
        pub TOXIC: i8 = -55;
        /// At or below this before a home match: a toxic crowd; at or above: electric.
        pub ELECTRIC: i8 = 60;
        /// "#...Out" trends below this.
        pub OUT: i8 = -40;
        /// Hype trends above this.
        pub HYPE: i8 = 40;
    }
}

/// What your likes and comments do to the person you react to.
pub mod react {
    crate::knobs! {
        KNOBS in "kickfeed.react", group "kickfeed", section "Reactions to posts";
        /// A like: trust (more for a big moment).
        pub LIKE_TRUST: i8 = 1;
        /// A like: trust (more for a big moment).
        pub LIKE_BIG_TRUST: i8 = 2;
        /// Ignoring a big moment.
        pub IGNORED_TRUST: i8 = -1;
        /// Comments by tone: trust, mood.
        pub PRAISE: (i8, i32) = (3, 2);
        /// Comments by tone: trust, mood.
        pub SUPPORT: (i8, i32) = (2, 3);
        /// Comments by tone: trust, mood.
        pub BANTER: (i8, i32) = (1, 1);
        /// Comments by tone: trust, mood.
        pub CRITICISE: (i8, i32) = (-6, -4);
        /// Liking a rival manager's dig at your club: fan mood.
        pub LIKED_A_DIG: i32 = -6;
        /// Liking a post that criticises your own player: his trust.
        pub LIKED_CRITICISM: i8 = -3;
    }
}

/// Your own posts.
pub mod own {
    crate::knobs! {
        KNOBS in "kickfeed.own", group "kickfeed", section "Your own posts";
        /// Thanking the fans: fan mood (once every few days counts).
        pub THANKS: i32 = 4;
        /// Thanking the fans: fan mood (once every few days counts).
        pub THANKS_EVERY: i64 = 4;
        /// Praising a player in public: trust and mood.
        pub PRAISE: (i8, i32) = (3, 3);
        /// Criticising a player in public.
        pub CRITICISE: (i8, i32) = (-8, -6);
        /// A reply to critics lands well with this chance (else it backfires).
        pub REPLY_LANDS: f64 = 0.55;
        /// A reply to critics lands well with this chance (else it backfires).
        pub REPLY: (i32, i32) = (4, -6);
        /// Teasing a signing: hype now, and what happens if one arrives (or not) in time.
        pub TEASE: i32 = 5;
        /// Teasing a signing: hype now, and what happens if one arrives (or not) in time.
        pub TEASE_DAYS: i64 = 14;
    }
    crate::knobs! {
        KNOBS_2 in "kickfeed.own", group "kickfeed", section "Your own posts";
        /// A teased signing that arrives in time: fan mood.
        pub TEASE_KEPT: i32 = 5;
        /// A teased signing that never comes: fan mood.
        pub TEASE_BROKEN: i32 = -8;
        /// A public promise ("we will win on Saturday") that is kept.
        pub PROMISE_KEPT: i32 = 3;
        /// A public promise ("we will win on Saturday") that is broken.
        pub PROMISE_BROKEN: i32 = -6;
        /// Criticising the board or the owner in public: board confidence.
        pub BOARD_HIT: f32 = 3.0;
        /// Posts within an hour before the club's media officer steps in.
        pub BURST: usize = 3;
    }
}

crate::knobs! {
    KNOBS_3 in "kickfeed", group "kickfeed", section "Feed";
    /// Asking your staff what a post means: base chance they read it right, plus
    /// the assistant's man management / 100 x this.
    pub READ_BASE: f64 = 0.25;
    /// Asking your staff what a post means: base chance they read it right, plus
    /// the assistant's man management / 100 x this.
    pub READ_SKILL: f64 = 0.55;
}

/// Following people outside the club, and other clubs' big results.
pub mod follow {
    crate::knobs! {
        KNOBS in "kickfeed.follow", group "kickfeed", section "Following and big results";
        /// Suggestions shown in each group.
        pub SUGGEST: usize = 12;
        /// Chance a followed player posts on a day, times how much he likes posting.
        pub DAILY: f64 = 0.35;
        /// Most posts a day from people you follow.
        pub POSTS_A_DAY: usize = 6;
        /// Other clubs' results posted a day at most.
        pub BIG_A_DAY: usize = 4;
        /// How big a match must be to be posted (reputation / 10, plus derbies, upsets, goals, your league).
        pub BIG_AT: u32 = 9;
    }
}
