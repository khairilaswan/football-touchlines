//! The pinned assistant: a personal aide who runs errands in the game's
//! interface. It opens screens, saves, sums up the news and the inbox, keeps
//! the diary and puts calls through. It does not make football decisions:
//! tactics, team selection, training, transfers, contracts, scouting and
//! medical calls belong to someone at the club, and the assistant says who
//! and offers to put you in touch.
//!
//! With AI off, these rules read every request. With a language model on,
//! every message goes to the model first (see [`chat_prompt`]), so the player
//! can chat casually. The model sees only what the club knows
//! ([`club_knowledge`]), and anything it asks the game to do is one plain
//! command that goes through the same rules, so it cannot do more than they
//! allow, and football decisions are always handed back.

#[path = "assistant_do.rs"]
pub mod doing;
#[path = "assistant_early.rs"]
mod early;
#[path = "assistant_euro.rs"]
mod euro_talk;
#[path = "assistant_fit.rs"]
pub mod fit;
#[path = "assistant_nov22.rs"]
mod nov22;
#[path = "assistant_nov22b.rs"]
mod nov22b;
#[path = "assistant_tactics.rs"]
mod tactics_talk;
use serde::{Deserialize, Serialize};

use super::{agenda, schedule, view, Career};
use crate::date::Date;
use crate::model::{Id, StaffRole, World};
use crate::talk::chat::Kind;
use crate::talk::prompt::estimate;
use crate::talk::{self, Who};

/// Something the interface does for the assistant.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Action {
    /// Go to a career screen, by its menu key ("tactics", "news"...).
    Open {
        screen: String,
    },
    /// The options dialog (themes and layouts).
    Options,
    Save,
    /// The Continue button.
    Continue,
    /// Open a conversation that the talking world supports today.
    Talk {
        talk: Kind,
    },
    /// Get in touch with someone the game has no conversation for yet. The
    /// interface decides how (the people screen, a future chat or meeting).
    Contact {
        who: Who,
        name: String,
    },
    Player {
        id: Id,
    },
    Club {
        id: Id,
    },
    /// Send this text to the assistant, as if typed.
    Ask {
        text: String,
    },
    /// The player said yes: the game does the job (see [`doing::perform`]).
    Do {
        job: doing::Job,
    },
    /// The player said no to a job.
    Dismiss,
}

#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct Button {
    pub label: String,
    pub action: Action,
}

#[derive(Debug, Clone, Copy, Serialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum Intent {
    Help,
    Open,
    Save,
    Continue,
    News,
    Inbox,
    Agenda,
    Remind,
    Contact,
    Lookup,
    Status,
    /// Where the player is, getting about, and travel plans.
    Travel,
    /// Conversation with AI on.
    Chat,
    /// A job waiting for the player's yes (or a question about one).
    Confirm,
    Refused,
    Unknown,
}

/// Who to ask instead, when the assistant declines.
#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct Redirect {
    /// "tactics", "team selection"...
    pub topic: String,
    /// The person in charge, or None when it is the player's own call.
    pub who: Option<Who>,
    pub name: String,
    pub role: String,
}

#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct Reply {
    pub intent: Intent,
    pub text: String,
    /// Done straight away, in order.
    pub run: Vec<Action>,
    /// Offered as buttons under the reply.
    pub buttons: Vec<Button>,
    pub redirect: Option<Redirect>,
    /// The career changed (a reminder was added), so screens should reload.
    pub changed: bool,
}

impl Reply {
    fn new(intent: Intent, text: impl Into<String>) -> Reply {
        Reply { intent, text: text.into(), run: vec![], buttons: vec![], redirect: None, changed: false }
    }

    fn button(mut self, label: impl Into<String>, action: Action) -> Reply {
        self.buttons.push(Button { label: label.into(), action });
        self
    }

    fn run(mut self, action: Action) -> Reply {
        self.run.push(action);
        self
    }
}

// ------------------------------------------------------------------ words

/// The request in lower case, with punctuation as spaces and single spaces,
/// padded with a space at each end so `has(" word ")` matches whole words.
fn normal(text: &str) -> String {
    let mut out = String::from(" ");
    for ch in text.chars() {
        let c = ch.to_lowercase().next().unwrap_or(ch);
        if c.is_alphanumeric() || c == '\'' || c == '-' {
            out.push(if c == '\'' || c == '\u{2019}' { '\'' } else { c });
        } else if !out.ends_with(' ') {
            out.push(' ');
        }
    }
    if !out.ends_with(' ') {
        out.push(' ');
    }
    out
}

fn has(t: &str, words: &[&str]) -> bool {
    words.iter().any(|w| t.contains(w))
}

const OPEN: &[&str] =
    &[" open ", " show ", " go to ", " take me ", " bring up ", " switch to ", " navigate ", " jump to ", " head to ", " display ", " pull up "];

/// One screen the player can open: its menu key, the label on the menu and
/// the tooltip that says what it is for. The interface sends the whole menu
/// with every request, so a screen added to the menu (or a page the core
/// describes itself) is known to the assistant without any change here.
#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
pub struct Screen {
    pub key: String,
    #[serde(default)]
    pub label: String,
    #[serde(default)]
    pub tip: String,
    /// Where it sits on the menu, as the player reads it ("Squad", "Squad > More").
    #[serde(default)]
    pub group: String,
}

impl From<&str> for Screen {
    fn from(key: &str) -> Screen {
        Screen { key: key.to_string(), label: String::new(), tip: String::new(), group: String::new() }
    }
}

impl From<String> for Screen {
    fn from(key: String) -> Screen {
        Screen::from(key.as_str())
    }
}

/// A screen arrives as a bare key (older callers) or as a menu entry.
impl<'de> Deserialize<'de> for Screen {
    fn deserialize<D: serde::Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        #[derive(Deserialize)]
        struct Full {
            key: String,
            #[serde(default)]
            label: String,
            #[serde(default)]
            tip: String,
            #[serde(default)]
            group: String,
        }
        #[derive(Deserialize)]
        #[serde(untagged)]
        enum Raw {
            Key(String),
            Full(Full),
        }
        Ok(match Raw::deserialize(d)? {
            Raw::Key(k) => Screen::from(k),
            Raw::Full(f) => Screen { key: f.key, label: f.label, tip: f.tip, group: f.group },
        })
    }
}

/// The menu as the assistant uses it: every screen with a label, filling in
/// what the caller left out from the built-in names and the core's own
/// pages ([`super::extra::pages`]).
pub fn registry(world: &World, career: &Career, screens: &[Screen]) -> Vec<Screen> {
    let pages = super::extra::pages(world, career);
    screens
        .iter()
        .map(|s| {
            let mut s = s.clone();
            if let Some(p) = s.key.strip_prefix("page:").and_then(|k| pages.iter().find(|p| p.key == k)) {
                if s.label.is_empty() {
                    s.label = p.label.to_string();
                }
                if s.tip.is_empty() {
                    s.tip = p.tip.to_string();
                }
            }
            if s.label.is_empty() {
                s.label = builtin_label(&s.key).unwrap_or(&s.key).to_string();
            }
            s
        })
        .collect()
}

fn can_open(screens: &[Screen], key: &str) -> bool {
    key == "options" || screens.iter().any(|s| s.key == key)
}

/// How the newer things work, for "where is" and "how do I" questions.
const NEW_HOW_TOS: &str = "HOW THINGS WORK: \
the bar at the top shows the next match (friendly, league or cup and round, the opponent, home or away, and how many days away) and clicking it opens the preview; \
any score anywhere opens that match's details and any person's or club's name opens their profile (hover for a quick card). \
Downloads (AI models, image and voice packs) show progress in a card in the bottom-left corner and on the taskbar, even when the game is in the background. \
Leaving a press conference or meeting before it ends asks first: walking out annoys the reporters still waiting and makes the news. \
THE MENU: eight groups (Home, Squad, Tactics, Matches, Analytics, Transfers, Club, World). In the Simple menu (the default) one group is open at a time and \
its rarer screens sit under More; the Full menu lists every screen (switch at the foot of the menu or in Options > Look and feel). \
Ctrl+K (or Go to at the top of the menu) finds any screen by typing part of its name and hands anything else to you; the pin beside a menu row (or in Go to) \
keeps a screen at the top of the menu. Ctrl+J opens you, the assistant. \
Saved matches (Matches menu): on the full-time screen, Save full match keeps the whole match (2D recording, events, offsides, stats, ratings); Matches > Saved matches lists them to watch again, rename or delete. \
Offsides: in a live match a big chance flagged offside is replayed with the offside line drawn (where the second-last defender was when the ball was played) and the player ringed; \
every offside line in the commentary, and in the Offsides list when watching a match, has a ▶ button to see it again with the line. \
Transfers > Find players and Recruitment > Player search share one finder with every filter (position, age, nationality, league, club, value, wage, contract, attributes and more), \
sorting, and pages of 200 players with Previous and Next. Recruitment > Reports can be filtered (name, club, position, verdict, scout, nationality, age, potential, contract, value, unread, free agents) \
and sorted by clicking a column heading. \
Kickfeed: the Follow button on anyone's profile follows players, staff and clubs outside your club; the Following tab shows their posts, and suggestions list big names in your league and the world. \
The feed also posts big results from your league and other leagues. Your comments collect likes over a day or two (hover to see who liked them). \
Pictures drawn for Kickfeed are kept in each pictured person's Image Studio gallery, and a note under a photo says when it was drawn from words rather than from the profile picture \
(that needs a picture setup that can edit pictures: Options > AI, under pictures). \
CHARTS ON THE SCREENS: a player's profile has a Charts tab (attribute shape against a typical player in his position, form line of his last ten ratings, heat map from your recent matches, value trend); \
match details (click any score) has a Charts tab (your own matches: momentum wave, xG race, shot map and both pass networks; other matches: goals race and balance of play); \
Squad has a Charts tab (happiness and hierarchy map: influence against happiness, and a contract timeline) and the Contracts tab shows the timeline too; \
Club (and the Finances page) shows the income and spending flow and the wage budget bar; Tables and stats has a Charts tab (every club's position after each round, and the points gap to the top, promotion, play-offs and relegation); \
Transfers > Find players has a Value chart button (value against ability for the search, to spot bargains). Deeper analysis is in the Analytics menu. \
Animations: menus, popups and dialogs slide in, numbers such as the balance count up, buttons press, tab changes slide and fade, bars fill in, \
a goal makes the score jump and the pitch glow, and the final whistle flashes FULL TIME before the report; \
Options > Look and feel > Animations has On, Reduce motion (no movement, for slower PCs or motion sickness) and Follow this computer (the default).";

/// Extra words for screens, beyond their menu labels. Screens that are not
/// listed here are still found by their label and key.
const SCREENS: &[(&str, &[&str])] = &[
    (
        "tables",
        &[
            " league table",
            " table",
            " standings",
            " top scorer",
            " stats",
            " statistics",
            " assists ",
            " position over time",
            " league position chart",
            " points gap",
        ],
    ),
    (
        "schedule",
        &[
            " planner",
            " day planner",
            " my schedule",
            " schedule",
            " schedule screen",
            " meetings",
            " routines",
            " routine",
            " your day",
            " where am i",
            " my location",
        ],
    ),
    ("calendar", &[" calendar", " diary", " agenda"]),
    (
        "stats",
        &[
            " stat finder",
            " stats finder",
            " insights",
            " notable stats",
            " trivia",
            " advanced stats",
            " advanced statistics",
            " advanced analytics",
            " query builder",
            " with and without",
            " without him",
            " match log",
            " goal timing",
            " first 15 minutes",
            " never conceded",
            " won every game",
        ],
    ),
    (
        "duties",
        &[
            " responsibilities",
            " duties",
            " delegate",
            " delegation",
            " hand over",
            " hand it over",
            " who does what",
            " opposition report",
            " promise tracker",
            " my promises",
            " promises",
            " squad plan",
            " three-year plan",
            " three year plan",
            " 3-year plan",
            " auto subs",
            " auto-subs",
            " automatic subs",
            " staff trust",
            " staff mistakes",
            " suggestions",
            " waiting for me",
            " buy-back",
            " buy back",
        ],
    ),
    (
        "staff",
        &[
            " staff",
            " backroom",
            " coaching team",
            " director of football",
            " technical director",
            " head of youth development",
            " loan manager",
            " chief scout",
            " recruitment analyst",
            " performance analyst",
            " set-piece coach",
            " set piece coach",
            " sports scientist",
            " sports science",
            " head physio",
        ],
    ),
    ("tactics", &[" tactic", " formation"]),
    ("academy", &[" youth academy", " academy", " youth team", " intake"]),
    ("training", &[" training"]),
    ("squad", &[" squad", " players ", " team sheet", " roster", " contract timeline", " hierarchy map", " happiness map"]),
    ("transfers", &[" transfer", " market", " value against ability", " value chart", " bargains"]),
    (
        "recruitment",
        &[
            " recruitment",
            " scouting",
            " scouts",
            " scout report",
            " shortlist",
            " data pack",
            " recruitment meeting",
            " recruitment focus",
            " partner club",
            " schools network",
            " contract radar",
            " transfer intel",
            " scouting budget",
            " scouting network",
        ],
    ),
    (
        "fixtures",
        &[
            " fixture",
            " results",
            " matches ",
            " whole league",
            " all the games",
            " every game",
            " other games",
            " match details",
            " match stats",
            " match preview",
        ],
    ),
    ("cups", &[" cup", " supereuro", " premieuro", " segundoeuro", " european competitions", " league phase", " association ranking"]),
    ("companies", &[" companies", " sponsor companies", " all sponsors", " every sponsor", " brands", " kit makers", " kit suppliers"]),
    (
        "saved",
        &[
            " saved match",
            " saved games",
            " my saved",
            " watch the match again",
            " watch it again",
            " rewatch",
            " replay the whole match",
            " keep the match",
            " save the match",
            " save this match",
        ],
    ),
    ("board", &[" board screen", " objectives", " job security", " board confidence", " ultimatum"]),
    ("club", &[" finance", " money", " budget", " sponsor", " club screen", " club page", " board ", " money flow", " income and spending"]),
    ("facilities", &[" facilities", " facility", " stadium upgrade", " pitch condition", " repairs"]),
    (
        "info",
        &[
            " club info",
            " club facts",
            " fact sheet",
            " about the club",
            " board members",
            " directors",
            " chief executive",
            " finance director",
            " commercial director",
            " vice chairman",
        ],
    ),
    ("contacts", &[" contacts", " contact list", " address book", " phone book"]),
    (
        "states",
        &[
            " player states",
            " performance dynamics",
            " pds",
            " form and states",
            " who is buzzing",
            " who is flying",
            " who is lifted",
            " standouts",
            " peak performances",
            " states log",
        ],
    ),
    (
        "devstudio",
        &[
            " developer studio",
            " dev studio",
            " developer",
            " tuning",
            " game numbers",
            " gameplay numbers",
            " variables",
            " presets",
            " test bench",
            " mods",
            " modding",
            " customise the game",
            " customize the game",
        ],
    ),
    ("dynamics", &[" dynamics", " dressing room", " happiness", " hierarchy", " cliques", " social groups", " promises"]),
    ("profile", &[" my profile", " my reputation", " my bio", " my trophies", " my contract"]),
    ("history", &[" history", " past seasons"]),
    ("news", &[" news", " headlines", " rumour"]),
    (
        "kickfeed",
        &[
            " kickfeed",
            " kick feed",
            " social media",
            " socials",
            " social network",
            " the feed",
            " fan mood",
            " what the fans are saying",
            " what fans say",
            " my followers",
            " my posts",
            " post an update",
            " club announcement",
            " trending",
        ],
    ),
    ("inbox", &[" inbox", " mail", " messages", " email"]),
    ("people", &[" who knows what", " relationships", " knowledge"]),
    ("editor", &[" editor", " database"]),
    ("job", &[" my job", " decisions"]),
    ("home", &[" home", " overview", " dashboard", " main screen"]),
    ("options", &[" options", " settings", " theme", " layout", " animations", " reduce motion"]),
    ("studio", &[" image studio", " picture studio", " photo studio", " ai pictures", " ai images", " portraits"]),
    (
        "page:speed",
        &[
            " game speed",
            " detail level",
            " match detail",
            " fast-forward",
            " fast forward",
            " archive",
            " old seasons",
            " saving speed",
            " save size",
            " running slow",
            " too slow",
        ],
    ),
    ("page:jobs", &[" job centre", " job center", " vacancies", " job offers", " applications"]),
    ("page:medical", &[" medical", " physio room", " treatment room", " injuries", " injury list", " injury history", " sick bay"]),
    ("page:registration", &[" registration", " registered squad", " homegrown", " work permit", " foreign players"]),
    ("page:develop", &[" development", " preferred moves", " traits"]),
    ("page:u21", &[" under-21", " u21", " reserves", " reserve league"]),
    ("page:u18", &[" under-18", " u18", " youth matches", " youth league", " scholarships", " pro contract"]),
    ("page:youth_comps", &[" youth cup", " youth competitions", " continental youth", " youth internationals", " youth honours"]),
    ("page:discipline", &[" discipline", " fines", " code of conduct"]),
    ("page:loans", &[" loans", " loaned out", " loan players", " recall"]),
    ("page:matchday", &[" match centre", " match center", " matchday", " team talk", " mind games", " next opponent"]),
    ("page:analytics", &[" season review", " squad planner", " monthly awards", " player of the month", " manager of the month"]),
    (
        "page:awards",
        &[
            " awards",
            " season awards",
            " end of season awards",
            " team of the season",
            " team of the year",
            " season in review",
            " review of the season",
            " player of the season",
            " young player of the season",
            " manager of the season",
            " golden boot",
            " golden glove",
            " shortlist for the awards",
            " awards race",
        ],
    ),
    (
        "page:prep",
        &[
            " match preparation",
            " match prep",
            " set piece drills",
            " set-piece drills",
            " opposition training",
            " opposition work",
            " prepare for the match",
            " key player marking",
            " drills",
        ],
    ),
    ("page:referees", &[" referee", " referees", " ref ", " match officials", " who is refereeing", " strict referee"]),
    (
        "page:finances",
        &[
            " finances",
            " bank loan",
            " bank loans",
            " borrow money",
            " debt",
            " debts",
            " tv money",
            " television money",
            " tv deal",
            " prize money",
            " credit rating",
            " interest rate",
            " overdraft",
        ],
    ),
    (
        "page:vision",
        &[
            " club vision",
            " vision",
            " philosophy",
            " club philosophy",
            " long-term plan",
            " long term plan",
            " five-year plan",
            " board's goals",
            " board aims",
        ],
    ),
    (
        "page:contracts",
        &[
            " contracts",
            " contract talks",
            " contract negotiation",
            " negotiate a contract",
            " renew a contract",
            " new contract",
            " release clause",
            " release clauses",
            " image rights",
            " agent fee",
            " agent's fee",
            " agents fees",
            " bonuses",
            " expiring contracts",
        ],
    ),
    ("an:dash", &[" analytics", " analytics dashboard", " ask the analyst", " pinned panels", " my pins", " analytics alerts", " data"]),
    (
        "an:match",
        &[
            " match analysis",
            " xg timeline",
            " shot map",
            " pass network",
            " heat map",
            " heatmap",
            " ppda",
            " pressing stats",
            " set piece stats",
            " replays",
            " key moments",
            " player of the match",
        ],
    ),
    (
        "an:player",
        &[
            " player analysis",
            " radar",
            " percentile",
            " percentiles",
            " role fit",
            " compare players",
            " player comparison",
            " similar players",
            " workload",
            " minutes load",
            " development forecast",
            " value tracker",
            " hidden stats",
        ],
    ),
    (
        "an:team",
        &[
            " team analysis",
            " style fingerprint",
            " playing style",
            " tactic effectiveness",
            " pairs and trios",
            " partnerships",
            " score states",
            " goals by phase",
            " fatigue",
            " home and away",
            " xg table",
            " luck index",
        ],
    ),
    ("an:opposition", &[" opposition analysis", " opposition report", " analyst report", " tendencies", " head to head", " rival manager"]),
    (
        "an:club",
        &[
            " club analysis",
            " age profile",
            " age vs ability",
            " wage efficiency",
            " transfer roi",
            " transfer value for money",
            " academy pipeline",
            " injury analysis",
        ],
    ),
    ("an:fsw", &[" fsw analysis", " fsw only", " mood vs performance", " talk effectiveness", " kickfeed sentiment", " state analysis"]),
    ("page:preseason", &[" pre-season", " preseason", " friendlies", " friendly", " training camp"]),
    (
        "page:captaincy",
        &[
            " captaincy",
            " captain",
            " club captain",
            " vice captain",
            " vice-captain",
            " third captain",
            " armband",
            " skipper",
            " set piece leaders",
            " set-piece leaders",
            " leadership group",
        ],
    ),
    ("page:deals", &[" deal room", " wanted list", " shortlist", " trials", " deadline day", " transfer requests"]),
    ("page:staffroom", &[" staff development", " coaching courses", " coaching badges", " my badges", " retirements"]),
    ("page:clubhouse", &[" club business", " projections", " supporters", " fans", " affiliates", " naming rights", " ownership"]),
    ("page:fairplay", &[" financial rules", " financial fair play", " ffp", " spending rules"]),
    (
        "page:grapevine",
        &[
            " around the club",
            " grapevine",
            " gossip",
            " free time",
            " own time",
            " what players do",
            " nights out",
            " who wants a word",
            " who wants to see me",
            " what they remember",
            " memories",
            " where everyone is",
            " where is everyone",
            " who is where",
            " whereabouts",
            " who is at the training ground",
        ],
    ),
    (
        "page:international",
        &[
            " international",
            " national team",
            " national teams",
            " call-up",
            " call up",
            " called up",
            " world ranking",
            " fifa ranking",
            " euro crown",
            " globe cup",
            " world cup",
            " euro nations",
            " nations series",
            " nations league",
            " qualifiers",
            " qualifying",
            " international break",
            " international window",
            " caps",
            " spare a player",
        ],
    ),
    (
        "page:world",
        &[
            " world hub",
            " glossary",
            " holidays",
            " competition rules",
            " nations",
            " coefficient",
            " national stadium",
            " youth rating",
            " game importance",
            " other leagues",
            " foreign leagues",
        ],
    ),
];

fn builtin_label(key: &str) -> Option<&'static str> {
    Some(match key {
        "tables" => "Tables and stats",
        "calendar" => "Calendar",
        "schedule" => "Schedule",
        "staff" => "Staff",
        "duties" => "Responsibilities",
        "stats" => "Stat Finder",
        "an:dash" => "Analytics dashboard",
        "an:match" => "Match analysis",
        "an:player" => "Player analysis",
        "an:team" => "Team analysis",
        "an:opposition" => "Opposition analysis",
        "an:club" => "Club analysis",
        "an:fsw" => "FSW analysis",
        "page:analytics" => "Season review",
        "tactics" => "Tactics",
        "training" => "Training",
        "academy" => "Youth academy",
        "squad" => "Squad",
        "transfers" => "Transfers",
        "recruitment" => "Recruitment",
        "fixtures" => "Fixtures",
        "cups" => "Cups",
        "club" => "Club",
        "board" => "Board",
        "facilities" => "Facilities",
        "info" => "Club info",
        "contacts" => "Contacts",
        "dynamics" => "Dynamics",
        "states" => "Player states",
        "profile" => "My profile",
        "history" => "History",
        "news" => "News",
        "kickfeed" => "Kickfeed",
        "saved" => "Saved matches",
        "companies" => "Companies",
        "devstudio" => "Developer Studio",
        "inbox" => "Inbox",
        "people" => "Who knows what",
        "editor" => "Editor",
        "job" => "My job",
        "home" => "Home",
        "options" => "Options",
        "studio" => "Image studio",
        "page:jobs" => "Job centre",
        "page:medical" => "Medical centre",
        _ => return None,
    })
}

/// The screen's name as the player sees it on the menu.
fn screen_label(key: &str, screens: &[Screen]) -> String {
    screens
        .iter()
        .find(|s| s.key == key && !s.label.is_empty())
        .map(|s| s.label.clone())
        .or_else(|| builtin_label(key).map(str::to_string))
        .unwrap_or_else(|| "that screen".into())
}

/// "Opening Medical centre." plus where it sits on the menu, so the player
/// learns the way there.
fn opening_text(key: &str, screens: &[Screen]) -> String {
    let label = screen_label(key, screens);
    match screens.iter().find(|s| s.key == key && !s.group.is_empty()) {
        Some(s) => format!("Opening {label}. You'll find it on the menu under {}.", s.group),
        None => format!("Opening {label}."),
    }
}

/// The ways the player might name a menu screen: its label (with and
/// without a trailing "centre", "room"...) and, for core pages, its key.
fn label_phrases(s: &Screen) -> Vec<String> {
    let mut out = Vec::new();
    let label = normal(&s.label).trim().to_string();
    if label.len() >= 3 {
        out.push(label.clone());
        for tail in [" centre", " center", " room", " hub", " page", " screen"] {
            if let Some(head) = label.strip_suffix(tail) {
                if head.len() >= 4 {
                    out.push(head.to_string());
                }
            }
        }
        if let Some(rest) = label.strip_prefix("my ") {
            if rest.len() >= 4 {
                out.push(format!("my {rest}"));
            }
        }
    }
    if let Some(k) = s.key.strip_prefix("page:") {
        // "analytics" now names the Analytics group, not the Season review page.
        if k.len() >= 4 && k != "analytics" {
            out.push(k.to_string());
        }
    }
    out
}

/// The screen the request names, if any: the longest matching phrase wins,
/// so "club business" beats "club". It may be a screen this seat cannot
/// open; callers check with [`can_open`].
fn find_screen(t: &str, screens: &[Screen]) -> Option<String> {
    let mut best: Option<(usize, String)> = None;
    let mut consider = |len: usize, key: &str| {
        if best.as_ref().is_none_or(|(l, _)| len > *l) {
            best = Some((len, key.to_string()));
        }
    };
    // Menu labels first, so on a tie the menu's own name wins.
    for s in screens {
        for p in label_phrases(s) {
            if t.contains(&format!(" {p} ")) {
                consider(p.len(), &s.key);
            }
        }
    }
    for (key, words) in SCREENS {
        for w in words.iter() {
            if t.contains(w) {
                consider(w.trim().len(), key);
            }
        }
    }
    best.map(|(_, k)| k)
}

fn open_action(key: &str) -> Action {
    if key == "options" {
        Action::Options
    } else {
        Action::Open { screen: key.to_string() }
    }
}

// ----------------------------------------------------- who is in charge

/// A football matter that belongs to someone at the club.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Domain {
    Tactics,
    Selection,
    Training,
    Transfers,
    Contracts,
    Scouting,
    Medical,
    Money,
    Staffing,
}

impl Domain {
    fn topic(self) -> &'static str {
        match self {
            Domain::Tactics => "tactics",
            Domain::Selection => "team selection",
            Domain::Training => "training",
            Domain::Transfers => "transfers",
            Domain::Contracts => "contracts and wages",
            Domain::Scouting => "scouting",
            Domain::Medical => "medical calls",
            Domain::Money => "the club's money",
            Domain::Staffing => "hiring and firing",
        }
    }

    /// The screens where the decision is made, best first.
    fn screens(self) -> &'static [&'static str] {
        match self {
            Domain::Tactics => &["tactics"],
            Domain::Selection => &["tactics"],
            Domain::Training => &["training"],
            Domain::Transfers => &["transfers"],
            Domain::Contracts => &["transfers"],
            Domain::Scouting => &["recruitment"],
            Domain::Medical => &["page:medical", "squad"],
            Domain::Money => &["club"],
            Domain::Staffing => &["staff", "club"],
        }
    }
}

/// Words that mark each matter. Checked in order; the first hit wins.
const DOMAINS: &[(Domain, &[&str])] = &[
    (
        Domain::Selection,
        &[
            " line up",
            " lineup",
            " line-up",
            " starting",
            " xi ",
            " eleven",
            " pick the team",
            " pick my team",
            " pick a team",
            " pick the squad",
            " select the",
            " selection",
            " bench ",
            " drop ",
            " captain",
            " substitut",
            " sub on",
            " sub off",
            " who should play",
            " who should start",
            " team for ",
            " squad for ",
            " team sheet",
            " who plays",
            " who to play",
            " who to start",
            " penalty taker",
        ],
    ),
    (
        Domain::Tactics,
        &[
            " tactic",
            " formation",
            " mentality",
            " pressing",
            " press higher",
            " counter-attack",
            " counter attack",
            " playing style",
            " team instruction",
            " player instruction",
            " set piece",
            " corners",
            " free kick",
            " player roles",
            " role for",
            " shape ",
            " team talk",
            " game plan",
        ],
    ),
    (Domain::Training, &[" training", " drills", " intensity", " rest day", " workload"]),
    (Domain::Scouting, &[" scout"]),
    (Domain::Contracts, &[" contract", " wage", " salary", " renew", " pay rise", " release clause", " release him", " release her"]),
    (Domain::Transfers, &[" sign ", " signing", " buy ", " bid ", " bid for", " sell ", " transfer", " loan out", " loan him", " offer for", " swap "]),
    (Domain::Medical, &[" injur", " physio", " rest him", " rest her", " rush him", " rush her", " fit to play", " fitness"]),
    (Domain::Staffing, &[" sack", " fire the", " hire ", " appoint", " new manager", " replace the manager"]),
    (Domain::Money, &[" ticket price", " budget", " invest", " sponsor deal", " sell the club"]),
];

/// Words that ask for a decision to be made, rather than for a screen or a fact.
const DECIDE: &[&str] = &[
    " pick",
    " choose",
    " select",
    " set ",
    " set up",
    " change",
    " decide",
    " make ",
    " sort ",
    " sort out",
    " who should",
    " what should",
    " should i",
    " should we",
    " which ",
    " best ",
    " fix ",
    " improve",
    " suggest",
    " recommend",
    " advice",
    " advise",
    " drop ",
    " bench ",
    " sign ",
    " buy ",
    " sell ",
    " bid ",
    " sack",
    " fire ",
    " hire ",
    " renew",
    " offer",
    " negotiate",
    " raise",
    " lower",
    " rest ",
    " play ",
    " start ",
    " plan ",
    " for me",
    " do the",
    " organise",
    " organize",
    " handle",
    " take care",
    " tweak",
    " adjust",
    " switch",
    " use ",
    " scout ",
    " can you scout",
    " appoint",
    " release ",
    " loan ",
    " captain",
    " substitut",
    " invest",
];

fn find_domain(t: &str) -> Option<Domain> {
    DOMAINS.iter().find(|(_, words)| has(t, words)).map(|(d, _)| *d)
}

/// The best-known member of staff in a role at the career's club.
fn staff_in(world: &World, career: &Career, roles: &[StaffRole]) -> Option<Who> {
    for role in roles {
        if let Some(s) = world.club_staff(career.club_id).filter(|s| s.role == *role).max_by_key(|s| s.reputation) {
            return Some(Who::Staff(s.id));
        }
    }
    None
}

fn owner_of(world: &World, career: &Career) -> Option<Who> {
    world.club(career.club_id).map(|c| Who::Owner(c.owner_id))
}

/// Who decides this matter at the club: Ok(adviser) when it is the player's
/// own call, Err(person) when it belongs to someone else.
fn in_charge(world: &World, career: &Career, d: Domain) -> Result<Option<Who>, Option<Who>> {
    let seat = career.seat;
    let manager = || staff_in(world, career, &[StaffRole::Manager]);
    match d {
        Domain::Tactics | Domain::Selection => {
            if seat.manager {
                Ok(staff_in(world, career, &[StaffRole::AssistantManager, StaffRole::Coach, StaffRole::Analyst]))
            } else {
                Err(manager())
            }
        }
        Domain::Training => {
            if seat.manager {
                Ok(staff_in(world, career, &[StaffRole::Coach, StaffRole::FitnessCoach, StaffRole::AssistantManager]))
            } else {
                Err(staff_in(world, career, &[StaffRole::Manager, StaffRole::Coach]))
            }
        }
        Domain::Transfers | Domain::Contracts => {
            if seat.trades() {
                Ok(staff_in(world, career, &[StaffRole::Scout, StaffRole::AssistantManager]))
            } else {
                Err(manager())
            }
        }
        Domain::Scouting => Err(staff_in(world, career, &[StaffRole::Scout]).or_else(manager)),
        Domain::Medical => Err(staff_in(world, career, &[StaffRole::Physio, StaffRole::FitnessCoach]).or_else(manager)),
        Domain::Money => {
            if seat.owner {
                Ok(None)
            } else {
                Err(owner_of(world, career))
            }
        }
        Domain::Staffing => {
            if seat.owner || seat.director {
                Ok(None)
            } else {
                Err(owner_of(world, career))
            }
        }
    }
}

/// The conversation the talking world can hold with this person today, if any.
fn talk_kind(world: &World, career: &Career, who: Who) -> Option<Kind> {
    if career.sacked || career.seat.person.is_some() {
        return None;
    }
    match who {
        Who::Player(id) => {
            let p = world.player(id)?;
            (p.club_id == Some(career.club_id)).then_some(Kind::Player { player: id })
        }
        _ => None,
    }
}

/// Buttons to reach someone: a conversation when the game has one, otherwise
/// a contact request, plus a reminder to speak to them.
fn reach(world: &World, career: &Career, who: Who, name: &str) -> Vec<Button> {
    let first = name.split(' ').next().unwrap_or(name);
    let mut out = vec![];
    match talk_kind(world, career, who) {
        Some(k) => out.push(Button { label: format!("Call {first} in"), action: Action::Talk { talk: k } }),
        None => out.push(Button { label: format!("Contact {first}"), action: Action::Contact { who, name: name.to_string() } }),
    }
    out.push(Button { label: "Remind me tomorrow".into(), action: Action::Ask { text: format!("remind me tomorrow to speak to {name}") } });
    out
}

fn refuse(world: &World, career: &Career, d: Domain, t: &str, screens: &[Screen], opened: bool) -> Reply {
    let topic = d.topic();
    let screen = d.screens().iter().copied().find(|k| can_open(screens, k)).unwrap_or(d.screens()[0]);
    let can_open = can_open(screens, screen);
    match in_charge(world, career, d) {
        Ok(adviser) => {
            let mut text = match d {
                Domain::Money | Domain::Staffing => format!("Decisions on {topic} are yours, so I won't make them for you."),
                _ => format!("{} is your call, so I'll stay out of it.", capital(topic)),
            };
            let mut r = Reply::new(Intent::Refused, String::new());
            if let Some(a) = adviser {
                let name = talk::name(world, career, a);
                let role = talk::role_text(world, career, a);
                text.push_str(&format!(" If you want a second opinion, {name} ({role}) is the one to ask."));
                r.buttons.extend(reach(world, career, a, &name));
                r.redirect = Some(Redirect { topic: topic.into(), who: Some(a), name, role });
            } else {
                r.redirect = Some(Redirect { topic: topic.into(), who: None, name: "You".into(), role: talk::user_title(world, career) });
            }
            if can_open && !opened {
                r = r.button(format!("Open {}", screen_label(screen, screens)), open_action(screen));
            }
            r.text = text;
            r
        }
        Err(Some(boss)) => {
            let name = talk::name(world, career, boss);
            let role = talk::role_text(world, career, boss);
            let ask = if t.contains(" scout") { "Scouting assignments sit" } else { "That sits" };
            let text = format!("{ask} with {name}, the {}. I don't want to go over anyone's head on {topic}, but I can put you in touch.", role_word(&role));
            let mut r = Reply::new(Intent::Refused, text);
            r.buttons.extend(reach(world, career, boss, &name));
            if can_open && !opened {
                r = r.button(format!("Open {}", screen_label(screen, screens)), open_action(screen));
            }
            r.redirect = Some(Redirect { topic: topic.into(), who: Some(boss), name, role });
            r
        }
        Err(None) => {
            let mut r = Reply::new(Intent::Refused, format!("I can't help with {topic}, and the club has nobody in that post right now."));
            if can_open && !opened {
                r = r.button(format!("Open {}", screen_label(screen, screens)), open_action(screen));
            }
            r
        }
    }
}

/// "manager at Harrow FC" -> "manager".
fn role_word(role: &str) -> &str {
    role.split(" at ").next().unwrap_or(role)
}

fn capital(s: &str) -> String {
    let mut c = s.chars();
    match c.next() {
        Some(f) => f.to_uppercase().collect::<String>() + c.as_str(),
        None => String::new(),
    }
}

// ------------------------------------------------------------------ people

/// A person or club named in the request.
#[derive(Debug, Clone, Copy, PartialEq)]
enum Named {
    Person(Who),
    Club(Id),
}

fn contains_name(t: &str, name: &str) -> bool {
    let n = normal(name);
    n.len() > 3 && t.contains(&n)
}

/// The longest full name in the request, people at the career's club first.
/// Falls back to a unique surname at the club.
fn find_named(world: &World, career: &Career, t: &str) -> Option<Named> {
    let club = career.club_id;
    let mut best: Option<(usize, bool, Named)> = None;
    let mut consider = |name: &str, ours: bool, n: Named| {
        if contains_name(t, name) {
            let len = name.len();
            let better = match best {
                None => true,
                Some((l, o, _)) => len > l || (len == l && ours && !o),
            };
            if better {
                best = Some((len, ours, n));
            }
        }
    };
    for p in &world.players {
        consider(&p.person.full_name(), p.club_id == Some(club), Named::Person(Who::Player(p.id)));
    }
    for s in &world.staff {
        consider(&s.person.full_name(), s.club_id == Some(club), Named::Person(Who::Staff(s.id)));
    }
    for a in &world.agents {
        consider(&a.person.full_name(), false, Named::Person(Who::Agent(a.id)));
    }
    for j in &world.journalists {
        consider(&j.person.full_name(), false, Named::Person(Who::Journalist(j.id)));
    }
    for o in &world.owners {
        let ours = world.club(club).is_some_and(|c| c.owner_id == o.id);
        consider(&o.person.full_name(), ours, Named::Person(Who::Owner(o.id)));
    }
    for c in &world.clubs {
        consider(&c.name, c.id == club, Named::Club(c.id));
        if c.short_name != c.name && c.short_name.len() > 4 {
            consider(&c.short_name, c.id == club, Named::Club(c.id));
        }
    }
    if let Some((_, _, n)) = best {
        return Some(n);
    }
    // A surname alone, when exactly one person at the club has it.
    let mut hits = vec![];
    for p in world.squad(club) {
        if p.person.last_name.len() > 2 && t.contains(&normal(&p.person.last_name)) {
            hits.push(Who::Player(p.id));
        }
    }
    for s in world.club_staff(club) {
        if s.person.last_name.len() > 2 && t.contains(&normal(&s.person.last_name)) {
            hits.push(Who::Staff(s.id));
        }
    }
    (hits.len() == 1).then(|| Named::Person(hits[0]))
}

/// "the manager", "my physio", "the owner", "the press".
fn find_role(world: &World, career: &Career, t: &str) -> Option<Who> {
    let pairs: &[(&[&str], &[StaffRole])] = &[
        (&[" assistant manager", " assistant ", " number two", " no 2 "], &[StaffRole::AssistantManager]),
        (&[" goalkeeping coach", " keeper coach", " gk coach"], &[StaffRole::GoalkeepingCoach]),
        (&[" fitness coach"], &[StaffRole::FitnessCoach]),
        (&[" youth coach", " academy"], &[StaffRole::YouthCoach]),
        (&[" coach "], &[StaffRole::Coach, StaffRole::AssistantManager]),
        (&[" physio", " doctor", " medical"], &[StaffRole::Physio]),
        (&[" chief scout", " scout "], &[StaffRole::Scout]),
        (&[" analyst"], &[StaffRole::Analyst]),
        (&[" manager", " gaffer", " boss "], &[StaffRole::Manager]),
    ];
    for (words, roles) in pairs {
        if has(t, words) {
            if let Some(w) = staff_in(world, career, roles) {
                return Some(w);
            }
        }
    }
    if has(t, &[" owner", " chairman", " the board", " my board", " board "]) {
        return owner_of(world, career);
    }
    None
}

// ------------------------------------------------------------------ dates

const WEEKDAYS: &[&str] = &["monday", "tuesday", "wednesday", "thursday", "friday", "saturday", "sunday"];
const MONTHS: &[&str] = &["jan", "feb", "mar", "apr", "may", "jun", "jul", "aug", "sep", "oct", "nov", "dec"];

fn number(w: &str) -> Option<i64> {
    let words = ["a", "one", "two", "three", "four", "five", "six", "seven", "eight", "nine", "ten", "eleven", "twelve"];
    if let Some(i) = words.iter().position(|x| *x == w) {
        return Some(i.max(1) as i64);
    }
    w.parse().ok().filter(|n| (1..=400).contains(n))
}

fn day_number(w: &str) -> Option<u8> {
    let digits: String = w.chars().take_while(|c| c.is_ascii_digit()).collect();
    let rest = &w[digits.len()..];
    if digits.is_empty() || !(rest.is_empty() || ["st", "nd", "rd", "th"].contains(&rest)) {
        return None;
    }
    digits.parse().ok().filter(|d| (1..=31).contains(d))
}

fn month_number(w: &str) -> Option<u8> {
    if w.len() < 3 {
        return None;
    }
    MONTHS.iter().position(|m| w.starts_with(m)).map(|i| i as u8 + 1)
}

/// A date in the request and the words it used, as a range of word indexes.
fn find_date(words: &[&str], today: Date, next_match: Option<Date>) -> Option<(Date, usize, usize)> {
    for i in 0..words.len() {
        let w = words[i];
        let next = words.get(i + 1).copied().unwrap_or("");
        let after = words.get(i + 2).copied().unwrap_or("");
        match w {
            "today" | "tonight" => return Some((today, i, i + 1)),
            "tomorrow" => return Some((today.add_days(1), i, i + 1)),
            "in" => {
                if let Some(n) = number(next) {
                    let days = match after.trim_end_matches('s') {
                        "day" => Some(n),
                        "week" => Some(n * 7),
                        "month" => Some(n * 30),
                        _ => None,
                    };
                    if let Some(d) = days {
                        return Some((today.add_days(d), i, i + 3));
                    }
                }
            }
            "next" if next == "week" => return Some((today.add_days(7), i, i + 2)),
            "before" | "after" if next == "the" && after == "next" && matches!(words.get(i + 3).copied(), Some("match" | "game")) => {
                if let Some(m) = next_match {
                    let d = if w == "before" { m.add_days(-1).max(today) } else { m.add_days(1) };
                    return Some((d, i, i + 4));
                }
            }
            "next" | "before" | "after" | "on" if next == "match" || next == "game" || (next == "the" && (after == "match" || after == "game")) => {
                if let Some(m) = next_match {
                    let end = if next == "the" { i + 3 } else { i + 2 };
                    let d = match w {
                        "before" => m.add_days(-1).max(today),
                        "after" => m.add_days(1),
                        _ => m,
                    };
                    return Some((d, i, end));
                }
            }
            "match" if next == "day" => {
                if let Some(m) = next_match {
                    return Some((m, i, i + 2));
                }
            }
            _ => {}
        }
        if let Some(wd) = WEEKDAYS.iter().position(|d| *d == w) {
            let start = if i > 0 && (words[i - 1] == "on" || words[i - 1] == "next" || words[i - 1] == "this") { i - 1 } else { i };
            return Some((today.add_days(1).next_weekday(wd as u8), start, i + 1));
        }
        if let Some(d) = Date::parse(w) {
            let start = if i > 0 && words[i - 1] == "on" { i - 1 } else { i };
            return Some((d, start, i + 1));
        }
        // "12 dec", "12th of december", "december 12".
        let dm = day_number(w).and_then(|d| {
            let (m, used) = if next == "of" { (month_number(after), 3) } else { (month_number(next), 2) };
            m.map(|m| (d, m, used))
        });
        let md = month_number(w).filter(|_| w.chars().all(|c| c.is_alphabetic())).and_then(|m| day_number(next).map(|d| (d, m, 2)));
        if let Some((d, m, used)) = dm.or(md) {
            let mut date = Date::new(today.year, m, d);
            if date < today {
                date = Date::new(today.year + 1, m, d);
            }
            let start = if i > 0 && words[i - 1] == "on" { i - 1 } else { i };
            return Some((date, start, i + used));
        }
    }
    None
}

// ------------------------------------------------------------------ errands

/// Words that ask how something works during a live match.
const MATCH_HELP: &[&str] = &[
    " touchline",
    " shout",
    " commentary",
    " commentator",
    " key moment",
    " change ends",
    " switch sides",
    " during the match",
    " in match",
    " in the match",
    " live match",
    " match screen",
    " bench chat",
    " bench tab",
    " analyst on the bench",
    " match numbers",
    " live stats",
    " stats during",
    " repeating",
    " repeat themselves",
    " on the bench during",
    " substitutes during",
    " subs during",
    " warm up",
    " warming up",
    " word before",
    " before he comes on",
    " before they come on",
    " ask someone to speak",
    " captain to speak",
    " patience meter",
    " team talk",
    " handshake",
    " shake hands",
    " shake his hand",
    " full-time action",
    " full time action",
    " at the whistle",
    " final whistle",
    " thank the crowd",
    " thank the fans",
    " complain to the ref",
    " down the tunnel",
    " fourth official",
    " assistant referee",
    " sent to the stands",
    " sent off as manager",
    " touchline ban",
    " manager sent off",
    " other bench",
    " opposition bench",
    " their bench",
    " ball boy",
    " confront the ref",
    " confront the referee",
    " at the referee",
    " at the fourth",
    " around you",
    " match windows",
    " windows on the match",
    " live table during",
    " league table during",
    " customise the match",
    " customize the match",
];

/// How the live match screen works, for the classic assistant.
const MATCH_DAY_HELP: &str = "On match day: the Touchline panel under the pitch holds quick shouts, or type anything in your own words to the whole team or one player, \
and they shout back (in their own words when the AI is connected); their replies pop up by them on the pitch. Subs, Tactics and Assistant open the full touchline, \
where the Formation tab lets you drag spots around, drop one player on another to swap them, or drag a name onto a spot. The live commentary calls every pass, \
tackle, cross and chance, with a word on how the game is going; with the AI on, the commentary team adds colour on the big moments. Pick which moments slow the \
match to normal speed with the Key moments menu by the speed buttons (goals, chances, saves, woodwork, penalties, free kicks, corners, cards, fouls, offsides, \
injuries, substitutions); the Live feed can show just those. The teams change ends at half-time. Before kick-off and at half-time you give a team talk in the dressing room. \
In a team talk, click a ready-made line (like \"I want to see more from you\" or \"I believe you can still do it\") to put it in the box, type @ to single out a player by name \
(he answers first and takes it personally), and watch the Patience meter: every line costs some, long speeches cost more, and once it runs out talking on only annoys them. \
\"Ask someone to speak\" lets the captain, a senior player, the assistant manager or a coach address the team once per break; how much it lands depends on who he is. \
The Bench tab beside Touchline under the pitch lets you talk to your staff and substitutes while the match goes on: ask the assistant, a coach, the physio, the goalkeeping coach \
or an analyst what they make of it, tell a substitute to warm up (a warmed-up sub comes on sharper; Cold, Warming or Ready shows by his name), ask if he is ready, or have \
a word before he goes on. In Subs you can also have a word with each player you are bringing on before you confirm the change. \
With the AI on, the AI decides how team talks (before kick-off, at half-time and after the final whistle), typed touchline shouts, someone else's speech \
and a word with a substitute land, player by player, inside limits set in Developer Studio > AI words > AI-led match day; the tone you pick is a hint, \
and repeating yourself works less. The quick shout buttons and the bench buttons stay instant, on the game's rules. Your staff on the bench work out what \
you are asking and answer only from what they can see of the match: they never make up a number. Your performance analyst (or head of performance analysis) on the bench \
has the match engine's live numbers for both teams: possession, shots, xG, passes and pass completion, corners and fouls, and who has had the ball most; a better analyst \
(his data attributes) also gives territory, tackles, top passers, their biggest threat, the last ten minutes and distance covered, and the best give pressing numbers, \
pass directions, key and progressive passes and the other side's main passing link. Ask anyone else for detailed numbers and they send you to the analyst; if the club \
has none, they say so, and a strong-minded coach asks you for a word about hiring one. Nobody repeats themselves: earlier lines are checked and repeats are dropped \
(Developer Studio > AI words > No repeating), and a friendly is always talked about as a friendly. The analyst's levels are in Developer Studio > AI words > Bench: match numbers. \
At full time the report's At the whistle tab lets you act before going in: shake the other manager's hand or refuse it, have words with him, \
take the team over to thank the crowd, celebrate in front of the fans, thank the officials or go and complain to them, or walk straight down the tunnel. \
You can add a few words as you do it. With the AI on, the AI writes what happens and decides how it lands with the squad, the fans, the board, \
the other manager and the referee (a complaint can bring a fine, and the papers may pick it up and ask you about it at the press conference), \
inside limits in Developer Studio > AI words > Full-time actions, where each action can also be switched off. With the AI off, the game's own rules decide. \
The Around you tab beside Touchline and Bench under the pitch lets you turn to people during play: the fourth official, the referee, the assistant referee, \
the other manager, their bench, your own fans, their fans or the ball boys. Each has ready-made approaches marked calm, edgy, heated or reckless (from asking about \
a decision to storming onto the pitch, mind games, cupping your ear at their fans or grabbing the ball from a ball boy), or say something in your own words. \
With the AI on, the AI writes what happens, reads how heated you were and judges the effect on both teams, the fans, the board, the other manager and the referee; \
the game itself decides any warning or card from how heated it was, the referee's strictness and the occasion: warnings first, then a yellow, then a red that sends \
you to the stands. From the stands you cannot shout, talk to the substitutes or do the full-time actions (subs and tactics are phoned down, and you can still ring \
your staff); you are fined and get a touchline ban for the next competitive match or matches, and enough touchline yellows in a season bring a ban too. Provoking \
their fans or a ball boy can bring a charge after the match. The papers, Kickfeed and the press conference pick up the big moments. Chances, caps, bans, fines and \
which people you can turn to are in Developer Studio > AI words > Touchline confrontations. \
The Windows button at the top of the match screen chooses the windows around the pitch: live commentary, events, match stats (pick which rows), player ratings, \
the live league table (whole table or the places around you), your team, their team, scores elsewhere (all or your competition only), momentum over the last few \
minutes, your touchline record, and the venue and conditions. Put each as a tab on the left, a panel on the right or off, move them up and down, or pick a layout \
(Default, Focus, Data, Touchline, Race). An empty column folds away and the pitch gets bigger. The choice is saved for every match.";

/// Words that ask about Performance Dynamics.
const ANALYTICS_HELP: &[&str] = &[" analytics", " analysts", " analyst", " dashboard", " pinned panels", " pin a panel", " alerts work", " analytics alerts"];

const ANALYTICS_TEXT: &str = "Analytics has its own menu group. The Dashboard holds Ask the analyst, the latest match, panels you pin and alerts that post to your inbox. \
Match covers xG timeline, shot map, pass network, heat maps, pressing, set pieces and key-moment replays. Player has radar, percentiles, form with Player states, role fit, compare, similar players, \
workload, development, value and hidden-stat hints. Team covers style, tactic effectiveness, line-ups and pairs, score states, goals by phase, fatigue, splits and the xG table. \
Opposition has the analyst report, tendencies, head to head and the rival manager. Club covers age, wages, transfers, academy and injuries. FSW only shows Player states, mood, \
talk effectiveness and Kickfeed sentiment. Better analysts unlock more panels. Press the pin on any panel to keep it on the Dashboard, or ask me a question like \"how is Saka's form\".";

const PDS_HELP: &[&str] = &[" performance dynamics", " player states", " pds", " buffs", " debuffs", " states work", " a state", " the states", " modifiers"];

/// How Performance Dynamics work, for the classic assistant.
const PDS_TEXT: &str = "Performance Dynamics are the ups and downs that make players more than their numbers. Praise, a recall, a kept promise, a derby, a home crowd, \
a leader's shout or a hat-trick can lift a player for one match or a few weeks; criticism, being dropped, a broken promise, a night out, an agent in his ear or a bad run \
can drag him down. Some players are swept up easily and others barely notice. Lifts can take an attribute past 100 for a while (physical up to 120, technical and \
goalkeeping 125, mental 130); within one kind of state only the strongest lift and the strongest drop count, and a few stack. On a profile, gold values are above 100, \
green are lifted and red are down, and the Form & states tab has his log. Some states stay hidden until you get close to the player, a teammate or I tell you, or \
a reporter writes about it; a question mark by his name means something is going on. A good man-manager, and leaders in the side, can spark lifts and settle nerves. \
Squad > Player states shows who is up, who is down, the log, and what was behind each standout performance.";

/// Words that ask about the Developer Studio.
const STUDIO_HELP: &[&str] =
    &[" developer studio", " dev studio", " tuning", " gameplay numbers", " game numbers", " modding", " mods", " test bench", " presets"];

/// How the Developer Studio works, for the classic assistant.
const STUDIO_TEXT: &str = "The Developer Studio (Developer > Developer Studio, or the button on the title screen) shows every number the game plays by, in categories: the match engine, shouts and team talks, Performance Dynamics, happiness, press and chats, club life, Kickfeed, training, youth, injuries, transfers, finance, the board and more. Search by name, code name or description, filter to changed numbers or ones that reach the match engine, and sort by name, category or how far a number is from its default. Changing a number takes effect straight away, the next time the game uses it; the default is always shown and one click puts it back. Presets save a whole set of changes with a name, so you can load, export, import and share them as mod files, and compare any two. The test bench plays the same matches with the defaults and with your numbers side by side, and the Explain tab works out what a shout, a talk or tiredness does to a player in percent. Nothing changes until you edit something.";

/// Words that ask about Kickfeed.
const KICKFEED_HELP: &[&str] = &[" kickfeed", " kick feed", " social media", " socials", " social network", " fan mood"];

/// How Kickfeed works, for the classic assistant.
const KICKFEED_TEXT: &str = "Kickfeed is football's social network, under World > Kickfeed. Players, staff, rival managers, journalists, the club's official account \
and thousands of fans post about what really happens: results, goals, nights out, the gym, injuries, signings and rows. How often and how loudly someone posts \
depends on his personality. Likes and comments matter: a like or praise builds trust, support lifts someone who is down, banter is light, and criticising a \
player in public costs trust and can rattle him. Ignoring a player's big moment can be held against him. Posts sometimes hint at something a player is going \
through, like homesickness or wanting out: press Ask staff on the post and your staff try to read it. You have your own account: post a status, praise a player, \
thank the fans, answer critics or tease a signing (land one within two weeks or the fans remember). Club announcements wait for your approval. The fan mood \
on the right moves with results and what you post; a toxic or electric mood shows up in the crowd at home matches. With the AI on, Kickfeed is AI-led: \
whoever you answer reads what you actually wrote and decides how they take it (sarcasm is not praise), and your own posts are read by the fans, the board and \
the people you tag, who may comment back; the tone and post-type chips are only hints. Reply to someone's comment and that person answers. What it can move \
is morale, happiness, your relationship and respect, the fan mood, the board's confidence and states like a confidence boost, each within limits per post \
and per day (Developer Studio > AI words > AI-led Kickfeed). Important posts by others are written by the AI from what really happened, people argue, joke \
and back each other up under big posts, and photos can show up to three people, each kept looking like their profile picture. Set the daily caps with \
the cog in Kickfeed settings.";

const SCOUTING_HELP: &[&str] = &[
    " scouting",
    " scouts",
    " scout ",
    " recruitment",
    " data pack",
    " shortlist",
    " partner club",
    " schools network",
    " trial",
    " star rating",
    " stars ",
    " decoy",
    " tip for sale",
    " transfer intel",
];
const SCOUTING_TEXT: &str = "Scouting lives under Recruitment, in tabs across the top. Overview shows your scouting network: each country shaded by how well \
you know it (it grows while scouts work there and fades when they leave), the season's scouting budget, your scouting philosophy (balanced, data, eye test, \
youth or bargains), whether your head of recruitment runs things for you, data packs that add league percentiles, partner clubs that pass you their best \
youngsters, the schools network that feeds your youth intake, and your recruitment record. Scouts shows each scout as a person: how well he judges ability \
and potential, the countries he knows, his contacts, any bias and how often he has been right. Assignments sends a scout to a league, a country, a region, one \
match or a tournament for a week up to a season, with a brief (position, age, fee, wage), and holds your standing recruitment focuses. Reports lists every \
player with a Sign, Consider, Monitor or Avoid verdict, stars for now and later, and how sure the scouts are. Click a player for the full report: each scout's \
view (trust one when they disagree), character and references, medical, a three-year projection, settling-in chances, the price trend, league data, 2D clips \
and similar players. From there you can watch him yourself, send or go with a scout, invite him on trial, run a medical, ask for references or a second look, \
or plant a decoy story. Meeting is the weekly recruitment meeting: shortlist, more checks, trial or not for us. Shortlist compares up to three targets with \
your own players. Intel collects agent offers, tips for sale (some are scams), press leaks that push prices up, rival scouts, Kickfeed clues and the contract \
radar. To argue with a scout's rating, talk to him and choose Question their rating.";

fn help(world: &World, career: &Career) -> Reply {
    let me = if career.seat.manager {
        "you as manager"
    } else if career.seat.owner {
        "you as owner"
    } else {
        "you"
    };
    let text = format!(
        "I'm your personal assistant at {}. I can open any screen, save the game, sum up the news or your inbox, keep your diary, set reminders, \
         look people up and put you in touch with them. Ask me to arrange a friendly, add a player to the shortlist, or move or call off a meeting, \
         and I'll set it up for your yes. I can tell you why a result or a player's mood went the way it did from the match report and the dynamics, \
         and I'll remember how you like things done. Settings on my panel change my personality (secretary, assistant manager or analyst), the \
         language I reply in and light mode. Football decisions are different: tactics, team selection, training, transfers, contracts, \
         scouting and medical calls belong to {me} or to the staff in charge, and I'll tell you who to ask.",
        world.club(career.club_id).map(|c| c.name.as_str()).unwrap_or("the club")
    );
    Reply::new(Intent::Help, text)
        .button("Sum up the news", Action::Ask { text: "summarise the news".into() })
        .button("What's coming up?", Action::Ask { text: "what's on my schedule this week".into() })
        .button("Save the game", Action::Ask { text: "save the game".into() })
}

fn news(world: &World, career: &Career, screens: &[Screen]) -> Reply {
    let since = career.date.add_days(-7);
    let club = career.club_id;
    let mut items: Vec<_> = career.news.items.iter().filter(|n| n.date >= since).collect();
    if items.is_empty() {
        return Reply::new(Intent::News, "It's been a quiet week: nothing new in the papers since last week.");
    }
    let ours = items.iter().filter(|n| n.clubs.contains(&club)).count();
    let unread = items.iter().filter(|n| !n.read).count();
    let rumours = items.iter().filter(|n| n.rumour.is_some() && n.clubs.contains(&club)).count();
    items.sort_by_key(|n| (std::cmp::Reverse(n.clubs.contains(&club)), std::cmp::Reverse(n.importance), std::cmp::Reverse(n.date)));
    let mut text = format!(
        "{} {} in the last week, {} about {} and {} unread.",
        items.len(),
        if items.len() == 1 { "story" } else { "stories" },
        ours,
        world.club(club).map(|c| c.short_name.as_str()).unwrap_or("us"),
        unread
    );
    if rumours > 0 {
        text.push_str(&format!(
            " {rumours} of them {} rumours involving us, so take those with a pinch of salt.",
            if rumours == 1 { "is one of the" } else { "are" }
        ));
    }
    for n in items.iter().take(5) {
        text.push_str(&format!("\n• {} ({})", n.headline, n.source));
    }
    let mut r = Reply::new(Intent::News, text);
    if can_open(screens, "news") {
        r = r.button("Open News", open_action("news"));
    }
    r
}

fn inbox(career: &Career, screens: &[Screen]) -> Reply {
    let unread: Vec<_> = career.inbox.iter().rev().filter(|m| !m.read).collect();
    let text = if unread.is_empty() {
        match career.inbox.last() {
            Some(m) => format!("You're up to date. The last message was \"{}\" from {}.", m.subject, m.from),
            None => "Your inbox is empty.".to_string(),
        }
    } else {
        let mut t = format!("{} unread {}:", unread.len(), if unread.len() == 1 { "message" } else { "messages" });
        for m in unread.iter().take(5) {
            t.push_str(&format!("\n• {}, from {}", m.subject, m.from));
        }
        if unread.len() > 5 {
            t.push_str(&format!("\n…and {} more.", unread.len() - 5));
        }
        t
    };
    let mut r = Reply::new(Intent::Inbox, text);
    if can_open(screens, "inbox") {
        r = r.button("Open Inbox", open_action("inbox"));
    }
    r
}

fn short_date(d: Date) -> String {
    let wd = ["Mon", "Tue", "Wed", "Thu", "Fri", "Sat", "Sun"][d.weekday() as usize];
    let m = ["Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec"][(d.month - 1) as usize];
    format!("{wd} {} {m}", d.day)
}

fn agenda(world: &World, career: &Career, t: &str, screens: &[Screen]) -> Reply {
    let days = if has(t, &[" month", " four weeks", " 4 weeks"]) {
        28
    } else if has(t, &[" today", " tonight"]) {
        0
    } else {
        7
    };
    let to = career.date.add_days(days);
    let events: Vec<_> = schedule::events(world, career, career.date, to).into_iter().filter(|e| e.mine || e.kind == schedule::EventKind::Match).collect();
    let span = match days {
        0 => "today",
        28 => "in the next four weeks",
        _ => "this week",
    };
    let text = if events.is_empty() {
        format!("Nothing in your diary {span}.")
    } else {
        let mut t = format!("Here's what you have {span}:");
        for e in events.iter().take(10) {
            t.push_str(&format!("\n• {}: {}", short_date(e.date), e.title));
        }
        if events.len() > 10 {
            t.push_str(&format!("\n…and {} more.", events.len() - 10));
        }
        t
    };
    let mut r = Reply::new(Intent::Agenda, text);
    if can_open(screens, "schedule") {
        r = r.button("Open Schedule", open_action("schedule"));
    } else if can_open(screens, "home") {
        r = r.button("Open Your day", open_action("home"));
    }
    if can_open(screens, "calendar") {
        r = r.button("Open Calendar", open_action("calendar"));
    }
    r
}

/// How meetings and press conferences work: who answers, what happens when
/// patience runs out, and the reporters' memory.
fn meetings_help(career: &Career, t: &str, screens: &[Screen]) -> Option<Reply> {
    let press = has(
        t,
        &[
            " how do press conferences",
            " how does the press conference",
            " press conference work",
            " press conferences work",
            " reporters remember",
            " journalists remember",
            " contradict",
            " tomorrow's papers",
            " follow up question",
            " follow-up",
        ],
    );
    let meeting = has(
        t,
        &[
            " how do meetings",
            " meetings work",
            " meeting work",
            " in a meeting",
            " in the meeting",
            " interrupting",
            " keeps answering",
            " always answers",
            " talk to one person",
            " room patience",
            " patience runs out",
            " walked out",
            " stormed out",
            " sulking",
        ],
    );
    if !press && !meeting {
        return None;
    }
    let text = if press {
        let said = career.talk.press.said.len();
        format!(
            "A press conference is a room of three to six reporters from different outlets, each with a style (hostile, probing, fair, friendly or tabloid) and something they want to talk about.              They ask four to eight questions between them, from the last result to injuries, rumours and your own future. Dodge one and the dogged ones follow up; say something bold and the tabloids pounce.              They remember: contradict something you said before and someone will read your old quote back to you. The meter at the top shows the question count and how hot the room is, and the side panel shows who is in and who is asking.              When it ends you see tomorrow's headlines, and they go into the news. {}Hold one from Home > Your day, or ask me to arrange a press conference.",
            if said > 0 { format!("The press have {said} of your lines on record. ") } else { String::new() }
        )
    } else {
        "In a meeting you can speak to one person in particular: say their name (\"Dave, what do you think?\"), a role (\"skipper\", \"coach\", \"the keepers\"),          type @ and their name, or click them in the room list to keep talking to them. A follow-up like \"why?\" goes back to whoever you were just talking to.          Said to the whole room (\"lads\"), whoever has most to say speaks up, not always the captain. Talk about someone in the room and they may chip in.          The Room patience meter sits at the top. When it runs out people don't just leave: first someone asks to wrap up, and if you push on it costs goodwill.          Depending on who they are and how serious the meeting is, they go quiet and sulk, excuse themselves, storm out, or the chair closes the meeting.          On the phone, they end the call politely."
            .to_string()
    };
    let mut r = Reply::new(Intent::Agenda, text);
    if can_open(screens, "home") {
        r = r.button("Open Your day", open_action("home"));
    }
    Some(r)
}

/// Routines and meeting reports: how they work, what is set, and what
/// happened at the last meeting the player was not at.
fn routines_help(career: &Career, t: &str, screens: &[Screen]) -> Option<Reply> {
    let about_report = has(
        t,
        &[
            " meeting report",
            " report from the meeting",
            " missed meeting",
            " missed the meeting",
            " what happened at the",
            " what happened in the",
            " minutes of the",
            " last meeting",
        ],
    );
    let about_routine = has(t, &[" routine", " routines", " regular meeting", " regular meetings", " held for me", " hold it for me", " hold the meeting"]);
    if !about_report && !about_routine || !agenda::active(career) {
        return None;
    }
    let mut text;
    if about_report {
        match career.agenda.entries.iter().rev().filter(|e| e.date <= career.date).find_map(|e| e.report.as_ref().map(|r| (e, r))) {
            Some((e, r)) => {
                text = format!("{} on {}: ", e.kind.title(), short_date(e.date));
                if r.held {
                    text.push_str(&format!("{} chaired it ({}). {}", r.chair, r.topic.to_lowercase(), r.outcome));
                } else {
                    text.push_str(&format!("nobody held it. {}", r.outcome));
                }
                if !r.effects.is_empty() {
                    text.push_str(&format!(" Effect: {}.", r.effects.join(", ")));
                }
                text.push_str(" The full report is in your inbox and under Home > Your day > Meetings.");
            }
            None => text = "No meeting has been held without you yet. When one is, a report lands in your inbox.".to_string(),
        }
    } else {
        let on: Vec<String> = career
            .agenda
            .routines
            .iter()
            .filter(|r| r.on)
            .map(|r| {
                let cover = if !r.kind.meeting() {
                    ""
                } else if r.auto {
                    ", held for you if you can't go"
                } else {
                    ", you run it"
                };
                format!("{} ({}{cover})", agenda::routine_title(r), cadence_words(r.cadence))
            })
            .collect();
        text = if on.is_empty() { "You have no routines on. ".to_string() } else { format!("Your routines: {}. ", on.join("; ")) };
        text.push_str(
            "Set them up under Home > Your day > Routine: pick a quick set (Recommended, Hands-on, Light touch) or switch each one on and choose how often, the day and the time. \
             You get an inbox reminder the evening before each meeting, and Continue stops before it starts. If you don't go, someone holds it and sends you a report.",
        );
    }
    let mut r = Reply::new(Intent::Agenda, text);
    if can_open(screens, "home") {
        r = r.button("Open Your day", open_action("home"));
    }
    if about_report && can_open(screens, "inbox") {
        r = r.button("Open Inbox", open_action("inbox"));
    }
    Some(r)
}

/// Questions about pictures: the image studio, kits, crests and uploads.
const CHATS_HELP: &[&str] = &[
    " ai led",
    " ai-led",
    " ai decide",
    " real world name",
    " real-world name",
    " real names",
    " name check",
    " grounding",
    " favoured personnel",
    " disliked personnel",
    " verdict",
    " context budget",
    " token budget",
    " press conference work",
    " team talks work",
];
const CHATS_TEXT: &str = "With the AI on, the person you talk to reads the whole conversation and decides how they react. It can move their morale, \
happiness, relationship with you, respect and patience, note a promise, decide whether you are among their favoured or disliked personnel, and \
(agents) move a wage demand, each inside limits. If the AI's answer can't be read, nothing changes. Developer Studio > AI words has the limits, \
the context budget for each reply, the AI-led chats switch, and the Real-world names switches that keep people and clubs from outside this \
game world out of the AI's replies (names that exist in your save are fine). Press conferences work the same way: the AI judges each answer and \
decides what it does to the squad's morale, the board's confidence, the reporter's view of you, the mood in the room and a player you were asked \
about, whether the reporter presses you, and the angle the papers take (limits in AI words > AI-led press conferences). Match day talks have \
their own limits in AI words > AI-led match day.";

fn studio_help(t: &str, screens: &[Screen]) -> Option<Reply> {
    // The Developer Studio is a different page.
    if has(t, &[" developer studio", " dev studio", " tuning"]) {
        return None;
    }
    let picture = has(
        t,
        &[" image studio", " studio", " picture", " pictures", " photo", " photos", " portrait", " portraits", " image", " images", " generate a", " ai art"],
    );
    let club_art = has(t, &[" crest", " badge", " logo", " kit design", " jersey", " shirt design", " stadium picture", " stadium photo"])
        && has(t, &[" change", " make", " design", " create", " upload", " generate", " new ", " edit", " draw"]);
    let doing = has(
        t,
        &[" generate", " create", " make", " upload", " edit", " change", " draw", " add ", " set ", " new ", " how ", " where ", " ai ", " studio", " put "],
    );
    if !(picture && doing) && !club_art {
        return None;
    }
    let failing = has(t, &[" failed", " error", " out of memory", " crash"]);
    let bulk = has(
        t,
        &[
            " bulk",
            " all the",
            " all my",
            " whole team",
            " whole squad",
            " every player",
            " every club",
            " all players",
            " all clubs",
            " many at once",
            " in one go",
            " browse",
            " search",
            " find ",
            " filter",
        ],
    );
    let deleting = has(t, &[" delete", " remove", " uninstall", " free space", " disk space"]) && has(t, &[" model", " download"]);
    let shrinking = has(t, &[" compress", " shrink", " too big", " 1 mb", " file size", " mb "]);
    let likeness = has(t, &[" reference", " look like", " looks like", " likeness", " same face", " his face", " her face", " their face"]);
    let text = if bulk && !failing {
        "The studio's Browse button (the magnifying glass at the top of the studio) opens the browser. Pick Players, Staff or Clubs, search by name and \
         filter by league, club and nationality. Open anyone in the studio from there, or tick many (Tick all shown helps) and choose the pictures to \
         draw: portraits for a whole squad, stadiums for a whole league, or a club's crest, kits and facilities. Choose the quality and press Draw: they \
         are drawn one after another in the background, the corner card shows each one, and Cancel stops the run. Skip pictures they already have \
         is on, so nobody is drawn twice."
    } else if deleting {
        "Studio settings list the models. A downloaded one has a Delete button. It asks first, frees the disk space, and keeps any file another \
         downloaded model still needs, such as the text encoder the Qwen builds share. The studio then uses your next downloaded model."
    } else if shrinking {
        "Pictures are kept at 1 MB at most. Upload a bigger one and the studio asks before shrinking it: photos become a high quality JPEG and \
         pictures with see-through parts, like crests, stay PNG and get smaller. Say no and nothing is uploaded."
    } else if likeness {
        "When someone has a profile picture (uploaded or drawn), the studio sends it along as a reference for every new picture of them, so action \
         shots, celebrations and Kickfeed photos keep their face. This needs an engine that takes reference pictures: Qwen-Image-Edit on your PC, \
         ComfyUI or an online service. Only someone with no profile picture is drawn from their description."
    } else if !failing
        && has(t, &[" rest the", " resting", " llm", " classic repl", " ai while", " pause the ai", " ai off", " ai paused", " graphics card", " vram", " gpu"])
    {
        "Options > AI has \"Rest the AI while a picture is drawing\", on by default. While the image studio draws on this PC, people answer with the \
         game's classic replies and the AI model is unloaded from the graphics card, so the picture gets all of its memory and does not fail. The AI \
         comes back for the next reply once the picture is done. Untick it if your card is big enough for both; online AI services are never paused."
    } else if has(t, &[" failed", " error", " out of memory", " crash", " not working", " doesn't work", " broken"]) {
        "When the image engine fails, the message says why in plain words, and the engine's full report is saved as engine-log.txt in the game's \
         ai/images folder. If the graphics card ran out of memory, the studio already tries once more with memory-saving settings; if it still fails, \
         use Draft quality, turn on VAE tiling and Offload to RAM in Studio settings > Advanced settings, or pick a smaller model there."
    } else if has(t, &[" fast mode", " lightning"]) {
        "Studio settings have Fast mode (Lightning) under the model list when you draw on this PC with Qwen-Image-Edit-2511. Press Download and turn \
         on (under 1 GB, Apache-2.0): pictures then draw in 4 steps instead of about 20 (8 on High quality), several times faster, with a little less \
         fine detail. Untick it to go back. A LoRA of your own in Advanced settings is used instead while it is set."
    } else if has(t, &[" advanced", " sampler", " steps", " cfg", " lora", " seed", " scheduler", " offload"]) {
        "Studio settings (the gear in the studio, or Options) have an Advanced settings section for players who know image engines: picture size, \
         steps, CFG scale, sampler and scheduler, flow shift, a fixed seed, CPU threads, offload, flash attention, VAE tiling, words to always avoid, \
         and an add-on (LoRA) file. Tick Use them to switch them on; an empty box keeps what the quality level picks, and Reset puts it all back. \
         For speed, a Lightning add-on made for your model with the Lightning preset (8 steps, CFG 1) draws about 4 to 5 times faster."
    } else if has(t, &[" cancel", " abort", " stop", " minimi", " hide", " out of the way", " badge"]) {
        "While a picture draws, press Cancel in the studio or on the corner card to stop it; nothing is saved. The minimise button at the top of the \
         studio tucks it into the corner and keeps everything as you left it: Show the studio (or the studio button) brings it back. The corner card \
         shrinks to a small badge too: a ring that fills as the picture draws and turns green with a tick when it is ready. Click the badge to open it again."
    } else if has(t, &[" quality", " resolution", " faster", " slow", " forever", " speed", " quicker", " draft", " sharper"]) {
        "Pick the quality under the Create or Edit button: Draft (smaller, fewer steps, about 4 times faster, good for trying ideas), Standard, or High \
         (bigger and finer, about twice as long). The studio remembers your choice; the default is in the studio settings. Liked a draft? Press the bolt \
         (Improve) on it to draw the same picture again in high quality. Faster still: Fast mode (Lightning) in the studio settings draws in 4 steps \
         instead of about 20. Advanced settings go further: size, steps and your own add-on."
    } else if has(t, &[" keep playing", " while", " background", " progress", " how long", " wait", " finished", " ready"]) {
        "Pictures draw in the background. Once you press Create or Edit you can close or minimise the studio and carry on: a card in the bottom corner shows \
         the step it is on and the time left, with Cancel to stop it, and a notice with the finished picture pops up when it is ready, with View to open it. \
         One picture draws at a time; on a 16 GB card a Standard Qwen-Image-Edit-2511 picture takes about a minute or two, a Draft much less."
    } else if club_art || has(t, &[" crest", " badge", " logo", " stadium", " facility", " facilities"]) {
        "Club > Info has a Club identity grid: crest, logo, home, away, third and goalkeeper kits, the stadium outside and in, and every facility. \
         Click a tile to create it with AI or upload the club's own. A crest you choose there replaces the drawn one across the game, and the stadium \
         picture becomes the banner on Club info."
    } else if has(t, &[" kit", " jersey", " shirt", " sponsor"]) {
        "Hover anyone's profile picture and choose Edit, then Club home kit or Club away kit: the edit model dresses them in your shirt with the crest and \
         the shirt sponsor, and keeps their face. It uses the club's own kit and crest from Club identity when you have set them."
    } else {
        "Hover any profile picture (players, staff, the owner, agents, journalists, referees, or your own on My profile) for Create, Edit and Upload. \
         Create makes a portrait, action shot, celebration, photo shoot or banner in six styles; Edit puts them in the club kit or a suit, at your stadium, \
         lifting a trophy, or turns the drawn face into a photo; Upload adds your own. Every person keeps a gallery, and you choose the profile picture \
         and banner. The engine (Qwen-Image-Edit-2511 on your PC, ComfyUI, an image server or an online service) is set in the studio settings. \
         Pictures draw in the background, so you can close the studio and keep playing."
    };
    let mut r = Reply::new(Intent::Help, text);
    if can_open(screens, "studio") {
        r = if bulk { r.button("Open the studio browser", open_action("studio-browse")) } else { r.button("Open the image studio", open_action("studio")) };
    }
    if can_open(screens, "info") && club_art {
        r = r.button("Open Club info", open_action("info"));
    }
    Some(r)
}

/// Questions about the faces beside chat lines and the mood ring round them.
fn faces_help(t: &str, screens: &[Screen]) -> Option<Reply> {
    let face = has(t, &[" face", " faces", " picture", " pictures", " photo", " photos", " avatar", " avatars", " profile pic", " initials"]);
    let ring = has(t, &[" ring", " circle", " border", " outline", " glow", " colour round", " colour around", " color round", " color around", " mood ring"]);
    let chat = has(
        t,
        &[
            " chat",
            " chats",
            " conversation",
            " talk",
            " talks",
            " meeting",
            " press",
            " team talk",
            " bench",
            " touchline",
            " message",
            " messages",
            " speak",
            " says",
        ],
    );
    if !(t.contains(" mood ring") || (ring && (face || chat)) || (face && chat && !has(t, &[" kit", " crest", " stadium", " kickfeed photo"]))) {
        return None;
    }
    let text = if ring || t.contains(" mood ring") {
        "The ring round a face in a chat is their mood. Bright green with a glow: delighted. Light green: pleased. Grey: neutral. Amber: not happy. \
         Red with a glow: angry. In a talk or a meeting it shows how they took your last line, and it pulses when it changes; in a press conference it \
         is each reporter's warmth towards you; on the bench, the touchline and at team talks it is how they feel about you in general, and it turns \
         amber or red when the room stops listening. Hover a face for their card and click it for their profile."
    } else {
        "Every chat shows the face of whoever is speaking: one-to-one talks, meetings, press conferences, team talks, the bench, the touchline, \
         Kickfeed and me. It is their profile picture from the Image studio; until one is drawn you see their initials on their club's colours. \
         To give someone a picture, hover their picture on their profile and choose Create or Upload. Hover a face in a chat for their card, \
         click it for their profile, and watch the ring round it: that is their mood."
    };
    let mut r = Reply::new(Intent::Help, text);
    if can_open(screens, "studio") {
        r = r.button("Open the image studio", open_action("studio"));
    }
    Some(r)
}

/// Questions about the animations (sliding menus, count-ups, goal flashes)
/// and the Reduce motion switch in Options > Look and feel.
fn motion_help(t: &str) -> Option<Reply> {
    let about = has(
        t,
        &[
            " animation",
            " animations",
            " animated",
            " reduce motion",
            " motion sickness",
            " less motion",
            " sliding menu",
            " count up",
            " count-up",
            " flashes",
            " flashing",
        ],
    );
    if !about {
        return None;
    }
    let text = if has(t, &[" off", " stop", " disable", " reduce", " less", " sick", " slow pc", " slower pc", " too much", " annoying", " distracting"]) {
        "Options > Look and feel > Animations: pick Reduce motion and things appear at once, with no slides, count-ups or flashes (the goal banner \
         still shows, it just doesn't move). Follow this computer, the default, turns them off by itself when Windows or macOS is set to reduce motion."
    } else {
        "The game animates a little: menus, popups and dialogs slide in, money and other numbers count up, buttons give a gentle press, the line \
         under the tabs slides across as the new tab fades in, bars fill in, and on match day a goal makes the score jump and the pitch glow, and \
         the final whistle flashes FULL TIME before the report. All of it is short. Options > Look and feel > Animations has On, Reduce motion, \
         and Follow this computer (the default, which follows the computer's own reduce motion setting)."
    };
    Some(Reply::new(Intent::Help, text).button("Open Options", open_action("options")))
}

/// Questions about the voice (people reading their lines aloud), the match
/// crowd and voice input. All of it lives in Options > Voice and sound.
fn voice_help(t: &str, screens: &[Screen]) -> Option<Reply> {
    let voice = has(
        t,
        &[
            " voice",
            " voices",
            " speak aloud",
            " read aloud",
            " out loud",
            " talk aloud",
            " hear them",
            " hear people",
            " text to speech",
            " tts",
            " chatterbox",
            " kokoro",
            " orpheus",
            " accent",
        ],
    );
    let crowd = has(
        t,
        &[
            " crowd sound",
            " crowd noise",
            " fans sound",
            " stadium sound",
            " match sound",
            " sound effects",
            " the crowd louder",
            " the crowd quieter",
            " mute the crowd",
        ],
    );
    let input = has(t, &[" microphone", " mic ", " voice input", " speak instead", " talk instead of typing", " dictate", " speech to text", " whisper"]);
    if !(voice || crowd || input) {
        return None;
    }
    // "What did he say in his voice note" style chat questions are not about the settings.
    if has(t, &[" team talk", " shout"]) && !has(t, &[" hear", " aloud", " sound", " setting"]) {
        return None;
    }
    let text = if input {
        "Voice input is an optional install in Options > Voice and sound (faster-whisper, runs on this PC). Once on, chats get a Speak button: \
         talk, click again when done, and what you said goes in the box for you to check before sending."
    } else if crowd {
        "Options > Voice and sound has Crowd sound and its volume. The crowd follows the match: a murmur that rises with chances, a roar for a home \
         goal and a groan for an away one, applause for saves and at the whistle, boos for cards. It goes quiet while paused and during replays."
    } else if has(t, &[" your voice", " you speak", " you talk", " assistant", " secretary", " analyst"]) {
        "I can answer aloud too: tick Assistant in Options > Voice and sound. Each of my personalities has its own fixed voice (the secretary, \
         the assistant manager and the analyst all sound different); change the personality from the cog at the top of this panel."
    } else if has(t, &[" match", " team talk", " touchline", " shout", " bench", " referee", " fourth official", " officials", " dugout"]) {
        "On match day the voice covers team talks (your words and each player's answer, short reactions from the rest), the touchline (your \
         shouts, players shouting back, the referee, the fourth official and the other bench) and the bench (staff advice, a word with a sub). \
         Each has its own switch in Options > Voice and sound > Match day. With Chatterbox picked, Keep matches light uses the built-in voice during \
         matches so the graphics card stays free. Your own lines use your own voice (from your profile); untick that if you would rather not hear yourself."
    } else if has(t, &[" kickfeed", " post", " social"]) {
        "Tick Kickfeed in Options > Voice and sound and every post and comment gets a ♪ button that reads it in the author's voice."
    } else if has(t, &[" short", " weak pc", " slow pc", " old pc", " lighter", " too long", " too much talking"]) {
        "Short lines only, in Options > Voice and sound, reads just the first sentence of each line: much less to make, so it suits slower PCs. \
         Every part of the game (chats, meetings, press, the assistant, team talks, touchline, bench, Kickfeed) also has its own switch there."
    } else if has(t, &[" accent", " sound the same", " same voice", " different voice"]) {
        "Everyone gets their own made-up voice: an accent from their nationality where the voice engine has one (Spanish, Portuguese, Italian, \
         American, British and others), a pace from their age and personality, and a slight pitch of their own, so two people never sound quite \
         the same. Developer Studio > Voice lets you hear anyone; Developer Studio > AI words > Voice can switch accents off."
    } else if has(t, &[" emotion", " angry", " shout", " tone", " calm"]) {
        "With the AI on, each reply comes marked with a tone and a pace. The game holds the tone to the person: a steady, even-tempered man never \
         shouts, a fiery one can. Chatterbox carries the emotion best; the built-in voice shows it through pace. The limits are in Developer Studio > \
         AI words > Voice, and Developer Studio > Voice lets you try any tone on anyone."
    } else if has(t, &[" slow", " lag", " delay", " gpu", " graphics card", " vram", " memory", " picture"]) {
        "The first sentence plays while the next is being made, and spoken lines are kept so replays are instant. Chatterbox needs about 4 GB of \
         graphics memory beside the AI model; if that is tight, the built-in voice runs on the processor instead. The voice goes first on the card: \
         pictures being drawn wait for a line to finish."
    } else if has(t, &[" stop", " interrupt", " cut ", " quiet", " mute", " turn off", " switch off", " disable"]) {
        "Start typing and the person stops talking (Stop them talking as soon as I start typing, in Options > Voice and sound). To silence them \
         altogether pick No voice there, or untick just the parts you want quiet: Chats, Meetings, Press conferences, Assistant, Kickfeed, \
         and under Match day Team talks, Touchline and Bench."
    } else {
        "Options > Voice and sound turns the voice on: people read their lines aloud in chats, meetings, press conferences, team talks, on the \
         touchline and the bench, I answer aloud, and Kickfeed posts can be read out; each has its own switch, plus Short lines only. Pick the built-in \
         voice (light, runs on the processor), Chatterbox (emotion, best on an NVIDIA card or Apple silicon) or your own speech server; the game \
         checks your PC and suggests one, downloads it and runs it on this PC. The words always stay on screen, the voice never changes what happens, \
         rooms sound like where you are, the phone sounds like a phone, and the ♪ by a line plays it again."
    };
    let mut r = Reply::new(Intent::Help, text);
    if !input && has(t, &[" developer studio", " dev studio", " test"]) && can_open(screens, "devstudio") {
        r = r.button("Open the Developer Studio", open_action("devstudio"));
    }
    Some(r.button("Open Options", open_action("options")))
}

fn cadence_words(c: agenda::Cadence) -> String {
    const DAYS: [&str; 7] = ["Monday", "Tuesday", "Wednesday", "Thursday", "Friday", "Saturday", "Sunday"];
    match c {
        agenda::Cadence::Weekly { weekday } => format!("every {}", DAYS[usize::from(weekday.min(6))]),
        agenda::Cadence::WeeklyIfQuiet { weekday } => format!("{} if quiet for 7 days", DAYS[usize::from(weekday.min(6))]),
        agenda::Cadence::Fortnightly { weekday } => format!("every other {}", DAYS[usize::from(weekday.min(6))]),
        agenda::Cadence::TwiceMonthly => "twice a month".into(),
        agenda::Cadence::Monthly => "monthly".into(),
        agenda::Cadence::PreMatch => "the day before each match (-1MD)".into(),
        agenda::Cadence::MatchPrep => "1–2 days before each match (-2/-1MD)".into(),
        agenda::Cadence::PostMatch => "the day after each match (+1MD)".into(),
        agenda::Cadence::PostMatchReview => "the day after each match (+1MD review)".into(),
        agenda::Cadence::MatchDay => "on match days".into(),
        agenda::Cadence::Milestones => "at key season & signing milestones".into(),
    }
}

// ------------------------------------------------------------------ travel

/// A place in the home town named in the request.
fn find_place(t: &str) -> Option<agenda::Place> {
    use agenda::Place as P;
    let pairs: &[(&[&str], P)] = &[
        (&[" training ground", " training pitch", " training centre", " training center"], P::TrainingGround),
        (&[" academy", " youth teams"], P::Academy),
        (&[" boardroom", " board room"], P::Boardroom),
        (&[" press room", " media room"], P::PressRoom),
        (&[" office"], P::Office),
        (&[" stadium", " the ground", " our ground"], P::Stadium),
        (&[" hotel"], P::Hotel),
        (&[" home", " my house"], P::Home),
    ];
    pairs.iter().find(|(w, _)| has(t, w)).map(|(_, p)| *p)
}

fn where_text(world: &World, career: &Career, v: &agenda::AgendaView) -> String {
    let place = v.places.iter().find(|p| p.place == v.now.place && p.here_town).map(|p| p.title).unwrap_or("club office");
    let mut text = if v.town == v.home_town {
        format!("It's {} and you're at the {}.", v.clock, place.to_lowercase())
    } else {
        format!("It's {} and you're at the {} in {}.", v.clock, place.to_lowercase(), v.town)
    };
    match &v.coming_up {
        Some((t, what)) => text.push_str(&format!(" Next: {what} at {t}.")),
        None => text.push_str(" Nothing else in the diary today."),
    }
    if let Some(t) = &v.tonight {
        text.push_str(&format!(" You're staying in {t} tonight."));
    }
    let _ = (world, career);
    text
}

/// Where am I, take me to the training ground, how far is X, when do we travel.
fn travel_help(world: &World, career: &mut Career, t: &str, screens: &[Screen]) -> Option<Reply> {
    let asks_where = has(t, &[" where am i", " where am i now", " what time is it", " what's the time", " whats the time", " my location"]);
    let asks_next = has(t, &[" what's next", " whats next", " what is next", " next event", " next appointment", " what now"]);
    let go_verb =
        has(t, &[" take me to", " go to the", " go to ", " head to", " drive to", " travel to", " get me to", " walk to", " go home", " head home", " visit "]);
    let how_far = has(t, &[" how far", " how long to", " how long does it take", " how long will it take", " journey to", " distance to", " travel time"]);
    let plans = has(
        t,
        &[
            " when do we travel",
            " when do we leave",
            " travel plans",
            " travel arrangements",
            " when are we leaving",
            " trips",
            " away trip",
            " where are we staying",
            " hotel",
        ],
    );
    if !(asks_where || asks_next || go_verb || how_far || plans) {
        return None;
    }
    if !career.seat.at_club() || career.seat.person.is_some() {
        return Some(Reply::new(Intent::Travel, "Your diary isn't something I keep in this job."));
    }
    let schedule_button = |r: Reply| if can_open(screens, "schedule") { r.button("Open Schedule", open_action("schedule")) } else { r };
    let named_club = match find_named(world, career, t) {
        Some(Named::Club(c)) if c != career.club_id => Some(c),
        _ => None,
    };
    if how_far {
        if let Some(c) = named_club {
            let here = agenda::town(world, career);
            let there = super::travel::club_spot(world, c);
            let j = super::travel::journey(&here, &there);
            let name = world.club(c).map(|x| x.name.clone()).unwrap_or_default();
            let text = if j.km == 0 {
                format!("{name} are just across town, about {} away.", super::travel::duration(j.minutes))
            } else {
                format!("{name} are in {}, about {} km away: {} {} door to door.", there.town, j.km, super::travel::duration(j.minutes), j.mode.word())
            };
            return Some(Reply::new(Intent::Travel, text).button(format!("Go to {name} now"), Action::Ask { text: format!("travel to {name}") }));
        }
        if let Some(p) = find_place(t) {
            let (m, _) = agenda::route(world, career, None, p);
            return Some(Reply::new(Intent::Travel, format!("The {} is {} from here.", p.title().to_lowercase(), super::travel::duration(m))));
        }
    }
    if go_verb {
        if let Some(c) = named_club {
            let mut r = match agenda::visit_club(world, career, c) {
                Ok(text) => Reply::new(Intent::Travel, text),
                Err(e) => schedule_button(Reply::new(Intent::Travel, e)),
            };
            r.changed = true;
            return Some(r);
        }
        if let Some(p) = find_place(t) {
            let mut r = match agenda::go(world, career, p) {
                Ok(text) => Reply::new(Intent::Travel, text),
                Err(e) => Reply::new(Intent::Travel, e),
            };
            r.changed = true;
            return Some(r);
        }
        if !how_far && !plans {
            return Some(schedule_button(Reply::new(
                Intent::Travel,
                "Where to? I can take you to the office, the training ground, the academy, the boardroom, the press room, the stadium, home, or another club's ground.",
            )));
        }
    }
    if plans {
        let v = agenda::view(world, career);
        let trips: Vec<String> = v
            .today
            .iter()
            .chain(v.upcoming.iter())
            .filter(|e| e.entry.status == agenda::Status::Planned && matches!(e.entry.kind, agenda::Kind::Travel | agenda::Kind::Trip))
            .take(6)
            .map(|e| {
                let to = e.entry.outcome.clone().unwrap_or_else(|| e.title.to_string());
                format!("\n• {} {}: {} {}", short_date(e.entry.date), e.entry.slot.title().to_lowercase(), e.title, to.trim_end_matches('.').to_lowercase())
            })
            .collect();
        let mut text = if trips.is_empty() {
            "No trips arranged. Away games close enough to reach on the day need no hotel; I book the night before for the long ones.".to_string()
        } else {
            format!("Travel arranged:{}", trips.join(""))
        };
        if let Some(t) = &v.tonight {
            text.push_str(&format!("\nTonight you're staying in {t}."));
        }
        return Some(schedule_button(Reply::new(Intent::Travel, text)));
    }
    let v = agenda::view(world, career);
    let mut r = Reply::new(Intent::Travel, where_text(world, career, &v));
    if v.coming_up.is_some() {
        r = r.button("Go there now", Action::Continue);
    }
    Some(schedule_button(r))
}

/// Puts a note in the player's diary: a reminder that stops the game on the day.
pub fn book(career: &mut Career, date: Date, what: &str) -> Result<u32, String> {
    schedule::add_reminder(career, date, what, true)
}

fn slot_word(t: &str) -> Option<agenda::Slot> {
    if t.contains(" morning") {
        Some(agenda::Slot::Morning)
    } else if t.contains(" afternoon") {
        Some(agenda::Slot::Afternoon)
    } else if has(t, &[" evening", " tonight"]) {
        Some(agenda::Slot::Evening)
    } else {
        None
    }
}

fn slot_text(s: agenda::Slot) -> &'static str {
    match s {
        agenda::Slot::Morning => "morning",
        agenda::Slot::Afternoon => "afternoon",
        agenda::Slot::Evening => "evening",
    }
}

/// Books a meeting (or a training visit) in the day planner. Without a date it
/// takes the first suitable slot; with one it tries that day's slots. Seats
/// without a planner, and one-to-ones with players, get a diary note instead.
fn meeting(world: &World, career: &mut Career, raw: &str, t: &str, screens: &[Screen]) -> Reply {
    use agenda::Kind as K;
    let who = match find_named(world, career, t) {
        Some(Named::Person(w)) => Some(w),
        _ => find_role(world, career, t),
    };
    let kind = if has(t, &[" press conference", " the press", " presser", " journalists"]) {
        Some(K::PressConference)
    } else if has(t, &[" board meeting", " the board", " with the owner", " chairman"]) || matches!(who, Some(Who::Owner(_))) {
        Some(K::BoardMeeting)
    } else if has(t, &[" team meeting", " squad meeting", " the squad", " the players", " the team", " dressing room"]) {
        Some(K::TeamMeeting)
    } else if has(t, &[" training visit", " watch training", " attend training", " training session", " go to training", " visit training"]) {
        Some(K::Training)
    } else if has(t, &[" academy", " youth teams"]) {
        Some(K::Academy)
    } else if has(t, &[" staff meeting", " club meeting", " the staff", " the coaches", " coaching staff"]) || matches!(who, Some(Who::Staff(_))) {
        Some(K::ClubMeeting)
    } else {
        None
    };
    let title = match (kind, who) {
        (_, Some(w @ Who::Player(_))) | (None, Some(w)) => format!("Meeting with {}", talk::name(world, career, w)),
        (Some(k), _) => k.title().to_string(),
        (None, None) => "Meeting".into(),
    };
    let planner = career.seat.at_club() && career.seat.person.is_none();
    let Some(kind) = kind.filter(|_| planner && !matches!(who, Some(Who::Player(_)))) else {
        return remind(career, raw, Some(title));
    };
    let urgent = has(t, &[" urgent", " asap", " right away", " emergency", " as soon as possible", " immediately"]);
    let invitees = match who {
        Some(w) if kind == K::ClubMeeting => {
            if agenda::candidates(world, career, kind).iter().any(|c| c.who == w) {
                Some(vec![w])
            } else {
                None
            }
        }
        _ => None,
    };
    let words: Vec<String> = raw.split_whitespace().map(|w| normal(w).trim().to_string()).collect();
    let refs: Vec<&str> = words.iter().map(|s| s.as_str()).collect();
    let next_match = career.next_fixture().map(|f| f.date);
    let date = find_date(&refs, career.date, next_match).map(|d| d.0);
    let want = slot_word(t);
    let options: Vec<(Date, agenda::Slot)> = match date {
        Some(d) => {
            let slots: Vec<agenda::Slot> = match want {
                Some(s) => vec![s],
                None => agenda::Slot::ALL.to_vec(),
            };
            slots.into_iter().map(|s| (d, s)).collect()
        }
        None => agenda::suggest(career, kind, urgent, 1),
    };
    let mut why = None;
    for (d, slot) in options {
        match agenda::check(career, d, slot, kind, urgent) {
            Ok(()) => {
                let b = agenda::Booking { kind, date: d, slot, invitees: invitees.clone(), urgent, auto: false, club: None, minute: None, now: false };
                return match agenda::book(world, career, b) {
                    Ok(_) => {
                        let with = invitees.as_ref().and_then(|v| v.first()).map(|w| format!(" with {}", talk::name(world, career, *w))).unwrap_or_default();
                        let mut r = Reply::new(
                            Intent::Remind,
                            format!(
                                "Booked: {}{with}, {} {}{}. It's in your planner.",
                                kind.title().to_lowercase().replacen("attend", "attending", 1),
                                short_date(d),
                                slot_text(slot),
                                if urgent { ", called as urgent" } else { "" }
                            ),
                        );
                        r.changed = true;
                        if can_open(screens, "schedule") {
                            r = r.button("Open Schedule", open_action("schedule"));
                        }
                        r
                    }
                    Err(e) => Reply::new(Intent::Remind, e),
                };
            }
            Err(e) => why = why.or(Some(e)),
        }
    }
    let mut r = Reply::new(Intent::Remind, format!("I couldn't book that: {}", why.unwrap_or_else(|| "there's no free slot in the next two months.".into())));
    for (d, slot) in agenda::suggest(career, kind, urgent, 3) {
        r = r.button(
            format!("{} {}", short_date(d), slot_text(slot)),
            Action::Ask { text: format!("arrange a {} on {} {}{}", kind.title().to_lowercase(), d, slot_text(slot), if urgent { " urgent" } else { "" }) },
        );
    }
    if !urgent && kind != K::Training && kind != K::Academy {
        r = r.button("Call it as urgent", Action::Ask { text: format!("{raw} urgent") });
    }
    r
}

fn remind(career: &mut Career, raw: &str, meeting: Option<String>) -> Reply {
    let words: Vec<&str> = raw.split_whitespace().collect();
    let lower: Vec<String> = words.iter().map(|w| normal(w).trim().to_string()).collect();
    let lower_refs: Vec<&str> = lower.iter().map(|s| s.as_str()).collect();
    let next_match = career.next_fixture().map(|f| f.date);
    let Some((date, a, b)) = find_date(&lower_refs, career.date, next_match) else {
        return Reply::new(Intent::Remind, "When for? Try \"remind me on Friday to call the physio\" or \"in 3 days\".")
            .button("Tomorrow", Action::Ask { text: format!("{raw} tomorrow") })
            .button("Before the next match", Action::Ask { text: format!("{raw} before the next match") });
    };
    let what = match meeting {
        Some(m) => m,
        None => {
            // The words after "to", "about" or "that", without the date.
            let start = lower_refs.iter().position(|w| *w == "to" || *w == "about" || *w == "that").map(|i| i + 1).unwrap_or(0);
            let mut kept: Vec<&str> = vec![];
            for (i, w) in words.iter().enumerate().skip(start) {
                if i < a || i >= b {
                    kept.push(w);
                }
            }
            let mut s = kept.join(" ").trim_matches(|c: char| c == '.' || c == '!' || c == '?' || c == ',').trim().replace('@', "");
            if start == 0 || s.is_empty() {
                s = "Reminder from your assistant".into();
            }
            capital(&s)
        }
    };
    if date > career.season.league_end.add_days(60) {
        return Reply::new(Intent::Remind, "That's beyond this season's calendar. Pick a date before the summer.");
    }
    match book(career, date, &what) {
        Ok(_) => {
            let mut r = Reply::new(Intent::Remind, format!("Done. \"{what}\" is in your diary for {}, and the game will stop that morning.", short_date(date)));
            r.changed = true;
            r.button("Open Calendar", open_action("calendar"))
        }
        Err(e) => Reply::new(Intent::Remind, e),
    }
}

/// Clubs named in the request, longest names first; a name inside a longer
/// one that was also named ("City" in "Bristol City") does not count.
fn clubs_named(world: &World, t: &str) -> Vec<Id> {
    let mut found: Vec<(String, Id)> = Vec::new();
    for c in &world.clubs {
        for n in [&c.name, &c.short_name] {
            if (n == &c.name || n.len() > 4) && contains_name(t, n) && !found.iter().any(|(_, id)| *id == c.id) {
                found.push((normal(n), c.id));
            }
        }
    }
    found.sort_by(|a, b| b.0.len().cmp(&a.0.len()));
    let mut out: Vec<(String, Id)> = Vec::new();
    for (n, id) in found {
        if !out.iter().any(|(m, _)| m.contains(n.trim())) {
            out.push((n, id));
        }
    }
    out.into_iter().map(|(_, id)| id).collect()
}

/// "What was the score in Chelsea v Arsenal?", "How did Leeds get on?":
/// the latest meeting (or match) from the game's own results, or the next one
/// when none has been played.
fn match_answer(world: &World, career: &Career, t: &str) -> Option<Reply> {
    if !has(
        t,
        &[
            " score",
            " result",
            " how did",
            " get on",
            " what happened",
            " who won",
            " who scored",
            " match details",
            " match stats",
            " when do ",
            " when is ",
            " when are ",
        ],
    ) {
        return None;
    }
    let clubs = clubs_named(world, t);
    let (a, b) = match clubs.as_slice() {
        [] => return None,
        [a] => (*a, None),
        [a, b, ..] => (*a, Some(*b)),
    };
    let involved = |f: &super::Fixture| (f.home == a || f.away == a) && b.is_none_or(|b| f.home == b || f.away == b);
    let mut fx: Vec<&super::Fixture> = career.season.fixtures.iter().filter(|f| involved(f)).collect();
    fx.sort_by_key(|f| (f.date, f.ko()));
    let ahead = has(t, &[" when do ", " when is ", " when are ", " next "]);
    let f = if ahead {
        fx.iter().find(|f| f.result.is_none()).or_else(|| fx.iter().rev().find(|f| f.result.is_some()))
    } else {
        fx.iter().rev().find(|f| f.result.is_some()).or_else(|| fx.iter().find(|f| f.result.is_none()))
    }?;
    let text = format!(
        "{}. Click the score on Fixtures (Whole league tab for any league) for the full match details.",
        super::matchinfo::summary_line(world, career, f)
    );
    Some(Reply::new(Intent::Status, text).button("Open Fixtures", Action::Open { screen: "fixtures".into() }))
}

fn status(world: &World, career: &Career, t: &str) -> Option<Reply> {
    let h = view::header(world, career);
    if let Some(r) = match_answer(world, career, t) {
        return Some(r);
    }
    if has(
        t,
        &[
            " kick-off time",
            " kick off time",
            " kickoff time",
            " time is kick",
            " time do we kick",
            " tv pick",
            " on tv",
            " moved for tv",
            " fixture moved",
            " match moved",
            " game moved",
            " been moved to",
        ],
    ) {
        let mut text =
            "League kick-off times are set by the league for the broadcasters about five weeks ahead. Until then a match shows its usual time with TBC. \
The most attractive games move to Friday night, Saturday lunchtime or evening, Sunday or Monday; each league has its own pattern (Saturday 3pm in England, \
half past three in Germany, a game in almost every slot in Spain and Italy). Clubs always get two clear days between matches, so a side playing on Thursday \
night abroad plays on Sunday, and on the final day every match in a league kicks off at once. You get an inbox message when your match moves."
                .to_string();
        if let Some(f) = h.next_fixture.as_ref() {
            let opp = if f.home_id == career.club_id { &f.away } else { &f.home };
            text.push_str(&format!(
                " Next: {opp} on {}, kick-off {}{}.",
                short_date(f.date),
                f.kickoff,
                if f.kickoff_set { "" } else { " (still to be confirmed)" }
            ));
        }
        return Some(Reply::new(Intent::Status, text).button("Open Fixtures", Action::Open { screen: "fixtures".into() }));
    }
    if has(t, &[" next match", " next game", " next fixture", " who do we play", " who are we playing", " when do we play", " opponent"]) {
        let Some(f) = h.next_fixture else {
            return Some(Reply::new(Intent::Status, "There are no more fixtures this season."));
        };
        let home = f.home_id == career.club_id;
        let opp = if home { &f.away } else { &f.home };
        let ha = if home {
            "at home"
        } else if f.neutral {
            "at a neutral ground"
        } else {
            "away"
        };
        let days = career.date.days_until(f.date);
        let when = match days {
            0 => "today".to_string(),
            1 => "tomorrow".to_string(),
            n => format!("in {n} days ({})", short_date(f.date)),
        };
        let ko = if f.kickoff_set {
            format!(", kick-off {}", f.kickoff)
        } else {
            format!(", kick-off {} to be confirmed (the broadcasters pick their matches about five weeks ahead)", f.kickoff)
        };
        let r = Reply::new(Intent::Status, format!("{opp}, {ha}, {} {when}{ko}.", f.competition))
            .button("Opponent's page", Action::Club { id: if home { f.away_id } else { f.home_id } });
        return Some(r);
    }
    if career.seat.at_club()
        && has(
            t,
            &[
                " objective",
                " job security",
                " my job safe",
                " get sacked",
                " be sacked",
                " the sack",
                " ultimatum",
                " board confidence",
                " board think",
                " board happy",
            ],
        )
    {
        return Some(Reply::new(Intent::Status, super::board::summary(world, career)).button("Open Board", open_action("board")));
    }
    if has(t, &[" where are we", " league position", " position", " how are we doing", " standing"]) {
        let text = match h.position {
            Some(p) if h.played > 0 => format!(
                "{} in the {} with {} points from {} games. The board expects {}, and their confidence is {}%.",
                ordinal(p as u32),
                h.competition,
                h.points,
                h.played,
                ordinal(h.expected_position as u32),
                h.board_confidence.round()
            ),
            _ => format!("The season hasn't started. The board expects {} in the {}.", ordinal(h.expected_position as u32), h.competition),
        };
        return Some(Reply::new(Intent::Status, text).button("Open Tables and stats", open_action("tables")));
    }
    if has(t, &[" balance", " how much money", " bank", " finances", " in the bank", " can we afford"]) {
        let text = format!("The club has {} in the bank.", money(h.balance));
        return Some(Reply::new(Intent::Status, text).button("Open Club", open_action("club")));
    }
    if has(t, &[" injured", " injuries", " who is hurt", " who's hurt", " suspended", " suspensions", " unavailable"]) {
        let mut out = vec![];
        for p in world.squad(career.club_id) {
            if let Some(s) = career.players.get(&p.id) {
                if s.injury_days > 0 {
                    out.push(format!("{} (injured, about {} days)", p.person.full_name(), s.injury_days));
                } else if s.bans_left(None) > 0 {
                    out.push(format!("{} (suspended, {} more)", p.person.full_name(), s.bans_left(None)));
                }
            }
        }
        let text = if out.is_empty() {
            "Everyone is available.".to_string()
        } else {
            format!("Unavailable: {}. The physio can tell you more about each one.", out.join(", "))
        };
        return Some(Reply::new(Intent::Status, text));
    }
    if has(t, &[" intake", " academy players", " youngsters", " youth players", " head of youth"]) {
        let v = super::academy::view(world, career);
        let head = v.head.as_ref().map(|s| format!("{} runs the academy", s.name)).unwrap_or_else(|| "Nobody coaches the academy".into());
        let preview = v.preview_label.as_ref().map(|g| format!(" His preview of this year's group: {}.", g.to_lowercase())).unwrap_or_default();
        let text = format!(
            "{head}, with {} youngsters. The next intake preview is {} and intake day is {}.{preview}",
            v.players.len(),
            short_date(v.next_preview),
            short_date(v.next_intake),
        );
        return Some(Reply::new(Intent::Status, text).button("Open Youth academy", open_action("academy")));
    }
    if has(t, &[" window", " deadline"]) {
        let text = if h.window_open { "The transfer window is open." } else { "The transfer window is shut." };
        return Some(Reply::new(Intent::Status, text));
    }
    None
}

fn ordinal(n: u32) -> String {
    let s = match (n % 10, n % 100) {
        (1, x) if x != 11 => "st",
        (2, x) if x != 12 => "nd",
        (3, x) if x != 13 => "rd",
        _ => "th",
    };
    format!("{n}{s}")
}

fn money(v: i64) -> String {
    let a = v.unsigned_abs() as f64;
    let sign = if v < 0 { "-" } else { "" };
    if a >= 1e6 {
        format!("{sign}£{:.1}m", a / 1e6)
    } else if a >= 1e4 {
        format!("{sign}£{:.0}k", a / 1e3)
    } else {
        format!("{sign}£{a:.0}")
    }
}

/// What the club knows of a player's quality, in words: exact for its own
/// players and well-scouted ones, a range otherwise, and nothing about
/// potential until a scout has seen enough of him.
pub fn known_quality(world: &World, career: &Career, id: Id) -> String {
    let Some(p) = world.player(id) else { return String::new() };
    let (lo, hi, pot) = super::recruit::estimate(world, career, p);
    let k = super::recruit::knowledge(world, career, p);
    let ability = if lo == hi { format!("ability {lo}") } else { format!("ability somewhere between {lo} and {hi}") };
    let potential = match pot {
        Some((a, b)) if a == b => format!("potential {a}"),
        Some((a, b)) => format!("potential {a} to {b}"),
        None => "potential unknown (no scout has seen enough of him)".to_string(),
    };
    let own = p.club_id == Some(career.club_id);
    let source = if own {
        "our own player".to_string()
    } else if k >= super::recruit::KNOWN() {
        "well scouted".to_string()
    } else {
        format!(
            "the club knows him {}",
            if k >= 50 {
                "fairly well"
            } else if k >= 25 {
                "a little"
            } else {
                "barely"
            }
        )
    };
    format!("{ability}, {potential} ({source})")
}

fn lookup(world: &World, career: &Career, n: Named) -> Reply {
    match n {
        Named::Club(id) => {
            let name = world.club(id).map(|c| c.name.clone()).unwrap_or_default();
            Reply::new(Intent::Lookup, format!("Here's {name}.")).run(Action::Club { id })
        }
        Named::Person(who) => {
            let name = talk::name(world, career, who);
            let role = talk::role_text(world, career, who);
            let mut text = format!("{name} is a {role}.");
            if let Who::Player(id) = who {
                if world.player(id).is_some_and(|p| p.club_id == Some(career.club_id)) {
                    let mood = career.talk.mood(id);
                    let feel = match mood {
                        m if m >= 40 => "very happy",
                        m if m >= 10 => "content",
                        m if m > -10 => "settled",
                        m if m > -40 => "a bit unhappy",
                        _ => "unhappy",
                    };
                    text.push_str(&format!(" He seems {feel} at the moment."));
                    if let Some(b) = crate::career::dynamics::briefing(world, career, id) {
                        text.push_str(&format!(" In the dressing room he is {b}."));
                    }
                }
                if let Some(st) = crate::career::pds::view::known_line(world, career, id) {
                    text.push_str(&format!(" Right now: {st}."));
                }
                text.push_str(&format!(" What we know: {}.", known_quality(world, career, id)));
                return Reply::new(Intent::Lookup, text).button("Open profile", Action::Player { id });
            }
            let mut r = Reply::new(Intent::Lookup, text);
            r.buttons.extend(reach(world, career, who, &name));
            r
        }
    }
}

fn contact(world: &World, career: &Career, who: Who) -> Reply {
    let name = talk::name(world, career, who);
    let role = talk::role_text(world, career, who);
    let first = name.split(' ').next().unwrap_or(&name).to_string();
    if let Some(k) = talk_kind(world, career, who) {
        return Reply::new(Intent::Contact, format!("I've asked {first} to come and see you.")).run(Action::Talk { talk: k });
    }
    let mut r = Reply::new(Intent::Contact, format!("I'll get a message to {name} ({role})."));
    r.run.push(Action::Contact { who, name: name.clone() });
    r.button("Remind me tomorrow", Action::Ask { text: format!("remind me tomorrow to speak to {name}") })
}

/// An agent for a named player: your own players, or one you are signing.
fn agent_call(world: &World, career: &Career, player: Id) -> Reply {
    let Some(p) = world.player(player) else { return Reply::new(Intent::Contact, "I can't find that player.") };
    let name = p.person.full_name();
    let ours = p.club_id == Some(career.club_id) && p.loan.is_none();
    let dealing = career.market.deals.iter().any(|d| d.player_id == player && d.to == career.club_id && d.open());
    let Some(agent) = p.agent_id else {
        return Reply::new(Intent::Contact, format!("{name} has no agent and handles his own affairs."));
    };
    if !career.seat.trades() {
        return refuse(world, career, Domain::Contracts, "", &[], false);
    }
    if ours || dealing {
        let a = talk::name(world, career, Who::Agent(agent));
        return Reply::new(Intent::Contact, format!("Putting you through to {a}, {name}'s agent.")).run(Action::Talk { talk: Kind::Agent { player } });
    }
    Reply::new(Intent::Contact, format!("Agents only take calls about their own clients' clubs or a deal in progress. Start a move for {name} first."))
        .button("Open profile", Action::Player { id: player })
}

// ------------------------------------------------------------------ entry

/// Answers one request. `screens` is the menu: the screens the player can
/// open in this seat; the assistant never opens anything else.
pub fn handle(world: &World, career: &mut Career, text: &str, screens: &[Screen]) -> Reply {
    let screens = &registry(world, career, screens);
    let raw = text.trim();
    let t = normal(raw);
    if t.trim().is_empty() {
        return help(world, career);
    }
    if has(&t, &[" who is our manager", " who is the manager", " whos our manager", " whos the manager", " who manages us", " who am i"]) {
        let club = world.club(career.club_id).map(|c| c.name.as_str()).unwrap_or("the club");
        if career.seat.manager {
            return Reply::new(Intent::Chat, format!("You are the manager of {club}, boss."));
        }
        return Reply::new(Intent::Chat, format!("You are {}.", talk::user_title(world, career)));
    }
    if has(&t, MATCH_HELP) && has(&t, &[" how", " where", " what", " can i", " explain", " why", " do i"]) {
        return Reply::new(Intent::Help, MATCH_DAY_HELP);
    }
    if has(&t, PDS_HELP) && has(&t, &[" how", " what", " explain", " why", " tell me about", " do "]) && !has(&t, OPEN) {
        let mut r = Reply::new(Intent::Help, PDS_TEXT);
        if screens.iter().any(|s| s.key == "states") {
            r = r.button("Open Player states", Action::Open { screen: "states".into() });
        }
        return r;
    }

    if has(&t, CHATS_HELP) && has(&t, &[" how", " what", " explain", " why", " tell me about", " does ", " can i", " stop", " turn"]) && !has(&t, OPEN) {
        let mut r = Reply::new(Intent::Help, CHATS_TEXT);
        if screens.iter().any(|s| s.key == "devstudio") {
            r = r.button("Open Developer Studio", Action::Open { screen: "devstudio".into() });
        }
        return r;
    }
    if has(&t, STUDIO_HELP) && has(&t, &[" how", " what is", " explain", " why", " tell me about", " does ", " can i"]) && !has(&t, OPEN) {
        let mut r = Reply::new(Intent::Help, STUDIO_TEXT);
        if screens.iter().any(|s| s.key == "devstudio") {
            r = r.button("Open Developer Studio", Action::Open { screen: "devstudio".into() });
        }
        return r;
    }

    if has(&t, KICKFEED_HELP) && has(&t, &[" how", " what is", " explain", " why", " tell me about", " does "]) && !has(&t, OPEN) {
        let mut r = Reply::new(Intent::Help, KICKFEED_TEXT);
        if screens.iter().any(|s| s.key == "kickfeed") {
            r = r.button("Open Kickfeed", Action::Open { screen: "kickfeed".into() });
        }
        return r;
    }

    // Roles, chemistry, partnerships and Plan B; and "make us more compact".
    if let Some(r) = tactics_talk::help(world, career, &t, screens) {
        return r;
    }
    if let Some(r) = tactics_talk::tweak(world, career, &t, screens) {
        return r;
    }

    if has(&t, SCOUTING_HELP) && has(&t, &[" how", " what is", " what are", " explain", " why", " tell me about", " does ", " do i "]) && !has(&t, OPEN) {
        let mut r = Reply::new(Intent::Help, SCOUTING_TEXT);
        if screens.iter().any(|s| s.key == "recruitment") {
            r = r.button("Open Recruitment", Action::Open { screen: "recruitment".into() });
        }
        return r;
    }

    if has(&t, ANALYTICS_HELP) && has(&t, &[" how does", " how do", " what is", " what s", " explain", " tell me about", " what can"]) && !has(&t, OPEN) {
        let mut r = Reply::new(Intent::Help, ANALYTICS_TEXT);
        if can_open(screens, "an:dash") {
            r = r.button("Open the Analytics dashboard", Action::Open { screen: "an:dash".into() });
        }
        return r;
    }
    // "How is Saka's form?", "are we unlucky?": the analysts answer with numbers.
    if !has(&t, OPEN) && t.split_whitespace().count() > 2 && can_open(screens, "an:dash") && crate::career::statlab::hub::ask::is_question(raw) {
        let a = crate::career::statlab::hub::ask::ask(world, career, raw);
        let mut r = Reply::new(Intent::Lookup, a.text.clone()).button("See the charts in Analytics", Action::Open { screen: format!("an:dash|ask|{raw}") });
        if let Some((sec, tab, args)) = &a.open {
            r = r.button("Open the full analysis", Action::Open { screen: format!("an:{sec}|{tab}|{args}") });
        }
        return r;
    }

    let open_verb = has(&t, OPEN) || t.starts_with(" open") || has(&t, &[" can you open", " could you open", " let me see", " i want to see"]);
    let decide = has(&t, DECIDE);
    let domain = find_domain(&t);
    let contact_verb = has(
        &t,
        &[
            " contact",
            " call ",
            " phone",
            " ring ",
            " talk to",
            " speak to",
            " speak with",
            " talk with",
            " get hold of",
            " message ",
            " get in touch",
            " send for",
            " call in",
            " see me",
            " come and see",
            " chat with",
            " chat to",
            " set up a chat",
        ],
    );
    let wants_meeting =
        has(&t, &[" meeting", " appointment", " meet with", " meet ", " press conference", " training visit", " watch training", " attend training"])
            && has(&t, &[" arrange", " schedule", " book", " set up", " organise", " organize", " plan "]);

    if let Some(r) = faces_help(&t, screens) {
        return r;
    }
    if let Some(r) = motion_help(&t) {
        return r;
    }
    if let Some(r) = voice_help(&t, screens) {
        return r;
    }
    if let Some(r) = nov22::help(&t) {
        return r;
    }
    if let Some(r) = nov22b::help(&t) {
        return r;
    }
    if let Some(r) = euro_talk::help(&t) {
        return r;
    }
    if let Some(r) = studio_help(&t, screens) {
        return r;
    }

    // Jobs done once the player says yes: friendlies, the shortlist, moving
    // or calling off meetings.
    if let Some(r) = doing::jobs(world, career, raw, &t) {
        return r;
    }
    // Preferences the assistant keeps.
    if let Some(r) = preferences(career, raw, &t) {
        return r;
    }
    // "Why did we lose?", "why is he unhappy?": the game's own records.
    if let Some(r) = doing::why(world, career, &t) {
        return r;
    }

    // Errands that never need anyone's permission.
    if has(&t, &[" save the game", " save game", " save my game", " save the career", " save progress", " quick save", " quicksave"]) || t.trim() == "save" {
        return Reply::new(Intent::Save, "Saving the game now.").run(Action::Save);
    }
    if has(&t, &[" remind me", " set a reminder", " add a reminder", " reminder to", " reminder for", " note in my diary", " put in my diary"]) {
        return remind(career, raw, None);
    }
    if wants_meeting {
        return meeting(world, career, raw, &t, screens);
    }
    // How meetings and press conferences work.
    if let Some(r) = meetings_help(career, &t, screens) {
        return r;
    }
    // Getting about: "take me to the training ground", "where am I", "how far is Leeds".
    let moving = has(
        &t,
        &[" take me to", " drive to", " travel to", " head to", " go home", " head home", " walk to", " get me to", " visit ", " go to the ", " go to "],
    ) && (find_place(&t).is_some() || matches!(find_named(world, career, &t), Some(Named::Club(_))));
    if !contact_verb && (moving || find_screen(&t, screens).is_none() || has(&t, &[" where am i", " my location"])) {
        if let Some(r) = travel_help(world, career, &t, screens) {
            return r;
        }
    }

    // Opening a screen is always fine, even the tactics screen: what happens
    // there is the player's business.
    if open_verb {
        if let Some(key) = find_screen(&t, screens) {
            // The schedule lives on Home ("Your day") now.
            let key = if key == "schedule" && !can_open(screens, "schedule") {
                if can_open(screens, "home") {
                    "home".to_string()
                } else {
                    "calendar".to_string()
                }
            } else {
                key
            };
            if !can_open(screens, &key) {
                let label = screen_label(&key, screens);
                return Reply::new(Intent::Open, format!("{} isn't part of your job here, so there's no {} screen for you.", capital(&label), label));
            }
            let mut r = Reply::new(Intent::Open, opening_text(&key, screens)).run(open_action(&key));
            // "Open the tactics and pick the team for me": open it, decline the rest.
            if let Some(d) = domain.filter(|_| decide && has(&t, &[" and ", " then ", " also "])) {
                let rest = refuse(world, career, d, &t, screens, true);
                r.text = format!("{} {}", r.text, rest.text);
                r.buttons = rest.buttons;
                r.redirect = rest.redirect;
            }
            return r;
        }
        if let Some(n) = find_named(world, career, &t) {
            return lookup(world, career, n);
        }
    }

    if has(&t, &[" continue", " advance", " next day", " move on", " carry on", " skip ahead", " go forward", " sim ahead"]) && !decide {
        return Reply::new(Intent::Continue, "Moving on.").run(Action::Continue);
    }

    // Putting a call through.
    if contact_verb || has(&t, &[" agent"]) && has(&t, &["'s agent", " agent of", " agent for"]) {
        if has(&t, &[" agent"]) {
            if let Some(Named::Person(Who::Player(id))) = find_named(world, career, &t) {
                return agent_call(world, career, id);
            }
        }
        if has(&t, &[" the press", " journalists", " reporters", " press conference"]) {
            if career.seat.manager && !career.sacked {
                return Reply::new(Intent::Contact, "The reporters are on their way in.").run(Action::Talk { talk: Kind::Press { fixture: None } });
            }
            return Reply::new(Intent::Contact, "The manager speaks to the press for the club.");
        }
        let who = match find_named(world, career, &t) {
            Some(Named::Person(w)) => Some(w),
            _ => find_role(world, career, &t),
        };
        if let Some(w) = who {
            return contact(world, career, w);
        }
        if contact_verb && domain.is_none() {
            return Reply::new(Intent::Contact, "Who should I get hold of? Give me a name, or try \"call the physio\".");
        }
    }

    // Questions about someone's training go to the coaches.
    if domain == Some(Domain::Training) && !decide {
        if let Some(Named::Person(w)) = find_named(world, career, &t) {
            let coach = staff_in(world, career, &[StaffRole::Coach, StaffRole::AssistantManager, StaffRole::Manager]);
            if let Some(c) = coach {
                let name = talk::name(world, career, c);
                let who = talk::name(world, career, w);
                let mut r = Reply::new(Intent::Refused, format!("{name} sees {who} on the training ground every day and will know far better than me."));
                r.buttons.extend(reach(world, career, c, &name));
                r.redirect = Some(Redirect { topic: "training".into(), who: Some(c), role: talk::role_text(world, career, c), name });
                return r;
            }
        }
    }

    // Football decisions belong to someone.
    if let Some(d) = domain {
        if decide || has(&t, &[" can you", " could you", " will you", " would you", " please"]) {
            return refuse(world, career, d, &t, screens, false);
        }
    }

    if let Some(r) = status(world, career, &t) {
        return r;
    }

    if has(&t, &[" news", " headlines", " papers", " what's happening", " what is happening", " catch me up", " rumour", " gossip"]) {
        return news(world, career, screens);
    }
    if has(&t, &[" inbox", " my mail", " messages", " emails", " any mail"]) {
        return inbox(career, screens);
    }
    if let Some(r) = early::help(career, &t, screens) {
        return r;
    }
    if let Some(r) = routines_help(career, &t, screens) {
        return r;
    }
    if has(&t, &[" schedule", " diary", " agenda", " calendar", " what's on", " what is on", " coming up", " this week", " upcoming", " plans "]) {
        return agenda(world, career, &t, screens);
    }

    if has(&t, &[" who is", " who's", " tell me about", " what about", " how is", " how's", " look up", " find "]) || t.contains('@') {
        if let Some(n) = find_named(world, career, &t) {
            return lookup(world, career, n);
        }
    }
    if let Some(key) = find_screen(&t, screens).filter(|_| t.split_whitespace().count() <= 3) {
        if can_open(screens, &key) {
            return Reply::new(Intent::Open, opening_text(&key, screens)).run(open_action(&key));
        }
    }
    if let Some(r) = small_talk(world, career, &t) {
        return r;
    }
    if has(&t, &[" help", " what can you do", " hello ", " hi ", " hey ", " morning", " afternoon", " evening", " thanks", " thank you"]) {
        let mut r = help(world, career);
        if has(&t, &[" thanks", " thank you"]) {
            r.text = "Any time.".into();
            r.buttons.clear();
        }
        return r;
    }
    let mut r = Reply::new(
        Intent::Unknown,
        "Sorry, I didn't follow that. I can open screens, save, sum up the news or inbox, check your diary, set reminders and put you in touch with people.",
    );
    r.buttons = help(world, career).buttons;
    r
}

/// "Remember that...", "forget...", "what do you remember?" with AI off.
fn preferences(career: &mut Career, raw: &str, t: &str) -> Option<Reply> {
    if has(t, &[" what do you remember", " what have you remembered", " my preferences", " what do you know about me"]) {
        let n = &career.assistant.notes;
        return Some(Reply::new(
            Intent::Help,
            if n.is_empty() {
                "Nothing yet. Tell me \"remember that...\" and I'll keep it in mind.".to_string()
            } else {
                format!("I keep in mind: {}.", n.join("; "))
            },
        ));
    }
    let lower = raw.trim().to_lowercase();
    for lead in ["please remember that ", "remember that ", "remember: ", "please remember ", "remember "] {
        if let Some(rest) = lower.strip_prefix(lead) {
            if rest.starts_with("me") || rest.len() < 3 {
                return None;
            }
            let note = &raw.trim()[lead.len()..];
            return Some(if doing::remember(career, note) {
                let mut r = Reply::new(Intent::Help, "Noted. I'll keep that in mind.");
                r.changed = true;
                r
            } else {
                Reply::new(Intent::Help, "I already have that.")
            });
        }
    }
    for lead in ["forget that ", "forget about ", "stop remembering ", "forget "] {
        if let Some(rest) = lower.strip_prefix(lead) {
            let n = doing::forget(career, rest);
            let mut r = Reply::new(Intent::Help, if n > 0 { "Done, I've dropped that." } else { "I don't have anything like that noted." });
            r.changed = n > 0;
            return Some(r);
        }
    }
    None
}

/// A few friendly answers for chat that isn't a request, when no AI is on.
fn small_talk(world: &World, career: &Career, t: &str) -> Option<Reply> {
    let h = view::header(world, career);
    if has(t, &[" how are you", " how's it going", " hows it going", " how are things", " you alright", " you ok", " how do you do", " how's your day"]) {
        let mood = match h.position {
            Some(p) if h.played > 0 && p <= h.expected_position => "Busy, but the mood around the place is good.",
            Some(_) if h.played > 0 => "Busy. Results have the corridors a bit tense, if I'm honest.",
            _ => "Busy getting everything ready for the season.",
        };
        return Some(Reply::new(Intent::Help, format!("Very well, thank you. {mood} What can I do for you?")));
    }
    if has(t, &[" who are you", " what are you", " your name", " what do you do"]) {
        return Some(help(world, career));
    }
    if has(t, &[" good job", " well done", " nice one", " cheers", " great work"]) {
        return Some(Reply::new(Intent::Help, "Thank you. Just shout if you need anything else."));
    }
    None
}

/// A short greeting with what needs attention today, led by what the
/// assistant's persona cares about most.
pub fn briefing(world: &World, career: &Career) -> Reply {
    let facts = doing::briefing_facts(world, career);
    let text = doing::briefing_text(career, &facts);
    help(world, career).buttons.into_iter().fold(Reply::new(Intent::Help, text), |r, b| r.button(b.label, b.action))
}

// ------------------------------------------------------------- with AI on

/// Every person and club named in the request, longest names first, people
/// at the career's club before others with the same name. At most `max`.
fn find_all_named(world: &World, career: &Career, t: &str, max: usize) -> Vec<Named> {
    let club = career.club_id;
    let mut hits: Vec<(usize, bool, String, Named)> = Vec::new();
    let mut consider = |name: String, ours: bool, n: Named| {
        if contains_name(t, &name) {
            hits.push((name.len(), ours, normal(&name), n));
        }
    };
    for p in &world.players {
        consider(p.person.full_name(), p.club_id == Some(club), Named::Person(Who::Player(p.id)));
    }
    for s in &world.staff {
        consider(s.person.full_name(), s.club_id == Some(club), Named::Person(Who::Staff(s.id)));
    }
    for a in &world.agents {
        consider(a.person.full_name(), false, Named::Person(Who::Agent(a.id)));
    }
    for j in &world.journalists {
        consider(j.person.full_name(), false, Named::Person(Who::Journalist(j.id)));
    }
    for o in &world.owners {
        consider(o.person.full_name(), world.club(club).is_some_and(|c| c.owner_id == o.id), Named::Person(Who::Owner(o.id)));
    }
    for c in &world.clubs {
        consider(c.name.clone(), c.id == club, Named::Club(c.id));
    }
    hits.sort_by(|a, b| b.0.cmp(&a.0).then(b.1.cmp(&a.1)));
    let mut out: Vec<(String, Named)> = Vec::new();
    for (_, _, name, n) in hits {
        // "Harrow United" inside "Harrow United Reserves", or the same name twice.
        if out.iter().any(|(longer, _)| longer.contains(&name)) {
            continue;
        }
        out.push((name, n));
        if out.len() >= max {
            break;
        }
    }
    if out.is_empty() {
        if let Some(n) = find_named(world, career, t) {
            return vec![n];
        }
    }
    out.into_iter().map(|(_, n)| n).collect()
}

/// One line about a person or club, holding only what the career's club knows.
fn known_line(world: &World, career: &Career, n: Named) -> String {
    match n {
        Named::Club(id) => {
            let Some(c) = world.club(id) else { return String::new() };
            let league = world.competition(c.competition_id).map(|x| x.name.clone()).unwrap_or_default();
            let table = career.table(c.competition_id);
            let pos = table.iter().position(|r| r.club_id == id).filter(|_| table.iter().any(|r| r.played > 0));
            let pos = pos.map(|p| format!(", {} in the table", ordinal(p as u32 + 1))).unwrap_or_default();
            let ground = world.stadium(c.stadium_id).map(|s| format!(", ground {} ({} seats)", s.name, s.capacity)).unwrap_or_default();
            format!("- {}: club from {}, founded {}, plays in {league}{pos}{ground}.", c.name, c.town, c.founded)
        }
        Named::Person(who) => {
            let name = talk::name(world, career, who);
            let role = talk::role_text(world, career, who);
            match who {
                Who::Player(id) => {
                    let Some(p) = world.player(id) else { return String::new() };
                    let mut line = format!(
                        "- {name}: {role}, {} years old, {}. {}.",
                        world.age(&p.person),
                        p.person.nationality,
                        capital(&known_quality(world, career, id))
                    );
                    if p.club_id == Some(career.club_id) {
                        if let Some(st) = career.players.get(&id) {
                            line.push_str(&format!(" This season: {} games, {} goals, {} assists.", st.apps, st.goals, st.assists));
                            if st.injury_days > 0 {
                                line.push_str(&format!(" Injured, about {} days out.", st.injury_days));
                            }
                        }
                        line.push_str(&format!(" Mood {}.", career.talk.mood(id)));
                    }
                    if let Some(st) = crate::career::pds::view::known_line(world, career, id) {
                        line.push_str(&format!(" Known states: {st}."));
                    }
                    line.push_str(&lately(career, who));
                    line
                }
                _ => format!("- {name}: {role}.{}", lately(career, who)),
            }
        }
    }
}

/// What the player has heard about someone lately and where they stand.
fn lately(career: &Career, who: Who) -> String {
    let mut out = String::new();
    let acts: Vec<String> = crate::talk::life::known_lately(career, who, 21).iter().map(|a| a.note.clone()).collect();
    if !acts.is_empty() {
        out.push_str(&format!(" Heard lately: {}.", acts.join("; ")));
    }
    if let Some(s) = crate::talk::initiative::standing(career, who) {
        out.push_str(&format!(" Towards the player: {s}."));
    }
    out
}

/// What the assistant can see: the club's own view of the game today. Facts
/// the club hasn't learned (another club's player's potential, say) are not
/// in here, so the model cannot leak them.
pub fn club_knowledge(world: &World, career: &Career, text: &str) -> Vec<String> {
    let h = view::header(world, career);
    let mut out = vec![];
    let title = talk::user_title(world, career);
    if career.seat.manager {
        out.push(format!(
            "- {} You are speaking directly to {title}. They ARE the manager of {} — always address them as \"you\" (never third person, never \"he/she is the manager\").",
            talk::whereabouts::now_clock_line(world, career),
            h.club
        ));
    } else {
        out.push(format!(
            "- {} You are speaking directly to {title}. Always address them as \"you\".",
            talk::whereabouts::now_clock_line(world, career),
        ));
    }
    if let Some(sched) = talk::whereabouts::today_schedule_summary(world, career) {
        out.push(format!("- {sched}"));
    }
    out.push(match h.position {
        Some(p) if h.played > 0 => format!("- {} are {} in the {} with {} points from {} games.", h.club, ordinal(p as u32), h.competition, h.points, h.played),
        _ => format!("- The {} season hasn't started for {}.", h.competition, h.club),
    });
    out.push(format!(
        "- The board expects {} and their confidence is {}%. The club has {} in the bank. The transfer window is {}.",
        ordinal(h.expected_position as u32),
        h.board_confidence.round(),
        money(h.balance),
        if h.window_open { "open" } else { "shut" }
    ));
    if let Some(l) = crate::career::confront::record_line(career) {
        out.push(format!("- Touchline record: the manager is {l}."));
    }
    if let Some(line) = talk::relative_match_line(world, career) {
        out.push(format!("- {line}"));
    }
    let staff: Vec<String> = [StaffRole::Manager, StaffRole::AssistantManager, StaffRole::Coach, StaffRole::Scout, StaffRole::Physio]
        .iter()
        .filter(|&&r| !(career.seat.manager && r == StaffRole::Manager))
        .filter_map(|r| staff_in(world, career, &[*r]))
        .map(|w| format!("{} ({})", talk::name(world, career, w), role_word(&talk::role_text(world, career, w))))
        .collect();
    if !staff.is_empty() {
        out.push(format!("- Key staff: {}.", staff.join(", ")));
    }
    let out_of: Vec<String> = world
        .squad(career.club_id)
        .filter_map(|p| {
            let s = career.players.get(&p.id)?;
            (s.injury_days > 0 || s.suspended > 0).then(|| format!("{} ({})", p.person.full_name(), if s.injury_days > 0 { "injured" } else { "suspended" }))
        })
        .collect();
    out.push(if out_of.is_empty() { "- Everyone in the squad is available.".to_string() } else { format!("- Unavailable: {}.", out_of.join(", ")) });
    let diary: Vec<String> = schedule::events(world, career, career.date, career.date.add_days(7))
        .into_iter()
        .filter(|e| e.mine || e.kind == schedule::EventKind::Match)
        .take(6)
        .map(|e| format!("{}: {}", short_date(e.date), e.title))
        .collect();
    if !diary.is_empty() {
        out.push(format!("- Diary this week: {}.", diary.join("; ")));
    }
    if agenda::active(career) {
        let on: Vec<String> = career.agenda.routines.iter().filter(|r| r.on).map(|r| format!("{} ({})", agenda::routine_title(r), cadence_words(r.cadence))).collect();
        out.push(format!(
            "- Routines (set up under Home > Your day > Routine; reminders the evening before and before each one; a report when someone holds one for the player): {}.",
            if on.is_empty() { "none on".to_string() } else { on.join("; ") }
        ));
        if let Some((e, r)) = career.agenda.entries.iter().rev().filter(|e| e.date <= career.date).find_map(|e| e.report.as_ref().map(|r| (e, r))) {
            let who = if r.held { format!("held by {}", r.chair) } else { "nobody held it".to_string() };
            out.push(format!("- Last meeting without the player: {} on {}, {who}. {}", e.title(), short_date(e.date), r.outcome));
        }
    }
    let unread: Vec<String> = career.inbox.iter().rev().filter(|m| !m.read).take(3).map(|m| format!("\"{}\" from {}", m.subject, m.from)).collect();
    if !unread.is_empty() {
        out.push(format!("- Unread mail ({} in all): {}.", h.unread, unread.join(", ")));
    }
    let since = career.date.add_days(-7);
    let mut news: Vec<_> = career.news.items.iter().filter(|n| n.date >= since).collect();
    news.sort_by_key(|n| (std::cmp::Reverse(n.clubs.contains(&career.club_id)), std::cmp::Reverse(n.importance)));
    let heads: Vec<String> = news.iter().take(4).map(|n| format!("\"{}\"", n.headline)).collect();
    if !heads.is_empty() {
        out.push(format!("- This week's headlines: {}.", heads.join("; ")));
    }
    let waiting: Vec<String> = career
        .talk
        .comms
        .requests
        .iter()
        .filter(|r| r.answered.is_none())
        .take(4)
        .map(|r| {
            format!(
                "{} ({}{})",
                r.from_name,
                r.subject.label().to_lowercase(),
                if r.walk_in {
                    ", at the office door"
                } else if r.pressed > 0 {
                    ", asking again"
                } else {
                    ""
                }
            )
        })
        .collect();
    if !waiting.is_empty() {
        out.push(format!("- Wanting a word with the player (Around the club page or Contacts): {}.", waiting.join(", ")));
    }
    // Captains and the board.
    let (cap, vice, third) = super::extra::captaincy::leaders(world, career);
    let cap_names: Vec<String> = [("captain", cap), ("vice-captain", vice), ("third captain", third)]
        .iter()
        .filter_map(|(r, id)| id.map(|i| format!("{} ({r})", talk::name(world, career, Who::Player(i)))))
        .collect();
    if !cap_names.is_empty() {
        out.push(format!(
            "- Leadership group: {}. Captains are chosen on the Captaincy page (Squad menu, under More), which also passes messages to the squad through the captain.",
            cap_names.join(", ")
        ));
    }
    let board: Vec<String> = world.club_board(career.club_id).map(|s| format!("{} ({})", s.person.full_name(), s.role.title().to_lowercase())).collect();
    if !board.is_empty() {
        let chair = if career.seat.owner {
            "the player, as owner".to_string()
        } else {
            world.club(career.club_id).and_then(|c| world.owner(c.owner_id)).map(|o| o.person.full_name()).unwrap_or_else(|| "the owner".into())
        };
        out.push(format!("- The board is chaired by {chair}; its directors: {}. They are listed under Club info, sit in board meetings, and can be talked to from Contacts or in the boardroom.", board.join(", ")));
    }
    let heard: Vec<String> =
        career.talk.life.heard().rev().filter(|a| a.d >= since).take(3).map(|a| format!("{}: {}", talk::name(world, career, a.who), a.note)).collect();
    if !heard.is_empty() {
        out.push(format!("- Heard around the club this week: {}.", heard.join("; ")));
    }
    if let Some(line) = crate::career::pds::view::squad_line(world, career) {
        out.push(line);
    }
    let t = normal(text);
    for n in find_all_named(world, career, &t, 4) {
        let line = known_line(world, career, n);
        if !line.is_empty() {
            out.push(line);
        }
    }
    out
}

/// The system prompt and the request for the assistant's language model.
pub fn chat_prompt(world: &World, career: &Career, text: &str, screens: &[Screen]) -> (String, String) {
    chat_prompt_with(world, career, text, screens, &[])
}

/// [`chat_prompt`], with the player's last few lines of the chat (`recent`)
/// helping pick which how-to notes and menu descriptions go in, so a
/// follow-up ("and where is that?") still finds its topic. The whole prompt
/// stays under [`fit::MAX_TOKENS`]: how-tos, then menu descriptions, then
/// the least important facts give way first.
pub fn chat_prompt_with(world: &World, career: &Career, text: &str, screens: &[Screen], recent: &[String]) -> (String, String) {
    chat_prompt_with_budget(world, career, text, screens, recent, None)
}

/// Like [`chat_prompt_with`], capping the prompt to `budget` (from the effective
/// local model context window) so tight 2K–4K windows trim facts, menu notes,
/// and guides cleanly instead of falling back to middle-line slicing.
pub fn chat_prompt_with_budget(
    world: &World,
    career: &Career,
    text: &str,
    screens: &[Screen],
    recent: &[String],
    budget: Option<u32>,
) -> (String, String) {
    let max_toks = budget.unwrap_or_else(fit::MAX_TOKENS).min(fit::MAX_TOKENS()).max(600);
    let screens = registry(world, career, screens);
    let query = fit::with_hints(&format!("{text} {}", recent.iter().rev().take(2).cloned().collect::<Vec<_>>().join(" ")));
    let me = talk::user_title(world, career);
    let mut facts = club_knowledge(world, career, text);
    facts.extend(doing::why_facts(world, career, text));
    let ground = talk::grounding::rule();
    let persona = doing::prompt_part(career);
    let sources = [NEW_HOW_TOS, nov22::HOW_TOS, nov22b::HOW_TOS, euro_talk::HOW_TOS, early::HOW_TOS, GUIDE];
    let build = |facts: &str, guide: &str, menu: &str| chat_system(&me, &persona, facts, ground, guide, menu);
    // The fixed part first: rules, commands and the facts.
    let names_only = fit::menu(&screens, &query, 0);
    let mut fact_text = facts.join("\n");
    while estimate(&build(&fact_text, "", &names_only)) + 300 > max_toks && facts.len() > 4 {
        facts.pop();
        fact_text = facts.join("\n");
    }
    let left = max_toks.saturating_sub(estimate(&build(&fact_text, "", &names_only)));
    let menu_budget = fit::MENU_TOKENS().min(left / 3);
    let menu = fit::menu(&screens, &query, menu_budget);
    let left = max_toks.saturating_sub(estimate(&build(&fact_text, "", &menu)));
    let guide = fit::guide(&sources, &query, fit::GUIDE_TOKENS().min(left));
    let system = build(&fact_text, &guide, &menu);
    (system, text.chars().take(400).collect())
}

fn chat_system(me: &str, persona: &str, facts: &str, ground: &str, guide: &str, menu: &str) -> String {
    format!(
        "You are the assistant speaking directly to {me}, in a football management game. Always address them in the second person (\"you\", \"your\", \"boss\") — never refer to them in the third person (if they ask who the manager is and they are the manager, tell them \"You are the manager\"). You speak in one to four short sentences (British English unless told otherwise). You can chat about anything casually.\n\
         {persona}\
         WHAT THE CLUB KNOWS (your only source of facts):\n{facts}\n\
         Numbers, scores, ratings and stats: quote only ones that appear in the facts above, exactly; if the player asks for a number that is not there, say so and point to the screen that has it. \
         When asked why something happened (a result, a player's mood, the dressing room), explain it from the match report, the happiness reasons and the dynamics in the facts.\n\
         {ground}\n\
         Rules: use only the facts above. If the player asks for something not listed (a rival player's potential when no scout has \
         seen enough of him, a wage, a fee, another club's plans), stay in character: say the club doesn't know yet and suggest who \
         could find out (the scouts, the coaches, the physio), and never make up numbers, names, results or injuries. You may give \
         a range when the facts give one. You do not make football decisions or give advice on tactics, team selection, training, \
         transfers, contracts or scouting: those belong to the manager or the staff in charge. When the user is the manager and asks in plain words for a \
         change to the team's tactic (\"make us more compact\", \"press higher\", \"drop deeper\", \"slow it down\", \"play wider\", \"more direct\", \
         \"counter-attack\", \"waste time\"), you may pass it on: set \"command\" to \"make us <the change>\" and the game makes it. You can also explain \
         any player role (regista, mezzala, raumdeuter, libero and so on) with the command \"what does a <role> do\".\n\
         You can ask the game to do one thing by setting \"command\" to one of: \"open <screen name>\" (any screen on THE MENU below, by its name); \"open options\"; \
         \"save the game\"; \"continue\"; \"summarise the news\"; \"summarise my inbox\"; \"what's on my schedule this week\"; \
         \"my routines\" (regular meetings and how to set them up); \"the last meeting report\"; \
         \"remind me <when> to <what>\" (when: today, tomorrow, in N days, a weekday, or a date like 12 dec); \
         \"arrange a <team meeting|board meeting|staff meeting|press conference|training visit> <when> [morning|afternoon|evening] [urgent]\"; \
         \"arrange a meeting with <full name or role> <when>\"; \"call <full name or role>\"; \"take me to the <training ground|office|stadium|academy|boardroom|press room|home>\"; \
         \"where am i\"; \"arrange a friendly against <club> on <when> [home|away]\"; \"call off the friendly against <club>\"; \
         \"add <full name> to the shortlist\"; \"find realistic targets\" (opens the player search showing only players who would come and whom the club can afford);  \"take <full name> off the shortlist\"; \"move the <team meeting|board meeting|staff meeting|press conference|training visit> to <when> [morning|afternoon|evening]\"; \
         \"cancel the <team meeting|board meeting|staff meeting|press conference|training visit>\"; or \"decide\" when the player wants you to make or advise on a football decision. \
         Anything that changes the diary, the fixtures or the shortlist is put to the player as a question and only happens when they say yes, so say you will set it up for their OK, never that it is done. \
         Leave command null for chat and for questions you can answer from the facts.\n\
         When the player asks where something is or how to do something, point them to the right screen on the menu and offer to open it.\n\
         {guide}\n\
         THE MENU (every screen the player can open by name; what the ones that match the question are for):\n{menu}\n\
         Answer with JSON only: {{\"reply\": \"...\", \"command\": null, \"remember\": null, \"forget\": null}}."
    )
}

/// How screens and features work, for "where is" and "how do I" questions
/// (only the parts that match the question go into the prompt, see [`fit`]).
const GUIDE: &str = "KICK-OFF TIMES: league matches are spread over the weekend (Friday night to Monday night) and midweek by TV picks made about five weeks ahead; \
until then the time shows TBC. Each league has its own pattern, clubs keep two clear days between matches, and the final day kicks off all at once. \
Fixtures and the Home page show each match's day and kick-off; the Fixtures page has a Whole league tab with every match of any league round by round, \
and clicking any score (or the \"v\" of a match to come) opens match details: goals with assists, cards, substitutions, team stats, both line-ups with ratings \
and player of the match, or for a match to come the kick-off, venue, forecast, referee (named two days before), table places, form, earlier meetings, leading scorers and who is missing; the inbox says when the player's match moves. Scores elsewhere in a live match follow each game's own kick-off.\n\
MATCH DAY (inside a live match, not on the menu): before kick-off and at half-time the manager gives a team talk by typing \
to the whole team or one player, and the players answer, several of them, in character (they may push back or joke); the first thing said sets the tone. \
During play the Touchline panel under the pitch has quick shouts and a box to shout anything to the team or one player; they shout back and the reply \
pops up by them on the pitch. Subs, Tactics and Assistant there open the full touchline: substitutions (pick who comes off, pick a replacement from the bench \
sorted by fit, then confirm), team instructions, roles, and a Formation board where spots can be dragged, players swapped by dropping one on another, or \
dragged on from the list. The commentary calls the play pass by pass with analysis every few minutes, and the commentary team adds colour on big moments \
when the AI is on. The Key moments menu by the speed buttons picks which moments (goals, chances, saves, woodwork, penalties, free kicks, corners, cards, \
fouls, offsides, injuries, subs) slow the match to normal speed; the Live feed can show only those. Teams change ends at half-time. \
Shouts show on the pitch as a banner and a bubble by each player. The timeline under the pitch \
marks goals with a ball and chances with dots. At full time a report shows the stats, player ratings, player of the match \
and a post-match team talk that changes the players' moods. Its At the whistle tab has full-time actions: shake the other manager's hand or refuse it, \
have words with him, thank the crowd, celebrate with the fans, thank or complain to the officials, or go straight down the tunnel, with optional words; \
with the AI on, the AI writes the scene and judges the effect on squad, fans, board, the other manager and the referee (complaints can bring a fine and a press question), \
inside limits in Developer Studio > AI words > Full-time actions, where each action can be switched off. \
The Around you tab next to Touchline and Bench under the pitch lets the manager turn, during play, to the fourth official, the referee, the assistant referee, \
the other manager, their bench, our fans, their fans or the ball boys, with ready-made approaches (calm, edgy, heated or reckless) or his own words. \
The AI writes the scene and judges the effect on both teams' mood, the fans, the board, the other manager and the referee; the game alone decides warnings and \
cards from the heat, the referee's strictness and the occasion. A red sends him to the stands: no shouts, no words with subs, no full-time actions (subs and \
tactics are phoned down), a fine and a touchline ban for the next competitive match(es); provoking their fans or a ball boy can bring a charge. \
Settings: Developer Studio > AI words > Touchline confrontations. The Windows button at the top of the match screen picks the windows around the pitch \
(commentary, events, stats rows, player ratings, live league table or the places around you, your team, their team, scores elsewhere, momentum, touchline \
record, venue): each a left tab, a right panel or off, in any order, with layouts Default, Focus, Data, Touchline and Race; saved for every match. \
Team talks have ready-made lines to click (e.g. \"I want to see more from you\", \"I believe you can still do it\"), @ to single out a player by name, \
a Patience meter (every line uses some; when it runs out they stop listening and talking on annoys them), and \"Ask someone to speak\" (the captain, \
a senior player, the assistant manager or a coach addresses the team once per break; its effect depends on who he is). The Bench tab next to Touchline \
under the pitch is a chat with the staff and substitutes during play: ask the assistant, a coach, the physio, the goalkeeping coach or an analyst for \
their read of the game, tell a sub to warm up (warmed-up subs come on sharper), ask \"are you ready?\", or have a word before he goes on; the \
Subs tab also offers a word with each player coming on before confirming. With the AI on, the AI judges how team talks, typed shouts, guest speeches \
and words with substitutes land, player by player, inside limits (Developer Studio > AI words > AI-led match day); quick shout buttons stay instant; \
bench staff answer only from what they see and never invent numbers. Press conferences are judged by the AI too (squad morale, board confidence, \
the reporter's view, the room's mood, a player asked about, follow-ups and the papers' angle).\n\
YOUR OWN SETTINGS: the Settings link on your panel sets your personality (secretary, assistant manager, analyst), the language you reply in, \
the preferences you remember (the player can forget them there) and light mode (simple asks answered from the menu without the AI). \
The morning briefing comes from the game's own facts.\n\
PERFORMANCE DYNAMICS: players have states that lift or drag their attributes for a match or a few weeks (praise, a recall, a derby, \
a crowd, a leader's shout lift them; criticism, a broken promise, a night out, a bad run drag them down); lifts can push attributes past 100 for a while. \
Some states are hidden until the manager gets close to the player, someone tells him, or a reporter writes it. Mention only states listed in the facts; \
when the player asks what is wrong with someone and nothing is listed, say you will ask around or suggest talking to him. Squad > Player states shows them all.\n\
KICKFEED: the in-game social network (World > Kickfeed). Players, staff, rival managers, journalists, the club account and fans post about real \
events; likes and praise build trust, public criticism costs it, ignoring a big moment can hurt, and posts can hint at hidden states (Ask staff on \
a post reads them). The player has his own account and approves club announcements; the fan mood there reaches the crowd at home matches. \
With the AI on, Kickfeed is AI-led: the person answered (or, for the player's own posts, the fans, board and tagged people) reads the words \
as meant and decides the reaction within limits per post and per day (Developer Studio > AI words > AI-led Kickfeed); tone chips are only hints; \
replying to a comment makes that person answer; big posts get threads of people answering each other; photos can show up to three people.\n\
TALKING TO PEOPLE: with the AI on, the person the player talks to (in Contacts, Around the club, meetings) reads the whole \
conversation and decides how they react; it can move their morale, happiness, relationship with the player, respect, patience, \
promises, whether they count the player among their favoured or disliked personnel, and an agent's wage demand, each within limits. \
Typed words are understood as meant, not matched to keywords. Developer Studio > AI words holds those limits, the context budget \
for each reply, the switch for AI-led chats, and the Real-world names switches (the check that keeps people and clubs from \
outside this game world out of the AI's replies).\n\
VOICE AND SOUND: Options > Voice and sound turns on a local voice engine so people read their lines aloud: Built-in (Kokoro, light, on the \
processor), Chatterbox (emotion; best on an NVIDIA card with about 4 GB free or Apple silicon) or the player's own speech server (Orpheus and \
others). The game suggests one after checking the PC. Everyone gets a made-up voice with an accent from where they come from; the tone the AI \
marks is held back for calm people. Words stay on screen (subtitles always on), the voice never changes what happens, typing stops the speaker, \
rooms sound different (office, dressing room, press room, phone), and the ♪ by a line plays it again. The match crowd reacts to chances, goals, \
saves and cards (Crowd sound there). Voice input (Speak button in chats) is an optional install. Developer Studio > Voice tests any person's \
voice; Developer Studio > AI words > Voice holds the voice numbers. Each part has its own switch: Chats, Meetings, Press conferences, \
Assistant (you answer aloud in a fixed voice per personality: secretary, assistant manager, analyst), Kickfeed (a ♪ button reads a post in \
its author's voice), and under Match day: Team talks (the player's words in their own voice, each player's answer, short reactions from the \
rest), Touchline (shouts, players shouting back, the referee, fourth official and other bench) and Bench (staff advice, a word with a sub). \
Also: My own lines in my own voice, Short lines only (first sentence only, for weak PCs), and with Chatterbox, Keep matches light (built-in \
voice on the processor during matches).\n\
WHERE PEOPLE ARE: players train in the morning, some stay for the gym, extra work or treatment, then follow their own evening plans; staff keep \
office hours unless they stay late. Around the club > Where everyone is shows who is where right now.";

/// The model's answer.
#[derive(Debug, Clone, PartialEq, Deserialize)]
pub struct ChatAnswer {
    pub reply: String,
    #[serde(default)]
    pub command: Option<String>,
    /// A lasting preference to keep.
    #[serde(default)]
    pub remember: Option<String>,
    /// A word from a preference to drop.
    #[serde(default)]
    pub forget: Option<String>,
}

fn sanitize_reply_text(raw: &str) -> String {
    use crate::talk::model_text::find_json;
    let mut s = raw.trim().to_string();
    // Unwrap if the model nested a whole JSON reply object inside `reply`.
    for _ in 0..2 {
        if let Some(idx) = s.find("{\"reply\"") {
            let head = s[..idx].trim();
            if !head.is_empty() {
                s = head.to_string();
                break;
            }
            if let Some(inner) = find_json::<ChatAnswer>(&s[idx..], |c| !c.reply.trim().is_empty()) {
                s = inner.reply.trim().to_string();
                continue;
            }
        }
        break;
    }
    // Strip stray escaped quotes or unbalanced wrapping quotes from the edges.
    loop {
        let trimmed = s.trim();
        let next = if let Some(inner) = trimmed.strip_prefix("\\\"").and_then(|x| x.strip_suffix("\\\"")) {
            inner
        } else if let Some(inner) = trimmed.strip_prefix('"').and_then(|x| x.strip_suffix('"')) {
            inner
        } else if trimmed.ends_with('"') && trimmed.matches('"').count() == 1 {
            &trimmed[..trimmed.len() - 1]
        } else if trimmed.starts_with('"') && trimmed.matches('"').count() == 1 {
            &trimmed[1..]
        } else {
            break;
        };
        s = next.trim().to_string();
    }
    s.chars().take(900).collect()
}

/// Reads the model's answer to [`chat_prompt`]. Plain text counts as a reply.
pub fn parse_chat(raw: &str) -> Option<ChatAnswer> {
    use crate::talk::model_text::{find_json, looks_like_json_answer, strip_thinking};
    let s = strip_thinking(raw);
    let s = s.trim();
    let tidy = |mut c: ChatAnswer| {
        c.reply = sanitize_reply_text(&c.reply);
        c.command = c.command.map(|x| x.trim().to_string()).filter(|x| !x.is_empty() && x.len() < 200 && x != "null");
        c
    };
    if let Some(c) = find_json::<ChatAnswer>(s, |c| {
        let t = tidy(c.clone());
        !t.reply.is_empty() || t.command.is_some()
    }) {
        return Some(tidy(c));
    }
    let plain = sanitize_reply_text(s);
    (!plain.is_empty() && !looks_like_json_answer(&plain)).then(|| ChatAnswer { reply: plain, command: None, remember: None, forget: None })
}

fn chat_reply(world: &World, career: &Career, text: &str, words: &str) -> Reply {
    let mut r = Reply::new(Intent::Chat, words.to_string());
    // Buttons for people the player asked about.
    for n in find_all_named(world, career, &normal(text), 3) {
        match n {
            Named::Person(Who::Player(id)) => {
                let name = talk::name(world, career, Who::Player(id));
                r.buttons.push(Button { label: format!("{} profile", name.split(' ').next_back().unwrap_or(&name)), action: Action::Player { id } });
            }
            Named::Club(id) if id != career.club_id => {
                let name = world.club(id).map(|c| c.short_name.clone()).unwrap_or_default();
                r.buttons.push(Button { label: format!("{name} page"), action: Action::Club { id } });
            }
            _ => {}
        }
    }
    r
}

/// Turns the model's answer into the assistant's reply. Commands go through
/// the same rules as typed requests; facts from the game (a booking, the
/// news, a refusal) replace the model's words so they can't disagree.
pub fn apply_chat(world: &World, career: &mut Career, text: &str, screens: &[Screen], answer: ChatAnswer) -> Reply {
    // Preferences the model picked up.
    let mut kept = false;
    if let Some(n) = answer.remember.as_deref().filter(|n| !n.trim().is_empty() && n.trim() != "null") {
        kept |= doing::remember(career, n);
    }
    if let Some(f) = answer.forget.as_deref().filter(|n| !n.trim().is_empty() && n.trim() != "null") {
        kept |= doing::forget(career, f) > 0;
    }
    let mut r = apply_command(world, career, text, screens, answer);
    r.changed |= kept;
    r
}

fn apply_command(world: &World, career: &mut Career, text: &str, screens: &[Screen], answer: ChatAnswer) -> Reply {
    // The model reads the whole request and decides; the game no longer
    // matches keywords first. A football decision comes back as "decide".
    let Some(cmd) = answer.command else { return chat_reply(world, career, text, &answer.reply) };
    // Booking a meeting or a reminder for the player: only once he says yes.
    if doing::needs_yes(&cmd) {
        let mut r = Reply::new(Intent::Confirm, if answer.reply.is_empty() { format!("Shall I {cmd}?") } else { answer.reply.clone() });
        r.buttons.push(Button { label: "Yes, do it".into(), action: Action::Do { job: doing::Job::Run { command: cmd } } });
        r.buttons.push(Button { label: "No".into(), action: Action::Dismiss });
        return r;
    }
    if normal(&cmd).trim() == "decide" {
        let t = normal(text);
        let d = find_domain(&t).unwrap_or(Domain::Selection);
        return refuse(world, career, d, &t, screens, false);
    }
    let r = handle(world, career, &cmd, screens);
    match r.intent {
        Intent::Unknown | Intent::Help => chat_reply(world, career, text, &answer.reply),
        // Doing something quick: the model's words, the game's action.
        Intent::Open | Intent::Save | Intent::Continue | Intent::Contact if !answer.reply.is_empty() => Reply { text: answer.reply, ..r },
        _ => r,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dates_read_the_common_forms() {
        let today = Date::new(2026, 9, 10); // a Thursday
        let w = |s: &str| s.split_whitespace().map(|x| x.to_string()).collect::<Vec<_>>();
        let f = |s: &str| {
            let v = w(s);
            let r: Vec<&str> = v.iter().map(|x| x.as_str()).collect();
            find_date(&r, today, Some(Date::new(2026, 9, 13))).map(|x| x.0)
        };
        assert_eq!(f("remind me tomorrow"), Some(Date::new(2026, 9, 11)));
        assert_eq!(f("in 3 days"), Some(Date::new(2026, 9, 13)));
        assert_eq!(f("in two weeks"), Some(Date::new(2026, 9, 24)));
        assert_eq!(f("on friday"), Some(Date::new(2026, 9, 11)));
        assert_eq!(f("on thursday"), Some(Date::new(2026, 9, 17)));
        assert_eq!(f("on 12 dec"), Some(Date::new(2026, 12, 12)));
        assert_eq!(f("on 3rd of january"), Some(Date::new(2027, 1, 3)));
        assert_eq!(f("before the next match"), Some(Date::new(2026, 9, 12)));
        assert_eq!(f("about nothing"), None);
    }

    #[test]
    fn chat_reads_json_or_plain_text() {
        let a = parse_chat("<think>hm</think> {\"reply\": \"Opening it.\", \"command\": \"open tactics\"}").unwrap();
        assert_eq!((a.reply.as_str(), a.command.as_deref()), ("Opening it.", Some("open tactics")));
        let a = parse_chat("{\"reply\": \"Fine, thanks!\", \"command\": null}").unwrap();
        assert_eq!(a.command, None);
        assert_eq!(parse_chat("Very well, thanks.").unwrap().reply, "Very well, thanks.");
        assert_eq!(parse_chat(""), None);
    }
}
