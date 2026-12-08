//! Staff disagreeing about the tactics. Now and then, in the weekly staff
//! meeting, a coach whose idea of football differs from the team's style
//! argues for a change (press higher, go more direct, sit deeper, keep the
//! ball) and another member of staff argues against it. The manager sides
//! with one of them, or with neither: backing a coach's idea changes the
//! tactic, and both coaches remember who was listened to.

use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::career::Career;
use crate::model::{Id, PlayingStyle, StaffRole, World};
use crate::tactics::{Instructions, OnWin};
use crate::talk::{relations, Who};

use super::style::{classify, label, StyleState};

crate::knobs! {
    KNOBS in "tactics.debate", group "people", section "Staff debates about tactics";
    /// Chance each week that two coaches disagree about the tactics (when they can).
    pub WEEKLY_CHANCE: f64 = 0.3 => [0.0, 1.0];
    /// Fewest days between debates.
    pub GAP_DAYS: i64 = 21 => [7, 120];
    /// Competitive matches played this season before the staff argue.
    pub MIN_MATCHES: u16 = 3 => [0, 20];
    /// Trust and respect gained by the coach whose idea is backed.
    pub BACKED: i32 = 6 => [0, 25];
    /// Respect lost by the coach who is overruled.
    pub OVERRULED: i32 = 3 => [0, 25];
    /// Days a debate stays open before it is dropped.
    pub OPEN_DAYS: i64 = 10 => [1, 30];
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Debate {
    pub date: crate::date::Date,
    /// The coach who wants a change, and what he wants.
    pub for_change: Id,
    pub change: PlayingStyle,
    pub for_text: String,
    /// The one who wants to keep things as they are.
    pub against: Id,
    pub against_text: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Settled {
    pub date: crate::date::Date,
    pub text: String,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct Debates {
    pub open: Option<Debate>,
    pub last: Option<crate::date::Date>,
    pub history: Vec<Settled>,
}

fn voices(world: &World, club: Id) -> Vec<&crate::model::Staff> {
    world
        .club_staff(club)
        .filter(|s| {
            matches!(s.role, StaffRole::AssistantManager | StaffRole::Coach | StaffRole::Analyst | StaffRole::HeadPerformanceAnalyst | StaffRole::SetPieceCoach)
        })
        .collect()
}

/// What a coach wants to change about the instructions.
pub fn push(i: &mut Instructions, to: PlayingStyle) {
    let up = |v: &mut u8, d: i16| *v = (i16::from(*v) + d).clamp(1, 100) as u8;
    match to {
        PlayingStyle::Pressing => {
            up(&mut i.pressing, 15);
            up(&mut i.engagement, 12);
            up(&mut i.line_height, 8);
        }
        PlayingStyle::Possession => {
            up(&mut i.directness, -15);
            up(&mut i.tempo, -10);
        }
        PlayingStyle::Direct => {
            up(&mut i.directness, 15);
            up(&mut i.tempo, 10);
        }
        PlayingStyle::Counter => {
            up(&mut i.line_height, -12);
            up(&mut i.engagement, -10);
            i.on_win = OnWin::Counter;
        }
        PlayingStyle::Balanced => {
            for v in [&mut i.pressing, &mut i.engagement, &mut i.line_height, &mut i.directness, &mut i.tempo] {
                *v = ((u16::from(*v) + 50) / 2) as u8;
            }
        }
    }
}

fn pitch(to: PlayingStyle, form: &str) -> String {
    match to {
        PlayingStyle::Pressing => format!("We're too passive. {form} Press higher and win it back near their box."),
        PlayingStyle::Possession => format!("We give the ball away too cheaply. {form} Slow it down and keep it."),
        PlayingStyle::Direct => format!("We're too slow on the ball. {form} Get it forward quicker and play in their half."),
        PlayingStyle::Counter => format!("We leave too much space behind us. {form} Sit deeper and hit them on the break."),
        PlayingStyle::Balanced => format!("We're overdoing it. {form} Find a middle way."),
    }
}

/// On Mondays: maybe two coaches disagree.
pub fn weekly(world: &World, career: &mut Career) {
    let d = &career.extra.tactics_plus.debate;
    let today = career.date;
    if let Some(o) = &d.open {
        if o.date.days_until(today) > OPEN_DAYS() {
            career.extra.tactics_plus.debate.open = None;
        }
        return;
    }
    if d.last.is_some_and(|l| l.days_until(today) < GAP_DAYS()) || !career.seat.manager {
        return;
    }
    let played: u16 = career.extra.tactics_plus.style.tally.iter().sum();
    if played < MIN_MATCHES() {
        return;
    }
    let h = crate::rng::hash_str(&format!("{}-debate-{}", career.seed, today.to_days()));
    if (h % 10_000) as f64 / 10_000.0 >= WEEKLY_CHANCE() {
        return;
    }
    let form = super::rolestats_form(career);
    // Realistic staff do not push for a tactical overhaul while the current plan
    // is cruising; require at least a dip (2+ non-wins in recent form) first.
    let recent_stumbles = form.chars().filter(|&c| c == 'L' || c == 'D').count();
    if recent_stumbles < 2 {
        return;
    }
    let Some(cs) = career.clubs.get(&career.club_id) else { return };
    let ours = classify(&cs.tactic.instructions);
    let staff = voices(world, career.club_id);
    // The one who wants a change: the most tactically minded coach who prefers another style.
    let Some(a) = staff.iter().filter(|s| s.preferred_style != ours).max_by_key(|s| s.attributes.tactical) else { return };
    let Some(b) = staff.iter().filter(|s| s.id != a.id && s.preferred_style != a.preferred_style).max_by_key(|s| s.attributes.tactical) else { return };
    let mut for_text = pitch(a.preferred_style, &form);
    if a.attributes.tactical >= 65 {
        for_text.push_str(" The squad's profile backs it up — we have the legs and passers to make it work.");
    } else if a.attributes.tactical < 45 {
        for_text.push_str(" It's the football I've always trusted, simple as that.");
    }
    let against_text = if b.preferred_style == ours {
        format!("I disagree. The {} is working and the players know it. Changing now costs us what we've drilled.", label(ours).to_lowercase())
    } else {
        format!("Not that. If we change anything it should be towards {}, but I'd rather we stuck with what we know.", label(b.preferred_style).to_lowercase())
    };
    let (an, bn) = (a.person.full_name(), b.person.full_name());
    career.extra.tactics_plus.debate.open = Some(Debate {
        date: today,
        for_change: a.id,
        change: a.preferred_style,
        for_text: for_text.clone(),
        against: b.id,
        against_text: against_text.clone(),
    });
    career.extra.tactics_plus.debate.last = Some(today);
    career.message(
        "Staff meeting",
        "The staff disagree about the tactics",
        format!("{an}: \"{for_text}\"\n{bn}: \"{against_text}\"\nSide with one of them on the Playing style page (Tactics menu)."),
    );
}

/// The manager settles the open debate: `side` is "change", "keep" or "neither".
pub fn answer(world: &mut World, career: &mut Career, args: &Value) -> Result<String, String> {
    let side = crate::career::pages::arg_str(args, "side")?;
    let d = career.extra.tactics_plus.debate.open.clone().ok_or("There is no debate open.")?;
    let name = |id: Id| world.staff.iter().find(|s| s.id == id).map(|s| s.person.full_name()).unwrap_or_default();
    let (an, bn) = (name(d.for_change), name(d.against));
    let (a, b) = (Who::Staff(d.for_change), Who::Staff(d.against));
    let text = match side {
        "change" => {
            let club = career.club_id;
            let cs = career.clubs.get_mut(&club).ok_or("no club")?;
            push(&mut cs.tactic.instructions, d.change);
            relations::adjust(career, a, Who::User, BACKED(), BACKED(), 0);
            relations::adjust(career, b, Who::User, 0, -OVERRULED(), 0);
            relations::adjust(career, a, b, 0, 0, 3);
            format!("You backed {an}: the tactic moves towards {}. {bn} was overruled.", label(d.change).to_lowercase())
        }
        "keep" => {
            relations::adjust(career, b, Who::User, BACKED(), BACKED(), 0);
            relations::adjust(career, a, Who::User, 0, -OVERRULED(), 0);
            relations::adjust(career, a, b, 0, 0, 3);
            format!("You backed {bn}: the tactic stays as it is. {an} was overruled.")
        }
        "neither" => {
            relations::adjust(career, a, Who::User, 0, -1, 0);
            relations::adjust(career, b, Who::User, 0, -1, 0);
            "You heard them both out and kept your own counsel.".to_string()
        }
        _ => return Err("Choose a side.".into()),
    };
    let dd = &mut career.extra.tactics_plus.debate;
    dd.open = None;
    dd.history.push(Settled { date: career.date, text: text.clone() });
    let n = dd.history.len();
    if n > 12 {
        dd.history.drain(..n - 12);
    }
    Ok(text)
}

/// The team's style this season, for the debate page.
pub fn season_style(career: &Career) -> Option<(PlayingStyle, f32)> {
    StyleState::dominant(&career.extra.tactics_plus.style.tally)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pushes_move_the_style() {
        let mut i = Instructions::balanced();
        for _ in 0..3 {
            push(&mut i, PlayingStyle::Pressing);
        }
        assert_eq!(classify(&i), PlayingStyle::Pressing);
        let mut d = Instructions::balanced();
        for _ in 0..3 {
            push(&mut d, PlayingStyle::Direct);
        }
        assert_eq!(classify(&d), PlayingStyle::Direct);
    }
}
