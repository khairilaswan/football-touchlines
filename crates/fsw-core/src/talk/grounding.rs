//! Keeping the language model inside the game world.
//!
//! Models know real football: given a club renamed "Chelsea" they will
//! happily bring up players and managers who are not in this save. Two
//! guards stop that, both switched by [`KNOBS`] in Developer Studio:
//!
//! 1. [`rule`]: one line added to every prompt telling the model to name
//!    only people, clubs and competitions from this world.
//! 2. [`check`]: after the reply comes back, every name in it is looked up
//!    in the save (people, clubs, grounds, places, competitions, media) and
//!    in the prompt itself. Names found nowhere are reported, so the caller
//!    can ask again once and then [`strip`] the sentences that still carry
//!    them.
//!
//! Real names are fine when they are in the save (the development data uses
//! real clubs and players): only names the game does not know are caught.

use std::collections::HashSet;

use crate::career::Career;
use crate::model::World;

crate::knobs! {
    KNOBS in "grounding", group "ai", section "Real-world names";
    /// 1 = tell the model to name only people, clubs and competitions from this world; 0 = off.
    pub RULE_ON: u8 = 1 => [0, 1];
    /// 1 = check every AI reply for names that are not in the save, ask again once, then drop the sentences that still have them; 0 = off.
    pub CHECK_ON: u8 = 1 => [0, 1];
    /// How many times the game asks the model again when a reply names someone who is not in the save (0 = never, just drop the sentences).
    pub RETRIES: u8 = 1 => [0, 3];
    /// 1 = a capitalised word that starts a sentence is a name (and checked) unless it is an English word; 0 = the first word of a sentence is never checked.
    pub START_WORDS: u8 = 1 => [0, 1];
}

/// The prompt line that keeps the model inside the world (empty when off).
pub fn rule() -> &'static str {
    if RULE_ON() == 0 {
        return "";
    }
    "This is a self-contained football world. Name only people, clubs, grounds and competitions given above or in the chat; \
     never mention real-life footballers, managers, clubs or events from outside it, and do not invent new names. If unsure, name nobody."
}

/// `system` with [`rule`] added at the end (unchanged when the rule is off).
pub fn with_rule(system: String) -> String {
    let r = rule();
    if r.is_empty() {
        system
    } else {
        format!("{system}\n{r}")
    }
}

/// Whether replies are checked for unknown names.
pub fn checking() -> bool {
    CHECK_ON() != 0
}

/// A correction to send back to the model when its reply named people or
/// clubs that do not exist here.
pub fn correction(names: &[String]) -> String {
    format!(
        "Your last answer mentioned {}, who or which do not exist in this game world. Answer again in the same JSON form without them, \
         naming only people and clubs from the facts above.",
        names.join(", ")
    )
}

/// Words that may start with a capital letter without being a name.
const COMMON: &[&str] = &[
    "i",
    "i'm",
    "i've",
    "i'll",
    "i'd",
    "mr",
    "mrs",
    "ms",
    "dr",
    "sir",
    "madam",
    "boss",
    "gaffer",
    "coach",
    "chairman",
    "chief",
    "god",
    "ok",
    "okay",
    "tv",
    "var",
    "fc",
    "afc",
    "monday",
    "tuesday",
    "wednesday",
    "thursday",
    "friday",
    "saturday",
    "sunday",
    "january",
    "february",
    "march",
    "april",
    "may",
    "june",
    "july",
    "august",
    "september",
    "october",
    "november",
    "december",
    "christmas",
    "easter",
    "new",
    "year",
    "english",
    "british",
    "scottish",
    "welsh",
    "irish",
    "european",
    "europe",
    "african",
    "africa",
    "asian",
    "asia",
    "american",
    "america",
    "south",
    "north",
    "east",
    "west",
    "spanish",
    "french",
    "german",
    "italian",
    "dutch",
    "portuguese",
    "brazilian",
    "argentine",
    "argentinian",
    "belgian",
    "swiss",
    "austrian",
    "danish",
    "swedish",
    "norwegian",
    "finnish",
    "polish",
    "czech",
    "croatian",
    "serbian",
    "turkish",
    "greek",
    "russian",
    "ukrainian",
    "japanese",
    "korean",
    "chinese",
    "australian",
    "mexican",
    "colombian",
    "uruguayan",
    "chilean",
    "nigerian",
    "ghanaian",
    "senegalese",
    "moroccan",
    "egyptian",
    "algerian",
    "ivorian",
    "cameroonian",
    "malaysian",
    "indonesian",
    "thai",
    "vietnamese",
    "indian",
    "saudi",
    "arab",
    "emirati",
    "qatari",
    "canadian",
    "league",
    "cup",
    "premier",
    "champions",
    "championship",
    "division",
    "trophy",
    "shield",
    "super",
    "final",
    "semi",
    "quarter",
    "board",
    "owner",
    "manager",
    "director",
    "assistant",
    "captain",
    "physio",
    "scout",
    "doctor",
    "academy",
    "under",
    "youth",
    "reserves",
    "player",
    "month",
    "season",
    "team",
    "club",
    "united",
    "city",
    "town",
    "athletic",
    "rovers",
    "wanderers",
    "stadium",
    "park",
    "ground",
    "road",
    "lane",
    "the",
    "a",
    "an",
    "and",
    "but",
    "or",
    "so",
    "if",
    "we",
    "you",
    "he",
    "she",
    "they",
    "it",
    "my",
    "our",
    "your",
    "his",
    "her",
    "their",
    "kickfeed",
    "fsw",
    "ballon",
    "d'or",
    "golden",
    "boot",
    "glove",
    "ball",
    "goal",
    "uefa",
    "fifa",
    "mvp",
    "mate",
    "lads",
    "lad",
    "son",
    "pal",
    "hey",
    "hi",
    "hello",
    "yes",
    "no",
    "yeah",
    "nah",
    "right",
    "well",
    "look",
    "listen",
    "honestly",
    "thanks",
    "cheers",
    "sorry",
    "please",
    "skipper",
    "mister",
    "derby",
    "play-offs",
    "playoffs",
    "europa",
    "acl",
    "mri",
    "gps",
    "xg",
    "fa",
    "efl",
    "matchday",
    "half-time",
    "full-time",
    "kick-off",
    "boxing",
    "hamstring",
    "groin",
    "calf",
    "knee",
    "ankle",
    "keeper",
    "goalkeeper",
    "striker",
    "midfielder",
    "defender",
    "winger",
    "full-back",
    "centre-back",
    "transfers",
    "deadline",
    "window",
    "title",
    "relegation",
    "promotion",
    "table",
    "fixtures",
    "training",
    "recovery",
    "scouting",
    "shortlist",
    "captaincy",
    "dressing",
    "touchline",
    "penalty",
    "corner",
    "free-kick",
    "offside",
    "hat-trick",
];

/// Famous football names a model reaches for. Flagged even at the start of
/// a sentence, unless the save has them.
const FAMOUS: &[&str] = &[
    "messi",
    "ronaldo",
    "cristiano",
    "neymar",
    "mbappe",
    "mbappé",
    "haaland",
    "salah",
    "kane",
    "bellingham",
    "modric",
    "modrić",
    "benzema",
    "lewandowski",
    "de bruyne",
    "debruyne",
    "pogba",
    "griezmann",
    "zidane",
    "henry",
    "beckham",
    "rooney",
    "gerrard",
    "lampard",
    "terry",
    "drogba",
    "maradona",
    "pele",
    "pelé",
    "cruyff",
    "ronaldinho",
    "kaka",
    "kaká",
    "iniesta",
    "xavi",
    "puyol",
    "pique",
    "piqué",
    "buffon",
    "pirlo",
    "totti",
    "maldini",
    "baresi",
    "beckenbauer",
    "muller",
    "müller",
    "neuer",
    "kroos",
    "ozil",
    "özil",
    "ibrahimovic",
    "ibrahimović",
    "suarez",
    "suárez",
    "aguero",
    "agüero",
    "torres",
    "casillas",
    "ramos",
    "busquets",
    "guardiola",
    "pep",
    "mourinho",
    "klopp",
    "ferguson",
    "wenger",
    "ancelotti",
    "conte",
    "tuchel",
    "arteta",
    "simeone",
    "zidane",
    "pochettino",
    "allegri",
    "benitez",
    "benítez",
    "rangnick",
    "nagelsmann",
    "flick",
    "bielsa",
    "sacchi",
    "capello",
    "lippi",
    "hiddink",
    "eriksson",
    "southgate",
    "deschamps",
    "scaloni",
    "tite",
    "slot",
    "postecoglou",
    "dyche",
    "moyes",
    "shearer",
    "lineker",
    "keane",
    "scholes",
    "giggs",
    "cantona",
    "vieira",
    "pires",
    "bergkamp",
    "owen",
    "fowler",
    "dalglish",
    "rush",
    "cech",
    "čech",
    "schmeichel",
    "van dijk",
    "vandijk",
    "alisson",
    "ederson",
    "rodri",
    "foden",
    "saka",
    "rice",
    "odegaard",
    "ødegaard",
    "son heung-min",
    "vinicius",
    "vinícius",
    "rodrygo",
    "valverde",
    "pedri",
    "gavi",
    "yamal",
    "lautaro",
    "osimhen",
    "kvaratskhelia",
    "vlahovic",
    "dybala",
    "di maria",
    "dimaria",
    "cavani",
    "falcao",
    "james rodriguez",
    "eto'o",
    "etoo",
    "weah",
    "okocha",
    "yaya",
    "toure",
    "touré",
    "essien",
    "mane",
    "mané",
    "mahrez",
    "hakimi",
    "ziyech",
    "ballack",
    "klinsmann",
    "matthaus",
    "matthäus",
    "rummenigge",
    "raul",
    "raúl",
    "figo",
    "eusebio",
    "eusébio",
    "puskas",
    "puskás",
    "di stefano",
    "distefano",
    "yashin",
    "zico",
    "socrates",
    "sócrates",
    "romario",
    "romário",
    "rivaldo",
    "bebeto",
    "barcelona",
    "barca",
    "barça",
    "madrid",
    "real madrid",
    "manchester",
    "liverpool",
    "arsenal",
    "chelsea",
    "tottenham",
    "spurs",
    "juventus",
    "milan",
    "inter",
    "bayern",
    "dortmund",
    "psg",
    "paris saint-germain",
    "ajax",
    "benfica",
    "porto",
    "celtic",
    "rangers",
    "napoli",
    "roma",
    "atletico",
    "atlético",
    "sevilla",
    "galatasaray",
    "fenerbahce",
    "fenerbahçe",
    "boca",
    "river plate",
    "flamengo",
    "santos",
];

use std::sync::{Arc, Mutex, OnceLock};

type WorldKey = (usize, usize, usize, usize, usize, usize, usize, u64);

fn world_key(world: &World) -> WorldKey {
    use std::hash::{Hash, Hasher};
    let mut h = std::collections::hash_map::DefaultHasher::new();
    for p in &world.players {
        p.person.last_name.hash(&mut h);
    }
    for s in &world.staff {
        s.person.last_name.hash(&mut h);
    }
    for c in &world.clubs {
        c.name.hash(&mut h);
    }
    for s in &world.stadiums {
        s.name.hash(&mut h);
    }
    (
        world.players.len(),
        world.staff.len(),
        world.clubs.len(),
        world.journalists.len(),
        world.agents.len(),
        world.owners.len(),
        world.stadiums.len(),
        h.finish(),
    )
}

fn world_words_cache() -> &'static Mutex<Option<(WorldKey, Arc<HashSet<String>>)>> {
    static CACHE: OnceLock<Mutex<Option<(WorldKey, Arc<HashSet<String>>)>>> = OnceLock::new();
    CACHE.get_or_init(|| Mutex::new(None))
}

fn cached_world_words(world: &World) -> Arc<HashSet<String>> {
    let key = world_key(world);
    if let Ok(guard) = world_words_cache().lock() {
        if let Some((k, words)) = guard.as_ref() {
            if *k == key {
                return Arc::clone(words);
            }
        }
    }
    let mut words: HashSet<String> = HashSet::with_capacity(world.players.len() * 2 + 4096);
    let mut add = |s: &str| {
        for w in words_of(s) {
            words.insert(w);
        }
    };
    let person = |p: &crate::model::Person, add: &mut dyn FnMut(&str)| {
        add(&p.first_name);
        add(&p.last_name);
        for a in &p.aliases {
            add(a);
        }
    };
    for p in &world.players {
        person(&p.person, &mut add);
    }
    for p in &world.staff {
        person(&p.person, &mut add);
    }
    for p in &world.owners {
        person(&p.person, &mut add);
    }
    for p in &world.agents {
        person(&p.person, &mut add);
    }
    for p in &world.journalists {
        person(&p.person, &mut add);
    }
    for p in &world.referees {
        person(&p.person, &mut add);
    }
    for c in &world.clubs {
        add(&c.name);
        add(&c.short_name);
        add(&c.nickname);
        add(&c.town);
    }
    for s in &world.stadiums {
        add(&s.name);
        add(&s.town);
    }
    for n in &world.nations {
        add(&n.name);
    }
    for c in &world.competitions {
        add(&c.name);
        add(&c.short_name);
    }
    for r in &world.regions {
        add(&r.name);
    }
    for c in &world.cities {
        add(&c.name);
    }
    for a in &world.agencies {
        add(&a.name);
    }
    for m in &world.media_outlets {
        add(&m.name);
    }
    for a in &world.associations {
        add(&a.name);
        add(&a.short_name);
    }
    let arc = Arc::new(words);
    if let Ok(mut guard) = world_words_cache().lock() {
        *guard = Some((key, Arc::clone(&arc)));
    }
    arc
}

/// Lower-case English words (SCOWL, see the file's header), for telling an
/// ordinary word that starts a sentence from a name.
fn english() -> &'static HashSet<&'static str> {
    static WORDS: std::sync::OnceLock<HashSet<&'static str>> = std::sync::OnceLock::new();
    WORDS.get_or_init(|| include_str!("english_words.txt").lines().filter(|l| !l.is_empty() && !l.starts_with('#')).collect())
}

/// Whether `n` (lower case, as [`norm`] gives it) is an ordinary English
/// word: in the list, a contraction of one ("don't", "shouldn't", "we're"),
/// or hyphenated ones ("well-played").
fn is_english(n: &str) -> bool {
    let words = english();
    let one = |w: &str| words.contains(w) || COMMON.contains(&w);
    if one(n) {
        return true;
    }
    if let Some((base, tail)) = n.split_once('\'') {
        if ["t", "re", "ve", "ll", "d", "m", "s"].contains(&tail) {
            return one(base) || base.strip_suffix('n').is_some_and(one) || ["ain", "shan"].contains(&base);
        }
        return false;
    }
    n.contains('-') && n.split('-').all(|p| !p.is_empty() && one(p))
}

/// Every word and full name the save knows, lower case.
pub struct Known {
    world_words: Option<Arc<HashSet<String>>>,
    words: HashSet<String>,
}

fn words_of(text: &str) -> impl Iterator<Item = String> + '_ {
    text.split(|c: char| !(c.is_alphanumeric() || c == '\'' || c == '-')).filter(|w| !w.is_empty()).map(|w| norm(w))
}

fn norm(w: &str) -> String {
    w.trim_matches(|c: char| c == '\'' || c == '-').trim_end_matches("'s").trim_end_matches("’s").to_lowercase()
}

impl Known {
    /// The names in the world and the career, plus every word of `context`
    /// (the prompt that was sent: anything the model was told may be said).
    pub fn new(world: &World, career: &Career, context: &str) -> Known {
        let world_words = Some(cached_world_words(world));
        let mut words: HashSet<String> = HashSet::with_capacity(256);
        let mut add = |s: &str| {
            for w in words_of(s) {
                words.insert(w);
            }
        };
        if let Some(n) = career.profile.name() {
            add(&n);
        }
        add(context);
        Known { world_words, words }
    }

    fn has(&self, w: &str) -> bool {
        self.words.contains(w) || self.world_words.as_ref().is_some_and(|ww| ww.contains(w))
    }
}

/// The names in `reply` that the save does not know: capitalised words
/// that are neither common words nor known names (at the start of a
/// sentence, only words that are not English words either), and famous
/// football names anywhere unless the save has them.
pub fn unknown(known: &Known, reply: &str) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    let mut start = true;
    let push = |w: &str, out: &mut Vec<String>| {
        if !out.iter().any(|x| x.eq_ignore_ascii_case(w)) {
            out.push(w.to_string());
        }
    };
    // Two-word famous names ("de bruyne", "van dijk").
    let lower = reply.to_lowercase();
    for f in FAMOUS.iter().filter(|f| f.contains(' ')) {
        if contains_word(&lower, f) && !f.split(' ').all(|p| known.has(p)) {
            push(f, &mut out);
        }
    }
    let mut word = String::new();
    let flush = |word: &mut String, start: &mut bool, out: &mut Vec<String>| {
        if word.is_empty() {
            return;
        }
        let w = word.trim_matches(|c: char| c == '\'' || c == '-').to_string();
        word.clear();
        if w.is_empty() {
            return;
        }
        let n = norm(&w);
        let capital = w.chars().next().is_some_and(|c| c.is_uppercase());
        let shouty = w.chars().all(|c| !c.is_lowercase());
        let at_start = *start;
        *start = false;
        if !capital || n.chars().count() < 2 || n.chars().any(|c| c.is_ascii_digit()) {
            return;
        }
        if known.has(&n) || (shouty && w.chars().count() <= 4) {
            return;
        }
        if FAMOUS.contains(&n.as_str()) {
            push(&w, out);
            return;
        }
        if COMMON.contains(&n.as_str()) || (at_start && (START_WORDS() == 0 || is_english(&n))) {
            return;
        }
        // The name itself, not its possessive ("Halvorsen's" -> "Halvorsen").
        push(w.strip_suffix("'s").unwrap_or(&w), out);
    };
    for c in reply.chars() {
        if c.is_alphanumeric() || c == '\'' || c == '’' || c == '-' {
            word.push(if c == '’' { '\'' } else { c });
        } else {
            flush(&mut word, &mut start, &mut out);
            if ".!?:;\"“”()\n—–…".contains(c) {
                start = true;
            }
        }
    }
    flush(&mut word, &mut start, &mut out);
    out
}

fn contains_word(hay: &str, needle: &str) -> bool {
    let mut from = 0;
    while let Some(i) = hay[from..].find(needle) {
        let a = from + i;
        let b = a + needle.len();
        let before = hay[..a].chars().next_back().is_none_or(|c| !c.is_alphanumeric());
        let after = hay[b..].chars().next().is_none_or(|c| !c.is_alphanumeric());
        if before && after {
            return true;
        }
        from = b;
    }
    false
}

/// `reply` without the sentences that mention any of `names`. Empty when
/// nothing is left.
pub fn strip(reply: &str, names: &[String]) -> String {
    let mut out = String::new();
    let mut sentence = String::new();
    // Curly apostrophes read as straight ones on both sides, and a name is
    // matched without its possessive, so "O’Connor" and "Halvorsen’s pace"
    // go whichever way the model or the check wrote them.
    let lower_names: Vec<String> = names
        .iter()
        .map(|n| {
            let l = n.to_lowercase().replace('’', "'");
            l.strip_suffix("'s").map(str::to_string).unwrap_or(l)
        })
        .filter(|n| !n.is_empty())
        .collect();
    let keep = |s: &str, out: &mut String| {
        let l = s.to_lowercase().replace('’', "'");
        if !s.trim().is_empty() && !lower_names.iter().any(|n| contains_word(&l, n)) {
            out.push_str(s);
        }
    };
    let chars: Vec<char> = reply.chars().collect();
    for (i, &c) in chars.iter().enumerate() {
        sentence.push(c);
        let end = ".!?…".contains(c) && chars.get(i + 1).is_none_or(|n| n.is_whitespace());
        if end {
            keep(&sentence, &mut out);
            sentence.clear();
        }
    }
    keep(&sentence, &mut out);
    out.trim().to_string()
}

/// Checks a reply: `Ok` when it is clean (or checking is off), otherwise the
/// unknown names.
pub fn verify(world: &World, career: &Career, context: &str, reply: &str) -> Result<(), Vec<String>> {
    if !checking() || reply.trim().is_empty() {
        return Ok(());
    }
    let known = Known::new(world, career, context);
    let bad = unknown(&known, reply);
    if bad.is_empty() {
        Ok(())
    } else {
        Err(bad)
    }
}

/// Like [`verify`], but for Title-Case or ALL-CAPS newspaper headlines:
/// standard English dictionary words (such as "PRAISES", "COMMUNITY",
/// "CULTURE") are permitted in caps while fabricated names and out-of-world
/// famous footballers are still rejected.
pub fn verify_headline(world: &World, career: &Career, context: &str, headline: &str) -> Result<(), Vec<String>> {
    if !checking() || headline.trim().is_empty() {
        return Ok(());
    }
    let known = Known::new(world, career, context);
    let bad: Vec<String> = unknown(&known, headline)
        .into_iter()
        .filter(|w| {
            let n = norm(w);
            FAMOUS.contains(&n.as_str()) || !is_english(&n)
        })
        .collect();
    if bad.is_empty() {
        Ok(())
    } else {
        Err(bad)
    }
}

/// Checks whether a reply contradicts the upcoming/today's fixture date
/// (e.g., calling today's match "tomorrow", calling a match 4 days away "today" or "tomorrow",
/// or calling a home match an away trip and vice versa). Returns a crisp retry correction
/// instruction when a mismatch is found.
pub fn matchday_issue(world: &World, career: &Career, context: &str, reply: &str) -> Option<String> {
    temporal_match_issue(world, career, context, reply)
}

/// Generalised temporal, venue, friendly-framing, rest-day, and loan-recall
/// grounding check for JSON-formatted replies (face-to-face, phone, group chat).
pub fn temporal_match_issue(world: &World, career: &Career, context: &str, reply: &str) -> Option<String> {
    let problems = detect_context_issues(world, career, context, reply);
    if problems.is_empty() {
        None
    } else {
        Some(format!(
            "{} Answer again in the exact same JSON form, fixing the mistake naturally without inventing any training changes.",
            problems.join(" ")
        ))
    }
}

/// Same grounding checks as [`temporal_match_issue`], formatted for plain-text
/// replies (KickChat DMs and Quick Words) so retries never ask for JSON.
pub fn temporal_match_issue_plain(world: &World, career: &Career, context: &str, reply: &str) -> Option<String> {
    let problems = detect_context_issues(world, career, context, reply);
    if problems.is_empty() {
        None
    } else {
        Some(format!(
            "{} Reply again in 1-2 short plain-text sentences (no JSON, no quotes), fixing the mistake naturally.",
            problems.join(" ")
        ))
    }
}

fn detect_context_issues(world: &World, career: &Career, context: &str, reply: &str) -> Vec<String> {
    if !checking() || reply.trim().is_empty() {
        return Vec::new();
    }

    let club = career.club_id;
    let ctx_low = context.to_lowercase();
    let low = reply.to_lowercase().replace('’', "'");
    let mut problems: Vec<String> = Vec::new();

    // 1–3. Upcoming / today's fixture checks (skipped if today's match is already finished).
    if !super::today_fixture(career).is_some_and(|f| f.result.is_some()) {
        if let Some(f) = career.next_fixture() {
            let days = career.date.days_until(f.date);
            if (0..=14).contains(&days) {
                let opp_id = if f.home == club { f.away } else { f.home };
                let opp_club = world.club(opp_id);
                let opp_name = opp_club.map(|c| c.name.as_str()).unwrap_or("the opposition");
                let opp_short = opp_club.map(|c| c.short_name.as_str()).unwrap_or(opp_name);
                let opp_low = opp_name.to_lowercase();
                let opp_short_low = opp_short.to_lowercase();

                if ctx_low.contains("matchday today")
                    || ctx_low.contains("next match (")
                    || ctx_low.contains(&opp_low)
                    || ctx_low.contains(&opp_short_low)
                {
                    let venue = world
                        .club(f.home)
                        .and_then(|c| world.stadium(c.stadium_id))
                        .map(|s| s.name.clone())
                        .unwrap_or_else(|| "the stadium".into());
                    let ko = crate::career::tv::clock(f.ko());
                    let date_label = super::date_with_weekday(f.date);

                    let match_tomorrow_phrases = [
                        "tomorrow's match",
                        "tomorrow's game",
                        "tomorrow's fixture",
                        "tomorrow's clash",
                        "tomorrow's trip",
                        "tomorrow's kick-off",
                        "tomorrow's kickoff",
                        "match tomorrow",
                        "game tomorrow",
                        "fixture tomorrow",
                        "clash tomorrow",
                        "play tomorrow",
                        "playing tomorrow",
                        "kick-off tomorrow",
                        "kickoff tomorrow",
                        "trip tomorrow",
                        "ready for tomorrow",
                        "ahead of tomorrow",
                        "for tomorrow",
                    ];
                    let match_today_phrases = [
                        "today's match",
                        "today's game",
                        "today's fixture",
                        "today's clash",
                        "today's kick-off",
                        "today's kickoff",
                        "match today",
                        "game today",
                        "fixture today",
                        "clash today",
                        "play today",
                        "playing today",
                        "kick-off today",
                        "kickoff today",
                        "kick-off tonight",
                        "kickoff tonight",
                        "match tonight",
                        "game tonight",
                        "matchday today",
                    ];

                    let mentions_match_word = [
                        "match", "game", "fixture", "clash", "kick-off", "kickoff", "trip", "marking", "lineup", "line-up", "tactic", "pressing",
                        "leg", "tie", "points",
                    ]
                    .iter()
                    .any(|w| contains_word(&low, w))
                        || contains_word(&low, &opp_low)
                        || contains_word(&low, &opp_short_low);

                    if days == 0 {
                        // 1a. On matchday: forbid calling today's match "tomorrow".
                        if contains_word(&low, "tomorrow") || contains_word(&low, "tomorrow's") {
                            let explicitly_post_match_recovery = (contains_word(&low, "today") || contains_word(&low, "tonight"))
                                && (contains_word(&low, "recovery") || contains_word(&low, "rest") || contains_word(&low, "training"))
                                && !match_tomorrow_phrases.iter().any(|p| low.contains(p));
                            let explicit_match_tomorrow = match_tomorrow_phrases.iter().any(|p| low.contains(p))
                                || low.contains(&format!("{opp_low} tomorrow"))
                                || low.contains(&format!("{opp_short_low} tomorrow"))
                                || low.contains(&format!("tomorrow against {opp_low}"))
                                || low.contains(&format!("tomorrow against {opp_short_low}"))
                                || low.contains(&format!("tomorrow's trip to {opp_low}"))
                                || low.contains(&format!("tomorrow's trip to {opp_short_low}"));

                            if explicit_match_tomorrow || (mentions_match_word && !explicitly_post_match_recovery) {
                                problems.push(format!(
                                    "You referred to today's match as 'tomorrow', which is WRONG. Today IS matchday — kick-off against {opp_name} is TODAY at {ko}."
                                ));
                            }
                        }
                    } else if days == 1 {
                        // 1b. Pre-match day: forbid calling tomorrow's match "today".
                        let said_match_today = match_today_phrases.iter().any(|p| low.contains(p))
                            || low.contains(&format!("{opp_low} today"))
                            || low.contains(&format!("{opp_short_low} today"))
                            || low.contains(&format!("today against {opp_low}"))
                            || low.contains(&format!("today against {opp_short_low}"));
                        if said_match_today {
                            problems.push(format!(
                                "You referred to the {opp_name} match as 'today', which is WRONG. The match against {opp_name} is TOMORROW ({date_label}, kick-off {ko}), NOT today."
                            ));
                        }
                    } else {
                        // 1c. Match is in 2+ days: forbid calling it "today" or "tomorrow".
                        let said_match_today = match_today_phrases.iter().any(|p| low.contains(p))
                            || low.contains(&format!("{opp_low} today"))
                            || low.contains(&format!("{opp_short_low} today"));
                        let said_match_tomorrow = match_tomorrow_phrases.iter().any(|p| p != &"for tomorrow" && low.contains(p))
                            || low.contains(&format!("{opp_low} tomorrow"))
                            || low.contains(&format!("{opp_short_low} tomorrow"))
                            || low.contains(&format!("tomorrow against {opp_low}"))
                            || low.contains(&format!("tomorrow against {opp_short_low}"));
                        if said_match_today || said_match_tomorrow {
                            problems.push(format!(
                                "You got the match date WRONG. The next match against {opp_name} is in {days} days ({date_label}, kick-off {ko}) — NOT today and NOT tomorrow."
                            ));
                        }
                    }

                    // 2. Venue check (HOME vs AWAY) whenever the reply explicitly talks about the upcoming match/opponent.
                    if !f.neutral && mentions_match_word {
                        let day_desc = match days {
                            0 => "Today's match".to_string(),
                            1 => "Tomorrow's match".to_string(),
                            d => format!("The upcoming match in {d} days ({date_label})"),
                        };
                        if f.home == club {
                            let away_phrases = [
                                format!("trip to {opp_low}"),
                                format!("trip to {opp_short_low}"),
                                format!("away at {opp_low}"),
                                format!("away at {opp_short_low}"),
                                format!("away to {opp_low}"),
                                format!("away to {opp_short_low}"),
                                format!("travelling to {opp_low}"),
                                format!("traveling to {opp_low}"),
                                format!("travelling up to {opp_low}"),
                                format!("traveling up to {opp_low}"),
                                "away trip".into(),
                                "away game".into(),
                                "away match".into(),
                            ];
                            let opp_stadium = opp_club
                                .and_then(|c| world.stadium(c.stadium_id))
                                .map(|s| s.name.to_lowercase())
                                .filter(|s| !s.is_empty());
                            let wrong_venue = away_phrases.iter().any(|p| low.contains(p))
                                || opp_stadium.as_deref().is_some_and(|st| low.contains(&format!("at {st}")));
                            if wrong_venue {
                                problems.push(format!(
                                    "You called the {opp_name} match an away trip, which is WRONG. {day_desc} against {opp_name} is at HOME at {venue} — we are NOT travelling away."
                                ));
                            }
                        } else if f.away == club {
                            let own_stadium = world
                                .club(club)
                                .and_then(|c| world.stadium(c.stadium_id))
                                .map(|s| s.name.to_lowercase())
                                .filter(|s| !s.is_empty());
                            let wrong_venue = low.contains("home game")
                                || low.contains("home match")
                                || low.contains("playing at home")
                                || own_stadium.as_deref().is_some_and(|st| low.contains(&format!("at {st}")));
                            if wrong_venue {
                                problems.push(format!(
                                    "You called the {opp_name} match a home match, which is WRONG. {day_desc} against {opp_name} is AWAY at {venue}."
                                ));
                            }
                        }
                    }

                    // 3. Friendly-stakes check: forbid calling a non-competitive friendly an away leg, cup tie, or league points match.
                    if f.kind == crate::career::FixtureKind::Friendly && mentions_match_word {
                        let competitive_mislabels = [
                            "away leg",
                            "first leg",
                            "second leg",
                            "1st leg",
                            "2nd leg",
                            "cup tie",
                            "knockout tie",
                            "league points",
                            "three points",
                            "3 points",
                            "vital points",
                            "crucial points",
                        ];
                        let negated = low.contains("not a cup")
                            || low.contains("not an away leg")
                            || low.contains("just a friendly")
                            || low.contains("only a friendly");
                        if !negated && competitive_mislabels.iter().any(|p| low.contains(p)) {
                            problems.push(format!(
                                "You described the {opp_name} match as a competitive tie or points fixture, which is WRONG. It is a NON-COMPETITIVE FRIENDLY for fitness and rotation — never call it an away leg, cup tie, or points match."
                            ));
                        }
                    }
                }
            }
        }
    }

    // 4. Rest-day training check: forbid claiming the squad is training today on a squad rest day.
    if super::today_fixture(career).is_none()
        && super::whereabouts::is_squad_rest_day(&crate::career::training::day_plan(world, career, career.date))
        && (ctx_low.contains("squad rest day") || ctx_low.contains("training ground"))
    {
        let training_claims = [
            "back at training",
            "at training today",
            "in training today",
            "out on the training pitch",
            "running training",
            "running recovery",
            "finished training",
            "after training today",
            "training session today",
            "watching training",
            "watch training",
            "squad training today",
        ];
        let rest_negated = low.contains("no training")
            || low.contains("no team training")
            || low.contains("not training")
            || low.contains("rest day")
            || low.contains("day off")
            || low.contains("squad is off")
            || low.contains("players are off")
            || low.contains("back tomorrow");
        if !rest_negated && training_claims.iter().any(|p| low.contains(p)) {
            problems.push(
                "You claimed the squad is training today, which is WRONG. Today is a SQUAD REST DAY — there is NO team training session and the first-team squad is off."
                    .into(),
            );
        }
    }

    // 5. Bogus loan-recall check: forbid inventing recall dates or plans when no loanee is eligible/scheduled for recall.
    if !super::role_brief::has_active_recall_candidate(world, career, club)
        && (ctx_low.contains("out on loan")
            || ctx_low.contains("loan policy")
            || ctx_low.contains("no urgent recalls")
            || ctx_low.contains("director of football")
            || ctx_low.contains("technical director")
            || ctx_low.contains("loan manager"))
    {
        let recall_claims = [
            "recall date",
            "recall dates",
            "recalling ",
            "recalled ",
            "recall them",
            "recall him",
            "scheduled for recall",
            "planned recall",
            "back in position for",
        ];
        let recall_negated = low.contains("no recall")
            || low.contains("not recalling")
            || low.contains("aren't recalling")
            || low.contains("won't recall")
            || low.contains("not scheduled for recall")
            || low.contains("no plans to recall")
            || low.contains("staying on loan")
            || low.contains("stay on loan")
            || low.contains("can't recall")
            || low.contains("cannot recall");
        if !recall_negated && recall_claims.iter().any(|p| low.contains(p)) {
            problems.push(
                "You claimed players on loan are being recalled or have recall dates aligned with an upcoming fixture, which is WRONG. NO loanees are scheduled for recall — they stay at their loan clubs."
                    .into(),
            );
        }
    }

    // 6. Non-existent / non-squad player confabulation check: if the prompt injected a
    //    `Fact check: There is NO player or staff member named '<Name>'` warning, forbid
    //    accepting, evaluating, or inventing match performances for that name.
    const NO_PLAYER_PREFIX: &str = "fact check: there is no player or staff member named '";
    let mut scan_from = 0usize;
    while let Some(rel) = ctx_low[scan_from..].find(NO_PLAYER_PREFIX) {
        let start = scan_from + rel + NO_PLAYER_PREFIX.len();
        let Some(end_rel) = ctx_low[start..].find('\'') else { break };
        let fake_name = ctx_low[start..start + end_rel].trim();
        scan_from = start + end_rel + 1;
        if fake_name.is_empty() {
            continue;
        }
        let surname = fake_name.split_whitespace().last().unwrap_or(fake_name);
        let mentioned = contains_word(&low, fake_name) || (surname.len() >= 4 && contains_word(&low, surname));
        if mentioned {
            let denial_cues = [
                "don't know",
                "do not know",
                "not in our",
                "not in the squad",
                "not on our",
                "isn't in",
                "is not in",
                "isn't at",
                "is not at",
                "not at the club",
                "not at ",
                "aren't at",
                "no one named",
                "no one called",
                "nobody named",
                "nobody called",
                "no player named",
                "no player called",
                "don't have a",
                "do not have a",
                "haven't got",
                "never heard of",
                "doesn't ring a bell",
                "ring a bell",
                "doesn't play for",
                "not one of ours",
                "not our player",
                "who is ",
                "who's ",
                "who?",
                "wrong name",
                "no such",
                "not on the books",
                "not part of the club",
                "isn't a player",
                "not a player here",
                "not in my",
                "not listed",
                "no record",
            ];
            let denied = denial_cues.iter().any(|c| low.contains(c));
            if !denied {
                problems.push(format!(
                    "You spoke about '{fake_name}' as if they were a real squad player, which is WRONG. There is NO player or staff member named '{fake_name}' at the club — tell the manager plainly you don't know who they mean or that they are not in the squad."
                ));
            }
        }
    }

    problems
}

/// Returns true if `first` + `last` matches any real person in the world (exact pair or alias).
fn person_exists_pair(world: &World, career: &Career, w1: &str, w2: &str) -> bool {
    let pair = format!("{w1} {w2}");
    if let Some(me) = career.profile.name() {
        if me.to_lowercase() == pair {
            return true;
        }
    }
    let matches_person = |p: &crate::model::Person| {
        let f = norm(&p.first_name);
        let l = norm(&p.last_name);
        (f == w1 && l == w2)
            || (f.split_whitespace().next() == Some(w1) && l == w2)
            || p.aliases.iter().any(|a| a.to_lowercase() == pair)
    };
    world.players.iter().any(|p| matches_person(&p.person))
        || world.staff.iter().any(|s| matches_person(&s.person))
        || world.owners.iter().any(|o| matches_person(&o.person))
        || world.agents.iter().any(|a| matches_person(&a.person))
        || world.journalists.iter().any(|j| matches_person(&j.person))
        || world.referees.iter().any(|r| matches_person(&r.person))
}

fn club_person_matches_word(world: &World, career: &Career, w: &str) -> bool {
    let club_id = career.club_id;
    let matches = |p: &crate::model::Person| {
        norm(&p.last_name) == w
            || norm(&p.first_name) == w
            || p.aliases.iter().any(|a| norm(a) == w)
    };
    world.squad(club_id).any(|p| matches(&p.person))
        || world.club_staff(club_id).any(|s| matches(&s.person))
        || world.club(club_id).and_then(|c| world.owner(c.owner_id)).is_some_and(|o| matches(&o.person))
        || career.profile.name().is_some_and(|n| words_of(&n).any(|x| x == w))
}

fn is_non_person_entity_phrase(world: &World, phrase: &str) -> bool {
    world.clubs.iter().any(|c| {
        c.name.to_lowercase() == phrase || c.short_name.to_lowercase() == phrase || c.nickname.to_lowercase() == phrase
    }) || world.stadiums.iter().any(|s| s.name.to_lowercase() == phrase)
        || world.competitions.iter().any(|c| c.name.to_lowercase() == phrase || c.short_name.to_lowercase() == phrase)
        || world.nations.iter().any(|n| n.name.to_lowercase() == phrase)
        || world.cities.iter().any(|c| c.name.to_lowercase() == phrase)
        || world.regions.iter().any(|r| r.name.to_lowercase() == phrase)
        || world.agencies.iter().any(|a| a.name.to_lowercase() == phrase)
        || world.media_outlets.iter().any(|m| m.name.to_lowercase() == phrase)
        || world.associations.iter().any(|a| a.name.to_lowercase() == phrase || a.short_name.to_lowercase() == phrase)
}

fn is_non_person_entity_word(world: &World, w: &str) -> bool {
    let has = |s: &str| words_of(s).any(|x| x == w);
    world.clubs.iter().any(|c| has(&c.name) || has(&c.short_name) || has(&c.nickname) || has(&c.town))
        || world.stadiums.iter().any(|s| has(&s.name) || has(&s.town))
        || world.competitions.iter().any(|c| has(&c.name) || has(&c.short_name))
        || world.nations.iter().any(|n| has(&n.name))
        || world.cities.iter().any(|c| has(&c.name))
        || world.regions.iter().any(|r| has(&r.name))
}

fn is_known_first_name(world: &World, w: &str) -> bool {
    world.players.iter().any(|p| norm(&p.person.first_name) == w)
        || world.staff.iter().any(|s| norm(&s.person.first_name) == w)
}

fn is_known_last_name(world: &World, w: &str) -> bool {
    world.players.iter().any(|p| norm(&p.person.last_name) == w)
        || world.staff.iter().any(|s| norm(&s.person.last_name) == w)
}

/// Detects capitalized person-name candidates in plain user text that do NOT match
/// anyone at the club (or for 2-word full names, anyone in the save at all).
/// Used to inject an explicit pre-prompt negative fact check so local LLMs never
/// "yes-and" nonexistent players like "Marcus Sterling".
pub fn unknown_person_mentions(world: &World, career: &Career, text: &str) -> Vec<String> {
    let plain = super::mentions::plain(text);
    // Tokenize into (raw, lower_norm, is_capitalized, at_sentence_start, prev_lower)
    let mut tokens: Vec<(String, String, bool, bool)> = Vec::new();
    let mut cur = String::new();
    let mut at_start = true;
    let flush = |cur: &mut String, at_start: &mut bool, tokens: &mut Vec<(String, String, bool, bool)>| {
        if cur.is_empty() {
            return;
        }
        let raw = cur.trim_matches(|c: char| c == '\'' || c == '-').to_string();
        cur.clear();
        if raw.is_empty() {
            return;
        }
        let cap = raw.chars().next().is_some_and(|c| c.is_uppercase()) && raw.chars().any(|c| c.is_lowercase());
        let n = norm(&raw);
        let stripped = raw.strip_suffix("'s").or_else(|| raw.strip_suffix("’s")).unwrap_or(&raw).to_string();
        tokens.push((stripped, n, cap, *at_start));
        *at_start = false;
    };
    for c in plain.chars() {
        if c.is_alphanumeric() || c == '\'' || c == '’' || c == '-' {
            cur.push(if c == '’' { '\'' } else { c });
        } else {
            flush(&mut cur, &mut at_start, &mut tokens);
            if ".!?:;\"“”()\n—–…".contains(c) {
                at_start = true;
            }
        }
    }
    flush(&mut cur, &mut at_start, &mut tokens);

    let mut out: Vec<String> = Vec::new();
    let mut consumed = vec![false; tokens.len()];

    const NON_PERSON_SECOND: &[&str] = &[
        "united", "city", "town", "fc", "afc", "albion", "rovers", "athletic", "wanderers", "county", "rangers", "hotspur", "villa", "palace",
        "forest", "park", "stadium", "arena", "road", "lane", "ground", "field", "league", "cup", "trophy", "shield", "division", "championship",
        "shape", "press", "pressing", "play", "block", "training", "session", "recovery", "mastery", "pieces", "prep", "tactics", "formation",
        "room", "table", "tables", "screen", "board", "talk", "talks", "meeting", "conference", "window", "day", "week", "month", "year",
    ];

    // Pass 1: Adjacent capitalized pairs ("Marcus Sterling")
    for i in 0..tokens.len().saturating_sub(1) {
        let (raw1, n1, cap1, _) = &tokens[i];
        let (raw2, n2, cap2, start2) = &tokens[i + 1];
        if !cap1 || !cap2 || *start2 || n1.len() < 2 || n2.len() < 2 {
            continue;
        }
        if n1.chars().any(|c| c.is_ascii_digit()) || n2.chars().any(|c| c.is_ascii_digit()) {
            continue;
        }
        if COMMON.contains(&n1.as_str()) || COMMON.contains(&n2.as_str()) || NON_PERSON_SECOND.contains(&n2.as_str()) {
            continue;
        }
        let pair = format!("{n1} {n2}");
        if is_non_person_entity_phrase(world, &pair) || person_exists_pair(world, career, n1, n2) {
            consumed[i] = true;
            consumed[i + 1] = true;
            continue;
        }
        // Treat as a person-name pair if token 1 looks like a given name (non-English or known
        // first name in the world) OR token 2 looks like a non-English/known surname. This catches
        // realistic names whose surname is also an English word (e.g., "Marcus Sterling", "Tom Cook").
        let first_looks_name = !is_english(n1) || is_known_first_name(world, n1);
        let second_looks_name = !is_english(n2) || is_known_last_name(world, n2) || FAMOUS.contains(&n2.as_str());
        let looks_like_name = first_looks_name || (second_looks_name && !NON_PERSON_SECOND.contains(&n1.as_str()));
        if looks_like_name {
            let display = format!("{raw1} {raw2}");
            if !out.iter().any(|x| x.eq_ignore_ascii_case(&display)) {
                out.push(display);
            }
            consumed[i] = true;
            consumed[i + 1] = true;
        }
    }

    // Pass 2: Standalone capitalized name candidate mid-sentence or after a person-reference cue
    // (e.g., "How did Sterling play?" or "What about Sterling?").
    const CUE_WORDS: &[&str] = &[
        "about", "did", "was", "is", "how's", "hows", "drop", "start", "bench", "play", "played", "sell", "keep", "sign", "buy", "rate", "trust",
        "bring", "with", "for", "from", "of",
    ];
    for i in 0..tokens.len() {
        if consumed[i] {
            continue;
        }
        let (raw, n, cap, start) = &tokens[i];
        if !cap || n.len() < 3 || n.chars().any(|c| c.is_ascii_digit()) {
            continue;
        }
        if COMMON.contains(&n.as_str())
            || NON_PERSON_SECOND.contains(&n.as_str())
            || club_person_matches_word(world, career, n)
            || is_non_person_entity_word(world, n)
        {
            continue;
        }
        let prev_cue = i > 0 && CUE_WORDS.contains(&tokens[i - 1].1.as_str());
        let unknown_word = !is_english(n);
        let famous_or_cued_proper = FAMOUS.contains(&n.as_str()) || (prev_cue && !*start);
        if (!*start && (unknown_word || famous_or_cued_proper)) || (*start && (unknown_word || FAMOUS.contains(&n.as_str()))) {
            if !out.iter().any(|x| x.eq_ignore_ascii_case(raw)) {
                out.push(raw.clone());
            }
        }
    }

    out.truncate(3);
    out
}

/// Finds real club squad players (or uniquely named club staff) mentioned in plain text
/// without `@[...](...)` markup, so the prompt can auto-inject their real stats and
/// last-match performance.
pub fn plain_text_club_mentions(world: &World, career: &Career, text: &str) -> Vec<super::mentions::Mention> {
    let plain = super::mentions::plain(text);
    let low = plain.to_lowercase();
    let club_id = career.club_id;
    let mut out: Vec<super::mentions::Mention> = Vec::new();
    let squad: Vec<&crate::model::Player> = world.squad(club_id).collect();
    for p in &squad {
        let full = p.person.full_name().to_lowercase();
        let last = p.person.last_name.to_lowercase();
        let unique_last = last.len() >= 4
            && !is_english(&last)
            && squad.iter().filter(|other| other.person.last_name.eq_ignore_ascii_case(&p.person.last_name)).count() == 1;
        let hit = (full.len() >= 4 && contains_word(&low, &full)) || (unique_last && contains_word(&low, &last));
        if hit {
            if let Some(m) = super::mentions::of_who(world, career, super::Who::Player(p.id)) {
                if !out.contains(&m) {
                    out.push(m);
                }
            }
        }
    }
    out.truncate(3);
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn known(words: &[&str]) -> Known {
        Known { world_words: None, words: words.iter().map(|w| w.to_lowercase()).collect() }
    }

    #[test]
    fn catches_outside_names() {
        let k = known(&["chelsea", "tom", "baker", "stamford", "bridge"]);
        let bad = unknown(&k, "Reminds me of when Drogba used to bully defenders at Stamford Bridge. Tom Baker could learn from it.");
        assert_eq!(bad, vec!["Drogba".to_string()]);
        let bad = unknown(&k, "Messi would have scored that. Honestly, Guardiola teams press like this.");
        assert!(bad.iter().any(|b| b == "Messi"));
        assert!(bad.iter().any(|b| b == "Guardiola"));
        assert!(unknown(&k, "Honestly, Boss, I'm fine. Chelsea are flying and I want to play on Saturday.").is_empty());
    }

    #[test]
    fn names_in_the_save_are_fine() {
        let k = known(&["lionel", "messi", "barcelona"]);
        assert!(unknown(&k, "Messi is in great form for Barcelona.").is_empty());
    }

    #[test]
    fn invented_names_mid_sentence_are_caught() {
        let k = known(&["tom"]);
        assert_eq!(unknown(&k, "I spoke to Jürgen Halvorsen about it."), vec!["Jürgen".to_string(), "Halvorsen".to_string()]);
    }

    #[test]
    fn invented_names_starting_a_sentence_are_caught() {
        let k = known(&["tom"]);
        assert_eq!(unknown(&k, "Kowalski was brilliant yesterday."), vec!["Kowalski".to_string()]);
        assert_eq!(unknown(&k, "Great save. Halvorsen’s pace is scary."), vec!["Halvorsen".to_string()]);
        // Ordinary words, contractions and hyphenated words that start a sentence are fine.
        let fine = "Honestly, boss. Brilliant stuff! Reminds me of home. Shouldn't we rest him? Don't worry. \
                    We're ready. Let's go. Well-played. Gutted, mate. Cheers. Tom is fit. \"Absolutely.\" Gaffer, listen.";
        assert!(unknown(&k, fine).is_empty(), "{:?}", unknown(&k, fine));
    }

    #[test]
    fn strip_handles_curly_apostrophes_and_possessives() {
        let k = known(&["tom"]);
        let text = "We should sign O’Connor this window. I am happy here.";
        assert_eq!(strip(text, &unknown(&k, text)), "I am happy here.");
        let text = "I loved Halvorsen’s pace. Halvorsen is quick. I am happy here.";
        assert_eq!(strip(text, &unknown(&k, text)), "I am happy here.");
        assert_eq!(strip("Halvorsen is quick. Fine.", &["Halvorsen's".into()]), "Fine.");
    }

    #[test]
    fn strip_drops_only_the_bad_sentences() {
        let s = strip("I'm happy here. Drogba was a hero of mine! Let's win on Saturday.", &["Drogba".into()]);
        assert_eq!(s, "I'm happy here. Let's win on Saturday.");
        assert_eq!(strip("Drogba!", &["Drogba".into()]), "");
    }
}
