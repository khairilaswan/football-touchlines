//! The assistant and tactics: explains roles ("what does a regista do?"),
//! chemistry, partnerships and Plan B, and makes plain-words changes to the
//! tactic for a manager who asks ("make us more compact", "press higher").
//! The manager asked for the change, so it is still his decision; the
//! assistant only turns the words into settings.

use super::*;
use crate::tactics::{Lean, Role};

pub(super) const TACTICS_HELP: &[&str] = &[
    " player role",
    " tactical role",
    " roles in the tactic",
    " role chemistry",
    " chemistry",
    " partnership",
    " plan b",
    " plan c",
    " squad fit",
    " role fit",
    " role guide",
    " movement arrow",
    " role familiarity",
    " tactics screen",
    " tactics work",
];

pub(super) const TACTICS_TEXT: &str =
    "Tactics has its tabs across the top. Shape and roles shows both shapes on a board: gold arrows show where each role moves \
with the ball and red dashes where it goes without it; green lines join roles that work well together, red dashes roles that clash, and blue lines your \
partnerships. Click a spot to pick the player and his roles in and out of possession; each role says what you will see on the pitch and the attributes it \
needs, with ♥ on roles the player likes and ✕ on roles he dislikes. Under the spot you can link him with a teammate in a partnership: play off each other, \
overlap partners, one drops and one runs, swap flanks, or step up and cover. Under the board, Will they follow it? lists instructions some players ignore \
because of who they are, unless they trust you enough. Roles and fit has the squad fit check (who suits each spot, weak spots, chemistry) and a role guide \
to every role, from the regista and mezzala to the raumdeuter and libero, with your best players for each. Players learn a role by playing it, bright ones \
faster. Match plan has Plan B and Plan C: switch to a saved tactic when losing, drawing or winning from a minute you choose. You can also ask me in plain \
words, like \"make us more compact\" or \"press higher\", and I will change the tactic.";

/// The tactics pack: phase setups, painted zones, drawn runs, custom roles,
/// lean versions, share codes and the Workshop, head-to-head and counter
/// tactics, live orders and heat, clips, familiarity by part, playing style,
/// role stats and legends.
pub(super) const PACK_HELP: &[&str] = &[
    " build up",
    " build-up",
    " progression",
    " final third",
    " phase setup",
    " paint",
    " painted",
    " zones",
    " draw a run",
    " drawn run",
    " runs",
    " custom role",
    " my own role",
    " build a role",
    " left heavy",
    " right heavy",
    " left-heavy",
    " right-heavy",
    " share code",
    " workshop",
    " import a tactic",
    " head to head",
    " head-to-head",
    " counter tactic",
    " counter-tactic",
    " order to",
    " man mark",
    " man-mark",
    " shoot on sight",
    " live heat",
    " heat map",
    " heatmap",
    " clips",
    " key moments",
    " familiarity",
    " playing style",
    " our style",
    " famous",
    " style debate",
    " staff disagree",
    " role stats",
    " best regista",
    " best in the league",
    " legend",
    " role coach",
    " coaches specialis",
    " quick throw",
    " target man",
    " test bench",
    " remember",
];

pub(super) const PACK_TEXT: &str = "Tactics, In possession has Phase setups: separate settings for build-up, progression and the final third (tempo, width, risk and where the ball goes), on top of the main instructions. Out of possession has Painted zones: click squares on the pitch to mark where we press hard (red) or protect (blue). Click a player on Shape and roles to draw his run: pick a spot on the pitch and when he makes it. Under the same spot, Custom role lets you build your own role from a base role, name it and keep it; legends who retire become named role variants you can copy. Next to your saved tactics, Left-heavy and Right-heavy make a one-click version that overloads one flank. Share and Workshop gives a code for any tactic or role to copy and paste, and a local Workshop library of tactics and roles (nothing goes online). Tactics Lab, Head-to-head shows both shapes against each other, who wins each duel and a counter-tactic you can tick, apply or save. The header shows familiarity by part (shape, pressing, passing, set pieces); each is learned separately in training and matches. In a match, click Order next to a player for a one-player order such as man-mark, shoot on sight or stay back, and use Heat on the pitch to see where each side plays. After the match, Key moments plays back clips of the goals and big chances. The Playing style page shows the style the board and fans want, their verdicts, how famous your style is, staff debates about tactics, and which managers remember being beaten by the same plan. Roles and legends ranks players by role stats (a regista by progressive passes, a ball winner by tackles), the best in the league at each role, coaches who specialise in roles, and legends. The Developer Studio test bench can play your tactic against any team you pick.";

/// Help on tactics and roles, or a single role explained.
pub(super) fn help(world: &World, career: &Career, t: &str, screens: &[Screen]) -> Option<Reply> {
    let asking = has(t, &[" how", " what", " explain", " why", " tell me about", " does ", " who "]);
    if !asking || has(t, OPEN) {
        return None;
    }
    let button = |r: Reply| if can_open(screens, "tactics") { r.button("Open Tactics", Action::Open { screen: "tactics".into() }) } else { r };
    if let Some(role) = named_role(t) {
        return Some(button(Reply::new(Intent::Help, explain_role(world, career, role))));
    }
    if has(t, PACK_HELP)
        && has(
            t,
            &[
                " tactic",
                " role",
                " style",
                " match",
                " zone",
                " run",
                " code",
                " workshop",
                " clip",
                " heat",
                " order",
                " legend",
                " familiar",
                " phase",
                " build",
                " bench",
                " counter",
            ],
        )
    {
        let mut r = button(Reply::new(Intent::Help, PACK_TEXT));
        if has(t, &[" style", " famous", " debate", " disagree", " remember"]) && can_open(screens, "style") {
            r = r.button("Open Playing style", Action::Open { screen: "style".into() });
        }
        if has(t, &[" role stats", " best ", " legend", " role coach", " specialis"]) && can_open(screens, "roles") {
            r = r.button("Open Roles and legends", Action::Open { screen: "roles".into() });
        }
        return Some(r);
    }
    if has(t, TACTICS_HELP) {
        return Some(button(Reply::new(Intent::Help, TACTICS_TEXT)));
    }
    None
}

/// The role a message names, longest name first ("deep-lying playmaker"
/// before "playmaker").
fn named_role(t: &str) -> Option<Role> {
    let mut names: Vec<(String, Role)> = Role::ALL.iter().map(|&r| (format!(" {} ", r.info().name.to_lowercase().replace('-', " ")), r)).collect();
    for (alias, r) in
        [(" ponta de lanca ", Role::PontaDeLanca), (" number 10 ", Role::Creator), (" no 10 ", Role::Creator), (" target man ", Role::TargetForward)]
    {
        names.push((alias.to_string(), r));
    }
    names.sort_by_key(|(n, _)| std::cmp::Reverse(n.len()));
    let t = t.replace('-', " ");
    let role = names.into_iter().find(|(n, _)| t.contains(n.as_str()) || t.contains(&format!("{}s ", n.trim_end()))).map(|(_, r)| r)?;
    // Plain position names ("striker", "winger") only count as a role when
    // the message talks about roles; "who is our best striker" is a lookup.
    let plain = crate::model::Position::ALL.iter().any(|&p| crate::tactics::roles::default_role(p) == role);
    if plain && !t.contains(" role") {
        return None;
    }
    Some(role)
}

fn explain_role(world: &World, career: &Career, role: Role) -> String {
    let info = role.info();
    let key: Vec<String> = info.key.iter().take(3).map(|k| k.replace('_', " ").replace("gk ", "")).collect();
    let mut best: Vec<(u8, String)> = world
        .squad(career.club_id)
        .filter(|p| (p.position == crate::model::Position::GK) == role.fits(crate::model::Position::GK))
        .map(|p| (crate::tactics::roles::role_rating(p, role), p.person.full_name()))
        .collect();
    best.sort_by(|a, b| b.0.cmp(&a.0));
    let who = best.iter().take(2).map(|(f, n)| format!("{n} ({f})")).collect::<Vec<_>>().join(" and ");
    let at: Vec<String> = crate::model::Position::ALL.iter().filter(|&&p| role.fits(p)).map(|p| format!("{p:?}")).collect();
    format!(
        "The {} ({}): {} On the pitch: {} It needs {}. In your squad the best fits are {}. You set roles under Tactics, Shape and roles.",
        info.name,
        at.join(", "),
        info.description,
        info.movement,
        key.join(", "),
        if who.is_empty() { "nobody yet".to_string() } else { who }
    )
}

/// One plain-words change to the team instructions.
struct Tweak {
    words: &'static [&'static str],
    say: &'static str,
    apply: fn(&mut crate::tactics::Instructions),
}

fn step(v: u8, by: i16) -> u8 {
    (i16::from(v) + by).clamp(0, 100) as u8
}

fn lean_up(v: &mut Lean) {
    *v = (*v + 1).min(1);
}

fn lean_down(v: &mut Lean) {
    *v = (*v - 1).max(-1);
}

const TWEAKS: &[Tweak] = &[
    Tweak {
        words: &[" more compact", " tighter", " narrower without the ball", " stay compact", " be compact"],
        say: "The team stays narrower and tighter without the ball.",
        apply: |i| lean_up(&mut i.advanced.compactness),
    },
    Tweak {
        words: &[" less compact", " spread out without the ball", " defend wider"],
        say: "The team spreads out more without the ball.",
        apply: |i| lean_down(&mut i.advanced.compactness),
    },
    Tweak {
        words: &[" press higher", " press more", " press harder", " more pressing", " higher press"],
        say: "Pressing is up a step and the press starts higher.",
        apply: |i| {
            i.pressing = step(i.pressing, 15);
            i.engagement = step(i.engagement, 10);
        },
    },
    Tweak {
        words: &[" press less", " stop pressing", " less pressing", " ease off the press"],
        say: "Pressing is down a step.",
        apply: |i| i.pressing = step(i.pressing, -15),
    },
    Tweak {
        words: &[" higher line", " push up", " push the line up", " line higher"],
        say: "The defensive line is a step higher.",
        apply: |i| i.line_height = step(i.line_height, 15),
    },
    Tweak {
        words: &[" drop deeper", " deeper line", " sit deeper", " drop the line", " lower line"],
        say: "The defensive line drops a step.",
        apply: |i| i.line_height = step(i.line_height, -15),
    },
    Tweak {
        words: &[" more attacking", " go for it", " attack more", " be braver"],
        say: "Mentality is a step more attacking.",
        apply: |i| i.mentality = step(i.mentality, 12),
    },
    Tweak {
        words: &[" more defensive", " be careful", " shut up shop", " defend more"],
        say: "Mentality is a step more defensive.",
        apply: |i| i.mentality = step(i.mentality, -12),
    },
    Tweak {
        words: &[" play wider", " more width", " use the width", " stretch them"],
        say: "The team plays wider with the ball.",
        apply: |i| i.width = step(i.width, 15),
    },
    Tweak {
        words: &[" play narrower", " less width", " through the middle"],
        say: "The team plays narrower with the ball.",
        apply: |i| i.width = step(i.width, -15),
    },
    Tweak {
        words: &[" slow it down", " slower tempo", " lower tempo", " calm it down", " keep the ball"],
        say: "Tempo is down a step: more patient on the ball.",
        apply: |i| i.tempo = step(i.tempo, -15),
    },
    Tweak {
        words: &[" speed it up", " higher tempo", " quicker tempo", " faster tempo", " move it quicker"],
        say: "Tempo is up a step.",
        apply: |i| i.tempo = step(i.tempo, 15),
    },
    Tweak {
        words: &[" more direct", " go long", " longer passes", " play direct"],
        say: "Passing is more direct.",
        apply: |i| i.directness = step(i.directness, 15),
    },
    Tweak {
        words: &[" shorter passes", " pass it short", " less direct", " play out from the back"],
        say: "Passing is shorter and less direct.",
        apply: |i| {
            i.directness = step(i.directness, -15);
            i.build_up = crate::tactics::BuildUp::PlayThrough;
        },
    },
    Tweak {
        words: &[" counter attack", " counter-attack", " hit them on the break", " play on the break"],
        say: "The team breaks quickly when it wins the ball.",
        apply: |i| i.on_win = crate::tactics::OnWin::Counter,
    },
    Tweak {
        words: &[" counter press", " counter-press", " win it back straight away", " gegenpress"],
        say: "The team presses straight away when it loses the ball.",
        apply: |i| i.on_loss = crate::tactics::OnLoss::CounterPress,
    },
    Tweak { words: &[" waste time", " run down the clock", " time wasting"], say: "The team wastes time when it can.", apply: |i| i.time_wasting = true },
];

/// A change to the tactic asked in plain words, when the player manages the
/// club. None when the message is not a request for a tactical change.
pub(super) fn tweak(world: &World, career: &mut Career, t: &str, screens: &[Screen]) -> Option<Reply> {
    let request = has(
        t,
        &[
            " make us",
            " can we",
            " could we",
            " let's",
            " lets ",
            " we should",
            " we need to",
            " tell the team",
            " tell them to",
            " i want us to",
            " get us to",
            " have us",
        ],
    ) || t.starts_with(" press ")
        || t.starts_with(" play ")
        || t.starts_with(" drop ")
        || t.starts_with(" push ")
        || t.starts_with(" slow ")
        || t.starts_with(" speed ")
        || t.starts_with(" be ");
    if !request || has(t, &[" how ", " what ", " why "]) {
        return None;
    }
    let found: Vec<&Tweak> = TWEAKS.iter().filter(|w| has(t, w.words)).collect();
    if found.is_empty() {
        return None;
    }
    if !career.seat.manager {
        return None; // The usual "that is the manager's call" answer follows.
    }
    let club = career.club_id;
    let cs = career.clubs.get_mut(&club)?;
    let before = cs.tactic.instructions.clone();
    for w in &found {
        (w.apply)(&mut cs.tactic.instructions);
    }
    cs.tactic.instructions.advanced.clean();
    if cs.tactic.instructions == before {
        return Some(Reply::new(Intent::Help, "The tactic already goes as far as it can that way, so nothing changed."));
    }
    cs.tactic.style = None;
    let said: Vec<&str> = found.iter().map(|w| w.say).collect();
    let _ = world;
    let mut r = Reply::new(Intent::Help, format!("Done. {} You can fine-tune it under Tactics.", said.join(" ")));
    r.changed = true;
    if can_open(screens, "tactics") {
        r = r.button("Open Tactics", Action::Open { screen: "tactics".into() });
    }
    Some(r)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn finds_roles_by_name() {
        assert_eq!(named_role(&normal("what does a regista do?")), Some(Role::Regista));
        assert_eq!(named_role(&normal("explain the deep-lying playmaker")), Some(Role::DeepPlaymaker));
        assert_eq!(named_role(&normal("tell me about mezzalas")), Some(Role::Mezzala));
        assert_eq!(named_role(&normal("how do I win the league")), None);
    }

    #[test]
    fn knows_the_tactics_pack() {
        for q in [
            "how do I paint zones for pressing?",
            "what is the workshop for tactics?",
            "how do I give an order to one player in the match, like man-mark?",
            "how does our playing style get famous?",
            "who is the best regista in the league by role stats?",
            "how do I build a custom role?",
            "where are the clips of the match?",
        ] {
            let t = normal(q);
            assert!(has(&t, PACK_HELP), "{q}");
        }
    }
}
