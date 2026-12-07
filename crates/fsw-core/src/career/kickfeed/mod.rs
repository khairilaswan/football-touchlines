//! Kickfeed: the game's social network. Players, staff, owners, journalists,
//! rival managers, club accounts, fans and the human player post, like and
//! comment.
//!
//! Posts come from what really happened: evenings out ([`crate::talk::life`]),
//! results, goals and bad games, Performance Dynamics states (a hidden state
//! can show in a post before anyone tells you), transfers and the news. Each
//! person posts in their own style and as often as their personality says.
//!
//! Everything is rules and templates, so it works with the AI off. With the
//! AI on, important posts are reworded in the person's own voice (a daily cap
//! set by the AI intensity) and pictures are drawn by the image studio
//! (automatically for big moments up to a daily cap, or when the player
//! clicks a photo). Likes and comments are not decoration: they move trust
//! and mood, can start PDS states, and fan mood reaches the stadium.
//!
//! Numbers: [`tune`]. Post generation: [`make`]. Reactions: [`react`].
//! Screens: [`view`]. AI prompts: [`words`].

pub mod follow;
pub mod led;
pub mod make;
pub mod react;
pub mod tune;
pub mod view;
pub mod words;

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use super::Career;
use crate::date::Date;
use crate::model::{Id, World};
use crate::rng::hash_str;
use crate::talk::Who;

/// Who wrote a post or a comment.
#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, PartialOrd, Ord, Hash)]
#[serde(tag = "kind", content = "id", rename_all = "snake_case")]
pub enum Author {
    /// The human player.
    User,
    Player(Id),
    Staff(Id),
    Owner(Id),
    Agent(Id),
    Journalist(Id),
    /// A club's official account.
    Club(Id),
    /// A fan account (index into [`Kickfeed::fans`]).
    Fan(u32),
}

impl Author {
    pub fn who(self) -> Option<Who> {
        match self {
            Author::User => Some(Who::User),
            Author::Player(i) => Some(Who::Player(i)),
            Author::Staff(i) => Some(Who::Staff(i)),
            Author::Owner(i) => Some(Who::Owner(i)),
            Author::Agent(i) => Some(Who::Agent(i)),
            Author::Journalist(i) => Some(Who::Journalist(i)),
            Author::Club(_) | Author::Fan(_) => None,
        }
    }

    pub fn of(who: Who) -> Author {
        match who {
            Who::User => Author::User,
            Who::Player(i) | Who::Guardian(i) => Author::Player(i),
            Who::Staff(i) => Author::Staff(i),
            Who::Owner(i) => Author::Owner(i),
            Who::Agent(i) => Author::Agent(i),
            Who::Journalist(i) | Who::Referee(i) => Author::Journalist(i),
        }
    }

    pub fn key(self) -> String {
        match self {
            Author::Club(i) => format!("club:{i}"),
            Author::Fan(i) => format!("fan:{i}"),
            other => other.who().map(|w| w.key()).unwrap_or_default(),
        }
    }
}

/// What a post is about.
#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, PartialOrd, Ord, Hash)]
#[serde(rename_all = "snake_case")]
pub enum PostKind {
    Status,
    NightOut,
    Social,
    Charity,
    Training,
    Family,
    Hobby,
    Media,
    Injury,
    Goal,
    GreatGame,
    BadGame,
    Dropped,
    /// A cryptic post: something on his mind.
    Cryptic,
    Baby,
    Signing,
    Farewell,
    Result,
    Matchday,
    Rumour,
    Story,
    MindGames,
    Gloat,
    FanTalk,
    Rant,
    Leak,
    Sleuth,
    Praise,
    ReplyCritics,
    Thanks,
    Tease,
}

impl PostKind {
    pub fn label(self) -> &'static str {
        use PostKind::*;
        match self {
            Status => "Status",
            NightOut => "Night out",
            Social => "With friends",
            Charity => "Charity",
            Training => "Training",
            Family => "Family",
            Hobby => "Free time",
            Media => "Media",
            Injury => "Injury update",
            Goal => "Goal",
            GreatGame => "Match",
            BadGame => "Match",
            Dropped => "Cryptic",
            Cryptic => "Cryptic",
            Baby => "Family news",
            Signing => "Signing",
            Farewell => "Farewell",
            Result => "Full time",
            Matchday => "Matchday",
            Rumour => "Rumour",
            Story => "Story",
            MindGames => "Mind games",
            Gloat => "Mind games",
            FanTalk => "Fans",
            Rant => "Rant",
            Leak => "Exclusive",
            Sleuth => "Fans noticed",
            Praise => "Praise",
            ReplyCritics => "Reply",
            Thanks => "Thanks",
            Tease => "Teaser",
        }
    }
}

/// How a post or comment sounds; drives fan reactions and what your replies do.
#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Default)]
#[serde(rename_all = "snake_case")]
pub enum Tone {
    #[default]
    Neutral,
    Happy,
    Proud,
    Sad,
    Angry,
    Cryptic,
    Funny,
    /// Critical of someone.
    Critical,
}

/// The words of a post: from a template, waiting for the AI, or by the AI.
#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Default)]
#[serde(rename_all = "snake_case")]
pub enum Words {
    #[default]
    Template,
    Wanted,
    Ai,
}

/// The state of a post's photo.
#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Default)]
#[serde(rename_all = "snake_case")]
pub enum PhotoState {
    /// Not drawn: shown as a placeholder the player can click to draw.
    #[default]
    Idle,
    /// Waiting for the automatic picture queue.
    Queued,
    Ready,
    Failed,
}

/// A picture on a post.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Photo {
    /// Whose likeness (a person) or which club's ground.
    pub of: Author,
    /// The image studio preset ("celebration", "pose", "stadium_inside").
    pub preset: String,
    /// What is in the picture, added to the studio's prompt.
    pub scene: String,
    #[serde(default)]
    pub state: PhotoState,
    /// File name under the Kickfeed picture folder, once drawn.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub file: Option<String>,
    /// Other people in the photo (their profile pictures are face references).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub with: Vec<Author>,
    /// The scene was written by the AI from what happened.
    #[serde(default)]
    pub ai_scene: bool,
}

fn is_zero(n: &u32) -> bool {
    *n == 0
}

/// A comment under a post.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Comment {
    pub id: u32,
    pub by: Author,
    pub text: String,
    pub d: Date,
    pub minute: u16,
    #[serde(default)]
    pub tone: Tone,
    #[serde(default)]
    pub likes: u32,
    #[serde(default)]
    pub user_liked: bool,
    /// Your comments: the likes they will reach over the next day or two.
    #[serde(default, skip_serializing_if = "is_zero")]
    pub like_target: u32,
    /// People (not fans) who liked the comment.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub liked_by: Vec<Author>,
    /// The comment it answers.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reply_to: Option<u32>,
    #[serde(default)]
    pub words: Words,
}

/// A post.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Post {
    pub id: u32,
    pub d: Date,
    /// Minutes after midnight; posts later than now are not shown yet.
    pub minute: u16,
    pub by: Author,
    pub kind: PostKind,
    #[serde(default)]
    pub tone: Tone,
    pub text: String,
    /// What happened, for the AI to word it (never shown).
    #[serde(default)]
    pub topic: String,
    /// People and clubs tagged.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub tags: Vec<Author>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub photo: Option<Photo>,
    /// Likes from fans and the public.
    #[serde(default)]
    pub fan_likes: u32,
    /// Named people who liked it (the human player included).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub likes: Vec<Author>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub comments: Vec<Comment>,
    /// 1 (filler) to 10 (a big moment).
    pub importance: u8,
    /// The hidden state it hints at, if any (never shown directly).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub hint: Option<crate::pds::Kind>,
    /// The player asked the staff what it means.
    #[serde(default)]
    pub asked: bool,
    #[serde(default)]
    pub words: Words,
    /// Deleted on this day (fans may have screenshots).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub deleted: Option<Date>,
    /// The club account's post waits for the player's approval.
    #[serde(default)]
    pub draft: bool,
    /// The fixture it is about, if any.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub fixture: Option<u32>,
    /// Already counted for "you ignored my big moment".
    #[serde(default)]
    pub settled: bool,
    /// People have already answered each other under it (an AI thread).
    #[serde(default)]
    pub threaded: bool,
    /// Post ID being quoted (Quote-Post).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub quote_of: Option<u32>,
    /// Optional interactive fan poll attached to this post.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub poll: Option<Poll>,
    /// Optional data URL for an image uploaded or picked from Image Studio.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub custom_image: Option<String>,
    /// Manager action taken on a player's risky post ("warned", "fined", "deleted").
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub managed_action: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct PollOption {
    pub label: String,
    pub votes: u32,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Poll {
    pub question: String,
    pub options: Vec<PollOption>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub user_vote: Option<usize>,
}

impl Post {
    pub fn liked_by_user(&self) -> bool {
        self.likes.contains(&Author::User)
    }
}

/// What kind of fan an account is.
#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum FanKind {
    /// Loud, loyal, sings in the stands.
    Ultra,
    /// Always sees the bright side.
    Optimist,
    /// Always sees the worst.
    Doomer,
    /// Numbers and charts.
    Stats,
    /// Jokes and memes.
    Banter,
    /// Been going for forty years.
    Veteran,
}

/// A fan account with recurring personal stance and memory hooks.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Fan {
    pub id: u32,
    pub club: Id,
    pub name: String,
    pub handle: String,
    pub kind: FanKind,
    pub followers: u32,
    /// Personal view of the manager, -50 to +50.
    #[serde(default)]
    pub stance: i8,
    /// A player this fan particularly backs or watches.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub favourite_player: Option<Id>,
    /// A specific sore point this fan still brings up.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub grudge: Option<String>,
}

/// A notification for the human player.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Note {
    pub d: Date,
    pub minute: u16,
    pub post: u32,
    pub text: String,
    #[serde(default)]
    pub read: bool,
}

/// How pictures are made.
#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Default)]
#[serde(rename_all = "snake_case")]
pub enum Pictures {
    Off,
    /// Only when the player clicks a photo.
    #[default]
    Click,
    /// Big moments automatically, up to the daily cap; the rest on click.
    Auto,
}

/// The player's Kickfeed settings.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Settings {
    /// Kickfeed off: nobody posts.
    #[serde(default)]
    pub off: bool,
    /// Important posts are worded by the AI when Continue moves the day on.
    #[serde(default = "yes")]
    pub ai_words: bool,
    #[serde(default)]
    pub pictures: Pictures,
    /// Automatic pictures a day (None: by AI intensity).
    #[serde(default)]
    pub picture_cap: Option<u8>,
    /// Posts from other clubs' people in the feed.
    #[serde(default = "yes")]
    pub other_clubs: bool,
}

fn yes() -> bool {
    true
}

impl Default for Settings {
    fn default() -> Self {
        Settings { off: false, ai_words: true, pictures: Pictures::Click, picture_cap: None, other_clubs: true }
    }
}

/// A public promise or a teased signing, checked later.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Pledge {
    pub post: u32,
    pub d: Date,
    /// "tease" or "win".
    pub kind: String,
    /// For a promised win: the next match.
    #[serde(default)]
    pub fixture: Option<u32>,
}

/// Kickfeed state saved with the career.
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
pub struct Kickfeed {
    #[serde(default)]
    pub posts: Vec<Post>,
    #[serde(default)]
    pub next_id: u32,
    #[serde(default)]
    pub fans: Vec<Fan>,
    #[serde(default)]
    pub notes: Vec<Note>,
    #[serde(default)]
    pub settings: Settings,
    /// Fan mood at the career's club, -100 to 100.
    #[serde(default)]
    pub fan_mood: i8,
    /// The human player's followers.
    #[serde(default)]
    pub followers: u32,
    /// Pictures drawn automatically and AI words used today.
    #[serde(default)]
    pub pictures_today: (Option<Date>, u8),
    #[serde(default)]
    pub words_today: (Option<Date>, u8),
    /// Who stopped following whom (after a feud), by author key.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub unfollowed: BTreeMap<String, Vec<String>>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub pledges: Vec<Pledge>,
    /// The last day thanks to the fans counted.
    #[serde(default)]
    pub thanked: Option<Date>,
    /// NPC threads written by the AI today.
    #[serde(default)]
    pub threads_today: (Option<Date>, u8),
    /// What AI verdicts moved today, by "who:change" (see [`led`]'s day caps).
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub ai_moved: BTreeMap<String, f64>,
    #[serde(default)]
    pub ai_day: Option<Date>,
    /// People and clubs outside your club you follow (their posts show up).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub following: Vec<Author>,
    /// Other clubs' big results already posted (fixture ids).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub big_done: Vec<u32>,
}

impl Kickfeed {
    pub fn post(&self, id: u32) -> Option<&Post> {
        self.posts.iter().find(|p| p.id == id)
    }

    pub fn post_mut(&mut self, id: u32) -> Option<&mut Post> {
        self.posts.iter_mut().find(|p| p.id == id)
    }

    /// Comment ids are unique across the whole feed.
    fn next(&mut self) -> u32 {
        self.next_id += 1;
        self.next_id
    }

    pub fn unread(&self) -> usize {
        self.notes.iter().filter(|n| !n.read).count()
    }
}

// ------------------------------------------------------------ helpers

pub(crate) fn f(v: u8) -> f64 {
    f64::from(v) / 100.0
}

/// The display name of an author.
pub fn name(world: &World, career: &Career, a: Author) -> String {
    match a {
        Author::Club(c) => world.club(c).map(|c| c.name.clone()).unwrap_or_else(|| "A club".into()),
        Author::Fan(i) => career.kickfeed.fans.iter().find(|f| f.id == i).map(|f| f.name.clone()).unwrap_or_else(|| "A fan".into()),
        Author::User => career.profile.name().unwrap_or_else(|| "You".into()),
        other => crate::talk::name(world, career, other.who().unwrap_or(Who::User)),
    }
}

fn slug(s: &str) -> String {
    s.chars().filter(|c| c.is_ascii_alphanumeric()).collect()
}

/// "@JWinterbottom9", "@CamdenUtd", "@RedArmyRob".
pub fn handle(world: &World, career: &Career, a: Author) -> String {
    match a {
        Author::Club(c) => {
            let club = world.club(c);
            let short = club.map(|c| if c.short_name.len() <= 14 { c.short_name.clone() } else { c.code.clone() }).unwrap_or_default();
            format!("@{}", slug(&short))
        }
        Author::Fan(i) => career.kickfeed.fans.iter().find(|f| f.id == i).map(|f| f.handle.clone()).unwrap_or_else(|| "@fan".into()),
        Author::Player(id) => {
            let Some(p) = world.player(id) else { return "@player".into() };
            let n = (hash_str(&format!("h{id}")) % 40) as u32;
            match n % 4 {
                0 => format!("@{}{}", slug(&p.person.first_name), slug(&p.person.last_name)),
                1 => format!("@{}{}{}", slug(&p.person.first_name[..1.min(p.person.first_name.len())]), slug(&p.person.last_name), n % 30 + 1),
                2 => format!("@{}_official", slug(&p.person.last_name).to_lowercase()),
                _ => format!("@{}{}", slug(&p.person.last_name), slug(&p.person.first_name[..1.min(p.person.first_name.len())])),
            }
        }
        Author::Journalist(id) => world
            .journalists
            .iter()
            .find(|j| j.id == id)
            .map(|j| format!("@{}{}", slug(&j.person.first_name[..1.min(j.person.first_name.len())]), slug(&j.person.last_name)))
            .unwrap_or_else(|| "@reporter".into()),
        Author::User => career.profile.name().map(|n| format!("@{}", slug(&n))).unwrap_or_else(|| "@you".into()),
        other => {
            let n = name(world, career, other);
            format!("@{}", slug(&n))
        }
    }
}

/// The club an author belongs to.
pub fn club_of(world: &World, career: &Career, a: Author) -> Option<Id> {
    match a {
        Author::Club(c) => Some(c),
        Author::Fan(i) => career.kickfeed.fans.iter().find(|f| f.id == i).map(|f| f.club),
        other => other.who().and_then(|w| crate::talk::club_of(world, career, w)),
    }
}

/// How many follow an account.
pub fn followers(world: &World, career: &Career, a: Author) -> u32 {
    use tune::followers as fl;
    let rep = |c: Option<Id>| c.and_then(|c| world.club(c)).map(|c| 0.3 + f64::from(c.reputation) / 70.0).unwrap_or(0.6);
    let n = match a {
        Author::Player(id) => {
            let Some(p) = world.player(id) else { return 0 };
            let ab = f64::from(p.ability);
            (fl::PLAYER_BASE() + ab * ab * fl::PLAYER_PER_ABILITY2()) * rep(p.club_id) * (0.6 + f(p.hidden.personality.extroversion))
        }
        Author::Club(c) => world.club(c).map(|c| f64::from(c.fan_base) * fl::CLUB_PER_FAN()).unwrap_or(1000.0),
        Author::Fan(i) => return career.kickfeed.fans.iter().find(|f| f.id == i).map(|f| f.followers).unwrap_or(200),
        Author::Journalist(id) => {
            let reach = world.journalists.iter().find(|j| j.id == id).map(|j| f64::from(j.credibility) + f64::from(j.contacts)).unwrap_or(80.0);
            reach * 700.0
        }
        Author::User => return career.kickfeed.followers.max(500),
        Author::Staff(id) => {
            let s = world.staff.iter().find(|s| s.id == id);
            s.map(|s| 400.0 + f64::from(s.reputation) * f64::from(s.reputation) * 6.0 * rep(s.club_id)).unwrap_or(300.0)
        }
        Author::Owner(_) | Author::Agent(_) => 4_000.0,
    };
    n.max(50.0) as u32
}

/// The human player's followers when the career starts.
pub fn starting_followers(world: &World, career: &Career) -> u32 {
    let rep = world.club(career.club_id).map(|c| f64::from(c.reputation)).unwrap_or(40.0);
    (rep * tune::followers::USER_PER_REP()) as u32 + 300
}

// ------------------------------------------------------------ fans

const FIRST: &[&str] = &["Rob", "Dave", "Jen", "Mo", "Kel", "Gaz", "Becky", "Tom", "Priya", "Lee", "Sam", "Nat", "Jas", "Andy", "Carl", "Sue"];
const FAN_WORDS: &[(&str, FanKind, &str)] = &[
    ("Til I Die", FanKind::Ultra, "TilIDie"),
    ("Ultras", FanKind::Ultra, "Ultras"),
    ("Away Days", FanKind::Ultra, "AwayDays"),
    ("Glass Half Full", FanKind::Optimist, "HalfFull"),
    ("Believe", FanKind::Optimist, "Believe"),
    ("Doom Corner", FanKind::Doomer, "Doom"),
    ("Same Old", FanKind::Doomer, "SameOld"),
    ("Numbers", FanKind::Stats, "Stats"),
    ("xG Watch", FanKind::Stats, "xG"),
    ("Banter Bus", FanKind::Banter, "Banter"),
    ("Memes", FanKind::Banter, "Memes"),
    ("Since 82", FanKind::Veteran, "Since82"),
    ("Old Terrace", FanKind::Veteran, "OldTerrace"),
];

/// The fan accounts of a club, made the first time they are needed.
pub fn fans_of(world: &World, career: &mut Career, club: Id) -> Vec<u32> {
    let have: Vec<u32> = career.kickfeed.fans.iter().filter(|f| f.club == club).map(|f| f.id).collect();
    if !have.is_empty() {
        return have;
    }
    let Some(c) = world.club(club) else { return vec![] };
    let n = if club == career.club_id { 8 } else { 3 };
    let short = slug(if c.short_name.len() <= 12 { &c.short_name } else { &c.code });
    let nick = slug(&c.nickname);
    let base = career.kickfeed.fans.iter().map(|f| f.id).max().unwrap_or(0);
    let mut out = Vec::new();
    for i in 0..n {
        let h = hash_str(&format!("{}-fan-{club}-{i}", career.seed));
        let (words, kind, tag) = FAN_WORDS[(h as usize + i * 5) % FAN_WORDS.len()];
        let first = FIRST[(h / 7) as usize % FIRST.len()];
        let id = base + 1 + i as u32;
        let (name, handle) = match i % 3 {
            0 => (format!("{} {words}", c.short_name), format!("@{short}{tag}")),
            1 => (
                format!("{first} ({})", if nick.is_empty() { &c.short_name } else { &c.nickname }),
                format!("@{first}{}{}", if nick.is_empty() { &short } else { &nick }, h % 90 + 10),
            ),
            _ => (
                format!("{} {words}", if c.nickname.is_empty() { &c.short_name } else { &c.nickname }),
                format!("@{}{tag}", if nick.is_empty() { &short } else { &nick }),
            ),
        };
        let followers = 300 + (h % 9000) as u32 + if matches!(kind, FanKind::Ultra | FanKind::Stats) { 6000 } else { 0 };
        career.kickfeed.fans.push(Fan {
            id,
            club,
            name,
            handle,
            kind,
            followers,
            stance: match kind {
                FanKind::Optimist => 6,
                FanKind::Doomer => -6,
                _ => 0,
            },
            favourite_player: None,
            grudge: None,
        });
        out.push(id);
    }
    out
}

/// The fan accounts a club already has (none are made here).
pub fn fans_of_now(career: &Career, club: Id) -> Vec<u32> {
    career.kickfeed.fans.iter().filter(|f| f.club == club).map(|f| f.id).collect()
}

// ------------------------------------------------------------ posting

/// A new post, ready for [`publish`].
pub(crate) struct Draft {
    pub by: Author,
    pub kind: PostKind,
    pub tone: Tone,
    pub text: String,
    pub topic: String,
    pub importance: u8,
    pub minute: u16,
    pub d: Option<Date>,
    pub tags: Vec<Author>,
    pub photo: Option<Photo>,
    pub hint: Option<crate::pds::Kind>,
    pub fixture: Option<u32>,
    pub draft: bool,
}

impl Draft {
    pub fn new(by: Author, kind: PostKind, tone: Tone, text: impl Into<String>, importance: u8) -> Draft {
        Draft {
            by,
            kind,
            tone,
            text: text.into(),
            topic: String::new(),
            importance,
            minute: 20 * 60,
            d: None,
            tags: vec![],
            photo: None,
            hint: None,
            fixture: None,
            draft: false,
        }
    }
    pub fn topic(mut self, t: impl Into<String>) -> Draft {
        self.topic = t.into();
        self
    }
    pub fn at(mut self, minute: u16) -> Draft {
        self.minute = minute.min(23 * 60 + 59);
        self
    }
    pub fn on(mut self, d: Date) -> Draft {
        self.d = Some(d);
        self
    }
    pub fn tag(mut self, a: Author) -> Draft {
        if !self.tags.contains(&a) {
            self.tags.push(a);
        }
        self
    }
    pub fn photo(mut self, of: Author, preset: &str, scene: impl Into<String>) -> Draft {
        self.photo = Some(Photo { of, preset: preset.into(), scene: scene.into(), state: PhotoState::Idle, file: None, with: vec![], ai_scene: false });
        self
    }
    pub fn hint(mut self, k: crate::pds::Kind) -> Draft {
        self.hint = Some(k);
        self
    }
    pub fn fixture(mut self, id: u32) -> Draft {
        self.fixture = Some(id);
        self
    }
    pub fn draft(mut self) -> Draft {
        self.draft = true;
        self
    }
}

/// Today's automatic picture cap.
pub fn picture_cap(career: &Career, intensity: u8) -> u8 {
    career.kickfeed.settings.picture_cap.unwrap_or(tune::PICTURES_A_DAY()[usize::from(intensity.min(2))])
}

/// AI words left today.
pub fn words_cap(intensity: u8) -> u8 {
    tune::WORDS_A_DAY()[usize::from(intensity.min(2))]
}

/// Puts a post on the feed, with its first wave of reactions. Returns its id.
pub(crate) fn publish(world: &World, career: &mut Career, d: Draft) -> u32 {
    let id = career.kickfeed.next();
    let date = d.d.unwrap_or(career.date);
    let words =
        if d.importance >= tune::AI_WORDS_FROM() && career.kickfeed.settings.ai_words && d.by != Author::User { Words::Wanted } else { Words::Template };
    let mut photo = d.photo;
    if let Some(ph) = photo.as_mut() {
        if career.kickfeed.settings.pictures == Pictures::Auto && d.importance >= tune::AUTO_PICTURE_FROM() {
            ph.state = PhotoState::Queued;
        }
        if career.kickfeed.settings.pictures == Pictures::Off {
            ph.state = PhotoState::Idle;
        }
    }
    let auto_poll = if d.kind == PostKind::Result && d.by == Author::Club(career.club_id) {
        d.fixture.and_then(|fid| career.season.fixtures.iter().find(|f| f.id == fid)).and_then(|f| {
            let r = f.result.as_ref()?;
            let mut candidates: Vec<(String, u32)> = Vec::new();
            let mut scored_ids: Vec<Id> = r
                .goals
                .iter()
                .filter(|g| !g.own_goal && world.player(g.player).is_some_and(|p| p.club_id == Some(career.club_id)))
                .map(|g| g.player)
                .collect();
            scored_ids.sort();
            scored_ids.dedup();
            for pid in scored_ids.into_iter().take(2) {
                if let Some(p) = world.player(pid) {
                    candidates.push((p.person.full_name(), 120 + (pid % 90)));
                }
            }
            for p in world.squad(career.club_id).filter(|p| p.squad == crate::model::SquadRole::Senior).take(6) {
                if candidates.len() >= 3 {
                    break;
                }
                let n = p.person.full_name();
                if !candidates.iter().any(|(x, _)| x == &n) {
                    candidates.push((n, 45 + (p.id % 65)));
                }
            }
            if candidates.len() >= 2 {
                candidates.push(("The whole team".into(), 55 + (f.id % 50)));
                Some(Poll {
                    question: "Who was your Man of the Match?".into(),
                    options: candidates.into_iter().map(|(label, votes)| PollOption { label, votes }).collect(),
                    user_vote: None,
                })
            } else {
                None
            }
        })
    } else if d.kind == PostKind::FanTalk && id % 3 == 0 {
        Some(Poll {
            question: "Do you back the manager's approach right now?".into(),
            options: vec![
                PollOption { label: "100% behind the boss".into(), votes: (80 + i32::from(career.kickfeed.fan_mood).max(0) as u32 * 3) },
                PollOption { label: "Need to see more".into(), votes: 65 + (id % 35) },
                PollOption { label: "Time for a change".into(), votes: (25 + (-i32::from(career.kickfeed.fan_mood)).max(0) as u32 * 3) },
            ],
            user_vote: None,
        })
    } else {
        None
    };
    let post = Post {
        id,
        d: date,
        minute: d.minute,
        by: d.by,
        kind: d.kind,
        tone: d.tone,
        text: d.text,
        topic: d.topic,
        tags: d.tags,
        photo,
        fan_likes: 0,
        likes: vec![],
        comments: vec![],
        importance: d.importance.clamp(1, 10),
        hint: d.hint,
        asked: false,
        words,
        deleted: None,
        draft: d.draft,
        fixture: d.fixture,
        settled: false,
        threaded: false,
        quote_of: None,
        poll: auto_poll,
        custom_image: None,
        managed_action: None,
    };
    career.kickfeed.posts.push(post);
    if !d.draft {
        react::first_wave(world, career, id);
    }
    // Tagged: the player hears about it.
    let tagged_user = career.kickfeed.post(id).is_some_and(|p| p.tags.contains(&Author::User) && p.by != Author::User);
    if tagged_user {
        let by = name(world, career, d.by);
        note(career, id, format!("{by} mentioned you in a post"));
    }
    trim(career);
    id
}

pub(crate) fn note(career: &mut Career, post: u32, text: String) {
    let minute = crate::career::agenda::minute(career);
    let d = career.date;
    career.kickfeed.notes.push(Note { d, minute, post, text, read: false });
    let n = career.kickfeed.notes.len();
    if n > tune::KEEP_NOTES {
        career.kickfeed.notes.drain(0..n - tune::KEEP_NOTES);
    }
}

fn trim(career: &mut Career) {
    let posts = &mut career.kickfeed.posts;
    if posts.len() <= tune::KEEP_POSTS {
        return;
    }
    let over = posts.len() - tune::KEEP_POSTS;
    // Drop the oldest filler first; keep the human player's own posts.
    let mut drop: Vec<u32> = posts.iter().filter(|p| p.by != Author::User && p.importance < 7).take(over).map(|p| p.id).collect();
    if drop.len() < over {
        let more: Vec<u32> = posts.iter().filter(|p| p.by != Author::User && !drop.contains(&p.id)).take(over - drop.len()).map(|p| p.id).collect();
        drop.extend(more);
    }
    // Not deleted: they go to the archive (see `career::archive`).
    let (gone, kept): (Vec<Post>, Vec<Post>) = std::mem::take(posts).into_iter().partition(|p| drop.contains(&p.id));
    *posts = kept;
    super::archive::keep_posts(career, gone);
}

/// When the career moves to another club: the feed starts fresh at the new
/// club's terrace baseline rather than wiping its standing to zero.
pub fn reset_club(career: &mut Career) {
    let base = i32::from(super::supporters::credit_in_the_bank(career, career.club_id)) / 2;
    career.kickfeed.fan_mood = base.clamp(-100, 100) as i8;
    career.kickfeed.pledges.clear();
}

/// Runs at the end of every day, after the PDS: today's posts and reactions.
pub fn daily(world: &World, career: &mut Career) {
    if career.kickfeed.settings.off || !career.seat.at_club() || career.sacked {
        return;
    }
    if career.kickfeed.followers == 0 {
        career.kickfeed.followers = starting_followers(world, career);
    }
    make::daily(world, career);
    react::daily(world, career);
}

/// After one of the career club's matches (and, lightly, the rest).
pub fn after_match(world: &World, career: &mut Career, fixture: &super::Fixture, outcome: &crate::matchsim::MatchOutcome) {
    if career.kickfeed.settings.off || !career.seat.at_club() || career.sacked || super::speed::quiet(career) {
        return;
    }
    make::after_match(world, career, fixture, outcome);
}
