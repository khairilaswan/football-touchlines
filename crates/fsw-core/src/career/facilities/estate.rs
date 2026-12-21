//! The career owns each estate. The client sends a proposed layout, never a
//! debit, completion date, facility level or additional copy of a facility.
use super::*;
use std::collections::BTreeSet;

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, PartialOrd, Ord)]
#[serde(rename_all = "snake_case")]
pub enum Land {
    West,
    East,
    Training,
    Academy,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum Site {
    Home,
    Training,
    Academy,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
pub struct Pose {
    pub site: Site,
    pub x: i16,
    pub z: i16,
    pub turn: u8,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, PartialOrd, Ord)]
#[serde(rename_all = "snake_case")]
pub enum Feature {
    Road,
    Path,
    Power,
    Drain,
    Lights,
    Trees,
    Hedge,
    Parking,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
pub struct Item {
    pub feature: Feature,
    pub pose: Pose,
    pub length: u8,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct Layout {
    pub land: BTreeSet<Land>,
    pub placements: BTreeMap<Kind, Pose>,
    pub items: Vec<Item>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Request {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub stadium: Option<stands::ChangeSet>,
    pub id: u32,
    pub layout: Layout,
    pub cost: i64,
    pub proposed: Date,
    pub meeting: Option<u32>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Works {
    pub layout: Layout,
    pub cost: i64,
    pub started: Date,
    pub done: Date,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Estate {
    pub layout: Layout,
    pub revision: u32,
    pub works: Option<Works>,
}

#[derive(Debug, Clone, Copy, Serialize)]
pub struct Rect {
    x: i16,
    z: i16,
    width: i16,
    depth: i16,
}
impl Rect {
    fn new(x: i16, z: i16, width: i16, depth: i16) -> Self {
        Self { x, z, width, depth }
    }
    fn placed(p: Pose, w: i16, d: i16) -> Self {
        if p.turn % 2 == 0 {
            Self::new(p.x, p.z, w, d)
        } else {
            Self::new(p.x, p.z, d, w)
        }
    }
    fn overlaps(self, r: Self) -> bool {
        (i32::from(self.x) - i32::from(r.x)).abs() * 2 < i32::from(self.width + r.width)
            && (i32::from(self.z) - i32::from(r.z)).abs() * 2 < i32::from(self.depth + r.depth)
    }
    fn contains(self, r: Self) -> bool {
        (i32::from(self.x) - i32::from(r.x)).abs() * 2 + i32::from(r.width) <= i32::from(self.width)
            && (i32::from(self.z) - i32::from(r.z)).abs() * 2 + i32::from(r.depth) <= i32::from(self.depth)
    }
}

#[derive(Debug, Clone, Serialize)]
pub struct Rules {
    home: Rect,
    annex: BTreeMap<Land, Rect>,
    reserved: Vec<Rect>,
    lots: BTreeMap<Kind, Rect>,
    prices: BTreeMap<Land, i64>,
    // Width in metres and charge per metre.
    features: BTreeMap<Feature, (i16, i64)>,
    moves: BTreeMap<Kind, i64>,
    removal: i64,
    limit: usize,
}

#[derive(Debug, Clone, Serialize)]
pub struct View {
    pub bowl: Option<crate::model::BowlView>,
    pub available: u32,
    pub limit: u32,
    pub unit: i64,
    pub matchday: bool,
    pub history: Vec<Snapshot>,
    pub club_id: Id,
    pub today: Date,
    pub state: Estate,
    pub rules: Rules,
    pub request: Option<Request>,
}

// Preserve the E1 plot generator for every unedited or pre-Masterplan club.
fn rules(world: &World, career: &Career) -> Rules {
    rules_for(world, career, career.club_id)
}
fn rules_for(world: &World, career: &Career, club: Id) -> Rules {
    let seed = format!("estate-v1/{club}").bytes().fold(2166136261u32, |h, c| (h ^ u32::from(c)).wrapping_mul(16777619));
    let side = if seed & 1 != 0 { 1 } else { -1 };
    let front = if seed & 2 != 0 { 1 } else { -1 };
    let wing = if seed & 4 != 0 { 1 } else { -1 };
    let lots: BTreeMap<_, _> = [
        (Kind::LockerRoom, -103, 84, 42, 24),
        (Kind::Office, -103 + front * 61, 84, 46, 30),
        (Kind::ClubShop, -103 - front * 61, 84, 42, 25),
        (Kind::TrainingGround, 76, -51, 119, 83),
        (Kind::TrainingEquipment, 164, -51, 46, 55),
        (Kind::Gym, 76 - 32 * wing, 23, 50, 34),
        (Kind::MedicalCentre, 76 + 32 * wing, 23, 50, 34),
        (Kind::Canteen, 167, 23, 44, 28),
        (Kind::GuestHouse, 159, 83, 57, 32),
        (Kind::TeamBus, 91, 83, 30, 17),
    ]
    .into_iter()
    .map(|(k, x, z, w, d)| (k, Rect::new(x * side, z, w, d)))
    .collect();
    let u = unit(world, club);
    let moves = lots
        .keys()
        .map(|&k| {
            let lvl = facility_of(career, club, k).map_or(0, |f| f.level);
            let cost = if lvl == 0 {
                u / 100
            } else if matches!(k, Kind::TrainingEquipment | Kind::TeamBus) {
                u / 20
            } else {
                build_cost(world, club, k, lvl) / 4
            };
            (k, cost.max(1))
        })
        .collect();
    use Feature::*;
    use Land::*;
    Rules {
        home: Rect::new(0, 0, 396, 202),
        annex: BTreeMap::from([
            (West, Rect::new(-260, 0, 80, 200)),
            (East, Rect::new(260, 0, 80, 200)),
            (Training, Rect::new(0, 0, 344, 200)),
            (Academy, Rect::new(0, 0, 260, 180)),
        ]),
        reserved: vec![
            Rect::new(-103 * side, -18, 190, 164),
            Rect::new(0, 0, 14, 204),
            Rect::new(39 * side, 83, 52, 40),
            Rect::new(103 * side, 53, 196, 12),
            Rect::new(116 * side, 81, 10, 54),
        ],
        lots,
        moves,
        prices: BTreeMap::from([(West, u * 2), (East, u * 3), (Training, u * 9), (Academy, u * 6)]),
        features: BTreeMap::from([
            (Road, (8, u / 250)),
            (Path, (3, u / 800)),
            (Power, (1, u / 500)),
            (Drain, (1, u / 400)),
            (Lights, (2, u / 200)),
            (Trees, (6, u / 600)),
            (Hedge, (2, u / 1000)),
            (Parking, (12, u / 180)),
        ]),
        removal: (u / 200).max(1),
        limit: 128,
    }
}

pub(super) fn current(w: &World, c: &Career) -> Estate {
    state(w, c, c.club_id, &rules(w, c))
}
fn state(w: &World, career: &Career, club: Id, r: &Rules) -> Estate {
    use crate::model::EstateLayout as Preset;
    if let Some(e) = career.facilities.estates.get(&club) {
        return e.clone();
    }
    let mut state = Estate {
        layout: Layout {
            land: BTreeSet::new(),
            items: Vec::new(),
            placements: r.lots.iter().map(|(&k, rect)| (k, Pose { site: Site::Home, x: rect.x, z: rect.z, turn: 0 })).collect(),
        },
        revision: 0,
        works: None,
    };
    let preset = w.club(club).map(|c| c.record.estate_layout).unwrap_or_default();
    if matches!(preset, Preset::Training | Preset::Campus) {
        add_site(&mut state.layout, Land::Training)
    }
    if matches!(preset, Preset::Academy | Preset::Campus) {
        add_site(&mut state.layout, Land::Academy)
    }
    state
}
fn add_site(l: &mut Layout, land: Land) {
    l.land.insert(land);
    let (site, placements) = if land == Land::Training {
        (Site::Training, [(Kind::TrainingGround, -65, 0), (Kind::TrainingEquipment, 45, -30), (Kind::Gym, 45, 35)])
    } else {
        (Site::Academy, [(Kind::GuestHouse, -55, 0), (Kind::Canteen, 45, -30), (Kind::MedicalCentre, 45, 35)])
    };
    for (k, x, z) in placements {
        l.placements.insert(k, Pose { site, x, z, turn: 0 });
    }
    for (feature, x) in [(Feature::Road, 0), (Feature::Trees, 12)] {
        if land == Land::Training || x == 0 {
            l.items.push(Item { feature, pose: Pose { site, x, z: 0, turn: 1 }, length: 100 });
        }
    }
}
pub(super) fn view(world: &World, c: &Career) -> View {
    let rules = rules(world, c);
    let s = stands::stadium(world, c.club_id);
    View {
        bowl: s.map(|s| s.bowl_view()),
        available: s.map_or(0, |s| s.available()),
        limit: s.map_or(0, |s| s.limit()),
        unit: unit(world, c.club_id),
        history: c.facilities.estate_history.get(&c.club_id).cloned().unwrap_or_default(),
        matchday: c.season.fixtures.iter().any(|f| f.home == c.club_id && f.date == c.date && !f.neutral),
        club_id: c.club_id,
        today: c.date,
        state: state(world, c, c.club_id, &rules),
        rules,
        request: c.facilities.estate_request.clone(),
    }
}

fn fits(r: &Rules, l: &Layout, p: Pose, rect: Rect) -> bool {
    p.turn < 4
        && ((p.site == Site::Home && r.home.contains(rect) && !r.reserved.iter().any(|a| a.overlaps(rect)))
            || l.land.iter().any(|k| {
                matches!((k, p.site), (Land::West | Land::East, Site::Home) | (Land::Training, Site::Training) | (Land::Academy, Site::Academy))
                    && r.annex[k].contains(rect)
            }))
}
fn compatible(a: Feature, b: Feature) -> bool {
    use Feature::*;
    // Buried utilities can cross landscaping and each other. Roads and
    // footpaths can intersect at grade. Neither can go through buildings.
    matches!(a, Power | Drain) || matches!(b, Power | Drain) || matches!((a, b), (Road | Path, Road | Path))
}

fn quote(c: &Career, r: &Rules, old: &Layout, l: &Layout) -> Result<(i64, i64), String> {
    if !old.land.is_subset(&l.land) || l.placements.len() != r.lots.len() || l.items.len() > r.limit {
        return Err("Retain all land and facility plots and stay within the improvement limit.".into());
    }
    let mut cost: i64 = l.land.difference(&old.land).map(|k| r.prices[k]).sum();
    let mut days = if cost > 0 { 14 } else { 0 };
    let mut lots = Vec::new();
    for (&k, a) in &r.lots {
        let p = *l.placements.get(&k).ok_or("A facility is missing.")?;
        let rect = Rect::placed(p, a.width, a.depth);
        if !fits(r, l, p, rect) || lots.iter().any(|&(site, b)| p.site == site && rect.overlaps(b)) {
            return Err(format!("{} needs a clear plot on owned land.", k.name()));
        }
        lots.push((p.site, rect));
        if p != old.placements[&k] {
            if c.facilities.projects.iter().any(|w| w.kind == k) || c.facilities.proposals.iter().any(|w| w.kind == k) {
                return Err(format!("{} already has work or a proposal.", k.name()));
            }
            cost += r.moves[&k];
            days = days.max(if k.building() && level(c, k) > 0 { 28 } else { 3 });
        }
    }
    let mut items = Vec::new();
    for (i, item) in l.items.iter().enumerate() {
        let p = item.pose;
        let (width, rate) = r.features[&item.feature];
        let rect = Rect::placed(p, item.length.into(), width);
        if !(5..=100).contains(&item.length)
            || item.length % 5 != 0
            || p.turn > 1
            || !fits(r, l, p, rect)
            || lots.iter().any(|&(site, b)| p.site == site && rect.overlaps(b))
            || l.items[..i].contains(item)
            || items.iter().any(|&(site, b, f)| site == p.site && !compatible(item.feature, f) && rect.overlaps(b))
        {
            return Err("Check the position, length and clearance of estate improvements.".into());
        }
        items.push((p.site, rect, item.feature));
        if !old.items.contains(item) {
            cost += rate * i64::from(item.length);
            days = days.max(2 + i64::from(item.length) / 5);
        }
    }
    cost += r.removal * old.items.iter().filter(|a| !l.items.contains(a)).count() as i64;
    if cost <= 0 {
        return Err("No changes to commission.".into());
    }
    Ok((cost, days.max(2)))
}

pub(super) fn moving(c: &Career, k: Kind) -> bool {
    moving_for(c, c.club_id, k)
}
pub(super) fn moving_for(c: &Career, club: Id, k: Kind) -> bool {
    c.facilities.estates.get(&club).is_some_and(|e| e.works.as_ref().is_some_and(|w| w.layout.placements.get(&k) != e.layout.placements.get(&k)))
}

fn commission(world: &mut World, c: &mut Career, layout: Layout, expected: i64) -> Result<String, String> {
    let id = c.club_id;
    if active_user_club(c) != Some(id) || world.club(id).is_none() {
        return Err("Join a club to commission a plan.".into());
    }
    if crate::career::extra::clubhouse::takeover_freeze(c).is_some() {
        return Err("Estate work is paused during takeover talks.".into());
    }
    let r = rules(world, c);
    let mut current = state(world, c, c.club_id, &r);
    if current.works.is_some() {
        return Err("The current Masterplan is still being built.".into());
    }
    let (cost, days) = quote(c, &r, &current.layout, &layout)?;
    if expected != cost {
        return Err("The quote changed. Review the layout again.".into());
    }
    if world.club(id).unwrap().finances.balance < cost {
        return Err("The club does not have enough cash for this plan.".into());
    }
    let started = c.date;
    let done = started.add_days(days);
    current.works = Some(Works { layout, cost, started, done });
    current.revision += 1;
    pay(world, c, cost);
    c.facilities.estates.insert(id, current);
    let message = format!("Masterplan commissioned for {}. Handover {}.", money(cost), talk::day_text(done));
    note(c, message.clone());
    Ok(message)
}

pub(super) fn submit(world: &mut World, c: &mut Career, club: Id, revision: u32, layout: Layout, expected: i64) -> Result<String, String> {
    if active_user_club(c) != Some(club) || world.club(club).is_none() {
        return Err("This plan belongs to a different club or role.".into());
    }
    if c.facilities.estate_request.is_some() {
        return Err("A Masterplan is already with the board.".into());
    }
    let r = rules(world, c);
    let current = state(world, c, c.club_id, &r);
    if current.works.is_some() || current.revision != revision {
        return Err("Refresh the estate before planning new work.".into());
    }
    if c.seat.owner {
        return commission(world, c, layout, expected);
    }
    if crate::career::extra::clubhouse::takeover_freeze(c).is_some() {
        return Err("Estate proposals are paused during takeover talks.".into());
    }
    let (cost, _) = quote(c, &r, &current.layout, &layout)?;
    if expected != cost {
        return Err("The quote changed. Review the layout again.".into());
    }
    c.facilities.next_id += 1;
    c.facilities.estate_request = Some(Request { stadium: None, id: c.facilities.next_id, layout, cost, proposed: c.date, meeting: None });
    let when = attach_meeting(world, c).unwrap_or_else(|| "book a meeting in Board requests".into());
    let message = format!("Masterplan submitted for {} ({when}).", money(cost));
    note(c, message.clone());
    Ok(message)
}

pub(super) fn decide(world: &mut World, c: &mut Career, weight: f32) -> Option<String> {
    let p = c.facilities.estate_request.take()?;
    let confidence = c.clubs.get(&c.club_id).map_or(50., |s| s.board_confidence);
    let reason = if confidence < (if weight < 1. { 50. } else { 40. }) {
        "The board wants better results before expanding.".to_string()
    } else if world.club(c.club_id).is_none_or(|club| club.finances.balance < p.cost * 2) {
        "The board wants more cash in reserve.".to_string()
    } else {
        let result = match p.stadium {
            Some(plan) => stands::commission(world, c, plan, p.cost),
            None => commission(world, c, p.layout, p.cost),
        };
        match result {
            Ok(msg) => return Some(format!("Masterplan approved. {msg}")),
            Err(e) => e,
        }
    };
    let text = format!("Masterplan declined. {reason}");
    note(c, text.clone());
    Some(text)
}

pub(super) fn daily(c: &mut Career) {
    let mut notify = false;
    for (&id, e) in &mut c.facilities.estates {
        if e.works.as_ref().is_some_and(|w| w.done <= c.date) {
            e.layout = e.works.take().unwrap().layout;
            e.revision += 1;
            notify |= id == c.club_id;
        }
    }
    if notify {
        note(c, "Masterplan complete. The new layout is in use.".into());
        c.message("Club estate", "Estate work complete", "The new site layout is ready to explore.".to_string());
    }
}

// Yearly snapshots contain the geometry inputs, never a copy of the world
// or its save history. Only record seasons the player actually witnessed.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Snapshot {
    pub year: i32,
    pub date: Date,
    pub state: Estate,
    pub items: Vec<Facility>,
    pub projects: Vec<Project>,
    pub statues: Vec<Statue>,
    pub bowl: crate::model::BowlView,
    pub capacity: u32,
    pub stadium: String,
    pub surface: Surface,
    pub length: u8,
    pub width: u8,
    pub training: String,
    pub works: Option<Box<crate::model::StandWorks>>,
}
pub(super) fn snapshot(w: &World, c: &mut Career) {
    let club = c.club_id;
    if active_user_club(c) != Some(club)
        || c.facilities.club_id != club
        || c.facilities.items.is_empty()
        || c.facilities.estate_history.get(&club).and_then(|v| v.last()).is_some_and(|s| s.year >= c.season.year)
    {
        return;
    }
    let Some(s) = stands::stadium(w, club) else { return };
    let frame = Snapshot {
        year: c.season.year,
        date: c.date,
        state: current(w, c),
        items: c.facilities.items.values().cloned().collect(),
        projects: c.facilities.projects.clone(),
        statues: c.facilities.statues.clone(),
        bowl: s.bowl_view(),
        capacity: s.capacity,
        stadium: s.name.clone(),
        surface: s.surface,
        length: s.pitch_length_m,
        width: s.pitch_width_m,
        training: c.facilities.training_ground.clone(),
        works: s.record.venue.stand_works.clone(),
    };
    c.facilities.estate_history.entry(club).or_default().push(frame);
}

// Well-funded clubs with mature facilities can split off a dedicated
// campus. Only expand untouched layouts, never overwrite a player's plan.
pub(super) fn ai_development(w: &mut World, c: &mut Career, user: Option<Id>) {
    let ids: Vec<_> = w.clubs.iter().filter(|a| Some(a.id) != user && a.tier <= 2 && a.finances.balance > 0).map(|a| a.id).collect();
    for club in ids {
        let Some(ai) = c.facilities.ai_clubs.get(&club) else { continue };
        if !ai.projects.is_empty()
            || !ai.items.get(&Kind::TrainingGround).is_some_and(|a| a.level >= 4)
            || crate::career::extra::clubhouse::club_takeover_freeze(c, club).is_some()
            || crate::career::extra::fairplay::club_embargo(c, club).is_some()
        {
            continue;
        }
        let r = rules_for(w, c, club);
        let mut e = state(w, c, club, &r);
        if e.works.is_some() || e.revision != 0 || !e.layout.land.is_empty() {
            continue;
        }
        let mut layout = e.layout.clone();
        add_site(&mut layout, Land::Training);
        let cost = r.prices[&Land::Training]
            + [Kind::TrainingGround, Kind::TrainingEquipment, Kind::Gym].iter().map(|k| r.moves[k]).sum::<i64>()
            + layout.items.iter().map(|i| i64::from(i.length) * r.features[&i.feature].1).sum::<i64>();
        if w.club(club).unwrap().finances.balance < cost * 8 || (club.wrapping_add(c.season.year as u32)) % 4 != 0 {
            continue;
        }
        pay_club(w, c, club, cost);
        e.works = Some(Works { layout, cost, started: c.date, done: c.date.add_days(28) });
        e.revision += 1;
        c.facilities.estates.insert(club, e);
    }
}
