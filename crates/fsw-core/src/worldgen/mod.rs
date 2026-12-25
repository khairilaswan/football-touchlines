//! Seeded world generation.
//!
//! `generate(pack, seed)` always returns the same world for the same pack,
//! seed and [`GENERATOR_VERSION`]. Each area draws from its own forked random
//! stream, so changes in one area do not reshuffle the others.

pub(crate) mod clubs;
pub(crate) mod others;
mod people;
pub(crate) mod players;

pub use players::{ability_for, backfill_reserves, market_value, market_value_for, market_value_on, market_value_with_rep, wage_for};

use std::collections::HashSet;

use crate::date::Date;
use crate::model::*;
use crate::names::NameFilter;
use crate::pack::Pack;
use crate::rng::Rng;

/// Bump when the generator changes in a way that alters worlds for a seed.
pub const GENERATOR_VERSION: u32 = 8;

/// Number of league tiers the generator understands (4 playable + feeder).
pub const MAX_TIER: usize = 5;

pub fn tier_index(tier: u8) -> usize {
    (usize::from(tier).clamp(1, MAX_TIER)) - 1
}

pub(crate) struct Gen<'a> {
    /// The world's pack, with the nations abroad.
    pub home: &'a Pack,
    /// The nation being generated now (names, towns, naming).
    pub pack: &'a Pack,
    pub root: Rng,
    pub start: Date,
    pub used_club_names: HashSet<String>,
    pub used_stadium_names: HashSet<String>,
    pub used_codes: HashSet<String>,
    /// Real club, ground and player names the generator must not produce.
    pub filter: NameFilter,
}

impl<'a> Gen<'a> {
    fn new(home: &'a Pack, root: Rng, start: Date) -> Self {
        Gen {
            home,
            pack: home,
            root,
            start,
            used_club_names: HashSet::new(),
            used_stadium_names: HashSet::new(),
            used_codes: HashSet::new(),
            filter: home.name_filter(),
        }
    }

    /// Draw names and places from a nation's pack ("" is the home nation).
    pub fn use_nation(&mut self, code: &str) {
        let pack = self.home.for_nation(code);
        if !std::ptr::eq(pack, self.pack) {
            self.pack = pack;
            self.filter = self.home.name_filter_for(&pack.info.nation_code);
        }
    }

    /// A random stream for one area of one nation. The home nation keeps
    /// the plain labels, so its streams match a home-only world.
    pub fn nation_rng(&self, label: &str) -> Rng {
        if std::ptr::eq(self.pack, self.home) {
            self.root.fork(label)
        } else {
            self.root.fork(&format!("{label}-{}", self.pack.info.key))
        }
    }
}

pub fn generate(pack: &Pack, seed: u64) -> World {
    let start = Date::parse(&pack.info.start_date).expect("pack start_date is YYYY-MM-DD");
    let mut g = Gen::new(pack, Rng::new(seed), start);

    let mut nations: Vec<Nation> = Vec::new();
    for np in pack.nations() {
        for n in &np.names.nations {
            if !nations.iter().any(|x| x.code == n.code) {
                nations.push(Nation { code: n.code.clone(), name: n.name.clone(), id: 0, record: Default::default() });
            }
        }
    }

    let mut competitions: Vec<Competition> = Vec::new();
    for np in pack.nations() {
        for c in &np.competitions {
            competitions.push(Competition {
                id: competitions.len() as Id + 1,
                key: c.key.clone(),
                nation: np.info.nation_code.clone(),
                name: c.name.clone(),
                short_name: c.short_name.clone(),
                kind: c.kind,
                tier: c.tier,
                size: c.size,
                auto_promotion: c.auto_promotion,
                playoff_places: c.playoff_places,
                relegation: c.relegation,
                playable: c.playable,
                eligible_tiers: c.eligible_tiers.clone(),
                format: c.format.clone(),
                cup_style: c.cup_style,
                club_ids: Vec::new(),
                places: Default::default(),
                level: 0,
                cup_winner_enters: false,
                round_robins: c.round_robins.unwrap_or(0),
                strength: c.strength,
                record: Default::default(),
            });
        }
    }
    // Continental competitions, when the world has nations abroad.
    if let Some(def) = pack.continental.as_ref().filter(|_| !pack.abroad.is_empty()) {
        let blank = |id: usize, key: &str, name: &str, short: &str, format: &str, style: CupStyle| Competition {
            id: id as Id + 1,
            key: key.to_string(),
            nation: CONTINENTAL.to_string(),
            name: name.to_string(),
            short_name: short.to_string(),
            kind: CompetitionKind::Cup,
            tier: None,
            size: None,
            auto_promotion: 0,
            playoff_places: None,
            relegation: 0,
            playable: false,
            eligible_tiers: Vec::new(),
            format: format.to_string(),
            cup_style: Some(style),
            club_ids: Vec::new(),
            places: Default::default(),
            level: 0,
            cup_winner_enters: false,
            round_robins: 0,
            strength: 0,
            record: Default::default(),
        };
        let mut cups = def.competitions.clone();
        cups.sort_by_key(|c| c.level);
        for c in &cups {
            let mut comp = blank(competitions.len(), &c.key, &c.name, &c.short_name, &c.format, CupStyle::Continental);
            comp.size = Some(crate::career::euro::LEAGUE_SIZE as u8);
            comp.level = c.level;
            competitions.push(comp);
        }
        if let Some(sc) = &def.super_cup {
            let comp = blank(competitions.len(), &sc.key, &sc.name, &sc.short_name, &sc.format, CupStyle::ContinentalSuper);
            competitions.push(comp);
        }
    }

    let mut world = World {
        meta: WorldMeta {
            seed,
            generator_version: GENERATOR_VERSION,
            pack: pack.info.key.clone(),
            country: pack.info.country.clone(),
            start_date: start,
            edited: false,
            current_date: None,
            national_stadiums: pack.nations().map(|np| (np.info.nation_code.clone(), np.naming.stadium_names.national_stadium.clone())).collect(),
            provenance: Default::default(),
            name_pools: Default::default(),
        },
        nations,
        competitions: Vec::new(),
        clubs: Vec::new(),
        stadiums: Vec::new(),
        players: Vec::new(),
        staff: Vec::new(),
        owners: Vec::new(),
        referees: Vec::new(),
        agencies: Vec::new(),
        agents: Vec::new(),
        media_outlets: Vec::new(),
        journalists: Vec::new(),
        cities: Vec::new(),
        regions: Vec::new(),
        associations: Vec::new(),
        player_history: Default::default(),
        staff_history: Default::default(),
        transfer_history: Vec::new(),
        competition_history: Default::default(),
        club_records: Default::default(),
        past_awards: Vec::new(),
        future_transfers: Vec::new(),
        active_clauses: Default::default(),
        starting_injuries: Vec::new(),
        starting_bans: Vec::new(),
        starting_sanctions: Vec::new(),
        youth_competitions: Vec::new(),
    };

    for np in pack.nations() {
        g.use_nation(&np.info.nation_code);
        clubs::generate_clubs(&mut g, &mut world, &mut competitions);
    }
    g.use_nation("");
    // Leagues weaker than England's earn television and prize money to
    // match (the career's tables are English-sized), written in as the
    // league's own figures so the editor shows and can change them.
    for c in competitions.iter_mut().filter(|c| c.kind == CompetitionKind::League && c.strength != 0) {
        let t = tier_index(c.tier.unwrap_or(5));
        let k = clubs::strength_scale(c.strength, 1.12);
        c.record.money.tv_weekly.get_or_insert((crate::career::TV_WEEKLY()[t] as f64 * k / 100.0).round() as i64 * 100);
        c.record.money.prize_pot.get_or_insert((crate::career::PRIZE_POT()[t] as f64 * k / 1000.0).round() as i64 * 1000);
    }
    world.competitions = competitions;
    players::generate_players(&mut g, &mut world);
    others::generate_staff(&mut g, &mut world);
    // Wages in each nation's football money (before budgets are set from them).
    crate::career::economy::localise_new_contracts(&mut world, 0, 0);
    clubs::set_finances(&mut g, &mut world);
    others::generate_officials_and_media(&mut g, &mut world);
    others::assign_agents(&mut g, &mut world);
    clubs::assign_rivals(&mut g, &mut world);
    crate::attrs::fill_world(&mut world);
    crate::database::places_from_pack(&mut world, pack);
    crate::database::enrich_generated(&mut world, pack);
    crate::database::nation_facts_from_pack(&mut world, pack);
    crate::database::fill_world(&mut world);
    world
}

/// Makes new people during a career: youth intakes and squad top-ups.
pub struct PlayerFactory<'a> {
    /// One generator per nation, home first.
    gens: Vec<Gen<'a>>,
}

impl<'a> PlayerFactory<'a> {
    /// `today` anchors birth dates and contract lengths.
    pub fn new(pack: &'a Pack, today: Date) -> Self {
        let gens = pack
            .nations()
            .map(|np| {
                let mut g = Gen::new(pack, Rng::new(0), today);
                g.use_nation(&np.info.nation_code);
                g
            })
            .collect();
        PlayerFactory { gens }
    }

    /// A new player of about `target` ability, named like the home nation;
    /// `club_id` gets a contract.
    #[allow(clippy::too_many_arguments)]
    pub fn player(&self, rng: &mut Rng, id: Id, tier: u8, position: Position, target: f64, age: u32, club_id: Option<Id>, youth: bool) -> Player {
        self.player_in("", rng, id, tier, position, target, age, club_id, youth)
    }

    /// As [`PlayerFactory::player`], drawn from a nation's name pools.
    #[allow(clippy::too_many_arguments)]
    pub fn player_in(
        &self,
        nation: &str,
        rng: &mut Rng,
        id: Id,
        tier: u8,
        position: Position,
        target: f64,
        age: u32,
        club_id: Option<Id>,
        youth: bool,
    ) -> Player {
        let g = self.gens.iter().find(|g| g.pack.info.nation_code == nation).unwrap_or(&self.gens[0]);
        players::make_player(
            g,
            rng,
            id,
            players::PlayerSpec {
                tier: tier_index(tier),
                position,
                target,
                age,
                club_id,
                squad: if youth { SquadRole::Youth } else { SquadRole::Senior },
                number: None,
            },
        )
    }

    /// Typical senior ability for a tier.
    pub fn tier_ability(tier: u8) -> f64 {
        players::TIER_ABILITY()[tier_index(tier)]
    }
}

/// A new person with a look, aged `age` on `today`, for people a career
/// creates outside the world database (the commercial department).
pub fn person_with_look(pack: &Pack, today: Date, rng: &mut Rng, age: u32) -> (crate::model::Person, crate::model::Appearance) {
    let g = Gen {
        home: pack,
        pack,
        root: Rng::new(0),
        start: today,
        used_club_names: HashSet::new(),
        used_stadium_names: HashSet::new(),
        used_codes: HashSet::new(),
        filter: pack.name_filter(),
    };
    let drawn = g.draw_person(rng, &people::PersonSpec { foreign_mult: 0.6, age });
    let look = g.appearance(rng, &drawn.culture, age, 177.0);
    (drawn.person, look)
}

pub use others::StaffTopUp;

/// Fills empty staff jobs with new random people (core jobs by tier,
/// specialists by stature) at every club but `skip`, and stocks the
/// unattached staff pool. For loaded games that are missing staff; a world
/// fresh from this generator gets nothing. New people get their full
/// attributes and records.
pub fn top_up_staff(pack: &Pack, world: &mut World, seed: u64, skip: Option<Id>) -> StaffTopUp {
    top_up_staff_with_vacancies(pack, world, seed, skip, &[])
}

/// Like [`top_up_staff`], while keeping manager vacancies open for clubs
/// currently listed in the Job Centre.
pub(crate) fn top_up_staff_with_vacancies(pack: &Pack, world: &mut World, seed: u64, skip: Option<Id>, vacant_managers: &[Id]) -> StaffTopUp {
    let mut g = Gen::new(pack, Rng::new(seed), world.today());
    let (players_from, staff_from) = crate::tidy::next_ids(world);
    let out = others::top_up_staff(&mut g, world, seed, skip, vacant_managers);
    crate::tidy::localise_new_people(world, players_from, staff_from);
    crate::career::economy::localise_new_contracts(world, players_from, staff_from);
    if out.hired + out.free_agents > 0 {
        crate::attrs::fill_world(world);
        crate::database::fill_world(world);
    }
    out
}

/// Fills one club's empty staff jobs with new random people (a new manager
/// only if `manager`). Returns how many joined.
pub fn top_up_club(pack: &Pack, world: &mut World, seed: u64, club_id: Id, manager: bool) -> usize {
    let mut g = Gen::new(pack, Rng::new(seed), world.today());
    let (players_from, staff_from) = crate::tidy::next_ids(world);
    let n = others::top_up_club(&mut g, world, seed, club_id, manager);
    crate::tidy::localise_new_people(world, players_from, staff_from);
    crate::career::economy::localise_new_contracts(world, players_from, staff_from);
    if n > 0 {
        crate::attrs::fill_world(world);
        crate::database::fill_world(world);
    }
    n
}

/// Fills the empty seats on a club's board (vice-chairman, chief executive,
/// finance and commercial directors, outside directors) with new random
/// people. The owner chairs the board. Returns who joined.
pub fn top_up_board(pack: &Pack, world: &mut World, seed: u64, club_id: Id) -> Vec<Id> {
    let mut g = Gen::new(pack, Rng::new(seed), world.today());
    let (players_from, staff_from) = crate::tidy::next_ids(world);
    let added = others::top_up_board(&mut g, world, seed, club_id);
    crate::tidy::localise_new_people(world, players_from, staff_from);
    crate::career::economy::localise_new_contracts(world, players_from, staff_from);
    if !added.is_empty() {
        crate::attrs::fill_world(world);
        crate::database::fill_world(world);
    }
    added
}

pub use others::board_plan;

/// The backroom a club of its size and stature keeps: the core jobs for its
/// tier plus the specialist jobs drawn for it when the world was made.
pub fn staff_plan(world: &World, club_id: Id) -> Vec<(crate::model::StaffRole, usize)> {
    let Some(c) = world.club(club_id) else { return Vec::new() };
    let t = tier_index(c.tier);
    let mut rng = Rng::new(world.meta.seed).fork("staff").fork(&format!("specialists-{club_id}"));
    let mut plan = others::staff_counts(t);
    plan.extend(others::specialist_counts(&mut rng, c.reputation, t < 4));
    plan
}

/// Generators behind the database editor's buttons.
pub mod editing {
    use super::*;

    fn gen<'p>(pack: &'p Pack, world: &World, club_or_comp_nation: &str, seed: u64) -> Gen<'p> {
        let mut g = Gen::new(pack, Rng::new(seed), world.today());
        g.use_nation(club_or_comp_nation);
        g
    }

    /// Replaces a club's players with a new squad. Returns the removed ids.
    pub fn regenerate_squad(pack: &Pack, world: &mut World, club_id: Id, seed: u64) -> Vec<Id> {
        let nation = world.club_nation(club_id).to_string();
        let removed: Vec<Id> = world
            .players
            .iter()
            .filter(|p| p.club_id == Some(club_id) || p.loan.as_ref().map(|l| l.parent_id == club_id).unwrap_or(false))
            .map(|p| p.id)
            .collect();
        world.players.retain(|p| !removed.contains(&p.id));
        let g = gen(pack, world, &nation, seed);
        let mut rng = Rng::new(seed).fork(&format!("squad-{club_id}"));
        players::club_squad(&g, world, &mut rng, club_id);
        removed
    }

    /// Adds a generated club (with stadium, owner, squad, staff and money) to a league.
    pub fn add_club(pack: &Pack, world: &mut World, competition_id: Id, seed: u64) -> Option<Id> {
        let comp = world.competition(competition_id)?;
        let tier = comp.tier.unwrap_or(5);
        let nation = comp.nation.clone();
        let mut g = gen(pack, world, &nation, seed);
        let mut rng = Rng::new(seed).fork(&format!("new-club-{competition_id}-{}", world.clubs.len()));
        let id = clubs::new_club(&mut g, world, &mut rng, tier, competition_id)?;
        players::club_squad(&g, world, &mut rng, id);
        others::club_staff(&g, world, &mut rng, id);
        clubs::set_club_finances(world, id, &mut rng);
        if let Some(c) = world.competitions.iter_mut().find(|c| c.id == competition_id) {
            c.club_ids.push(id);
        }
        Some(id)
    }
}

/// Round to two significant figures, which reads naturally for money.
pub(crate) fn round_money(v: f64) -> i64 {
    if v <= 0.0 {
        return 0;
    }
    let magnitude = 10f64.powi(v.log10().floor() as i32 - 1);
    ((v / magnitude).round() * magnitude) as i64
}

pub(crate) fn clamp_u8(v: f64, lo: u8, hi: u8) -> u8 {
    v.round().clamp(f64::from(lo), f64::from(hi)) as u8
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn money_rounds_to_two_figures() {
        assert_eq!(round_money(1_234_567.0), 1_200_000);
        assert_eq!(round_money(987.0), 990);
        assert_eq!(round_money(0.0), 0);
    }
}

/// A new member of staff with no club, named like `nation`'s pack (the
/// home pack for a nation without one), at the level of a `tier` club.
pub fn free_staff(pack: &Pack, today: Date, rng: &mut Rng, id: Id, role: crate::model::StaffRole, tier: u8, nation: &str) -> crate::model::Staff {
    let mut g = Gen::new(pack, Rng::new(0), today);
    g.use_nation(nation);
    others::make_staff(&g, rng, id, role, tier_index(tier), None)
}
