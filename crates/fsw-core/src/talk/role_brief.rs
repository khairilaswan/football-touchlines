//! Shared Role Briefing Builder used by BOTH KickChat (`src-tauri/src/phone.rs`)
//! and regular face-to-face / phone talks (`talk::prompt`).
//!
//! Ensures every NPC speaks strictly through their own role and affiliation:
//! - Club insiders (staff, squad, owner/board) speak as part of the club with
//!   domain-specific save data (scouts get shortlist/recruitment/profile gaps,
//!   physios get injuries/fatigue, analysts get opposition/match stats, etc.).
//! - Outsiders (agents, journalists, external players, guardians, external staff)
//!   NEVER speak as if they work for the manager's club; agents get their real
//!   client roster (and agency clients) so they can pitch actual players from the save.
//! - Out-of-lane questions are deflected to the right specialist by default,
//!   while allowing an NPC to offer a personal take with a caveat if the manager
//!   insists or the NPC is willing (high trust / outspoken personality).

use super::facts::Topic;
use super::{club_of, name, relations, role_text, Who};
use crate::career::{market, Career};
use crate::model::{Id, Player, Position, StaffRole, World};

/// Role-scoped grounding package injected into both KickChat and regular talks.
#[derive(Debug, Clone)]
pub struct RoleBrief {
    /// True if this person works at the user's club.
    pub insider: bool,
    /// Explicit identity & affiliation line (prevents outsiders saying "we" for the club).
    pub affiliation: String,
    /// Short description of this person's primary job remit.
    pub domain: String,
    /// Guardrail for staying in lane, reframing cross-domain issues through their lens,
    /// and handling out-of-lane questions when pressed/willing.
    pub boundary_rule: String,
    /// Whether this NPC is willing to share a personal out-of-lane opinion if asked/pressed.
    pub willing_out_of_lane: bool,
    /// Grounded bullet points built strictly from real save data for this role.
    pub facts: Vec<String>,
    /// Compact 1-line lens for multi-speaker group chat prompts.
    pub group_lens: String,
    /// Fact topics relevant to this role (for `prompt::focus`).
    pub topics: Vec<Topic>,
}

impl RoleBrief {
    /// Renders a clean, prompt-ready section for DM or face-to-face system prompts.
    pub fn render_block(&self) -> String {
        let mut lines = vec![
            self.affiliation.clone(),
            format!("Primary remit: {}", self.domain),
            self.boundary_rule.clone(),
        ];
        if !self.facts.is_empty() {
            lines.push("Role-specific facts you actually know right now:".into());
            lines.extend(self.facts.iter().cloned());
        }
        lines.join("\n")
    }
}

fn fmt_money(v: i64) -> String {
    let abs = v.unsigned_abs();
    let sign = if v < 0 { "-" } else { "" };
    if abs >= 1_000_000 {
        format!("{sign}£{:.1}M", abs as f64 / 1_000_000.0)
    } else if abs >= 1_000 {
        format!("{sign}£{}k", abs / 1_000)
    } else {
        format!("{sign}£{abs}")
    }
}

fn boundary_text(domain: &str, deflect_hint: &str, cross_lens_example: &str, willing: bool) -> String {
    let override_rule = if willing {
        "However, if the manager explicitly insists or asks for your personal take outside your remit, you trust them enough to offer a brief honest opinion after noting it isn't your department."
    } else {
        "Only offer a cautious personal opinion outside your remit if the manager explicitly insists and presses you for it, making clear it's just a personal view."
    };
    format!(
        "Role discipline: Stay inside your primary remit ({domain}). Do NOT volunteer advice outside your lane unless asked. \
         If another club issue connects to your job, frame it strictly through your own lens ({cross_lens_example}). \
         If asked about something outside your remit, politely note it isn't your department and point to {deflect_hint}. {override_rule}"
    )
}

fn is_willing_out_of_lane(world: &World, career: &Career, who: Who) -> bool {
    let trust = relations::get(world, career, who, Who::User).trust;
    if trust >= 25 {
        return true;
    }
    match who {
        Who::Staff(id) => world.staff.iter().find(|s| s.id == id).is_some_and(|s| {
            matches!(s.role, StaffRole::AssistantManager | StaffRole::DirectorOfFootball | StaffRole::Manager)
                || s.personality.controversy >= 62
                || s.personality.ambition >= 72
        }),
        Who::Owner(_) | Who::Journalist(_) => true,
        Who::Agent(id) => world.agents.iter().find(|a| a.id == id).is_some_and(|a| a.network >= 65 || a.personality.ambition >= 65),
        Who::Player(id) => world.player(id).is_some_and(|p| p.hidden.personality.controversy >= 65 || p.attributes.leadership >= 72),
        Who::Guardian(_) | Who::Referee(_) | Who::User => false,
    }
}

fn next_fixture_line(world: &World, career: &Career) -> Option<String> {
    let f = career
        .season
        .fixtures
        .iter()
        .filter(|f| f.date >= career.date && f.result.is_none() && (f.home == career.club_id || f.away == career.club_id))
        .min_by_key(|f| f.date)?;
    let opp_id = if f.home == career.club_id { f.away } else { f.home };
    let venue = if f.home == career.club_id { "home" } else { "away" };
    let opp = world.club(opp_id)?;
    Some(format!("- Next match: vs {} ({venue}) on {}.", opp.name, f.date))
}

fn last_fixture_line(world: &World, career: &Career) -> Option<String> {
    let f = career
        .season
        .fixtures
        .iter()
        .filter(|f| f.result.is_some() && (f.home == career.club_id || f.away == career.club_id))
        .max_by_key(|f| f.date)?;
    let res = f.result.as_ref()?;
    let opp_id = if f.home == career.club_id { f.away } else { f.home };
    let (us, them) = if f.home == career.club_id {
        (res.home_goals, res.away_goals)
    } else {
        (res.away_goals, res.home_goals)
    };
    let opp = world.club(opp_id)?;
    Some(format!("- Last match: {us}-{them} vs {} on {}.", opp.name, f.date))
}

/// Summarises squad-level attribute/age gaps specifically framed as player profiles to scout.
fn squad_profile_gaps_for_recruitment(world: &World, career: &Career) -> Vec<String> {
    let mut squad: Vec<&Player> = world.squad(career.club_id).filter(|p| p.position != Position::GK).collect();
    if squad.is_empty() {
        return Vec::new();
    }
    squad.sort_by_key(|p| std::cmp::Reverse(p.ability));
    let core: Vec<&Player> = squad.into_iter().take(16).collect();
    let n = core.len() as f64;
    let avg_stamina = core.iter().map(|p| f64::from(p.attributes.stamina)).sum::<f64>() / n;
    let avg_pace = core.iter().map(|p| f64::from(p.attributes.pace)).sum::<f64>() / n;
    let avg_heading = core.iter().map(|p| f64::from(p.attributes.heading)).sum::<f64>() / n;
    let avg_age = core.iter().map(|p| f64::from(p.person.birth_date.age_on(career.date))).sum::<f64>() / n;

    let mut gaps = Vec::new();
    if avg_stamina < 68.0 {
        gaps.push(format!(
            "- Recruitment profile insight: squad outfield stamina averages {:.0}/100 — worth scouting high-stamina, high-work-rate profiles.",
            avg_stamina
        ));
    }
    if avg_pace < 67.0 {
        gaps.push(format!(
            "- Recruitment profile insight: squad pace averages {:.0}/100 — scouting quicker wide/transition profiles would add threat.",
            avg_pace
        ));
    }
    if avg_heading < 63.0 {
        gaps.push(format!(
            "- Recruitment profile insight: aerial presence averages {:.0}/100 — taller, aerially dominant profiles could help.",
            avg_heading
        ));
    }
    if avg_age >= 28.0 {
        gaps.push(format!(
            "- Recruitment profile insight: core outfield average age is {:.1} — scouting younger U23 prospects would refresh the cycle.",
            avg_age
        ));
    }
    gaps
}

/// Builds a real, grounded client dossier for an Agent (their direct clients + agency colleagues).
fn agent_facts(world: &World, career: &Career, agent_id: Id) -> (String, Vec<String>) {
    let mut facts = Vec::new();
    let user_club_id = career.club_id;
    let user_club_name = world.club(user_club_id).map(|c| c.name.as_str()).unwrap_or("the club");
    let club_rep = world.club(user_club_id).map(|c| i32::from(c.reputation)).unwrap_or(55);
    let club_budget = world.club(user_club_id).map(|c| c.finances.transfer_budget).unwrap_or(0).max(0);

    let agent = world.agents.iter().find(|a| a.id == agent_id);
    let agency_id = agent.map(|a| a.agency_id);
    let agency_name = agency_id
        .and_then(|aid| world.agencies.iter().find(|ag| ag.id == aid))
        .map(|ag| ag.name.clone())
        .unwrap_or_else(|| "independent representation".into());

    // Direct clients currently AT the manager's club.
    let mut at_club: Vec<&Player> = world
        .players
        .iter()
        .filter(|p| p.agent_id == Some(agent_id) && p.club_id == Some(user_club_id))
        .collect();
    at_club.sort_by_key(|p| std::cmp::Reverse(p.ability));
    if !at_club.is_empty() {
        let list: Vec<String> = at_club
            .iter()
            .take(4)
            .map(|p| {
                let end = p.contract.as_ref().map(|ct| ct.expires.to_string()).unwrap_or_else(|| "short-term".into());
                let mood = career.talk.mood(p.id);
                format!(
                    "{} ({:?}, {}yo, contract until {end}, mood {mood})",
                    p.person.full_name(),
                    p.position,
                    p.person.birth_date.age_on(career.date)
                )
            })
            .collect();
        facts.push(format!("- Your clients currently at {user_club_name}: {}.", list.join("; ")));
    }

    // Direct clients OUTSIDE the manager's club (and if few, agency-mates too!) that the agent can genuinely pitch.
    let mut direct_external: Vec<&Player> = world
        .players
        .iter()
        .filter(|p| p.agent_id == Some(agent_id) && p.club_id != Some(user_club_id))
        .collect();

    let mut agency_external: Vec<&Player> = if direct_external.len() < 3 {
        if let Some(ag_id) = agency_id {
            let fellow_agents: Vec<Id> = world.agents.iter().filter(|a| a.agency_id == ag_id && a.id != agent_id).map(|a| a.id).collect();
            world
                .players
                .iter()
                .filter(|p| p.club_id != Some(user_club_id) && p.agent_id.is_some_and(|id| fellow_agents.contains(&id)))
                .collect()
        } else {
            Vec::new()
        }
    } else {
        Vec::new()
    };

    // Rank candidates by realistic fit to the manager's club level & affordability (plus expiring deals / free agents!).
    let rank_client = |p: &&Player| -> i32 {
        let ab = i32::from(p.ability);
        let pot = i32::from(p.hidden.potential);
        let target_lvl = (club_rep - 4).clamp(45, 86);
        let level_gap = (ab - target_lvl).abs();
        let mut score = 80 - level_gap * 2 + (pot - ab).clamp(0, 20);
        if p.club_id.is_none() {
            score += 18; // free agent!
        } else if p.contract.as_ref().is_some_and(|ct| career.date.days_until(ct.expires) <= 365) {
            score += 14; // expiring within a year!
        }
        let ask = market::asking_price(world, career, p);
        if club_budget > 0 && ask > club_budget * 2 {
            score -= 22;
        }
        score
    };

    direct_external.sort_by_key(|p| std::cmp::Reverse(rank_client(p)));
    agency_external.sort_by_key(|p| std::cmp::Reverse(rank_client(p)));

    let mut pitched = Vec::new();
    for p in direct_external.into_iter().take(4) {
        pitched.push((p, "your direct client"));
    }
    for p in agency_external.into_iter().take(5usize.saturating_sub(pitched.len())) {
        pitched.push((p, "agency client"));
    }

    if !pitched.is_empty() {
        facts.push(format!(
            "- Real clients on your books you can recommend/pitch to {user_club_name} (ONLY pitch players from this exact list, never invent names):"
        ));
        for (p, tag) in pitched {
            let age = p.person.birth_date.age_on(career.date);
            let club_lbl = p
                .club_id
                .and_then(|cid| world.club(cid))
                .map(|c| c.name.as_str())
                .unwrap_or("Free agent");
            let fee_lbl = if p.club_id.is_none() {
                "free transfer".to_string()
            } else {
                let ask = market::asking_price(world, career, p);
                format!("est. {}", fmt_money(ask))
            };
            let exp_lbl = p
                .contract
                .as_ref()
                .map(|ct| {
                    if career.date.days_until(ct.expires) <= 365 {
                        format!(", contract expiring {}", ct.expires)
                    } else {
                        format!(", contracted until {}", ct.expires)
                    }
                })
                .unwrap_or_default();
            facts.push(format!(
                "  * {} ({:?}, {}yo, {}, {tag} — {club_lbl}, {fee_lbl}{exp_lbl})",
                p.person.full_name(),
                p.position,
                age,
                p.person.nationality
            ));
        }
    } else {
        facts.push("- You have no obvious available external clients suited to their budget right now, so ask what position/profile they want you to hunt for on the market.".into());
    }

    // Active deals involving this agent at the manager's club.
    for d in career.market.deals.iter().filter(|d| d.to == user_club_id && d.open()) {
        if let Some(p) = world.player(d.player_id) {
            if p.agent_id == Some(agent_id) {
                facts.push(format!(
                    "- Live transfer deal with {user_club_name}: {} (stage: {:?}, fee {}).",
                    p.person.full_name(),
                    d.stage,
                    fmt_money(d.offer.fee)
                ));
            }
        }
    }

    (agency_name, facts)
}

/// Builds a role-scoped briefing for any `Who` in the world.
pub fn build(world: &World, career: &Career, who: Who) -> RoleBrief {
    let user_club_id = career.club_id;
    let user_club_name = world.club(user_club_id).map(|c| c.name.as_str()).unwrap_or("the club");
    let person_name = name(world, career, who);
    let role_lbl = role_text(world, career, who);
    let at_user_club = club_of(world, career, who) == Some(user_club_id);
    let willing = is_willing_out_of_lane(world, career, who);

    match who {
        Who::Agent(aid) => {
            let (agency_name, facts) = agent_facts(world, career, aid);
            let domain = "player representation, pitching available clients from your agency, contracts, wages, and transfer deals".to_string();
            RoleBrief {
                insider: false,
                affiliation: format!(
                    "You are {person_name}, an INDEPENDENT football agent at {agency_name}. \
                     You do NOT work for {user_club_name} — NEVER refer to {user_club_name} as 'we', 'us', or 'our team', and do not talk like a member of their squad or coaching staff."
                ),
                boundary_rule: boundary_text(
                    &domain,
                    "their own scouts or coaching staff for internal squad matters",
                    "if they mention a tactical or fitness weakness, immediately turn it into a pitch for one of your clients who solves it",
                    willing,
                ),
                domain,
                willing_out_of_lane: willing,
                facts,
                group_lens: format!("Independent agent ({agency_name}): speaks strictly about clients, availability, and deals; never says 'we' for {user_club_name}"),
                topics: vec![Topic::Transfer, Topic::Contract, Topic::Morale],
            }
        }

        Who::Journalist(jid) => {
            let outlet = world
                .journalists
                .iter()
                .find(|j| j.id == jid)
                .and_then(|j| world.media_outlets.iter().find(|o| o.id == j.outlet_id))
                .map(|o| o.name.clone())
                .unwrap_or_else(|| "the press".into());
            let beat = world
                .journalists
                .iter()
                .find(|j| j.id == jid)
                .map(|j| j.beat.clone())
                .unwrap_or_else(|| "football".into());
            let mut facts = Vec::new();
            if let Some(nf) = next_fixture_line(world, career) {
                facts.push(nf);
            }
            if let Some(lf) = last_fixture_line(world, career) {
                facts.push(lf);
            }
            let headlines: Vec<String> = career
                .news
                .items
                .iter()
                .rev()
                .take(3)
                .map(|n| n.headline.clone())
                .collect();
            if !headlines.is_empty() {
                facts.push(format!("- Recent public headlines: {}.", headlines.join(" | ")));
            }
            let domain = format!("football journalism ({outlet}, beat: {beat}), rumours, quotes, and public narratives");
            RoleBrief {
                insider: false,
                affiliation: format!(
                    "You are {person_name}, a journalist for {outlet}. You are OUTSIDE {user_club_name} — never refer to {user_club_name} as 'we' or 'our team'."
                ),
                boundary_rule: boundary_text(
                    &domain,
                    "their own club staff",
                    "always listen like a reporter looking for angles, rumours, or quotes",
                    willing,
                ),
                domain,
                willing_out_of_lane: willing,
                facts,
                group_lens: format!("Journalist ({outlet}): outsider looking for stories, rumours, and angles"),
                topics: vec![Topic::Result, Topic::Table, Topic::Transfer, Topic::Media],
            }
        }

        Who::Guardian(pid) => {
            let p = world.player(pid);
            let pname = p.map(|x| x.person.full_name()).unwrap_or_else(|| "your son".into());
            let age = p.map(|x| x.person.birth_date.age_on(career.date)).unwrap_or(17);
            let pclub = p
                .and_then(|x| x.club_id)
                .and_then(|cid| world.club(cid))
                .map(|c| c.name.as_str())
                .unwrap_or("unattached");
            let mut facts = vec![format!("- Your son: {pname} ({age}yo, currently at {pclub}).")];
            if let Some(st) = career.players.get(&pid) {
                if st.injury_days > 0 {
                    facts.push(format!("- {pname} is currently injured ({} days remaining).", st.injury_days));
                }
            }
            let domain = format!("your son {pname}'s welfare, education, playing pathway, and long-term development");
            RoleBrief {
                insider: false,
                affiliation: format!(
                    "You are {person_name}, the parent/guardian of {pname}. You are OUTSIDE {user_club_name}'s staff — speak protectively as a parent, never as a club employee."
                ),
                boundary_rule: boundary_text(
                    &domain,
                    "his agent or the club's recruitment staff for formal business",
                    "frame everything around what is safest and best for your son's growth and stability",
                    willing,
                ),
                domain,
                willing_out_of_lane: willing,
                facts,
                group_lens: format!("Parent/guardian of {pname}: focused strictly on his welfare and pathway"),
                topics: vec![Topic::Academy, Topic::Transfer, Topic::Morale, Topic::Promise],
            }
        }

        Who::Owner(oid) => {
            let mut facts = Vec::new();
            if at_user_club {
                if let Some(cs) = career.clubs.get(&user_club_id) {
                    facts.push(format!(
                        "- Board confidence: {:.0}/100. Expected league finish: #{}.",
                        cs.board_confidence, cs.expected_position
                    ));
                }
                if let Some(cl) = world.club(user_club_id) {
                    facts.push(format!(
                        "- Club finances: transfer budget {}, spare wage room {}/wk.",
                        fmt_money(cl.finances.transfer_budget),
                        fmt_money(market::wage_room(world, user_club_id))
                    ));
                }
                if let Some(lf) = last_fixture_line(world, career) {
                    facts.push(lf);
                }
                let domain = "club ownership, finances, budgets, board expectations, and long-term ambition".to_string();
                RoleBrief {
                    insider: true,
                    affiliation: format!("You are {person_name}, the owner/chairman of {user_club_name}."),
                    boundary_rule: boundary_text(
                        &domain,
                        "your coaching staff or scouts for day-to-day training and scouting details",
                        "frame results, transfers, and squad issues through financial sense, club stature, and board objectives",
                        willing,
                    ),
                    domain,
                    willing_out_of_lane: willing,
                    facts,
                    group_lens: "Club owner: focuses on budgets, board targets, and long-term club direction".into(),
                    topics: vec![Topic::Board, Topic::Finance, Topic::Result, Topic::Table],
                }
            } else {
                let their_club = world
                    .clubs
                    .iter()
                    .find(|c| c.owner_id == oid)
                    .map(|c| c.name.as_str())
                    .unwrap_or("another club");
                let domain = format!("ownership of {their_club} and club-to-club relations");
                RoleBrief {
                    insider: false,
                    affiliation: format!("You are {person_name}, owner of {their_club}. You do NOT work for {user_club_name}."),
                    boundary_rule: boundary_text(&domain, "their own board", "speak strictly as a rival/fellow club owner", willing),
                    domain,
                    willing_out_of_lane: willing,
                    facts,
                    group_lens: format!("Owner of {their_club}: external club chairman"),
                    topics: vec![Topic::Transfer, Topic::Finance, Topic::Board],
                }
            }
        }

        Who::Player(pid) => {
            let p = world.player(pid);
            let mut facts = Vec::new();
            if at_user_club {
                if let Some(pl) = p {
                    let st = career.players.get(&pid);
                    let apps = st.map(|s| s.apps).unwrap_or(0);
                    let goals = st.map(|s| s.goals).unwrap_or(0);
                    let assists = st.map(|s| s.assists).unwrap_or(0);
                    let cond = st.map(|s| s.condition * 100.0).unwrap_or(95.0);
                    let inj = st.map(|s| s.injury_days).unwrap_or(0);
                    let mood = career.talk.mood(pid);
                    facts.push(format!(
                        "- Your own status: {:?}, {}yo, mood {mood}/100, condition {:.0}%, season: {apps} apps, {goals} goals, {assists} assists{}.",
                        pl.position,
                        pl.person.birth_date.age_on(career.date),
                        cond,
                        if inj > 0 { format!(", injured ({inj}d left)") } else { String::new() }
                    ));
                }
                if let Some(nf) = next_fixture_line(world, career) {
                    facts.push(nf);
                }
                let domain = "your own game, playing time, fitness, dressing-room spirit, and helping the team on the pitch".to_string();
                RoleBrief {
                    insider: true,
                    affiliation: format!("You are {person_name}, a player in {user_club_name}'s squad."),
                    boundary_rule: boundary_text(
                        &domain,
                        "the coaching staff or scouts for management/recruitment decisions",
                        "speak from a player's dressing-room and on-pitch perspective — never pretend to be a scout or board director",
                        willing,
                    ),
                    domain,
                    willing_out_of_lane: willing,
                    facts,
                    group_lens: format!("Squad player ({role_lbl}): speaks from a player & dressing-room perspective"),
                    topics: vec![Topic::Morale, Topic::Promise, Topic::Result, Topic::Injury, Topic::Transfer],
                }
            } else {
                let their_club = p
                    .and_then(|x| x.club_id)
                    .and_then(|cid| world.club(cid))
                    .map(|c| c.name.as_str())
                    .unwrap_or("free agent");
                if let Some(pl) = p {
                    facts.push(format!(
                        "- You play as a {:?} ({}yo) for {their_club}.",
                        pl.position,
                        pl.person.birth_date.age_on(career.date)
                    ));
                }
                let domain = format!("your own playing career at {their_club} and personal football chat");
                RoleBrief {
                    insider: false,
                    affiliation: format!(
                        "You are {person_name}, a footballer at {their_club}. You do NOT play for {user_club_name} — never say 'we' for {user_club_name}."
                    ),
                    boundary_rule: boundary_text(
                        &domain,
                        "your agent for formal contract or transfer negotiations",
                        "speak as an external player focused on your own career",
                        willing,
                    ),
                    domain,
                    willing_out_of_lane: willing,
                    facts,
                    group_lens: format!("External player ({their_club}): speaks strictly as an outsider"),
                    topics: vec![Topic::Transfer, Topic::Morale, Topic::Result],
                }
            }
        }

        Who::Staff(sid) => build_staff_brief(world, career, sid, &person_name, &role_lbl, at_user_club, willing),

        Who::Referee(_) | Who::User => RoleBrief {
            insider: false,
            affiliation: format!("You are {person_name} ({role_lbl})."),
            domain: "officiating and laws of the game".into(),
            boundary_rule: "Stay neutral and strictly within your role.".into(),
            willing_out_of_lane: false,
            facts: Vec::new(),
            group_lens: role_lbl,
            topics: vec![Topic::Result],
        },
    }
}

fn build_staff_brief(
    world: &World,
    career: &Career,
    sid: Id,
    person_name: &str,
    role_lbl: &str,
    at_user_club: bool,
    willing: bool,
) -> RoleBrief {
    let user_club_id = career.club_id;
    let user_club_name = world.club(user_club_id).map(|c| c.name.as_str()).unwrap_or("the club");
    let staff = world.staff.iter().find(|s| s.id == sid);

    if !at_user_club {
        let their_club = staff
            .and_then(|s| s.club_id)
            .and_then(|cid| world.club(cid))
            .map(|c| c.name.as_str())
            .unwrap_or("unattached");
        let domain = format!("your football work at {their_club} ({role_lbl}) and general football contacts");
        return RoleBrief {
            insider: false,
            affiliation: format!(
                "You are {person_name}, {role_lbl} at {their_club}. You do NOT work for {user_club_name} — never refer to {user_club_name} as 'we' or 'our team'."
            ),
            boundary_rule: boundary_text(
                &domain,
                "their own backroom staff at their club",
                "speak as an external football colleague/contact",
                willing,
            ),
            domain,
            willing_out_of_lane: willing,
            facts: Vec::new(),
            group_lens: format!("External {role_lbl} ({their_club}): colleague outside {user_club_name}"),
            topics: vec![Topic::Transfer, Topic::Result, Topic::Scouting],
        };
    }

    let role = staff.map(|s| s.role).unwrap_or(StaffRole::Coach);
    let is_board = world.club_board(user_club_id).any(|b| b.id == sid);
    if is_board {
        let mut facts = Vec::new();
        if let Some(cs) = career.clubs.get(&user_club_id) {
            facts.push(format!("- Board confidence: {:.0}/100, expected league position: #{}.", cs.board_confidence, cs.expected_position));
        }
        if let Some(cl) = world.club(user_club_id) {
            facts.push(format!(
                "- Budgets: transfer {}, spare wage room {}/wk.",
                fmt_money(cl.finances.transfer_budget),
                fmt_money(market::wage_room(world, user_club_id))
            ));
        }
        let domain = "boardroom oversight, club finances, commercial strategy, and governance".to_string();
        return RoleBrief {
            insider: true,
            affiliation: format!("You are {person_name}, {role_lbl} on {user_club_name}'s board."),
            boundary_rule: boundary_text(
                &domain,
                "the football staff or scouts for tactical/pitch details",
                "frame recruitment and performance strictly in terms of financial prudence and club objectives",
                willing,
            ),
            domain,
            willing_out_of_lane: willing,
            facts,
            group_lens: format!("{role_lbl} (Board): focuses on finances, strategy, and club goals"),
            topics: vec![Topic::Board, Topic::Finance, Topic::Table, Topic::Transfer],
        };
    }

    match role {
        StaffRole::Scout | StaffRole::ChiefScout | StaffRole::RecruitmentAnalyst => {
            let mut facts = market::recruitment_briefing(world, career, user_club_id);
            facts.extend(squad_profile_gaps_for_recruitment(world, career));
            if facts.is_empty() {
                facts.push("- No active shortlist entries yet — ask the manager which positions or profiles to scout.".into());
            }
            let domain = "scouting, transfer recommendations, shortlisted targets, and matching player profiles to squad needs".to_string();
            RoleBrief {
                insider: true,
                affiliation: format!("You are {person_name}, {role_lbl} at {user_club_name}."),
                boundary_rule: boundary_text(
                    &domain,
                    "the Physio, Fitness Coach, or Assistant Manager for day-to-day fitness/training/selection",
                    "if squad stamina, pace, or age is weak, frame it strictly as scouting high-stamina/quicker/younger transfer targets — NEVER prescribe training drills or medical treatment",
                    willing,
                ),
                domain,
                willing_out_of_lane: willing,
                facts,
                group_lens: format!("{role_lbl}: focuses on scouted players, shortlist, and recruitment profiles"),
                topics: vec![Topic::Scouting, Topic::Transfer],
            }
        }

        StaffRole::DirectorOfFootball | StaffRole::TechnicalDirector | StaffRole::LoanManager => {
            let mut facts = market::recruitment_briefing(world, career, user_club_id);
            let expiring: Vec<String> = world
                .squad(user_club_id)
                .filter(|p| p.contract.as_ref().is_some_and(|ct| career.date.days_until(ct.expires) <= 365))
                .take(4)
                .map(|p| format!("{} ({})", p.person.display_name(), p.contract.as_ref().map(|c| c.expires.to_string()).unwrap_or_default()))
                .collect();
            if !expiring.is_empty() {
                facts.push(format!("- Expiring contracts within 12 months: {}.", expiring.join(", ")));
            }
            let loans_out: Vec<String> = world
                .players
                .iter()
                .filter(|p| p.loan.as_ref().is_some_and(|l| l.parent_id == user_club_id))
                .take(4)
                .map(|p| p.person.display_name())
                .collect();
            if !loans_out.is_empty() {
                facts.push(format!("- Key players currently out on loan: {}.", loans_out.join(", ")));
            }
            let domain = "squad building, transfer strategy, budgets, contracts, and loan pathways".to_string();
            RoleBrief {
                insider: true,
                affiliation: format!("You are {person_name}, {role_lbl} at {user_club_name}."),
                boundary_rule: boundary_text(
                    &domain,
                    "the coaches or physio for daily pitch drills and medical rehab",
                    "frame squad needs through recruitment, contracts, loan development, and wage/transfer value",
                    willing,
                ),
                domain,
                willing_out_of_lane: willing,
                facts,
                group_lens: format!("{role_lbl}: focuses on transfer strategy, budgets, contracts, and squad building"),
                topics: vec![Topic::Transfer, Topic::Contract, Topic::Scouting, Topic::Finance],
            }
        }

        StaffRole::Physio | StaffRole::HeadPhysio => {
            let mut facts = Vec::new();
            let injured: Vec<String> = world
                .squad(user_club_id)
                .filter_map(|p| {
                    let days = career.players.get(&p.id)?.injury_days;
                    (days > 0).then(|| format!("{} ({days}d left)", p.person.display_name()))
                })
                .take(6)
                .collect();
            if injured.is_empty() {
                facts.push("- Treatment room is currently clear (no injured first-team players).".into());
            } else {
                facts.push(format!("- Current injuries: {}.", injured.join(", ")));
            }
            let red_zone: Vec<String> = world
                .squad(user_club_id)
                .filter_map(|p| {
                    let st = career.players.get(&p.id)?;
                    (st.injury_days == 0 && st.condition < 0.78).then(|| format!("{} ({:.0}% cond)", p.person.display_name(), st.condition * 100.0))
                })
                .take(4)
                .collect();
            if !red_zone.is_empty() {
                facts.push(format!("- Fatigue / injury-risk watch: {}.", red_zone.join(", ")));
            }
            let domain = "injuries, rehabilitation timelines, medical clearance, and injury-risk prevention".to_string();
            RoleBrief {
                insider: true,
                affiliation: format!("You are {person_name}, {role_lbl} at {user_club_name}."),
                boundary_rule: boundary_text(
                    &domain,
                    "the Chief Scout for transfers or the Assistant Manager for tactics",
                    "frame squad selection or signings strictly around medical risk, recovery timelines, and durability",
                    willing,
                ),
                domain,
                willing_out_of_lane: willing,
                facts,
                group_lens: format!("{role_lbl}: focuses strictly on injuries, rehab, and medical risk"),
                topics: vec![Topic::Injury],
            }
        }

        StaffRole::FitnessCoach | StaffRole::SportsScientist | StaffRole::HeadOfSportsScience => {
            let mut facts = Vec::new();
            let squad: Vec<&Player> = world.squad(user_club_id).collect();
            if !squad.is_empty() {
                let avg_cond = squad
                    .iter()
                    .map(|p| f64::from(career.players.get(&p.id).map(|s| s.condition * 100.0).unwrap_or(95.0)))
                    .sum::<f64>()
                    / squad.len() as f64;
                let avg_stam = squad.iter().map(|p| f64::from(p.attributes.stamina)).sum::<f64>() / squad.len() as f64;
                facts.push(format!("- Squad conditioning: average condition {avg_cond:.0}%, average stamina {avg_stam:.0}/100."));
                let tired: Vec<String> = squad
                    .iter()
                    .filter_map(|p| {
                        let c = career.players.get(&p.id)?.condition;
                        (c < 0.82).then(|| format!("{} ({:.0}%)", p.person.display_name(), c * 100.0))
                    })
                    .take(4)
                    .collect();
                if !tired.is_empty() {
                    facts.push(format!("- Players needing load management: {}.", tired.join(", ")));
                }
            }
            if let Some(nf) = next_fixture_line(world, career) {
                facts.push(nf);
            }
            let domain = "physical conditioning, stamina, training workload, fatigue management, and match sharpness".to_string();
            RoleBrief {
                insider: true,
                affiliation: format!("You are {person_name}, {role_lbl} at {user_club_name}."),
                boundary_rule: boundary_text(
                    &domain,
                    "the Chief Scout for transfers or the Assistant Manager for tactical selection",
                    "frame matches and training strictly through physical load, recovery, and stamina output",
                    willing,
                ),
                domain,
                willing_out_of_lane: willing,
                facts,
                group_lens: format!("{role_lbl}: focuses on fitness, stamina, and training workload"),
                topics: vec![Topic::Injury, Topic::Result],
            }
        }

        StaffRole::Analyst | StaffRole::HeadPerformanceAnalyst => {
            let mut facts = Vec::new();
            if let Some(nf) = next_fixture_line(world, career) {
                facts.push(nf);
            }
            if let Some(lf) = last_fixture_line(world, career) {
                facts.push(lf);
            }
            let mut rated: Vec<(&Player, f32, u16)> = world
                .squad(user_club_id)
                .filter_map(|p| {
                    let st = career.players.get(&p.id)?;
                    (st.apps > 0).then(|| (p, st.rating_sum / f32::from(st.apps), st.goals))
                })
                .collect();
            rated.sort_by(|a, b| b.1.partial_cmp(&a.1).unwrap_or(std::cmp::Ordering::Equal));
            if !rated.is_empty() {
                let top: Vec<String> = rated
                    .iter()
                    .take(3)
                    .map(|(p, r, g)| format!("{} ({:.2} avg, {g}g)", p.person.display_name(), r))
                    .collect();
                facts.push(format!("- Top performers by match data: {}.", top.join(", ")));
            }
            let domain = "opposition analysis, tactical video/data insights, and match performance metrics".to_string();
            RoleBrief {
                insider: true,
                affiliation: format!("You are {person_name}, {role_lbl} at {user_club_name}."),
                boundary_rule: boundary_text(
                    &domain,
                    "the Chief Scout for transfer deals or the Physio for injuries",
                    "frame everything through tactical patterns, opponent weaknesses, and performance numbers",
                    willing,
                ),
                domain,
                willing_out_of_lane: willing,
                facts,
                group_lens: format!("{role_lbl}: focuses on match data, opponent patterns, and tactical analysis"),
                topics: vec![Topic::Result, Topic::Table],
            }
        }

        StaffRole::GoalkeepingCoach => {
            let gks: Vec<String> = world
                .squad(user_club_id)
                .filter(|p| p.position == Position::GK)
                .map(|p| {
                    let inj = career.players.get(&p.id).map(|s| s.injury_days).unwrap_or(0);
                    format!(
                        "{} ({}yo, handling {}, reflexes {}{})",
                        p.person.display_name(),
                        p.person.birth_date.age_on(career.date),
                        p.attributes.handling,
                        p.attributes.reflexes,
                        if inj > 0 { format!(", injured {inj}d") } else { String::new() }
                    )
                })
                .collect();
            let facts = if gks.is_empty() {
                vec!["- No senior goalkeepers currently registered.".into()]
            } else {
                vec![format!("- Goalkeeping unit: {}.", gks.join("; "))]
            };
            let domain = "goalkeeper coaching, shot-stopping, handling, distribution, and goalkeeper selection".to_string();
            RoleBrief {
                insider: true,
                affiliation: format!("You are {person_name}, {role_lbl} at {user_club_name}."),
                boundary_rule: boundary_text(
                    &domain,
                    "the outfield coaches or Chief Scout for outfield matters",
                    "keep your perspective focused on the goalkeeper union and defensive box command",
                    willing,
                ),
                domain,
                willing_out_of_lane: willing,
                facts,
                group_lens: format!("{role_lbl}: focuses on goalkeepers"),
                topics: vec![Topic::Result, Topic::Injury],
            }
        }

        StaffRole::SetPieceCoach => {
            let mut squad: Vec<&Player> = world.squad(user_club_id).collect();
            squad.sort_by_key(|p| std::cmp::Reverse(p.attributes.corners));
            let takers: Vec<String> = squad.iter().take(3).map(|p| format!("{} (corners {})", p.person.display_name(), p.attributes.corners)).collect();
            squad.sort_by_key(|p| std::cmp::Reverse(u16::from(p.attributes.heading) + u16::from(p.attributes.jumping)));
            let targets: Vec<String> = squad.iter().take(3).map(|p| p.person.display_name()).collect();
            let mut facts = Vec::new();
            if !takers.is_empty() {
                facts.push(format!("- Best dead-ball deliverers: {}.", takers.join(", ")));
            }
            if !targets.is_empty() {
                facts.push(format!("- Main aerial targets on corners/free kicks: {}.", targets.join(", ")));
            }
            let domain = "attacking and defending set pieces (corners, free kicks, throw-ins, penalties)".to_string();
            RoleBrief {
                insider: true,
                affiliation: format!("You are {person_name}, {role_lbl} at {user_club_name}."),
                boundary_rule: boundary_text(
                    &domain,
                    "the Assistant Manager or Chief Scout for wider squad/transfer questions",
                    "frame advice around dead-ball delivery, box marking, and aerial routines",
                    willing,
                ),
                domain,
                willing_out_of_lane: willing,
                facts,
                group_lens: format!("{role_lbl}: focuses on corners, free kicks, and set-piece routines"),
                topics: vec![Topic::Result],
            }
        }

        StaffRole::HeadOfYouthDevelopment | StaffRole::YouthCoach => {
            let mut facts = crate::career::academy::talk_lines(world, career, sid);
            let kids: Vec<String> = world
                .squad(user_club_id)
                .filter(|p| p.person.birth_date.age_on(career.date) <= 20)
                .take(4)
                .map(|p| format!("{} ({:?}, {}yo)", p.person.display_name(), p.position, p.person.birth_date.age_on(career.date)))
                .collect();
            if !kids.is_empty() {
                facts.push(format!("- Young players around the first team: {}.", kids.join(", ")));
            }
            let domain = "youth academy, U18/U21 development, youth intakes, and promoting homegrown prospects".to_string();
            RoleBrief {
                insider: true,
                affiliation: format!("You are {person_name}, {role_lbl} at {user_club_name}."),
                boundary_rule: boundary_text(
                    &domain,
                    "the Chief Scout for senior signings or the Physio for injuries",
                    "frame squad gaps by pointing out academy prospects who could step up or need loans",
                    willing,
                ),
                domain,
                willing_out_of_lane: willing,
                facts,
                group_lens: format!("{role_lbl}: focuses on academy prospects and youth development"),
                topics: vec![Topic::Academy, Topic::Morale, Topic::Transfer],
            }
        }

        StaffRole::AssistantManager | StaffRole::Manager => {
            let mut facts = Vec::new();
            if let Some(nf) = next_fixture_line(world, career) {
                facts.push(nf);
            }
            if let Some(lf) = last_fixture_line(world, career) {
                facts.push(lf);
            }
            let injured_n = world.squad(user_club_id).filter(|p| career.players.get(&p.id).is_some_and(|s| s.injury_days > 0)).count();
            if injured_n > 0 {
                facts.push(format!("- Currently {injured_n} player(s) injured."));
            }
            let unhappy: Vec<String> = world
                .squad(user_club_id)
                .filter(|p| career.talk.mood(p.id) <= -25)
                .take(3)
                .map(|p| p.person.display_name())
                .collect();
            if !unhappy.is_empty() {
                facts.push(format!("- Players with low morale: {}.", unhappy.join(", ")));
            }
            facts.extend(market::recruitment_briefing(world, career, user_club_id).into_iter().take(2));
            let domain = "all-round assistant management: tactics, match prep, dressing-room morale, and squad selection".to_string();
            RoleBrief {
                insider: true,
                affiliation: format!("You are {person_name}, {role_lbl} at {user_club_name} — the manager's right-hand man."),
                boundary_rule: boundary_text(
                    &domain,
                    "a specialist (Physio / Chief Scout) only when deep specialist detail is needed",
                    "give balanced football advice across tactics, morale, and team selection",
                    true,
                ),
                domain,
                willing_out_of_lane: true,
                facts,
                group_lens: format!("{role_lbl}: right-hand generalist on tactics, selection, and morale"),
                topics: vec![Topic::Result, Topic::Morale, Topic::Injury, Topic::Scouting, Topic::Transfer],
            }
        }

        StaffRole::Coach => {
            let mut facts = Vec::new();
            if let Some(nf) = next_fixture_line(world, career) {
                facts.push(nf);
            }
            if let Some(lf) = last_fixture_line(world, career) {
                facts.push(lf);
            }
            let domain = "training pitch drills, tactical execution on the grass, and individual player coaching".to_string();
            RoleBrief {
                insider: true,
                affiliation: format!("You are {person_name}, {role_lbl} at {user_club_name}."),
                boundary_rule: boundary_text(
                    &domain,
                    "the Chief Scout for transfers or the Physio for medical rehab",
                    "frame issues around training drills, technical sharpness, and match preparation",
                    willing,
                ),
                domain,
                willing_out_of_lane: willing,
                facts,
                group_lens: format!("{role_lbl}: focuses on training drills and player coaching"),
                topics: vec![Topic::Result, Topic::Morale, Topic::Injury],
            }
        }

        _ => {
            // Board / executive / commercial / club administration roles.
            let mut facts = Vec::new();
            if let Some(cs) = career.clubs.get(&user_club_id) {
                facts.push(format!("- Board confidence: {:.0}/100, expected league position: #{}.", cs.board_confidence, cs.expected_position));
            }
            if let Some(cl) = world.club(user_club_id) {
                facts.push(format!(
                    "- Club finances: transfer budget {}, spare wage room {}/wk.",
                    fmt_money(cl.finances.transfer_budget),
                    fmt_money(market::wage_room(world, user_club_id))
                ));
            }
            let domain = format!("{role_lbl} responsibilities — club operations, finances, commercial health, and board strategy");
            RoleBrief {
                insider: true,
                affiliation: format!("You are {person_name}, {role_lbl} at {user_club_name}."),
                boundary_rule: boundary_text(
                    &domain,
                    "the coaching staff or Chief Scout for pitch tactics and player scouting",
                    "frame club questions through financial sustainability, commercial impact, and club governance",
                    willing,
                ),
                domain,
                willing_out_of_lane: willing,
                facts,
                group_lens: format!("{role_lbl}: focuses on club operations, finances, and board strategy"),
                topics: vec![Topic::Board, Topic::Finance, Topic::Table],
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{career::Seat, generate, Pack};

    fn fixture() -> (World, Career) {
        let mut world = generate(&Pack::standard(), 77);
        let club_id = world.clubs[0].id;
        let career = crate::career::new_career(&mut world, club_id, Seat::club(false, true)).unwrap();
        (world, career)
    }

    #[test]
    fn agent_brief_is_outsider_and_lists_real_clients() {
        let (world, career) = fixture();
        let agent = world
            .agents
            .iter()
            .find(|a| world.players.iter().any(|p| p.agent_id == Some(a.id) && p.club_id != Some(career.club_id)))
            .expect("agent with external client");
        let b = build(&world, &career, Who::Agent(agent.id));
        assert!(!b.insider, "agent must be an outsider");
        assert!(b.affiliation.contains("INDEPENDENT football agent"));
        assert!(b.affiliation.contains("NEVER refer to"));
        assert!(b.facts.iter().any(|l| l.contains("Real clients on your books")));
    }

    #[test]
    fn scout_brief_stays_in_recruitment_lane() {
        let (world, career) = fixture();
        let scout = world
            .club_staff(career.club_id)
            .find(|s| matches!(s.role, StaffRole::Scout | StaffRole::ChiefScout))
            .expect("club scout");
        let b = build(&world, &career, Who::Staff(scout.id));
        assert!(b.insider);
        assert!(b.domain.contains("scouting"));
        assert!(b.boundary_rule.contains("high-stamina"));
        assert_eq!(b.topics, vec![Topic::Scouting, Topic::Transfer]);
    }

    #[test]
    fn physio_brief_focuses_on_injuries_and_deflects_transfers() {
        let (world, career) = fixture();
        let physio = world
            .club_staff(career.club_id)
            .find(|s| matches!(s.role, StaffRole::Physio | StaffRole::HeadPhysio))
            .expect("club physio");
        let b = build(&world, &career, Who::Staff(physio.id));
        assert!(b.insider);
        assert!(b.domain.contains("injuries"));
        assert!(b.boundary_rule.contains("Chief Scout"));
        assert_eq!(b.topics, vec![Topic::Injury]);
    }
}
