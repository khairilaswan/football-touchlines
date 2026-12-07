//! The team's playing style as the world sees it.
//!
//! Every competitive match counts towards the style the team played (from
//! its instructions: possession, pressing, direct, counter or balanced) and
//! how entertaining it was. Once a month the board and the fans give their
//! verdict: the board against the owner's philosophy (attacking football,
//! keeping the ball, defending well), the fans against what their culture
//! wants (affluent family crowds like to be entertained, hardcore terraces
//! like intensity) and the goals they saw. The verdicts move the board's
//! confidence and the fans' mood, and the fans say so on Kickfeed.
//!
//! A style played the same way season after season, and played well, gets
//! famous: it gets a name ("Smith-ball"), the papers write about it, the
//! fans expect it, and the sharpest AI managers prepare for it.

use serde::{Deserialize, Serialize};

use crate::career::extra::clubhouse::Aim;
use crate::career::kickfeed::{self, Author, Draft, PostKind, Tone};
use crate::career::news::{self, Category};
use crate::career::{Career, Fixture, FixtureKind};
use crate::matchsim::{MatchOutcome, TeamSheet};
use crate::model::{PlayingStyle, World};
use crate::tactics::{Instructions, OnWin};

crate::knobs! {
    KNOBS in "tactics.style", group "board", section "Playing style: verdicts and fame";
    /// Competitive matches in a month before the board and fans judge the style.
    pub MIN_MATCHES: u8 = 3 => [1, 8];
    /// Board confidence moved by a monthly verdict (each step, up to two).
    pub BOARD_STEP: f32 = 1.2 => [0.0, 5.0];
    /// Fan mood (-100 to 100) moved by a monthly verdict (each step, up to two).
    pub FAN_STEP: i32 = 4 => [0, 20];
    /// Goals for and against per match that the fans find entertaining.
    pub ENTERTAINING_GOALS: f32 = 2.8 => [1.0, 5.0];
    /// Fame gained by a season played in one style (times the share of matches squared and the points rate).
    pub FAME_GAIN: f32 = 40.0 => [0.0, 100.0];
    /// Fame kept when the team changes its style.
    pub FAME_KEPT_ON_CHANGE: f32 = 0.5 => [0.0, 1.0];
    /// Fame at which a style gets a name.
    pub FAMOUS_FROM: f32 = 60.0 => [10.0, 100.0];
    /// Fame below which a famous style is forgotten.
    pub FORGOTTEN_BELOW: f32 = 35.0 => [0.0, 100.0];
}

pub const STYLES: [PlayingStyle; 5] = [PlayingStyle::Possession, PlayingStyle::Pressing, PlayingStyle::Direct, PlayingStyle::Counter, PlayingStyle::Balanced];

pub fn index(s: PlayingStyle) -> usize {
    STYLES.iter().position(|x| *x == s).unwrap_or(4)
}

pub fn label(s: PlayingStyle) -> &'static str {
    match s {
        PlayingStyle::Possession => "Possession football",
        PlayingStyle::Pressing => "High pressing",
        PlayingStyle::Direct => "Direct football",
        PlayingStyle::Counter => "Counter-attacking",
        PlayingStyle::Balanced => "Balanced",
    }
}

/// A style's famous name, from the manager's surname.
fn famous_name(s: PlayingStyle, surname: &str) -> Option<String> {
    Some(match s {
        PlayingStyle::Possession => format!("{surname}-ball"),
        PlayingStyle::Pressing => format!("the {surname} press"),
        PlayingStyle::Direct => format!("{surname}'s route one"),
        PlayingStyle::Counter => format!("the {surname} counter"),
        PlayingStyle::Balanced => return None,
    })
}

/// The style a set of instructions plays.
pub fn classify(i: &Instructions) -> PlayingStyle {
    let f = |v: u8| f32::from(v) / 100.0;
    let pressing = (f(i.pressing) + f(i.engagement) + f(i.line_height)) / 3.0;
    let possession = ((1.0 - f(i.directness)) * 2.0 + (1.0 - f(i.tempo))) / 3.0;
    let direct = (f(i.directness) * 2.0 + f(i.tempo)) / 3.0;
    let counter = ((1.0 - f(i.line_height)) + (1.0 - f(i.engagement)) + if matches!(i.on_win, OnWin::Counter) { 1.0 } else { 0.4 }) / 3.0;
    let scores = [possession, pressing, direct, counter];
    let (k, best) = scores.iter().enumerate().max_by(|a, b| a.1.total_cmp(b.1)).unwrap();
    if *best < 0.6 {
        return PlayingStyle::Balanced;
    }
    STYLES[k]
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Famous {
    pub name: String,
    pub style: PlayingStyle,
    pub since: i32,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Verdict {
    pub date: crate::date::Date,
    pub style: PlayingStyle,
    /// -2 to 2.
    pub board: i8,
    pub fans: i8,
    pub board_text: String,
    pub fans_text: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct StyleSeason {
    pub year: i32,
    pub style: PlayingStyle,
    /// Share of matches played in it, 0 to 1.
    pub share: f32,
    pub points_rate: f32,
    pub fame: f32,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct StyleState {
    /// This season's competitive matches by style (index in `STYLES`).
    pub tally: [u16; 5],
    /// This month's matches: by style, and goals for and against.
    pub month: [u16; 5],
    pub month_goals: u16,
    pub month_matches: u16,
    pub fame: f32,
    pub famous: Option<Famous>,
    pub verdicts: Vec<Verdict>,
    pub seasons: Vec<StyleSeason>,
}

impl StyleState {
    pub fn dominant(counts: &[u16; 5]) -> Option<(PlayingStyle, f32)> {
        let total: u16 = counts.iter().sum();
        if total == 0 {
            return None;
        }
        let (k, n) = counts.iter().enumerate().max_by_key(|(_, n)| **n).unwrap();
        Some((STYLES[k], f32::from(*n) / f32::from(total)))
    }
}

/// After the career club's competitive match.
pub fn after_match(_world: &mut World, career: &mut Career, fixture: &Fixture, ours: &TeamSheet, outcome: &MatchOutcome) {
    if fixture.kind == FixtureKind::Friendly {
        return;
    }
    let k = index(classify(&ours.instructions));
    let st = &mut career.extra.tactics_plus.style;
    st.tally[k] += 1;
    st.month[k] += 1;
    st.month_matches += 1;
    st.month_goals += u16::from(outcome.home_goals) + u16::from(outcome.away_goals);
}

/// What the board wants, from the owner's philosophy.
pub fn board_wants(career: &Career) -> Vec<PlayingStyle> {
    let aims = &career.extra.clubhouse.vision;
    let mut v = Vec::new();
    for a in aims {
        match a {
            Aim::Attack => v.extend([PlayingStyle::Pressing, PlayingStyle::Possession, PlayingStyle::Direct]),
            Aim::Possession => v.push(PlayingStyle::Possession),
            Aim::Defence => v.extend([PlayingStyle::Counter, PlayingStyle::Balanced]),
            _ => {}
        }
    }
    v.dedup();
    v
}

/// What the fans want, from their culture.
pub fn fans_want(world: &World, career: &Career) -> Vec<PlayingStyle> {
    let Some(c) = world.club(career.club_id) else { return vec![] };
    let f = &c.record.supporters.culture;
    if let Some(famous) = &career.extra.tactics_plus.style.famous {
        // Once the style is famous, it is theirs.
        return vec![famous.style];
    }
    let mut v = Vec::new();
    if f.hardcore_pct + f.core_pct >= 60 || f.temperament >= 65 {
        v.extend([PlayingStyle::Pressing, PlayingStyle::Direct]);
    }
    if f.family_pct + f.fair_weather_pct >= 45 || f.affluence >= 65 {
        v.push(PlayingStyle::Possession);
    }
    if v.is_empty() {
        v.extend([PlayingStyle::Pressing, PlayingStyle::Possession]);
    }
    v
}

fn opposite(a: PlayingStyle, b: PlayingStyle) -> bool {
    use PlayingStyle::*;
    matches!((a, b), (Possession, Direct) | (Direct, Possession) | (Pressing, Counter) | (Counter, Pressing))
}

fn judge(wants: &[PlayingStyle], got: PlayingStyle) -> i8 {
    if wants.is_empty() {
        0
    } else if wants.contains(&got) {
        1
    } else if wants.iter().any(|w| opposite(*w, got)) {
        -1
    } else {
        0
    }
}

/// On the first of each month: the board's and the fans' verdicts.
pub fn monthly(world: &mut World, career: &mut Career) {
    let st = career.extra.tactics_plus.style.clone();
    let (month, matches, goals) = (st.month, st.month_matches, st.month_goals);
    {
        let s = &mut career.extra.tactics_plus.style;
        s.month = [0; 5];
        s.month_matches = 0;
        s.month_goals = 0;
    }
    if matches < u16::from(MIN_MATCHES()) {
        return;
    }
    let Some((style, _)) = StyleState::dominant(&month) else { return };
    let per_game = f32::from(goals) / f32::from(matches);
    let entertaining = per_game >= ENTERTAINING_GOALS();
    let dull = per_game < ENTERTAINING_GOALS() * 0.6;
    let bw = board_wants(career);
    let fw = fans_want(world, career);
    let mut board = judge(&bw, style);
    let mut fans = judge(&fw, style) + i8::from(entertaining) - i8::from(dull);
    if let Some(f) = &st.famous {
        // Walking away from a famous style upsets everyone.
        if f.style != style {
            board -= 1;
            fans -= 1;
        }
    }
    let (board, fans) = (board.clamp(-2, 2), fans.clamp(-2, 2));
    let name = label(style).to_lowercase();
    let board_text = match board {
        2 | 1 => format!("The board likes the {name}: it is the football the owner wants to see."),
        0 => "The board has no strong view on how the team plays.".to_string(),
        _ => format!(
            "The board is uneasy about the {name}: {}",
            if bw.is_empty() {
                "it is not the club's way.".to_string()
            } else {
                format!("the owner wants {}.", bw.iter().map(|s| label(*s).to_lowercase()).collect::<Vec<_>>().join(" or "))
            }
        ),
    };
    let fans_text = match fans {
        2 => format!("The fans love it: {name} and {per_game:.1} goals a game."),
        1 => format!("The fans like the {name}."),
        0 => "The fans are neither here nor there about the football.".to_string(),
        -1 => format!("The fans are grumbling about the {name}{}.", if dull { " and the lack of goals" } else { "" }),
        _ => format!("The fans are fed up with the football: {name}, {per_game:.1} goals a game."),
    };
    if board != 0 {
        if let Some(cs) = career.clubs.get_mut(&career.club_id) {
            cs.board_confidence = (cs.board_confidence + BOARD_STEP() * f32::from(board)).clamp(0.0, 100.0);
        }
    }
    if fans != 0 {
        career.kickfeed.fan_mood = (i32::from(career.kickfeed.fan_mood) + FAN_STEP() * i32::from(fans)).clamp(-100, 100) as i8;
    }
    if board.abs() >= 1 {
        career.message("Chairman", "The board on our playing style", format!("{board_text} The board will keep judging the style each month."));
    }
    if fans != 0 {
        let w: &World = world;
        let fan_ids = kickfeed::fans_of(w, career, career.club_id);
        if let Some(&fan) = fan_ids.get((career.date.month as usize) % fan_ids.len().max(1)) {
            let (tone, text) = match fans {
                2 => (Tone::Proud, format!("Best football I've seen at this club in years. {per_game:.1} goals a game, proper {name}. Don't change a thing.")),
                1 => (Tone::Happy, format!("Enjoying the {name} this month. Keep it going.")),
                -1 => (Tone::Critical, format!("Not sure about this {name}. Paying good money to watch it.")),
                _ => (Tone::Angry, format!("Another month of {name}. {per_game:.1} goals a game. This isn't our club's football.")),
            };
            kickfeed::publish(w, career, Draft::new(Author::Fan(fan), PostKind::FanTalk, tone, text, 2).topic("playing-style"));
        }
    }
    let s = &mut career.extra.tactics_plus.style;
    s.verdicts.push(Verdict { date: career.date, style, board, fans, board_text, fans_text });
    let n = s.verdicts.len();
    if n > 24 {
        s.verdicts.drain(..n - 24);
    }
}

/// At the season's end: the style's fame grows or fades.
pub fn season_end(world: &mut World, career: &mut Career) {
    let year = career.season.year;
    let st = career.extra.tactics_plus.style.clone();
    let Some((style, share)) = StyleState::dominant(&st.tally) else { return };
    let league = world.club(career.club_id).map(|c| c.competition_id);
    let points_rate = league
        .and_then(|l| career.table(l).into_iter().find(|r| r.club_id == career.club_id))
        .map(|r| f32::from(r.points) / (3.0 * f32::from(r.played.max(1))))
        .unwrap_or(0.4);
    let last = st.seasons.last().map(|s| s.style);
    let mut fame = st.fame;
    if style == PlayingStyle::Balanced {
        fame *= FAME_KEPT_ON_CHANGE();
    } else {
        if last.is_some() && last != Some(style) {
            fame *= FAME_KEPT_ON_CHANGE();
        }
        fame += FAME_GAIN() * share * share * (points_rate / 0.5).min(1.6);
    }
    fame = fame.clamp(0.0, 100.0);
    let mut famous = st.famous.clone();
    let surname = crate::talk::name(world, career, crate::talk::Who::User).split_whitespace().last().unwrap_or("The manager").to_string();
    if famous.as_ref().is_some_and(|f| f.style != style || fame < FORGOTTEN_BELOW()) {
        famous = None;
    }
    if famous.is_none() && fame >= FAMOUS_FROM() {
        if let Some(name) = famous_name(style, &surname) {
            let club = world.club(career.club_id).map(|c| c.short_name.clone()).unwrap_or_default();
            let head = format!("{}: the {club} style everyone is talking about", capital(&name));
            let body = format!(
                "{} seasons of {} at {club} have given the game a new name. Rivals are studying it, the fans sing about it, and the board expects nothing less.",
                st.seasons.iter().rev().take_while(|s| s.style == style).count() + 1,
                label(style).to_lowercase()
            );
            news::club_story(world, career, Category::Press, &head, &body, 4);
            let w: &World = world;
            if let Some(&fan) = kickfeed::fans_of(w, career, career.club_id).first() {
                kickfeed::publish(
                    w,
                    career,
                    Draft::new(Author::Fan(fan), PostKind::FanTalk, Tone::Proud, format!("They're calling it {name} now. We knew all along. 🔥"), 3)
                        .topic("famous-style"),
                );
            }
            crate::career::supporters::remember(
                career,
                career.club_id,
                crate::career::supporters::TerraceKind::StyleIdentity,
                format!("Built a famous identity on the terraces: {name}"),
                7,
                9,
                None,
            );
            famous = Some(Famous { name, style, since: year });
        }
    }
    let s = &mut career.extra.tactics_plus.style;
    s.fame = fame;
    s.famous = famous;
    s.seasons.push(StyleSeason { year, style, share, points_rate, fame });
    s.tally = [0; 5];
}

fn capital(s: &str) -> String {
    let mut c = s.chars();
    match c.next() {
        Some(f) => f.to_uppercase().collect::<String>() + c.as_str(),
        None => String::new(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn styles_are_recognised() {
        let mut i = Instructions::balanced();
        assert_eq!(classify(&i), PlayingStyle::Balanced);
        i.pressing = 90;
        i.engagement = 85;
        i.line_height = 80;
        assert_eq!(classify(&i), PlayingStyle::Pressing);
        let mut d = Instructions::balanced();
        d.directness = 90;
        d.tempo = 80;
        assert_eq!(classify(&d), PlayingStyle::Direct);
        assert_eq!(judge(&[PlayingStyle::Possession], PlayingStyle::Direct), -1);
        assert_eq!(StyleState::dominant(&[1, 3, 0, 0, 0]).unwrap().0, PlayingStyle::Pressing);
        assert_eq!(famous_name(PlayingStyle::Possession, "Smith").unwrap(), "Smith-ball");
    }
}
