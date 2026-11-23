//! Guards that keep generated names fictional (see [`BLOCK_REAL_NAMES`]).

use std::collections::HashSet;

use crate::pack::BlocklistDef;

/// The one switch for the real-name block. While it is `false` the
/// generator may produce real club, ground and player names (Khai is
/// testing against real data); set it to `true` before the public release
/// so every bundled pack's `blocklist.json` applies again, then un-ignore
/// the tests in `tests/fictional.rs`.
pub const BLOCK_REAL_NAMES: bool = false;

/// Lower-case, strip punctuation, treat "&" as "and" and drop "fc"/"afc".
pub fn normalize(name: &str) -> String {
    let cleaned: String = name.to_lowercase().replace('&', " and ").chars().map(|c| if c.is_alphanumeric() { c } else { ' ' }).collect();
    cleaned.split_whitespace().filter(|w| *w != "fc" && *w != "afc").collect::<Vec<_>>().join(" ")
}

#[derive(Debug, Clone)]
pub struct NameFilter {
    clubs: HashSet<String>,
    stadiums: HashSet<String>,
    people: HashSet<String>,
    words: Vec<String>,
}

impl NameFilter {
    pub fn new(list: &BlocklistDef) -> Self {
        let set = |v: &[String]| v.iter().map(|s| normalize(s)).collect::<HashSet<_>>();
        NameFilter {
            clubs: set(&list.clubs),
            stadiums: set(&list.stadiums),
            people: set(&list.people),
            words: list.words.iter().map(|w| normalize(w)).collect(),
        }
    }

    pub fn club_allowed(&self, name: &str) -> bool {
        let n = normalize(name);
        if self.clubs.contains(&n) {
            return false;
        }
        let padded = format!(" {n} ");
        !self.words.iter().any(|w| padded.contains(&format!(" {w} ")))
    }

    pub fn stadium_allowed(&self, name: &str) -> bool {
        !self.stadiums.contains(&normalize(name))
    }

    pub fn person_allowed(&self, first: &str, last: &str) -> bool {
        !self.people.contains(&normalize(&format!("{first} {last}")))
    }

    /// True when free text names no blocked person or club (the
    /// celebrity filter for image prompts).
    pub fn text_allowed(&self, text: &str) -> bool {
        let padded = format!(" {} ", normalize(text));
        let hit = |n: &String| !n.is_empty() && padded.contains(&format!(" {n} "));
        !self.people.iter().any(hit) && !self.clubs.iter().any(hit)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn filter() -> NameFilter {
        NameFilter::new(&BlocklistDef {
            clubs: vec!["Brighton & Hove Albion".into(), "Bristol City".into()],
            stadiums: vec!["St James' Park".into()],
            people: vec!["Harry Kane".into()],
            words: vec!["Hotspur".into(), "North End".into()],
        })
    }

    #[test]
    fn blocks_real_clubs_in_any_spelling() {
        let f = filter();
        assert!(!f.club_allowed("Bristol City"));
        assert!(!f.club_allowed("bristol city fc"));
        assert!(!f.club_allowed("Brighton and Hove Albion"));
        assert!(f.club_allowed("Bristol Athletic"));
    }

    #[test]
    fn blocks_reserved_words() {
        let f = filter();
        assert!(!f.club_allowed("Leeds Hotspur"));
        assert!(!f.club_allowed("Hull North End"));
        assert!(f.club_allowed("Northend Rovers"));
    }

    #[test]
    fn blocks_stadiums_and_people() {
        let f = filter();
        assert!(!f.stadium_allowed("St James Park"));
        assert!(!f.person_allowed("harry", "KANE"));
        assert!(f.person_allowed("Harry", "Kershaw"));
    }
}
