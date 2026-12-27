//! The deep scouting report: everything the club knows about a player,
//! laid out in sections. Information unlocks in layers as the club learns
//! more (attributes, then personality, then form states, then private life).

use serde::Serialize;

use crate::date::Date;
use crate::model::{Attributes, Id, Player, Position, World};
use crate::rng::hash_str;

use super::tune::{deep, intel as ti};
use super::{network, opinion, people, recruit, tier, Career, Opinion, Rec, Tag, Watcher};

#[derive(Debug, Clone, Serialize)]
pub struct OpinionView {
    pub scout: Option<Id>,
    pub by: String,
    pub date: Date,
    pub age_days: i64,
    pub now: u8,
    pub later: u8,
    pub rec: Rec,
    pub rec_label: &'static str,
    pub confidence: u8,
    pub bias: Option<&'static str>,
    pub in_person: bool,
    pub tags: Vec<&'static str>,
    pub note: String,
    /// The scout's record, in words.
    pub record: String,
    pub trusted: bool,
}

pub fn opinion_view(career: &Career, o: &Opinion) -> OpinionView {
    let rec = o.scout.map(|s| people::record(career, s)).map(|(r, j, op)| people::record_text(r, j, op)).unwrap_or_default();
    OpinionView {
        scout: o.scout,
        by: o.by.clone(),
        date: o.date,
        age_days: o.date.days_until(career.date),
        now: o.now,
        later: o.later,
        rec: o.rec,
        rec_label: o.rec.label(),
        confidence: o.confidence,
        bias: o.bias.map(|b| b.label()),
        in_person: o.in_person,
        tags: o.tags.iter().map(|t| t.label()).collect(),
        note: o.note.clone(),
        record: rec,
        trusted: o.scout.is_some() && career.scouting.trusted.get(&o.player) == o.scout.as_ref(),
    }
}

#[derive(Debug, Clone, Serialize)]
pub struct Layer {
    pub name: &'static str,
    pub open: bool,
    /// How to open it, or how it was opened.
    pub how: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct RoleFit {
    pub role: String,
    pub rating: u8,
    /// A slot in your tactic this role is used in, if any.
    pub in_tactic: Option<String>,
    /// The best rating among your own players in that slot's role.
    pub yours: Option<u8>,
}

#[derive(Debug, Clone, Serialize)]
pub struct Reference {
    pub who: String,
    pub text: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct Medical {
    pub checked: bool,
    /// True when an in-person physical medical is permitted (free agent, active trial, or agreed fee).
    pub can_physical_medical: bool,
    /// Low, moderate, high or unknown.
    pub risk: String,
    pub summary: String,
    pub history: Vec<(Date, String, u16)>,
    pub injured_days: u16,
}

#[derive(Debug, Clone, Serialize)]
pub struct Adaptation {
    /// Percent chance he settles quickly.
    pub chance: u8,
    pub verdict: String,
    pub lines: Vec<String>,
}

#[derive(Debug, Clone, Serialize)]
pub struct Projection {
    pub year: i32,
    pub age: u32,
    pub lo: u8,
    pub mid: u8,
    pub hi: u8,
}

#[derive(Debug, Clone, Serialize)]
pub struct Metric {
    pub key: &'static str,
    pub label: &'static str,
    pub value: f64,
    pub text: String,
    /// 0 to 100 against players in his position in his league.
    pub pct: u8,
}

#[derive(Debug, Clone, Serialize)]
pub struct DataView {
    pub competition: Option<(Id, String)>,
    pub available: bool,
    pub pack_price: i64,
    pub group: &'static str,
    pub minutes: u32,
    pub apps: u16,
    pub metrics: Vec<Metric>,
}

#[derive(Debug, Clone, Serialize)]
pub struct WatchInfo {
    pub next_match: Option<String>,
    pub booked: Option<String>,
    pub past: Vec<String>,
    pub seen_live: u8,
    pub trip_cost: i64,
}

#[derive(Debug, Clone, Serialize)]
pub struct DeepReport {
    #[serde(flatten)]
    pub base: recruit::FullReport,
    pub headline: Option<OpinionView>,
    pub opinions: Vec<OpinionView>,
    pub disagree: bool,
    pub confidence: u8,
    pub report_age_days: Option<i64>,
    pub rec: Option<Rec>,
    pub rec_label: Option<&'static str>,
    pub tags: Vec<&'static str>,
    pub layers: Vec<Layer>,
    pub role_fit: Vec<RoleFit>,
    pub references: Vec<Reference>,
    pub references_status: String,
    pub private_life: Vec<String>,
    pub states: Vec<crate::career::pds::view::StateView>,
    pub medical: Medical,
    pub adaptation: Adaptation,
    pub projection: Vec<Projection>,
    pub prices: Vec<(Date, i64)>,
    pub price_trend: String,
    pub data: DataView,
    pub rivals: Vec<String>,
    pub heat: u8,
    pub watch: WatchInfo,
    /// Why a trial is not possible, or None when it is.
    pub trial_block: Option<String>,
    pub trial: Option<String>,
    pub ignored: bool,
    pub costs: Costs,
}

#[derive(Debug, Clone, Serialize)]
pub struct Costs {
    pub trial: i64,
    pub medical: i64,
    pub references: i64,
    pub trip: i64,
    pub budget_left: i64,
}

fn layer_flags(world: &World, career: &Career, p: &Player) -> [bool; 4] {
    let k = recruit::knowledge(world, career, p);
    let l = deep::LAYERS();
    let own = p.club_id == Some(career.club_id);
    let refs = career.scouting.checks.get(&p.id).and_then(|c| c.references).is_some_and(|d| d <= career.date);
    let trial = career.scouting.trials.iter().any(|t| t.player == p.id && t.done);
    let live = career.scouting.seen_live.get(&p.id).copied().unwrap_or(0) > 0;
    let connected = world.club_staff(career.club_id).filter(|s| people::is_scout(s)).any(|s| people::contacts(world, s) >= 60);
    [own || k >= l[0], own || k >= l[1] || refs || trial, own || (k >= l[2] && (live || refs)) || trial, own || refs || trial || (k >= l[3] && connected)]
}

pub fn layers(world: &World, career: &Career, p: &Player) -> Vec<Layer> {
    let f = layer_flags(world, career, p);
    let l = deep::LAYERS();
    vec![
        Layer { name: "Attributes", open: f[0], how: if f[0] { "Seen by the scouts".into() } else { format!("Scout him until knowledge reaches {}%", l[0]) } },
        Layer {
            name: "Personality",
            open: f[1],
            how: if f[1] { "From reports and references".into() } else { format!("Knowledge {}%, references or a trial", l[1]) },
        },
        Layer {
            name: "Form and states",
            open: f[2],
            how: if f[2] { "Seen up close".into() } else { format!("Knowledge {}% plus a live watch or references, or a trial", l[2]) },
        },
        Layer {
            name: "Private life",
            open: f[3],
            how: if f[3] { "Through people who know him".into() } else { "References, a trial, or a well-connected scout and very high knowledge".into() },
        },
    ]
}

// --------------------------------------------------------------- role fit

fn role_fit(world: &World, career: &Career, p: &Player) -> Vec<RoleFit> {
    use crate::tactics::roles::{rating_from, roles_for};
    let seen = recruit::seen_attributes(world, career, p);
    let tactic = super::super::sheets::club_tactic(world, career, career.club_id);
    let slots = tactic.slots();
    let mut positions = vec![p.position];
    positions.extend(p.other_positions.iter().copied());
    let squad: Vec<&Player> = world.squad(career.club_id).filter(|q| q.squad == crate::model::SquadRole::Senior).collect();
    let mut out: Vec<RoleFit> = Vec::new();
    // Roles used in the club's own tactic first.
    for (i, slot) in slots.iter().enumerate() {
        let Some(plan) = tactic.plans.get(i) else { continue };
        if !positions.contains(&slot.position) && !plan.role.fits(p.position) {
            continue;
        }
        let name = plan.role.info().name.to_string();
        if out.iter().any(|r| r.role == name) {
            continue;
        }
        let yours = squad
            .iter()
            .filter(|q| q.position == slot.position || q.other_positions.contains(&slot.position))
            .map(|q| rating_from(&q.attributes, plan.role))
            .max();
        out.push(RoleFit { role: name, rating: rating_from(&seen, plan.role), in_tactic: Some(pos_name(slot.position).into()), yours });
    }
    for pos in positions {
        for r in roles_for(pos) {
            let name = r.info().name.to_string();
            if out.iter().any(|x| x.role == name) {
                continue;
            }
            out.push(RoleFit { role: name, rating: rating_from(&seen, r), in_tactic: None, yours: None });
        }
    }
    out.sort_by(|a, b| b.in_tactic.is_some().cmp(&a.in_tactic.is_some()).then(b.rating.cmp(&a.rating)));
    out.truncate(8);
    out
}

pub fn pos_name(p: Position) -> &'static str {
    match p {
        Position::GK => "goalkeeper",
        Position::LB => "left back",
        Position::CB => "centre back",
        Position::RB => "right back",
        Position::DM => "defensive midfield",
        Position::CM => "central midfield",
        Position::LW => "left wing",
        Position::AM => "attacking midfield",
        Position::RW => "right wing",
        Position::ST => "striker",
    }
}

// -------------------------------------------------------------- character

fn references(world: &World, career: &Career, p: &Player) -> Vec<Reference> {
    let h = &p.hidden.personality;
    let mut out = Vec::new();
    // A former (or current) coach.
    let past_clubs: Vec<Id> = career.player_history.get(&p.id).map(|v| v.iter().map(|s| s.club_id).collect()).unwrap_or_default();
    let coach_club = past_clubs.iter().rev().find(|c| Some(**c) != p.club_id).copied().or(p.club_id);
    let coach = coach_club.and_then(|c| world.club_staff(c).find(|s| s.role == crate::model::StaffRole::Manager || s.role == crate::model::StaffRole::Coach));
    let coach_name = coach
        .map(|s| format!("{}, {}", s.person.full_name(), coach_club.and_then(|c| world.club(c)).map(|c| c.name.clone()).unwrap_or_default()))
        .unwrap_or_else(|| "A former coach".into());
    let pro = if h.professionalism >= 70 {
        "Never late, never cut a corner. You could set your watch by him."
    } else if h.professionalism <= 35 {
        "Talented, but you have to stay on him. He'll coast if you let him."
    } else {
        "Does what's asked. No problems with him."
    };
    out.push(Reference { who: coach_name, text: pro.into() });
    let temper = if h.temperament <= 35 {
        "He's got a short fuse: a few rows on the training ground, and the odd card he didn't need."
    } else if h.temperament >= 70 {
        "Calm under pressure. Nothing rattles him."
    } else {
        "Keeps his head most of the time."
    };
    let mate = p
        .club_id
        .and_then(|c| world.squad(c).filter(|q| q.id != p.id).max_by_key(|q| (q.hidden.personality.loyalty, q.id)))
        .map(|q| format!("{}, teammate", q.person.full_name()))
        .unwrap_or_else(|| "A former teammate".into());
    let social = if h.sociability >= 70 && h.cooperativeness >= 55 {
        "Gets on with everyone. He's the one who organises the team nights."
    } else if h.sociability >= 65 && h.cooperativeness < 45 {
        "Close to a small group and doesn't mix much beyond it. Could form a clique."
    } else if h.sociability <= 35 {
        "Quiet. Keeps himself to himself, but no trouble."
    } else {
        "Fits in fine."
    };
    out.push(Reference { who: mate, text: format!("{social} {temper}") });
    if h.ambition >= 75 {
        out.push(Reference { who: "His agent's circle".into(), text: "He wants to play at the highest level and won't stay still for long.".into() });
    }
    if h.loyalty >= 75 {
        out.push(Reference { who: "People at his club".into(), text: "Very attached to his club. Prising him away won't be easy.".into() });
    }
    out
}

fn private_life(world: &World, career: &Career, p: &Player) -> Vec<String> {
    let h = &p.hidden.personality;
    let mut out = Vec::new();
    if h.sociability >= 70 && h.impulsiveness >= 60 {
        out.push("Likes a night out, and is seen in the city most weekends.".to_string());
    }
    if h.professionalism >= 80 {
        out.push("Lives like a monk: early nights, his own chef, extra gym work.".into());
    }
    let here = p.club_id.and_then(|c| world.club(c)).map(|c| c.nation.clone()).unwrap_or_default();
    if !here.is_empty() && here != p.person.nationality && h.adaptability <= 40 {
        out.push("Homesick: he struggles being away from his family.".into());
    }
    if h.controversy >= 70 {
        out.push("Has had run-ins with the press and says too much on social media.".into());
    }
    if h.empathy >= 75 {
        out.push("Does a lot of charity work, mostly without telling anyone.".into());
    }
    if h.curiosity >= 75 {
        out.push("Studying for a degree in his spare time.".into());
    }
    let mood = career.talk.mood(p.id);
    if mood <= -20 {
        out.push("Unhappy at the moment: friends say he wants a fresh start.".into());
    }
    if out.is_empty() {
        out.push("A settled, private life. Nothing to worry about.".into());
    }
    out
}

// ---------------------------------------------------------------- medical

/// Real-world rule: a club can only run a physical medical when the player is unattached,
/// currently on trial with us, or his club has agreed transfer terms (personal terms / agreed).
pub(crate) fn physical_medical_allowed(career: &Career, p: &Player) -> bool {
    if p.club_id.is_none() || p.club_id == Some(career.club_id) {
        return true;
    }
    if career.scouting.trials.iter().any(|t| t.player == p.id && !t.done) {
        return true;
    }
    career.market.deals.iter().any(|d| {
        d.player_id == p.id
            && d.to == career.club_id
            && matches!(d.stage, crate::career::market::Stage::PersonalTerms | crate::career::market::Stage::Agreed)
    })
}

fn medical(world: &World, career: &Career, p: &Player) -> Medical {
    let checked = career.scouting.checks.get(&p.id).is_some_and(|c| c.medical.is_some()) || p.club_id == Some(career.club_id);
    let can_physical_medical = physical_medical_allowed(career, p);
    let history: Vec<(Date, String, u16)> =
        career.chronicle.injuries.iter().filter(|i| i.player_id == p.id).rev().take(8).map(|i| (i.date, i.label().to_string(), i.days)).collect();
    let active_days = career.players.get(&p.id).map(|s| s.injury_days).unwrap_or(0);
    let career_days: u32 = career.chronicle.injuries.iter().filter(|i| i.player_id == p.id).map(|i| u32::from(i.days)).sum();
    let injured_days = career_days.max(u32::from(active_days)).min(u32::from(u16::MAX)) as u16;
    let k = recruit::knowledge(world, career, p);
    let prone = p.hidden.injury_proneness;
    let long = history.iter().filter(|h| h.2 >= 28).count();
    let (risk, summary) = if checked {
        match prone {
            0..=30 => ("Low", "The doctors found nothing to worry about."),
            31..=60 => ("Moderate", "A normal record. Manage his workload and he'll be fine."),
            _ => ("High", "The doctors are worried: he breaks down too often. Think hard before paying a big fee."),
        }
    } else if k >= recruit::KNOWN() {
        match prone {
            0..=35 => ("Low", "The scouts haven't seen him miss many games."),
            36..=65 => (
                "Unknown",
                if can_physical_medical {
                    "Nothing obvious. A physical medical would tell us more."
                } else {
                    "Nothing obvious. An injury-record review would tell us more before we make a bid."
                },
            ),
            _ => (
                "Moderate",
                if can_physical_medical {
                    "He seems to pick up knocks. A physical medical is a good idea."
                } else {
                    "He seems to pick up knocks. Ask the medical team to review his injury history."
                },
            ),
        }
    } else if can_physical_medical {
        ("Unknown", "Ask the medical team for a physical medical to find out more.")
    } else {
        ("Unknown", "Ask the medical team to review his injury records and match workload.")
    };
    let mut summary = summary.to_string();
    if long >= 2 {
        summary.push_str(&format!(" {long} long injuries on record."));
    }
    if active_days > 0 {
        summary.push_str(&format!(" Injured now: about {active_days} more days."));
    }
    let _ = world;
    Medical { checked, can_physical_medical, risk: risk.into(), summary, history, injured_days }
}

// ------------------------------------------------------------ adaptation

fn adaptation(world: &World, career: &Career, p: &Player, personality_known: bool) -> Adaptation {
    let home = super::home_nation(world, career);
    let h = &p.hidden.personality;
    let age = world.age(&p.person);
    let mut lines = Vec::new();
    let mut c: f64;
    let plays_here = p.club_id.and_then(|c| world.club(c)).is_some_and(|c| c.nation == home);
    if plays_here || p.person.nationality == home {
        c = 85.0;
        lines.push(if p.person.nationality == home {
            "Plays in his own country: no move abroad.".to_string()
        } else {
            "Already plays in our league.".to_string()
        });
    } else {
        c = 45.0;
        let lang = crate::attrs::native_language(&home);
        match p.languages.iter().find(|l| l.name == lang) {
            Some(l) if l.level >= 60 => {
                c += 15.0;
                lines.push(format!("Speaks {lang} well."));
            }
            Some(_) => {
                c += 5.0;
                lines.push(format!("Has some {lang}."));
            }
            None => {
                c -= 8.0;
                lines.push(format!("Speaks no {lang}: he'd need lessons."));
            }
        }
        if age <= 19 {
            c -= 10.0;
            lines.push("Very young to move abroad alone.".into());
        } else if age >= 31 {
            c -= 5.0;
            lines.push("Set in his ways at his age.".into());
        }
    }
    if personality_known {
        c += (f64::from(h.adaptability) - 50.0) * 0.4;
        if h.adaptability >= 70 {
            lines.push("Adapts easily to new places.".into());
        } else if h.adaptability <= 35 {
            lines.push("Finds change hard.".into());
        }
        if h.professionalism >= 70 {
            c += 4.0;
        }
    } else {
        lines.push("Scout his character further to judge how well he adapts to change.".into());
    }
    let chance = c.clamp(5.0, 98.0).round() as u8;
    let verdict = match chance {
        80.. => "Should settle straight away",
        60..=79 => "Likely to settle within a few months",
        40..=59 => "Could take time to settle",
        _ => "A real risk of not settling",
    };
    Adaptation { chance, verdict: verdict.into(), lines }
}

// ------------------------------------------------------------ projection

fn projection(world: &World, career: &Career, p: &Player, head: Option<&Opinion>, personality_known: bool) -> Vec<Projection> {
    let k_u8 = recruit::knowledge(world, career, p);
    let own = p.club_id == Some(career.club_id);
    if !own && k_u8 < recruit::GRADED() && head.is_none() {
        return Vec::new();
    }
    let age = world.age(&p.person);
    let (lo, hi, pot) = recruit::estimate(world, career, p);
    let now = (f64::from(lo) + f64::from(hi)) / 2.0;
    let pot_mid = match (head, pot) {
        (Some(o), _) => f64::from(o.potential),
        (None, Some((a, b))) => (f64::from(a) + f64::from(b)) / 2.0,
        (None, None) => now + if age <= 23 { 4.0 } else { 0.0 },
    };
    let k = f64::from(k_u8);
    let seen = f64::from(career.scouting.seen_live.get(&p.id).copied().unwrap_or(0).min(4));
    let unsure = (1.0 - k / 130.0) * (1.0 - seen * 0.08);
    let pos_shift = crate::career::training::position_peak_offset(p.position);
    let (grow_shift, decl_shift) = if personality_known {
        let (_, g, d) = crate::career::training::curve_offsets(p.hidden.development_curve.effective(p.id));
        (g, d)
    } else {
        (0, 0)
    };
    let decline_start = (30 + pos_shift + decl_shift).clamp(27, 37) as u32;
    let grow_cap = (28 + grow_shift + (pos_shift / 2)).clamp(24, 31) as u32;
    let year = career.season.year;
    (0..=3)
        .map(|y| {
            let a = age + y;
            let share = if age > grow_cap {
                0.0
            } else {
                match age {
                    0..=18 => [0.0, 0.35, 0.6, 0.8][y as usize],
                    19..=21 => [0.0, 0.3, 0.55, 0.75][y as usize],
                    22..=24 => [0.0, 0.3, 0.5, 0.65][y as usize],
                    _ => [0.0, 0.25, 0.45, 0.55][y as usize],
                }
            };
            let decline = if a >= decline_start { f64::from(a - decline_start + 1) * 1.3 } else { 0.0 };
            let mid = now + (pot_mid - now).max(0.0) * share - decline;
            let spread = (f64::from(hi - lo) / 2.0 + 1.0 + f64::from(y) * 2.5) * unsure + 1.0;
            Projection {
                year: year + y as i32,
                age: a,
                lo: (mid - spread).clamp(1.0, 99.0).round() as u8,
                mid: mid.clamp(1.0, 99.0).round() as u8,
                hi: (mid + spread).clamp(1.0, 99.0).round() as u8,
            }
        })
        .collect()
}

fn price_trend(world: &World, career: &Career, p: &Player, samples: &[(Date, i64)]) -> String {
    let age = world.age(&p.person);
    let contract = p.contract.as_ref().map(|c| career.date.days_until(c.expires) / 30).unwrap_or(0);
    let moved = match (samples.first(), samples.last()) {
        (Some(a), Some(b)) if samples.len() >= 2 && a.1 > 0 => (b.1 - a.1) as f64 / a.1 as f64,
        _ => 0.0,
    };
    let mut parts = Vec::new();
    if moved > 0.08 {
        parts.push(format!("Up {:.0}% since we started following him.", moved * 100.0));
    } else if moved < -0.08 {
        parts.push(format!("Down {:.0}% since we started following him.", -moved * 100.0));
    }
    parts.push(
        if age <= 22 {
            "Young and improving: likely to keep rising. Buy early."
        } else if age >= 29 {
            "Past the age where prices rise: it should fall from here."
        } else {
            "At the age where prices hold steady."
        }
        .into(),
    );
    if p.club_id.is_some() && contract <= 12 {
        parts.push(format!("Contract ends in {contract} months: his club will have to sell cheap or lose him for nothing."));
    }
    let heat = career.scouting.heat.get(&p.id).filter(|h| h.1 >= career.date).map(|h| h.0).unwrap_or(0);
    if heat > 0 {
        parts.push(format!("Press talk has pushed the asking price up about {:.0}%.", f64::from(heat) * ti::HEAT_PRICE() * 100.0));
    }
    parts.join(" ")
}

// ------------------------------------------------------------- analyst data

pub fn group(p: Position) -> &'static str {
    match p {
        Position::GK => "Goalkeepers",
        Position::CB | Position::LB | Position::RB => "Defenders",
        Position::DM | Position::CM | Position::AM => "Midfielders",
        Position::LW | Position::RW | Position::ST => "Forwards",
    }
}

/// Per-90 numbers, from the season's real stats where he has played, and
/// from `attrs` (the club's seen attributes in fog-of-war views) for the rest.
pub fn metrics_of(career: &Career, p: &Player) -> (u32, u16, Vec<(&'static str, &'static str, f64, bool)>) {
    metrics_with_attrs(career, p, &p.attributes)
}

fn metrics_with_attrs(career: &Career, p: &Player, a: &Attributes) -> (u32, u16, Vec<(&'static str, &'static str, f64, bool)>) {
    let lines: Vec<&super::super::StatLine> = career.season.stats.values().filter_map(|m| m.get(&p.id)).collect();
    let minutes: u32 = lines.iter().map(|l| l.minutes).sum();
    let apps: u16 = lines.iter().map(|l| l.apps).sum();
    let goals: f64 = lines.iter().map(|l| f64::from(l.goals)).sum();
    let assists: f64 = lines.iter().map(|l| f64::from(l.assists)).sum();
    let rating: f64 = lines.iter().map(|l| f64::from(l.rating_sum)).sum();
    let per90 = |v: f64| if minutes >= 90 { v * 90.0 / f64::from(minutes) } else { 0.0 };
    let w = (f64::from(minutes) / 900.0).min(1.0);
    let f = |x: u8| f64::from(x) / 100.0;
    let noise = 0.92 + (hash_str(&format!("data-{}", p.id)) % 160) as f64 / 1000.0;
    let (att, crt, def) = match p.position {
        Position::ST => (1.0, 0.5, 0.15),
        Position::LW | Position::RW => (0.6, 0.9, 0.25),
        Position::AM => (0.45, 1.0, 0.3),
        Position::CM => (0.2, 0.7, 0.6),
        Position::DM => (0.08, 0.45, 0.95),
        Position::LB | Position::RB => (0.06, 0.55, 0.9),
        Position::CB => (0.05, 0.15, 1.0),
        Position::GK => (0.0, 0.02, 0.1),
    };
    let xg_shape = (f(a.finishing) * 0.45 + f(a.off_ball) * 0.3 + f(a.composure) * 0.25) * 0.55 * att * noise;
    let xg = xg_shape * (1.0 - w) + per90(goals) * 0.85 * w + xg_shape * 0.15 * w;
    let xa = (f(a.vision) * 0.5 + f(a.passing) * 0.3 + f(a.crossing) * 0.2) * 0.32 * crt * noise * (1.0 - w) + per90(assists) * w;
    let mut out = vec![
        ("goals", "Goals", per90(goals), true),
        ("xg", "Expected goals (xG)", xg, true),
        ("shots", "Shots", xg * 7.5 + 0.2 * att, true),
        ("assists", "Assists", per90(assists), true),
        ("xa", "Expected assists (xA)", xa, true),
        ("key_passes", "Key passes", (f(a.vision) * 0.6 + f(a.passing) * 0.4) * 2.4 * crt * noise, true),
        ("pass_pct", "Pass completion %", (60.0 + f(a.passing) * 20.0 + f(a.decisions) * 8.0 + f(a.composure) * 6.0 - att * 6.0) * (0.97 + noise * 0.03), true),
        ("progressive", "Progressive passes", (f(a.vision) * 0.5 + f(a.passing) * 0.5) * 6.0 * (0.4 + crt * 0.6) * noise, true),
        ("dribbles", "Dribbles completed", (f(a.dribbling) * 0.6 + f(a.agility) * 0.2 + f(a.flair) * 0.2) * 3.2 * (0.3 + att * 0.4 + crt * 0.3) * noise, true),
        (
            "tackles",
            "Tackles and interceptions",
            (f(a.tackling) * 0.5 + f(a.anticipation.max(a.positioning)) * 0.3 + f(a.positioning) * 0.2) * 5.0 * def * noise,
            true,
        ),
        ("pressures", "Pressures", (f(a.work_rate) * 0.5 + f(a.stamina) * 0.3 + f(a.aggression) * 0.2) * 22.0 * (0.5 + def * 0.3 + att * 0.2) * noise, true),
        ("aerials", "Aerial duels won %", (30.0 + f(a.heading) * 25.0 + f(a.jumping) * 20.0 + f(a.strength) * 10.0) * (0.97 + noise * 0.03), true),
    ];
    if p.position == Position::GK {
        out = vec![
            ("save_pct", "Save %", (55.0 + f(a.reflexes) * 15.0 + f(a.gk_positioning) * 10.0 + f(a.one_on_ones) * 5.0) * (0.97 + noise * 0.03), true),
            ("claims", "Crosses claimed", (f(a.aerial_reach) * 0.5 + f(a.command_of_area) * 0.5) * 2.5 * noise, true),
            ("sweeper", "Sweeper actions", f(a.rushing_out) * 1.8 * noise, true),
            ("pass_pct", "Pass completion %", (50.0 + f(a.kicking) * 20.0 + f(a.passing) * 15.0) * (0.97 + noise * 0.03), true),
        ];
    }
    if apps > 0 {
        out.push(("rating", "Average rating", rating / f64::from(apps), true));
    }
    (minutes, apps, out)
}

fn data(world: &World, career: &Career, p: &Player) -> DataView {
    let comp = p.club_id.and_then(|c| world.club(c)).and_then(|c| world.competition(c.competition_id)).map(|c| (c.id, c.name.clone()));
    let available = p.club_id == Some(career.club_id) || comp.as_ref().is_some_and(|(id, _)| network::has_pack(world, career, *id));
    let ctx = recruit::EstimateCtx::new(world, career);
    let seen_p = ctx.seen_attributes_with(p, ctx.knowledge(career, p));
    let (minutes, apps, raw) = metrics_with_attrs(career, p, &seen_p);
    let g = group(p.position);
    let mut metrics = Vec::new();
    if available {
        let peers: Vec<Vec<f64>> = match &comp {
            Some((cid, _)) => world
                .players
                .iter()
                .filter(|q| group(q.position) == g && q.club_id.and_then(|c| world.club(c)).is_some_and(|c| c.competition_id == *cid))
                .map(|q| {
                    let seen_q = ctx.seen_attributes_with(q, ctx.knowledge(career, q));
                    metrics_with_attrs(career, q, &seen_q).2.into_iter().map(|m| m.2).collect()
                })
                .collect(),
            None => vec![],
        };
        for (i, (key, label, v, up)) in raw.into_iter().enumerate() {
            let col: Vec<f64> = peers.iter().filter_map(|r| r.get(i).copied()).collect();
            let below = col.iter().filter(|x| if up { **x < v } else { **x > v }).count();
            let pct = if col.is_empty() { 50 } else { (below * 100 / col.len()).min(99) as u8 };
            let text = if label.ends_with('%') {
                format!("{v:.0}%")
            } else if key == "rating" {
                format!("{v:.2}")
            } else {
                format!("{v:.2}")
            };
            metrics.push(Metric { key, label, value: v, text, pct });
        }
    }
    DataView { competition: comp, available, pack_price: network::pack_price(world, career), group: g, minutes, apps, metrics }
}

// ------------------------------------------------------------------ build

fn watch_info(world: &World, career: &Career, p: &Player) -> WatchInfo {
    let today = career.date;
    let next = p.club_id.filter(|c| *c != career.club_id).and_then(|club| {
        career
            .season
            .fixtures
            .iter()
            .filter(|f| (f.home == club || f.away == club) && f.result.is_none() && f.date > today && today.days_until(f.date) <= deep::WATCH_AHEAD())
            .filter(|f| f.home != career.club_id && f.away != career.club_id)
            .min_by_key(|f| f.date)
            .map(|f| {
                let opp = if f.home == club { f.away } else { f.home };
                let venue = if f.home == club { "at home" } else { "away" };
                format!("{} {venue} to {}", crate::talk::day_text(f.date), world.club(opp).map(|c| c.name.clone()).unwrap_or_default())
            })
    });
    let name = |w: Watcher| match w {
        Watcher::Me => "You".to_string(),
        Watcher::Scout { id } => world.staff.iter().find(|s| s.id == id).map(|s| s.person.full_name()).unwrap_or_default(),
        Watcher::Together { id } => format!("You and {}", world.staff.iter().find(|s| s.id == id).map(|s| s.person.full_name()).unwrap_or_default()),
    };
    WatchInfo {
        next_match: next,
        booked: career
            .scouting
            .watches
            .iter()
            .find(|w| w.player == p.id && !w.done)
            .map(|w| format!("{} on {}", name(w.watcher), crate::talk::day_text(w.date))),
        past: career
            .scouting
            .watches
            .iter()
            .filter(|w| w.player == p.id && w.done)
            .map(|w| format!("{}: {}", crate::talk::day_text(w.date), w.outcome))
            .collect(),
        seen_live: career.scouting.seen_live.get(&p.id).copied().unwrap_or(0),
        trip_cost: super::tune::money::TRIP()[tier(world, career)],
    }
}

pub(crate) fn trial_block(world: &World, career: &Career, p: &Player) -> Option<String> {
    if career.scouting.trials.iter().any(|t| t.player == p.id && !t.done) {
        return Some("He is on trial now.".into());
    }
    let Some(c) = p.club_id else { return None };
    if c == career.club_id {
        return Some("He already plays for you.".into());
    }
    let theirs = world.club(c)?;
    let mine = world.club(career.club_id)?;
    let fringe = super::market::role_at(world, c, p) >= super::market::Role::Backup || p.squad == crate::model::SquadRole::Youth;
    if theirs.reputation > mine.reputation || !fringe {
        return Some(format!("{} won't release a first-team player for a trial.", theirs.name));
    }
    None
}

pub fn deep(world: &World, career: &Career, player_id: Id) -> Result<DeepReport, String> {
    let mut base = recruit::full_report(world, career, player_id)?;
    let p = world.player(player_id).ok_or("unknown player")?;
    let flags = layer_flags(world, career, p);
    let head = opinion::headline(career, player_id).cloned();
    if let Some(o) = &head {
        base.row.current_stars = o.now;
        base.row.potential_stars = o.later;
    }
    let opinions: Vec<OpinionView> = opinion::of(career, player_id).into_iter().map(|o| opinion_view(career, o)).collect();
    let mut tags: Vec<&'static str> = Vec::new();
    for o in career.scouting.opinions.iter().filter(|o| o.player == player_id) {
        for t in &o.tags {
            if !tags.contains(&t.label()) && *t != Tag::Focus {
                tags.push(t.label());
            }
        }
    }
    let refs_ready = career.scouting.checks.get(&player_id).and_then(|c| c.references);
    let references_status = match refs_ready {
        Some(d) if d <= career.date => "In".to_string(),
        Some(d) => format!("Due {}", crate::talk::day_text(d)),
        None => "Not asked".into(),
    };
    let samples = career.scouting.prices.get(&player_id).cloned().unwrap_or_default();
    let states = if flags[2] { crate::career::pds::view::player(world, career, player_id).map(|v| v.states).unwrap_or_default() } else { vec![] };
    let t = tier(world, career);
    Ok(DeepReport {
        headline: head.as_ref().map(|o| opinion_view(career, o)),
        disagree: opinion::disagree(career, player_id),
        confidence: head.as_ref().map(|o| o.confidence).unwrap_or_else(|| opinion::confidence(world, career, None, p, false)),
        report_age_days: head.as_ref().map(|o| o.date.days_until(career.date)),
        rec: head.as_ref().map(|o| o.rec),
        rec_label: head.as_ref().map(|o| o.rec.label()),
        opinions,
        tags,
        layers: layers(world, career, p),
        role_fit: if flags[0] { role_fit(world, career, p) } else { vec![] },
        references: if refs_ready.is_some_and(|d| d <= career.date) || p.club_id == Some(career.club_id) { references(world, career, p) } else { vec![] },
        references_status,
        private_life: if flags[3] { private_life(world, career, p) } else { vec![] },
        states,
        medical: medical(world, career, p),
        adaptation: adaptation(world, career, p, flags[1]),
        projection: projection(world, career, p, head.as_ref(), flags[1]),
        price_trend: price_trend(world, career, p, &samples),
        prices: samples,
        data: data(world, career, p),
        rivals: career
            .scouting
            .rivals
            .get(&player_id)
            .map(|l| l.iter().filter_map(|r| world.club(r.club).map(|c| c.name.clone())).collect())
            .unwrap_or_default(),
        heat: career.scouting.heat.get(&player_id).filter(|h| h.1 >= career.date).map(|h| h.0).unwrap_or(0),
        watch: watch_info(world, career, p),
        trial_block: trial_block(world, career, p),
        trial: career.scouting.trials.iter().rev().find(|t| t.player == player_id).map(|t| {
            if t.done {
                t.verdict.clone()
            } else {
                format!("On trial until {}", crate::talk::day_text(t.end))
            }
        }),
        ignored: career.scouting.ignored.contains(&player_id),
        costs: Costs {
            trial: super::tune::money::TRIAL()[t],
            medical: super::tune::money::MEDICAL()[t],
            references: super::tune::money::REFERENCES()[t],
            trip: super::tune::money::TRIP()[t],
            budget_left: network::left(career),
        },
        base,
    })
}

// ---------------------------------------------------------- similar players

#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SimilarMode {
    Any,
    Cheaper,
    Younger,
}

/// Players most like this one (by what the club can see of them).
pub fn similar(world: &World, career: &Career, player_id: Id, mode: SimilarMode) -> Result<Vec<recruit::ReportRow>, String> {
    let p = world.player(player_id).ok_or("unknown player")?;
    let age = world.age(&p.person);
    let value = p.value;
    let keeper = p.position == Position::GK;
    let names = Attributes::NAMES;
    let mask: Vec<bool> = names.iter().map(|n| Attributes::is_goalkeeping(n) == keeper).collect();
    let masked_norm = |v: &[u8]| {
        v.iter()
            .zip(mask.iter())
            .filter(|(_, m)| **m)
            .map(|(x, _)| f64::from(*x) * f64::from(*x))
            .sum::<f64>()
            .sqrt()
            .max(1.0)
    };
    crate::model::squad_index::with(world, || {
        let ctx = recruit::EstimateCtx::new(world, career);
        let pk = ctx.knowledge(career, p);
        let me = ctx.seen_attributes_with(p, pk).values();
        let nm = masked_norm(&me);
        let (p_lo, p_hi, _) = ctx.estimate_with(world, p, pk);
        let p_est = (f64::from(p_lo) + f64::from(p_hi)) / 2.0;
        let mut scored: Vec<(f64, &Player)> = world
            .players
            .iter()
            .filter(|q| q.id != player_id && q.club_id != Some(career.club_id))
            .filter(|q| q.position == p.position || q.other_positions.contains(&p.position))
            .filter(|q| match mode {
                SimilarMode::Any => true,
                SimilarMode::Cheaper => q.value < value,
                SimilarMode::Younger => world.age(&q.person) < age,
            })
            .filter_map(|q| {
                let k = ctx.knowledge(career, q);
                if k < 10 {
                    return None;
                }
                let v = ctx.seen_attributes_with(q, k).values();
                let dot: f64 = me.iter().zip(v.iter()).zip(mask.iter()).filter(|(_, m)| **m).map(|((a, b), _)| f64::from(*a) * f64::from(*b)).sum();
                let (q_lo, q_hi, _) = ctx.estimate_with(world, q, k);
                let q_est = (f64::from(q_lo) + f64::from(q_hi)) / 2.0;
                let level_gap = (q_est - p_est).abs() / 100.0;
                Some((dot / (nm * masked_norm(&v)) - level_gap * 0.5, q))
            })
            .collect();
        scored.sort_by(|a, b| b.0.partial_cmp(&a.0).unwrap_or(std::cmp::Ordering::Equal).then(a.1.id.cmp(&b.1.id)));
        Ok(scored.into_iter().take(15).map(|(_, q)| ctx.report_row(world, career, q)).collect())
    })
}

// ---------------------------------------------------------------- compare

#[derive(Debug, Clone, Serialize)]
pub struct CompareRow {
    pub row: recruit::ReportRow,
    pub own: bool,
    /// Attributes as the club sees them (range middles when unsure).
    pub attributes: Vec<(String, u8, bool)>,
    pub rec: Option<&'static str>,
    pub wage: i64,
    pub minutes: u32,
    pub apps: u16,
    pub goals: u16,
    pub assists: u16,
}

/// Players side by side, with your best player in the first one's position.
pub fn compare(world: &World, career: &Career, ids: &[Id]) -> Result<Vec<CompareRow>, String> {
    crate::model::squad_index::with(world, || {
        let ctx = recruit::EstimateCtx::new(world, career);
        let mut list: Vec<Id> = ids.iter().copied().take(4).collect();
        let first = list.first().and_then(|id| world.player(*id)).ok_or("pick a player")?;
        if first.club_id != Some(career.club_id) {
            if let Some(mine) = world.squad(career.club_id).filter(|q| q.position == first.position).max_by_key(|q| (q.ability, q.id)) {
                if !list.contains(&mine.id) {
                    list.push(mine.id);
                }
            }
        }
        let names = Attributes::NAMES;
        let mut out = Vec::new();
        for id in list {
            let Some(p) = world.player(id) else { continue };
            let keeper = p.position == Position::GK;
            let k = ctx.knowledge(career, p);
            let seen = ctx.seen_attributes_with(p, k).values();
            let exact = k >= recruit::KNOWN();
            let attributes = names
                .iter()
                .zip(seen.iter())
                .filter(|(n, _)| Attributes::is_goalkeeping(n) == keeper && **n != "eccentricity" && **n != "tendency_to_punch")
                .map(|(n, v)| (n.to_string(), *v, exact))
                .take(if keeper { 12 } else { 34 })
                .collect();
            let lines: Vec<&super::super::StatLine> = career.season.stats.values().filter_map(|m| m.get(&id)).collect();
            let head = opinion::headline(career, id);
            let mut row = ctx.report_row(world, career, p);
            if let Some(o) = head {
                row.current_stars = o.now;
                row.potential_stars = o.later;
            }
            out.push(CompareRow {
                row,
                own: p.club_id == Some(career.club_id),
                attributes,
                rec: head.map(|o| o.rec.label()),
                wage: p.contract.as_ref().map(|c| c.wage_weekly).unwrap_or(0),
                minutes: lines.iter().map(|l| l.minutes).sum(),
                apps: lines.iter().map(|l| l.apps).sum(),
                goals: lines.iter().map(|l| l.goals).sum(),
                assists: lines.iter().map(|l| l.assists).sum(),
            });
        }
        Ok(out)
    })
}

/// Players whose contracts end within six months (and free agents), best
/// fits first (filtered and ranked strictly by what the club knows).
pub fn radar(world: &World, career: &Career) -> Vec<recruit::ReportRow> {
    crate::model::squad_index::with(world, || {
        let ctx = recruit::EstimateCtx::new(world, career);
        let today = career.date;
        let lvl = ctx.squad_level;
        let ignored: std::collections::HashSet<Id> = career.scouting.ignored.iter().copied().collect();
        let mut v: Vec<(u8, u16, &Player)> = world
            .players
            .iter()
            .filter(|p| p.club_id != Some(career.club_id) && !ignored.contains(&p.id))
            .filter(|p| p.contract.as_ref().is_none_or(|c| today.days_until(c.expires) <= 183) && p.loan.is_none())
            .filter_map(|p| {
                let k = ctx.knowledge(career, p);
                if k < 10 {
                    return None;
                }
                let (lo, hi, pot) = ctx.estimate_with(world, p, k);
                let est_now = (f64::from(lo) + f64::from(hi)) / 2.0;
                let est_pot = pot.map(|(a, b)| (f64::from(a) + f64::from(b)) / 2.0);
                let fits = est_now >= lvl - 10.0 || (world.age(&p.person) <= 21 && est_pot.is_some_and(|ep| ep >= lvl - 2.0));
                fits.then_some((k, u16::from(lo) + u16::from(hi), p))
            })
            .collect();
        v.sort_unstable_by_key(|(k, est2, p)| std::cmp::Reverse((u16::from(*k) / 20, *est2, p.id)));
        let mut rows: Vec<recruit::ReportRow> = v.into_iter().take(120).map(|(_, _, p)| ctx.report_row(world, career, p)).collect();
        rows.sort_by(|a, b| (b.current_stars + b.potential_stars).cmp(&(a.current_stars + a.potential_stars)).then(a.player.id.cmp(&b.player.id)));
        rows.truncate(60);
        rows
    })
}
