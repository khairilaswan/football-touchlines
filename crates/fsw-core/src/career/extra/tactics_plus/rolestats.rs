//! Role statistics: every league player's matches by role, each role judged
//! on its own signature number (a regista on progressive passes, a ball
//! winner on tackles and interceptions, a winger on dribbles, a poacher on
//! goals), and "best in the league" honours that make the news, Kickfeed
//! and the player's market value.
//!
//! The full match engine counts the numbers (progressive passes, key
//! passes, dribbles, tackles, distance); matches played with the quick
//! model estimate them from the player's attributes and his match rating.
//!
//! Also here: coaches who specialise in teaching certain roles.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::career::kickfeed::{self, Author, Draft, PostKind, Tone};
use crate::career::news::{self, Category};
use crate::career::{Career, Fixture, FixtureKind};
use crate::matchsim::{MatchOutcome, TeamSheet};
use crate::model::{Attributes, Id, StaffRole, World};
use crate::tactics::Role;

crate::knobs! {
    KNOBS in "roles.stats", group "tactics", section "Role statistics and best in the league";
    /// League matches in a role before a player is ranked in it.
    pub MIN_APPS: u16 = 5 => [1, 20];
    /// Estimated progressive passes per 90 for an average passer (quick-model matches).
    pub PROGRESSIVE_BASE: f32 = 5.5 => [0.0, 20.0];
    /// Estimated key passes per 90 for an average creator.
    pub KEY_PASS_BASE: f32 = 1.3 => [0.0, 6.0];
    /// Estimated dribbles past a man per 90 for an average dribbler.
    pub DRIBBLE_BASE: f32 = 1.4 => [0.0, 6.0];
    /// Estimated tackles and interceptions per 90 for an average defender.
    pub DEFENSIVE_BASE: f32 = 4.0 => [0.0, 12.0];
    /// Share of the ranking score that comes from the signature number (the rest is the average rating).
    pub SIGNATURE_WEIGHT: f32 = 0.6 => [0.0, 1.0];
    /// Rise in market value for the best player in a role in the league.
    pub VALUE_BUMP: f32 = 0.08 => [0.0, 0.5];
    /// Most "best in the league" stories in a month.
    pub STORIES_PER_MONTH: usize = 2 => [0, 10];
    /// Extra role learning per day from a coach who specialises in the role (at 100 coaching).
    pub COACH_LEARN: f32 = 0.006 => [0.0, 0.05];
    /// Roles each coach can specialise in.
    pub COACH_ROLES: usize = 2 => [1, 4];
}

/// The number a role is judged on.
#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, PartialOrd, Ord)]
#[serde(rename_all = "snake_case")]
pub enum Metric {
    Progressive,
    KeyPasses,
    Dribbles,
    Goals,
    Defensive,
    Distance,
    Rating,
}

impl Metric {
    pub fn label(self) -> &'static str {
        match self {
            Metric::Progressive => "Progressive passes per 90",
            Metric::KeyPasses => "Key passes per 90",
            Metric::Dribbles => "Dribbles past a man per 90",
            Metric::Goals => "Goals per 90",
            Metric::Defensive => "Tackles and interceptions per 90",
            Metric::Distance => "Kilometres run per 90",
            Metric::Rating => "Average rating",
        }
    }
    pub fn short(self) -> &'static str {
        match self {
            Metric::Progressive => "Prog. passes/90",
            Metric::KeyPasses => "Key passes/90",
            Metric::Dribbles => "Dribbles/90",
            Metric::Goals => "Goals/90",
            Metric::Defensive => "Tkl+Int/90",
            Metric::Distance => "Km/90",
            Metric::Rating => "Rating",
        }
    }
}

/// What a role is judged on.
pub fn metric_of(role: Role) -> Metric {
    use Role::*;
    match role {
        Regista | DeepPlaymaker | Playmaker | MidfieldPlaymaker | BallPlayingDefender | Libero | PlaymakingWingBack | InvertedFullBack | PlaymakingKeeper
        | SegundoVolante => Metric::Progressive,
        Creator | Enganche | Trequartista | WidePlaymaker | FalseNine | AttackingMidfielder | Roamer => Metric::KeyPasses,
        Winger | InsideForward | InvertedWinger | DriftingWinger | Carrier | Mezzala | WideForward | AdvancedWingBack | Fluidificante => Metric::Dribbles,
        Striker | Poacher | AdvancedForward | SecondStriker | Raumdeuter | PontaDeLanca | ChannelForward | AllRoundForward | TargetForward
        | WideTargetForward | BoxMidfielder => Metric::Goals,
        BallWinner
        | Anchor
        | DefensiveMidfielder
        | HoldingMidfielder
        | PressingMidfielder
        | Stopper
        | CentreBack
        | CoveringDefender
        | NoNonsenseDefender
        | FullBack
        | HoldingFullBack
        | PressingFullBack
        | WideCentreBack
        | DroppingPivot
        | DroppingMidfielder
        | Carrilero
        | OverlappingCentreBack
        | InsideFullBack => Metric::Defensive,
        BoxToBox
        | ChannelRunner
        | WideWorker
        | PressingForward
        | TrackingForward
        | TrackingAttackingMidfielder
        | WingBack
        | CentralMidfielder
        | CentralOutlet
        | WideOutlet
        | DeepLyingForward => Metric::Distance,
        _ => Metric::Rating,
    }
}

/// One player's numbers in one role this season.
#[derive(Debug, Clone, Copy, Default, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct Line {
    pub apps: u16,
    pub minutes: u32,
    pub rating_sum: f32,
    /// Goals scored while playing this role.
    pub goals: u16,
    /// Assists provided while playing this role.
    pub assists: u16,
    /// Sum of the signature number over his matches.
    pub value: f32,
    /// Matches where the engine counted the number (the rest are estimates).
    pub measured: u16,
    /// The part of `value` the engine counted, before it is put on the
    /// same scale as the estimates.
    pub raw: f32,
}

impl Line {
    pub fn per90(&self, m: Metric) -> f32 {
        self.per90_scaled(m, 1.0)
    }
    /// Per 90, with the engine-counted part put on the estimates' scale.
    pub fn per90_scaled(&self, m: Metric, scale: f32) -> f32 {
        match m {
            Metric::Rating => self.rating(),
            _ => (self.value - self.raw + self.raw * scale) * 90.0 / (self.minutes.max(1) as f32),
        }
    }
    pub fn rating(&self) -> f32 {
        self.rating_sum / f32::from(self.apps.max(1))
    }
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct PlayerRoles {
    pub club: Id,
    pub competition: Id,
    pub roles: Vec<(Role, Line)>,
}

/// An honour: the best player in a role in a league this season.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Honour {
    pub season: i32,
    pub competition: Id,
    pub role: Role,
    pub player: Id,
    pub name: String,
    pub club: Id,
    pub per90: f32,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct RoleStats {
    pub season: i32,
    /// This season's league numbers by player.
    pub players: BTreeMap<Id, PlayerRoles>,
    /// Who holds each "best in the league" title in the career's league now.
    pub holders: Vec<Honour>,
    /// Titles from finished seasons (the career's league), newest last.
    pub past: Vec<Honour>,
    /// For each number, the engine's count and the estimate for the same
    /// matches, summed: the engine and the estimates count differently,
    /// so counted matches are scaled to the estimates before ranking.
    pub calibration: BTreeMap<Metric, (f32, f32)>,
}

impl RoleStats {
    /// What an engine-counted number is multiplied by to match the estimates.
    pub fn scale(&self, m: Metric) -> f32 {
        match self.calibration.get(&m) {
            Some(&(counted, estimated)) if counted > 1.0 && estimated > 0.0 => (estimated / counted).clamp(0.1, 10.0),
            _ => 1.0,
        }
    }
}

/// Roles each coach is teaching, chosen by the manager (else from the
/// coach's strengths).
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct Coaches {
    pub chosen: BTreeMap<Id, Vec<Role>>,
}

// ------------------------------------------------------------ recording

fn attr_avg(a: &Attributes, f: &[fn(&Attributes) -> u8]) -> f32 {
    f.iter().map(|g| f32::from(g(a))).sum::<f32>() / f.len().max(1) as f32
}

/// The quick model's estimate of a signature number over `minutes`.
pub fn estimate(m: Metric, a: &Attributes, rating: f32, minutes: u16, goals: u8) -> f32 {
    let scale = |v: f32| (v / 65.0).max(0.2).powf(1.5) * (rating / 6.8).clamp(0.5, 1.5) * f32::from(minutes) / 90.0;
    match m {
        Metric::Progressive => PROGRESSIVE_BASE() * scale(attr_avg(a, &[|a| a.passing, |a| a.vision, |a| a.technique])),
        Metric::KeyPasses => KEY_PASS_BASE() * scale(attr_avg(a, &[|a| a.vision, |a| a.passing, |a| a.flair])),
        Metric::Dribbles => DRIBBLE_BASE() * scale(attr_avg(a, &[|a| a.dribbling, |a| a.agility, |a| a.flair])),
        Metric::Defensive => DEFENSIVE_BASE() * scale(attr_avg(a, &[|a| a.tackling, |a| a.anticipation, |a| a.positioning])),
        Metric::Distance => {
            let w = attr_avg(a, &[|a| a.stamina, |a| a.work_rate]);
            (9.0 + 3.0 * w / 100.0) * f32::from(minutes) / 90.0
        }
        Metric::Goals => f32::from(goals),
        Metric::Rating => 0.0,
    }
}

fn measured(m: Metric, pa: &crate::matchsim::analysis::PlayerAnalysis, goals: u8) -> f32 {
    match m {
        Metric::Progressive => f32::from(pa.progressive),
        Metric::KeyPasses => f32::from(pa.key_passes),
        Metric::Dribbles => f32::from(pa.dribbles),
        Metric::Defensive => f32::from(pa.tackles + pa.interceptions),
        Metric::Distance => pa.distance / 1000.0,
        Metric::Goals => f32::from(goals),
        Metric::Rating => 0.0,
    }
}

/// After any league match in the world.
pub fn record(_world: &World, career: &mut Career, fixture: &Fixture, home: &TeamSheet, away: &TeamSheet, outcome: &MatchOutcome) {
    if fixture.kind != FixtureKind::League {
        return;
    }
    let st = &mut career.extra.tactics_plus.stats;
    if st.season != career.season.year {
        st.season = career.season.year;
        st.players.clear();
    }
    for (side, sheet) in [home, away].into_iter().enumerate() {
        for (k, mp) in sheet.starters.iter().enumerate() {
            let Some(line) = outcome.players.iter().find(|l| l.id == mp.id && usize::from(l.team) == side) else { continue };
            if line.minutes == 0 {
                continue;
            }
            let role = sheet
                .plans
                .get(k)
                .map(|p| p.role)
                .unwrap_or_else(|| crate::tactics::roles::default_role(sheet.slots.get(k).map(|s| s.position).unwrap_or(mp.natural_position)));
            let m = metric_of(role);
            let pa = outcome.analysis.as_ref().and_then(|a| a.players.iter().find(|p| p.id == mp.id));
            let guess = estimate(m, &mp.attributes, line.rating, line.minutes, line.goals);
            let (value, was_measured) = match pa {
                Some(pa) => {
                    let v = measured(m, pa, line.goals);
                    let c = st.calibration.entry(m).or_default();
                    c.0 += v;
                    c.1 += guess;
                    (v, true)
                }
                None => (guess, false),
            };
            let pr = st.players.entry(mp.id).or_default();
            pr.club = sheet.club_id;
            pr.competition = fixture.competition_id;
            let l = match pr.roles.iter().position(|(r, _)| *r == role) {
                Some(i) => &mut pr.roles[i].1,
                None => {
                    pr.roles.push((role, Line::default()));
                    &mut pr.roles.last_mut().unwrap().1
                }
            };
            l.apps += 1;
            l.minutes += u32::from(line.minutes);
            l.rating_sum += line.rating;
            l.goals += u16::from(line.goals);
            l.assists += u16::from(line.assists);
            l.value += value;
            l.measured += u16::from(was_measured);
            if was_measured {
                l.raw += value;
            }
        }
    }
}

// ------------------------------------------------------------ rankings

/// A ranked player in a role.
#[derive(Debug, Clone, Serialize)]
pub struct Ranked {
    pub player: Id,
    pub club: Id,
    pub line: Line,
    pub per90: f32,
    pub score: f32,
}

/// The players of a league in a role, best first.
pub fn ranking(career: &Career, competition: Id, role: Role) -> Vec<Ranked> {
    let m = metric_of(role);
    let scale = career.extra.tactics_plus.stats.scale(m);
    let mut v: Vec<Ranked> = career
        .extra
        .tactics_plus
        .stats
        .players
        .iter()
        .filter(|(_, p)| p.competition == competition)
        .filter_map(|(&id, p)| p.roles.iter().find(|(r, l)| *r == role && l.apps >= MIN_APPS()).map(|(_, l)| (id, p.club, *l)))
        .map(|(player, club, line)| Ranked { player, club, line, per90: line.per90_scaled(m, scale), score: 0.0 })
        .collect();
    if v.is_empty() {
        return v;
    }
    let mean = |f: &dyn Fn(&Ranked) -> f32| (v.iter().map(f).sum::<f32>() / v.len() as f32).max(0.01);
    let (sig, rat) = (mean(&|r| r.per90), mean(&|r| r.line.rating()));
    let w = SIGNATURE_WEIGHT();
    for r in v.iter_mut() {
        r.score = if m == Metric::Rating { r.line.rating() / rat } else { w * r.per90 / sig + (1.0 - w) * r.line.rating() / rat };
    }
    v.sort_by(|a, b| b.score.total_cmp(&a.score));
    v
}

/// Roles played by enough players in a league to rank, most played first.
pub fn ranked_roles(career: &Career, competition: Id) -> Vec<(Role, usize)> {
    let mut count: BTreeMap<Role, usize> = BTreeMap::new();
    for p in career.extra.tactics_plus.stats.players.values().filter(|p| p.competition == competition) {
        for (r, l) in &p.roles {
            if l.apps >= MIN_APPS() {
                *count.entry(*r).or_default() += 1;
            }
        }
    }
    let mut v: Vec<(Role, usize)> = count.into_iter().filter(|(_, n)| *n >= 3).collect();
    v.sort_by(|a, b| b.1.cmp(&a.1));
    v
}

/// "The best regista in the league", if he holds a title.
pub fn title_of(career: &Career, player: Id) -> Option<String> {
    career.extra.tactics_plus.stats.holders.iter().find(|h| h.player == player).map(|h| format!("the best {} in the league", h.role.info().name.to_lowercase()))
}

fn league(world: &World, career: &Career) -> Option<Id> {
    world.club(career.club_id).map(|c| c.competition_id)
}

/// On the first of each month: new title holders make the news.
pub fn monthly(world: &mut World, career: &mut Career) {
    let Some(comp) = league(world, career) else { return };
    let year = career.season.year;
    let mut stories = 0;
    let mut roles = ranked_roles(career, comp);
    // The career club's players' roles come first, so their titles are not crowded out.
    let ours = |r: Role| {
        career.extra.tactics_plus.stats.players.values().any(|p| p.club == career.club_id && p.roles.iter().any(|(x, l)| *x == r && l.apps >= MIN_APPS()))
    };
    roles.sort_by_key(|(r, _)| !ours(*r));
    for (role, _) in roles {
        let rank = ranking(career, comp, role);
        let Some(top) = rank.first() else { continue };
        let held = career.extra.tactics_plus.stats.holders.iter().position(|h| h.role == role && h.competition == comp);
        if held.map(|i| career.extra.tactics_plus.stats.holders[i].player) == Some(top.player) {
            continue;
        }
        let Some(p) = world.player(top.player) else { continue };
        let name = p.person.full_name();
        let honour = Honour { season: year, competition: comp, role, player: top.player, name: name.clone(), club: top.club, per90: top.per90 };
        match held {
            Some(i) => career.extra.tactics_plus.stats.holders[i] = honour,
            None => career.extra.tactics_plus.stats.holders.push(honour),
        }
        // A title is worth money (once a season per role).
        if let Some(pm) = world.players.iter_mut().find(|x| x.id == top.player) {
            pm.value = (pm.value as f64 * (1.0 + f64::from(VALUE_BUMP()))).round() as i64;
        }
        if stories >= STORIES_PER_MONTH() {
            continue;
        }
        stories += 1;
        let role_name = role.info().name.to_lowercase();
        let club = world.club(top.club).map(|c| c.short_name.clone()).unwrap_or_default();
        let m = metric_of(role);
        let number =
            if m == Metric::Rating { format!("an average rating of {:.2}", top.per90) } else { format!("{:.1} {}", top.per90, m.label().to_lowercase()) };
        news::club_story(
            world,
            career,
            Category::Press,
            &format!("{name} is the best {role_name} in the league"),
            &format!("{name} of {club} leads the league's {role_name}s with {number} over {} matches in the role.", top.line.apps),
            if top.club == career.club_id { 3 } else { 2 },
        );
        let w: &World = world;
        if top.club == career.club_id {
            let d = Draft::new(
                Author::Player(top.player),
                PostKind::Praise,
                Tone::Proud,
                format!("Best {role_name} in the league? I'll take it. Credit to the lads around me."),
                3,
            )
            .topic(format!("best-{}", role_name.replace(' ', "-")));
            kickfeed::publish(w, career, d);
        } else if let Some(&fan) = kickfeed::fans_of(w, career, top.club).first() {
            let d = Draft::new(
                Author::Fan(fan),
                PostKind::FanTalk,
                Tone::Proud,
                format!("Told you all season. {name} is the best {role_name} in this league and it isn't close."),
                2,
            );
            kickfeed::publish(w, career, d);
        }
    }
}

/// At the season's end the career league's titles go into the history.
pub fn season_end(_world: &mut World, career: &mut Career) {
    let st = &mut career.extra.tactics_plus.stats;
    let mut done = std::mem::take(&mut st.holders);
    st.past.append(&mut done);
    let n = st.past.len();
    if n > 200 {
        st.past.drain(..n - 200);
    }
}

// ------------------------------------------------------------ role coaches

fn teaches(s: &crate::model::Staff) -> bool {
    matches!(s.role, StaffRole::Coach | StaffRole::AssistantManager | StaffRole::YouthCoach | StaffRole::GoalkeepingCoach | StaffRole::SetPieceCoach)
}

/// The roles a coach would teach if left to choose: from his strongest
/// coaching speciality.
pub fn natural_roles(s: &crate::model::Staff) -> Vec<Role> {
    let a = &s.attributes;
    let mut by: Vec<(u8, &[Role])> = vec![
        (a.attacking, &[Role::InsideForward, Role::AdvancedForward, Role::Winger, Role::Poacher]),
        (a.defending, &[Role::BallWinner, Role::Stopper, Role::Anchor, Role::CoveringDefender]),
        (a.possession, &[Role::Regista, Role::DeepPlaymaker, Role::BallPlayingDefender, Role::Playmaker]),
        (a.technical, &[Role::Mezzala, Role::Trequartista, Role::Creator, Role::InvertedWinger]),
    ];
    if s.role == StaffRole::GoalkeepingCoach {
        by = vec![(a.gk_distribution, &[Role::SweeperKeeper, Role::PlaymakingKeeper])];
    }
    by.sort_by(|x, y| y.0.cmp(&x.0));
    let h = crate::rng::hash_str(&format!("coach-roles-{}", s.id)) as usize;
    let list = by[0].1;
    let n = COACH_ROLES().min(list.len());
    (0..n).map(|i| list[(h + i) % list.len()]).collect()
}

pub fn roles_of(career: &Career, s: &crate::model::Staff) -> Vec<Role> {
    career.extra.tactics_plus.coaches.chosen.get(&s.id).cloned().unwrap_or_else(|| natural_roles(s))
}

/// The club's coaches and the roles each teaches.
pub fn coaches(world: &World, career: &Career) -> Vec<(Id, String, StaffRole, u8, Vec<Role>)> {
    world.club_staff(career.club_id).filter(|s| teaches(s)).map(|s| (s.id, s.person.full_name(), s.role, s.attributes.coaching, roles_of(career, s))).collect()
}

/// Every day: players in a role a coach specialises in learn it faster.
pub fn coach_day(world: &World, career: &mut Career) {
    let coaches = coaches(world, career);
    if coaches.is_empty() {
        return;
    }
    let mut best: BTreeMap<Role, u8> = BTreeMap::new();
    for (_, _, _, coaching, roles) in &coaches {
        for r in roles {
            let e = best.entry(*r).or_default();
            *e = (*e).max(*coaching);
        }
    }
    for (id, natural, ip, oop) in crate::career::training::current_roles(career) {
        if career.players.get(&id).is_some_and(|s| s.injury_days > 0) {
            continue;
        }
        for role in [ip, oop] {
            if let Some(&c) = best.get(&role) {
                crate::career::training::learn_role(&mut career.training, id, natural, role, COACH_LEARN() * f32::from(c) / 100.0);
            }
        }
    }
}

/// The manager picks the roles a coach teaches.
pub fn set_coach_role(world: &mut World, career: &mut Career, args: &Value) -> Result<String, String> {
    let id = crate::career::pages::arg_id(args, "coach")?;
    let s = world.club_staff(career.club_id).find(|s| s.id == id && teaches(s)).ok_or("That coach is not on your staff.")?;
    let name = s.person.full_name();
    let slot = args.get("slot").and_then(|v| v.as_u64()).unwrap_or(0) as usize;
    let key = crate::career::pages::arg_str(args, "role")?;
    let role: Role = serde_json::from_value(Value::String(key.into())).map_err(|_| "Choose a role.".to_string())?;
    let mut roles = roles_of(career, s);
    while roles.len() <= slot {
        roles.push(role);
    }
    roles[slot] = role;
    roles.dedup();
    roles.truncate(COACH_ROLES());
    career.extra.tactics_plus.coaches.chosen.insert(id, roles);
    Ok(format!("{name} will specialise in the {}.", role.info().name))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_role_has_a_metric_and_lines_average() {
        for &r in Role::ALL {
            let _ = metric_of(r).label();
        }
        assert_eq!(metric_of(Role::Regista), Metric::Progressive);
        let l = Line { apps: 2, minutes: 180, rating_sum: 14.0, goals: 0, assists: 0, value: 12.0, measured: 1, raw: 8.0 };
        assert_eq!(l.per90(Metric::Progressive), 6.0);
        // The engine-counted 8 halved to the estimates' scale: 4 + 4 over two matches.
        assert_eq!(l.per90_scaled(Metric::Progressive, 0.5), 4.0);
        let mut st = RoleStats::default();
        assert_eq!(st.scale(Metric::Progressive), 1.0);
        st.calibration.insert(Metric::Progressive, (20.0, 10.0));
        assert_eq!(st.scale(Metric::Progressive), 0.5);
        assert_eq!(l.rating(), 7.0);
        let a = Attributes::from_values(&vec![60; Attributes::NAMES.len()]);
        assert!(estimate(Metric::Distance, &a, 6.8, 90, 0) > 8.0);
    }
}
