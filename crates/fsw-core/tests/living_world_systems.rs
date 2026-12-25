//! Integration tests covering the four living-world pillars:
//! 1. Attribute-driven Staff Competence (tactics, formations, set pieces, LLM prompts)
//! 2. AI Opponent Tactics (clean rule reversion, Plan B / live reads, 4-4-2 attacking subs)
//! 3. Player Reactions (training overload/jadedness, Burnout, harsh discipline memory, SubReluctance & SetPieceEgo, OOP & tactical churn)
//! 4. Supporter Memory ("Terrace Chronicle", recurring fan stances, mood anchor, attendance & board pressure)

use fsw_core::career::dynamics;
use fsw_core::career::extra::discipline::{self, Incident, Kind as DiscKind};
use fsw_core::career::kickfeed;
use fsw_core::career::supporters::{self, TerraceKind};
use fsw_core::career::{bench, new_career, sheets, tactics_lab, training, Seat};
use fsw_core::matchsim::engine::{LiveMatch, MatchCommand};
use fsw_core::matchsim::{MatchConditions, MatchOutcome, TeamStats, Weather};
use fsw_core::model::{PlayingStyle, Position, SquadRole, StaffRole};
use fsw_core::tactics::{ai_plan, PlanPreset};
use fsw_core::talk::{chat, memory, prompt, relations, Who};
use fsw_core::Pack;

fn setup() -> (fsw_core::model::World, fsw_core::career::Career) {
    let pack = Pack::england();
    let mut world = fsw_core::generate(&pack, 42);
    let club = world.competitions.iter().find(|c| c.tier == Some(1)).unwrap().club_ids[0];
    let career = new_career(&mut world, club, Seat::club(false, true)).unwrap();
    (world, career)
}

#[test]
fn staff_set_piece_coach_and_attribute_driven_tactical_advice() {
    let (mut world, career) = setup();
    let club = career.club_id;

    // Demote existing coaches' set_pieces so a dedicated SetPieceCoach stands out.
    for s in world.staff.iter_mut().filter(|s| s.club_id == Some(club)) {
        s.attributes.set_pieces = 30;
        s.attributes.tactical = 28;
        s.attributes.analysing_data = 28;
        s.attributes.judging_team_data = 28;
    }

    // Weak set-piece advice gives truncated routines (<= 1) and no marking jobs.
    let (weak_sp, _, weak_notes) = tactics_lab::set_piece_advice(&world, &career);
    assert!(weak_sp.routines.len() <= 1, "weak coach should only plan basic routines");
    assert!(weak_sp.assignments.is_empty(), "weak coach should not plan opponent marking jobs");
    assert!(weak_notes.iter().any(|n| n.contains("Basic set-piece setup")));

    // Hire/convert a specialist SetPieceCoach with elite set_pieces = 88.
    let coach_idx = world.staff.iter().position(|s| s.club_id == Some(club) && s.role == StaffRole::Coach).unwrap();
    world.staff[coach_idx].role = StaffRole::SetPieceCoach;
    world.staff[coach_idx].attributes.set_pieces = 88;
    let sp_coach_id = world.staff[coach_idx].id;

    // SetPieceCoach is now recognised by set_piece_advice AND sits on the matchday bench.
    let (elite_sp, _, elite_notes) = tactics_lab::set_piece_advice(&world, &career);
    assert!(elite_sp.routines.len() > weak_sp.routines.len(), "elite SetPieceCoach builds full routines");
    assert!(elite_notes[0].contains(&world.staff[coach_idx].person.full_name()), "dedicated SetPieceCoach should lead set_piece_advice");
    assert!(bench::staff_on_bench(&world, &career).iter().any(|(id, role)| *id == sp_coach_id && *role == StaffRole::SetPieceCoach));

    // Opposition report depth scales with Assistant Manager / Analyst skill.
    let opp = world.competitions.iter().find(|c| c.tier == Some(1)).unwrap().club_ids[1];
    let weak_rep = tactics_lab::opposition_report(&world, &career, opp).unwrap();
    assert!(weak_rep.pressing.contains("Hard to judge"), "weak advisor should admit limited pressing read");
    assert!(weak_rep.suggested.len() <= 1, "weak advisor suggests at most 1 opposition instruction");

    let assman_idx = world.staff.iter().position(|s| s.club_id == Some(club) && s.role == StaffRole::AssistantManager).unwrap();
    world.staff[assman_idx].attributes.tactical = 86;
    world.staff[assman_idx].attributes.analysing_data = 86;
    world.staff[assman_idx].attributes.judging_ability = 86;
    let strong_rep = tactics_lab::opposition_report(&world, &career, opp).unwrap();
    assert!(!strong_rep.pressing.contains("Hard to judge"));
    assert!(strong_rep.suggested.len() >= 2, "elite advisor provides deeper opposition instructions");

    // Pre-match review matchup depth & human TeamSheet::ai scale with AssMan quality.
    let strong_rev = tactics_lab::review(&world, &career);
    let strong_sheet = sheets::build_sheet(&world, &career, club, false);
    assert!(strong_sheet.ai.tactical >= 80, "human sheet.ai should reflect elite AssMan (got {})", strong_sheet.ai.tactical);

    // Weak advisor biases formation_fits toward their preferred formation and gives shallower review.
    world.staff[assman_idx].attributes.tactical = 25;
    world.staff[assman_idx].attributes.judging_ability = 25;
    world.staff[assman_idx].attributes.analysing_data = 25;
    world.staff[assman_idx].preferred_formation = "3-5-2".into();
    let weak_rev = tactics_lab::review(&world, &career);
    let weak_sheet = sheets::build_sheet(&world, &career, club, false);
    assert!(weak_sheet.ai.tactical <= 30, "human sheet.ai should reflect weak AssMan (got {})", weak_sheet.ai.tactical);
    assert!(
        weak_rev.matchups.len() <= 2 && strong_rev.matchups.len() >= weak_rev.matchups.len(),
        "weak advisor should cap review matchups to <= 2 (weak={}, strong={})",
        weak_rev.matchups.len(),
        strong_rev.matchups.len()
    );
    let biased_fits = tactics_lab::formation_fits(&world, &career);
    let biased_352 = biased_fits.iter().find(|f| f.name == "3-5-2").unwrap().score;
    world.staff[assman_idx].attributes.tactical = 90;
    world.staff[assman_idx].attributes.judging_ability = 90;
    let obj_fits = tactics_lab::formation_fits(&world, &career);
    let obj_352 = obj_fits.iter().find(|f| f.name == "3-5-2").unwrap().score;
    assert!(biased_352 > obj_352 + 1.0, "weak advisor should noticeably bias toward preferred formation ({biased_352} vs {obj_352})");
}

#[test]
fn staff_llm_prompt_carries_attribute_filtered_tactical_and_set_piece_knowledge() {
    let (mut world, mut career) = setup();
    let club = career.club_id;
    let assman_idx = world.staff.iter().position(|s| s.club_id == Some(club) && s.role == StaffRole::AssistantManager).unwrap();
    let assman_id = world.staff[assman_idx].id;

    // Low tactical / low set_pieces Assistant Manager.
    world.staff[assman_idx].attributes.tactical = 30;
    world.staff[assman_idx].attributes.analysing_data = 30;
    world.staff[assman_idx].attributes.set_pieces = 30;
    world.staff[assman_idx].preferred_formation = "4-4-2".into();
    world.staff[assman_idx].preferred_style = PlayingStyle::Direct;

    let cid = chat::start(&world, &mut career, chat::Kind::Staff { staff: assman_id }).unwrap();
    let conv = career.talk.conversations.iter().find(|c| c.id == cid).unwrap().clone();
    let (low_prompt, _) = prompt::build_with(&world, &career, &conv, "What do you think of our tactics and corners?", "", true);
    assert!(low_prompt.system.contains("Current tactic:"), "staff prompt must include current tactic");
    assert!(low_prompt.system.contains("Your tactical grasp is basic"), "low tactical attribute should be reflected in prompt");
    assert!(low_prompt.system.contains("Set pieces are not your strength"), "low set_pieces should defer dead-ball routines");
    assert!(low_prompt.system.contains("basic on tactics"));

    // High tactical / high set_pieces Assistant Manager.
    world.staff[assman_idx].attributes.tactical = 85;
    world.staff[assman_idx].attributes.analysing_data = 82;
    world.staff[assman_idx].attributes.set_pieces = 78;
    let (high_prompt, _) = prompt::build_with(&world, &career, &conv, "Break down our next opponent and set pieces.", "", true);
    assert!(high_prompt.system.contains("tactically sharp"));
    assert!(high_prompt.system.contains("Next opponent ("), "high tactical staff should receive opposition breakdown");
    assert!(high_prompt.system.contains("Set pieces (your rating 78/100)"), "high set_pieces staff should receive taker/routine details");
}

#[test]
fn ai_plan_rules_revert_cleanly_and_cover_red_cards_and_extra_time() {
    let plan = ai_plan(0.5, 0.4);
    assert!(plan.rules.iter().all(|r| r.revert), "every AI match plan rule must revert cleanly");
    assert!(plan.rules.iter().any(|r| r.then.preset == PlanPreset::TenMen), "all AI managers should adapt to 10 men");
    assert!(plan.rules.iter().any(|r| r.then.preset == PlanPreset::ExtraTime), "all AI managers should handle extra time");
}

#[test]
fn player_training_overload_discipline_and_will_reactions_work() {
    let (mut world, mut career) = setup();
    let club = career.club_id;

    // Pick a senior outfield player for training overload & discipline tests.
    let pid = world
        .squad(club)
        .find(|p| p.squad == SquadRole::Senior && p.position != Position::GK)
        .unwrap()
        .id;
    let p_idx = world.players.iter().position(|p| p.id == pid).unwrap();
    world.players[p_idx].hidden.personality.professionalism = 35;
    world.players[p_idx].hidden.personality.temperament = 30;
    world.players[p_idx].hidden.personality.self_confidence = 88;
    world.players[p_idx].hidden.personality.cooperativeness = 35;
    world.players[p_idx].position = Position::ST;

    // 1. Heavy training + jadedness -> mood drop, memory, knock on door, dynamics factor, and PDS Burnout.
    career.training.intensity = training::Intensity::Hard;
    career.training.players.entry(pid).or_default().load = training::PlayerLoad::Extra;
    career.training.players.entry(pid).or_default().jaded = 0.75;
    let mood_before = career.talk.mood(pid);
    training::weekly(&mut world, &mut career);
    assert!(career.talk.mood(pid) < mood_before, "overworked jaded player should lose mood");
    assert!(
        memory::recall(&career, Who::Player(pid), &[]).contains("training ground"),
        "overworked player should remember heavy training"
    );
    assert!(
        career.talk.comms.requests.iter().any(|r| r.from == Who::Player(pid) && r.reason.contains("overworked")),
        "jaded overworked player should ask for a lighter week"
    );
    let dv = dynamics::view(&world, &career);
    let pv = dv.players.iter().find(|p| p.id == pid).unwrap();
    assert!(pv.factors.iter().any(|f| f.key == "training_load" && f.value < 0), "dynamics should surface training_load penalty");

    // 2. Harsh disciplinary fine -> writes memory and opens complaint request.
    career.extra.discipline.incidents.push(Incident {
        id: 999,
        date: career.date,
        player: pid,
        kind: DiscKind::Late,
        step: None,
        outcome: String::new(),
    });
    let _ = discipline::handle(&mut world, &mut career, 999, 3).unwrap();
    assert!(
        memory::recall(&career, Who::Player(pid), &[]).contains("harsh punishment"),
        "harsh fine must be remembered by the player"
    );
    assert!(
        career.talk.comms.requests.iter().any(|r| r.from == Who::Player(pid) && r.reason.contains("unfair")),
        "harsh fine on low-temperament player should trigger a knock on the door"
    );

    // 3. SubReluctance & SetPieceEgo wired into TeamSheet & LiveMatch.
    relations::adjust(&mut career, Who::Player(pid), Who::User, -30, 0, 0);
    // Ensure our striker is picked in the starting XI.
    if let Some(cs) = career.clubs.get_mut(&club) {
        cs.tactic.auto_select = false;
        let slots = cs.tactic.slots();
        let st_slot = slots.iter().position(|s| s.position == Position::ST).unwrap_or(10);
        cs.tactic.lineup = vec![None; slots.len()];
        cs.tactic.lineup[st_slot] = Some(pid);
        cs.tactic.takers.penalties = None;
    }
    let sheet = sheets::build_sheet(&world, &career, club, false);
    let mp = sheet.starters.iter().find(|p| p.id == pid).unwrap();
    assert!(mp.sub_reluctant, "low-trust hot-headed confident player should have sub_reluctant flag set");
    assert_eq!(sheet.takers.penalties, Some(pid), "SetPieceEgo attacker with low trust should claim penalties");
    assert!(
        sheet.refused_orders.iter().any(|(id, _)| *id == pid),
        "TeamSheet::refused_orders should record active tactical/set-piece refusals"
    );

    // Hooking him early uninjured records a touchline sub clash in MatchOutcome.
    let opp_id = world.competitions.iter().find(|c| c.tier == Some(1)).unwrap().club_ids[1];
    let opp = sheets::build_sheet(&world, &career, opp_id, true);
    let cond = MatchConditions {
        pitch_length: 105.0,
        pitch_width: 68.0,
        weather: Weather::Clear,
        home_advantage: true,
        referee_strictness: 50,
        referee: Default::default(),
        pitch: fsw_core::matchsim::NEUTRAL_PITCH,
        temperature: 14,
        knockout: false,
        seed: 77,
        aggregate: [0, 0],
    };
    let mut lm = LiveMatch::new(sheet.clone(), opp, cond, [true, false]);
    lm.advance(35.0 * 60.0);
    let sub_on = sheet.bench.iter().find(|b| b.natural_position != Position::GK).unwrap().id;
    let _ = lm.command(0, MatchCommand::Substitute { off: pid, on: sub_on });
    let outcome = lm.finish();
    assert!(outcome.sub_clashes.contains(&pid), "early substitution of SubReluctance player should record a touchline clash");
}

#[test]
fn supporter_terrace_memory_fan_stances_drift_and_attendance_work() {
    let (mut world, mut career) = setup();
    let club = career.club_id;
    let rival = world.competitions.iter().find(|c| c.tier == Some(1)).unwrap().club_ids[1];
    if let Some(c) = world.clubs.iter_mut().find(|c| c.id == club) {
        if !c.rival_ids.contains(&rival) {
            c.rival_ids.push(rival);
        }
    }

    // Create recurring Kickfeed fans for the club.
    let fans = kickfeed::fans_of(&world, &mut career, club);
    assert!(fans.len() >= 8, "only {} recurring fans", fans.len());

    // Simulate a 3-0 derby victory!
    let mut f = career.season.fixtures[0].clone();
    f.home = club;
    f.away = rival;
    f.kind = fsw_core::career::FixtureKind::League;
    let hero_id = world.squad(club).find(|p| p.position == Position::ST).unwrap().id;
    let outcome = MatchOutcome {
        home_goals: 3,
        away_goals: 0,
        extra_time: false,
        penalties: None,
        events: vec![],
        stats: [TeamStats::default(), TeamStats::default()],
        players: vec![fsw_core::matchsim::PlayerMatchStats {
            id: hero_id,
            team: 0,
            minutes: 90,
            rating: 8.6,
            goals: 2,
            assists: 0,
            yellow: 0,
            red: false,
            injury_days: None,
            condition_after: 0.78,
        }],
        replay: None,
        analysis: None,
        pds: vec![],
        notes: vec![],
        sub_clashes: vec![],
    };
    supporters::after_match(&mut world, &mut career, &f, &outcome);

    let credit = supporters::credit_in_the_bank(&career, club);
    assert!(credit > 10, "3-0 derby win + cult hero should build strong credit in the bank (got {credit})");
    assert!(career.supporters.club(club).unwrap().cult_heroes.contains(&hero_id), "derby brace scorer becomes cult hero");
    assert!(
        supporters::recall(&career, club, 5).iter().any(|m| m.kind == TerraceKind::DerbyWin),
        "derby win should be stored in terrace memory"
    );

    // The supporters' daily drift moves fan_mood toward credit_in_the_bank / 2 (not 0).
    career.kickfeed.fan_mood = 0;
    for _ in 0..10 {
        supporters::daily_fan_mood(&world, &mut career);
    }
    assert!(career.kickfeed.fan_mood > 0, "positive terrace credit should pull daily fan_mood upward from 0");
    assert!(
        supporters::prompt_memory_line(&career, club).is_some_and(|s| s.contains("Terrace memory")),
        "prompt_memory_line should surface terrace memories for LLM prompts"
    );

    // Switching / resetting the club's Kickfeed preserves terrace credit baseline instead of hard 0.
    kickfeed::reset_club(&mut career);
    assert!(
        career.kickfeed.fan_mood > 0,
        "reset_club should seed fan_mood from credit_in_the_bank / 2 rather than resetting to 0 (got {})",
        career.kickfeed.fan_mood
    );

    // Selling the cult hero directly to the rival creates RivalBetrayal lore and a villain!
    supporters::on_player_sold(&mut world, &mut career, club, rival, hero_id);
    assert!(career.supporters.club(club).unwrap().villains.contains(&hero_id));
    assert!(
        supporters::recall(&career, club, 6).iter().any(|m| m.kind == TerraceKind::RivalBetrayal),
        "selling cult hero to rival should be remembered as a betrayal"
    );
    assert!(
        career.kickfeed.fans.iter().filter(|f| f.club == club).any(|f| f.grudge.is_some()),
        "recurring fans should hold a personal grudge over the betrayal"
    );

    // Attendance factor responds to supporter sentiment & confidence.
    if let Some(c) = world.clubs.iter_mut().find(|c| c.id == club) {
        c.record.supporters.culture.confidence = 90;
        c.record.supporters.culture.sentiment = 80;
    }
    career.kickfeed.fan_mood = 70;
    let high_att = supporters::attendance_factor(&world, &career, club);
    if let Some(c) = world.clubs.iter_mut().find(|c| c.id == club) {
        c.record.supporters.culture.confidence = 15;
        c.record.supporters.culture.sentiment = -80;
    }
    career.kickfeed.fan_mood = -75;
    let low_att = supporters::attendance_factor(&world, &career, club);
    assert!(high_att > low_att + 0.15, "attendance factor must respond to supporter mood ({high_att} vs {low_att})");
}

#[test]
fn ft6_wait_squad_move_manager_card_and_tactical_discipline() {
    let (mut world, mut career) = setup();
    let club = career.club_id;

    // 1. In-day wait advances the agenda clock in place without travelling.
    let m0 = fsw_core::career::agenda::minute(&career);
    let wait_msg = fsw_core::career::agenda::wait(&world, &mut career, Some(30)).unwrap();
    let m1 = fsw_core::career::agenda::minute(&career);
    assert!(m1 > m0 && m1 <= m0 + 30, "agenda::wait(Some(30)) must advance clock ({m0} -> {m1}): {wait_msg}");

    // 2. Moving own players between First Team / U21 / U18 enforces age cap & triggers demotion fallout.
    let senior_id = world
        .squad(club)
        .find(|p| p.squad == SquadRole::Senior && p.person.birth_date.age_on(career.date) >= 22)
        .unwrap()
        .id;
    let u18_err = fsw_core::career::academy::move_player_squad(&mut world, &mut career, senior_id, SquadRole::Youth);
    assert!(u18_err.is_err(), "players over 18 must not be moved to U18");

    let mood_before = career.talk.mood(senior_id);
    let demote_msg = fsw_core::career::academy::move_player_squad(&mut world, &mut career, senior_id, SquadRole::Reserve).unwrap();
    assert!(demote_msg.contains("U21"), "expected U21 move message, got: {demote_msg}");
    assert_eq!(world.player(senior_id).unwrap().squad, SquadRole::Reserve);
    assert!(career.talk.mood(senior_id) < mood_before, "demoting senior player should drop mood");
    assert!(
        memory::recall(&career, Who::Player(senior_id), &[]).contains("demoted"),
        "demoted senior player should remember demotion"
    );

    // 3. Manager touchline booking is recorded into live match stats & commentary ticker.
    let opp_id = world.competitions.iter().find(|c| c.tier == Some(1)).unwrap().club_ids[1];
    let home = sheets::build_sheet(&world, &career, club, false);
    let away = sheets::build_sheet(&world, &career, opp_id, true);
    let cond = MatchConditions {
        pitch_length: 105.0,
        pitch_width: 68.0,
        weather: Weather::Clear,
        home_advantage: true,
        referee_strictness: 50,
        referee: Default::default(),
        pitch: fsw_core::matchsim::NEUTRAL_PITCH,
        temperature: 14,
        knockout: false,
        seed: 91,
        aggregate: [0, 0],
    };
    let mut lm = LiveMatch::new(home, away, cond, [true, false]);
    let yellow_before = lm.snapshot().stats[0].yellow;
    lm.record_manager_card(0, false, "Alex Boss");
    let snap = lm.snapshot();
    assert_eq!(snap.stats[0].yellow, yellow_before + 1, "manager yellow card must increment match stats");
    let outcome = lm.finish();
    assert!(
        outcome.notes.iter().any(|n| format!("{:?}", n.kind).contains("Manager booked: Alex Boss")),
        "manager yellow card must appear in match commentary ticker notes"
    );

    // 4. Staff LLM prompt explicitly instructs coaching within the current formation by default.
    let assman_id = world
        .staff
        .iter()
        .find(|s| s.club_id == Some(club) && s.role == StaffRole::AssistantManager)
        .unwrap()
        .id;
    let cid = chat::start(&world, &mut career, chat::Kind::Staff { staff: assman_id }).unwrap();
    let conv = career.talk.conversations.iter().find(|c| c.id == cid).unwrap().clone();
    let (p, _) = prompt::build_with(&world, &career, &conv, "Is this tactic good?", "", true);
    assert!(
        p.system.contains("Coaching discipline: real coaches rarely tear up their formation"),
        "staff prompt must discourage constant formation changes"
    );

    // 5. Player interest markers mark an external player as scouted immediately on assignment + shortlist.
    let ext_pid = world.players.iter().find(|pl| pl.club_id.is_some() && pl.club_id != Some(club)).unwrap().id;
    let _ = fsw_core::career::market::scout(&world, &mut career, ext_pid);
    fsw_core::career::market::toggle_shortlist(&world, &mut career, ext_pid).unwrap();
    let markers = fsw_core::career::view::player_interest_markers(&world, &career);
    assert!(markers.scouted.contains(&ext_pid), "assigned scout target should appear in scouted markers immediately");
    assert!(markers.shortlisted.contains(&ext_pid), "shortlisted external player should appear in markers");
    assert!(!markers.shortlisted.contains(&senior_id), "own club players must never be marked yellow");

    // 6. 7-day FM-style processing calendar view renders cleanly with today highlighted.
    let cal = fsw_core::career::view::processing_calendar(&world, &career);
    assert_eq!(cal.days.len(), 7, "processing calendar should cover 7 days");
    assert_eq!(cal.days.iter().filter(|d| d.is_today).count(), 1, "exactly one day should be marked today");
    assert!(!cal.hint.is_empty());
}
