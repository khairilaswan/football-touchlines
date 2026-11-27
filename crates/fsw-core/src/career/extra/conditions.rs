//! Match-day conditions: the weather, the temperature, the state of the
//! pitch and who referees. Everything here is settled by the fixture
//! itself, so the forecast seen days before is the weather on the day
//! (within the forecast's confidence), and the referee appointed two days
//! before is the one who walks out.
//!
//! The engine reads the result through `MatchConditions`: rain, wind,
//! snow and heat change passing, running and handling; the pitch changes
//! how the ball rolls, first touches, tiredness and injuries; the referee
//! changes fouls, advantage, cards and penalty calls.

use serde::{Deserialize, Serialize};

use crate::career::facilities::{self, Kind};
use crate::career::{Career, Fixture};
use crate::date::Date;
use crate::matchsim::{RefereeStyle, Weather, NEUTRAL_PITCH};
use crate::model::{Id, Referee, World};
use crate::rng::{hash_str, Rng};

crate::knobs! {
    KNOBS in "conditions", group "match", section "Weather and the pitch";
    /// A pitch at the level a club of its division usually has, in good condition, scores this (75 plays as normal).
    pub PITCH_BASE: f32 = 75.0;
    /// Pitch score gained or lost for each level above or below the division's usual level.
    pub PITCH_PER_LEVEL: f32 = 6.0;
    /// Share of the groundsman's condition (above or below 75) that shows on the day.
    pub PITCH_CONDITION_SHARE: f32 = 0.4;
    /// Pitch score lost in rain (a hybrid pitch, level 4 and up, loses a third of it).
    pub PITCH_RAIN: f32 = 9.0;
    /// Pitch score lost in snow.
    pub PITCH_SNOW: f32 = 16.0;
    /// Pitch score lost in the depths of winter (December to February), except on a hybrid pitch.
    pub PITCH_WINTER: f32 = 5.0;
    /// Pitch score at a neutral national stadium.
    pub PITCH_NEUTRAL: f32 = 88.0;
    /// Days before a match the referee is named.
    pub REFEREE_NAMED_DAYS: i64 = 2;
    /// Each day further out makes the forecast this many percent less sure.
    pub FORECAST_FADE: i64 = 7;
}

/// Everything about the conditions of one match.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Conditions {
    pub weather: Weather,
    pub weather_label: String,
    /// Degrees Celsius.
    pub temperature: i8,
    /// 0 to 100; 75 is a good, normal pitch.
    pub pitch: u8,
    pub pitch_label: String,
    #[serde(default)]
    pub referee: Option<Id>,
    #[serde(default)]
    pub referee_name: String,
    /// The referee's personality in two or three words ("Lets the game flow").
    #[serde(default)]
    pub referee_type: String,
    #[serde(default)]
    pub referee_style: RefereeStyle,
    #[serde(default)]
    pub referee_strictness: u8,
    /// Plain words on what the conditions mean for the match.
    #[serde(default)]
    pub advice: Vec<String>,
}

pub fn weather_label(w: Weather) -> &'static str {
    match w {
        Weather::Clear => "Clear",
        Weather::Overcast => "Overcast",
        Weather::Rain => "Rain",
        Weather::Wind => "Windy",
        Weather::Hot => "Hot",
        Weather::Snow => "Snow",
    }
}

pub fn pitch_label(p: u8) -> &'static str {
    match p {
        90..=100 => "Perfect",
        78..=89 => "Very good",
        66..=77 => "Good",
        52..=65 => "Worn",
        38..=51 => "Poor",
        _ => "Very poor",
    }
}

fn fixture_rng(career: &Career, f: &Fixture) -> Rng {
    // The same stream `Career::rng` gives on the match day.
    Rng::new(career.seed).fork(&format!("{}-fixture-{}", f.date, f.id))
}

pub(crate) fn weather_for(rng: &mut Rng, date: Date) -> Weather {
    let w: [f64; 6] = match date.month {
        12 | 1 | 2 => [0.2, 0.35, 0.3, 0.1, 0.0, 0.05],
        3 | 4 | 10 | 11 => [0.3, 0.3, 0.3, 0.1, 0.0, 0.0],
        _ => [0.55, 0.2, 0.12, 0.05, 0.08, 0.0],
    };
    [Weather::Clear, Weather::Overcast, Weather::Rain, Weather::Wind, Weather::Hot, Weather::Snow][rng.weighted_index(&w)]
}

/// The referees who may take a match: the home club's own league system
/// first, trusted with the lower of the two clubs' divisions.
fn pool<'a>(world: &'a World, f: &Fixture) -> Vec<&'a Referee> {
    let home = world.club(f.home);
    let tier = home.map(|c| c.tier).unwrap_or(5).min(world.club(f.away).map(|c| c.tier).unwrap_or(5));
    let nation = home.map(|c| c.nation.clone()).unwrap_or_default();
    let mut v: Vec<&Referee> = world.referees.iter().filter(|r| r.top_tier <= tier && r.nation == nation).collect();
    if v.is_empty() {
        v = world.referees.iter().filter(|r| r.top_tier <= tier).collect();
    }
    v
}

/// The referee and the weather, drawn from the fixture's own stream in
/// the order the match itself draws them. Returns the stream so the match
/// can carry on from the same point.
pub(crate) fn draw(world: &World, career: &Career, f: &Fixture) -> (Option<Id>, Weather, Rng) {
    let mut rng = fixture_rng(career, f);
    let refs = pool(world, f);
    let referee = if refs.is_empty() { None } else { Some(rng.pick(&refs).id) };
    let weather = weather_for(&mut rng, f.date);
    (referee, weather, rng)
}

fn neutral_value(v: u8) -> u8 {
    if v == 0 {
        50
    } else {
        v
    }
}

/// How a referee runs a game, from his attributes. Attributes a world does
/// not have (0) count as average.
pub fn style(r: &Referee) -> RefereeStyle {
    let strict = neutral_value(r.strictness) as f32;
    let authority = neutral_value(r.authority) as f32;
    let calm = neutral_value(r.personality.temperament) as f32;
    let neutrality = neutral_value(r.neutrality) as f32;
    let accuracy =
        (neutral_value(r.accuracy) as f32 * 0.6 + neutral_value(r.decision_making) as f32 * 0.25 + neutral_value(r.positioning) as f32 * 0.15).round();
    let whistle = (strict * 0.55 + (100.0 - calm) * 0.2 + authority * 0.25).round();
    let home_bias = 50.0 + (50.0 - neutrality).max(0.0) * 0.8 + (50.0 - authority).max(0.0) * 0.2;
    RefereeStyle {
        whistle: whistle.clamp(1.0, 99.0) as u8,
        advantage: neutral_value(r.advantage),
        consistency: neutral_value(r.consistency),
        accuracy: accuracy.clamp(1.0, 99.0) as u8,
        home_bias: home_bias.round().clamp(1.0, 99.0) as u8,
        var: 0,
    }
}

/// How well a referee's team works with video review, for a competition
/// that has it.
pub fn var_quality(r: Option<&Referee>) -> u8 {
    r.map(|r| neutral_value(r.var)).unwrap_or(50).clamp(1, 99)
}

/// A referee's personality in a few words, and a line on what it means.
pub fn persona(r: &Referee) -> (&'static str, &'static str) {
    let s = style(r);
    let strict = neutral_value(r.strictness);
    if strict >= 68 && s.whistle >= 60 {
        ("Card-happy disciplinarian", "Blows for everything and reaches for his pocket early. Calm heads and clean tackles matter today.")
    } else if strict >= 66 {
        ("Strict", "Quick to book a late challenge. Players already on a yellow are at risk.")
    } else if s.consistency <= 35 {
        ("Unpredictable", "Nobody quite knows what he will give. The same tackle can be a card or nothing.")
    } else if s.home_bias >= 64 {
        ("Swayed by the crowd", "Tends to give the home side the close calls when the stadium is loud.")
    } else if strict <= 34 && s.advantage >= 55 {
        ("Lets the game flow", "Plays advantage and lets physical play go. Pressing and hard tackling get away with more.")
    } else if strict <= 34 {
        ("Lenient", "Lets a lot go before he books anyone. A physical approach is less risky.")
    } else if s.accuracy >= 72 && s.consistency >= 65 {
        ("Top official", "Accurate and consistent. Few surprises either way.")
    } else if s.accuracy <= 40 {
        ("Error-prone", "Misses calls, penalties among them. Expect a talking point.")
    } else {
        ("By the book", "Steady and middle of the road.")
    }
}

/// How good the pitch is on the day.
pub fn pitch_for(world: &World, career: &Career, f: &Fixture, weather: Weather) -> u8 {
    if f.neutral {
        return PITCH_NEUTRAL().round().clamp(1.0, 100.0) as u8;
    }
    let tier = world.club(f.home).map(|c| c.tier).unwrap_or(4);
    let usual = facilities::tier_level(Kind::Pitch, tier);
    let (level, condition) = if f.home == career.club_id && career.facilities.club_id == career.club_id && !career.facilities.items.is_empty() {
        let p = career.facilities.items.get(&Kind::Pitch);
        (p.map(|x| x.level).unwrap_or(usual), p.map(|x| x.condition).unwrap_or(75.0))
    } else {
        // Other grounds: their division's usual pitch, in a condition that
        // drifts a little from week to week.
        let week = career.season.year as u64 * 60 + u64::from(f.date.month) * 5 + u64::from(f.date.day) / 7;
        let h = hash_str(&format!("pitch-{}-{week}", f.home)) % 25;
        (usual, 64.0 + h as f32)
    };
    let hybrid = level >= 4;
    let mut v = PITCH_BASE() + PITCH_PER_LEVEL() * (f32::from(level) - f32::from(usual)) + PITCH_CONDITION_SHARE() * (condition - 75.0);
    v -= match weather {
        Weather::Rain if hybrid => PITCH_RAIN() / 3.0,
        Weather::Rain => PITCH_RAIN(),
        Weather::Snow => PITCH_SNOW(),
        _ => 0.0,
    };
    if !hybrid && matches!(f.date.month, 12 | 1 | 2) {
        v -= PITCH_WINTER();
    }
    v.round().clamp(10.0, 100.0) as u8
}

/// Degrees at kick-off: the month's usual, the weather and a little luck.
pub fn temperature_for(f: &Fixture, weather: Weather) -> i8 {
    const MONTH: [i32; 12] = [4, 5, 8, 11, 14, 18, 21, 20, 17, 13, 8, 5];
    let base = MONTH[usize::from(f.date.month.clamp(1, 12)) - 1];
    let w = match weather {
        Weather::Hot => 9,
        Weather::Snow => -6,
        Weather::Rain => -2,
        Weather::Wind => -1,
        Weather::Clear => 2,
        Weather::Overcast => 0,
    };
    let jitter = (hash_str(&format!("temp-{}", f.id)) % 7) as i32 - 3;
    let t = base + w + jitter;
    let t = if weather == Weather::Snow { t.min(1) } else { t };
    t.clamp(-15, 40) as i8
}

/// What the conditions mean, in plain words, for the manager.
pub fn advice(weather: Weather, pitch: u8, temperature: i8, style: Option<(&RefereeStyle, u8)>) -> Vec<String> {
    let mut v = Vec::new();
    match weather {
        Weather::Rain => v.push("Rain: the ball skids and passes go astray a little more often; keepers spill more shots. Shooting from distance pays.".into()),
        Weather::Wind => v.push("Wind: long balls and crosses are much less accurate. Keep it on the ground.".into()),
        Weather::Snow => v.push("Snow: players are slower, the ball stops dead and passes are harder. A direct game suffers least.".into()),
        Weather::Hot => v.push("Heat: legs go sooner. Heavy pressing will cost you late on; plan your substitutions early.".into()),
        _ => {}
    }
    if pitch < 52 {
        v.push(format!(
            "The pitch is {}: the ball holds up, first touches are harder, players tire faster and injuries are more likely.",
            pitch_label(pitch).to_lowercase()
        ));
    } else if pitch < 66 {
        v.push("The pitch is worn: a quick passing game will not flow as well as usual.".into());
    } else if pitch >= 90 {
        v.push("The pitch is perfect: ideal for a quick passing game.".into());
    }
    if temperature <= 0 && weather != Weather::Snow {
        v.push("Freezing cold: the pitch may be hard in places.".into());
    }
    if let Some((s, strict)) = style {
        if strict >= 66 {
            v.push("A strict referee: tell your players to stay on their feet, especially anyone on a booking.".into());
        } else if strict <= 34 {
            v.push("A lenient referee: an aggressive, pressing approach is less likely to be punished.".into());
        }
        if s.advantage >= 65 {
            v.push("He plays advantage a lot: keep running after a foul.".into());
        }
        if s.home_bias >= 64 {
            v.push("The home crowd can sway him.".into());
        }
    }
    v
}

/// The conditions of a fixture as they will be (or were) on the day.
pub fn of(world: &World, career: &Career, f: &Fixture) -> Conditions {
    let (referee, weather, _) = draw(world, career, f);
    let pitch = pitch_for(world, career, f, weather);
    let temperature = temperature_for(f, weather);
    let r = referee.and_then(|id| world.referees.iter().find(|x| x.id == id));
    let style_v = r.map(style).unwrap_or_default();
    let strict = r.map(|r| r.strictness).unwrap_or(50);
    Conditions {
        weather,
        weather_label: weather_label(weather).into(),
        temperature,
        pitch,
        pitch_label: pitch_label(pitch).into(),
        referee,
        referee_name: r.map(|r| r.person.full_name()).unwrap_or_default(),
        referee_type: r.map(|r| persona(r).0.to_string()).unwrap_or_default(),
        referee_style: style_v,
        referee_strictness: strict,
        advice: advice(weather, pitch, temperature, r.map(|_| (&style_v, strict))),
    }
}

/// The forecast for a fixture seen from today: the weather (perhaps not yet
/// right), how sure the forecast is (0 to 100), and the referee once named.
#[derive(Debug, Clone, Serialize)]
pub struct Forecast {
    pub conditions: Conditions,
    pub confidence: u8,
    pub days_ahead: i64,
    pub referee_named: bool,
}

pub fn forecast(world: &World, career: &Career, f: &Fixture) -> Forecast {
    let mut c = of(world, career, f);
    let days = career.date.days_until(f.date).max(0);
    let confidence = (100 - FORECAST_FADE() * (days - 1).max(0)).clamp(25, 100) as u8;
    // Further out, the forecast may still show a neighbouring kind of weather.
    let roll = (hash_str(&format!("forecast-{}-{}", f.id, career.date)) % 100) as u8;
    if roll >= confidence {
        let alt = match c.weather {
            Weather::Clear => Weather::Overcast,
            Weather::Overcast => Weather::Rain,
            Weather::Rain => Weather::Overcast,
            Weather::Wind => Weather::Rain,
            Weather::Hot => Weather::Clear,
            Weather::Snow => Weather::Rain,
        };
        c.weather = alt;
        c.weather_label = weather_label(alt).into();
        c.temperature = temperature_for(f, alt);
        c.pitch = pitch_for(world, career, f, alt);
        c.pitch_label = pitch_label(c.pitch).into();
    }
    let named = days <= REFEREE_NAMED_DAYS();
    if !named {
        c.referee = None;
        c.referee_name.clear();
        c.referee_type.clear();
        c.referee_style = RefereeStyle::default();
        c.referee_strictness = 50;
    }
    let style_v = c.referee_style;
    c.advice = advice(c.weather, c.pitch, c.temperature, named.then_some((&style_v, c.referee_strictness)));
    Forecast { conditions: c, confidence, days_ahead: days, referee_named: named }
}

/// A good pitch that changes nothing.
pub fn neutral() -> u8 {
    NEUTRAL_PITCH
}
