//! Active manager counterplay for Performance Dynamics states: concrete
//! decisions you can take when you uncover a player's drop (rest from
//! training, fine vs quiet warning, captain mediation, compassionate leave,
//! senior mentoring, or public press backing).

use serde::{Deserialize, Serialize};

use super::*;
use crate::model::{Id, SquadRole, World};
use crate::pds::Kind;
use crate::talk::Who;

/// Concrete managerial responses to known negative PDS states.
#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Hash)]
#[serde(rename_all = "snake_case")]
pub enum CounterplayAction {
    RestFromTraining,
    FinePlayer,
    QuietWarning,
    CaptainMediation,
    CompassionateLeave,
    CompatriotMentor,
    PublicBacking,
}

/// One action offered in the UI for a specific player right now.
#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
pub struct CounterplayOption {
    pub action: CounterplayAction,
    pub label: String,
    pub detail: String,
    pub target_state: &'static str,
    pub on_cooldown: bool,
}

/// Result returned after carrying out a counterplay action.
#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
pub struct ActionOutcome {
    pub ok: bool,
    pub summary: String,
    pub cleared: Vec<Kind>,
    pub added: Vec<Kind>,
}

fn cooldown_key(player: Id, action: CounterplayAction) -> String {
    format!("{player}:{action:?}")
}

fn on_cooldown(career: &Career, player: Id, action: CounterplayAction) -> bool {
    career.pds.action_cooldown.get(&cooldown_key(player, action)).is_some_and(|u| *u >= career.date)
}

fn set_cooldown(career: &mut Career, player: Id, action: CounterplayAction, days: i64) {
    career.pds.action_cooldown.insert(cooldown_key(player, action), career.date.add_days(days));
}

/// Counterplay options currently available for `player` based on the states
/// the human manager actually knows about.
pub fn available_actions(world: &World, career: &Career, player_id: Id) -> Vec<CounterplayOption> {
    if career.pds.off || !career.seat.manager {
        return Vec::new();
    }
    let Some(p) = world.player(player_id) else { return Vec::new() };
    if p.club_id != Some(career.club_id) {
        return Vec::new();
    }
    let known: Vec<Kind> = context::current(world, career, p)
        .into_iter()
        .filter(|t| t.known && !pds::def(t.kind).good && pds::def(t.kind).scope != Scope::Team)
        .map(|t| t.kind)
        .collect();
    if known.is_empty() {
        return Vec::new();
    }
    let has_k = |k: Kind| known.contains(&k);
    let mut out = Vec::new();

    if has_k(Kind::Burnout) {
        out.push(CounterplayOption {
            action: CounterplayAction::RestFromTraining,
            label: "Rest from training".into(),
            detail: "Take him off full sessions for a few days to clear burnout and build Fresh legs for matchday.".into(),
            target_state: pds::def(Kind::Burnout).name,
            on_cooldown: on_cooldown(career, player_id, CounterplayAction::RestFromTraining),
        });
    }

    if let Some(bad) = [Kind::Hungover, Kind::Complacent, Kind::ToxicInfluence].into_iter().find(|&k| has_k(k)) {
        out.push(CounterplayOption {
            action: CounterplayAction::FinePlayer,
            label: "Fine & discipline".into(),
            detail: "Come down hard. Professionals respond with a Point to prove; volatile characters may grow frustrated.".into(),
            target_state: pds::def(bad).name,
            on_cooldown: on_cooldown(career, player_id, CounterplayAction::FinePlayer),
        });
        out.push(CounterplayOption {
            action: CounterplayAction::QuietWarning,
            label: "Quiet warning".into(),
            detail: "Handle it privately. Protects trust and clears the immediate issue, though softer on discipline.".into(),
            target_state: pds::def(bad).name,
            on_cooldown: on_cooldown(career, player_id, CounterplayAction::QuietWarning),
        });
    }

    let cap = captain_of(world, career, career.club_id).filter(|(cid, _)| *cid != player_id);
    if let Some((cid, _)) = cap {
        if let Some(bad) = [Kind::Feud, Kind::Frustrated, Kind::Unsettled, Kind::ToxicInfluence].into_iter().find(|&k| has_k(k)) {
            let cap_name = world.player(cid).map(|c| c.person.last_name.clone()).unwrap_or_else(|| "the captain".into());
            out.push(CounterplayOption {
                action: CounterplayAction::CaptainMediation,
                label: format!("Ask {cap_name} to step in"),
                detail: "Have your captain mediate in the dressing room to defuse tension or settle a feud.".into(),
                target_state: pds::def(bad).name,
                on_cooldown: on_cooldown(career, player_id, CounterplayAction::CaptainMediation),
            });
        }
    }

    if let Some(bad) = [Kind::FamilyWorries, Kind::Homesick, Kind::Distracted].into_iter().find(|&k| has_k(k)) {
        out.push(CounterplayOption {
            action: CounterplayAction::CompassionateLeave,
            label: "Grant short leave".into(),
            detail: "Give him a few days away from the training ground to clear his head and build loyalty.".into(),
            target_state: pds::def(bad).name,
            on_cooldown: on_cooldown(career, player_id, CounterplayAction::CompassionateLeave),
        });
    }

    if let Some(bad) = [Kind::Homesick, Kind::FearOfInjury, Kind::BigGameNerves].into_iter().find(|&k| has_k(k)) {
        out.push(CounterplayOption {
            action: CounterplayAction::CompatriotMentor,
            label: "Pair with senior mentor".into(),
            detail: "Pair him with a trusted teammate or compatriot to steady his nerves and help him settle.".into(),
            target_state: pds::def(bad).name,
            on_cooldown: on_cooldown(career, player_id, CounterplayAction::CompatriotMentor),
        });
    }

    if let Some(bad) = [Kind::PressureCooker, Kind::Scapegoat, Kind::Frustrated].into_iter().find(|&k| has_k(k)) {
        out.push(CounterplayOption {
            action: CounterplayAction::PublicBacking,
            label: "Back him in the press".into(),
            detail: "Publicly defend him to take the heat off and restore his confidence.".into(),
            target_state: pds::def(bad).name,
            on_cooldown: on_cooldown(career, player_id, CounterplayAction::PublicBacking),
        });
    }

    out
}

/// Executes a counterplay action for `player_id`.
pub fn perform_action(world: &World, career: &mut Career, player_id: Id, action: CounterplayAction) -> ActionOutcome {
    if career.pds.off || !career.seat.manager {
        return ActionOutcome { ok: false, summary: "Not available right now.".into(), cleared: vec![], added: vec![] };
    }
    let Some(p) = world.player(player_id).cloned() else {
        return ActionOutcome { ok: false, summary: "Player not found.".into(), cleared: vec![], added: vec![] };
    };
    if p.club_id != Some(career.club_id) {
        return ActionOutcome { ok: false, summary: "You can only manage your own players.".into(), cleared: vec![], added: vec![] };
    }
    if on_cooldown(career, player_id, action) {
        return ActionOutcome { ok: false, summary: "You already took this step recently — give it a few days to take effect.".into(), cleared: vec![], added: vec![] };
    }

    let c = &p.hidden.personality;
    let first = p.person.first_name.clone();
    let mut cleared = Vec::new();
    let mut added = Vec::new();
    let summary: String;

    match action {
        CounterplayAction::RestFromTraining => {
            if clear(career, player_id, Kind::Burnout, "rested from training by you") {
                cleared.push(Kind::Burnout);
            }
            career.pds.rested_until.insert(player_id, career.date.add_days(6));
            if let Some(ps) = career.players.get_mut(&player_id) {
                ps.condition = (ps.condition + 0.08).min(1.0);
            }
            if let Some(pt) = career.training.players.get_mut(&player_id) {
                pt.jaded = (pt.jaded - 0.35).max(0.0);
            }
            career.talk.shift_mood(player_id, 5);
            crate::talk::relations::adjust(career, Who::Player(player_id), Who::User, 4, 3, 0);
            set_cooldown(career, player_id, action, 7);
            summary = format!("You gave {first} light duties for the week. His legs look fresher and he should bring Fresh legs into the next match.");
        }
        CounterplayAction::FinePlayer => {
            for k in [Kind::Hungover, Kind::Complacent, Kind::ToxicInfluence] {
                if clear(career, player_id, k, "fined and disciplined by you") {
                    cleared.push(k);
                }
            }
            if c.professionalism >= 58 || c.resilience >= 62 {
                if put(world, career, &p, Kind::PointToProve, 1.05, "stung by your fine and determined to respond", Some("you".into())) {
                    added.push(Kind::PointToProve);
                }
                crate::talk::relations::adjust(career, Who::Player(player_id), Who::User, 1, 5, 0);
                summary = format!("{first} took the fine on the chin — he looks fired up with a Point to prove.");
            } else {
                if put(world, career, &p, Kind::Frustrated, 0.95, "unhappy with your fine", Some("you".into())) {
                    added.push(Kind::Frustrated);
                }
                career.talk.shift_mood(player_id, -10);
                crate::talk::relations::adjust(career, Who::Player(player_id), Who::User, -8, -4, 4);
                summary = format!("{first} resented the fine and walked out frustrated, though the rest of the squad saw you draw a line.");
            }
            set_cooldown(career, player_id, action, 7);
        }
        CounterplayAction::QuietWarning => {
            for k in [Kind::Hungover, Kind::Complacent] {
                if clear(career, player_id, k, "a quiet word in your office") {
                    cleared.push(k);
                }
            }
            let mut rng = career.rng(&format!("pds-warn-{player_id}-{}", career.date.to_days()));
            if c.professionalism > 0 && c.professionalism < 40 && rng.chance(0.35) {
                if put(world, career, &p, Kind::Complacent, 0.85, "felt he got off lightly", Some("you".into())) {
                    added.push(Kind::Complacent);
                }
                summary = format!("{first} appreciated the quiet word, though he may feel he got off lightly.");
            } else {
                crate::talk::relations::adjust(career, Who::Player(player_id), Who::User, 6, 3, 0);
                career.talk.shift_mood(player_id, 4);
                summary = format!("You kept it behind closed doors. {first} thanked you for handling it quietly and promised to sharpen up.");
            }
            set_cooldown(career, player_id, action, 7);
        }
        CounterplayAction::CaptainMediation => {
            let cap = captain_of(world, career, career.club_id).filter(|(cid, _)| *cid != player_id);
            let lead = cap.map(|(_, l)| l).unwrap_or(55);
            let cap_name = cap.and_then(|(cid, _)| world.player(cid)).map(|x| x.person.display_name()).unwrap_or_else(|| "Your captain".into());
            // Reduce rivalry with any feuding teammate in the squad.
            let mut defused_feud = false;
            let squad_ids: Vec<Id> = world.squad(career.club_id).filter(|q| q.id != player_id && q.squad == SquadRole::Senior).map(|q| q.id).collect();
            for qid in squad_ids {
                let rel = crate::talk::relations::get(world, career, Who::Player(player_id), Who::Player(qid));
                if i32::from(rel.rivalry) >= t::form::FEUD_RIVALRY() {
                    let cut = if lead >= 72 { -18 } else { -12 };
                    crate::talk::relations::adjust(career, Who::Player(player_id), Who::Player(qid), 6, 4, cut);
                    crate::talk::relations::adjust(career, Who::Player(qid), Who::Player(player_id), 6, 4, cut);
                    defused_feud = true;
                }
            }
            if defused_feud {
                cleared.push(Kind::Feud);
                clear_clues_for(career, player_id, Kind::Feud);
            }
            for k in [Kind::Frustrated, Kind::ToxicInfluence] {
                if clear(career, player_id, k, &format!("{cap_name} mediated")) {
                    cleared.push(k);
                }
            }
            career.talk.shift_mood(player_id, if lead >= 70 { 12 } else { 7 });
            set_cooldown(career, player_id, action, 10);
            summary = if defused_feud {
                format!("{cap_name} sat them down after training and cleared the air — the feud has cooled off.")
            } else {
                format!("{cap_name} put an arm around {first} in the dressing room and helped steady his mood.")
            };
        }
        CounterplayAction::CompassionateLeave => {
            for k in [Kind::FamilyWorries, Kind::Distracted] {
                if clear(career, player_id, k, "given compassionate leave") {
                    cleared.push(k);
                }
            }
            // Speed up homesick settling by shifting joined date back 30 days.
            if let Some(j) = career.dynamics.joined.get_mut(&player_id) {
                *j = j.add_days(-35);
            }
            career.pds.rested_until.insert(player_id, career.date.add_days(3));
            career.talk.shift_mood(player_id, 10);
            crate::talk::relations::adjust(career, Who::Player(player_id), Who::User, 10, 6, 0);
            if put(world, career, &p, Kind::Motivated, 0.9, "grateful for the time off you gave him", Some("you".into())) {
                added.push(Kind::Motivated);
            }
            set_cooldown(career, player_id, action, 14);
            summary = format!("You gave {first} a few days off to be with his family. He returned grateful and far more settled.");
        }
        CounterplayAction::CompatriotMentor => {
            let mentor = world
                .squad(career.club_id)
                .filter(|q| q.id != player_id && q.squad == SquadRole::Senior)
                .max_by_key(|q| {
                    let same_nat = i32::from(!p.person.nationality.is_empty() && q.person.nationality == p.person.nationality);
                    same_nat * 200 + i32::from(q.attributes.leadership) + i32::from(q.hidden.personality.professionalism)
                })
                .map(|q| (q.id, q.person.display_name()));
            if let Some((mid, mname)) = mentor {
                crate::talk::relations::adjust(career, Who::Player(player_id), Who::Player(mid), 12, 8, -4);
                crate::talk::relations::adjust(career, Who::Player(mid), Who::Player(player_id), 8, 6, -4);
                if clear(career, player_id, Kind::FearOfInjury, &format!("reassured by {mname}")) {
                    cleared.push(Kind::FearOfInjury);
                }
                if let Some(j) = career.dynamics.joined.get_mut(&player_id) {
                    *j = j.add_days(-45);
                }
                if put(world, career, &p, Kind::SettledIn, 0.9, &format!("helped to settle by {mname}"), Some(mname.clone())) {
                    added.push(Kind::SettledIn);
                }
                career.talk.shift_mood(player_id, 7);
                set_cooldown(career, player_id, action, 14);
                summary = format!("You paired {first} with {mname} in training and travel — he's already opening up and looks much calmer.");
            } else {
                summary = "No suitable senior teammate available to pair as a mentor.".into();
                return ActionOutcome { ok: false, summary, cleared, added };
            }
        }
        CounterplayAction::PublicBacking => {
            if clear(career, player_id, Kind::Scapegoat, "backed publicly in the press") {
                cleared.push(Kind::Scapegoat);
            }
            if clear(career, player_id, Kind::Frustrated, "backed publicly in the press") {
                cleared.push(Kind::Frustrated);
            }
            let power = talk_power(world, career);
            if put(world, career, &p, Kind::ConfidenceBoost, 0.95 * power, "publicly backed by you in the press", Some("you".into())) {
                added.push(Kind::ConfidenceBoost);
            }
            career.talk.shift_mood(player_id, 9);
            crate::talk::relations::adjust(career, Who::Player(player_id), Who::User, 7, 5, 0);
            crate::career::news::press(
                world,
                career,
                "Manager backs player",
                &format!("The boss came out firmly in support of {} today, insisting he has full faith in his quality.", p.person.display_name()),
                vec![career.club_id],
                vec![player_id],
            );
            set_cooldown(career, player_id, action, 10);
            summary = format!("You stood up for {first} in front of the press. It took the heat off him and gave him a real lift.");
        }
    }

    ActionOutcome { ok: true, summary, cleared, added }
}
