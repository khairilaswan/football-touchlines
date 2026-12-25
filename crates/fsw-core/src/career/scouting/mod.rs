//! The scouting network, built on top of [`super::recruit`].
//!
//! Recruitment keeps the assignments and how well the club knows each
//! player. Scouting adds everything around it, the way a big club runs a
//! recruitment department:
//!
//! * **Network** ([`network`]): what the club knows of each nation and
//!   region, the season budget, data packs, the club's scouting philosophy,
//!   partner clubs and a schools network that feeds the academy.
//! * **Scouts as people** ([`people`]): home nations, blind spots, contacts
//!   and a track record of calls judged months later.
//! * **Opinions** ([`opinion`]): every scout forms his own view of a player
//!   (stars for now and later, a recommendation and how sure he is), so two
//!   scouts can disagree and the player chooses whom to believe.
//! * **Deep reports** ([`report`]): role fit, character references, medical
//!   history, how he would settle, a three-year projection, price trend,
//!   analyst numbers against his league and hidden information in layers.
//! * **The weekly round** ([`work`]): focuses that run in the background,
//!   the recruitment meeting, delegation to the head of recruitment, trips
//!   in person, trials, partner picks, the schools network and stories from
//!   the road.
//! * **Intel** ([`intel`]): agents offering players, shady tips, the press
//!   leaking interest (prices go up), decoys, rival clubs and Kickfeed clues.
//! * **Clips** ([`clips`]): short 2D clips of a player drawn by the engine.
//!
//! Everything lives on `Career.scouting` with serde defaults, so older
//! saves load and play on unchanged until the player uses the new parts.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::date::Date;
use crate::model::{Id, Player, Position, World};

use super::{market, recruit, Career};

pub mod clips;
pub mod intel;
pub mod network;
pub mod opinion;
pub mod people;
pub mod report;
pub mod tune;
pub mod view;
pub mod work;

pub use network::Philosophy;
pub use people::Bias;

// ----------------------------------------------------------------- state

/// A scout's recommendation.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Rec {
    Sign,
    Consider,
    /// Young: one to keep an eye on.
    Monitor,
    Avoid,
}

impl Rec {
    pub fn label(self) -> &'static str {
        match self {
            Rec::Sign => "Sign",
            Rec::Consider => "Consider",
            Rec::Monitor => "Monitor",
            Rec::Avoid => "Avoid",
        }
    }
}

/// Where a report came from, shown as a small tag.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Tag {
    /// Below the radar: a lower league the data packs miss.
    HiddenGem,
    /// Put forward by a partner club.
    Partner,
    /// Seen at a tournament.
    Tournament,
    /// Spotted by chance while watching someone else.
    ChanceFind,
    /// Offered by an agent.
    AgentOffer,
    /// From a paid tip.
    Tip,
    /// Seen in person.
    InPerson,
    /// From a recruitment focus.
    Focus,
    /// Seen on trial at the club.
    Trial,
}

impl Tag {
    pub fn label(self) -> &'static str {
        match self {
            Tag::HiddenGem => "Hidden gem",
            Tag::Partner => "Partner club",
            Tag::Tournament => "Tournament",
            Tag::ChanceFind => "Chance find",
            Tag::AgentOffer => "Agent offer",
            Tag::Tip => "Tip",
            Tag::InPerson => "Seen in person",
            Tag::Focus => "Focus match",
            Tag::Trial => "Trial",
        }
    }
}

/// One scout's view of one player.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Opinion {
    pub player: Id,
    /// None for the network, an agent or yourself.
    pub scout: Option<Id>,
    pub by: String,
    pub date: Date,
    /// The scout's guesses at ability and potential (1 to 100).
    pub ability: u8,
    pub potential: u8,
    /// Half stars, 1 to 10, against the club's first eleven.
    pub now: u8,
    pub later: u8,
    pub rec: Rec,
    /// 0 to 100: how sure the scout is.
    pub confidence: u8,
    #[serde(default)]
    pub bias: Option<Bias>,
    #[serde(default)]
    pub in_person: bool,
    #[serde(default)]
    pub tags: Vec<Tag>,
    /// A line in the scout's words.
    #[serde(default)]
    pub note: String,
}

/// A recommendation judged later for the scout's track record.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Call {
    pub scout: Option<Id>,
    pub player: Id,
    pub date: Date,
    pub rec: Rec,
    pub ability_then: u8,
    /// None until judged.
    pub right: Option<bool>,
    #[serde(default)]
    pub now_ability: Option<u8>,
}

/// A saved brief that runs in the background.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct RecruitFocus {
    pub id: u32,
    pub name: String,
    #[serde(default)]
    pub position: Option<Position>,
    #[serde(default)]
    pub min_age: Option<u8>,
    #[serde(default)]
    pub max_age: Option<u8>,
    #[serde(default)]
    pub max_fee: Option<i64>,
    #[serde(default)]
    pub max_wage: Option<i64>,
    /// Least half stars now, or later (either will do).
    #[serde(default)]
    pub min_now: Option<u8>,
    #[serde(default)]
    pub min_later: Option<u8>,
    /// A nation code, or any.
    #[serde(default)]
    pub nation: Option<String>,
    #[serde(default)]
    pub foot: Option<crate::model::Foot>,
    pub active: bool,
    pub created: Date,
    /// Players found, best first.
    #[serde(default)]
    pub found: Vec<Id>,
    /// Found since the player last looked.
    #[serde(default)]
    pub fresh: Vec<Id>,
}

/// An item on the recruitment meeting's agenda.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct MeetingItem {
    pub player: Id,
    pub pitch: String,
    /// None until the player decides.
    #[serde(default)]
    pub decision: Option<Decision>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Decision {
    Shortlist,
    Ignore,
    MoreChecks,
    Trial,
}

impl Decision {
    pub fn label(self) -> &'static str {
        match self {
            Decision::Shortlist => "Added to the shortlist",
            Decision::Ignore => "Not for us",
            Decision::MoreChecks => "More checks ordered",
            Decision::Trial => "Invited on trial",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Meeting {
    pub date: Date,
    /// Who presents: the head of recruitment.
    pub chair: String,
    pub items: Vec<MeetingItem>,
    /// Held by the head of recruitment without the player.
    #[serde(default)]
    pub delegated: bool,
    #[serde(default)]
    pub summary: String,
}

/// Who goes to watch a match in person.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "who", rename_all = "snake_case")]
pub enum Watcher {
    Me,
    Scout { id: Id },
    Together { id: Id },
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Watch {
    pub player: Id,
    pub fixture: u32,
    pub date: Date,
    pub watcher: Watcher,
    #[serde(default)]
    pub done: bool,
    #[serde(default)]
    pub outcome: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Trial {
    pub player: Id,
    pub start: Date,
    pub end: Date,
    #[serde(default)]
    pub done: bool,
    #[serde(default)]
    pub verdict: String,
}

/// Checks done on a player before signing.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Checks {
    /// Medical check by the club's doctors: date done.
    #[serde(default)]
    pub medical: Option<Date>,
    /// References asked for: ready on this date.
    #[serde(default)]
    pub references: Option<Date>,
    /// True once the references reply has been delivered.
    #[serde(default)]
    pub references_done: bool,
}

/// Something heard: an offer, a tip, a leak, a rival, a clue.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Intel {
    pub id: u32,
    pub date: Date,
    pub kind: IntelKind,
    #[serde(default)]
    pub player: Option<Id>,
    #[serde(default)]
    pub club: Option<Id>,
    /// The agent or scout it came from.
    #[serde(default)]
    pub from: Option<Id>,
    pub from_name: String,
    pub title: String,
    pub text: String,
    /// Money asked for (a tip's price, a scout's new wage).
    #[serde(default)]
    pub price: i64,
    #[serde(default)]
    pub open: bool,
    #[serde(default)]
    pub outcome: String,
    #[serde(default)]
    pub seen: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum IntelKind {
    /// An agent offers one of his players.
    AgentOffer,
    /// A shady agent sells a tip.
    Tip,
    /// One of the scouts heard something through his contacts.
    Contact,
    /// The press found out about our interest.
    Leak,
    /// Another club is watching one of our targets.
    Rival,
    /// A player's social media gives something away.
    Kickfeed,
    /// Something happened on a scouting trip.
    Story,
    /// Another club wants one of our scouts.
    Poach,
    /// A decoy story was planted.
    Decoy,
}

impl IntelKind {
    pub fn label(self) -> &'static str {
        match self {
            IntelKind::AgentOffer => "Agent offer",
            IntelKind::Tip => "Tip for sale",
            IntelKind::Contact => "From a contact",
            IntelKind::Leak => "Press leak",
            IntelKind::Rival => "Rival scouts",
            IntelKind::Kickfeed => "Kickfeed clue",
            IntelKind::Story => "On the road",
            IntelKind::Poach => "Scout wanted",
            IntelKind::Decoy => "Decoy",
        }
    }
}

/// Another club watching one of our targets.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Rival {
    pub club: Id,
    pub since: Date,
    pub weeks: u8,
    #[serde(default)]
    pub bid: bool,
}

/// A partner (feeder) club.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Partner {
    pub club: Id,
    pub since: Date,
    /// The season paid for (season start year).
    pub paid: i32,
}

/// A child the schools network found, who joins at a coming intake.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SchoolFind {
    pub name: String,
    pub age: u8,
    pub position: Position,
    /// 1 to 5: how much the local scouts like him.
    pub promise: u8,
    pub found: Date,
    /// The intake year he is ready for.
    pub ready_for: i32,
    #[serde(default)]
    pub joined: Option<Id>,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Schools {
    #[serde(default)]
    pub level: u8,
    #[serde(default)]
    pub finds: Vec<SchoolFind>,
    /// Season year for which `season_points` were funded.
    #[serde(default)]
    pub paid_year: i32,
    /// Cumulative funded level-months in `paid_year` (caps intake bonus to paid funding).
    #[serde(default)]
    pub season_points: u16,
}

/// The season's money for scouting.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Budget {
    /// Season start year the budget is for.
    pub year: i32,
    pub total: i64,
    pub spent: i64,
    /// Spending by heading, for the overview.
    #[serde(default)]
    pub lines: BTreeMap<String, i64>,
}

/// A player the club signed, for the recruitment results.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Signing {
    pub player: Id,
    pub name: String,
    pub date: Date,
    pub season: i32,
    pub fee: i64,
    pub value_then: i64,
    /// Scouted before signing (a report existed).
    pub scouted: bool,
    #[serde(default)]
    pub sold_for: Option<i64>,
}

/// A line in the stories-from-the-road log.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Story {
    pub date: Date,
    pub scout: Id,
    pub text: String,
}

/// An active decoy story planted in the press to distract rivals from `target`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Decoy {
    /// The real target player you want to cool press and rival interest on.
    pub target: Id,
    /// The decoy player leaked to the press (takes the press heat instead).
    pub decoy: Id,
    pub until: Date,
}

fn deserialize_decoys<'de, D>(deserializer: D) -> Result<Vec<Decoy>, D::Error>
where
    D: serde::Deserializer<'de>,
{
    #[derive(Deserialize)]
    #[serde(untagged)]
    enum Entry {
        New(Decoy),
        Legacy(Id, Date),
    }
    let raw: Vec<Entry> = Vec::deserialize(deserializer)?;
    Ok(raw
        .into_iter()
        .map(|e| match e {
            Entry::New(d) => d,
            Entry::Legacy(id, until) => Decoy { target: 0, decoy: id, until },
        })
        .collect())
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Scouting {
    /// What the club knows of nations ("ITA") and regions ("ENG/London"), 0 to 100.
    #[serde(default)]
    pub areas: BTreeMap<String, f32>,
    /// Where each area started (decay never takes it below a share of this).
    #[serde(default)]
    pub area_start: BTreeMap<String, f32>,
    /// What each scout has learned of each nation on the job.
    #[serde(default)]
    pub scout_areas: BTreeMap<Id, BTreeMap<String, f32>>,
    #[serde(default)]
    pub opinions: Vec<Opinion>,
    /// Player -> the scout whose view the player chose to believe.
    #[serde(default)]
    pub trusted: BTreeMap<Id, Id>,
    #[serde(default)]
    pub focuses: Vec<RecruitFocus>,
    #[serde(default)]
    pub next_id: u32,
    #[serde(default)]
    pub meeting: Option<Meeting>,
    /// Earlier meetings' summaries, newest last.
    #[serde(default)]
    pub minutes: Vec<(Date, String)>,
    /// Players the club has said no to.
    #[serde(default)]
    pub ignored: Vec<Id>,
    #[serde(default)]
    pub calls: Vec<Call>,
    #[serde(default)]
    pub budget: Budget,
    /// Competitions with a data pack this season, and the season.
    #[serde(default)]
    pub packs: Vec<(Id, i32)>,
    #[serde(default)]
    pub philosophy: Philosophy,
    /// The head of recruitment runs scouting alone.
    #[serde(default)]
    pub delegate: bool,
    /// Times a player was seen in person.
    #[serde(default)]
    pub seen_live: BTreeMap<Id, u8>,
    #[serde(default)]
    pub checks: BTreeMap<Id, Checks>,
    #[serde(default)]
    pub watches: Vec<Watch>,
    #[serde(default)]
    pub trials: Vec<Trial>,
    #[serde(default)]
    pub intel: Vec<Intel>,
    /// Press heat on a player (raises his price) and when it fades.
    #[serde(default)]
    pub heat: BTreeMap<Id, (u8, Date)>,
    #[serde(default)]
    pub rivals: BTreeMap<Id, Vec<Rival>>,
    /// Active decoy stories (target, decoy player, expiry).
    #[serde(default, deserialize_with = "deserialize_decoys")]
    pub decoys: Vec<Decoy>,
    /// Cooldown date before another decoy story can be planted.
    #[serde(default)]
    pub decoy_cooldown_until: Option<Date>,
    #[serde(default)]
    pub partners: Vec<Partner>,
    #[serde(default)]
    pub schools: Schools,
    /// Monthly value samples for players the club follows.
    #[serde(default)]
    pub prices: BTreeMap<Id, Vec<(Date, i64)>>,
    #[serde(default)]
    pub stories: Vec<Story>,
    #[serde(default)]
    pub signings: Vec<Signing>,
    /// Scouts held up on the road until this date.
    #[serde(default)]
    pub stuck: BTreeMap<Id, Date>,
    /// Scouting spend already charged to `budget` from `&World` paths, awaiting club-balance debit.
    #[serde(default)]
    pub unsettled_spend: i64,
}

// --------------------------------------------------------------- helpers

pub(crate) fn next_id(career: &mut Career) -> u32 {
    career.scouting.next_id += 1;
    career.scouting.next_id
}

/// The club's division index (0 = top flight) for price tables.
pub(crate) fn tier(world: &World, career: &Career) -> usize {
    crate::worldgen::tier_index(world.club(career.club_id).map(|c| c.tier).unwrap_or(4))
}

pub(crate) fn home_nation(world: &World, career: &Career) -> String {
    world.club(career.club_id).map(|c| c.nation.clone()).unwrap_or_default()
}

/// The nation a player plays in (his club's league), or his own nation
/// for free agents.
pub(crate) fn nation_of(world: &World, p: &Player) -> String {
    p.club_id.and_then(|c| world.club(c)).map(|c| c.nation.clone()).unwrap_or_else(|| p.person.nationality.clone())
}

pub(crate) fn can_act(career: &Career) -> Result<(), String> {
    if career.sacked {
        return Err("the career is over".into());
    }
    if !career.seat.trades() {
        return Err("the manager or director of football runs recruitment".into());
    }
    Ok(())
}

/// Price heat on a player: asking prices are multiplied by this.
pub fn price_heat(career: &Career, player: Id) -> f64 {
    match career.scouting.heat.get(&player) {
        Some(&(h, until)) if until >= career.date => 1.0 + f64::from(h) * tune::intel::HEAT_PRICE(),
        _ => 1.0,
    }
}

/// The head of recruitment: chief scout, then director of football, then
/// the best scout.
pub fn head(world: &World, career: &Career) -> Option<(Id, String)> {
    use crate::model::StaffRole::*;
    let staff: Vec<&crate::model::Staff> = world.club_staff(career.club_id).collect();
    for role in [ChiefScout, DirectorOfFootball, RecruitmentAnalyst] {
        if let Some(s) = staff.iter().find(|s| s.role == role) {
            return Some((s.id, s.person.full_name()));
        }
    }
    staff.iter().filter(|s| people::is_scout(s)).max_by_key(|s| (s.attributes.judging_ability, s.id)).map(|s| (s.id, s.person.full_name()))
}

pub(crate) fn head_name(world: &World, career: &Career) -> String {
    head(world, career).map(|(_, n)| n).unwrap_or_else(|| "Head of recruitment".into())
}

/// Called when the career's club signs a player.
pub(crate) fn note_signing(world: &World, career: &mut Career, player: Id, fee: i64) {
    let Some(p) = world.player(player) else { return };
    let scouted = career.recruit.reports.iter().any(|r| r.player_id == player) || career.scouting.opinions.iter().any(|o| o.player == player);
    career.scouting.signings.push(Signing {
        player,
        name: p.person.full_name(),
        date: career.date,
        season: career.season.year,
        fee,
        value_then: p.value,
        scouted,
        sold_for: None,
    });
    if career.scouting.signings.len() > 200 {
        career.scouting.signings.remove(0);
    }
}

/// Called when the career's club sells a player.
pub(crate) fn note_sale(career: &mut Career, player: Id, fee: i64) {
    if let Some(s) = career.scouting.signings.iter_mut().rev().find(|s| s.player == player && s.sold_for.is_none()) {
        s.sold_for = Some(fee);
    }
}

// ---------------------------------------------------------------- hooks

/// Daily upkeep: the weekly round, the meeting, watches, trials and checks.
pub fn daily(world: &mut World, career: &mut Career) {
    if !career.seat.at_club() || career.sacked {
        return;
    }
    crate::par::profile::span("scouting ensure", || {
        network::ensure(world, career);
        network::flush_spend(world, career);
    });
    crate::par::profile::span("scouting work", || work::daily(world, career));
    crate::par::profile::span("scouting intel", || intel::daily(world, career));
}

/// After any match of the day was played: scouts at the ground report.
pub fn after_fixture(world: &World, career: &mut Career, fixture: &super::Fixture, outcome: &crate::matchsim::MatchOutcome) {
    work::after_fixture(world, career, fixture, outcome);
}

/// A scout watched a player on assignment: his own view goes into the file.
pub(crate) fn on_watch(world: &World, career: &mut Career, scout: Id, player: &Player, tags: &[Tag]) {
    opinion::form(world, career, Some(scout), player, false, tags);
    network::learn_area(world, career, scout, &nation_of(world, player), player);
}

/// Cleans up scouting state tied to a scout who has left the club or moved to a non-scouting role.
pub(crate) fn on_scout_left(career: &mut Career, scout_id: Id) {
    // Cancel pending solo scout watches; downgrade joint trips to manager-only.
    career.scouting.watches.retain_mut(|w| {
        if w.done {
            return true;
        }
        match w.watcher {
            Watcher::Scout { id } if id == scout_id => false,
            Watcher::Together { id } if id == scout_id => {
                w.watcher = Watcher::Me;
                true
            }
            _ => true,
        }
    });
    career.scouting.stuck.remove(&scout_id);
    career.scouting.trusted.retain(|_, s| *s != scout_id);
    for i in career.scouting.intel.iter_mut() {
        if i.open && i.kind == IntelKind::Poach && i.from == Some(scout_id) {
            i.open = false;
            if i.outcome.is_empty() {
                i.outcome = format!("{} has already left the club.", i.from_name);
            }
        }
    }
}

/// Base knowledge of a player from what the club knows of where he plays.
pub fn area_base(world: &World, career: &Career, p: &Player) -> u8 {
    match p.club_id.and_then(|c| world.club(c)) {
        Some(c) => area_base_for_club(world, career, c),
        None => area_base_for_nation(career, &p.person.nationality),
    }
}

/// Club-level area knowledge (independent of which player at the club is inspected).
pub(crate) fn area_base_for_club(world: &World, career: &Career, c: &crate::model::Club) -> u8 {
    let n = career.scouting.areas.get(&c.nation).copied().unwrap_or(0.0);
    let region_key = format!("{}/{}", c.nation, c.region);
    let r = career.scouting.areas.get(&region_key).copied().unwrap_or(0.0);
    let pack = network::has_pack(world, career, c.competition_id);
    let mut base = n.max(r * 0.9) * tune::area::PLAYER_BASE();
    if pack {
        base += 5.0;
    }
    base.clamp(0.0, 45.0) as u8
}

/// Free-agent area knowledge from the player's nationality (zero allocations).
pub(crate) fn area_base_for_nation(career: &Career, nation: &str) -> u8 {
    let n = career.scouting.areas.get(nation).copied().unwrap_or(0.0);
    let base = n * tune::area::PLAYER_BASE();
    base.clamp(0.0, 45.0) as u8
}

/// Removes references to retired or departed players from scouting state.
pub(crate) fn prune_players(career: &mut Career, live: &std::collections::BTreeSet<Id>) {
    let s = &mut career.scouting;
    s.opinions.retain(|o| live.contains(&o.player));
    s.trusted.retain(|id, _| live.contains(id));
    s.ignored.retain(|id| live.contains(id));
    s.seen_live.retain(|id, _| live.contains(id));
    s.checks.retain(|id, _| live.contains(id));
    s.watches.retain(|w| w.done || live.contains(&w.player));
    s.trials.retain(|t| t.done || live.contains(&t.player));
    s.heat.retain(|id, _| live.contains(id));
    s.rivals.retain(|id, _| live.contains(id));
    s.decoys.retain(|d| live.contains(&d.decoy) && (d.target == 0 || live.contains(&d.target)));
    s.prices.retain(|id, _| live.contains(id));
    for f in s.focuses.iter_mut() {
        f.found.retain(|id| live.contains(id));
        f.fresh.retain(|id| live.contains(id));
    }
    if let Some(m) = s.meeting.as_mut() {
        m.items.retain(|i| live.contains(&i.player));
    }
}

pub(crate) fn level(world: &World, career: &Career) -> f64 {
    market::first_eleven_level(world, career.club_id)
}
