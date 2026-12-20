//! Supporter Memory ("Terrace Chronicle") and unified fan sentiment model.
//!
//! Supporters remember iconic derbies, humiliations, trophies, promotions,
//! relegations, broken and kept pledges, sold fan favourites, cult heroes,
//! stadium naming-rights sales, and touchline clashes. These memories create
//! lasting "credit in the bank" (or lasting skepticism), shape individual
//! recurring Kickfeed fan stances, and feed into attendance, matchday
//! atmosphere, and board pressure.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::date::Date;
use crate::matchsim::MatchOutcome;
use crate::model::{Id, World};

use super::kickfeed::FanKind;
use super::{Career, Fixture, FixtureKind};

const MAX_MEMORIES: usize = 24;
const MAX_ICONS: usize = 8;

/// Category of an episodic supporter memory.
#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum TerraceKind {
    DerbyWin,
    DerbyLoss,
    BigWin,
    Humiliation,
    Trophy,
    Promotion,
    Relegation,
    PledgeKept,
    PledgeBroken,
    FanFavouriteSold,
    RivalBetrayal,
    CultHero,
    TouchlineClash,
    NamingRights,
    BigSigning,
    StyleIdentity,
    Takeover,
}

/// One moment the terrace still talks about.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct TerraceMem {
    pub date: Date,
    #[serde(default)]
    pub season: i32,
    pub kind: TerraceKind,
    pub headline: String,
    /// Emotional charge (-10 bitter to +10 euphoric).
    pub sentiment: i8,
    /// 1 to 10; importance >= 8 becomes permanent club lore.
    pub importance: u8,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub subject_id: Option<Id>,
}

/// Persistent supporter memory for one club.
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct ClubTerrace {
    pub memories: Vec<TerraceMem>,
    /// Players the stands adore (academy stars, derby heroes, icons).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub cult_heroes: Vec<Id>,
    /// Ex-players or figures the stands still resent.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub villains: Vec<Id>,
}

/// Club-keyed supporter memory stored on [`Career`].
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct SupporterMemory {
    pub clubs: BTreeMap<Id, ClubTerrace>,
}

impl SupporterMemory {
    pub fn club(&self, club_id: Id) -> Option<&ClubTerrace> {
        self.clubs.get(&club_id)
    }

    pub fn club_mut(&mut self, club_id: Id) -> &mut ClubTerrace {
        self.clubs.entry(club_id).or_default()
    }
}

/// Records a new supporter memory, updates recurring Kickfeed fan stances,
/// and trims the terrace log while preserving permanent (`importance >= 8`) lore.
pub fn remember(
    career: &mut Career,
    club_id: Id,
    kind: TerraceKind,
    headline: impl Into<String>,
    sentiment: i8,
    importance: u8,
    subject_id: Option<Id>,
) {
    let today = career.date;
    let season = career.season.year;
    let headline = headline.into();
    let imp = importance.clamp(1, 10);
    let sent = sentiment.clamp(-10, 10);
    let terrace = career.supporters.club_mut(club_id);
    // Avoid duplicate entries on the same day for the same event kind & headline.
    if let Some(existing) = terrace.memories.iter_mut().find(|m| m.kind == kind && m.date.days_until(today) <= 3 && m.headline == headline) {
        existing.importance = existing.importance.max(imp);
        existing.sentiment = sent;
        return;
    }
    terrace.memories.push(TerraceMem {
        date: today,
        season,
        kind,
        headline: headline.clone(),
        sentiment: sent,
        importance: imp,
        subject_id,
    });
    while terrace.memories.len() > MAX_MEMORIES {
        // Drop the weakest, oldest non-permanent memory first.
        let drop_idx = terrace
            .memories
            .iter()
            .enumerate()
            .min_by_key(|(_, m)| (u8::from(m.importance >= 8), m.importance, m.date.to_days()))
            .map(|(i, _)| i)
            .unwrap_or(0);
        terrace.memories.remove(drop_idx);
    }
    let big = matches!(
        kind,
        TerraceKind::DerbyWin
            | TerraceKind::DerbyLoss
            | TerraceKind::Trophy
            | TerraceKind::Promotion
            | TerraceKind::Relegation
            | TerraceKind::RivalBetrayal
            | TerraceKind::Takeover
    );
    update_fan_stances(career, club_id, i32::from(sent) * 2, big, if sent <= -4 { Some(headline) } else { None });
}

/// Adds a player to the club's terrace cult heroes list.
pub fn note_cult_hero(career: &mut Career, club_id: Id, player_id: Id) {
    let t = career.supporters.club_mut(club_id);
    if !t.cult_heroes.contains(&player_id) {
        t.cult_heroes.push(player_id);
        while t.cult_heroes.len() > MAX_ICONS {
            t.cult_heroes.remove(0);
        }
    }
    t.villains.retain(|&id| id != player_id);
    // Assign as favourite player to a Veteran or Ultra fan without one.
    for fan in career.kickfeed.fans.iter_mut().filter(|f| f.club == club_id) {
        if fan.favourite_player.is_none() && matches!(fan.kind, FanKind::Veteran | FanKind::Ultra | FanKind::Optimist) {
            fan.favourite_player = Some(player_id);
            break;
        }
    }
}

/// Adds a figure to the club's terrace villains list.
pub fn note_villain(career: &mut Career, club_id: Id, player_id: Id) {
    let t = career.supporters.club_mut(club_id);
    t.cult_heroes.retain(|&id| id != player_id);
    if !t.villains.contains(&player_id) {
        t.villains.push(player_id);
        while t.villains.len() > MAX_ICONS {
            t.villains.remove(0);
        }
    }
}

/// Long-term supporter goodwill ("credit in the bank") for `club_id`, -40 to +40.
/// Recent memories weigh heavily; permanent lore (`importance >= 8`) never
/// decays below half strength.
pub fn credit_in_the_bank(career: &Career, club_id: Id) -> i8 {
    let Some(t) = career.supporters.club(club_id) else { return 0 };
    let today = career.date;
    let mut sum = 0.0f32;
    for m in &t.memories {
        let age_days = m.date.days_until(today).max(0) as f32;
        let half_life = if m.importance >= 8 { 730.0 } else { 180.0 };
        let floor = if m.importance >= 8 { 0.5 } else { 0.05 };
        let decay = (0.5f32).powf(age_days / half_life).max(floor);
        let weight = f32::from(m.importance) / 5.0;
        sum += f32::from(m.sentiment) * weight * decay;
    }
    sum.round().clamp(-40.0, 40.0) as i8
}

/// Most vivid memories currently on the terrace's mind (highest recency-weighted salience).
pub fn recall(career: &Career, club_id: Id, n: usize) -> Vec<&TerraceMem> {
    let Some(t) = career.supporters.club(club_id) else { return Vec::new() };
    let today = career.date;
    let mut scored: Vec<(f32, &TerraceMem)> = t
        .memories
        .iter()
        .map(|m| {
            let age = m.date.days_until(today).max(0) as f32;
            let recency = 1.0 / (1.0 + age / 120.0);
            let score = f32::from(m.importance) * (0.45 + 0.55 * recency);
            (score, m)
        })
        .collect();
    scored.sort_by(|a, b| b.0.total_cmp(&a.0));
    scored.into_iter().take(n).map(|(_, m)| m).collect()
}

/// Updates recurring Kickfeed fan accounts' personal stance on the manager
/// according to each fan archetype.
pub fn update_fan_stances(career: &mut Career, club_id: Id, delta: i32, derby_or_big: bool, grudge: Option<String>) {
    for fan in career.kickfeed.fans.iter_mut().filter(|f| f.club == club_id) {
        let mult = match fan.kind {
            FanKind::Optimist => if delta > 0 { 1.3 } else { 0.7 },
            FanKind::Doomer => if delta < 0 { 1.35 } else { 0.65 },
            FanKind::Ultra => if derby_or_big { 1.5 } else { 1.0 },
            FanKind::Veteran => if derby_or_big { 1.25 } else { 0.85 },
            FanKind::Stats => 0.9,
            FanKind::Banter => 1.0,
        };
        let step = (delta as f32 * mult).round() as i32;
        fan.stance = (i32::from(fan.stance) + step).clamp(-50, 50) as i8;
        if let Some(ref g) = grudge {
            if matches!(fan.kind, FanKind::Doomer | FanKind::Ultra | FanKind::Veteran) || fan.stance <= -15 {
                fan.grudge = Some(g.clone());
            }
        } else if delta >= 12 && fan.stance >= 15 {
            // Big triumphs can heal an old grudge.
            fan.grudge = None;
        }
    }
}

/// Match-result hook: records derby victories/defeats, thrashings, humiliations,
/// cup finals, and cult-hero displays, and immediately nudges long-term
/// `supporters.culture.sentiment` on big occasions.
// ------------------------------------------------------------ fan mood
//
// The short-term mood of the career club's fans, -100 to 100. It is kept in
// `career.kickfeed.fan_mood` (where saves have it), but it is the terraces'
// mood, not the feed's: results move it and it drifts every day whatever the
// Kickfeed settings or the game speed, and every change goes through
// [`nudge_fan_mood`]. The board, the crowd, attendance and the Electric and
// Toxic atmosphere states read it.

/// Moves the fan mood by `delta`, kept inside -100 to 100.
pub fn nudge_fan_mood(career: &mut Career, delta: i32) {
    set_fan_mood(career, i32::from(career.kickfeed.fan_mood) + delta);
}

/// Sets the fan mood, kept inside -100 to 100.
pub fn set_fan_mood(career: &mut Career, mood: i32) {
    career.kickfeed.fan_mood = mood.clamp(-100, 100) as i8;
}

/// What a competitive result does to the fan mood (derbies and cup semis
/// and finals count for more).
fn fan_mood_after_result(world: &World, career: &mut Career, f: &Fixture, outcome: &MatchOutcome) {
    use crate::career::kickfeed::tune::mood;
    let club = career.club_id;
    let side = usize::from(f.away == club);
    let opp = if side == 0 { f.away } else { f.home };
    let (gf, ga) = if side == 0 { (outcome.home_goals, outcome.away_goals) } else { (outcome.away_goals, outcome.home_goals) };
    let diff = i32::from(gf) - i32::from(ga);
    let derby = world.club(club).is_some_and(|c| c.rival_ids.contains(&opp)) || world.club(opp).is_some_and(|c| c.rival_ids.contains(&club));
    let round_lc = f.round_name.to_ascii_lowercase();
    let big_cup = (round_lc.contains("final") && !round_lc.contains("quarter")) || round_lc.contains("semi");
    let mult = if derby {
        1.6
    } else if big_cup {
        1.5
    } else {
        1.0
    };
    let mut delta = match diff.signum() {
        1 => mood::WIN(),
        0 => mood::DRAW(),
        _ => mood::LOSS(),
    };
    if diff.abs() >= 3 {
        delta += mood::BIG() * diff.signum();
    }
    nudge_fan_mood(career, (delta as f32 * mult).round() as i32);
}

/// Every day: the fan mood drifts back towards the club's terrace goodwill
/// ("credit in the bank") rather than to zero, and today's signings lift it.
pub fn daily_fan_mood(world: &World, career: &mut Career) {
    if !career.seat.at_club() || career.sacked {
        return;
    }
    let anchor = f32::from(credit_in_the_bank(career, career.club_id)) * 0.5;
    let m = f32::from(career.kickfeed.fan_mood);
    set_fan_mood(career, (m + (anchor - m) * crate::career::kickfeed::tune::mood::DRIFT()).round() as i32);
    let club = career.club_id;
    let today = career.date;
    let signed = career
        .news
        .items
        .iter()
        .filter(|n| n.date == today && n.category == crate::career::news::Category::Transfer && n.clubs.contains(&club))
        .flat_map(|n| n.players.iter())
        .filter(|id| world.player(**id).is_some_and(|p| p.club_id == Some(club)))
        .count() as i32;
    if signed > 0 {
        nudge_fan_mood(career, signed * crate::career::kickfeed::tune::mood::SIGNING());
    }
}

pub fn after_match(world: &mut World, career: &mut Career, f: &Fixture, outcome: &MatchOutcome) {
    if f.kind == FixtureKind::Friendly {
        return;
    }
    let club = career.club_id;
    if f.home != club && f.away != club {
        return;
    }
    fan_mood_after_result(world, career, f, outcome);
    let side = usize::from(f.away == club);
    let opp = if side == 0 { f.away } else { f.home };
    let (gf, ga) = if side == 0 { (outcome.home_goals, outcome.away_goals) } else { (outcome.away_goals, outcome.home_goals) };
    let diff = i32::from(gf) - i32::from(ga);
    let opp_name = world.club(opp).map(|c| c.short_name.clone()).unwrap_or_else(|| "rivals".into());
    let derby = world.club(club).is_some_and(|c| c.rival_ids.contains(&opp)) || world.club(opp).is_some_and(|c| c.rival_ids.contains(&club));
    let round_lc = f.round_name.to_ascii_lowercase();
    let is_final = round_lc.contains("final") && !round_lc.contains("quarter") && !round_lc.contains("semi");
    let won_tie = diff > 0 || (diff == 0 && outcome.penalties.is_some_and(|(h, a)| if side == 0 { h > a } else { a > h }));

    if is_final && won_tie {
        let comp = world.competition(f.competition_id).map(|c| c.name.clone()).unwrap_or_else(|| "the cup".into());
        remember(career, club, TerraceKind::Trophy, format!("Won {comp} ({gf}-{ga} vs {opp_name})"), 10, 10, Some(opp));
    } else if derby && diff > 0 {
        let imp = if diff >= 3 { 9 } else { 8 };
        remember(career, club, TerraceKind::DerbyWin, format!("Beat rivals {opp_name} {gf}-{ga} in the derby"), if diff >= 3 { 9 } else { 7 }, imp, Some(opp));
    } else if derby && diff < 0 {
        let imp = if diff <= -3 { 9 } else { 8 };
        remember(career, club, TerraceKind::DerbyLoss, format!("Lost {gf}-{ga} to rivals {opp_name} in the derby"), if diff <= -3 { -9 } else { -7 }, imp, Some(opp));
    } else if diff >= 4 {
        remember(career, club, TerraceKind::BigWin, format!("Thrashed {opp_name} {gf}-{ga}"), 6, 6, Some(opp));
    } else if diff <= -4 || (side == 0 && diff <= -3) {
        remember(career, club, TerraceKind::Humiliation, format!("Humiliated {gf}-{ga} by {opp_name}"), -7, 7, Some(opp));
    }

    // Spot a cult-hero display (brace/winner in a derby or cup final, or academy grad starring).
    if won_tie && (derby || is_final || diff >= 3) {
        let hero = outcome
            .players
            .iter()
            .filter(|l| usize::from(l.team) == side && (l.goals >= 2 || (l.goals >= 1 && (derby || is_final) && l.rating >= 7.5)))
            .max_by(|a, b| a.goals.cmp(&b.goals).then(a.rating.total_cmp(&b.rating)));
        if let Some(h) = hero {
            let pname = world.player(h.id).map(|p| p.person.full_name()).unwrap_or_default();
            note_cult_hero(career, club, h.id);
            if derby || is_final {
                remember(
                    career,
                    club,
                    TerraceKind::CultHero,
                    format!("{pname} became a terrace hero against {opp_name}"),
                    6,
                    8,
                    Some(h.id),
                );
            }
        }
    }

    // Immediately reflect big results in long-term `supporters.culture.sentiment`.
    let big_shift = if is_final && won_tie {
        16
    } else if derby {
        if diff > 0 { 10 } else if diff < 0 { -12 } else { 0 }
    } else if diff >= 4 {
        7
    } else if diff <= -4 {
        -9
    } else {
        0
    };
    if big_shift != 0 {
        if let Some(c) = world.clubs.iter_mut().find(|c| c.id == club) {
            let f = &mut c.record.supporters.culture;
            f.sentiment = (i32::from(f.sentiment) + big_shift).clamp(-100, 100) as i8;
        }
    }
    // Update individual Kickfeed fan stances on every competitive result.
    let base_stance = match diff.signum() {
        1 => 4 + if diff >= 3 { 3 } else { 0 },
        0 => -1,
        _ => -5 - if diff <= -3 { 3 } else { 0 },
    };
    update_fan_stances(career, club, base_stance, derby || is_final, None);
}

/// Records a kept or broken public Kickfeed pledge so supporters remember it.
pub fn on_pledge(career: &mut Career, club_id: Id, kept: bool, summary: &str) {
    if kept {
        remember(career, club_id, TerraceKind::PledgeKept, format!("Kept public promise: {summary}"), 5, 6, None);
    } else {
        remember(career, club_id, TerraceKind::PledgeBroken, format!("Broke public promise: {summary}"), -6, 7, None);
    }
}

/// Records fan reaction when a club favourite, captain, or academy star is sold
/// (especially to a direct rival).
pub fn on_player_sold(world: &mut World, career: &mut Career, seller_id: Id, buyer_id: Id, player_id: Id) {
    if seller_id != career.club_id {
        return;
    }
    let Some(p) = world.player(player_id) else { return };
    let is_hero = career.supporters.club(seller_id).is_some_and(|t| t.cult_heroes.contains(&player_id));
    let is_captain = super::pds::captain_of(world, career, seller_id).is_some_and(|(cid, _)| cid == player_id);
    let is_star = p.ability >= 74 || p.reputation.home.max(p.reputation.current) >= 72;
    if !is_hero && !is_captain && !is_star {
        return;
    }
    let pname = p.person.full_name();
    let buyer_name = world.club(buyer_id).map(|c| c.short_name.clone()).unwrap_or_else(|| "another club".into());
    let rival = world.club(seller_id).is_some_and(|c| c.rival_ids.contains(&buyer_id))
        || world.club(buyer_id).is_some_and(|c| c.rival_ids.contains(&seller_id));
    if rival {
        remember(
            career,
            seller_id,
            TerraceKind::RivalBetrayal,
            format!("Sold {pname} directly to rivals {buyer_name}"),
            -9,
            9,
            Some(player_id),
        );
        note_villain(career, seller_id, player_id);
        nudge_fan_mood(career, -14);
        if let Some(c) = world.clubs.iter_mut().find(|c| c.id == seller_id) {
            c.record.supporters.culture.sentiment = (i32::from(c.record.supporters.culture.sentiment) - 12).clamp(-100, 100) as i8;
        }
    } else if is_hero || is_captain {
        remember(
            career,
            seller_id,
            TerraceKind::FanFavouriteSold,
            format!("Sold fans' favourite {pname} to {buyer_name}"),
            -5,
            7,
            Some(player_id),
        );
        nudge_fan_mood(career, -6);
    }
}

/// Attendance multiplier (`0.72..=1.18`) from supporter loyalty, segment mix,
/// long-term sentiment/confidence, and short-term Kickfeed buzz.
pub fn attendance_factor(world: &World, career: &Career, club_id: Id) -> f64 {
    let Some(c) = world.club(club_id) else { return 1.0 };
    let sup = &c.record.supporters;
    let cul = &sup.culture;
    let conf = (f64::from(cul.confidence.max(1)) - 50.0) / 50.0; // -1..+1
    let sent = f64::from(cul.sentiment) / 100.0; // -1..+1
    let buzz = if club_id == career.club_id { f64::from(career.kickfeed.fan_mood) / 100.0 } else { 0.0 };
    let mood = (conf * 0.45 + sent * 0.35 + buzz * 0.20).clamp(-1.0, 1.0);
    // Fair-weather & casual supporters leave quickly when mood drops;
    // loyal / hardcore supporters keep turning up.
    let loyal_share = (f64::from(sup.loyalty) / 100.0 * 0.5 + f64::from(cul.hardcore_pct + cul.core_pct) / 100.0 * 0.5).clamp(0.2, 0.9);
    let swing = if mood < 0.0 {
        mood * 0.28 * (1.25 - loyal_share)
    } else {
        mood * 0.16
    };
    (1.0 + swing).clamp(0.72, 1.18)
}

/// Short summary of active terrace memories for AI prompts (Kickfeed & press).
pub fn prompt_memory_line(career: &Career, club_id: Id) -> Option<String> {
    let mems = recall(career, club_id, 3);
    if mems.is_empty() {
        return None;
    }
    let credit = credit_in_the_bank(career, club_id);
    let tone = if credit >= 15 {
        "strong goodwill in the bank"
    } else if credit <= -15 {
        "deep lingering resentment"
    } else {
        "mixed memories"
    };
    let lines: Vec<String> = mems.into_iter().map(|m| m.headline.clone()).collect();
    Some(format!("Terrace memory ({tone}): {}.", lines.join("; ")))
}
