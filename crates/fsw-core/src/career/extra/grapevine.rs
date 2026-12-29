//! Around the club: what the player has heard about people's own time, who
//! is waiting for a word (and who has started pressing or turned up at the
//! door), what people remember about the player, and how many people may ask
//! for a word in one day. The rules live in `talk::life`, `talk::memory` and
//! `talk::initiative`; this is only their page.

use serde_json::Value;

use crate::career::pages::{self, act, cell, fact, facts, note, row, select, tab, table, Cell, Page};
use crate::career::Career;
use crate::model::World;
use crate::talk::initiative;
use crate::talk::life::Heard;
use crate::talk::memory;
use crate::talk::{day_text, name, Who};

fn who_cell(world: &World, career: &Career, who: Who) -> Cell {
    pages::wcell(world, career, who)
}

/// Waiting requests, for the menu badge.
pub fn badge(career: &Career) -> usize {
    career.talk.comms.requests.iter().filter(|r| r.answered.is_none()).count()
}

pub fn page(world: &World, career: &Career, _args: &Value) -> Page {
    let life = &career.talk.life;
    let today = career.date;

    // What you've heard.
    let heard: Vec<pages::Row> = life
        .log
        .iter()
        .rev()
        .filter_map(|a| a.heard.map(|h| (a, h)))
        .take(60)
        .map(|(a, h)| {
            let tone = match h {
                Heard::Press if a.note.contains("papers") || a.note.contains("unhappiness") => "bad",
                _ => "",
            };
            let with: Vec<String> = a.with.iter().map(|w| name(world, career, *w)).collect();
            row(vec![
                cell(day_text(a.d)),
                who_cell(world, career, a.who),
                cell(a.a.label()),
                cell(&a.note).tip(if with.is_empty() { String::new() } else { format!("With {}", with.join(", ")) }),
                cell(h.label()),
            ])
            .tone(tone)
        })
        .collect();
    let hidden = life.log.iter().filter(|a| a.heard.is_none() && a.d.days_until(today) <= 14).count();
    let heard_tab = tab(
        "heard",
        "What you've heard",
        vec![
            note(
                "People at the club have lives of their own. In the evenings they rest, see family, stay late for extra work, go out, \
                 meet their agents or talk to the press. You are not told as it happens: the staff report what they notice on Mondays, \
                 the papers print some of it, and word gets round about the rest.",
            ),
            table("Heard lately", &["Date", "Who", "What", "Details", "How you know"], heard, "Nothing has reached you yet."),
            note(if hidden == 0 {
                "As far as anyone can tell, you know about everything that went on in the last fortnight.".to_string()
            } else {
                format!("There is more going on than reaches you: about {hidden} things in the last fortnight that nobody mentioned.")
            }),
        ],
    );

    // Where everyone is right now.
    let now = crate::career::agenda::minute(career);
    let mut all = crate::talk::whereabouts::everyone(world, career, now);
    all.sort_by_key(|(w, x)| (x.at.map(|p| p as u8).unwrap_or(99), name(world, career, *w)));
    let where_rows: Vec<pages::Row> = all
        .iter()
        .map(|(w, x)| {
            let role = match w {
                Who::Player(id) => {
                    world.player(*id).map(|p| if p.squad == crate::model::SquadRole::Senior { "Player" } else { "Youth player" }).unwrap_or("Player")
                }
                Who::Staff(id) => world.staff.iter().find(|s| s.id == *id).map(|s| s.role.title()).unwrap_or("Staff"),
                Who::Owner(_) => "Owner",
                Who::Journalist(_) => "Reporter",
                Who::Agent(_) => "Agent",
                _ => "",
            };
            row(vec![
                who_cell(world, career, *w),
                cell(role),
                cell(x.at.map(|p| p.title()).unwrap_or("Away from the club")),
                cell(&x.doing),
                cell(x.until.map(|m| format!("{:02}:{:02}", m / 60, m % 60)).unwrap_or_default()),
            ])
        })
        .collect();
    let where_tab = tab(
        "where",
        "Where everyone is",
        vec![
            note(format!(
                "It is {:02}:{:02}. Players train in the morning and most go home in the afternoon; some stay for the gym, extra work or \
                 treatment, and in the evening they follow their own plans. Staff keep office hours unless they stay late. You can only \
                 drop in on people who are where you are going.",
                now / 60,
                now % 60
            )),
            table("Right now", &["Who", "Role", "Where", "Doing", "Until"], where_rows, "Nobody is around: it is a match day or the club is quiet."),
        ],
    );

    // Who wants a word.
    let waiting: Vec<pages::Row> = career
        .talk
        .comms
        .requests
        .iter()
        .rev()
        .filter(|r| r.answered.is_none())
        .map(|r| {
            let how = if r.walk_in {
                "At your office door"
            } else if r.pressed > 0 {
                "Asking again"
            } else if r.urgent {
                "Urgent"
            } else {
                r.method.label()
            };
            let tone = if r.walk_in || r.pressed > 0 { "bad" } else { "" };
            row(vec![
                cell(day_text(r.date)),
                who_cell(world, career, r.from),
                cell(r.subject.label()),
                cell(r.reason.trim_start_matches("Came to your office: ")),
                cell(how).tone(tone),
                cell(day_text(r.expires)),
            ])
            .act(
                act("Talk now", "talk")
                    .arg("who", serde_json::to_value(r.from).unwrap_or_default())
                    .primary()
                    .tip("Open a conversation with them straight away."),
            )
            .act(act("Not now", "decline").arg("id", r.id).tip("Turning someone down costs a little trust, and they remember it."))
            .tone(tone)
        })
        .collect();
    let queued: Vec<pages::Row> = life
        .queue
        .iter()
        .map(|q| row(vec![who_cell(world, career, q.from), cell(q.subject.label()), cell(q.since.map(day_text).unwrap_or_default())]))
        .collect();
    let waiting_tab = tab(
        "waiting",
        "Wanting a word",
        vec![
            note(
                "People come to you when something matters to them: playing time, a broken promise, a contract running down, an agent's \
                 news, family news or good news they want to share. Talk to them from Contacts, the Talk button where they are, or the \
                 telephone. Ignore a request and they ask again, more urgently; the second time they come to your office door, and a \
                 third time they give up and it costs you.",
            ),
            table("Waiting for you", &["Asked", "Who", "About", "What they said", "How", "Until"], waiting, "Nobody is waiting to talk to you."),
            table("Holding back until tomorrow", &["Who", "About", "Since"], queued, "Nobody is holding back."),
        ],
    )
    .badge(badge(career));

    // What they remember about you.
    let mut people: Vec<(i32, Who)> = memory_people(world, career);
    people.sort_by_key(|(f, w)| (*f, w.key()));
    people.truncate(60);
    let mem_rows: Vec<pages::Row> = people
        .iter()
        .map(|(f, who)| {
            let best = memory::top(career, *who, &[Who::User], 3).into_iter().filter(|m| m.involves(Who::User)).collect::<Vec<_>>();
            let lines: Vec<String> = best.iter().map(|m| m.line()).collect();
            let word = match *f {
                i32::MIN..=-25 => "Holds a grudge",
                -24..=-6 => "Wary",
                -5..=5 => "Neutral",
                6..=24 => "Warm",
                _ => "Very warm",
            };
            let tone = if *f <= -6 {
                "bad"
            } else if *f >= 6 {
                "good"
            } else {
                ""
            };
            row(vec![who_cell(world, career, *who), cell(word).tone(tone), cell(lines.join("; "))])
        })
        .collect();
    let remember_tab = tab(
        "memory",
        "What they remember",
        vec![
            note(
                "Everyone keeps a short memory of what matters to them. Small things fade within weeks; promises, rows, being dropped \
                 and being backed stay. At the end of a season older memories fold into one line. When you talk to someone, they \
                 bring up what they remember.",
            ),
            table("About you", &["Who", "Feeling", "What they remember"], mem_rows, "Nobody has strong memories of you yet."),
        ],
    );

    // Settings.
    let cap = initiative::cap(career);
    let ordinary_today = initiative::ordinary_asked_today(career);
    let urgent_today = initiative::asked_today(career).saturating_sub(ordinary_today);
    let asked_today_text = if urgent_today > 0 {
        format!("{ordinary_today} (+{urgent_today} urgent)")
    } else {
        ordinary_today.to_string()
    };
    let options: Vec<(String, String)> = (1..=6).map(|n| (n.to_string(), format!("{n} a day"))).collect();
    let settings_tab = tab(
        "settings",
        "Settings",
        vec![
            facts(
                "Free time",
                vec![
                    fact("People's own time", if life.off { "Off" } else { "On" }),
                    fact("New requests a day", format!("{cap}")).tip("Urgent ones always come through. The rest wait for a quieter day."),
                    fact("Asked today", asked_today_text),
                ],
            ),
            pages::actions(
                "Change",
                vec![
                    act("Set the daily limit", "cap").input(select("cap", "Most new requests a day", options, &cap.to_string())),
                    if life.off {
                        act("Turn free time on", "toggle").primary()
                    } else {
                        act("Turn free time off", "toggle").confirm("Nobody at the club will do anything in their own time. Turn it off?")
                    },
                ],
            ),
        ],
    );

    Page {
        key: "grapevine".into(),
        title: "Around the club".into(),
        intro: "What your people get up to in their own time, where everyone is right now, who wants a word, and what they remember about you.".into(),
        tabs: vec![heard_tab, where_tab, waiting_tab, remember_tab, settings_tab],
    }
}

/// People at the club with memories that involve the player, and how they feel.
fn memory_people(world: &World, career: &Career) -> Vec<(i32, Who)> {
    career
        .talk
        .memory
        .people()
        .into_iter()
        .filter(|w| memory::full(world, career, *w) || matches!(w, Who::Agent(_)))
        .filter(|w| career.talk.memory.of(*w).iter().any(|m| m.involves(Who::User)))
        .map(|w| (memory::feeling_toward(career, w, Who::User), w))
        .collect()
}

pub fn run(world: &mut World, career: &mut Career, command: &str, args: &Value) -> Result<String, String> {
    match command {
        "decline" => {
            let id = pages::arg_i64(args, "id")? as u32;
            crate::talk::comms::decline_request(career, id)?;
            Ok("You told them not now. They will remember it.".into())
        }
        "cap" => {
            let n = pages::arg_i64(args, "cap")?.clamp(1, 6) as u8;
            career.talk.life.cap = n;
            Ok(format!("At most {n} new requests a day now; urgent ones still come through."))
        }
        "toggle" => {
            career.talk.life.off = !career.talk.life.off;
            if career.talk.life.off {
                career.talk.life.plans.clear();
                Ok("Free time is off.".into())
            } else {
                crate::talk::life::ensure_plans(world, career);
                Ok("Free time is on again.".into())
            }
        }
        _ => Err("Unknown command.".into()),
    }
}
