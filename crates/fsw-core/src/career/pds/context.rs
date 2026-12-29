//! Standing states (worked out from the situation) and match states (found
//! for one fixture), and how all of a player's states reach his team sheet.

use super::{sens_of, visible, Career};
use crate::career::Fixture;
use crate::date::Date;
use crate::matchsim::{StateTag, TeamSheet};
use crate::model::{Id, Player, SquadRole, World};
use crate::pds::{self, apply::Ctx, tuning as t, Active, Kind, Vis};
use crate::rng::Rng;
use crate::talk::Who;

/// A state with what the UI and the match need to know about it.
#[derive(Debug, Clone, PartialEq)]
pub struct Tagged {
    pub kind: Kind,
    pub power: f32,
    pub stacks: u8,
    pub known: bool,
    pub cause: String,
}

impl Tagged {
    fn new(kind: Kind, cause: impl Into<String>, known: bool) -> Self {
        Tagged { kind, power: 1.0, stacks: 1, known, cause: cause.into() }
    }
}

/// A club's results, oldest first: (date, 'W'/'D'/'L', at home, cup tie).
pub fn results(career: &Career, club: Id) -> Vec<(Date, char, bool, bool)> {
    let mut v: Vec<(Date, char, bool, bool)> = career
        .season
        .fixtures
        .iter()
        .filter(|f| (f.home == club || f.away == club) && f.kind != crate::career::FixtureKind::Friendly)
        .filter_map(|f| {
            let r = f.result.as_ref()?;
            let side = usize::from(f.away == club);
            let c = match r.winner() {
                Some(w) if w == side => 'W',
                Some(_) => 'L',
                None => 'D',
            };
            Some((f.date, c, side == 0 && !f.neutral, f.knockout))
        })
        .collect();
    v.sort_by_key(|x| x.0);
    v
}

fn run_of(res: &[(Date, char, bool, bool)], pred: impl Fn(char) -> bool) -> usize {
    res.iter().rev().take_while(|r| pred(r.1)).count()
}

/// Where a club stands in its league: (position from 1, clubs, points, games
/// left, points of 1st, 2nd, the last safe place and the first relegation place).
pub struct Standing {
    pub pos: usize,
    pub clubs: usize,
    pub points: i32,
    pub left: usize,
    pub top: [i32; 2],
    pub safe: i32,
    pub drop: i32,
}

pub fn standing(world: &World, career: &Career, club: Id) -> Option<Standing> {
    let c = world.club(club)?;
    let comp = c.competition_id;
    let ids: Vec<Id> = world.clubs.iter().filter(|x| x.competition_id == comp).map(|x| x.id).collect();
    if ids.len() < 6 {
        return None;
    }
    let table = crate::career::league_table(&career.season.fixtures, comp, &ids);
    let pos = table.iter().position(|r| r.club_id == club)? + 1;
    let left = career.season.fixtures.iter().filter(|f| f.competition_id == comp && f.result.is_none() && (f.home == club || f.away == club)).count();
    let pts = |i: usize| table.get(i).map(|r| i32::from(r.points)).unwrap_or(0);
    let n = table.len();
    Some(Standing { pos, clubs: n, points: pts(pos - 1), left, top: [pts(0), pts(1)], safe: pts(n.saturating_sub(4)), drop: pts(n.saturating_sub(3)) })
}

/// Team states that come from the situation: form, the table, the dressing room.
pub fn standing_team(world: &World, career: &Career, club: Id) -> Vec<Tagged> {
    use t::form as f;
    let mut out = Vec::new();
    let res = results(career, club);
    let wins = run_of(&res, |c| c == 'W');
    if wins >= usize::from(f::MOMENTUM_WINS()) {
        let stacks = (wins + 1 - usize::from(f::MOMENTUM_WINS())).min(3) as u8;
        out.push(Tagged { stacks, ..Tagged::new(Kind::Momentum, format!("{wins} wins in a row"), true) });
    }
    let losses = run_of(&res, |c| c == 'L');
    if losses >= usize::from(f::SLUMP_LOSSES()) {
        out.push(Tagged::new(Kind::LosingSlump, format!("{losses} defeats in a row"), true));
    }
    let home: Vec<_> = res.iter().filter(|r| r.2).cloned().collect();
    let unbeaten = run_of(&home, |c| c != 'L');
    if unbeaten >= usize::from(f::FORTRESS_HOME()) {
        out.push(Tagged::new(Kind::FortressHome, format!("unbeaten in {unbeaten} home games"), true));
    }
    let winless_home = run_of(&home, |c| c != 'W');
    if winless_home >= 5 {
        out.push(Tagged::new(Kind::ToxicCrowd, format!("{winless_home} home games without a win"), true));
    }
    if let Some(s) = standing(world, career, club) {
        if s.left > 0 && s.left <= f::RUN_IN() {
            let can_gain = 3 * s.left as i32;
            if s.pos > s.clubs - 3 || (s.points - s.drop <= 3 && s.pos > s.clubs - 5) {
                out.push(Tagged::new(Kind::RelegationNerves, format!("{} with {} to play", crate::career::ordinal(s.pos as u8), s.left), true));
            } else if s.pos <= 2 && (s.top[0] - s.top[1]).abs() <= 3 {
                out.push(Tagged::new(Kind::TitlePressure, format!("in a title race with {} to play", s.left), true));
            } else if s.left <= f::HOLIDAY_LEFT() && s.top[1] - s.points > can_gain && s.points - s.drop > can_gain {
                let known = club == career.club_id;
                out.push(Tagged::new(Kind::HolidayMode, "nothing left to play for", known));
            }
        }
    }
    if club == career.club_id && career.seat.at_club() && !career.sacked {
        let cliques = crate::career::dynamics::cliques(world, career);
        let cohesion = f32::from(crate::career::dynamics::cohesion(world, career, &cliques)) / 100.0;
        if cohesion <= f::DIVIDED_COHESION() {
            out.push(Tagged::new(Kind::DividedDressingRoom, format!("cohesion {:.0}%", cohesion * 100.0), true));
        } else if cohesion >= f::UNITED_COHESION() {
            let mood = squad_mood(world, career, club);
            if mood >= 15 {
                out.push(Tagged::new(Kind::UnitedDressingRoom, format!("cohesion {:.0}% and a happy squad", cohesion * 100.0), true));
            }
        }
    } else if let Some(coh) = crate::career::dynamics::club_cohesion(career, club) {
        let cohesion = f32::from(coh) / 100.0;
        if cohesion <= f::DIVIDED_COHESION() {
            out.push(Tagged::new(Kind::DividedDressingRoom, format!("cohesion {:.0}%", cohesion * 100.0), false));
        } else if cohesion >= f::UNITED_COHESION() {
            let mood = squad_mood(world, career, club);
            if mood >= 15 {
                out.push(Tagged::new(Kind::UnitedDressingRoom, format!("cohesion {:.0}% and a happy squad", cohesion * 100.0), false));
            }
        }
    }
    out
}

fn squad_mood(world: &World, career: &Career, club: Id) -> i32 {
    let ids: Vec<Id> = world.squad(club).filter(|p| p.squad == SquadRole::Senior).map(|p| p.id).collect();
    if ids.is_empty() {
        return 0;
    }
    ids.iter().map(|&i| i32::from(career.talk.mood(i))).sum::<i32>() / ids.len() as i32
}

/// Context about a club worked out once for all its players.
pub struct ClubCtx {
    pub club: Id,
    pub captain: Option<Id>,
    pub captain_lead: u8,
    pub ours: bool,
    /// Nationalities in the senior squad, with counts.
    pub nations: std::collections::BTreeMap<String, u8>,
    pub town: String,
}

pub fn club_ctx(world: &World, career: &Career, club: Id) -> ClubCtx {
    let cap = super::captain_of(world, career, club);
    let mut nations = std::collections::BTreeMap::new();
    for p in world.squad(club).filter(|p| p.squad == SquadRole::Senior) {
        *nations.entry(p.person.nationality.clone()).or_insert(0u8) += 1;
    }
    ClubCtx {
        club,
        captain: cap.map(|c| c.0),
        captain_lead: cap.map(|c| c.1).unwrap_or(0),
        ours: club == career.club_id && career.seat.at_club() && !career.sacked,
        nations,
        town: world.club(club).map(|c| c.town.clone()).unwrap_or_default(),
    }
}

/// Player states that come from the situation (not stored).
pub fn standing_player(world: &World, career: &Career, p: &Player, cc: &ClubCtx) -> Vec<Tagged> {
    use t::form as f;
    let mut out = Vec::new();
    let today = career.date;
    let age = world.age(&p.person);
    let c = &p.hidden.personality;
    let vis = |v: Vis| visible(world, career, p.id, p.club_id, v);
    let mood = i32::from(career.talk.mood(p.id));
    if let Some(con) = &p.contract {
        let days = today.days_until(con.expires);
        if (0..=f::CONTRACT_DAYS()).contains(&days) && p.loan.is_none() {
            if age >= 34 {
                out.push(Tagged::new(Kind::LastDance, "his final season", vis(Vis::Public)));
            } else if c.ambition >= 55 && !career.market.renewal_rounds.contains_key(&p.id) {
                out.push(Tagged::new(Kind::ContractYear, format!("contract ends {}", con.expires), vis(Vis::Private)));
            }
        }
    }
    if cc.captain == Some(p.id) {
        out.push(Tagged::new(Kind::CaptainsArmband, "club captain", true));
    }
    if !cc.town.is_empty() {
        if let Some(b) = p.person.identity.birthplace {
            if world.cities.iter().any(|x| x.id == b && x.name == cc.town) {
                out.push(Tagged::new(Kind::HometownHero, format!("born in {}", cc.town), true));
            }
        }
    }
    if mood <= f::UNSETTLED_MOOD() {
        if c.ambition >= 60 || career.market.listed.contains(&p.id) {
            out.push(Tagged::new(Kind::WantsOut, "very unhappy and looking for a way out", vis(Vis::Staff)));
        } else {
            out.push(Tagged::new(Kind::Unsettled, "very unhappy at the club", vis(Vis::Close)));
        }
    } else if mood >= f::BUZZING_MOOD() {
        out.push(Tagged::new(Kind::Buzzing, "delighted at the club", vis(Vis::Staff)));
    }
    if career.market.listed.contains(&p.id) && mood <= -25 {
        out.push(Tagged::new(Kind::Exiled, "transfer listed and unhappy", true));
    }
    // A big-money signing still waiting for his first goal.
    if matches!(p.position, crate::model::Position::ST | crate::model::Position::AM | crate::model::Position::LW | crate::model::Position::RW) {
        if let Some(s) = career.players.get(&p.id) {
            if s.goals == 0 && s.apps >= f::PRESSURE_APPS() {
                let fee = career.market.history.iter().rev().find(|n| n.player_id == p.id && n.to == p.club_id).map(|n| n.fee).unwrap_or(0);
                if fee >= f::PRESSURE_FEE() {
                    out.push(Tagged::new(Kind::PressureCooker, format!("{} games without a goal since a big move", s.apps), true));
                }
            }
        }
    }
    // A foreigner far from home with nobody from his country.
    let joined = crate::career::dynamics::joined_date_of(career, cc.club, p.id);
    if let Some(j) = joined {
        let days = j.days_until(today);
        let foreign = !p.person.nationality.is_empty() && world.club(cc.club).is_some_and(|cl| !cl.nation.is_empty() && cl.nation != p.person.nationality);
        let alone = cc.nations.get(&p.person.nationality).copied().unwrap_or(0) <= 1;
        let adaptable = if c.adaptability == 0 { 50 } else { c.adaptability };
        if foreign && alone && days < f::HOMESICK_DAYS() && adaptable < 45 {
            out.push(Tagged::new(Kind::Homesick, "new country, nobody from home", vis(Vis::Close)));
        }
    }
    // Pairs at the human club: partnerships and feuds.
    if cc.ours {
        for q in world.squad(cc.club).filter(|q| q.id != p.id && q.squad == SquadRole::Senior) {
            let a = crate::talk::relations::get(world, career, Who::Player(p.id), Who::Player(q.id));
            if i32::from(a.rivalry) >= f::FEUD_RIVALRY() {
                out.push(Tagged { power: 1.0, ..Tagged::new(Kind::Feud, format!("with {}", q.person.last_name), vis(Vis::Close)) });
                break;
            }
        }
    }
    for x in out.iter_mut().filter(|x| !x.known) {
        let key = super::events::told_key(p.id, x.kind);
        x.known = career.pds.told.contains(&key) || career.pds.scouted.contains(&key);
    }
    out
}

/// Partnerships at a club among the players picked: pairs who trust each
/// other and both play.
fn partnerships(world: &World, career: &Career, ids: &[Id]) -> Vec<(Id, Id)> {
    let mut out = Vec::new();
    for (k, &a) in ids.iter().enumerate() {
        for &b in &ids[k + 1..] {
            let ab = crate::talk::relations::get(world, career, Who::Player(a), Who::Player(b));
            if i32::from(ab.trust) < t::form::PARTNER_TRUST() {
                continue;
            }
            let ba = crate::talk::relations::get(world, career, Who::Player(b), Who::Player(a));
            if i32::from(ba.trust) >= t::form::PARTNER_TRUST() {
                out.push((a, b));
            }
        }
    }
    out
}

/// How big a fixture is: a final, a derby, a top-of-the-table clash.
pub fn big_occasion(world: &World, career: &Career, f: &Fixture) -> Option<&'static str> {
    let rn = f.round_name.to_lowercase();
    if f.knockout && rn.contains("final") && !rn.contains("quarter") && !rn.contains("semi") {
        return Some("a final");
    }
    if f.knockout && rn.contains("semi") {
        return Some("a semi-final");
    }
    if derby(world, f) {
        return Some("a derby");
    }
    if f.kind == crate::career::FixtureKind::Playoff {
        return Some("a play-off");
    }
    let top = |c: Id| standing(world, career, c).is_some_and(|s| s.pos <= 2 && s.left <= t::form::RUN_IN());
    if f.kind == crate::career::FixtureKind::League && top(f.home) && top(f.away) {
        return Some("a title decider");
    }
    None
}

pub fn derby(world: &World, f: &Fixture) -> bool {
    let rival = |a: Id, b: Id| world.club(a).is_some_and(|c| c.rival_ids.contains(&b));
    rival(f.home, f.away) || rival(f.away, f.home)
}

/// Team states found for one fixture.
pub fn match_team(world: &World, career: &Career, f: &Fixture, club: Id, sheet: &TeamSheet) -> Vec<Tagged> {
    let mut out = Vec::new();
    let opp = if f.home == club { f.away } else { f.home };
    let home = f.home == club && !f.neutral;
    let rep = |c: Id| world.club(c).map(|x| i32::from(x.reputation)).unwrap_or(50);
    let gap = rep(opp) - rep(club);
    if derby(world, f) {
        out.push(Tagged::new(Kind::DerbyFever, "a derby", true));
    }
    if gap >= t::form::UNDERDOG_GAP() {
        out.push(Tagged::new(Kind::UnderdogSpirit, "nobody gives them a chance", true));
    }
    let big = big_occasion(world, career, f);
    let res = results(career, club);
    if !f.neutral {
        let streak = run_of(&res, |c| c == 'W');
        if big.is_some() || (home && streak >= 4) {
            out.push(Tagged::new(if home { Kind::ElectricAtmosphere } else { Kind::HostileCrowd }, big.unwrap_or("a packed ground"), true));
        }
    }
    // The fans' mood on Kickfeed reaches the stands.
    if home && club == career.club_id && !career.kickfeed.settings.off {
        let m = career.kickfeed.fan_mood;
        if m <= crate::career::kickfeed::tune::mood::TOXIC() {
            out.push(Tagged::new(Kind::ToxicCrowd, format!("#{} trending on Kickfeed", crate::career::kickfeed::make::out_tag(world, career)), true));
        } else if m >= crate::career::kickfeed::tune::mood::ELECTRIC() && !out.iter().any(|x| x.kind == Kind::ElectricAtmosphere) {
            out.push(Tagged::new(Kind::ElectricAtmosphere, "the fans are buzzing on Kickfeed", true));
        }
    }
    // A continental away trip a few days before.
    let continental: Vec<Id> = crate::career::continental::competitions(world).iter().map(|c| c.id).collect();
    if career.season.fixtures.iter().any(|x| {
        x.away == club
            && x.result.is_some()
            && continental.contains(&x.competition_id)
            && (1..=3).contains(&x.date.days_until(f.date))
            && !continental.contains(&f.competition_id)
    }) {
        out.push(Tagged::new(Kind::EuropeanHangover, "a continental away trip this week", true));
    }
    // Five or more of the club's own academy in the side.
    let academy: std::collections::BTreeSet<Id> = world.squad(club).filter(|p| p.record.youth_club == Some(club)).map(|p| p.id).collect();
    let ours = sheet.starters.iter().filter(|mp| academy.contains(&mp.id)).count();
    if ours >= t::form::GOLDEN_GENERATION() {
        out.push(Tagged::new(Kind::GoldenGeneration, format!("{ours} academy graduates in the side"), true));
    }
    for (c, k) in &career.pds.mind_games {
        if *c == club {
            out.push(Tagged::new(*k, "words in the press this week", true));
        }
    }
    out
}

/// Rolls that belong to one player and one fixture: form, the occasion,
/// rested legs, an old club, revenge, nerves.
fn match_player(world: &World, career: &Career, f: &Fixture, p: &Player, club: Id, big: Option<&str>, rng: &mut Rng) -> (Vec<Tagged>, bool) {
    let mut out = Vec::new();
    let vis = |v: Vis| visible(world, career, p.id, p.club_id, v);
    let opp = if f.home == club { f.away } else { f.home };
    let s = sens_of(world, p);
    // Day-to-day form from consistency.
    let cons = if p.hidden.consistency == 0 { 60 } else { p.hidden.consistency };
    let swing = (1.0 - f32::from(cons) / 100.0) * t::peak::FORM_SWING();
    let roll = rng.f64() as f32;
    if roll < swing * 0.5 {
        out.push(Tagged::new(Kind::OffDay, "one of those days", vis(Vis::Private)));
    } else if roll < swing {
        out.push(Tagged::new(Kind::OnSong, "one of those days when it all comes off", vis(Vis::Private)));
    }
    // The big occasion: some rise, some shrink.
    if let Some(what) = big {
        let im = if p.hidden.important_matches == 0 { 50 } else { p.hidden.important_matches };
        if im >= 70 {
            out.push(Tagged { power: 0.7 + f32::from(im - 70) / 60.0, ..Tagged::new(Kind::BigGameBuzz, what, vis(Vis::Staff)) });
        } else if im <= 35 {
            out.push(Tagged { power: 0.7 + f32::from(35 - im) / 60.0, ..Tagged::new(Kind::BigGameNerves, what, vis(Vis::Close)) });
        }
    }
    // Rested and fresh (either naturally rested or actively rested by the manager).
    let last = career.pds.minutes.get(&p.id).and_then(|v| v.last().map(|x| x.0));
    let rested = last.is_none_or(|d| d.days_until(f.date) >= t::form::REST_DAYS());
    let manager_rested = career.pds.rested_until.get(&p.id).is_some_and(|u| *u >= f.date);
    if (rested || manager_rested)
        && career.players.get(&p.id).is_none_or(|s| s.condition >= 0.94 && s.injury_days == 0)
        && (manager_rested || career.players.get(&p.id).is_some_and(|s| s.apps > 0))
    {
        let why = if manager_rested { "rested from training this week" } else { "rested for a week" };
        out.push(Tagged::new(Kind::FreshLegs, why, vis(Vis::Staff)));
    }
    // An old club.
    if career.player_history.get(&p.id).is_some_and(|h| h.iter().any(|x| x.club_id == opp)) {
        out.push(Tagged::new(Kind::PointToProve, "facing his old club", vis(Vis::Public)));
    }
    // A grudge: this opponent knocked his club out.
    if career.pds.grudges.iter().any(|g| g.0 == club && g.1 == opp) && rng.chance(f64::from((0.4 * s).min(0.9))) {
        out.push(Tagged::new(Kind::RevengeMatch, "they knocked us out last time", vis(Vis::Close)));
    }
    // A debut: his first senior game.
    let apps = career.players.get(&p.id).map(|x| x.apps).unwrap_or(0);
    let past = career.player_history.get(&p.id).map(|h| h.iter().map(|x| x.apps).sum::<u16>()).unwrap_or(0);
    let debut = apps == 0 && past == 0 && (world.age(&p.person) <= 21 || big.is_some());
    let mut nervous = debut && s >= 0.7;
    // A senior pro takes the youngster aside.
    if (debut || (world.age(&p.person) <= 20 && big.is_some())) && rng.chance(0.35) {
        nervous = false;
        out.push(Tagged::new(Kind::MentorsWord, "a senior pro took him aside", vis(Vis::Staff)));
    }
    (out, nervous)
}

/// Puts every state a player carries into his team sheet: event states,
/// standing states, team states and this fixture's own. AI and human clubs
/// alike (the human only *sees* fewer of them).
pub fn apply_to_sheet(world: &World, career: &Career, fixture: &Fixture, sheet: &mut TeamSheet) {
    if career.pds.off {
        return;
    }
    let club = sheet.club_id;
    let home = fixture.home == club && !fixture.neutral;
    let ctx = Ctx { home, away: fixture.away == club && !fixture.neutral, cup: fixture.knockout || fixture.kind == crate::career::FixtureKind::Cup };
    let cc = club_ctx(world, career, club);
    let mut team: Vec<Tagged> = standing_team(world, career, club);
    team.extend(match_team(world, career, fixture, club, sheet));
    for s in career.pds.teams.get(&club).into_iter().flatten() {
        team.push(Tagged { power: s.power, stacks: s.stacks, known: true, cause: s.cause.clone(), kind: s.kind });
    }
    if club == career.club_id && career.manages(club) {
        sheet.pds.talk_power = super::talk_power(world, career);
    }
    let big = big_occasion(world, career, fixture);
    let picked: Vec<Id> = sheet.starters.iter().map(|p| p.id).collect();
    let pairs = if cc.ours { partnerships(world, career, &picked) } else { Vec::new() };
    let mut rng = Rng::new(career.seed).fork(&format!("pds-match-{}-{club}", fixture.id));
    let squad: std::collections::HashMap<Id, &Player> = world.squad(club).map(|p| (p.id, p)).collect();
    let last_names: Vec<(Id, String)> = squad.values().map(|q| (q.id, q.person.last_name.clone())).collect();
    for mp in sheet.starters.iter_mut().chain(sheet.bench.iter_mut()) {
        let Some(p) = squad.get(&mp.id).copied().or_else(|| world.player(mp.id)) else { continue };
        let mut tags: Vec<Tagged> = Vec::new();
        for s in career.pds.players.get(&p.id).into_iter().flatten() {
            if pds::def(s.kind).scope == pds::Scope::Pair && !s.with.is_some_and(|w| picked.contains(&w)) {
                continue;
            }
            let key = super::events::told_key(p.id, s.kind);
            let known = s.known || career.pds.scouted.contains(&key);
            tags.push(Tagged { kind: s.kind, power: s.power, stacks: s.stacks, known, cause: s.cause.clone() });
        }
        for st in standing_player(world, career, p, &cc) {
            if st.kind == Kind::Feud {
                // A feud only shows when both play.
                let partner_plays = last_names.iter().any(|(id, n)| st.cause.ends_with(n.as_str()) && picked.contains(id));
                if !partner_plays || !picked.contains(&p.id) {
                    continue;
                }
            }
            tags.push(st);
        }
        for (a, b) in &pairs {
            if *a == p.id || *b == p.id {
                let other = if *a == p.id { *b } else { *a };
                let name = squad.get(&other).map(|q| q.person.last_name.clone()).unwrap_or_default();
                tags.push(Tagged::new(Kind::Partnership, format!("with {name}"), visible(world, career, p.id, p.club_id, Vis::Staff)));
            }
        }
        let (mine, nervous) = match_player(world, career, fixture, p, club, big, &mut rng);
        tags.extend(mine);
        tags.extend(team.iter().cloned());
        // A Legend Night needs a stack of lifts (and drops not outweighing
        // them), a big occasion helps, and a little luck.
        let counted = pds::apply::counted(&to_active(&tags), ctx);
        let lifts = counted.iter().filter(|a| pds::def(a.kind).good && pds::def(a.kind).scope != pds::Scope::Team).count()
            + usize::from(counted.iter().any(|a| pds::def(a.kind).good && pds::def(a.kind).scope == pds::Scope::Team));
        let drops = counted.iter().filter(|a| !pds::def(a.kind).good).count();
        let s = sens_of(world, p);
        let needs = t::peak::LEGEND_LIFTS() - usize::from(big.is_some());
        if lifts >= needs + drops && picked.contains(&p.id) {
            let extra = (lifts - needs - drops) as f32;
            let chance = (t::peak::LEGEND_CHANCE() + if big.is_some() { t::peak::LEGEND_BIG() } else { 0.0 }) * s * (1.0 + 0.5 * extra);
            if rng.chance(f64::from(chance.min(0.3))) {
                tags.push(Tagged::new(Kind::LegendNight, "everything clicked", false));
            }
        }
        mp.pds.sensitivity = s;
        mp.pds.debut = nervous;
        let c = &p.hidden.personality;
        mp.pds.hothead = (c.temperament != 0 && c.temperament < 35) || c.impulsiveness > 70;
        if tags.is_empty() {
            continue;
        }
        let eff = pds::effective(&mp.attributes, &to_active(&tags), ctx);
        if eff != mp.attributes {
            mp.pds.base = Some(std::mem::replace(&mut mp.attributes, eff));
        }
        mp.pds.states = tags.into_iter().map(|x| StateTag { kind: x.kind, known: x.known, cause: x.cause }).collect();
    }
}

fn to_active(tags: &[Tagged]) -> Vec<Active> {
    tags.iter().map(|x| Active { kind: x.kind, power: x.power, stacks: x.stacks }).collect()
}

/// Fixture-aware known states for a player on Matchday (excludes Private
/// match surprises like OnSong/OffDay/LegendNight so kick-off still surprises).
pub fn matchday_player(world: &World, career: &Career, f: &Fixture, p: &Player, club: Id, cc: &ClubCtx, team_tags: &[Tagged]) -> (Vec<Tagged>, Ctx) {
    let home = f.home == club && !f.neutral;
    let ctx = Ctx { home, away: f.away == club && !f.neutral, cup: f.knockout || f.kind == crate::career::FixtureKind::Cup };
    let mut tags: Vec<Tagged> = career
        .pds
        .players
        .get(&p.id)
        .into_iter()
        .flatten()
        .map(|s| {
            let key = super::events::told_key(p.id, s.kind);
            Tagged { kind: s.kind, power: s.power, stacks: s.stacks, known: s.known || career.pds.scouted.contains(&key), cause: s.cause.clone() }
        })
        .collect();
    tags.extend(standing_player(world, career, p, cc));
    let big = big_occasion(world, career, f);
    let mut rng = Rng::new(career.seed).fork(&format!("pds-preview-{}-{club}-{}", f.id, p.id));
    let (mine, _) = match_player(world, career, f, p, club, big, &mut rng);
    tags.extend(mine.into_iter().filter(|t| pds::def(t.kind).vis != Vis::Private));
    tags.extend(team_tags.iter().cloned());
    // Filter out states whose Home/Away/Cup condition doesn't apply to this fixture.
    tags.retain(|t| {
        t.known
            && match pds::def(t.kind).when {
                pds::When::Always => true,
                pds::When::Home => ctx.home,
                pds::When::Away => ctx.away,
                pds::When::Cup => ctx.cup,
            }
    });
    (tags, ctx)
}

/// Known team states for a specific fixture on Matchday.
pub fn matchday_team(world: &World, career: &Career, f: &Fixture, club: Id) -> Vec<Tagged> {
    let home = f.home == club && !f.neutral;
    let ctx = Ctx { home, away: f.away == club && !f.neutral, cup: f.knockout || f.kind == crate::career::FixtureKind::Cup };
    let dummy = TeamSheet::default();
    let mut out = standing_team(world, career, club);
    out.extend(match_team(world, career, f, club, &dummy));
    for s in career.pds.teams.get(&club).into_iter().flatten() {
        out.push(Tagged { kind: s.kind, power: s.power, stacks: s.stacks, known: true, cause: s.cause.clone() });
    }
    out.retain(|t| {
        t.known
            && match pds::def(t.kind).when {
                pds::When::Always => true,
                pds::When::Home => ctx.home,
                pds::When::Away => ctx.away,
                pds::When::Cup => ctx.cup,
            }
    });
    out
}

/// Every state a player has now that a view should show, with whether the
/// human player knows it: event states, standing states and his team's.
pub fn current(world: &World, career: &Career, p: &Player) -> Vec<Tagged> {
    let mut out: Vec<Tagged> = career
        .pds
        .players
        .get(&p.id)
        .into_iter()
        .flatten()
        .map(|s| {
            let key = super::events::told_key(p.id, s.kind);
            Tagged { kind: s.kind, power: s.power, stacks: s.stacks, known: s.known || career.pds.scouted.contains(&key), cause: s.cause.clone() }
        })
        .collect();
    if let Some(club) = p.club_id {
        let cc = club_ctx(world, career, club);
        out.extend(standing_player(world, career, p, &cc));
        out.extend(standing_team(world, career, club));
        for s in career.pds.teams.get(&club).into_iter().flatten() {
            out.push(Tagged { kind: s.kind, power: s.power, stacks: s.stacks, known: true, cause: s.cause.clone() });
        }
    }
    out
}
