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

use super::comms::Subject;
use super::facts::Topic;
use super::{club_of, name, relations, role_text, Who};
use crate::career::{market, Career, FixtureKind};
use crate::model::{Id, Player, Position, SquadRole, StaffRole, World};

/// Conversation-scoped topic flags used to prevent small local LLMs from
/// latching onto unsolicited lists (transfer targets, loan rosters, fatigue
/// sheets, KickFeed logs, or external agent pitches) during casual greetings.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct BriefFocus {
    pub recruitment: bool,
    pub loans: bool,
    pub contracts: bool,
    pub finances: bool,
    pub tactics: bool,
    pub set_pieces: bool,
    pub goalkeepers: bool,
    pub medical: bool,
    pub academy: bool,
    pub morale: bool,
    pub social: bool,
    pub match_talk: bool,
}

impl BriefFocus {
    /// Unfiltered focus (used for legacy callers and deterministic fallbacks).
    pub fn full() -> Self {
        Self {
            recruitment: true,
            loans: true,
            contracts: true,
            finances: true,
            tactics: true,
            set_pieces: true,
            goalkeepers: true,
            medical: true,
            academy: true,
            morale: true,
            social: true,
            match_talk: true,
        }
    }

    /// Empty focus for casual greetings / open check-ins.
    pub fn casual() -> Self {
        Self::default()
    }

    /// True if any concrete football/club topic is active.
    pub fn any(&self) -> bool {
        self.recruitment
            || self.loans
            || self.contracts
            || self.finances
            || self.tactics
            || self.set_pieces
            || self.goalkeepers
            || self.medical
            || self.academy
            || self.morale
            || self.social
            || self.match_talk
    }

    /// Detects active topics from subject, meeting reason, recent turns, and user input.
    pub fn from_text(subject: Option<Subject>, reason: Option<&str>, recent_texts: &[&str], user_text: &str) -> Self {
        let mut f = Self::default();
        if let Some(sub) = subject {
            match sub {
                Subject::Transfer => {
                    f.recruitment = true;
                    f.loans = true;
                    f.finances = true;
                }
                Subject::Scouting => {
                    f.recruitment = true;
                }
                Subject::Contract => {
                    f.contracts = true;
                    f.finances = true;
                }
                Subject::Tactics => {
                    f.tactics = true;
                    f.match_talk = true;
                }
                Subject::Performance => {
                    f.tactics = true;
                    f.morale = true;
                    f.match_talk = true;
                }
                Subject::Training => {
                    f.medical = true;
                    f.tactics = true;
                }
                Subject::Welfare | Subject::Leave => {
                    f.medical = true;
                    f.morale = true;
                }
                Subject::Discipline => {
                    f.morale = true;
                }
                Subject::General | Subject::Celebration => {}
            }
        }

        let mut corpus = String::new();
        if let Some(r) = reason {
            corpus.push_str(r);
            corpus.push(' ');
        }
        for t in recent_texts {
            corpus.push_str(t);
            corpus.push(' ');
        }
        corpus.push_str(user_text);
        let low = corpus.to_lowercase();

        let has_any = |keys: &[&str]| keys.iter().any(|k| low.contains(k));

        if has_any(&[
            "transfer",
            "target",
            "shortlist",
            "scout",
            "signing",
            "sign ",
            "sign a",
            "sign someone",
            "buy ",
            "sell ",
            "selling",
            "window",
            "market",
            "recruit",
            "depth",
            "reinforce",
            "upgrade",
            "strengthen",
            "midfield",
            "striker",
            "winger",
            "defender",
            "centre-back",
            "center-back",
            "full-back",
            "fullback",
            "pitch me",
            "pitch a",
            "client",
            "recommend",
            "available player",
        ]) {
            f.recruitment = true;
        }
        if has_any(&["loan", "recall", "bring back", "borrowing"]) {
            f.loans = true;
        }
        if has_any(&[
            "contract",
            "expir",
            "renew",
            "extension",
            "wage",
            "salary",
            "pay rise",
            "payraise",
            "release clause",
            "free agent",
            "terms",
        ]) {
            f.contracts = true;
        }
        if has_any(&[
            "budget",
            "finance",
            "money",
            "funds",
            "balance",
            "board",
            "expectation",
            "confidence",
            "ambition",
            "wage bill",
            "spend",
        ]) {
            f.finances = true;
        }
        if has_any(&[
            "tactic",
            "formation",
            "lineup",
            "line-up",
            "starting xi",
            "press",
            "marking",
            "shape",
            "style",
            "opposition",
            "opponent",
            "analyse",
            "analysis",
            "data",
            "stats",
            "video",
            "clip",
            "selection",
            "start ",
        ]) {
            f.tactics = true;
        }
        if has_any(&[
            "set piece",
            "set-piece",
            "corner",
            "free kick",
            "free-kick",
            "penalty",
            "penalties",
            "throw-in",
            "dead ball",
            "dead-ball",
            "aerial",
        ]) {
            f.set_pieces = true;
        }
        if has_any(&["keeper", "goalkeeper", "goalie", "shot-stop", "handling", "reflex", " gk", "gk "]) {
            f.goalkeepers = true;
        }
        if has_any(&[
            "injur",
            "physio",
            "fitness",
            "fatigu",
            "tired",
            "condition",
            "stamina",
            "jaded",
            "workload",
            "recovery",
            "rehab",
            "rest day",
            "training",
            "session",
            "drill",
            "sharpness",
            "knock",
            "medical",
            "treatment room",
        ]) {
            f.medical = true;
        }
        if has_any(&["academy", "youth", "u18", "u21", "prospect", "intake", "homegrown", "youngster"]) {
            f.academy = true;
        }
        if has_any(&[
            "morale",
            "unhappy",
            "happy",
            "mood",
            "dressing room",
            "atmosphere",
            "upset",
            "frustrat",
            "promise",
            "playing time",
            "game time",
            "minutes",
            "bench",
            "dropped",
        ]) {
            f.morale = true;
        }
        if has_any(&["kickfeed", "social media", "posted", "post online", "caption", "tweet"]) {
            f.social = true;
        }
        if has_any(&[
            "match",
            "game",
            "fixture",
            "friendly",
            "saturday",
            "sunday",
            "midweek",
            "kick-off",
            "kickoff",
            "result",
            "score",
            "win ",
            "loss",
            "draw",
            "defeat",
            "league",
            "table",
            "cup",
            "trip",
        ]) {
            f.match_talk = true;
        }

        f
    }

    /// Extends [`from_text`] with save-aware entity matching (naming a loaned-out
    /// player unlocks `loans`, naming an injured player unlocks `medical`, and
    /// naming the next opponent unlocks `match_talk`).
    pub fn for_conversation(
        world: &World,
        career: &Career,
        _who: Who,
        subject: Option<Subject>,
        reason: Option<&str>,
        recent_texts: &[&str],
        user_text: &str,
    ) -> Self {
        let mut f = Self::from_text(subject, reason, recent_texts, user_text);
        let mut hay = String::new();
        if let Some(r) = reason {
            hay.push_str(r);
            hay.push(' ');
        }
        for t in recent_texts {
            hay.push_str(t);
            hay.push(' ');
        }
        hay.push_str(user_text);
        let low = hay.to_lowercase();
        if low.trim().is_empty() {
            return f;
        }
        let club_id = career.club_id;

        if !f.loans {
            let named_loanee = world.players.iter().any(|p| {
                p.loan.as_ref().is_some_and(|l| l.parent_id == club_id)
                    && p.person.last_name.chars().count() >= 4
                    && low.contains(&p.person.last_name.to_lowercase())
            });
            if named_loanee {
                f.loans = true;
            }
        }
        if !f.medical {
            let named_injured = world.squad(club_id).any(|p| {
                career.players.get(&p.id).is_some_and(|s| s.injury_days > 0)
                    && p.person.last_name.chars().count() >= 4
                    && low.contains(&p.person.last_name.to_lowercase())
            });
            if named_injured {
                f.medical = true;
            }
        }
        if !f.match_talk {
            if let Some(fx) = super::today_fixture(career).or_else(|| career.next_fixture()) {
                let opp_id = if fx.home == club_id { fx.away } else { fx.home };
                if let Some(opp) = world.club(opp_id) {
                    let opp_name = opp.name.to_lowercase();
                    let opp_short = opp.short_name.to_lowercase();
                    if (opp_name.len() >= 4 && low.contains(&opp_name)) || (opp_short.len() >= 4 && low.contains(&opp_short)) {
                        f.match_talk = true;
                    }
                }
            }
        }
        f
    }
}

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
         You may always answer basic factual club questions you know directly (such as who the club owner, captain, or stadium is) plainly without deflecting. \
         If another club issue connects to your job, frame it strictly through your own lens ({cross_lens_example}). \
         If asked for policy decisions or specialist advice outside your remit, politely note it isn't your department and point to {deflect_hint}. {override_rule}"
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
    super::relative_match_line(world, career).map(|line| format!("- {line}"))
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
    let our_side = u8::from(f.away == career.club_id);
    let (us, them) = if f.home == career.club_id {
        (res.home_goals, res.away_goals)
    } else {
        (res.away_goals, res.home_goals)
    };
    let opp = world.club(opp_id)?;
    let mut line = format!("- Last match: {us}-{them} vs {} on {}.", opp.name, f.date);
    let scorers: Vec<String> = res
        .goals
        .iter()
        .filter(|g| g.team == our_side)
        .filter_map(|g| {
            let pname = world.player(g.player).map(|p| p.person.last_name.clone())?;
            let og = if g.own_goal { " OG" } else { "" };
            Some(format!("{pname} ({}'{og})", g.minute))
        })
        .collect();
    if !scorers.is_empty() {
        line.push_str(&format!(" Our scorers: {}.", scorers.join(", ")));
    }
    let mut played: Vec<(bool, f32, String)> = res
        .players
        .iter()
        .filter(|rp| rp.team() == our_side && rp.minutes() > 0)
        .filter_map(|rp| {
            let p = world.player(rp.id())?;
            let init = p.person.first_name.chars().next().map(|c| format!("{c}. ")).unwrap_or_default();
            Some((rp.started(), rp.rating(), format!("{init}{} ({:?} {:.1})", p.person.last_name, p.position, rp.rating())))
        })
        .collect();
    if !played.is_empty() {
        played.sort_by(|a, b| b.0.cmp(&a.0).then(b.1.total_cmp(&a.1)));
        let list: Vec<String> = played.into_iter().map(|(_, _, s)| s).collect();
        line.push_str(&format!(" Played (ratings): {} (anyone not listed did NOT play).", list.join(", ")));
    }
    Some(line)
}

/// Compact note of how `player_id` performed in the club's most recent played match, if any.
pub fn last_match_player_note(world: &World, career: &Career, player_id: Id) -> Option<String> {
    let f = career
        .season
        .fixtures
        .iter()
        .filter(|f| f.result.is_some() && (f.home == career.club_id || f.away == career.club_id))
        .max_by_key(|f| f.date)?;
    let res = f.result.as_ref()?;
    if res.players.is_empty() {
        return None;
    }
    let opp_id = if f.home == career.club_id { f.away } else { f.home };
    let opp = world.club(opp_id).map(|c| c.short_name.as_str()).unwrap_or("last opponent");
    let our_side = u8::from(f.away == career.club_id);
    if let Some(rp) = res.players.iter().find(|rp| rp.team() == our_side && rp.id() == player_id && rp.minutes() > 0) {
        let role = if rp.started() { "started" } else { "sub" };
        let goals = res.goals.iter().filter(|g| g.team == our_side && g.player == player_id && !g.own_goal).count();
        let goal_txt = if goals > 0 { format!(", {goals} goal{}", if goals == 1 { "" } else { "s" }) } else { String::new() };
        Some(format!("last match vs {opp}: {role}, {}', rating {:.1}{goal_txt}", rp.minutes(), rp.rating()))
    } else {
        Some(format!("did NOT play in last match vs {opp}"))
    }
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

/// Number of competitive matches the club has already played this season.
fn club_competitive_played(career: &Career, club_id: Id) -> usize {
    career
        .season
        .fixtures
        .iter()
        .filter(|f| f.result.is_some() && f.kind != FixtureKind::Friendly && (f.home == club_id || f.away == club_id))
        .count()
}

/// Grounded loanee lines for DoF / Technical Director / Loan Manager (Option 1B):
/// always states borrowing club, return date, and recall eligibility, and ONLY
/// flags a player as a recall candidate when a real recall clause is active AND
/// either the player is genuinely starved of minutes mid-season or the club has
/// an active positional injury crisis.
fn loan_brief_lines(world: &World, career: &Career, club_id: Id) -> Vec<String> {
    let mut loanees: Vec<&Player> = world
        .players
        .iter()
        .filter(|p| p.loan.as_ref().is_some_and(|l| l.parent_id == club_id))
        .collect();
    if loanees.is_empty() {
        return vec!["- Players out on loan: none right now.".into()];
    }
    loanees.sort_by_key(|p| std::cmp::Reverse(p.ability));

    let comp_played = club_competitive_played(career, club_id);
    let mut entries: Vec<String> = Vec::new();
    let mut recall_candidates: Vec<String> = Vec::new();

    for p in loanees.into_iter().take(6) {
        let Some(loan) = &p.loan else { continue };
        let borrow_club = p
            .club_id
            .and_then(|cid| world.club(cid))
            .map(|c| c.name.as_str())
            .unwrap_or("another club");
        let until_str = format!("{} {}", super::day_text(loan.until), loan.until.year);

        let recall_open = loan.clauses.recall_from.is_some_and(|rf| career.date.days_until(rf) <= 0);
        let recall_label = match loan.clauses.recall_from {
            Some(rf) if career.date.days_until(rf) <= 0 => "recall clause active".to_string(),
            Some(rf) => format!("no recall until {} {}", super::day_text(rf), rf.year),
            None => "no recall clause".to_string(),
        };

        // Check real simulation conditions for flagging a recall candidate.
        let mut candidate_reason: Option<String> = None;
        if recall_open {
            let pos = p.position;
            let injured_same_pos = world
                .squad(club_id)
                .filter(|s| s.squad == SquadRole::Senior && s.loan.is_none() && s.position == pos)
                .filter(|s| career.players.get(&s.id).is_some_and(|st| st.injury_days > 0))
                .count();
            let fit_same_pos = world
                .squad(club_id)
                .filter(|s| s.squad == SquadRole::Senior && s.loan.is_none() && s.position == pos)
                .filter(|s| career.players.get(&s.id).is_none_or(|st| st.injury_days == 0))
                .count();
            if injured_same_pos >= 2 || fit_same_pos == 0 {
                candidate_reason = Some(format!("injury crisis at {pos:?}"));
            } else if comp_played >= 10 {
                let st = career.players.get(&p.id);
                let apps = st.map(|s| s.apps).unwrap_or(0);
                let mins = st.map(|s| s.minutes).unwrap_or(0);
                if apps <= 2 || mins < 180 {
                    candidate_reason = Some(format!("barely playing on loan ({apps} apps, {mins} mins)"));
                }
            }
        }

        if let Some(reason) = candidate_reason {
            let line = format!(
                "{} (on loan at {borrow_club} until {until_str}; {recall_label} — genuine recall option due to {reason}, awaiting manager's call)",
                p.person.display_name()
            );
            recall_candidates.push(p.person.display_name());
            entries.push(line);
        } else {
            entries.push(format!(
                "{} (on loan at {borrow_club} until {until_str}; {recall_label} — staying on loan, NOT scheduled for recall)",
                p.person.display_name()
            ));
        }
    }

    let mut out = vec![format!("- Players currently out on loan: {}.", entries.join("; "))];
    if recall_candidates.is_empty() {
        out.push(
            "- Loan policy: NONE of these loanees are scheduled for recall (and never invent recall dates for upcoming fixtures or friendlies — they stay at their loan clubs unless the manager asks to recall someone with an active recall clause)."
                .into(),
        );
    } else {
        out.push(format!(
            "- Loan policy: only {} currently meets real recall conditions if the manager asks; all other loanees stay at their loan clubs.",
            recall_candidates.join(", ")
        ));
    }
    out
}

/// True only when at least one loanee owned by `club_id` currently has an active
/// recall clause AND meets a real recall trigger (positional injury crisis or
/// mid-season underplaying). Used by `grounding` to catch bogus recall claims.
pub(crate) fn has_active_recall_candidate(world: &World, career: &Career, club_id: Id) -> bool {
    let comp_played = club_competitive_played(career, club_id);
    for p in world.players.iter().filter(|p| p.loan.as_ref().is_some_and(|l| l.parent_id == club_id)) {
        let Some(loan) = &p.loan else { continue };
        let recall_open = loan.clauses.recall_from.is_some_and(|rf| career.date.days_until(rf) <= 0);
        if !recall_open {
            continue;
        }
        let pos = p.position;
        let injured_same_pos = world
            .squad(club_id)
            .filter(|s| s.squad == SquadRole::Senior && s.loan.is_none() && s.position == pos)
            .filter(|s| career.players.get(&s.id).is_some_and(|st| st.injury_days > 0))
            .count();
        let fit_same_pos = world
            .squad(club_id)
            .filter(|s| s.squad == SquadRole::Senior && s.loan.is_none() && s.position == pos)
            .filter(|s| career.players.get(&s.id).is_none_or(|st| st.injury_days == 0))
            .count();
        if injured_same_pos >= 2 || fit_same_pos == 0 {
            return true;
        }
        if comp_played >= 10 {
            let st = career.players.get(&p.id);
            let apps = st.map(|s| s.apps).unwrap_or(0);
            let mins = st.map(|s| s.minutes).unwrap_or(0);
            if apps <= 2 || mins < 180 {
                return true;
            }
        }
    }
    false
}

/// Builds a real, grounded client dossier for an Agent (their direct clients + agency colleagues).
/// Excludes players owned by `user_club_id` (even if out on loan!) from external pitches.
fn agent_facts(world: &World, career: &Career, agent_id: Id, focus: BriefFocus) -> (String, Vec<String>) {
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

    let owned_by_user_club = |p: &Player| -> bool {
        p.club_id == Some(user_club_id) || p.loan.as_ref().is_some_and(|l| l.parent_id == user_club_id)
    };

    // Direct clients currently AT or OWNED BY (on loan from) the manager's club.
    let mut at_club: Vec<&Player> = world
        .players
        .iter()
        .filter(|p| p.agent_id == Some(agent_id) && owned_by_user_club(p))
        .collect();
    at_club.sort_by_key(|p| std::cmp::Reverse(p.ability));
    if !at_club.is_empty() {
        let list: Vec<String> = at_club
            .iter()
            .take(4)
            .map(|p| {
                let end = p.contract.as_ref().map(|ct| ct.expires.to_string()).unwrap_or_else(|| "short-term".into());
                let mood = career.talk.mood(p.id);
                let loan_tag = if let Some(l) = &p.loan {
                    if l.parent_id == user_club_id {
                        let where_club = p
                            .club_id
                            .and_then(|cid| world.club(cid))
                            .map(|c| c.name.as_str())
                            .unwrap_or("another club");
                        format!(", currently on loan at {where_club} until {} {}", super::day_text(l.until), l.until.year)
                    } else {
                        String::new()
                    }
                } else {
                    String::new()
                };
                format!(
                    "{} ({:?}, {}yo, contract until {end}, mood {mood}{loan_tag})",
                    p.person.full_name(),
                    p.position,
                    p.person.birth_date.age_on(career.date)
                )
            })
            .collect();
        facts.push(format!("- Your clients owned by {user_club_name}: {}.", list.join("; ")));
    }

    // Active deals involving this agent at the manager's club.
    let mut has_live_deal = false;
    for d in career.market.deals.iter().filter(|d| d.to == user_club_id && d.open()) {
        if let Some(p) = world.player(d.player_id) {
            if p.agent_id == Some(agent_id) {
                has_live_deal = true;
                facts.push(format!(
                    "- Live transfer deal with {user_club_name}: {} (stage: {:?}, fee {}).",
                    p.person.full_name(),
                    d.stage,
                    fmt_money(d.offer.fee)
                ));
            }
        }
    }

    // Only dump external client pitch lists when transfers/recruitment/loans are being discussed (or a live deal is open).
    if !(focus.recruitment || focus.loans || has_live_deal) {
        facts.push(
            "- You represent other players across football; only pitch external clients if the manager asks for transfer recommendations or targets."
                .into(),
        );
        return (agency_name, facts);
    }

    // Direct clients OUTSIDE the manager's club (strictly excluding players owned by user_club_id!).
    let mut direct_external: Vec<&Player> = world
        .players
        .iter()
        .filter(|p| p.agent_id == Some(agent_id) && !owned_by_user_club(p))
        .collect();

    let mut agency_external: Vec<&Player> = if direct_external.len() < 3 {
        if let Some(ag_id) = agency_id {
            let fellow_agents: Vec<Id> = world.agents.iter().filter(|a| a.agency_id == ag_id && a.id != agent_id).map(|a| a.id).collect();
            world
                .players
                .iter()
                .filter(|p| !owned_by_user_club(p) && p.agent_id.is_some_and(|id| fellow_agents.contains(&id)))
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
            "- Real clients on your books (external) you can recommend/pitch to {user_club_name} (ONLY pitch players from this exact list, never invent names):"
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

    (agency_name, facts)
}

/// Builds a full role-scoped briefing for any `Who` in the world (unfiltered).
pub fn build(world: &World, career: &Career, who: Who) -> RoleBrief {
    build_focused(world, career, who, BriefFocus::full())
}

/// Builds a topic-gated role briefing for `Who` so casual greetings stay lean
/// and grounded, while topic-relevant facts unlock automatically when asked.
pub fn build_focused(world: &World, career: &Career, who: Who, focus: BriefFocus) -> RoleBrief {
    let user_club_id = career.club_id;
    let user_club_name = world.club(user_club_id).map(|c| c.name.as_str()).unwrap_or("the club");
    let person_name = name(world, career, who);
    let role_lbl = role_text(world, career, who);
    let at_user_club = club_of(world, career, who) == Some(user_club_id);
    let willing = is_willing_out_of_lane(world, career, who);

    match who {
        Who::Agent(aid) => {
            let (agency_name, facts) = agent_facts(world, career, aid, focus);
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
                    "if they ask about strengthening a position or looking for signings, pitch a suitable client from your books rather than lecturing on coaching",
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
                if focus.finances || focus.recruitment || focus.contracts {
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
                } else if let Some(cs) = career.clubs.get(&user_club_id) {
                    let mood = if cs.board_confidence >= 70.0 {
                        "pleased with the direction"
                    } else if cs.board_confidence >= 45.0 {
                        "steady and measured"
                    } else {
                        "concerned about results"
                    };
                    facts.push(format!("- Board mood: {mood} (save budget/target specifics for when the manager raises finances or expectations)."));
                }
                if focus.match_talk {
                    if let Some(lf) = last_fixture_line(world, career) {
                        facts.push(lf);
                    }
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
                    let season_str = if apps == 0 && club_competitive_played(career, user_club_id) == 0 {
                        "pre-season (no competitive matches played yet — do NOT complain about having 0 appearances)".to_string()
                    } else {
                        format!("season: {apps} apps, {goals} goals, {assists} assists")
                    };
                    facts.push(format!(
                        "- Your own status: {:?}, {}yo, mood {mood}/100, condition {:.0}%, {season_str}{}.",
                        pl.position,
                        pl.person.birth_date.age_on(career.date),
                        cond,
                        if inj > 0 {
                            format!(", injured ({inj}d left; do not invent a specific body-part diagnosis)")
                        } else {
                            String::new()
                        }
                    ));
                }
                if focus.match_talk || focus.tactics {
                    if let Some(nf) = next_fixture_line(world, career) {
                        facts.push(nf);
                    }
                    if let Some(lf) = last_fixture_line(world, career) {
                        facts.push(lf);
                    }
                }
                let domain = "your own game, playing time, fitness, dressing-room spirit, and helping the team on the pitch".to_string();
                RoleBrief {
                    insider: true,
                    affiliation: format!(
                        "You are {person_name}, a player in {user_club_name}'s squad. The person you are speaking to IS your manager — they pick the starting XI and make playing-time promises; never act as if someone else controls team selection."
                    ),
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

        Who::Staff(sid) => build_staff_brief(world, career, sid, &person_name, &role_lbl, at_user_club, willing, focus),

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
    focus: BriefFocus,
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
        if focus.finances || focus.recruitment || focus.contracts {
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
        } else {
            facts.push("- Board oversight: save budget or expectation figures for when the manager raises finances or club targets.".into());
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
            let mut facts = Vec::new();
            if focus.recruitment || focus.finances {
                facts.push("- Recruitment horizon: judge transfer targets for full-season squad depth, quality, and long-term fit — NEVER frame signings around a single pre-season friendly.".into());
                facts.extend(market::recruitment_briefing(world, career, user_club_id));
                facts.extend(squad_profile_gaps_for_recruitment(world, career));
                if facts.len() <= 1 {
                    facts.push("- No active shortlist entries yet — ask the manager which positions or profiles to scout.".into());
                }
            } else {
                facts.push(
                    "- Scouting status: keeping tabs on the market; wait for the manager to ask before listing transfer targets or squad weaknesses."
                        .into(),
                );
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
            let mut facts = Vec::new();
            let window_open = matches!(career.date.month, 1 | 7 | 8);
            let window_lbl = if window_open { "open" } else { "closed" };
            let any_dof_topic = focus.recruitment || focus.loans || focus.contracts || focus.finances || focus.academy;

            if !any_dof_topic {
                facts.push(format!(
                    "- Department overview: transfer window is currently {window_lbl}; no urgent recalls, bids, or contract moves pending unless the manager raises them (keep casual chat natural without reciting targets or loan lists)."
                ));
            } else {
                facts.push(format!("- Transfer window status: currently {window_lbl}."));
                if focus.recruitment || focus.finances {
                    facts.push("- Recruitment horizon: frame transfer targets around full-season depth, squad balance, and long-term ambitions — NEVER around a single pre-season friendly.".into());
                    facts.extend(market::recruitment_briefing(world, career, user_club_id));
                }
                if focus.contracts {
                    let expiring: Vec<String> = world
                        .squad(user_club_id)
                        .filter(|p| p.loan.is_none() && p.contract.as_ref().is_some_and(|ct| career.date.days_until(ct.expires) <= 365))
                        .take(4)
                        .map(|p| {
                            format!(
                                "{} ({})",
                                p.person.display_name(),
                                p.contract.as_ref().map(|c| c.expires.to_string()).unwrap_or_default()
                            )
                        })
                        .collect();
                    if !expiring.is_empty() {
                        facts.push(format!("- Expiring contracts within 12 months: {}.", expiring.join(", ")));
                    } else {
                        facts.push("- No senior contracts expiring within the next 12 months.".into());
                    }
                }
                if focus.loans {
                    facts.extend(loan_brief_lines(world, career, user_club_id));
                }
                if focus.academy {
                    facts.extend(crate::career::academy::talk_lines(world, career, sid));
                }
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
                    (days > 0).then(|| format!("{} ({:?}, {days}d left)", p.person.display_name(), p.position))
                })
                .take(6)
                .collect();
            if focus.medical {
                if injured.is_empty() {
                    facts.push("- Treatment room is currently clear (no injured first-team players).".into());
                } else {
                    facts.push(format!(
                        "- Current injuries: {} (no specific body-part diagnosis is recorded — speak about rehab timelines generally without inventing a specific injury like ACL or hamstring).",
                        injured.join(", ")
                    ));
                }
                let red_zone: Vec<String> = world
                    .squad(user_club_id)
                    .filter_map(|p| {
                        let st = career.players.get(&p.id)?;
                        (st.injury_days == 0 && st.condition < 0.78).then(|| format!("{} ({:?}, {:.0}% cond)", p.person.display_name(), p.position, st.condition * 100.0))
                    })
                    .take(4)
                    .collect();
                if !red_zone.is_empty() {
                    facts.push(format!("- Fatigue / injury-risk watch: {}.", red_zone.join(", ")));
                }
            } else if injured.is_empty() {
                facts.push("- Treatment room is clear (no injured first-team players right now).".into());
            } else {
                facts.push(format!(
                    "- Treatment room has {} player(s) in rehab (share individual details only if asked; never invent body-part diagnoses).",
                    injured.len()
                ));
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
                if focus.medical {
                    let avg_stam = squad.iter().map(|p| f64::from(p.attributes.stamina)).sum::<f64>() / squad.len() as f64;
                    facts.push(format!("- Squad conditioning: average condition {avg_cond:.0}%, average stamina {avg_stam:.0}/100."));
                    let tired: Vec<String> = squad
                        .iter()
                        .filter_map(|p| {
                            let c = career.players.get(&p.id)?.condition;
                            (c < 0.82).then(|| format!("{} ({:?}, {:.0}%)", p.person.display_name(), p.position, c * 100.0))
                        })
                        .take(4)
                        .collect();
                    if !tired.is_empty() {
                        facts.push(format!("- Players needing load management: {}.", tired.join(", ")));
                    }
                } else {
                    facts.push(format!(
                        "- Squad conditioning overview: group averages {avg_cond:.0}% condition (share individual load-management details only if asked)."
                    ));
                }
            }
            if focus.match_talk || focus.medical {
                if let Some(nf) = next_fixture_line(world, career) {
                    facts.push(nf);
                }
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
            if focus.tactics || focus.match_talk {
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
                        .map(|(p, r, g)| format!("{} ({:?}, {:.2} avg, {g}g)", p.person.display_name(), p.position, r))
                        .collect();
                    facts.push(format!("- Top performers by match data: {}.", top.join(", ")));
                }
            } else {
                facts.push("- Analysis desk: working through match clips and data; share specific metrics or opposition breakdowns only if asked.".into());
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
            let mut facts = Vec::new();
            if focus.goalkeepers || focus.tactics || focus.medical {
                let gks: Vec<String> = world
                    .squad(user_club_id)
                    .filter(|p| p.position == Position::GK)
                    .map(|p| {
                        let inj = career.players.get(&p.id).map(|s| s.injury_days).unwrap_or(0);
                        let quality = |v: u8| match v {
                            75.. => "strong",
                            60..=74 => "solid",
                            _ => "developing",
                        };
                        format!(
                            "{} ({}yo, {} handling, {} reflexes{})",
                            p.person.display_name(),
                            p.person.birth_date.age_on(career.date),
                            quality(p.attributes.handling),
                            quality(p.attributes.reflexes),
                            if inj > 0 { format!(", injured {inj}d") } else { String::new() }
                        )
                    })
                    .collect();
                if gks.is_empty() {
                    facts.push("- No senior goalkeepers currently registered.".into());
                } else {
                    facts.push(format!("- Goalkeeping unit: {}.", gks.join("; ")));
                }
            } else {
                facts.push("- Goalkeeping unit: monitoring the keepers; share individual keeper assessments only if asked.".into());
            }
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
            let mut facts = Vec::new();
            if focus.set_pieces || focus.tactics || focus.match_talk {
                let mut squad: Vec<&Player> = world.squad(user_club_id).collect();
                squad.sort_by_key(|p| std::cmp::Reverse(p.attributes.corners));
                let takers: Vec<String> = squad.iter().take(3).map(|p| format!("{} ({:?})", p.person.display_name(), p.position)).collect();
                squad.sort_by_key(|p| std::cmp::Reverse(u16::from(p.attributes.heading) + u16::from(p.attributes.jumping)));
                let targets: Vec<String> = squad.iter().take(3).map(|p| format!("{} ({:?})", p.person.display_name(), p.position)).collect();
                if !takers.is_empty() {
                    facts.push(format!("- Best dead-ball deliverers: {}.", takers.join(", ")));
                }
                if !targets.is_empty() {
                    facts.push(format!("- Main aerial targets on corners/free kicks: {}.", targets.join(", ")));
                }
            } else {
                facts.push("- Set-piece prep: reviewing dead-ball routines; share taker/target lists only if asked.".into());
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
            let mut facts = Vec::new();
            if focus.academy || focus.recruitment || focus.loans {
                facts.extend(crate::career::academy::talk_lines(world, career, sid));
                let kids: Vec<String> = world
                    .squad(user_club_id)
                    .filter(|p| p.person.birth_date.age_on(career.date) <= 20)
                    .take(4)
                    .map(|p| format!("{} ({:?}, {}yo)", p.person.display_name(), p.position, p.person.birth_date.age_on(career.date)))
                    .collect();
                if !kids.is_empty() {
                    facts.push(format!("- Young players around the first team: {}.", kids.join(", ")));
                }
            } else {
                facts.push("- Academy desk: keeping an eye on the U18/U21 groups; share specific prospect names or intake details only if asked.".into());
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
            if focus.match_talk || focus.tactics {
                if let Some(nf) = next_fixture_line(world, career) {
                    facts.push(nf);
                }
                if let Some(lf) = last_fixture_line(world, career) {
                    facts.push(lf);
                }
            }
            if focus.medical {
                let injured: Vec<String> = world
                    .squad(user_club_id)
                    .filter_map(|p| {
                        let d = career.players.get(&p.id)?.injury_days;
                        (d > 0).then(|| format!("{} ({:?}, {d}d left)", p.person.display_name(), p.position))
                    })
                    .take(6)
                    .collect();
                if injured.is_empty() {
                    facts.push("- Treatment room is clear (no injured players).".into());
                } else {
                    facts.push(format!(
                        "- Currently injured: {} (do not invent specific body-part diagnoses not stated).",
                        injured.join(", ")
                    ));
                }
            }
            if focus.morale {
                let ctx = crate::career::dynamics::Context::new(world, career);
                let unhappy: Vec<String> = world
                    .squad(user_club_id)
                    .filter(|p| career.talk.mood(p.id) <= -25)
                    .take(3)
                    .map(|p| {
                        let reason = crate::career::dynamics::factors(world, career, &ctx, p)
                            .into_iter()
                            .filter(|x| x.value < 0)
                            .min_by_key(|x| x.value)
                            .map(|x| format!(", {}", x.label.to_lowercase()))
                            .unwrap_or_default();
                        format!("{} ({:?}{reason})", p.person.display_name(), p.position)
                    })
                    .collect();
                if !unhappy.is_empty() {
                    facts.push(format!("- Players with low morale: {}.", unhappy.join(", ")));
                } else {
                    facts.push("- Dressing-room morale is steady with no major grievances.".into());
                }
            }
            if focus.recruitment {
                facts.extend(market::recruitment_briefing(world, career, user_club_id).into_iter().take(2));
            }
            if facts.is_empty() {
                facts.push("- General status: everything is ticking over on the football side — keep casual chat natural until the manager asks about tactics, fitness, morale, or transfers.".into());
            }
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
            if focus.match_talk || focus.tactics {
                if let Some(nf) = next_fixture_line(world, career) {
                    facts.push(nf);
                }
                if let Some(lf) = last_fixture_line(world, career) {
                    facts.push(lf);
                }
            } else {
                facts.push("- Coaching staff: ready to help on the pitch; save tactical or drill details for when the manager asks.".into());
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
            if focus.finances || focus.recruitment || focus.contracts {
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
            } else {
                facts.push("- Club executive operations: ticking over smoothly; share budget or board figures only if asked.".into());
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

    #[test]
    fn dof_casual_greeting_omits_targets_and_loan_roster() {
        let (mut world, career) = fixture();
        let club_id = career.club_id;
        let other_club = world.clubs.iter().find(|c| c.id != club_id).unwrap().id;
        // Put a club player out on loan so loan facts exist in the save.
        if let Some(p) = world.players.iter_mut().find(|p| p.club_id == Some(club_id) && p.loan.is_none()) {
            p.club_id = Some(other_club);
            p.loan = Some(crate::model::Loan {
                parent_id: club_id,
                until: career.date.add_days(240),
                wage_pct: 50,
                option_to_buy: None,
                clauses: crate::model::LoanClauses::default(),
            });
        }
        let dof = world
            .club_staff(club_id)
            .find(|s| matches!(s.role, StaffRole::DirectorOfFootball | StaffRole::TechnicalDirector))
            .or_else(|| world.club_staff(club_id).next())
            .expect("staff");
        let dof_id = dof.id;
        if let Some(s) = world.staff.iter_mut().find(|s| s.id == dof_id) {
            s.role = StaffRole::DirectorOfFootball;
        }

        let focus = BriefFocus::for_conversation(&world, &career, Who::Staff(dof_id), Some(Subject::General), None, &[], "how are you");
        assert!(!focus.loans && !focus.recruitment && !focus.contracts);

        let b = build_focused(&world, &career, Who::Staff(dof_id), focus);
        let joined = b.facts.join("\n");
        assert!(joined.contains("Department overview"), "casual DoF chat should stay lean: {joined}");
        assert!(!joined.contains("Players currently out on loan"), "casual DoF chat must not dump loan roster: {joined}");
        assert!(!joined.contains("Shortlist"), "casual DoF chat must not dump transfer shortlist: {joined}");
    }

    #[test]
    fn dof_loan_query_grounds_club_date_and_recall_policy() {
        let (mut world, career) = fixture();
        let club_id = career.club_id;
        let other_club = world.clubs.iter().find(|c| c.id != club_id).unwrap().id;
        let other_name = world.club(other_club).unwrap().name.clone();
        let loanee_name = {
            let p = world.players.iter_mut().find(|p| p.club_id == Some(club_id) && p.loan.is_none()).unwrap();
            p.club_id = Some(other_club);
            p.loan = Some(crate::model::Loan {
                parent_id: club_id,
                until: career.date.add_days(240),
                wage_pct: 50,
                option_to_buy: None,
                clauses: crate::model::LoanClauses::default(),
            });
            p.person.display_name()
        };
        let dof_id = world.club_staff(club_id).next().unwrap().id;
        if let Some(s) = world.staff.iter_mut().find(|s| s.id == dof_id) {
            s.role = StaffRole::DirectorOfFootball;
        }

        let focus = BriefFocus::for_conversation(
            &world,
            &career,
            Who::Staff(dof_id),
            Some(Subject::General),
            None,
            &[],
            "how are our players on loan doing?",
        );
        assert!(focus.loans);

        let b = build_focused(&world, &career, Who::Staff(dof_id), focus);
        let joined = b.facts.join("\n");
        assert!(joined.contains(&loanee_name), "should list loanee: {joined}");
        assert!(joined.contains(&other_name), "should list borrowing club: {joined}");
        assert!(joined.contains("NOT scheduled for recall"), "should explicitly state not scheduled for recall: {joined}");
        assert!(joined.contains("NONE of these loanees are scheduled for recall"), "should state no-recall policy: {joined}");
    }

    #[test]
    fn agent_never_pitches_own_club_loanee() {
        let (mut world, career) = fixture();
        let club_id = career.club_id;
        let other_club = world.clubs.iter().find(|c| c.id != club_id).unwrap().id;
        let agent_id = world.agents[0].id;
        let loanee_full = {
            let p = world.players.iter_mut().find(|p| p.club_id == Some(club_id) && p.loan.is_none()).unwrap();
            p.agent_id = Some(agent_id);
            p.club_id = Some(other_club);
            p.loan = Some(crate::model::Loan {
                parent_id: club_id,
                until: career.date.add_days(200),
                wage_pct: 50,
                option_to_buy: None,
                clauses: crate::model::LoanClauses::default(),
            });
            p.person.full_name()
        };

        let b = build_focused(&world, &career, Who::Agent(agent_id), BriefFocus::full());
        let own_line = b.facts.iter().find(|l| l.contains("Your clients owned by")).expect("own clients line");
        assert!(own_line.contains(&loanee_full), "loaned-out own client should be under owned clients: {own_line}");
        let pitched_lines: Vec<&String> = b.facts.iter().filter(|l| l.trim_start().starts_with("* ")).collect();
        assert!(
            !pitched_lines.iter().any(|l| l.contains(&loanee_full)),
            "agent must NEVER pitch a player owned by the user's club: {pitched_lines:?}"
        );
    }

    #[test]
    fn preseason_player_gets_preseason_note_not_zero_apps() {
        let (world, mut career) = fixture();
        // Ensure zero competitive matches played.
        for f in &mut career.season.fixtures {
            f.result = None;
        }
        let pid = world.squad(career.club_id).next().unwrap().id;
        if let Some(st) = career.players.get_mut(&pid) {
            st.apps = 0;
        }
        let b = build_focused(&world, &career, Who::Player(pid), BriefFocus::casual());
        let joined = b.facts.join("\n");
        assert!(joined.contains("pre-season"), "pre-season player should see pre-season note: {joined}");
        assert!(!joined.contains("0 apps, 0 goals"), "pre-season player should not see 0 apps stat dump: {joined}");
    }
}
