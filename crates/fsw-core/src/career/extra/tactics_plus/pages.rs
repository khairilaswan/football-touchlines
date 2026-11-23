//! The "Playing style" and "Roles and legends" pages.

use serde_json::Value;

use crate::career::pages::{act, actions, card, cards, ccell, cell, fact, facts, meter, note, pcell, row, select, tab, table, toned, Block, Page};
use crate::career::Career;
use crate::model::World;
use crate::tactics::Role;

use super::rolestats::{self, metric_of, Metric};
use super::style::{self, label, StyleState};

fn tone(v: i8) -> &'static str {
    match v {
        1.. => "good",
        0 => "",
        _ => "bad",
    }
}

fn verdict_word(v: i8) -> &'static str {
    match v {
        2 => "Delighted",
        1 => "Pleased",
        0 => "No strong view",
        -1 => "Unhappy",
        _ => "Angry",
    }
}

pub fn style_page(world: &World, career: &Career, _args: &Value) -> Page {
    let tp = &career.extra.tactics_plus;
    let st = &tp.style;
    let now = career.clubs.get(&career.club_id).map(|c| style::classify(&c.tactic.instructions)).unwrap_or(crate::model::PlayingStyle::Balanced);
    let season = StyleState::dominant(&st.tally);

    // Identity.
    let mut id = vec![facts(
        "Your style",
        vec![
            fact("The tactic plays", label(now)).tip("Read from the team instructions: pressing, line and engagement for a pressing side; low directness and tempo for possession; high directness and tempo for direct football; a deep line and counters for counter-attacking."),
            fact("Played this season", season.map(|(s, share)| format!("{} ({:.0}% of matches)", label(s), share * 100.0)).unwrap_or_else(|| "No competitive matches yet".into())),
            fact("The board wants", list(&style::board_wants(career), "No particular style (set by the owner's philosophy)")),
            fact("The fans want", list(&style::fans_want(world, career), "Anything that wins")),
        ],
    )];
    let total: u16 = st.tally.iter().sum();
    if total > 0 {
        id.push(crate::career::pages::bars(
            "Matches by style this season",
            style::STYLES.iter().enumerate().map(|(k, s)| crate::career::pages::bar(label(*s), f64::from(st.tally[k]), format!("{}", st.tally[k]))).collect(),
        ));
    }
    id.push(note("The board and the fans judge the style once a month, after at least three competitive matches. Playing what they want lifts the board's confidence and the fans' mood; walking away from a famous style upsets both."));

    // Verdicts.
    let mut ver = Vec::new();
    if let Some(v) = st.verdicts.last() {
        ver.push(cards(
            &format!("Latest verdict ({})", v.date),
            vec![
                card("Board", verdict_word(v.board), v.board_text.clone()).tone(tone(v.board)),
                card("Fans", verdict_word(v.fans), v.fans_text.clone()).tone(tone(v.fans)),
            ],
        ));
    }
    ver.push(table(
        "Monthly verdicts",
        &["Month", "Style", "Board", "Fans"],
        st.verdicts
            .iter()
            .rev()
            .map(|v| {
                row(vec![
                    cell(v.date.to_string()),
                    cell(label(v.style)),
                    cell(verdict_word(v.board)).tone(tone(v.board)).tip(&v.board_text),
                    cell(verdict_word(v.fans)).tone(tone(v.fans)).tip(&v.fans_text),
                ])
            })
            .collect(),
        "No verdicts yet: they come on the first of each month.",
    ));

    // Reputation.
    let mut rep = vec![meter("Fame of your style", st.fame, format!("{:.0} / 100", st.fame))];
    match &st.famous {
        Some(f) => rep.push(toned(format!("Your style has a name: {} ({}), famous since {}. The fans expect it and the sharpest managers prepare for it.", f.name, label(f.style).to_lowercase(), f.since), "good")),
        None => rep.push(note(format!(
            "A style becomes famous at {:.0}: play one style through whole seasons, and win, and the world gives it a name. Changing style keeps only half of the fame.",
            style::FAMOUS_FROM()
        ))),
    }
    rep.push(table(
        "Seasons",
        &["Season", "Style", "Share", "Points rate", "Fame"],
        st.seasons
            .iter()
            .rev()
            .map(|s| {
                row(vec![
                    cell(crate::career::statlab::season_label(s.year)),
                    cell(label(s.style)),
                    cell(format!("{:.0}%", s.share * 100.0)),
                    cell(format!("{:.0}%", s.points_rate * 100.0)),
                    cell(format!("{:.0}", s.fame)),
                ])
            })
            .collect(),
        "The first season is still under way.",
    ));

    // Staff debates.
    let mut deb = Vec::new();
    match &tp.debate.open {
        Some(d) => {
            let name = |id| world.staff.iter().find(|s| s.id == id).map(|s| s.person.full_name()).unwrap_or_default();
            let (an, bn) = (name(d.for_change), name(d.against));
            deb.push(Block::Question {
                title: format!("The staff disagree ({})", d.date),
                text: format!("{an}: \"{}\"\n\n{bn}: \"{}\"", d.for_text, d.against_text),
                options: vec![
                    act(&format!("Back {an}: move towards {}", label(d.change).to_lowercase()), "debate")
                        .arg("side", "change")
                        .tip("Changes the team instructions a step towards this style. Familiarity in the changed parts drops for a while."),
                    act(&format!("Back {bn}: keep it as it is"), "debate").arg("side", "keep"),
                    act("Hear them both, decide yourself", "debate").arg("side", "neither").tip("Neither coach feels backed."),
                ],
            });
        }
        None => deb.push(note(
            "No open debate. Coaches who prefer another style speak up in the weekly staff meeting now and then; you will get a message when they do.",
        )),
    }
    deb.push(table(
        "Settled",
        &["Date", "Outcome"],
        tp.debate.history.iter().rev().map(|s| row(vec![cell(s.date.to_string()), cell(&s.text)])).collect(),
        "Nothing settled yet.",
    ));
    deb.push(table(
        "What your staff prefer",
        &["Coach", "Job", "Prefers", "Tactical"],
        world
            .club_staff(career.club_id)
            .filter(|s| {
                matches!(
                    s.role,
                    crate::model::StaffRole::AssistantManager
                        | crate::model::StaffRole::Coach
                        | crate::model::StaffRole::Analyst
                        | crate::model::StaffRole::HeadPerformanceAnalyst
                        | crate::model::StaffRole::SetPieceCoach
                )
            })
            .map(|s| row(vec![cell(s.person.full_name()), cell(s.role.title()), cell(label(s.preferred_style)), cell(s.attributes.tactical.to_string())]))
            .collect(),
        "No coaches on the staff.",
    ));

    // Managers who know your plan.
    let wise = super::memory::wise_to_you(world, career);
    let mut mem = vec![note(format!(
        "Beat the same manager with the same plan (shape, pressing, passing and mentality) {} times running and he sets up against it next time, as well as his tactical knowledge allows. Change the plan and he has to learn it again.",
        super::memory::REMEMBER_AFTER()
    ))];
    mem.push(table(
        "Managers who have seen your plan",
        &["Club", "Plan they know", "Wins in a row", "Status"],
        wise.into_iter()
            .map(|(club, _, plan, n)| {
                let ready = n >= super::memory::REMEMBER_AFTER();
                row(vec![
                    ccell(world, club),
                    cell(plan),
                    cell(n.to_string()),
                    cell(if ready { "Will counter it" } else { "Watching" }).tone(if ready { "bad" } else { "" }),
                ])
            })
            .collect(),
        "Nobody has worked you out yet.",
    ));

    Page {
        key: "style".into(),
        title: "Playing style".into(),
        intro: "How your team plays, how the board and the fans judge it, how famous it is becoming, and who has worked it out.".into(),
        tabs: vec![
            tab("identity", "Identity", id),
            tab("verdicts", "Board and fans", ver),
            tab("reputation", "Reputation", rep),
            crate::career::pages::Tab { badge: u32::from(tp.debate.open.is_some()), ..tab("debates", "Staff debates", deb) },
            tab("memory", "Managers who know you", mem),
        ],
    }
}

fn list(v: &[crate::model::PlayingStyle], none: &str) -> String {
    if v.is_empty() {
        none.into()
    } else {
        v.iter().map(|s| label(*s)).collect::<Vec<_>>().join(", ")
    }
}

fn role_key(r: Role) -> String {
    serde_json::to_value(r).ok().and_then(|v| v.as_str().map(String::from)).unwrap_or_default()
}

fn role_of(s: &str) -> Option<Role> {
    serde_json::from_value(Value::String(s.into())).ok()
}

pub fn roles_page(world: &World, career: &Career, args: &Value) -> Page {
    let tp = &career.extra.tactics_plus;
    let comp = world.club(career.club_id).map(|c| c.competition_id).unwrap_or(0);
    let ranked = rolestats::ranked_roles(career, comp);
    let chosen = args.get("role").and_then(|v| v.as_str()).and_then(role_of).or_else(|| ranked.first().map(|r| r.0));

    // Role stats.
    let mut stats = vec![note(format!(
        "Every league player's matches by role, each role judged on its own number. Players need {} league matches in a role to be ranked. Your matches with the full engine are counted; the rest are estimated from the players' attributes and match ratings.",
        rolestats::MIN_APPS()
    ))];
    let options: Vec<(String, String)> = ranked.iter().map(|(r, n)| (role_key(*r), format!("{} ({n} players)", r.info().name))).collect();
    if !options.is_empty() {
        stats.push(actions("", vec![act("Pick a role", "show").input(select("role", "Role", options, &chosen.map(role_key).unwrap_or_default())).primary()]));
    }
    if let Some(role) = chosen {
        let m = metric_of(role);
        let rank = rolestats::ranking(career, comp, role);
        stats.push(table(
            &format!("{}: judged on {}", role.info().name, m.label().to_lowercase()),
            &["#", "Player", "Club", "Apps", m.short(), "Rating", "Counted"],
            rank.iter()
                .take(25)
                .enumerate()
                .map(|(k, r)| {
                    let mut x = row(vec![
                        cell((k + 1).to_string()),
                        pcell(world, r.player),
                        ccell(world, r.club),
                        cell(r.line.apps.to_string()),
                        cell(if m == Metric::Rating { format!("{:.2}", r.per90) } else { format!("{:.1}", r.per90) }),
                        cell(format!("{:.2}", r.line.rating())),
                        cell(format!("{} of {}", r.line.measured, r.line.apps))
                            .tip("Matches where the match engine counted the number; the rest are estimates."),
                    ]);
                    if r.club == career.club_id {
                        x = x.tone("good");
                    }
                    x
                })
                .collect(),
            "Nobody has played enough league matches in this role yet.",
        ));
    }

    // Best in the league.
    let mut best = Vec::new();
    let holders: Vec<_> = tp.stats.holders.iter().filter(|h| h.competition == comp).collect();
    best.push(cards(
        "Best in the league",
        holders
            .iter()
            .take(12)
            .map(|h| {
                card(
                    format!("Best {}", h.role.info().name.to_lowercase()),
                    h.name.clone(),
                    world.club(h.club).map(|c| c.short_name.clone()).unwrap_or_default(),
                )
                .player(h.player)
                .tone(if h.club == career.club_id { "good" } else { "" })
            })
            .collect(),
    ));
    if holders.is_empty() {
        best.push(note("The titles are given on the first of each month once players have enough matches in their roles."));
    }
    // Who leads each ranked role right now, before the next titles.
    best.push(table(
        "Leading now",
        &["Role", "Player", "Club", "Judged on", "Per 90"],
        ranked
            .iter()
            .take(16)
            .filter_map(|&(role, _)| {
                let top = rolestats::ranking(career, comp, role).into_iter().next()?;
                let m = metric_of(role);
                Some(row(vec![
                    cell(role.info().name),
                    pcell(world, top.player),
                    ccell(world, top.club),
                    cell(m.label()),
                    cell(if m == Metric::Rating { format!("{:.2}", top.per90) } else { format!("{:.1}", top.per90) }),
                ]))
            })
            .collect(),
        "Nobody has played enough league matches in a role yet.",
    ));
    best.push(note(format!("A title makes the news and Kickfeed and adds {:.0}% to the player's market value.", rolestats::VALUE_BUMP() * 100.0)));
    best.push(table(
        "Past seasons",
        &["Season", "Role", "Player", "Club"],
        tp.stats
            .past
            .iter()
            .rev()
            .take(40)
            .map(|h| row(vec![cell(crate::career::statlab::season_label(h.season)), cell(h.role.info().name), cell(&h.name), ccell(world, h.club)]))
            .collect(),
        "No past titles yet.",
    ));

    // Role coaches.
    let mut co = vec![note("Each coach specialises in teaching a few roles: players in those roles learn them faster every day. A coach starts with roles from his strongest speciality; you can change them.")];
    let all_roles: Vec<(String, String)> =
        Role::ALL.iter().filter(|r| r.in_possession() || r.out_of_possession()).map(|r| (role_key(*r), r.info().name.to_string())).collect();
    for (id, name, job, coaching, roles) in rolestats::coaches(world, career) {
        let mut acts = Vec::new();
        for slot in 0..rolestats::COACH_ROLES() {
            let cur = roles.get(slot).map(|r| role_key(*r)).unwrap_or_default();
            acts.push(act(&format!("Speciality {}", slot + 1), "coach_role").arg("coach", id).arg("slot", slot as i64).input(select(
                "role",
                "Role",
                all_roles.clone(),
                &cur,
            )));
        }
        co.push(facts(
            &name,
            vec![
                fact("Job", format!("{job:?}")),
                fact("Coaching", coaching.to_string()),
                fact("Teaches", roles.iter().map(|r| r.info().name).collect::<Vec<_>>().join(", ")),
            ],
        ));
        co.push(actions("", acts));
    }

    // Legends.
    let mut leg = vec![note("When a great player retires, the role he made his own lives on as a legend role named after him. Pick it for any slot on the tactics screen (Roles), or copy it into your library to change it.")];
    leg.push(table(
        "Legend roles",
        &["Role", "Built on", "What he did", "Named after"],
        tp.legends
            .iter()
            .rev()
            .map(|r| {
                row(vec![cell(&r.name), cell(r.base.info().name), cell(r.tweaks.describe().join(", ")), cell(r.legend.clone().unwrap_or_default())])
                    .act(act("Copy to my roles", "copy_legend").arg("id", r.id.clone()))
            })
            .collect(),
        "No legends have retired yet. The first ones come at the end of the season.",
    ));

    // Library.
    let mut lib = vec![note("Your own roles: build them on the tactics screen (Roles, then New role), share them with a code, and pick them for any slot whose position suits the role they are built on.")];
    lib.push(table(
        "Your roles",
        &["Role", "Built on", "Changes", "Note"],
        tp.roles
            .iter()
            .map(|r| {
                row(vec![cell(&r.name), cell(r.base.info().name), cell(r.tweaks.describe().join(", ")), cell(&r.note)]).act(
                    act("Delete", "delete_role")
                        .arg("id", r.id.clone())
                        .confirm(format!("Delete {}? Slots using it go back to the role it is built on.", r.name))
                        .danger(),
                )
            })
            .collect(),
        "No custom roles yet.",
    ));

    Page {
        key: "roles".into(),
        title: "Roles and legends".into(),
        intro: "Role statistics, the best player in each role in the league, coaches who teach roles, legend roles and your own roles.".into(),
        tabs: vec![
            tab("stats", "Role stats", stats),
            tab("best", "Best in the league", best),
            tab("coaches", "Role coaches", co),
            tab("legends", "Legend roles", leg),
            tab("library", "Your roles", lib),
        ],
    }
}

/// The clips the analysts cut from the career club's last match.
pub fn last_clips(career: &Career) -> Option<crate::career::statlab::detail::DClips> {
    let last = career.last_match.as_ref()?;
    career.statlab.matches.iter().rev().find(|m| m.fixture_id == last.fixture.id).and_then(|m| m.detail.as_ref()).and_then(|d| d.clips.clone())
}
