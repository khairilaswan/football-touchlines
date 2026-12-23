//! What the Scouting screen shows: the network map, budget, scouts, focuses,
//! the meeting, intel, results and the list of reports.

use serde::Serialize;

use crate::date::Date;
use crate::model::{CompetitionKind, Id, Player, World};

use super::people::{self, Profile};
use super::report::{self, OpinionView};
use super::tune::club as tc;
use super::{head, level, network, opinion, recruit, Career, Decision, IntelKind, Philosophy, Rec};

// ----------------------------------------------------------- tournaments

#[derive(Debug, Clone, Serialize)]
pub struct Tournament {
    pub key: String,
    pub nation: Option<String>,
    pub name: String,
    pub when: String,
    pub open: bool,
    pub youth: bool,
}

/// Youth tournaments run at set times each year: (key, name, months, age).
const YOUTH: &[(&str, &str, [u8; 2], u32)] =
    &[("u19", "Continental Under-19 Championship", [6, 7], 19), ("u17", "Under-17 World Series", [10, 11], 17), ("spring", "Spring Youth Cup", [3, 4], 18)];

fn youth_def(key: &str) -> Option<&'static (&'static str, &'static str, [u8; 2], u32)> {
    YOUTH.iter().find(|y| y.0 == key)
}

pub fn tournament_name(world: &World, key: &str, nation: Option<&str>) -> String {
    if let Some(id) = key.strip_prefix("comp:").and_then(|x| x.parse::<Id>().ok()) {
        return world.competition(id).map(|c| c.name.clone()).unwrap_or_else(|| "a cup".into());
    }
    match (youth_def(key), nation) {
        (Some(y), Some(n)) => format!("the {} {}", world.nation_name(n), y.1),
        (Some(y), None) => format!("the {}", y.1),
        _ => "a tournament".into(),
    }
}

/// Whether a player takes part in a tournament.
pub fn in_tournament(world: &World, key: &str, nation: Option<&str>, p: &Player) -> bool {
    if let Some(id) = key.strip_prefix("comp:").and_then(|x| x.parse::<Id>().ok()) {
        // Cups: clubs of the nation the cup belongs to (or any, for continental).
        let Some(c) = world.competition(id) else { return false };
        let club = p.club_id.and_then(|x| world.club(x));
        return club.is_some_and(|x| c.nation == crate::model::CONTINENTAL || x.nation == c.nation) && club.is_some_and(|x| x.tier <= 2);
    }
    let Some(y) = youth_def(key) else { return false };
    world.age(&p.person) <= y.3 && nation.is_none_or(|n| p.person.nationality == n)
}

pub fn tournament_open(world: &World, career: &Career, key: &str, nation: Option<&str>) -> Result<(), String> {
    if let Some(id) = key.strip_prefix("comp:").and_then(|x| x.parse::<Id>().ok()) {
        let c = world.competition(id).ok_or("unknown competition")?;
        if c.kind != CompetitionKind::Cup {
            return Err("Pick a cup, or use a league assignment.".into());
        }
        return Ok(());
    }
    let y = youth_def(key).ok_or("unknown tournament")?;
    if !y.2.contains(&career.date.month) {
        return Err(format!("The {} is not on now. It runs in {}.", y.1, months(y.2)));
    }
    if let Some(n) = nation {
        if !world.league_nations().iter().any(|x| x == n) {
            return Err("unknown nation".into());
        }
    }
    Ok(())
}

fn months(m: [u8; 2]) -> String {
    const N: [&str; 12] = ["January", "February", "March", "April", "May", "June", "July", "August", "September", "October", "November", "December"];
    format!("{} and {}", N[usize::from(m[0] - 1)], N[usize::from(m[1] - 1)])
}

pub fn tournaments(world: &World, career: &Career) -> Vec<Tournament> {
    let mut out = Vec::new();
    for y in YOUTH {
        let open = y.2.contains(&career.date.month);
        if y.0 == "spring" {
            for n in world.league_nations() {
                out.push(Tournament {
                    key: y.0.into(),
                    nation: Some(n.clone()),
                    name: tournament_name(world, y.0, Some(&n)),
                    when: months(y.2),
                    open,
                    youth: true,
                });
            }
        } else {
            out.push(Tournament { key: y.0.into(), nation: None, name: tournament_name(world, y.0, None), when: months(y.2), open, youth: true });
        }
    }
    for c in world.competitions.iter().filter(|c| c.kind == CompetitionKind::Cup) {
        out.push(Tournament { key: format!("comp:{}", c.id), nation: None, name: c.name.clone(), when: "This season".into(), open: true, youth: false });
    }
    out
}

// --------------------------------------------------------------- overview

#[derive(Debug, Clone, Serialize)]
pub struct RegionView {
    pub name: String,
    pub knowledge: u8,
}

#[derive(Debug, Clone, Serialize)]
pub struct NationView {
    pub code: String,
    pub name: String,
    pub knowledge: u8,
    pub home: bool,
    pub regions: Vec<RegionView>,
    /// Scouts working there now.
    pub scouts: Vec<String>,
    pub partners: Vec<String>,
    /// Leagues there, and whether the club has their data.
    pub leagues: Vec<(Id, String, bool)>,
    pub players_known: usize,
}

#[derive(Debug, Clone, Serialize)]
pub struct BudgetView {
    pub total: i64,
    pub spent: i64,
    pub left: i64,
    pub lines: Vec<(String, i64)>,
    pub abroad_ok: bool,
    pub week_home: i64,
    pub week_abroad: i64,
    pub pack_price: i64,
    pub partner_price: i64,
    pub school_price: i64,
}

#[derive(Debug, Clone, Serialize)]
pub struct Kpis {
    pub season: i32,
    pub signings: usize,
    pub scouted_share: u8,
    pub fees: i64,
    pub value_now: i64,
    pub value_then: i64,
    pub regulars: usize,
    pub avg_rating: Option<f32>,
    pub resale: i64,
    pub verdict: String,
    pub rows: Vec<SigningRow>,
}

#[derive(Debug, Clone, Serialize)]
pub struct SigningRow {
    pub player: Id,
    pub name: String,
    pub date: Date,
    pub fee: i64,
    pub value_now: i64,
    pub minutes_share: u8,
    pub rating: Option<f32>,
    pub scouted: bool,
    pub sold_for: Option<i64>,
}

#[derive(Debug, Clone, Serialize)]
pub struct Overview {
    pub can_act: bool,
    pub head: Option<String>,
    pub delegate: bool,
    pub philosophy: Philosophy,
    pub philosophies: Vec<(Philosophy, &'static str, &'static str)>,
    pub nations: Vec<NationView>,
    pub budget: BudgetView,
    pub kpis: Kpis,
    pub partners: Vec<(Id, String, String, Date)>,
    pub partner_candidates: Vec<(Id, String, String, u8)>,
    pub max_partners: usize,
    pub schools_level: u8,
    pub school_levels: u8,
    pub school_finds: Vec<super::SchoolFind>,
    pub stories: Vec<(Date, String)>,
    pub counts: Counts,
    pub squad_level: u8,
}

#[derive(Debug, Clone, Serialize, Default)]
pub struct Counts {
    pub new_reports: usize,
    pub meeting: usize,
    pub intel: usize,
    pub focus_new: usize,
    pub shortlist: usize,
    pub assignments: usize,
}

pub fn counts(world: &World, career: &Career) -> Counts {
    let club = career.club_id;
    let live_shortlist = career
        .market
        .shortlist
        .iter()
        .filter(|&&id| {
            world
                .player(id)
                .is_some_and(|p| p.club_id != Some(club) && p.loan.as_ref().is_none_or(|l| l.parent_id != club))
        })
        .count();
    Counts {
        new_reports: career.recruit.reports.iter().filter(|r| r.new).count(),
        meeting: career.scouting.meeting.as_ref().map(|m| m.items.iter().filter(|i| i.decision.is_none()).count()).unwrap_or(0),
        intel: career.scouting.intel.iter().filter(|i| !i.seen || i.open).count(),
        focus_new: career.scouting.focuses.iter().map(|f| f.fresh.len()).sum(),
        shortlist: live_shortlist,
        assignments: career.recruit.assignments.len()
            + career.market.scouting.iter().filter(|r| r.ready > career.date).count(),
    }
}

fn kpis(world: &World, career: &Career) -> Kpis {
    let season = career.season.year;
    let games = career.season.fixtures.iter().filter(|f| f.result.is_some() && (f.home == career.club_id || f.away == career.club_id)).count().max(1) as f64;
    let rows: Vec<SigningRow> = career
        .scouting
        .signings
        .iter()
        .rev()
        .map(|s| {
            let p = world.player(s.player);
            let lines: Vec<&super::super::StatLine> =
                career.season.stats.values().filter_map(|m| m.get(&s.player)).filter(|l| l.club_id == career.club_id).collect();
            let minutes: u32 = lines.iter().map(|l| l.minutes).sum();
            let apps: u16 = lines.iter().map(|l| l.apps).sum();
            let rating: f32 = lines.iter().map(|l| l.rating_sum).sum();
            SigningRow {
                player: s.player,
                name: s.name.clone(),
                date: s.date,
                fee: s.fee,
                value_now: p.map(|p| (p.value as f64 * career.market.inflation) as i64).unwrap_or(0),
                minutes_share: ((f64::from(minutes) / (games * 90.0)) * 100.0).min(100.0) as u8,
                rating: (apps > 0).then(|| (rating / f32::from(apps) * 10.0).round() / 10.0),
                scouted: s.scouted,
                sold_for: s.sold_for,
            }
        })
        .collect();
    let this: Vec<&SigningRow> = rows.iter().filter(|r| career.scouting.signings.iter().any(|s| s.player == r.player && s.season == season)).collect();
    let fees: i64 = this.iter().map(|r| r.fee).sum();
    let value_now: i64 = this.iter().map(|r| r.value_now).sum();
    let value_then: i64 = career.scouting.signings.iter().filter(|s| s.season == season).map(|s| s.value_then).sum();
    let regulars = this.iter().filter(|r| f64::from(r.minutes_share) >= tc::REGULAR_SHARE() * 100.0).count();
    let rated: Vec<f32> = this.iter().filter_map(|r| r.rating).collect();
    let avg_rating = (!rated.is_empty()).then(|| (rated.iter().sum::<f32>() / rated.len() as f32 * 10.0).round() / 10.0);
    let resale: i64 = rows.iter().filter_map(|r| r.sold_for.map(|s| s - r.fee)).sum();
    let scouted = this.iter().filter(|r| r.scouted).count();
    let scouted_share = if this.is_empty() { 0 } else { (scouted * 100 / this.len()) as u8 };
    let verdict = if this.is_empty() {
        "No signings yet this season. The board will judge recruitment on value for money, minutes for new players and resale profit.".to_string()
    } else {
        let gain = value_now - fees.max(value_then);
        let mut parts = vec![];
        parts.push(if gain >= 0 { "The board is pleased with the value of this season's signings." } else { "The board feels the club overpaid this season." });
        parts.push(if regulars * 2 >= this.len() { "Most new players are playing regularly." } else { "Too many new players are not getting games." });
        if scouted_share < 50 {
            parts.push("Too many signings were made without a proper scouting report.");
        }
        parts.join(" ")
    };
    Kpis {
        season,
        signings: this.len(),
        scouted_share,
        fees,
        value_now,
        value_then,
        regulars,
        avg_rating,
        resale,
        verdict,
        rows: rows.into_iter().take(30).collect(),
    }
}

pub fn overview(world: &World, career: &Career) -> Overview {
    let home = super::home_nation(world, career);
    let scouts_at: Vec<(String, Vec<String>, String)> = career
        .recruit
        .assignments
        .iter()
        .filter_map(|a| {
            let name = world.staff.iter().find(|s| s.id == a.scout_id).map(|s| s.person.full_name())?;
            let nations = super::work::focus_nations(world, &a.focus);
            let region = match &a.focus {
                recruit::Focus::Region { name } => name.clone(),
                _ => String::new(),
            };
            Some((name, if nations.is_empty() { vec![home.clone()] } else { nations }, region))
        })
        .collect();
    let mut nation_codes: Vec<String> = world.league_nations();
    for n in &world.nations {
        if !n.code.is_empty() && !nation_codes.contains(&n.code) {
            nation_codes.push(n.code.clone());
        }
    }
    let mut nations: Vec<NationView> = nation_codes
        .into_iter()
        .filter(|n| !n.is_empty())
        .map(|code| {
            let mut regions: Vec<String> = world.clubs.iter().filter(|c| c.nation == code).map(|c| c.region.clone()).collect();
            regions.sort();
            regions.dedup();
            let regions: Vec<RegionView> = regions
                .into_iter()
                .map(|r| {
                    let k = career.scouting.areas.get(&format!("{code}/{r}")).copied().unwrap_or(0.0);
                    let n = career.scouting.areas.get(&code).copied().unwrap_or(0.0);
                    RegionView { name: r, knowledge: k.max(n * 0.8).round() as u8 }
                })
                .collect();
            let mut leagues: Vec<(Id, u8, String, bool)> = world
                .competitions
                .iter()
                .filter(|c| c.nation == code && c.kind == CompetitionKind::League)
                .map(|c| (c.id, c.tier.unwrap_or(9), c.name.clone(), network::has_pack(world, career, c.id)))
                .collect();
            leagues.sort_by_key(|l| (l.1, l.0));
            let players_known = career
                .recruit
                .knowledge
                .iter()
                .filter(|(id, k)| **k >= recruit::GRADED() && world.player(**id).is_some_and(|p| super::nation_of(world, p) == code))
                .count();
            NationView {
                knowledge: career.scouting.areas.get(&code).copied().unwrap_or(0.0).round() as u8,
                home: code == home,
                regions,
                scouts: scouts_at
                    .iter()
                    .filter(|(_, ns, _)| ns.contains(&code))
                    .map(|(n, _, r)| if r.is_empty() { n.clone() } else { format!("{n} ({r})") })
                    .collect(),
                partners: career.scouting.partners.iter().filter_map(|p| world.club(p.club)).filter(|c| c.nation == code).map(|c| c.name.clone()).collect(),
                leagues: leagues.into_iter().map(|(i, _, n, h)| (i, n, h)).collect(),
                players_known,
                name: world.nation_name(&code),
                code,
            }
        })
        .collect();
    nations.sort_by(|a, b| b.home.cmp(&a.home).then(b.knowledge.cmp(&a.knowledge)).then(a.name.cmp(&b.name)));
    let b = &career.scouting.budget;
    let mut lines: Vec<(String, i64)> = b.lines.iter().map(|(k, v)| (k.clone(), *v)).collect();
    lines.sort_by(|a, b| b.1.cmp(&a.1));
    let t = super::tier(world, career);
    let week = super::tune::money::WEEK_HOME()[t];
    Overview {
        can_act: super::can_act(career).is_ok(),
        head: head(world, career).map(|(_, n)| n),
        delegate: super::super::duties::delegated(career, super::super::duties::Duty::Scouting) || career.scouting.delegate,
        philosophy: career.scouting.philosophy,
        philosophies: Philosophy::ALL.iter().map(|p| (*p, p.label(), p.blurb())).collect(),
        nations,
        budget: BudgetView {
            total: b.total,
            spent: b.spent,
            left: b.total - b.spent,
            lines,
            abroad_ok: network::abroad_allowed(career),
            week_home: week,
            week_abroad: (week as f64 * super::tune::money::ABROAD()) as i64,
            pack_price: network::pack_price(world, career),
            partner_price: network::partner_price(world, career),
            school_price: network::school_price(world, career, 1),
        },
        kpis: kpis(world, career),
        partners: career
            .scouting
            .partners
            .iter()
            .filter_map(|p| world.club(p.club).map(|c| (c.id, c.name.clone(), world.nation_name(&c.nation), p.since)))
            .collect(),
        partner_candidates: network::partner_candidates(world, career),
        max_partners: tc::MAX_PARTNERS(),
        schools_level: career.scouting.schools.level,
        school_levels: tc::SCHOOL_LEVELS(),
        school_finds: career.scouting.schools.finds.iter().rev().take(12).cloned().collect(),
        stories: career.scouting.stories.iter().rev().take(8).map(|s| (s.date, s.text.clone())).collect(),
        counts: counts(world, career),
        squad_level: level(world, career).round() as u8,
    }
}

// ----------------------------------------------------------------- scouts

#[derive(Debug, Clone, Serialize)]
pub struct ScoutCard {
    #[serde(flatten)]
    pub profile: Profile,
    pub assignment: Option<recruit::AssignmentView>,
    pub stuck_until: Option<Date>,
    pub reports: usize,
    /// Recent calls: (player, name, rec, right?).
    pub calls: Vec<(Id, String, &'static str, Option<bool>)>,
}

pub fn scouts(world: &World, career: &Career) -> Vec<ScoutCard> {
    let rv = recruit::view(world, career);
    let mut v: Vec<ScoutCard> = world
        .club_staff(career.club_id)
        .filter(|s| people::is_scout(s))
        .map(|s| ScoutCard {
            profile: people::profile(world, career, s),
            assignment: rv.assignments.iter().find(|a| a.assignment.scout_id == s.id).cloned(),
            stuck_until: career.scouting.stuck.get(&s.id).copied(),
            reports: career.scouting.opinions.iter().filter(|o| o.scout == Some(s.id)).count(),
            calls: career
                .scouting
                .calls
                .iter()
                .rev()
                .filter(|c| c.scout == Some(s.id))
                .take(6)
                .map(|c| (c.player, world.player(c.player).map(|p| p.person.full_name()).unwrap_or_default(), c.rec.label(), c.right))
                .collect(),
        })
        .collect();
    v.sort_by_key(|c| (c.profile.role != crate::model::StaffRole::ChiefScout, std::cmp::Reverse(c.profile.quality), c.profile.id));
    v
}

// ---------------------------------------------------------------- reports

/// A row in the reports list: the recruit row plus the scouting view.
#[derive(Debug, Clone, Serialize)]
pub struct Row {
    #[serde(flatten)]
    pub row: recruit::ReportRow,
    pub rec: Option<Rec>,
    pub rec_label: Option<&'static str>,
    pub confidence: Option<u8>,
    pub by: Option<String>,
    pub tags: Vec<&'static str>,
    pub disagree: bool,
    pub opinions: usize,
    pub nation: String,
    pub heat: u8,
    pub rivals: usize,
}

pub fn row(world: &World, career: &Career, p: &Player) -> Row {
    row_from(world, career, p, recruit::report_row(world, career, p))
}

fn row_with(world: &World, career: &Career, p: &Player, ctx: &recruit::EstimateCtx) -> Row {
    row_from(world, career, p, ctx.report_row(world, career, p))
}

fn row_from(world: &World, career: &Career, p: &Player, mut r: recruit::ReportRow) -> Row {
    let head = opinion::headline(career, p.id);
    if let Some(o) = head {
        r.current_stars = o.now;
        r.potential_stars = o.later;
    }
    let mut tags: Vec<&'static str> = Vec::new();
    for o in career.scouting.opinions.iter().filter(|o| o.player == p.id) {
        for t in &o.tags {
            if !tags.contains(&t.label()) && *t != super::Tag::Focus {
                tags.push(t.label());
            }
        }
    }
    Row {
        rec: head.map(|o| o.rec),
        rec_label: head.map(|o| o.rec.label()),
        confidence: head.map(|o| o.confidence),
        by: head.map(|o| o.by.clone()),
        tags,
        disagree: opinion::disagree(career, p.id),
        opinions: career.scouting.opinions.iter().filter(|o| o.player == p.id).count(),
        nation: world.nation_name(&p.person.nationality),
        heat: career.scouting.heat.get(&p.id).filter(|h| h.1 >= career.date).map(|h| h.0).unwrap_or(0),
        rivals: career.scouting.rivals.get(&p.id).map(|l| l.len()).unwrap_or(0),
        row: r,
    }
}

/// Every report, newest and best first.
pub fn reports(world: &World, career: &Career) -> Vec<Row> {
    crate::model::squad_index::with(world, || {
        let ctx = recruit::EstimateCtx::new(world, career);
        let club = career.club_id;
        let mut ids: Vec<Id> = career.recruit.reports.iter().rev().map(|r| r.player_id).collect();
        for o in career.scouting.opinions.iter().rev() {
            if !ids.contains(&o.player) {
                ids.push(o.player);
            }
        }
        let mut v: Vec<Row> =
            ids.into_iter().filter_map(|id| world.player(id)).filter(|p| p.club_id != Some(club)).take(400).map(|p| row_with(world, career, p, &ctx)).collect();
        v.sort_by(|a, b| b.row.new.cmp(&a.row.new).then(a.rec.unwrap_or(Rec::Avoid).cmp(&b.rec.unwrap_or(Rec::Avoid))).then(b.row.date.cmp(&a.row.date)));
        v
    })
}

pub fn shortlist(world: &World, career: &Career) -> Vec<Row> {
    crate::model::squad_index::with(world, || {
        let ctx = recruit::EstimateCtx::new(world, career);
        let club = career.club_id;
        career
            .market
            .shortlist
            .iter()
            .filter_map(|&id| world.player(id))
            .filter(|p| p.club_id != Some(club) && p.loan.as_ref().is_none_or(|l| l.parent_id != club))
            .map(|p| row_with(world, career, p, &ctx))
            .collect()
    })
}

// ---------------------------------------------------------------- focuses

#[derive(Debug, Clone, Serialize)]
pub struct FocusView {
    #[serde(flatten)]
    pub focus: super::RecruitFocus,
    pub summary: String,
    pub rows: Vec<Row>,
}

pub fn focuses(world: &World, career: &Career) -> Vec<FocusView> {
    crate::model::squad_index::with(world, || {
        let ctx = recruit::EstimateCtx::new(world, career);
        career
            .scouting
            .focuses
            .iter()
            .map(|f| {
                let mut parts = Vec::new();
                if let Some(p) = f.position {
                    parts.push(report::pos_name(p).to_string());
                }
                match (f.min_age, f.max_age) {
                    (Some(a), Some(b)) => parts.push(format!("aged {a} to {b}")),
                    (None, Some(b)) => parts.push(format!("{b} or under")),
                    (Some(a), None) => parts.push(format!("{a} or over")),
                    _ => {}
                }
                if let Some(v) = f.max_fee {
                    parts.push(format!("worth up to {}", super::market::money(v)));
                }
                if let Some(w) = f.max_wage {
                    parts.push(format!("earning up to {} a week", super::market::money(w)));
                }
                if let Some(n) = &f.nation {
                    parts.push(format!("in {}", world.nation_name(n)));
                }
                if let Some(n) = f.min_now {
                    parts.push(format!("{} now", super::work::stars_text(n)));
                }
                if let Some(n) = f.min_later {
                    parts.push(format!("{} later", super::work::stars_text(n)));
                }
                FocusView {
                    summary: if parts.is_empty() { "Anyone".into() } else { parts.join(", ") },
                    rows: f.found.iter().filter_map(|id| world.player(*id)).map(|p| row_with(world, career, p, &ctx)).collect(),
                    focus: f.clone(),
                }
            })
            .collect()
    })
}

// ---------------------------------------------------------------- meeting

#[derive(Debug, Clone, Serialize)]
pub struct MeetingItemView {
    pub row: Row,
    pub pitch: String,
    pub decision: Option<Decision>,
    pub decision_label: Option<&'static str>,
    pub opinion: Option<OpinionView>,
    pub trial_ok: bool,
}

#[derive(Debug, Clone, Serialize)]
pub struct MeetingView {
    pub date: Option<Date>,
    pub chair: String,
    pub delegated: bool,
    pub summary: String,
    pub items: Vec<MeetingItemView>,
    pub minutes: Vec<(Date, String)>,
    pub next: Date,
    pub ignored: Vec<(Id, String)>,
}

pub fn meeting(world: &World, career: &Career) -> MeetingView {
    crate::model::squad_index::with(world, || {
        let ctx = recruit::EstimateCtx::new(world, career);
        let m = career.scouting.meeting.as_ref();
        let items = m
            .map(|m| {
                m.items
                    .iter()
                    .filter_map(|i| {
                        let p = world.player(i.player)?;
                        let trial = career.scouting.trials.iter().any(|t| t.player == p.id);
                        Some(MeetingItemView {
                            row: row_with(world, career, p, &ctx),
                            pitch: i.pitch.clone(),
                            decision: i.decision,
                            decision_label: i.decision.map(|d| d.label()),
                            opinion: opinion::headline(career, p.id).map(|o| report::opinion_view(career, o)),
                            trial_ok: !trial && report::trial_block(world, career, p).is_none(),
                        })
                    })
                    .collect()
            })
            .unwrap_or_default();
        let day = super::tune::meet::DAY() as u8;
        MeetingView {
            date: m.map(|m| m.date),
            chair: m.map(|m| m.chair.clone()).unwrap_or_else(|| super::head_name(world, career)),
            delegated: m.is_some_and(|m| m.delegated),
            summary: m.map(|m| m.summary.clone()).unwrap_or_default(),
            items,
            minutes: career.scouting.minutes.iter().rev().cloned().collect(),
            next: career.date.add_days(1).next_weekday(day.min(6)),
            ignored: career.scouting.ignored.iter().rev().take(30).filter_map(|id| world.player(*id).map(|p| (p.id, p.person.full_name()))).collect(),
        }
    })
}

// ------------------------------------------------------------------ intel

#[derive(Debug, Clone, Serialize)]
pub struct IntelView {
    #[serde(flatten)]
    pub item: super::Intel,
    pub kind_label: &'static str,
    pub player_name: Option<String>,
    pub yes: Option<&'static str>,
    pub no: Option<&'static str>,
}

pub fn intel(world: &World, career: &Career) -> Vec<IntelView> {
    career
        .scouting
        .intel
        .iter()
        .rev()
        .map(|i| {
            let (yes, no) = if !i.open {
                (None, None)
            } else {
                match i.kind {
                    IntelKind::AgentOffer => (Some("Have a look"), Some("Not interested")),
                    IntelKind::Tip => (Some("Pay for the name"), Some("Decline")),
                    IntelKind::Poach => (Some("Match the offer"), Some("Let him go")),
                    _ => (None, None),
                }
            };
            IntelView {
                kind_label: i.kind.label(),
                // A tip's player stays secret until paid for.
                player_name: if i.kind == IntelKind::Tip && i.open { None } else { i.player.and_then(|id| world.player(id)).map(|p| p.person.full_name()) },
                yes,
                no,
                item: if i.kind == IntelKind::Tip && i.open { super::Intel { player: None, ..i.clone() } } else { i.clone() },
            }
        })
        .collect()
}

/// Matches in the next three weeks a scout could be sent to.
#[derive(Debug, Clone, Serialize)]
pub struct MatchOption {
    pub fixture: u32,
    pub date: Date,
    pub label: String,
    pub competition: String,
}

pub fn matches(world: &World, career: &Career) -> Vec<MatchOption> {
    let today = career.date;
    let mut v: Vec<MatchOption> = career
        .season
        .fixtures
        .iter()
        .filter(|f| f.result.is_none() && f.date > today && today.days_until(f.date) <= super::tune::deep::WATCH_AHEAD())
        .filter(|f| f.home != career.club_id && f.away != career.club_id && f.kind != super::super::FixtureKind::Friendly)
        .map(|f| MatchOption {
            fixture: f.id,
            date: f.date,
            label: format!(
                "{} v {}",
                world.club(f.home).map(|c| c.name.clone()).unwrap_or_default(),
                world.club(f.away).map(|c| c.name.clone()).unwrap_or_default()
            ),
            competition: world.competition(f.competition_id).map(|c| c.name.clone()).unwrap_or_default(),
        })
        .collect();
    v.sort_by(|a, b| a.date.cmp(&b.date).then(a.competition.cmp(&b.competition)).then(a.fixture.cmp(&b.fixture)));
    v.truncate(300);
    v
}
