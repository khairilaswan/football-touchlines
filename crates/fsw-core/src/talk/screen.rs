//! Conversation screen cues & live board collaboration.
//!
//! Lets NPCs pull up a relevant screen, profile, or side-by-side comparison
//! during a conversation (both AI-led via `changes.show_screen` and classic
//! rule-based triggers), while keeping each role restricted to screens they
//! would realistically have access to.
//!
//! Also supports the reverse direction: summarizing what the manager is
//! currently looking at (including live Tactics/Training edits made while the
//! chat is docked side-by-side, or a Player Compare / KickFeed / Data Hub view
//! the manager explicitly shows to the NPC).

use serde::{Deserialize, Serialize};

use super::chat::{Approach, Conversation, Kind};
use super::comms::Method;
use super::mentions::MentionKind;
use crate::career::agenda;
use crate::career::Career;
use crate::model::{Id, Player, Position, StaffRole, World};
use crate::tactics::{Role, Slot, SlotPlan, Tactic};

/// A screen, profile, or comparison that an NPC (or manager) puts up during a talk.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct ScreenCue {
    /// Canonical target key understood by the career shell:
    /// - Career tab/sub-tab keys: `"tactics"`, `"page:prep"`, `"training"`,
    ///   `"page:medical"`, `"an:opposition"`, `"recruitment"`, `"page:finances"`,
    ///   `"kickfeed"`, `"dynamics"`, `"academy"`, `"board"`, `"facilities"`, etc.
    /// - Entity / spotlight targets: `"player:<id>"`, `"club:<id>"`,
    ///   `"compare:<idA>:<idB>"`.
    pub target: String,
    /// Short human-friendly label for the UI card & dock header.
    pub label: String,
    /// Optional 1-line caption explaining why it was pulled up.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reason: Option<String>,
    /// True when the UI may auto-dock & open the screen (face-to-face / meetings);
    /// false when it should appear only as a clickable card (phone, press, or manager-shown badge).
    #[serde(default)]
    pub auto: bool,
}

/// Live transfer or loan offer currently being edited in the Transfer Room beside a docked chat.
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq, Eq)]
pub struct OfferDraft {
    #[serde(default)]
    pub loan: bool,
    #[serde(default)]
    pub fee: i64,
    #[serde(default = "default_one")]
    pub installments: u8,
    #[serde(default)]
    pub sell_on_pct: u8,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub buy_back_fee: Option<i64>,
    #[serde(default)]
    pub loan_wage_pct: u8,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub option_to_buy: Option<i64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub mandatory_buy: Option<i64>,
}

fn default_one() -> u8 {
    1
}

impl OfferDraft {
    pub fn describe(&self) -> String {
        if self.loan {
            let mut parts = vec![format!("loan ({}% wage", self.loan_wage_pct)];
            if self.fee > 0 {
                parts.push(format!("{} fee", fmt_money_brief(self.fee)));
            }
            let mut out = format!("{})", parts.join(", "));
            if let Some(opt) = self.option_to_buy.filter(|&x| x > 0) {
                out.push_str(&format!(", {} buy option", fmt_money_brief(opt)));
            }
            if let Some(mb) = self.mandatory_buy.filter(|&x| x > 0) {
                out.push_str(&format!(", {} obligation to buy", fmt_money_brief(mb)));
            }
            out
        } else {
            let mut parts = vec![fmt_money_brief(self.fee)];
            if self.installments > 1 {
                parts.push(format!("{} yearly instalments", self.installments));
            } else {
                parts.push("1 upfront payment".into());
            }
            if self.sell_on_pct > 0 {
                parts.push(format!("{}% sell-on", self.sell_on_pct));
            }
            if let Some(bb) = self.buy_back_fee.filter(|&x| x > 0) {
                parts.push(format!("{} buy-back", fmt_money_brief(bb)));
            }
            parts.join(", ")
        }
    }
}

fn fmt_money_brief(n: i64) -> String {
    let a = n.abs();
    let sign = if n < 0 { "-" } else { "" };
    if a >= 1_000_000 {
        format!("{sign}£{:.1}m", a as f64 / 1_000_000.0)
    } else if a >= 1_000 {
        format!("{sign}£{}k", (a as f64 / 1_000.0).round() as i64)
    } else {
        format!("{sign}£{a}")
    }
}

/// Snapshot of an open Transfer Room offer draft & live deal state taken between
/// turns so docked conversations notice live bid tweaks immediately.
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq, Eq)]
pub struct DealSnapshot {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub prospect_id: Option<Id>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub offer_draft: Option<OfferDraft>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub deal_stage: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub deal_fee: Option<i64>,
}

impl DealSnapshot {
    pub fn capture(career: &Career, ctx: Option<&ScreenContext>) -> Option<Self> {
        let pid = ctx.and_then(|c| c.prospect_id)?;
        let live = career.market.deals.iter().find(|d| d.player_id == pid && d.open());
        Some(DealSnapshot {
            prospect_id: Some(pid),
            offer_draft: ctx.and_then(|c| c.offer_draft.clone()),
            deal_stage: live.map(|d| format!("{:?}", d.stage)),
            deal_fee: live.map(|d| d.offer.fee),
        })
    }

    pub fn diff(&self, prev: &DealSnapshot, world: &World) -> Option<String> {
        let pid = self.prospect_id?;
        if prev.prospect_id != Some(pid) {
            return None;
        }
        let pname = world.player(pid).map(|p| p.person.full_name()).unwrap_or_else(|| format!("#{pid}"));
        let mut parts: Vec<String> = Vec::new();
        if let (Some(a), Some(b)) = (&prev.offer_draft, &self.offer_draft) {
            if a.loan != b.loan {
                parts.push(format!("switched offer to {}", b.describe()));
            } else if a != b {
                if a.fee != b.fee {
                    parts.push(format!("fee {} -> {}", fmt_money_brief(a.fee), fmt_money_brief(b.fee)));
                }
                if !b.loan && a.installments != b.installments {
                    parts.push(format!("instalments {} -> {}", a.installments, b.installments));
                }
                if !b.loan && a.sell_on_pct != b.sell_on_pct {
                    parts.push(format!("sell-on {}% -> {}%", a.sell_on_pct, b.sell_on_pct));
                }
                if !b.loan && a.buy_back_fee != b.buy_back_fee {
                    parts.push(format!(
                        "buy-back {} -> {}",
                        a.buy_back_fee.map(fmt_money_brief).unwrap_or_else(|| "none".into()),
                        b.buy_back_fee.map(fmt_money_brief).unwrap_or_else(|| "none".into())
                    ));
                }
                if b.loan && a.loan_wage_pct != b.loan_wage_pct {
                    parts.push(format!("loan wage share {}% -> {}%", a.loan_wage_pct, b.loan_wage_pct));
                }
                if b.loan && a.option_to_buy != b.option_to_buy {
                    parts.push(format!(
                        "buy option {} -> {}",
                        a.option_to_buy.map(fmt_money_brief).unwrap_or_else(|| "none".into()),
                        b.option_to_buy.map(fmt_money_brief).unwrap_or_else(|| "none".into())
                    ));
                }
            }
        } else if prev.offer_draft.is_none() {
            if let Some(b) = &self.offer_draft {
                parts.push(format!("opened offer draft ({})", b.describe()));
            }
        }
        if prev.deal_stage != self.deal_stage || prev.deal_fee != self.deal_fee {
            if let (Some(st), Some(f)) = (&self.deal_stage, self.deal_fee) {
                parts.push(format!("live deal updated ({st}, {})", fmt_money_brief(f)));
            }
        }
        (!parts.is_empty()).then(|| format!("{pname}: {}", parts.join("; ")))
    }
}

/// What the manager currently has open beside (or behind) the conversation window.
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq, Eq)]
pub struct ScreenContext {
    /// Current career tab key (e.g. `"tactics"`, `"training"`, `"page:medical"`).
    #[serde(default)]
    pub screen: String,
    /// Open player profile overlay, if any.
    #[serde(default)]
    pub player_id: Option<Id>,
    /// Open club page overlay, if any.
    #[serde(default)]
    pub club_id: Option<Id>,
    /// Open player comparison dialog pair, if any.
    #[serde(default)]
    pub compare_a: Option<Id>,
    #[serde(default)]
    pub compare_b: Option<Id>,
    /// Open Transfer Room / ProspectDialog target player, if any.
    #[serde(default)]
    pub prospect_id: Option<Id>,
    /// Live transfer/loan offer draft currently being edited in ProspectDialog, if any.
    #[serde(default)]
    pub offer_draft: Option<OfferDraft>,
    /// True when the manager explicitly clicked "Show this to [NPC]" for this turn.
    #[serde(default)]
    pub user_showing: bool,
    /// Optional match-film moment attached from Coach's Tape or the 2D Telestrator.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub film_moment: Option<super::film::FilmMomentRef>,
    /// Currently selected / focused slot index (0..11) on the Tactics pitch, if any.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub focused_slot: Option<usize>,
}

const PITCH_SPOTS: [(&str, Position, f32, f32); 25] = [
    ("GK", Position::GK, 0.04, 0.50),
    ("LB", Position::LB, 0.22, 0.10),
    ("LCB", Position::CB, 0.20, 0.30),
    ("CB", Position::CB, 0.20, 0.50),
    ("RCB", Position::CB, 0.20, 0.70),
    ("RB", Position::RB, 0.22, 0.90),
    ("LWB", Position::LB, 0.35, 0.10),
    ("LDM", Position::DM, 0.33, 0.30),
    ("CDM", Position::DM, 0.33, 0.50),
    ("RDM", Position::DM, 0.33, 0.70),
    ("RWB", Position::RB, 0.35, 0.90),
    ("LM", Position::LW, 0.45, 0.10),
    ("LCM", Position::CM, 0.43, 0.30),
    ("CM", Position::CM, 0.43, 0.50),
    ("RCM", Position::CM, 0.43, 0.70),
    ("RM", Position::RW, 0.45, 0.90),
    ("LW", Position::LW, 0.58, 0.10),
    ("LAM", Position::AM, 0.54, 0.30),
    ("CAM", Position::AM, 0.54, 0.50),
    ("RAM", Position::AM, 0.54, 0.70),
    ("RW", Position::RW, 0.58, 0.90),
    ("SS", Position::ST, 0.62, 0.50),
    ("LCF", Position::ST, 0.69, 0.38),
    ("ST", Position::ST, 0.73, 0.50),
    ("RCF", Position::ST, 0.69, 0.62),
];

/// Matches `spotLabel` in `src/ui/pitchSpots.ts` so NPC prompts use the exact
/// slot labels visible on the tactics board (e.g. `CAM`, `LCF`, `LCM`, `CDM`).
pub(crate) fn spot_label(slot: &Slot) -> &'static str {
    let dist = |sx: f32, sy: f32| ((slot.x - sx) / 0.82).hypot(slot.y - sy);
    PITCH_SPOTS
        .iter()
        .filter(|(_, pos, _, _)| *pos == slot.position)
        .min_by(|a, b| dist(a.2, a.3).total_cmp(&dist(b.2, b.3)))
        .map(|(lbl, _, _, _)| *lbl)
        .unwrap_or(match slot.position {
            Position::GK => "GK",
            Position::LB => "LB",
            Position::CB => "CB",
            Position::RB => "RB",
            Position::DM => "CDM",
            Position::CM => "CM",
            Position::LW => "LW",
            Position::AM => "CAM",
            Position::RW => "RW",
            Position::ST => "ST",
        })
}

/// Mirrors `evaluateSlotSuitability` in `src/screens/career/tactics/tacticsV4Helpers.ts`
/// so staff see the exact same fit percentage and tier shown on the tactics board.
pub(crate) fn slot_suitability(player: &Player, slot_pos: Position, role: Role) -> (u8, &'static str) {
    let is_natural = player.position == slot_pos;
    let is_secondary = !is_natural && player.other_positions.contains(&slot_pos);
    let is_gk_mismatch = (player.position == Position::GK) != (slot_pos == Position::GK);

    let role_rating = crate::tactics::roles::role_rating(player, role);
    let peak_role = Role::ALL
        .iter()
        .map(|&r| crate::tactics::roles::role_rating(player, r))
        .max()
        .unwrap_or(player.ability)
        .max(player.ability);

    let likes = player.record.preferred_roles.contains(&role);
    let dislikes = !likes && crate::tactics::roles::dislikes(player).contains(&role);
    let likes_bonus: f32 = if likes { 5.0 } else if dislikes { -8.0 } else { 0.0 };

    let baseline = f32::from(peak_role.max(45));
    let ratio = f32::from(role_rating) / baseline;

    let raw_fit: f32 = if is_gk_mismatch {
        18.0
    } else if is_natural {
        89.0 + ((ratio - 0.92) * 85.0).clamp(-9.0, 9.0) + likes_bonus
    } else if is_secondary {
        77.0 + ((ratio - 0.90) * 75.0).clamp(-10.0, 9.0) + likes_bonus
    } else {
        48.0 + ((ratio - 0.85) * 65.0).clamp(-18.0, 12.0) + likes_bonus
    };

    let score = (raw_fit.round() as i32).clamp(12, 99) as u8;
    if !is_natural && !is_secondary {
        let cap = if is_gk_mismatch { 22 } else { 62 };
        return (score.min(cap), "out of position");
    }
    if score >= 82 && is_natural {
        return (score, "natural");
    }
    if score >= 70 {
        return (score, if is_natural { "strong fit" } else { "accomplished secondary" });
    }
    if score >= 56 {
        return (score, "makeshift");
    }
    (score, "poor fit")
}

/// Concise summary of a player's natural and secondary positions (e.g. `natural LW, secondary AM`).
pub(crate) fn positions_summary(player: &Player) -> String {
    if player.other_positions.is_empty() {
        format!("natural {:?}", player.position)
    } else {
        let sec: Vec<String> = player.other_positions.iter().map(|p| format!("{p:?}")).collect();
        format!("natural {:?}, secondary {}", player.position, sec.join("/"))
    }
}

/// Resolves the user club's displayed Starting XI, slots, and effective plans —
/// matching `career::view::tactic_for(..., None)` even when `auto_select` is enabled.
pub(crate) fn resolved_tactic_board(world: &World, career: &Career) -> Option<(Tactic, Vec<Slot>, Vec<SlotPlan>, Vec<Option<Id>>)> {
    world.club(career.club_id)?;
    let tactic = crate::career::sheets::club_tactic(world, career, career.club_id);
    let sheet = crate::career::sheets::build_sheet(world, career, career.club_id, false);
    let slots = tactic.slots();
    let mut lineup: Vec<Option<Id>> = vec![None; slots.len()];
    let mut used = vec![false; sheet.slots.len()];
    for (i, slot) in slots.iter().enumerate() {
        if let Some(k) = (0..sheet.slots.len()).find(|&k| !used[k] && sheet.slots[k] == *slot) {
            used[k] = true;
            lineup[i] = Some(sheet.starters[k].id);
        }
    }
    let plans = tactic.effective_plans(&lineup);
    Some((tactic, slots, plans, lineup))
}

/// Concise leave-status string for an own-club player currently granted time off,
/// including whether they miss or return in time for the next scheduled fixture.
pub(crate) fn leave_status_note(world: &World, career: &Career, player_id: Id) -> Option<String> {
    let until = *career.talk.comms.leave.get(&player_id)?;
    if until <= career.date {
        return None;
    }
    let ret = super::day_text(until);
    if let Some(f) = super::today_fixture(career).or_else(|| career.next_fixture()) {
        let opp_id = if f.home == career.club_id { f.away } else { f.home };
        let opp = world.club(opp_id).map(|c| c.name.as_str()).unwrap_or("the next opponent");
        let fdate = super::day_text(f.date);
        if f.date < until {
            Some(format!("on leave until {ret} — will miss {opp} on {fdate}"))
        } else {
            Some(format!("on leave until {ret} — returns in time for {opp} on {fdate}"))
        }
    } else {
        Some(format!("on leave until {ret}"))
    }
}

/// Concise tactical-fit line for an own-club player relative to the current formation,
/// their current XI slot (if picked), and an optional selected/focused slot on the board.
pub(crate) fn player_tactic_fit_note(world: &World, career: &Career, player: &Player, focused_slot: Option<usize>) -> Option<String> {
    if player.club_id != Some(career.club_id) {
        return None;
    }
    let (tactic, slots, plans, lineup) = resolved_tactic_board(world, career)?;
    let pos_text = positions_summary(player);
    let current_idx = lineup.iter().position(|id| *id == Some(player.id));
    let leave_note = leave_status_note(world, career, player.id);

    let mut parts: Vec<String> = Vec::new();
    if let Some(idx) = current_idx {
        if let (Some(slot), Some(plan)) = (slots.get(idx), plans.get(idx)) {
            let spot = spot_label(slot);
            let role_name = plan.role.info().name;
            let (score, tier) = slot_suitability(player, slot.position, plan.role);
            let dislikes = !player.record.preferred_roles.contains(&plan.role) && crate::tactics::roles::dislikes(player).contains(&plan.role);
            let dis_txt = if dislikes { ", dislikes this role" } else { "" };
            parts.push(format!(
                "currently picked at {spot} as {role_name} ({score}% {tier}{dis_txt}; {pos_text})"
            ));
        }
        if let Some(note) = &leave_note {
            parts.push(note.clone());
        }
    } else if let Some(note) = &leave_note {
        // Player is away on leave so today's auto sheet omits them; check if they are still
        // pencilled into the manager's saved manual XI so staff don't falsely claim they were dropped.
        let manual_idx = (!tactic.auto_select)
            .then(|| tactic.lineup.iter().position(|id| *id == Some(player.id)))
            .flatten();
        if let Some((slot, plan)) = manual_idx.and_then(|idx| slots.get(idx).zip(plans.get(idx))) {
            let spot = spot_label(slot);
            let role_name = plan.role.info().name;
            let (score, tier) = slot_suitability(player, slot.position, plan.role);
            let dislikes = !player.record.preferred_roles.contains(&plan.role) && crate::tactics::roles::dislikes(player).contains(&plan.role);
            let dis_txt = if dislikes { ", dislikes this role" } else { "" };
            parts.push(format!(
                "pencilled into saved {} XI at {spot} as {role_name} ({score}% {tier}{dis_txt}; {pos_text}), currently {note} (temporarily omitted from today's sheet while away)",
                tactic.formation
            ));
        } else {
            let best = slots
                .iter()
                .zip(plans.iter())
                .map(|(slot, plan)| {
                    let (score, tier) = slot_suitability(player, slot.position, plan.role);
                    (score, tier, spot_label(slot), plan.role.info().name)
                })
                .max_by_key(|(score, _, _, _)| *score);
            if let Some((score, tier, spot, role_name)) = best {
                parts.push(format!(
                    "not in current {} XI ({pos_text}; best fit here is {spot} as {role_name} at {score}% {tier}); {note}",
                    tactic.formation
                ));
            } else {
                parts.push(format!("not in current {} XI ({pos_text}); {note}", tactic.formation));
            }
        }
    } else {
        // Not in current XI: report their best slot/fit in the active formation.
        let best = slots
            .iter()
            .zip(plans.iter())
            .map(|(slot, plan)| {
                let (score, tier) = slot_suitability(player, slot.position, plan.role);
                (score, tier, spot_label(slot), plan.role.info().name)
            })
            .max_by_key(|(score, _, _, _)| *score);
        if let Some((score, tier, spot, role_name)) = best {
            parts.push(format!(
                "not in current {} XI ({pos_text}; best fit here is {spot} as {role_name} at {score}% {tier})",
                tactic.formation
            ));
        } else {
            parts.push(format!("not in current {} XI ({pos_text})", tactic.formation));
        }
    }

    if let Some(fidx) = focused_slot.filter(|&f| Some(f) != current_idx) {
        if let (Some(slot), Some(plan)) = (slots.get(fidx), plans.get(fidx)) {
            let spot = spot_label(slot);
            let role_name = plan.role.info().name;
            let (score, tier) = slot_suitability(player, slot.position, plan.role);
            parts.push(format!("fit at selected slot {spot} ({role_name}): {score}% {tier}"));
        }
    }

    (!parts.is_empty()).then(|| parts.join("; "))
}

/// Lightweight snapshot of live tactical & training board settings taken between
/// turns so docked conversations can notice edits the manager just made.
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq, Eq)]
pub struct BoardSnapshot {
    pub formation: String,
    pub mentality: u8,
    pub pressing: u8,
    pub line_height: u8,
    pub tempo: u8,
    pub width: u8,
    pub directness: u8,
    pub lineup: Vec<Option<Id>>,
    #[serde(default)]
    pub slot_labels: Vec<String>,
    pub tomorrow_sessions: Vec<String>,
    pub light_load_count: usize,
}

impl BoardSnapshot {
    pub fn capture(world: &World, career: &Career) -> Self {
        let mut snap = BoardSnapshot::default();
        if let Some((t, slots, plans, resolved)) = resolved_tactic_board(world, career) {
            snap.formation = t.formation.clone();
            snap.mentality = t.instructions.mentality;
            snap.pressing = t.instructions.pressing;
            snap.line_height = t.instructions.line_height;
            snap.tempo = t.instructions.tempo;
            snap.width = t.instructions.width;
            snap.directness = t.instructions.directness;
            snap.lineup = resolved;
            snap.slot_labels = slots
                .iter()
                .zip(plans.iter())
                .map(|(slot, plan)| format!("{} ({})", spot_label(slot), plan.role.info().name))
                .collect();
        } else if let Some(cs) = career.clubs.get(&career.club_id) {
            let t = &cs.tactic;
            snap.formation = t.formation.clone();
            snap.mentality = t.instructions.mentality;
            snap.pressing = t.instructions.pressing;
            snap.line_height = t.instructions.line_height;
            snap.tempo = t.instructions.tempo;
            snap.width = t.instructions.width;
            snap.directness = t.instructions.directness;
            snap.lineup = t.lineup.clone();
        }
        let tomorrow_wd = usize::from(career.date.add_days(1).weekday()) % 7;
        if let Some(day) = career.training.schedule.get(tomorrow_wd) {
            snap.tomorrow_sessions = day.iter().map(|s| format!("{s:?}")).collect();
        }
        snap.light_load_count = world
            .squad(career.club_id)
            .filter(|p| {
                career
                    .training
                    .players
                    .get(&p.id)
                    .is_some_and(|pt| matches!(pt.load, crate::career::training::PlayerLoad::Light))
            })
            .count();
        snap
    }

    /// Describes tactical/training changes made since `prev`, if any.
    pub fn diff(&self, prev: &BoardSnapshot, world: &World) -> Option<String> {
        let mut parts: Vec<String> = Vec::new();
        if !prev.formation.is_empty() && prev.formation != self.formation {
            parts.push(format!("formation {} -> {}", prev.formation, self.formation));
        }
        let cmp = |label: &str, a: u8, b: u8, out: &mut Vec<String>| {
            if a != b {
                out.push(format!("{label} {a} -> {b}"));
            }
        };
        cmp("mentality", prev.mentality, self.mentality, &mut parts);
        cmp("pressing", prev.pressing, self.pressing, &mut parts);
        cmp("defensive line", prev.line_height, self.line_height, &mut parts);
        cmp("tempo", prev.tempo, self.tempo, &mut parts);
        cmp("width", prev.width, self.width, &mut parts);
        cmp("directness", prev.directness, self.directness, &mut parts);
        if prev.lineup != self.lineup && !prev.lineup.is_empty() && !self.lineup.is_empty() {
            let mut swaps = Vec::new();
            for (idx, (old, new)) in prev.lineup.iter().zip(self.lineup.iter()).enumerate() {
                if old != new {
                    let old_n = old.and_then(|id| world.player(id)).map(|p| p.person.full_name()).unwrap_or_else(|| "empty".into());
                    let new_n = new.and_then(|id| world.player(id)).map(|p| p.person.full_name()).unwrap_or_else(|| "empty".into());
                    let where_lbl = self
                        .slot_labels
                        .get(idx)
                        .filter(|s| !s.is_empty())
                        .cloned()
                        .unwrap_or_else(|| format!("slot {}", idx + 1));
                    swaps.push(format!("{where_lbl}: {old_n} -> {new_n}"));
                    if swaps.len() >= 2 {
                        break;
                    }
                }
            }
            if !swaps.is_empty() {
                parts.push(format!("lineup ({})", swaps.join(", ")));
            }
        }
        if prev.tomorrow_sessions != self.tomorrow_sessions && !self.tomorrow_sessions.is_empty() {
            parts.push(format!("tomorrow's training -> {}", self.tomorrow_sessions.join(", ")));
        }
        if prev.light_load_count != self.light_load_count {
            parts.push(format!("players on light training load: {} -> {}", prev.light_load_count, self.light_load_count));
        }
        (!parts.is_empty()).then(|| parts.join("; "))
    }
}

/// Human-friendly label for any known career screen key.
pub fn screen_label(key: &str) -> &'static str {
    match key {
        "tactics" => "Tactics · Pitch & Shape",
        "page:prep" => "Tactics · Match Prep",
        "page:style" => "Tactics · Style & Identity",
        "page:roles" => "Tactics · Role Library",
        "training" => "Training · Weekly Plan",
        "page:develop" => "Training · Development",
        "squad" => "First-Team Squad",
        "page:medical" => "Medical Room",
        "states" => "Player States & Fatigue",
        "page:registration" => "Squad Registration",
        "page:captaincy" => "Captaincy",
        "page:discipline" => "Squad Discipline",
        "dynamics" => "Dressing Room Dynamics",
        "academy" => "Youth Academy",
        "page:u21" => "U21 / Reserves",
        "page:u18" => "U18 Squad",
        "fixtures" => "Fixtures",
        "calendar" => "Calendar",
        "tables" => "League Tables",
        "cups" => "Cups & Europe",
        "saved" => "Saved Replays",
        "an:dash" => "Data Hub · Dashboard",
        "an:match" => "Data Hub · Match Report",
        "an:player" => "Data Hub · Player Analysis",
        "an:team" => "Data Hub · Team Analysis",
        "an:opposition" => "Data Hub · Opposition Report",
        "an:fsw" => "Data Hub · Insights",
        "stats" => "Stat Finder",
        "transfers" => "Transfer Market",
        "page:deals" => "Deal Room",
        "page:contracts" => "Squad Contracts",
        "page:loans" => "Loan Army",
        "recruitment" => "Scouting & Recruitment",
        "board" => "Board & Objectives",
        "info" => "Club Info",
        "page:vision" => "Club Vision",
        "page:finances" => "Club Finances",
        "page:fairplay" => "Financial Fair Play",
        "club" => "Commercial & Sponsors",
        "facilities" => "Club Facilities",
        "staff" => "Backroom Staff",
        "duties" => "Staff Responsibilities",
        "schedule" => "Diary & Schedule",
        "kickfeed" => "KickFeed",
        "news" => "News",
        "home" => "Home Desk",
        "inbox" => "Inbox",
        "contacts" => "Contacts",
        _ => "Screen",
    }
}

/// Screens this NPC is realistically allowed to pull up, based on their role.
pub fn allowed_screens(world: &World, conv: &Conversation) -> Vec<&'static str> {
    match conv.kind {
        Kind::Staff { staff } => {
            let role = world.staff.iter().find(|s| s.id == staff).map(|s| s.role);
            match role {
                Some(StaffRole::AssistantManager | StaffRole::Manager | StaffRole::NationalCoach) => vec![
                    "tactics", "page:prep", "page:style", "training", "squad", "page:medical", "states", "dynamics", "an:opposition", "an:match", "fixtures", "tables",
                ],
                Some(StaffRole::Coach | StaffRole::GoalkeepingCoach | StaffRole::SetPieceCoach) => {
                    vec!["tactics", "page:prep", "page:roles", "training", "page:develop", "squad", "an:match"]
                }
                Some(StaffRole::FitnessCoach | StaffRole::Physio | StaffRole::HeadPhysio | StaffRole::SportsScientist | StaffRole::HeadOfSportsScience) => {
                    vec!["page:medical", "states", "training", "squad", "facilities"]
                }
                Some(StaffRole::Analyst | StaffRole::HeadPerformanceAnalyst) => {
                    vec!["an:opposition", "an:match", "an:team", "an:player", "an:fsw", "stats", "tactics", "saved", "tables"]
                }
                Some(StaffRole::Scout | StaffRole::ChiefScout | StaffRole::RecruitmentAnalyst) => {
                    vec!["recruitment", "transfers", "page:deals", "stats", "an:player"]
                }
                Some(StaffRole::DirectorOfFootball | StaffRole::TechnicalDirector) => {
                    vec!["transfers", "recruitment", "page:deals", "page:contracts", "page:loans", "squad", "page:finances", "staff", "duties", "page:vision"]
                }
                Some(StaffRole::LoanManager) => vec!["page:loans", "academy", "page:u21", "squad", "transfers"],
                Some(StaffRole::YouthCoach | StaffRole::HeadOfYouthDevelopment) => {
                    vec!["academy", "page:u21", "page:u18", "page:develop", "training", "facilities"]
                }
                Some(StaffRole::FinanceDirector | StaffRole::CommercialDirector | StaffRole::ChiefExecutive | StaffRole::ViceChairman | StaffRole::NonExecutiveDirector) => {
                    vec!["page:finances", "page:fairplay", "club", "board", "page:vision", "facilities", "page:contracts"]
                }
                None => vec!["tactics", "training", "squad", "page:medical", "recruitment"],
            }
        }
        Kind::Player { .. } => vec!["tactics", "training", "page:develop", "page:medical", "dynamics", "page:contracts", "page:loans", "kickfeed", "an:player", "facilities"],
        Kind::Agent { .. } => vec!["page:contracts", "transfers", "page:deals", "an:player", "tactics"],
        Kind::ClubRep { .. } => vec!["transfers", "page:deals", "page:loans", "page:finances"],
        Kind::Owner { .. } => vec!["board", "page:vision", "page:finances", "page:fairplay", "club", "facilities", "tables", "fixtures"],
        Kind::Team => vec!["tactics", "training", "tables", "fixtures", "dynamics", "page:prep"],
        Kind::Guardian { .. } => vec!["academy", "page:u18", "page:develop", "facilities", "schedule"],
        Kind::Press { .. } => vec!["tables", "news", "kickfeed", "fixtures"],
    }
}

fn allows_entity_spotlight(kind: Kind) -> bool {
    !matches!(kind, Kind::Press { .. })
}

/// Compact 1-line prompt instruction telling an AI-led NPC which screens it may open.
pub fn prompt_hint(world: &World, conv: &Conversation) -> String {
    if matches!(conv.kind, Kind::Press { .. }) {
        return String::new();
    }
    let list = allowed_screens(world, conv);
    if list.is_empty() {
        return String::new();
    }
    let extra = match conv.kind {
        Kind::ClubRep { .. } | Kind::Agent { .. } | Kind::Staff { .. } => {
            ", or \"prospect:<Full Name>\" (opens the Transfer Room), \"deal:<Full Name>\", \"player:<Full Name>\", \"compare:<Name A>|<Name B>\", \"club:<Club Name>\""
        }
        Kind::Player { .. } => ", or \"player:<Full Name>\", \"compare:<Name A>|<Name B>\", \"club:<Club Name>\"",
        _ => "",
    };
    format!(
        "If you want to pull up a screen or board to illustrate your point (ONLY when genuinely helpful, not on casual chatter), set changes.show_screen to one of: [{}]{extra} (or {{\"target\": \"...\", \"reason\": \"short label\"}}). In your spoken reply, refer to it naturally in-world (e.g. 'let's look at the league table') — NEVER mention raw screen keys in quotes, 'internal tools', or JSON.",
        list.join(", ")
    )
}

/// Maps forgiving LLM strings or aliases to a canonical screen key.
fn alias_screen(raw: &str) -> Option<&'static str> {
    let k = raw.trim().to_lowercase().replace([' ', '-'], "_");
    match k.as_str() {
        "tactics" | "tactic" | "tactics_board" | "formation" | "shape" | "pitch" | "lineup" => Some("tactics"),
        "page:prep" | "prep" | "match_prep" | "set_pieces" => Some("page:prep"),
        "page:style" | "style" | "identity" => Some("page:style"),
        "page:roles" | "roles" | "role_library" => Some("page:roles"),
        "training" | "weekly_plan" | "workload" | "sessions" => Some("training"),
        "page:develop" | "develop" | "development" | "individual_training" => Some("page:develop"),
        "squad" | "first_team" | "team" => Some("squad"),
        "page:medical" | "medical" | "medical_room" | "injuries" | "injury" | "physio" => Some("page:medical"),
        "states" | "player_states" | "fitness" | "fatigue" | "jadedness" => Some("states"),
        "page:registration" | "registration" => Some("page:registration"),
        "page:captaincy" | "captaincy" => Some("page:captaincy"),
        "page:discipline" | "discipline" => Some("page:discipline"),
        "dynamics" | "dressing_room" | "morale" | "hierarchy" | "mentoring" => Some("dynamics"),
        "academy" | "youth" | "youth_academy" | "intake" => Some("academy"),
        "page:u21" | "u21" | "reserves" => Some("page:u21"),
        "page:u18" | "u18" => Some("page:u18"),
        "fixtures" | "schedule_matches" | "matches" => Some("fixtures"),
        "calendar" => Some("calendar"),
        "tables" | "table" | "league_table" | "standings" => Some("tables"),
        "cups" | "europe" => Some("cups"),
        "saved" | "replays" | "replay" => Some("saved"),
        "an:dash" | "analytics" | "data_hub" | "dashboard" => Some("an:dash"),
        "an:match" | "match_report" | "match_analysis" => Some("an:match"),
        "an:player" | "player_analysis" | "player_stats" => Some("an:player"),
        "an:team" | "team_analysis" => Some("an:team"),
        "an:opposition" | "opposition" | "opposition_report" | "next_opponent" => Some("an:opposition"),
        "an:fsw" | "insights" => Some("an:fsw"),
        "stats" | "stat_finder" | "statlab" => Some("stats"),
        "transfers" | "transfer_market" | "market" => Some("transfers"),
        "page:deals" | "deals" | "deal_room" => Some("page:deals"),
        "page:contracts" | "contracts" | "contract" => Some("page:contracts"),
        "page:loans" | "loans" | "loan" => Some("page:loans"),
        "recruitment" | "scouting" | "scout" | "shortlist" => Some("recruitment"),
        "board" | "objectives" | "boardroom" => Some("board"),
        "info" | "club_info" => Some("info"),
        "page:vision" | "vision" | "club_vision" => Some("page:vision"),
        "page:finances" | "finances" | "finance" | "budget" | "wages" => Some("page:finances"),
        "page:fairplay" | "fairplay" | "ffp" => Some("page:fairplay"),
        "club" | "commercial" | "sponsors" => Some("club"),
        "facilities" | "stadium" | "training_ground" => Some("facilities"),
        "staff" | "backroom" => Some("staff"),
        "duties" | "responsibilities" => Some("duties"),
        "schedule" | "diary" => Some("schedule"),
        "kickfeed" | "social" | "social_media" => Some("kickfeed"),
        "news" | "headlines" => Some("news"),
        _ => None,
    }
}

fn find_player(world: &World, career: &Career, conv: &Conversation, query: &str) -> Option<(Id, String)> {
    let q = query.trim().trim_start_matches('@');
    if q.is_empty() {
        return None;
    }
    if let Ok(id) = q.parse::<Id>() {
        return world.player(id).map(|p| (p.id, p.person.full_name()));
    }
    let ql = q.to_lowercase();
    // 1. Prefer players already mentioned in this conversation.
    for m in conv.mentions.iter().rev().filter(|m| m.kind == MentionKind::Player) {
        if m.label.to_lowercase() == ql || m.label.to_lowercase().contains(&ql) {
            if let Some(p) = world.player(m.id) {
                return Some((p.id, p.person.full_name()));
            }
        }
    }
    // 2. Prefer own squad players.
    if let Some(p) = world.squad(career.club_id).find(|p| p.person.full_name().to_lowercase() == ql) {
        return Some((p.id, p.person.full_name()));
    }
    if let Some(p) = world
        .squad(career.club_id)
        .find(|p| p.person.last_name.to_lowercase() == ql || p.person.full_name().to_lowercase().contains(&ql))
    {
        return Some((p.id, p.person.full_name()));
    }
    // 3. Fall back to exact full name anywhere in the world.
    world
        .players
        .iter()
        .find(|p| p.person.full_name().to_lowercase() == ql)
        .map(|p| (p.id, p.person.full_name()))
}

fn find_club(world: &World, conv: &Conversation, query: &str) -> Option<(Id, String)> {
    let q = query.trim().trim_start_matches('@');
    if q.is_empty() {
        return None;
    }
    if let Ok(id) = q.parse::<Id>() {
        return world.club(id).map(|c| (c.id, c.name.clone()));
    }
    let ql = q.to_lowercase();
    for m in conv.mentions.iter().rev().filter(|m| m.kind == MentionKind::Club) {
        if m.label.to_lowercase() == ql || m.label.to_lowercase().contains(&ql) {
            if let Some(c) = world.club(m.id) {
                return Some((c.id, c.name.clone()));
            }
        }
    }
    world
        .clubs
        .iter()
        .find(|c| c.name.to_lowercase() == ql || c.short_name.to_lowercase() == ql)
        .map(|c| (c.id, c.name.clone()))
}

fn can_auto_present(conv: &Conversation) -> bool {
    !matches!(conv.kind, Kind::Press { .. }) && matches!(conv.method, Method::FaceToFace | Method::TeamMeeting)
}

/// Validates and resolves an NPC's requested `show_screen` target against their role allowlist.
pub fn resolve_cue(
    world: &World,
    career: &Career,
    conv: &Conversation,
    raw_target: &str,
    reason: Option<String>,
) -> Option<ScreenCue> {
    let raw = raw_target.trim();
    if raw.is_empty() {
        return None;
    }
    let auto = can_auto_present(conv);
    let clean_reason = reason
        .map(|s| s.trim().chars().take(90).collect::<String>())
        .filter(|s| !s.is_empty());

    // Entity spotlights: prospect:<id|name>, deal:<id|name>, player:<id|name>, club:<id|name>, compare:<a|b>
    let lower = raw.to_lowercase();
    if allows_entity_spotlight(conv.kind) {
        if let Some(rest) = lower.strip_prefix("prospect:").map(|_| &raw[9..]) {
            let (id, name) = find_player(world, career, conv, rest)?;
            return Some(ScreenCue {
                target: format!("prospect:{id}"),
                label: format!("Transfer Room · {name}"),
                reason: clean_reason,
                auto,
            });
        }
        if let Some(rest) = lower.strip_prefix("deal:").map(|_| &raw[5..]) {
            let trimmed = rest.trim();
            if let Ok(deal_id) = trimmed.parse::<u32>() {
                if let Some(d) = career.market.deals.iter().find(|d| d.id == deal_id) {
                    let pname = world.player(d.player_id).map(|p| p.person.full_name()).unwrap_or_else(|| format!("#{}", d.player_id));
                    return Some(ScreenCue {
                        target: format!("deal:{}", d.player_id),
                        label: format!("Deal · {pname}"),
                        reason: clean_reason,
                        auto,
                    });
                }
            }
            let (id, name) = find_player(world, career, conv, trimmed)?;
            return Some(ScreenCue {
                target: format!("deal:{id}"),
                label: format!("Deal · {name}"),
                reason: clean_reason,
                auto,
            });
        }
        if let Some(rest) = lower.strip_prefix("player:").map(|_| &raw[7..]) {
            let (id, name) = find_player(world, career, conv, rest)?;
            return Some(ScreenCue {
                target: format!("player:{id}"),
                label: format!("Player · {name}"),
                reason: clean_reason,
                auto,
            });
        }
        if let Some(rest) = lower.strip_prefix("club:").map(|_| &raw[5..]) {
            let (id, name) = find_club(world, conv, rest)?;
            return Some(ScreenCue {
                target: format!("club:{id}"),
                label: format!("Club · {name}"),
                reason: clean_reason,
                auto,
            });
        }
        if let Some(rest) = lower.strip_prefix("compare:").map(|_| &raw[8..]) {
            let sep = if rest.contains('|') {
                '|'
            } else if rest.contains(',') {
                ','
            } else if rest.contains(':') {
                ':'
            } else {
                ' '
            };
            let mut parts = rest.split(sep).map(str::trim).filter(|s| !s.is_empty());
            let first = parts.next()?;
            let second = parts.next();
            let (id_a, name_a) = find_player(world, career, conv, first)?;
            if let Some(sec) = second {
                if let Some((id_b, name_b)) = find_player(world, career, conv, sec) {
                    if id_a != id_b {
                        return Some(ScreenCue {
                            target: format!("compare:{id_a}:{id_b}"),
                            label: format!("Compare · {name_a} vs {name_b}"),
                            reason: clean_reason,
                            auto,
                        });
                    }
                }
            }
            return Some(ScreenCue {
                target: format!("compare:{id_a}"),
                label: format!("Compare · {name_a}"),
                reason: clean_reason,
                auto,
            });
        }
    }

    let canonical = alias_screen(raw)?;
    let allowed = allowed_screens(world, conv);
    if !allowed.contains(&canonical) {
        return None;
    }
    Some(ScreenCue {
        target: canonical.to_string(),
        label: screen_label(canonical).to_string(),
        reason: clean_reason,
        auto,
    })
}

/// Deterministic screen cue inference for explicit manager commands to open or
/// pull up a screen (e.g. "Pull up the tactics screen", "Show me the league table"),
/// used as a safety net in AI-led mode when the model omits `changes.show_screen`.
pub fn infer_explicit_request(
    world: &World,
    career: &Career,
    conv: &Conversation,
    user_text: &str,
) -> Option<ScreenCue> {
    if matches!(conv.kind, Kind::Press { .. }) {
        return None;
    }
    let tl = user_text.to_lowercase();
    let asks_to_show = [
        "pull up",
        "bring up",
        "put up",
        "open the",
        "open up",
        "show me",
        "let's see the",
        "lets see the",
        "let's look at the",
        "lets look at the",
        "tactics screen",
        "tactics board",
        "training screen",
        "medical screen",
        "scouting screen",
        "finances screen",
    ]
    .iter()
    .any(|k| tl.contains(k));
    if !asks_to_show {
        return None;
    }
    infer_classic_cue(world, career, conv, Approach::Other, user_text)
}

/// Deterministic screen cue inference for Classic mode (AI off) or explicit
/// approaches/keywords when the model did not return a `show_screen` directive.
pub fn infer_classic_cue(
    world: &World,
    _career: &Career,
    conv: &Conversation,
    approach: Approach,
    user_text: &str,
) -> Option<ScreenCue> {
    if matches!(conv.kind, Kind::Press { .. }) {
        return None;
    }
    let tl = user_text.to_lowercase();
    let allowed = allowed_screens(world, conv);
    let make = |key: &'static str, reason: &str| -> Option<ScreenCue> {
        if !allowed.contains(&key) {
            return None;
        }
        Some(ScreenCue {
            target: key.to_string(),
            label: screen_label(key).to_string(),
            reason: Some(reason.to_string()),
            auto: can_auto_present(conv),
        })
    };

    // 1. Two mentioned players + comparison language -> Player Compare!
    let player_mentions: Vec<(Id, String)> = conv
        .mentions
        .iter()
        .rev()
        .filter(|m| m.kind == MentionKind::Player)
        .map(|m| (m.id, m.label.clone()))
        .collect();
    if (tl.contains("compare") || tl.contains("versus") || tl.contains(" vs ")) && allows_entity_spotlight(conv.kind) {
        let mut unique: Vec<(Id, String)> = Vec::new();
        for p in &player_mentions {
            if !unique.iter().any(|u| u.0 == p.0) {
                unique.push(p.clone());
            }
            if unique.len() == 2 {
                break;
            }
        }
        if unique.len() == 2 {
            return Some(ScreenCue {
                target: format!("compare:{}:{}", unique[1].0, unique[0].0),
                label: format!("Compare · {} vs {}", unique[1].1, unique[0].1),
                reason: Some("Side-by-side comparison".into()),
                auto: can_auto_present(conv),
            });
        }
        if let Kind::Agent { player } | Kind::Player { player } = conv.kind {
            if let Some(other) = player_mentions.iter().find(|(id, _)| *id != player) {
                if let Some(p) = world.player(player) {
                    return Some(ScreenCue {
                        target: format!("compare:{player}:{}", other.0),
                        label: format!("Compare · {} vs {}", p.person.full_name(), other.1),
                        reason: Some("Side-by-side comparison".into()),
                        auto: can_auto_present(conv),
                    });
                }
            }
        }
    }

    // 2. Explicit approach buttons.
    match approach {
        Approach::DiscussTactics => return make("tactics", "Reviewing formation & tactical setup"),
        Approach::AskReport | Approach::ScoutRequest | Approach::ChallengeRating => {
            if let Some((pid, name)) = player_mentions.first() {
                return Some(ScreenCue {
                    target: format!("player:{pid}"),
                    label: format!("Player · {name}"),
                    reason: Some("Reviewing player report".into()),
                    auto: can_auto_present(conv),
                });
            }
            return make("recruitment", "Reviewing scouting reports");
        }
        Approach::AskBudget => return make("page:finances", "Reviewing club budgets & finances"),
        _ => {}
    }

    // 3. Clear topic cues in the manager's words.
    if tl.contains("tactic") || tl.contains("formation") || tl.contains("lineup") || tl.contains("shape") || tl.contains("press") || tl.contains("set piece") {
        if tl.contains("set piece") || tl.contains("match prep") {
            if let Some(c) = make("page:prep", "Checking match prep & set pieces") {
                return Some(c);
            }
        }
        if let Some(c) = make("tactics", "Pulling up the tactics board") {
            return Some(c);
        }
    }
    if tl.contains("opposition") || tl.contains("next opponent") || tl.contains("scout the opponent") {
        if let Some(c) = make("an:opposition", "Pulling up the opposition report") {
            return Some(c);
        }
    }
    if tl.contains("injur") || tl.contains("physio") || tl.contains("medical") {
        if let Some(c) = make("page:medical", "Checking the medical room") {
            return Some(c);
        }
    }
    if tl.contains("tired") || tl.contains("fatigue") || tl.contains("jaded") || tl.contains("workload") || tl.contains("fitness") {
        if let Some(c) = make("states", "Checking player fitness & fatigue") {
            return Some(c);
        }
        if let Some(c) = make("training", "Reviewing training workload") {
            return Some(c);
        }
    }
    if tl.contains("training") || tl.contains("session") || tl.contains("drills") {
        if let Some(c) = make("training", "Reviewing the weekly training plan") {
            return Some(c);
        }
    }
    if tl.contains("budget") || tl.contains("finance") || tl.contains("wage bill") || tl.contains("ffp") || tl.contains("fair play") {
        if tl.contains("ffp") || tl.contains("fair play") {
            if let Some(c) = make("page:fairplay", "Checking Financial Fair Play") {
                return Some(c);
            }
        }
        if let Some(c) = make("page:finances", "Reviewing club finances") {
            return Some(c);
        }
    }
    if tl.contains("facilit") || tl.contains("stadium") || tl.contains("training ground") {
        if let Some(c) = make("facilities", "Reviewing club facilities") {
            return Some(c);
        }
    }
    if tl.contains("academy") || tl.contains("youth") || tl.contains("u18") || tl.contains("u21") || tl.contains("prospect") {
        if let Some(c) = make("academy", "Checking the youth academy") {
            return Some(c);
        }
    }
    if tl.contains("kickfeed") || tl.contains("social media") || tl.contains("post online") {
        if let Some(c) = make("kickfeed", "Checking KickFeed") {
            return Some(c);
        }
    }
    if tl.contains("dressing room") || tl.contains("hierarchy") || tl.contains("mentoring") || tl.contains("clique") {
        if let Some(c) = make("dynamics", "Checking dressing room dynamics") {
            return Some(c);
        }
    }
    if tl.contains("shortlist") || tl.contains("scout") || tl.contains("transfer target") {
        if let Some(c) = make("recruitment", "Checking scouting & shortlist") {
            return Some(c);
        }
    }
    if tl.contains("league table") || tl.contains("standings") {
        if let Some(c) = make("tables", "Checking the league table") {
            return Some(c);
        }
    }
    None
}

/// Screen cue for raising an agenda topic in a staff, team, or board meeting.
pub fn cue_for_topic(topic: agenda::Topic) -> Option<ScreenCue> {
    let (target, reason) = match topic {
        agenda::Topic::TrainingReview => ("training", "Reviewing training & workload"),
        agenda::Topic::Recruitment | agenda::Topic::WindowStrategy => ("recruitment", "Reviewing scouting & recruitment"),
        agenda::Topic::Medical | agenda::Topic::MatchDebrief => ("page:medical", "Medical room & recovery update"),
        agenda::Topic::Facilities => ("facilities", "Reviewing facility plans"),
        agenda::Topic::AskFunds => ("page:finances", "Reviewing club budgets"),
        agenda::Topic::Progress | agenda::Topic::Ambitions => ("board", "Reviewing board objectives"),
        agenda::Topic::SetTargets => ("tables", "Reviewing league standings & targets"),
        agenda::Topic::Rally | agenda::Topic::GamePlan | agenda::Topic::MatchPrepBrief => ("fixtures", "Looking ahead to the upcoming fixtures"),
        agenda::Topic::MatchReview => ("fixtures", "Reviewing the last match"),
        agenda::Topic::LeadershipCheck => ("squad", "Checking in with the leadership group"),
        agenda::Topic::YouthPathway => ("academy", "Reviewing academy & youth pathway"),
        _ => return None,
    };
    Some(ScreenCue {
        target: target.to_string(),
        label: screen_label(target).to_string(),
        reason: Some(reason.to_string()),
        auto: true,
    })
}

/// Builds a concise `ScreenCue` badge for the manager's own turn when they
/// click "Show this screen to [NPC]".
pub fn user_shown_cue(world: &World, ctx: &ScreenContext) -> Option<ScreenCue> {
    if !ctx.user_showing {
        return None;
    }
    if let Some(pid) = ctx.prospect_id {
        let name = world.player(pid).map(|p| p.person.full_name()).unwrap_or_else(|| format!("#{pid}"));
        let reason = ctx.offer_draft.as_ref().map(|d| format!("Offer draft: {}", d.describe()));
        return Some(ScreenCue {
            target: format!("prospect:{pid}"),
            label: format!("Showed transfer room · {name}"),
            reason,
            auto: false,
        });
    }
    if let (Some(a), Some(b)) = (ctx.compare_a, ctx.compare_b) {
        if a != b {
            let na = world.player(a).map(|p| p.person.full_name()).unwrap_or_else(|| format!("#{a}"));
            let nb = world.player(b).map(|p| p.person.full_name()).unwrap_or_else(|| format!("#{b}"));
            return Some(ScreenCue {
                target: format!("compare:{a}:{b}"),
                label: format!("Showed comparison · {na} vs {nb}"),
                reason: None,
                auto: false,
            });
        }
    }
    if let Some(pid) = ctx.player_id {
        let name = world.player(pid).map(|p| p.person.full_name()).unwrap_or_else(|| format!("#{pid}"));
        return Some(ScreenCue {
            target: format!("player:{pid}"),
            label: format!("Showed profile · {name}"),
            reason: None,
            auto: false,
        });
    }
    if let Some(cid) = ctx.club_id {
        let name = world.club(cid).map(|c| c.name.clone()).unwrap_or_else(|| format!("#{cid}"));
        return Some(ScreenCue {
            target: format!("club:{cid}"),
            label: format!("Showed club · {name}"),
            reason: None,
            auto: false,
        });
    }
    if !ctx.screen.trim().is_empty() {
        return Some(ScreenCue {
            target: ctx.screen.clone(),
            label: format!("Showed · {}", screen_label(&ctx.screen)),
            reason: None,
            auto: false,
        });
    }
    None
}

fn player_brief(world: &World, career: &Career, pid: Id) -> Option<String> {
    let p = world.player(pid)?;
    let st = career.players.get(&pid);
    let apps = st.map(|s| s.apps).unwrap_or(0);
    let goals = st.map(|s| s.goals).unwrap_or(0);
    let assists = st.map(|s| s.assists).unwrap_or(0);
    let avg = st.filter(|s| s.apps > 0).map(|s| format!("{:.2} avg", s.rating_sum / f32::from(s.apps))).unwrap_or_else(|| "no rating".into());
    let cond = st.map(|s| (s.condition * 100.0).round() as u32).unwrap_or(100);
    let wage = p.contract.as_ref().map(|c| format!("£{}/wk", c.wage_weekly)).unwrap_or_else(|| "no contract".into());
    let age = p.person.birth_date.age_on(career.date);
    Some(format!(
        "{} ({:?}, age {}, {apps} apps, {goals}G/{assists}A, {avg}, {cond}% fit, {wage})",
        p.person.full_name(),
        p.position,
        age,
    ))
}

/// Summarizes what is currently on the manager's screen beside the chat, plus
/// any live Tactics/Training/Transfer Offer edits made since the previous turn.
pub fn context_note(world: &World, career: &Career, conv: &Conversation, ctx: Option<&ScreenContext>) -> String {
    let mut lines: Vec<String> = Vec::new();

    // 1. Live board diff (works whenever the manager edits tactics/training while talking).
    let now_snap = BoardSnapshot::capture(world, career);
    if let Some(prev) = conv.board_snapshot.as_ref() {
        if let Some(diff) = now_snap.diff(prev, world) {
            lines.push(format!("Live change the manager just made on the board while talking: {diff}. React directly to this change."));
        }
    }

    // 1b. Live transfer offer draft / deal diff (when editing an offer beside a docked chat).
    if let Some(now_deal) = DealSnapshot::capture(career, ctx) {
        if let Some(prev_deal) = conv.deal_snapshot.as_ref() {
            if let Some(diff) = now_deal.diff(prev_deal, world) {
                lines.push(format!("Live change the manager just made in the Transfer Room while talking: {diff}. React directly to these numbers."));
            }
        }
    }

    let Some(ctx) = ctx else {
        return lines.join("\n");
    };

    let verb = if ctx.user_showing {
        "The manager explicitly points to what is on screen right now and asks you to look at it"
    } else {
        "Currently open beside this conversation"
    };

    // 2. Transfer Room / Prospect overlay (highest priority when bidding collaboratively).
    if let Some(pid) = ctx.prospect_id {
        if let Some(p) = world.player(pid) {
            let pname = p.person.full_name();
            let club_name = p.club_id.and_then(|c| world.club(c)).map(|c| c.name.as_str()).unwrap_or("Free agent");
            let asking = crate::career::market::asking_price(world, career, p);
            let budget = world.club(career.club_id).map(|c| c.finances.transfer_budget).unwrap_or(0);
            let wr = crate::career::market::wage_room(world, career.club_id);
            let mut bits = vec![format!(
                "{pname} ({:?}, {}, value {}, asking ~{})",
                p.position,
                club_name,
                fmt_money_brief(p.value),
                fmt_money_brief(asking)
            )];
            if let Some(draft) = ctx.offer_draft.as_ref() {
                bits.push(format!("live draft offer: {}", draft.describe()));
            }
            if let Some(d) = career.market.deals.iter().find(|d| d.player_id == pid && d.open()) {
                bits.push(format!("active deal stage: {:?} ({})", d.stage, fmt_money_brief(d.offer.fee)));
                if let Some(c) = d.counter.as_ref() {
                    bits.push(format!("counter on table: {}", fmt_money_brief(c.fee)));
                }
            }
            if let Some(fit) = crate::career::market::tac1_role_fit_for_club(world, career, p) {
                bits.push(format!(
                    "TAC1 fit in {}: {} ({}%{})",
                    fit.formation,
                    fit.best_role,
                    fit.fit_score,
                    if fit.dislikes_role { ", dislikes role" } else { "" }
                ));
            }
            bits.push(format!("club transfer budget {}, wage room {}/wk", fmt_money_brief(budget), fmt_money_brief(wr)));
            lines.push(format!("{verb}: Transfer Room — {}.", bits.join("; ")));
            return lines.join("\n");
        }
    }

    // 3. Player Comparison overlay.
    if let (Some(a), Some(b)) = (ctx.compare_a, ctx.compare_b) {
        if a != b {
            if let (Some(ba), Some(bb)) = (player_brief(world, career, a), player_brief(world, career, b)) {
                lines.push(format!("{verb}: side-by-side comparison — {ba} VS {bb}."));
                return lines.join("\n");
            }
        }
    }

    // 4. Player Profile overlay.
    if let Some(pid) = ctx.player_id {
        if let Some(brief) = player_brief(world, career, pid) {
            lines.push(format!("{verb}: player profile of {brief}."));
            return lines.join("\n");
        }
    }

    // 5. Club Page overlay.
    if let Some(cid) = ctx.club_id {
        if let Some(c) = world.club(cid) {
            lines.push(format!("{verb}: club page of {} (reputation {}).", c.name, c.reputation));
            return lines.join("\n");
        }
    }

    // 6. Active Career Screen.
    let screen = ctx.screen.as_str();
    if screen.is_empty() {
        return lines.join("\n");
    }
    let mut focused_note: Option<String> = None;
    let detail: Option<String> = match screen {
        "tactics" | "page:prep" | "page:style" | "page:roles" => career.clubs.get(&career.club_id).map(|cs| {
            let t = &cs.tactic;
            let mut s = format!(
                "formation {}, mentality {}, pressing {}, line height {}, tempo {}, width {}",
                t.formation, t.instructions.mentality, t.instructions.pressing, t.instructions.line_height, t.instructions.tempo, t.instructions.width
            );
            // Include the resolved Starting XI (handles Auto-pick too) so own-club staff can see
            // every player on the pitch, spotlighting non-natural / lower-fit / focused slots.
            let is_insider = match conv.kind {
                Kind::Staff { staff } => world.staff.iter().any(|st| st.id == staff && st.club_id == Some(career.club_id)),
                Kind::Player { player } => world.player(player).is_some_and(|p| p.club_id == Some(career.club_id)),
                Kind::Team => true,
                _ => false,
            };
            if is_insider {
                if let Some((_, slots, plans, lineup)) = resolved_tactic_board(world, career) {
                    let xi_parts: Vec<String> = slots
                        .iter()
                        .zip(plans.iter())
                        .enumerate()
                        .map(|(idx, (slot, plan))| {
                            let spot = spot_label(slot);
                            let role_name = plan.role.info().name;
                            match lineup.get(idx).and_then(|id| *id).and_then(|pid| world.player(pid)) {
                                Some(p) => {
                                    let (score, tier) = slot_suitability(p, slot.position, plan.role);
                                    let spotlight = score < 82 || p.position != slot.position || ctx.focused_slot == Some(idx);
                                    if spotlight {
                                        format!(
                                            "{spot} {} [{role_name}, {score}% {tier}, {}]",
                                            p.person.full_name(),
                                            positions_summary(p)
                                        )
                                    } else {
                                        format!("{spot} {} ({score}%)", p.person.last_name)
                                    }
                                }
                                None => format!("{spot} EMPTY ({role_name})"),
                            }
                        })
                        .collect();
                    if !xi_parts.is_empty() {
                        s.push_str(&format!("; current XI: {}", xi_parts.join(", ")));
                    }
                    let mut leave_entries: Vec<(Id, String)> = career
                        .talk
                        .comms
                        .leave
                        .iter()
                        .filter(|&(_, &until)| until > career.date)
                        .filter_map(|(&pid, _)| {
                            let p = world.player(pid).filter(|p| p.club_id == Some(career.club_id))?;
                            let note = leave_status_note(world, career, pid)?;
                            let saved = (!t.auto_select)
                                .then(|| t.lineup.iter().position(|id| *id == Some(pid)))
                                .flatten()
                                .and_then(|idx| slots.get(idx))
                                .map(|slot| format!(" [pencilled into saved XI at {}]", spot_label(slot)))
                                .unwrap_or_default();
                            Some((pid, format!("{} ({note}){saved}", p.person.full_name())))
                        })
                        .collect();
                    leave_entries.sort_by_key(|(pid, _)| *pid);
                    if !leave_entries.is_empty() {
                        let summary: Vec<String> = leave_entries.into_iter().map(|(_, txt)| txt).collect();
                        s.push_str(&format!("; players on leave: {}", summary.join(", ")));
                    }
                    if let Some(fidx) = ctx.focused_slot {
                        if let (Some(slot), Some(plan)) = (slots.get(fidx), plans.get(fidx)) {
                            let spot = spot_label(slot);
                            let role_name = plan.role.info().name;
                            let who_here = match lineup.get(fidx).and_then(|id| *id).and_then(|pid| world.player(pid)) {
                                Some(p) => {
                                    let (score, tier) = slot_suitability(p, slot.position, plan.role);
                                    format!("{} ({score}% {tier}; {})", p.person.full_name(), positions_summary(p))
                                }
                                None => "empty".into(),
                            };
                            focused_note = Some(format!(
                                "Manager currently has pitch slot selected: {spot} ({role_name}) — currently {who_here}."
                            ));
                        }
                    }
                }
            }
            // If pitching tactics to an external transfer target or his camp, show his exact TAC1 role fit.
            let target_pid = match conv.kind {
                Kind::Player { player } | Kind::Agent { player } | Kind::Guardian { player } => Some(player),
                _ => None,
            };
            if let Some(p) = target_pid.and_then(|id| world.player(id)).filter(|p| p.club_id != Some(career.club_id)) {
                if let Some(fit) = crate::career::market::tac1_role_fit_for_club(world, career, p) {
                    s.push_str(&format!(
                        "; {} fits {} role at {}% ({}{})",
                        p.person.first_name,
                        fit.best_role,
                        fit.fit_score,
                        if fit.in_formation { "spot exists in current shape" } else { "would need shape tweak" },
                        if fit.dislikes_role { ", dislikes this role" } else { "" }
                    ));
                }
            }
            s
        }),
        "training" | "page:develop" => {
            let tom = if now_snap.tomorrow_sessions.is_empty() {
                "Rest".to_string()
            } else {
                now_snap.tomorrow_sessions.join(", ")
            };
            Some(format!("tomorrow's sessions: {tom}; {} players on light load", now_snap.light_load_count))
        }
        "page:medical" | "states" => {
            let injured: Vec<String> = world
                .squad(career.club_id)
                .filter_map(|p| {
                    let days = career.players.get(&p.id).map(|s| s.injury_days).unwrap_or(0);
                    (days > 0).then(|| format!("{} ({days}d)", p.person.full_name()))
                })
                .take(4)
                .collect();
            let tired: Vec<String> = world
                .squad(career.club_id)
                .filter_map(|p| {
                    let cond = career.players.get(&p.id).map(|s| s.condition).unwrap_or(1.0);
                    (cond < 0.82).then(|| format!("{} ({}%)", p.person.full_name(), (cond * 100.0).round() as u32))
                })
                .take(4)
                .collect();
            Some(format!(
                "injured: {}; fatigued: {}",
                if injured.is_empty() { "none".into() } else { injured.join(", ") },
                if tired.is_empty() { "none".into() } else { tired.join(", ") }
            ))
        }
        "page:finances" | "page:fairplay" | "club" | "board" => world.club(career.club_id).map(|c| {
            let conf = career.clubs.get(&career.club_id).map(|cs| cs.board_confidence.round() as i32).unwrap_or(50);
            format!(
                "balance £{}, transfer budget £{}, wage budget £{}/wk, board confidence {}%",
                c.finances.balance, c.finances.transfer_budget, c.finances.wage_budget_weekly, conf
            )
        }),
        "kickfeed" => {
            let recent: Vec<String> = career
                .kickfeed
                .posts
                .iter()
                .rev()
                .take(2)
                .map(|p| format!("\"{}\"", p.text.chars().take(70).collect::<String>()))
                .collect();
            (!recent.is_empty()).then(|| format!("latest posts: {}", recent.join(" | ")))
        }
        "recruitment" | "transfers" | "page:deals" => Some(format!(
            "{} shortlisted targets, {} active transfer deals",
            career.market.shortlist.len(),
            career.market.deals.len()
        )),
        _ => None,
    };

    if ctx.user_showing || detail.is_some() {
        match detail {
            Some(d) => lines.push(format!("{verb}: {} ({d}).", screen_label(screen))),
            None => lines.push(format!("{verb}: {}.", screen_label(screen))),
        }
    }
    if let Some(fnote) = focused_note {
        lines.push(fnote);
    }
    lines.join("\n")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::career::{self, Career, Seat};
    use crate::model::StaffRole;
    use crate::talk::chat;
    use crate::{generate, Pack};

    fn fixture() -> (World, Career) {
        let pack = Pack::england();
        let mut w = generate(&pack, 42);
        let cid = w.clubs[0].id;
        let c = career::new_career(&mut w, cid, Seat::club(false, true)).unwrap();
        (w, c)
    }

    #[test]
    fn role_allowlists_gate_screens_cleanly() {
        let (w, mut c) = fixture();
        let physio = w.staff.iter().find(|s| s.club_id == Some(c.club_id) && matches!(s.role, StaffRole::Physio | StaffRole::HeadPhysio | StaffRole::FitnessCoach));
        if let Some(s) = physio {
            let id = chat::start(&w, &mut c, Kind::Staff { staff: s.id }).unwrap();
            let conv = c.talk.conversations.iter().find(|x| x.id == id).unwrap();
            // Physio can open medical room and training, but not finances.
            assert!(resolve_cue(&w, &c, conv, "medical", Some("Checking knocks".into())).is_some_and(|q| q.target == "page:medical" && q.auto));
            assert!(resolve_cue(&w, &c, conv, "page:finances", None).is_none());
        }
        let owner_id = w.club(c.club_id).unwrap().owner_id;
        let id = chat::start(&w, &mut c, Kind::Owner { owner: owner_id }).unwrap();
        let conv = c.talk.conversations.iter().find(|x| x.id == id).unwrap();
        assert!(resolve_cue(&w, &c, conv, "finances", None).is_some_and(|q| q.target == "page:finances"));
        assert!(resolve_cue(&w, &c, conv, "tactics", None).is_none());
    }

    #[test]
    fn resolves_player_compare_by_name_and_respects_phone_auto_flag() {
        let (w, mut c) = fixture();
        let squad: Vec<_> = w.squad(c.club_id).take(2).collect();
        let a = squad[0];
        let b = squad[1];
        let id = chat::start_with(
            &w,
            &mut c,
            Kind::Agent { player: a.id },
            chat::Opening { method: Method::Phone, subject: super::super::comms::Subject::Contract, urgent: false, ..Default::default() },
        )
        .unwrap();
        let conv = c.talk.conversations.iter().find(|x| x.id == id).unwrap();
        let cue = resolve_cue(
            &w,
            &c,
            conv,
            &format!("compare:{}|{}", a.person.full_name(), b.person.full_name()),
            Some("Wage & stats comparison".into()),
        )
        .expect("compare cue");
        assert_eq!(cue.target, format!("compare:{}:{}", a.id, b.id));
        assert!(!cue.auto, "phone calls should show a clickable card rather than auto-hijacking");
    }

    #[test]
    fn board_snapshot_detects_live_tactics_edits() {
        let (w, mut c) = fixture();
        let before = BoardSnapshot::capture(&w, &c);
        if let Some(cs) = c.clubs.get_mut(&c.club_id) {
            cs.tactic.formation = "4-2-3-1".into();
            cs.tactic.instructions.pressing = (cs.tactic.instructions.pressing + 2).min(5);
        }
        let after = BoardSnapshot::capture(&w, &c);
        let diff = after.diff(&before, &w).expect("diff detected");
        assert!(diff.contains("4-2-3-1") || diff.contains("pressing"));
    }

    #[test]
    fn meeting_topics_produce_screen_cues() {
        assert_eq!(cue_for_topic(agenda::Topic::Medical).map(|q| q.target), Some("page:medical".into()));
        assert_eq!(cue_for_topic(agenda::Topic::TrainingReview).map(|q| q.target), Some("training".into()));
        assert_eq!(cue_for_topic(agenda::Topic::Recruitment).map(|q| q.target), Some("recruitment".into()));
        assert_eq!(cue_for_topic(agenda::Topic::Facilities).map(|q| q.target), Some("facilities".into()));
    }

    #[test]
    fn tactics_context_includes_resolved_xi_and_focused_slot() {
        let (w, mut c) = fixture();
        let staff = w
            .staff
            .iter()
            .find(|s| s.club_id == Some(c.club_id))
            .expect("club staff")
            .id;
        let id = chat::start(&w, &mut c, Kind::Staff { staff }).unwrap();
        let conv = c.talk.conversations.iter().find(|x| x.id == id).unwrap();
        let ctx = ScreenContext {
            screen: "tactics".into(),
            focused_slot: Some(0),
            ..Default::default()
        };
        let note = context_note(&w, &c, conv, Some(&ctx));
        assert!(note.contains("current XI:"), "expected resolved XI in tactics context: {note}");
        assert!(note.contains("Manager currently has pitch slot selected: GK"), "expected focused slot note: {note}");
    }
}
