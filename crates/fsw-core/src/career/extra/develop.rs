//! Player development outside the weekly plan: learning (or dropping) a
//! preferred move, and the youth team's own matches.

use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::career::pages::{self, act, cell, fact, facts, note, pcell, row, select, tab, table, Page};
use crate::career::Career;
use crate::date::Date;
use crate::model::{Id, Player, PlayerTrait, Position, SquadRole, World};
use crate::rng::{hash_str, Rng};

pub const TRAITS: [PlayerTrait; 26] = {
    use PlayerTrait::*;
    [
        CutsInside,
        HugsLine,
        RunsWithBall,
        TriesKillerBalls,
        PlaysShortPasses,
        LikesToSwitchPlay,
        ShootsFromDistance,
        PlacesShots,
        PowersShots,
        TriesFirstTimeShots,
        LobsKeeper,
        GetsForward,
        StaysBack,
        ArrivesLateInBox,
        PlaysWithBackToGoal,
        BeatsOffsideTrap,
        DivesIntoTackles,
        StaysOnFeet,
        MarksTightly,
        DwellsOnBall,
        TriesTricks,
        ArguesWithOfficials,
        WindsUpOpponents,
        ComesOffLine,
        PunchesRatherThanCatches,
        DistributesQuickly,
    ]
};

/// Moves that cannot be held together.
const CLASH: [(PlayerTrait, PlayerTrait); 6] = {
    use PlayerTrait::*;
    [
        (CutsInside, HugsLine),
        (PlacesShots, PowersShots),
        (GetsForward, StaysBack),
        (DivesIntoTackles, StaysOnFeet),
        (PlaysShortPasses, TriesKillerBalls),
        (PlaysShortPasses, LikesToSwitchPlay),
    ]
};

fn key(t: PlayerTrait) -> String {
    serde_json::to_value(t).ok().and_then(|v| v.as_str().map(str::to_string)).unwrap_or_default()
}

fn parse(s: &str) -> Option<PlayerTrait> {
    TRAITS.into_iter().find(|t| key(*t) == s)
}

/// Whether a move makes sense for his position.
fn suits(t: PlayerTrait, pos: Position) -> bool {
    use PlayerTrait::*;
    let gk = pos == Position::GK;
    match t {
        ComesOffLine | PunchesRatherThanCatches | DistributesQuickly => gk,
        ArguesWithOfficials | WindsUpOpponents => true,
        _ if gk => false,
        CutsInside | HugsLine => matches!(pos, Position::LW | Position::RW | Position::LB | Position::RB | Position::AM),
        PlaysWithBackToGoal | BeatsOffsideTrap | LobsKeeper => matches!(pos, Position::ST | Position::AM),
        MarksTightly | DivesIntoTackles | StaysOnFeet | StaysBack => !matches!(pos, Position::ST),
        _ => true,
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Lesson {
    pub player: Id,
    pub move_: PlayerTrait,
    /// Dropping the move rather than learning it.
    #[serde(default)]
    pub unlearn: bool,
    pub since: Date,
    pub ends: Date,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
pub struct YouthLine {
    pub apps: u16,
    pub goals: u16,
    pub rating_sum: f32,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct YouthMatch {
    pub date: Date,
    pub opponent: Id,
    pub home: bool,
    pub goals_for: u8,
    pub goals_against: u8,
    pub scorers: Vec<Id>,
}

fn default_true() -> bool {
    true
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq, Eq)]
pub struct YouthStanding {
    pub played: u16,
    pub won: u16,
    pub drawn: u16,
    pub lost: u16,
    pub gf: u16,
    pub ga: u16,
}

impl YouthStanding {
    pub fn pts(&self) -> u16 {
        self.won * 3 + self.drawn
    }
    pub fn gd(&self) -> i32 {
        i32::from(self.gf) - i32::from(self.ga)
    }
    fn record(&mut self, gf: u8, ga: u8) {
        self.played += 1;
        self.gf += u16::from(gf);
        self.ga += u16::from(ga);
        match gf.cmp(&ga) {
            std::cmp::Ordering::Greater => self.won += 1,
            std::cmp::Ordering::Equal => self.drawn += 1,
            std::cmp::Ordering::Less => self.lost += 1,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct YouthCupMatch {
    pub round: String,
    pub date: Date,
    pub opponent: Id,
    pub home: bool,
    pub gf: u8,
    pub ga: u8,
    pub won: bool,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq, Eq)]
pub struct YouthCup {
    pub active: bool,
    pub round_idx: u8,
    pub winner: Option<Id>,
    pub matches: Vec<YouthCupMatch>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct YouthHonour {
    pub year: i32,
    pub competition: String,
    pub winner: String,
    pub note: String,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
pub struct Develop {
    #[serde(default)]
    pub lessons: Vec<Lesson>,
    #[serde(default)]
    pub log: Vec<(Date, String)>,
    /// The U18 youth team's season.
    #[serde(default)]
    pub youth_matches: Vec<YouthMatch>,
    #[serde(default)]
    pub youth_lines: BTreeMap<Id, YouthLine>,
    #[serde(default)]
    pub youth_year: i32,
    /// Divisional U18 league table (U3.1).
    #[serde(default)]
    pub u18_table: BTreeMap<Id, YouthStanding>,
    /// U21 / Reserves league season (U3.2).
    #[serde(default)]
    pub u21_matches: Vec<YouthMatch>,
    #[serde(default)]
    pub u21_lines: BTreeMap<Id, YouthLine>,
    #[serde(default)]
    pub u21_table: BTreeMap<Id, YouthStanding>,
    /// Senior players made available for U21 / Reserves matches to gain sharpness.
    #[serde(default)]
    pub u21_available: BTreeSet<Id>,
    /// Mirror first-team tactic in the academy so youths build tactical familiarity (U3.1).
    #[serde(default = "default_true")]
    pub mirror_tactic: bool,
    /// Manager plans to attend the next U18 match (triggers PDS lift + report).
    #[serde(default)]
    pub attend_next: bool,
    /// National Youth Cup state for this season (U3.1).
    #[serde(default)]
    pub youth_cup: Option<YouthCup>,
    /// Continental Youth League progress for top-tier / European clubs (U3.3).
    #[serde(default)]
    pub continental_youth_active: bool,
    #[serde(default)]
    pub continental_youth_round: u8,
    /// Historical youth honours (U18 League, U21 League, Youth Cup, Youth Internationals).
    #[serde(default)]
    pub honours: Vec<YouthHonour>,
    /// Youth international caps earned in U17/U19/Spring tournaments (U3.3).
    #[serde(default)]
    pub youth_caps: BTreeMap<Id, u16>,
    /// Youth players who have signed a First Pro Contract (protected from scholarship poaching, U3.4).
    #[serde(default)]
    pub pro_contracts: BTreeSet<Id>,
    /// Scholars already warned about rival club poaching interest.
    #[serde(default)]
    pub poach_warned: BTreeSet<Id>,
    /// Keys of simulated youth international tournaments ("<year>-u17", etc.) and end-of-season crowns.
    #[serde(default)]
    pub milestones: BTreeSet<String>,
}

crate::knobs! {
    KNOBS in "develop", group "training", section "Individual lessons";
    pub MAX_MOVES: usize = 6;
    pub MAX_LESSONS: usize = 6;
}

fn can_coach(career: &Career) -> bool {
    career.seat.manager && !career.sacked
}

/// Weeks a lesson takes: quicker for the professional and the adaptable.
fn weeks(p: &Player) -> i64 {
    let h = &p.hidden;
    (16 - i64::from(h.personality.professionalism) / 20 - i64::from(h.versatility) / 25).clamp(8, 16)
}

/// The chance the lesson sticks.
fn odds(world: &World, p: &Player, unlearn: bool) -> f64 {
    let age = world.age(&p.person) as f64;
    let base = 0.55 + f64::from(p.hidden.personality.professionalism) / 250.0 + f64::from(p.hidden.versatility) / 400.0 - (age - 24.0).max(0.0) * 0.03;
    (if unlearn { base - 0.1 } else { base }).clamp(0.15, 0.92)
}

pub fn start(world: &World, career: &mut Career, player: Id, mv: PlayerTrait, unlearn: bool) -> Result<String, String> {
    if !can_coach(career) {
        return Err("The manager decides what the players work on.".into());
    }
    let p = world.player(player).filter(|p| p.club_id == Some(career.club_id)).ok_or("He is not your player.")?;
    let name = p.person.full_name();
    if career.extra.develop.lessons.iter().any(|l| l.player == player) {
        return Err(format!("{name} is already working on something."));
    }
    if career.extra.develop.lessons.len() >= MAX_LESSONS() {
        return Err(format!("The coaches can run {MAX_LESSONS} of these at a time.", MAX_LESSONS = MAX_LESSONS()));
    }
    let has = p.traits.contains(&mv);
    if unlearn && !has {
        return Err(format!("{name} does not do that."));
    }
    if !unlearn {
        if has {
            return Err(format!("{name} already does that."));
        }
        if p.traits.len() >= MAX_MOVES() {
            return Err(format!("{name} has as many habits as a player can hold. Drop one first."));
        }
        if !suits(mv, p.position) {
            return Err(format!("That makes no sense for a {:?}.", p.position));
        }
        if let Some((a, b)) = CLASH.iter().find(|(a, b)| (*a == mv && p.traits.contains(b)) || (*b == mv && p.traits.contains(a))) {
            let other = if *a == mv { b } else { a };
            return Err(format!("It clashes with \u{201c}{}\u{201d}, which he already does.", other.label()));
        }
    }
    let w = weeks(p);
    let today = career.date;
    career.extra.develop.lessons.push(Lesson { player, move_: mv, unlearn, since: today, ends: today.add_days(w * 7) });
    Ok(format!("{name} will work with the coaches on {} \u{201c}{}\u{201d} for about {w} weeks.", if unlearn { "dropping" } else { "learning" }, mv.label()))
}

pub fn stop(career: &mut Career, player: Id) -> Result<String, String> {
    if !can_coach(career) {
        return Err("The manager decides what the players work on.".into());
    }
    let n = career.extra.develop.lessons.len();
    career.extra.develop.lessons.retain(|l| l.player != player);
    if career.extra.develop.lessons.len() == n {
        return Err("He is not working on anything.".into());
    }
    Ok("The extra work has been stopped.".into())
}

fn youth(world: &World, club: Id) -> Vec<&Player> {
    world.squad(club).filter(|p| p.squad == SquadRole::Youth).collect()
}

fn youth_strength(world: &World, club: Id) -> f64 {
    let mut a: Vec<f64> = youth(world, club).iter().map(|p| f64::from(p.ability)).collect();
    a.sort_by(|x, y| y.total_cmp(x));
    let top: Vec<f64> = a.into_iter().take(11).collect();
    if top.is_empty() {
        25.0
    } else {
        top.iter().sum::<f64>() / top.len() as f64
    }
}

fn roll_goals(rng: &mut Rng, mean: f64) -> u8 {
    let mut g = 0u8;
    for _ in 0..9 {
        if rng.chance((mean / 9.0).clamp(0.02, 0.6)) {
            g += 1;
        }
    }
    g
}

fn u21_strength(world: &World, career: &Career, club: Id) -> f64 {
    let mut a: Vec<f64> = world
        .squad(club)
        .filter(|p| {
            p.squad == SquadRole::Youth
                || world.age(&p.person) <= 21
                || (club == career.club_id && career.extra.develop.u21_available.contains(&p.id))
        })
        .map(|p| f64::from(p.ability))
        .collect();
    a.sort_by(|x, y| y.total_cmp(x));
    let top: Vec<f64> = a.into_iter().take(11).collect();
    if top.is_empty() {
        32.0
    } else {
        top.iter().sum::<f64>() / top.len() as f64
    }
}

fn pair_round(clubs: &[Id], round: usize) -> Vec<(Id, Id)> {
    let n = clubs.len();
    if n < 2 {
        return Vec::new();
    }
    let mut rot: Vec<Id> = clubs.to_vec();
    let shift = round % (n - 1);
    rot[1..].rotate_right(shift);
    let mut pairs = Vec::with_capacity(n / 2);
    for i in 0..(n / 2) {
        let a = rot[i];
        let b = rot[n - 1 - i];
        if (round + i) % 2 == 0 {
            pairs.push((a, b));
        } else {
            pairs.push((b, a));
        }
    }
    pairs
}

fn pick_scorers(rng: &mut Rng, eleven: &[&Player], gf: u8) -> Vec<Id> {
    let weights: Vec<f64> = eleven
        .iter()
        .map(|p| match p.position {
            Position::ST => 6.0,
            Position::AM | Position::LW | Position::RW => 3.5,
            Position::CM => 1.5,
            Position::GK => 0.0,
            _ => 0.6,
        })
        .collect();
    let sum: f64 = weights.iter().sum();
    let mut scorers = Vec::new();
    if sum > 0.0 {
        for _ in 0..gf {
            scorers.push(eleven[rng.weighted_index(&weights)].id);
        }
    }
    scorers
}

/// Full divisional U18 League matchday on Saturdays (Sept–Apr) (U3.1).
fn u18_league_round(world: &World, career: &mut Career) {
    let club = career.club_id;
    let today = career.date;
    let comp = world.club(club).map(|c| c.competition_id).unwrap_or(0);
    let div_clubs: Vec<Id> = career.season.leagues.get(&comp).cloned().unwrap_or_default();
    if div_clubs.len() < 2 {
        return;
    }
    let round = career.extra.develop.youth_matches.len();
    let mut rng = Rng::new(career.seed ^ hash_str(&format!("u18-round-{today}")));
    let pairs = pair_round(&div_clubs, round);
    let attended = career.extra.develop.attend_next;
    let mirror = career.extra.develop.mirror_tactic;
    let mut user_match: Option<(Id, bool, u8, u8)> = None;

    for (h, a) in pairs {
        let (sh, sa) = (youth_strength(world, h), youth_strength(world, a));
        let edge = (sh - sa) / 12.0 + 0.15;
        let hg = roll_goals(&mut rng, (1.5 + edge).max(0.3));
        let ag = roll_goals(&mut rng, (1.5 - edge).max(0.3));
        career.extra.develop.u18_table.entry(h).or_default().record(hg, ag);
        career.extra.develop.u18_table.entry(a).or_default().record(ag, hg);
        if h == club {
            user_match = Some((a, true, hg, ag));
        } else if a == club {
            user_match = Some((h, false, ag, hg));
        }
    }

    let Some((opponent, home, gf, ga)) = user_match else { return };
    let kids = youth(world, club);
    if kids.is_empty() {
        return;
    }
    let mut eleven: Vec<&Player> = kids;
    eleven.sort_by(|a, b| b.ability.cmp(&a.ability).then(a.id.cmp(&b.id)));
    eleven.truncate(11);
    let scorers = pick_scorers(&mut rng, &eleven, gf);
    let result = (gf as i32 - ga as i32).signum();
    let mut best: Option<(Id, f32)> = None;
    for p in &eleven {
        let line = career.extra.develop.youth_lines.entry(p.id).or_default();
        line.apps += 1;
        let g = scorers.iter().filter(|s| **s == p.id).count() as u16;
        line.goals += g;
        let rating = (6.4 + 0.35 * result as f32 + 0.8 * g as f32 + rng.uniform(-0.6, 0.6) as f32).clamp(4.0, 10.0);
        line.rating_sum += rating;
        if best.is_none_or(|(_, r)| rating > r) {
            best = Some((p.id, rating));
        }
        // Playing in the U18 side builds match sharpness slightly.
        let pt = career.training.players.entry(p.id).or_default();
        pt.sharpness = (pt.sharpness + 0.06).min(1.0);
    }
    // Mirroring the first-team tactic helps academy players build tactical familiarity.
    if mirror {
        for v in career.training.familiarity.values_mut() {
            *v = (*v + 0.004).min(1.0);
        }
    }
    // Attending the match triggers a PDS lift for the standout youngster + inbox report.
    if attended {
        career.extra.develop.attend_next = false;
        let opp_name = world.club(opponent).map(|c| c.short_name.clone()).unwrap_or_else(|| "them".into());
        let star_note = if let Some((sid, r)) = best {
            let sname = world.player(sid).map(|p| p.person.full_name()).unwrap_or_default();
            if !career.pds.off {
                let list = career.pds.players.entry(sid).or_default();
                let kind = if r >= 7.5 { crate::pds::Kind::Inspired } else { crate::pds::Kind::PointToProve };
                if !list.iter().any(|s| s.kind == kind) {
                    list.push(crate::career::pds::State {
                        kind,
                        stacks: 1,
                        power: 1.0,
                        from: today,
                        until: Some(today.add_days(14)),
                        matches: None,
                        cause: "impressed the boss watching from the touchline".into(),
                        known: true,
                        with: None,
                        by: None,
                    });
                }
            }
            format!(" Standout: {sname} ({r:.1}), buzzing after playing in front of you.")
        } else {
            String::new()
        };
        career.message(
            "Head of youth",
            &format!("U18 report: {gf}-{ga} vs {opp_name} U18"),
            format!("You watched our U18s {} {opp_name} U18 {gf}-{ga}.{star_note}", if home { "at home to" } else { "away at" }),
        );
    }
    career.extra.develop.youth_matches.push(YouthMatch { date: today, opponent, home, goals_for: gf, goals_against: ga, scorers });
}

/// Full divisional U21 / Reserves League matchday on Mondays (Sept–Apr) (U3.2).
fn u21_league_round(world: &World, career: &mut Career) {
    let club = career.club_id;
    let today = career.date;
    let comp = world.club(club).map(|c| c.competition_id).unwrap_or(0);
    let div_clubs: Vec<Id> = career.season.leagues.get(&comp).cloned().unwrap_or_default();
    if div_clubs.len() < 2 {
        return;
    }
    let round = career.extra.develop.u21_matches.len();
    let mut rng = Rng::new(career.seed ^ hash_str(&format!("u21-round-{today}")));
    let pairs = pair_round(&div_clubs, round + 3);
    let mut user_match: Option<(Id, bool, u8, u8)> = None;

    for (h, a) in pairs {
        let (sh, sa) = (u21_strength(world, career, h), u21_strength(world, career, a));
        let edge = (sh - sa) / 12.0 + 0.15;
        let hg = roll_goals(&mut rng, (1.45 + edge).max(0.3));
        let ag = roll_goals(&mut rng, (1.45 - edge).max(0.3));
        career.extra.develop.u21_table.entry(h).or_default().record(hg, ag);
        career.extra.develop.u21_table.entry(a).or_default().record(ag, hg);
        if h == club {
            user_match = Some((a, true, hg, ag));
        } else if a == club {
            user_match = Some((h, false, ag, hg));
        }
    }

    let Some((opponent, home, gf, ga)) = user_match else { return };
    // Pick U21 XI: seniors toggled available for U21s + rested U21 seniors + top youth call-ups.
    let mut pool: Vec<&Player> = world
        .squad(club)
        .filter(|p| {
            let st = career.players.get(&p.id);
            let injured = st.is_some_and(|s| s.injury_days > 0);
            if injured {
                return false;
            }
            let cond = st.map(|s| s.condition).unwrap_or(1.0);
            let played_recently = career
                .training
                .players
                .get(&p.id)
                .and_then(|pt| pt.last_match)
                .is_some_and(|d| d.days_until(today) <= 2);
            if career.extra.develop.u21_available.contains(&p.id) {
                cond >= 0.65 && !played_recently
            } else if p.squad == SquadRole::Senior && world.age(&p.person) <= 21 {
                cond >= 0.72 && !played_recently
            } else {
                p.squad == SquadRole::Youth
            }
        })
        .collect();
    if pool.is_empty() {
        return;
    }
    pool.sort_by(|a, b| {
        let av_a = career.extra.develop.u21_available.contains(&a.id);
        let av_b = career.extra.develop.u21_available.contains(&b.id);
        av_b.cmp(&av_a).then(b.ability.cmp(&a.ability)).then(a.id.cmp(&b.id))
    });
    pool.truncate(11);
    let scorers = pick_scorers(&mut rng, &pool, gf);
    let result = (gf as i32 - ga as i32).signum();
    for p in &pool {
        let line = career.extra.develop.u21_lines.entry(p.id).or_default();
        line.apps += 1;
        let g = scorers.iter().filter(|s| **s == p.id).count() as u16;
        line.goals += g;
        line.rating_sum += (6.5 + 0.35 * result as f32 + 0.75 * g as f32 + rng.uniform(-0.5, 0.5) as f32).clamp(4.0, 10.0);
        // U21 matches rebuild match sharpness for returning/fringe seniors and youngsters, with a modest condition cost.
        let pt = career.training.players.entry(p.id).or_default();
        pt.sharpness = (pt.sharpness + 0.12).min(1.0);
        if let Some(st) = career.players.get_mut(&p.id) {
            st.condition = (st.condition - 0.08).max(0.50);
        }
    }
    career.extra.develop.u21_matches.push(YouthMatch { date: today, opponent, home, goals_for: gf, goals_against: ga, scorers });
}

fn in_continental(career: &Career, club: Id) -> bool {
    career.season.euro.iter().any(|c| c.entrants.contains(&club))
        || career.season.continental.iter().any(|c| c.clubs.contains(&club))
}

/// National Youth Cup knockout round (2nd Wednesday of Oct, Nov, Dec, Feb, Mar, Apr) (U3.1).
fn youth_cup_round(world: &World, career: &mut Career) {
    let club = career.club_id;
    let today = career.date;
    let cup = career.extra.develop.youth_cup.get_or_insert_with(|| YouthCup { active: true, round_idx: 0, winner: None, matches: Vec::new() });
    if !cup.active {
        return;
    }
    const ROUNDS: [&str; 5] = ["Round of 32", "Round of 16", "Quarter-Final", "Semi-Final", "Final"];
    let r_idx = cup.round_idx as usize;
    if r_idx >= ROUNDS.len() {
        cup.active = false;
        return;
    }
    let round_name = ROUNDS[r_idx];
    let nation = world.club(club).map(|c| c.nation.clone()).unwrap_or_default();
    let pool: Vec<Id> = world.clubs.iter().filter(|c| c.nation == nation && c.id != club).map(|c| c.id).collect();
    if pool.is_empty() {
        return;
    }
    let mut rng = Rng::new(career.seed ^ hash_str(&format!("youth-cup-{today}-{r_idx}")));
    let opponent = *rng.pick(&pool);
    let home = r_idx < 4 && rng.chance(0.5);
    let (mine, theirs) = (youth_strength(world, club), youth_strength(world, opponent));
    let edge = (mine - theirs) / 11.0 + if home { 0.15 } else { 0.0 };
    let mut gf = roll_goals(&mut rng, (1.5 + edge).max(0.3));
    let mut ga = roll_goals(&mut rng, (1.4 - edge).max(0.3));
    let won = if gf > ga {
        true
    } else if ga > gf {
        false
    } else {
        // Penalties tiebreaker.
        let p = rng.chance(0.5 + (mine - theirs) / 100.0);
        if p {
            gf += 1;
        } else {
            ga += 1;
        }
        p
    };
    let mut eleven: Vec<&Player> = youth(world, club);
    eleven.sort_by(|a, b| b.ability.cmp(&a.ability).then(a.id.cmp(&b.id)));
    eleven.truncate(11);
    let scorers = pick_scorers(&mut rng, &eleven, gf);
    let result = if won { 1 } else { -1 };
    let mut best: Option<(Id, f32)> = None;
    for p in &eleven {
        let line = career.extra.develop.youth_lines.entry(p.id).or_default();
        line.apps += 1;
        let g = scorers.iter().filter(|s| **s == p.id).count() as u16;
        line.goals += g;
        let rating = (6.5 + 0.4 * result as f32 + 0.8 * g as f32 + rng.uniform(-0.6, 0.6) as f32).clamp(4.0, 10.0);
        line.rating_sum += rating;
        if best.is_none_or(|(_, r)| rating > r) {
            best = Some((p.id, rating));
        }
        let pt = career.training.players.entry(p.id).or_default();
        pt.sharpness = (pt.sharpness + 0.06).min(1.0);
    }
    let attended = career.extra.develop.attend_next;
    let attend_note = if attended {
        career.extra.develop.attend_next = false;
        if let Some((sid, r)) = best {
            let sname = world.player(sid).map(|p| p.person.full_name()).unwrap_or_default();
            if !career.pds.off {
                let list = career.pds.players.entry(sid).or_default();
                let kind = if r >= 7.5 || won { crate::pds::Kind::Inspired } else { crate::pds::Kind::PointToProve };
                if !list.iter().any(|s| s.kind == kind) {
                    list.push(crate::career::pds::State {
                        kind,
                        stacks: 1,
                        power: 1.0,
                        from: today,
                        until: Some(today.add_days(18)),
                        matches: None,
                        cause: format!("impressed the boss from the touchline in the Youth Cup {round_name}"),
                        known: true,
                        with: None,
                        by: None,
                    });
                }
            }
            format!(" You watched from the touchline — standout: {sname} ({r:.1}).")
        } else {
            " You watched from the touchline.".into()
        }
    } else {
        String::new()
    };
    let opp_name = world.club(opponent).map(|c| c.short_name.clone()).unwrap_or_default();
    let cup = career.extra.develop.youth_cup.as_mut().unwrap();
    cup.matches.push(YouthCupMatch { round: round_name.into(), date: today, opponent, home, gf, ga, won });
    cup.round_idx += 1;
    if won && r_idx == ROUNDS.len() - 1 {
        cup.active = false;
        cup.winner = Some(club);
        let cname = world.club(club).map(|c| c.name.clone()).unwrap_or_default();
        career.extra.develop.honours.push(YouthHonour {
            year: career.season.year,
            competition: "National Youth Cup".into(),
            winner: cname.clone(),
            note: format!("Beat {opp_name} U18 {gf}-{ga} in the Final"),
        });
        career.message("Head of youth", "National Youth Cup Winners!", format!("Our U18s beat {opp_name} U18 {gf}-{ga} to lift the National Youth Cup!{attend_note}"));
    } else if !won {
        cup.active = false;
        career.message("Head of youth", &format!("Youth Cup exit ({round_name})"), format!("Our U18s fell {gf}-{ga} to {opp_name} U18 in the {round_name}.{attend_note}"));
    } else {
        career.message("Head of youth", &format!("Youth Cup: through to next round"), format!("Our U18s beat {opp_name} U18 {gf}-{ga} in the {round_name}.{attend_note}"));
    }
}

/// Continental Youth League monthly round for clubs in continental competition (U3.3).
fn continental_youth_round(world: &World, career: &mut Career) {
    let club = career.club_id;
    if !in_continental(career, club) || !career.extra.develop.continental_youth_active {
        return;
    }
    let today = career.date;
    let round = career.extra.develop.continental_youth_round;
    const STAGES: [&str; 5] = ["Group Stage", "Round of 16", "Quarter-Final", "Semi-Final", "Final"];
    if (round as usize) >= STAGES.len() {
        career.extra.develop.continental_youth_active = false;
        return;
    }
    let mut rng = Rng::new(career.seed ^ hash_str(&format!("cont-youth-{today}-{round}")));
    let mine = youth_strength(world, club);
    let win_p = (0.50 + (mine - 55.0) / 80.0).clamp(0.25, 0.78);
    let won = rng.chance(win_p);
    let stage = STAGES[round as usize];
    career.extra.develop.continental_youth_round += 1;
    if won && (round as usize) == STAGES.len() - 1 {
        career.extra.develop.continental_youth_active = false;
        let cname = world.club(club).map(|c| c.name.clone()).unwrap_or_default();
        career.extra.develop.honours.push(YouthHonour {
            year: career.season.year,
            competition: "Continental Youth League".into(),
            winner: cname,
            note: "Crowned champions of Europe at U19 level".into(),
        });
        career.message("Head of youth", "Continental Youth League Champions!", "Our U19s have won the Continental Youth League Final!".into());
    } else if !won {
        career.extra.develop.continental_youth_active = false;
        career.message("Head of youth", &format!("Continental Youth League ({stage})"), format!("Our U19s bowed out of the Continental Youth League at the {stage}."));
    }
}

/// Live youth international tournament simulation (U17 World Series, Spring Youth Cup, Continental U19) (U3.3).
fn run_youth_international(world: &mut World, career: &mut Career, key: &str, title: &str, max_age: u32) {
    let mkey = format!("{}-{key}", career.date.year);
    if career.extra.develop.milestones.contains(&mkey) {
        return;
    }
    career.extra.develop.milestones.insert(mkey);
    let today = career.date;
    let mut rng = Rng::new(career.seed ^ hash_str(&format!("youth-intl-{}-{key}", today.year)));

    // Gather U{max_age} prospects across the world, group by nationality.
    let mut by_nation: BTreeMap<String, Vec<(Id, u8, u8)>> = BTreeMap::new();
    for p in &world.players {
        let age = p.person.birth_date.age_on(today);
        if age <= max_age {
            by_nation.entry(p.person.nationality.clone()).or_default().push((p.id, p.ability, p.hidden.potential));
        }
    }
    let mut scored: Vec<(f64, String, Vec<Id>)> = by_nation
        .into_iter()
        .filter(|(_, v)| v.len() >= 3)
        .map(|(code, mut v)| {
            v.sort_by(|a, b| b.1.cmp(&a.1));
            let top: Vec<Id> = v.iter().take(6).map(|x| x.0).collect();
            let avg = v.iter().take(6).map(|x| f64::from(x.1)).sum::<f64>() / top.len() as f64;
            (avg + rng.normal(0.0, 5.0), code, top)
        })
        .collect();
    if scored.is_empty() {
        return;
    }
    scored.sort_by(|a, b| b.0.total_cmp(&a.0));
    let winner_code = scored[0].1.clone();
    let winner_name = world.nation_name(&winner_code);

    // Award youth international caps to selected youngsters in the top 8 nations.
    for (_, _, squad) in scored.iter().take(8) {
        for &pid in squad {
            *career.extra.develop.youth_caps.entry(pid).or_default() += rng.range_u32(2, 5) as u16;
        }
    }
    // Golden Boot / Tournament Star from the winning nation's top prospect.
    let star_id = scored[0].2.first().copied();
    let mut star_note = String::new();
    if let Some(sid) = star_id {
        let goals = rng.range_u32(4, 7);
        if let Some(p) = world.players.iter_mut().find(|x| x.id == sid) {
            p.reputation.current = p.reputation.current.saturating_add(4).min(99);
            p.reputation.world = p.reputation.world.saturating_add(3).min(99);
            star_note = format!("Golden Boot: {} ({goals} goals)", p.person.full_name());
        }
        if !career.pds.off {
            let list = career.pds.players.entry(sid).or_default();
            if !list.iter().any(|s| s.kind == crate::pds::Kind::TournamentHero) {
                list.push(crate::career::pds::State {
                    kind: crate::pds::Kind::TournamentHero,
                    stacks: 1,
                    power: 1.0,
                    from: today,
                    until: Some(today.add_days(35)),
                    matches: None,
                    cause: format!("starred at the {title}"),
                    known: true,
                    with: None,
                    by: None,
                });
            }
        }
    }
    career.extra.develop.honours.push(YouthHonour {
        year: today.year,
        competition: title.into(),
        winner: winner_name.clone(),
        note: star_note.clone(),
    });
    // Notify the user if any of their own club's players earned caps!
    let club = career.club_id;
    let our_called: Vec<String> = scored
        .iter()
        .take(8)
        .flat_map(|(_, _, sq)| sq.iter())
        .filter_map(|id| world.player(*id).filter(|p| p.club_id == Some(club)).map(|p| p.person.full_name()))
        .collect();
    if !our_called.is_empty() {
        career.message(
            "Head of youth",
            &format!("{title} concluded"),
            format!("{winner_name} won the {title}. {star_note}. Our club representatives: {}.", our_called.join(", ")),
        );
    }
}

/// Crown U18 and U21 league champions at the end of April (U3.1, U3.2).
fn crown_youth_leagues(world: &World, career: &mut Career) {
    let mkey = format!("{}-leagues", career.season.year);
    if career.extra.develop.milestones.contains(&mkey) {
        return;
    }
    career.extra.develop.milestones.insert(mkey);
    let club = career.club_id;
    let leader = |table: &BTreeMap<Id, YouthStanding>| -> Option<(Id, u16)> {
        table
            .iter()
            .max_by(|a, b| a.1.pts().cmp(&b.1.pts()).then(a.1.gd().cmp(&b.1.gd())).then(a.1.gf.cmp(&b.1.gf)))
            .map(|(&id, s)| (id, s.pts()))
    };
    if let Some((champ, pts)) = leader(&career.extra.develop.u18_table) {
        let cname = world.club(champ).map(|c| c.name.clone()).unwrap_or_default();
        career.extra.develop.honours.push(YouthHonour {
            year: career.season.year,
            competition: "U18 Divisional League".into(),
            winner: cname.clone(),
            note: format!("Finished top with {pts} pts"),
        });
        if champ == club {
            career.message("Head of youth", "U18 League Champions!", format!("Our U18s finished top of the division with {pts} points!"));
        }
    }
    if let Some((champ, pts)) = leader(&career.extra.develop.u21_table) {
        let cname = world.club(champ).map(|c| c.name.clone()).unwrap_or_default();
        career.extra.develop.honours.push(YouthHonour {
            year: career.season.year,
            competition: "U21 / Reserves League".into(),
            winner: cname,
            note: format!("Finished top with {pts} pts"),
        });
        if champ == club {
            career.message("Coaching staff", "U21 League Champions!", format!("Our U21 / Reserves side won the divisional title with {pts} points!"));
        }
    }
}

/// Scholarship poaching check for unsigned 17-18yo elite academy scholars (U3.4).
fn check_scholarship_poaching(world: &mut World, career: &mut Career) {
    let club = career.club_id;
    let today = career.date;
    let my_rep = world.club(club).map(|c| c.reputation).unwrap_or(50);
    let rivals: Vec<(Id, String)> = world
        .clubs
        .iter()
        .filter(|c| c.id != club && c.reputation > my_rep.saturating_add(4))
        .map(|c| (c.id, c.name.clone()))
        .collect();
    if rivals.is_empty() {
        return;
    }
    let candidates: Vec<(Id, String, u8)> = world
        .squad(club)
        .filter(|p| {
            p.squad == SquadRole::Youth
                && !career.extra.develop.pro_contracts.contains(&p.id)
                && (17..=18).contains(&p.person.birth_date.age_on(today))
                && p.hidden.potential >= 70
        })
        .map(|p| (p.id, p.person.full_name(), p.hidden.potential))
        .collect();
    let mut rng = Rng::new(career.seed ^ hash_str(&format!("poach-{today}")));
    for (pid, pname, pot) in candidates {
        if !rng.chance(0.28) {
            continue;
        }
        let (rival_id, rival_name) = rng.pick(&rivals).clone();
        if !career.extra.develop.poach_warned.contains(&pid) {
            career.extra.develop.poach_warned.insert(pid);
            career.message(
                "Head of youth",
                &format!("Rival interest in scholar {pname}"),
                format!("{rival_name} are circling our unsigned scholar {pname}. Offer him a First Pro Contract on Development → Youth (U18) to secure his future!"),
            );
        } else if rng.chance(0.45) {
            // Poached for a tribunal compensation fee!
            let comp_fee = i64::from(pot.saturating_sub(50)) * 25_000;
            let rival_tier = world.club(rival_id).map(|c| c.tier).unwrap_or(2);
            if let Some(p) = world.players.iter_mut().find(|x| x.id == pid) {
                p.club_id = Some(rival_id);
                let pro_wage = (crate::worldgen::wage_for(rival_tier, p.ability) / 3).max(400);
                p.contract = Some(crate::model::Contract {
                    wage_weekly: pro_wage,
                    expires: Date::new(today.year + 3, 6, 30),
                    squad_number: None,
                    release_clause: None,
                    terms: Default::default(),
                });
            }
            crate::career::credit(world, career, club, comp_fee, |l, v| l.transfers_in += v);
            career.extra.develop.poach_warned.remove(&pid);
            career.message(
                "Club secretary",
                &format!("{pname} poached by {rival_name}"),
                format!("Because {pname} remained on a youth scholarship without a pro deal, {rival_name} signed him. We received {} in tribunal compensation.", crate::career::market::money(comp_fee)),
            );
        }
    }
}

/// Offer a First Pro Contract to an academy scholar aged 17+ (U3.4).
pub fn offer_pro_contract(world: &mut World, career: &mut Career, player_id: Id) -> Result<String, String> {
    if !career.seat.at_club() || career.sacked {
        return Err("Only club management can offer pro contracts.".into());
    }
    let club = career.club_id;
    let today = career.date;
    let p = world.players.iter_mut().find(|x| x.id == player_id && x.club_id == Some(club) && x.squad == SquadRole::Youth).ok_or("Player is not in your academy.")?;
    let age = p.person.birth_date.age_on(today);
    if age < 17 {
        return Err("Players must be at least 17 to sign a First Pro Contract.".into());
    }
    if career.extra.develop.pro_contracts.contains(&player_id) {
        return Err("He has already signed a First Pro Contract.".into());
    }
    let tier = world.clubs.iter().find(|c| c.id == club).map(|c| c.tier).unwrap_or(3);
    let pro_wage = (crate::worldgen::wage_for(tier, p.ability) / 3).max(400);
    let expires = Date::new(today.year + 3, 6, 30);
    if let Some(c) = p.contract.as_mut() {
        c.wage_weekly = c.wage_weekly.max(pro_wage);
        c.expires = expires;
    } else {
        p.contract = Some(crate::model::Contract {
            wage_weekly: pro_wage,
            expires,
            squad_number: None,
            release_clause: None,
            terms: Default::default(),
        });
    }
    let pname = p.person.full_name();
    career.extra.develop.pro_contracts.insert(player_id);
    career.extra.develop.poach_warned.remove(&player_id);
    career.talk.shift_mood(player_id, 8);
    Ok(format!("{pname} signed a 3-year First Pro Contract ({}/wk) and is now protected from poaching.", crate::career::market::money(pro_wage)))
}

pub fn daily(world: &mut World, career: &mut Career) {
    if !career.seat.at_club() || career.sacked {
        return;
    }
    let today = career.date;
    if career.extra.develop.youth_year != career.season.year {
        career.extra.develop.youth_year = career.season.year;
        career.extra.develop.youth_matches.clear();
        career.extra.develop.youth_lines.clear();
        career.extra.develop.u18_table.clear();
        career.extra.develop.u21_matches.clear();
        career.extra.develop.u21_lines.clear();
        career.extra.develop.u21_table.clear();
        career.extra.develop.youth_cup = Some(YouthCup { active: true, round_idx: 0, winner: None, matches: Vec::new() });
        career.extra.develop.continental_youth_active = in_continental(career, career.club_id);
        career.extra.develop.continental_youth_round = 0;
    }
    // Lessons that end today.
    let done: Vec<Lesson> = career.extra.develop.lessons.iter().filter(|l| l.ends <= today).cloned().collect();
    career.extra.develop.lessons.retain(|l| l.ends > today);
    for l in done {
        let Some(p) = world.players.iter().find(|p| p.id == l.player && p.club_id == Some(career.club_id)) else { continue };
        let name = p.person.full_name();
        let mut rng = Rng::new(career.seed ^ hash_str(&format!("lesson-{}-{}", l.player, l.since)));
        let ok = rng.chance(odds(world, p, l.unlearn));
        let label = l.move_.label();
        let text = match (ok, l.unlearn) {
            (true, false) => format!("{name} has learned \u{201c}{label}\u{201d}."),
            (true, true) => format!("{name} has dropped \u{201c}{label}\u{201d}."),
            (false, false) => format!("{name} could not pick up \u{201c}{label}\u{201d}. He can try again."),
            (false, true) => format!("{name} could not shake \u{201c}{label}\u{201d}. He can try again."),
        };
        if ok {
            if let Some(p) = world.players.iter_mut().find(|p| p.id == l.player) {
                if l.unlearn {
                    p.traits.retain(|t| *t != l.move_);
                } else if !p.traits.contains(&l.move_) {
                    p.traits.push(l.move_);
                }
            }
        }
        career.message("Coaching staff", "Extra work finished", text.clone());
        career.extra.develop.log.push((today, text));
    }
    if career.extra.develop.log.len() > 40 {
        let n = career.extra.develop.log.len() - 40;
        career.extra.develop.log.drain(0..n);
    }
    // U18 League on Saturdays (Sept–Apr).
    if today.weekday() == 5 && (today.month >= 9 || today.month <= 4) {
        u18_league_round(world, career);
    }
    // U21 / Reserves League on Mondays (Sept–Apr).
    if today.weekday() == 0 && (today.month >= 9 || today.month <= 4) {
        u21_league_round(world, career);
    }
    // National Youth Cup & Continental Youth League on the 2nd Wednesday of Oct/Nov/Dec/Feb/Mar/Apr.
    if today.weekday() == 2 && (8..=14).contains(&today.day) && matches!(today.month, 10 | 11 | 12 | 2 | 3 | 4) {
        youth_cup_round(world, career);
        continental_youth_round(world, career);
    }
    // Crown U18 & U21 league champions at end of April.
    if today.month == 4 && today.day >= 27 {
        crown_youth_leagues(world, career);
    }
    // Live Youth International tournaments (U17 World Series, Spring Youth Cup, Continental U19).
    if today.month == 11 && today.day >= 25 {
        run_youth_international(world, career, "u17", "Under-17 World Series", 17);
    }
    if today.month == 4 && today.day >= 25 {
        run_youth_international(world, career, "spring", "Spring Youth Cup", 18);
    }
    if today.month == 7 && today.day >= 25 {
        run_youth_international(world, career, "u19", "Continental Under-19 Championship", 19);
    }
    // Scholarship poaching checks in Jan & Jun.
    if matches!(today.month, 1 | 6) && today.day == 15 {
        check_scholarship_poaching(world, career);
    }
}

fn standings_rows(world: &World, table_map: &BTreeMap<Id, YouthStanding>, suffix: &str) -> Vec<crate::career::pages::Row> {
    let mut rows: Vec<(Id, &YouthStanding)> = table_map.iter().map(|(&id, s)| (id, s)).collect();
    rows.sort_by(|a, b| b.1.pts().cmp(&a.1.pts()).then(b.1.gd().cmp(&a.1.gd())).then(b.1.gf.cmp(&a.1.gf)).then(a.0.cmp(&b.0)));
    rows.into_iter()
        .enumerate()
        .map(|(i, (cid, s))| {
            let cname = world.club(cid).map(|c| format!("{} {suffix}", c.short_name)).unwrap_or_default();
            row(vec![
                cell((i + 1).to_string()),
                cell(cname),
                cell(s.played.to_string()),
                cell(s.won.to_string()),
                cell(s.drawn.to_string()),
                cell(s.lost.to_string()),
                cell(format!("{:+}", s.gd())),
                cell(s.pts().to_string()).tone(if i == 0 { "good" } else { "" }),
            ])
        })
        .collect()
}

pub fn page_for(world: &World, career: &Career, key: &str, args: &Value) -> Page {
    match key {
        "u21" => page_u21(world, career),
        "u18" => page_u18(world, career),
        "youth_comps" => page_youth_comps(world, career),
        _ => page(world, career, args),
    }
}

pub fn page(world: &World, career: &Career, args: &Value) -> Page {
    let d = &career.extra.develop;
    let can = can_coach(career);
    let club = career.club_id;
    let lessons = d
        .lessons
        .iter()
        .map(|l| {
            let mut r = row(vec![
                pcell(world, l.player),
                cell(if l.unlearn { "Dropping" } else { "Learning" }),
                cell(l.move_.label()),
                cell(l.since.to_string()),
                cell(l.ends.to_string()),
                cell(world.player(l.player).map(|p| format!("{}%", (odds(world, p, l.unlearn) * 100.0).round())).unwrap_or_default()),
            ]);
            if can {
                r = r.act(act("Stop", "stop").arg("player", l.player));
            }
            r
        })
        .collect();
    let mut squad: Vec<&Player> = world.squad(club).filter(|p| p.squad == SquadRole::Senior).collect();
    squad.sort_by(|a, b| b.ability.cmp(&a.ability).then(a.id.cmp(&b.id)));
    let chosen = args
        .get("player")
        .and_then(|v| v.as_u64())
        .map(|v| v as Id)
        .or_else(|| args.get("player").and_then(|v| v.as_str()).and_then(|s| s.parse().ok()))
        .and_then(|id| world.player(id))
        .filter(|p| p.club_id == Some(club));
    let mut moves = vec![
        note("A preferred move is a habit a player brings to every match. Coaches can teach one or train one out; it takes two to four months and does not always work."),
        table("Extra work under way", &["Player", "", "Move", "Since", "Until", "Chance"], lessons, "Nobody is working on a move."),
        crate::career::pages::actions(
            "Choose a player",
            vec![act("Pick player", "show").input(select("player", "Player", squad.iter().map(|p| (p.id.to_string(), format!("{} ({:?})", p.person.full_name(), p.position))).collect(), &chosen.map(|p| p.id.to_string()).unwrap_or_default()))],
        ),
    ];
    if let Some(p) = chosen {
        let busy = d.lessons.iter().any(|l| l.player == p.id);
        let has = p
            .traits
            .iter()
            .map(|t| {
                let mut r = row(vec![cell(t.label())]);
                if can {
                    r = r.act(
                        act("Train it out", "start")
                            .arg("player", p.id)
                            .arg("move", key(*t))
                            .arg("unlearn", true)
                            .off(busy.then(|| "He is already working on something.".to_string())),
                    );
                }
                r
            })
            .collect();
        moves.push(table(&format!("{}: what he does now", p.person.full_name()), &["Move"], has, "He has no preferred moves."));
        let could = TRAITS
            .iter()
            .filter(|t| !p.traits.contains(t) && suits(**t, p.position))
            .map(|t| {
                let clash = CLASH.iter().any(|(a, b)| (a == t && p.traits.contains(b)) || (b == t && p.traits.contains(a)));
                let mut r = row(vec![
                    cell(t.label()),
                    cell(format!("{} weeks", weeks(p))),
                    cell(format!("{}%", (odds(world, p, false) * 100.0).round())),
                    cell(if clash { "Clashes with a move he has" } else { "" }).tone("bad"),
                ]);
                if can {
                    let why = if busy {
                        Some("He is already working on something.".to_string())
                    } else if clash {
                        Some("It clashes with a move he already has.".to_string())
                    } else if p.traits.len() >= MAX_MOVES() {
                        Some("He has as many as a player can hold.".to_string())
                    } else {
                        None
                    };
                    r = r.act(act("Teach", "start").arg("player", p.id).arg("move", key(*t)).arg("unlearn", false).off(why));
                }
                r
            })
            .collect();
        moves.push(table("What he could learn", &["Move", "Takes", "Chance", ""], could, "Nothing more suits his position."));
    }
    let log = d.log.iter().rev().map(|(date, t)| row(vec![cell(date.to_string()), cell(t.clone())])).collect();
    moves.push(table("Results", &["Date", "What happened"], log, "No extra work has finished yet."));

    Page {
        title: "Development".into(),
        intro: "Individual player development: teach or unlearn preferred moves.".into(),
        tabs: vec![tab("moves", "Preferred moves", moves).badge(0)],
        ..Default::default()
    }
}

fn page_u18(world: &World, career: &Career) -> Page {
    let d = &career.extra.develop;
    let club = career.club_id;
    let results = d
        .youth_matches
        .iter()
        .rev()
        .take(12)
        .map(|m| {
            let names: Vec<String> = m.scorers.iter().filter_map(|id| world.player(*id).map(|p| p.person.last_name.clone())).collect();
            row(vec![
                cell(m.date.to_string()),
                cell(if m.home { "H" } else { "A" }),
                cell(format!("{} U18", world.club(m.opponent).map(|c| c.short_name.clone()).unwrap_or_default())),
                cell(format!("{}-{}", m.goals_for, m.goals_against)).tone(match m.goals_for.cmp(&m.goals_against) {
                    std::cmp::Ordering::Greater => "good",
                    std::cmp::Ordering::Equal => "",
                    std::cmp::Ordering::Less => "bad",
                }),
                cell(names.join(", ")),
            ])
        })
        .collect();
    let mut lines: Vec<(&Id, &YouthLine)> = d.youth_lines.iter().filter(|(id, _)| world.player(**id).is_some_and(|p| p.club_id == Some(club))).collect();
    lines.sort_by(|a, b| {
        b.1.goals.cmp(&a.1.goals).then((b.1.rating_sum / f32::from(b.1.apps.max(1))).total_cmp(&(a.1.rating_sum / f32::from(a.1.apps.max(1)))))
    });
    let players = lines
        .into_iter()
        .take(25)
        .map(|(id, l)| {
            let p = world.player(*id);
            row(vec![
                pcell(world, *id),
                cell(p.map(|p| format!("{:?}", p.position)).unwrap_or_default()),
                cell(p.map(|p| world.age(&p.person).to_string()).unwrap_or_default()),
                cell(l.apps.to_string()),
                cell(l.goals.to_string()),
                cell(format!("{:.2}", l.rating_sum / f32::from(l.apps.max(1)))),
            ])
        })
        .collect();
    let scholar_rows: Vec<crate::career::pages::Row> = youth(world, club)
        .into_iter()
        .map(|p| {
            let age = p.person.birth_date.age_on(career.date);
            let has_pro = d.pro_contracts.contains(&p.id);
            let status = if has_pro {
                "First Pro Contract"
            } else if d.poach_warned.contains(&p.id) {
                "Scholarship (Poaching risk!)"
            } else {
                "Youth Scholarship"
            };
            let mut r = row(vec![
                pcell(world, p.id),
                cell(format!("{:?}", p.position)),
                cell(age.to_string()),
                cell(status).tone(if has_pro { "good" } else if d.poach_warned.contains(&p.id) { "bad" } else { "" }),
            ]);
            if !has_pro && career.seat.at_club() {
                let why = (age < 17).then(|| "Eligible at age 17.".to_string());
                r = r.act(act("Offer First Pro Contract", "offer_pro").arg("player", p.id).off(why));
            }
            r
        })
        .collect();
    let youth_tab = vec![
        note("Your U18 side competes in a full divisional U18 League every Saturday (Sept–Apr). Appearances count toward match-experience growth, and mirroring your first-team tactic builds tactical familiarity."),
        crate::career::pages::actions(
            "Academy controls",
            vec![
                act(if d.attend_next { "Attending next U18 match ✓" } else { "Attend next U18 match" }, "toggle_attend"),
                act(if d.mirror_tactic { "Mirroring first-team tactic: ON" } else { "Mirroring first-team tactic: OFF" }, "toggle_mirror"),
            ],
        ),
        table("U18 League Table", &["#", "Club", "P", "W", "D", "L", "GD", "Pts"], standings_rows(world, &d.u18_table, "U18"), "U18 League starts in September."),
        table("Recent U18 Results", &["Date", "", "Opponent", "Score", "Scorers"], results, "No U18 matches yet this season."),
        table("U18 Player Stats", &["Player", "Pos", "Age", "Games", "Goals", "Rating"], players, "Nobody has played yet."),
        table("Scholarships & First Pro Contracts", &["Player", "Pos", "Age", "Contract Status"], scholar_rows, "No players in the academy."),
    ];

    Page {
        title: "U18 Squad".into(),
        intro: "Divisional U18 League standings, recent results, player stats, scholarships and first pro contracts.".into(),
        tabs: vec![tab("youth", "U18 League & Squad", youth_tab)],
        ..Default::default()
    }
}

fn page_u21(world: &World, career: &Career) -> Page {
    let d = &career.extra.develop;
    let can = can_coach(career);
    let club = career.club_id;
    let mut squad: Vec<&Player> = world.squad(club).filter(|p| p.squad == SquadRole::Senior).collect();
    squad.sort_by(|a, b| b.ability.cmp(&a.ability).then(a.id.cmp(&b.id)));
    let u21_results = d
        .u21_matches
        .iter()
        .rev()
        .take(12)
        .map(|m| {
            let names: Vec<String> = m.scorers.iter().filter_map(|id| world.player(*id).map(|p| p.person.last_name.clone())).collect();
            row(vec![
                cell(m.date.to_string()),
                cell(if m.home { "H" } else { "A" }),
                cell(format!("{} U21", world.club(m.opponent).map(|c| c.short_name.clone()).unwrap_or_default())),
                cell(format!("{}-{}", m.goals_for, m.goals_against)).tone(match m.goals_for.cmp(&m.goals_against) {
                    std::cmp::Ordering::Greater => "good",
                    std::cmp::Ordering::Equal => "",
                    std::cmp::Ordering::Less => "bad",
                }),
                cell(names.join(", ")),
            ])
        })
        .collect();
    let avail_rows: Vec<crate::career::pages::Row> = squad
        .iter()
        .map(|p| {
            let sharp = career.training.players.get(&p.id).map(|t| (t.sharpness * 100.0).round() as u32).unwrap_or(50);
            let on = d.u21_available.contains(&p.id);
            let mut r = row(vec![
                pcell(world, p.id),
                cell(format!("{:?}", p.position)),
                cell(world.age(&p.person).to_string()),
                cell(format!("{sharp}%")),
                cell(if on { "Available for U21s" } else { "First team only" }).tone(if on { "good" } else { "" }),
            ]);
            if can {
                r = r.act(act(if on { "Remove from U21s" } else { "Make available for U21s" }, "toggle_u21").arg("player", p.id));
            }
            r
        })
        .collect();
    let u21_tab = vec![
        note("Your U21 / Reserves side plays every Monday (Sept–Apr). Toggle returning-from-injury or fringe seniors available for U21s to rebuild match sharpness (+12% per match) and keep 19–21yo graduates developing."),
        table("U21 / Reserves League Table", &["#", "Club", "P", "W", "D", "L", "GD", "Pts"], standings_rows(world, &d.u21_table, "U21"), "U21 League starts in September."),
        table("Recent U21 Results", &["Date", "", "Opponent", "Score", "Scorers"], u21_results, "No U21 matches yet this season."),
        table("Senior Availability for U21s", &["Player", "Pos", "Age", "Sharpness", "Status"], avail_rows, "No senior players."),
    ];

    Page {
        title: "U21 / Reserves".into(),
        intro: "U21 / Reserves league standings, recent results and senior player availability.".into(),
        tabs: vec![tab("u21", "U21 / Reserves", u21_tab)],
        ..Default::default()
    }
}

fn page_youth_comps(world: &World, career: &Career) -> Page {
    let d = &career.extra.develop;
    let club = career.club_id;
    let cup_rows: Vec<crate::career::pages::Row> = d
        .youth_cup
        .as_ref()
        .map(|cup| {
            cup.matches
                .iter()
                .map(|m| {
                    row(vec![
                        cell(m.round.clone()),
                        cell(m.date.to_string()),
                        cell(format!("{} U18", world.club(m.opponent).map(|c| c.short_name.clone()).unwrap_or_default())),
                        cell(format!("{}-{}", m.gf, m.ga)).tone(if m.won { "good" } else { "bad" }),
                        cell(if m.won { "Won" } else { "Eliminated" }).tone(if m.won { "good" } else { "bad" }),
                    ])
                })
                .collect()
        })
        .unwrap_or_default();
    let mut cap_rows: Vec<(Id, u16)> = d.youth_caps.iter().filter(|(id, _)| world.player(**id).is_some_and(|p| p.club_id == Some(club))).map(|(&id, &c)| (id, c)).collect();
    cap_rows.sort_by(|a, b| b.1.cmp(&a.1));
    let caps_table: Vec<crate::career::pages::Row> = cap_rows
        .into_iter()
        .take(15)
        .map(|(id, caps)| {
            let p = world.player(id);
            row(vec![
                pcell(world, id),
                cell(p.map(|x| world.nation_name(&x.person.nationality)).unwrap_or_default()),
                cell(p.map(|x| world.age(&x.person).to_string()).unwrap_or_default()),
                cell(caps.to_string()),
            ])
        })
        .collect();
    let honours_rows: Vec<crate::career::pages::Row> = d
        .honours
        .iter()
        .rev()
        .take(25)
        .map(|h| row(vec![cell(h.year.to_string()), cell(h.competition.clone()), cell(h.winner.clone()), cell(h.note.clone())]))
        .collect();
    let cont_status = if d.continental_youth_active {
        format!("Active (Round {})", d.continental_youth_round + 1)
    } else if in_continental(career, club) {
        "Eliminated / Completed".into()
    } else {
        "Not qualified (continental clubs)".into()
    };
    let cups_tab = vec![
        facts(
            "Youth Cup & Continental Status",
            vec![
                fact("National Youth Cup", d.youth_cup.as_ref().map(|c| if c.active { "In competition" } else if c.winner == Some(club) { "Winners!" } else { "Eliminated" }).unwrap_or("Starts in October")),
                fact("Continental Youth League", cont_status),
            ],
        ),
        table("National Youth Cup Run", &["Round", "Date", "Opponent", "Score", "Result"], cup_rows, "National Youth Cup begins in October."),
        table("Club Youth Internationals (U17/U19 Caps)", &["Player", "Nation", "Age", "Youth Caps"], caps_table, "No youth international caps yet."),
        table("Youth Honours & Tournament Winners", &["Year", "Competition", "Winner", "Notes"], honours_rows, "No youth honours recorded yet."),
    ];

    Page {
        title: "Youth Competitions".into(),
        intro: "National Youth Cup, Continental Youth League, youth international caps and youth honours.".into(),
        tabs: vec![tab("cups", "Youth Cups & Intl", cups_tab)],
        ..Default::default()
    }
}

pub fn run(world: &mut World, career: &mut Career, command: &str, args: &Value) -> Result<String, String> {
    match command {
        "start" => {
            let mv = parse(pages::arg_str(args, "move")?).ok_or("Unknown move.")?;
            start(world, career, pages::arg_id(args, "player")?, mv, args.get("unlearn").and_then(|v| v.as_bool()).unwrap_or(false))
        }
        "stop" => stop(career, pages::arg_id(args, "player")?),
        "toggle_attend" => {
            career.extra.develop.attend_next = !career.extra.develop.attend_next;
            Ok(if career.extra.develop.attend_next {
                "You'll attend the next U18 match from the touchline.".into()
            } else {
                "Cancelled touchline attendance for the next U18 match.".into()
            })
        }
        "toggle_mirror" => {
            career.extra.develop.mirror_tactic = !career.extra.develop.mirror_tactic;
            Ok(if career.extra.develop.mirror_tactic {
                "Academy sides will mirror your first-team tactic.".into()
            } else {
                "Academy sides will use their own youth shape.".into()
            })
        }
        "toggle_u21" => {
            let pid = pages::arg_id(args, "player")?;
            if !career.extra.develop.u21_available.remove(&pid) {
                career.extra.develop.u21_available.insert(pid);
                Ok("Player made available for U21 / Reserves matches.".into())
            } else {
                Ok("Player removed from U21 / Reserves availability.".into())
            }
        }
        "offer_pro" => offer_pro_contract(world, career, pages::arg_id(args, "player")?),
        _ => Err("Unknown development command.".into()),
    }
}
