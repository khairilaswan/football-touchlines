//! Game speed and archive: how much the world is simulated in detail,
//! fast-forward on holidays, the cores in use, how the last save went, and
//! the archive of old posts, messages and chats (see `career::speed` and
//! `career::archive`).
use serde_json::Value;

use crate::career::pages::{act, actions, cell, fact, facts, note, row, select, tab, table, Block, Page};
use crate::career::speed::{self, Detail};
use crate::career::{archive, Career};
use crate::model::World;

fn speed_tab(world: &World, career: &Career) -> Vec<Block> {
    let v = speed::view(career);
    let followed = if v.followed == 0 { "Every league".to_string() } else { format!("{} of {}", v.followed, world.competitions.len()) };
    let save = crate::db::last_report();
    vec![
        note("Your own match is always played on the full 2D engine. Every other match uses the instant model: in the leagues you follow, after the full build-up (both managers' plans, the days of preparation, the players' states); in the rest of the world, straight from the team sheets. Choose Full to give every league the full build-up (slower)."),
        facts(
            "Now",
            vec![
                fact("Detail far away", if v.detail == Detail::Full { "Full" } else { "Balanced" }),
                fact("Leagues followed in full", followed),
                fact("Fast-forward on holidays", if v.fast_forward { "On" } else { "Off" }),
                fact("Cores in use", v.threads.to_string()),
                fact(
                    "Last save",
                    if save.written + save.kept == 0 {
                        "Not saved yet this session".to_string()
                    } else if save.full {
                        "Written whole".to_string()
                    } else {
                        format!("{} of {} parts changed", save.written, save.written + save.kept)
                    },
                ),
            ],
        ),
        note("Fast-forward: while you are on holiday, Kickfeed rests (no posts, reactions or pictures) and people wait until you are back to ask for a word."),
        actions(
            "",
            vec![act("Save these settings", "settings")
                .input(select(
                    "detail",
                    "Detail far away",
                    vec![("balanced".into(), "Balanced (faster)".into()), ("full".into(), "Full (every league in full)".into())],
                    if v.detail == Detail::Full { "full" } else { "balanced" },
                ))
                .input(select("fast", "Fast-forward on holidays", vec![("on".into(), "On".into()), ("off".into(), "Off".into())], if v.fast_forward { "on" } else { "off" }))
                .primary()],
        ),
    ]
}

fn archive_tab(world: &World, career: &Career, args: &Value) -> Vec<Block> {
    let seasons = archive::list(career);
    if seasons.is_empty() {
        return vec![note("Nothing is archived yet. When a season ends, read messages and finished conversations from before last season move here, with the Kickfeed posts the feed no longer shows. They are packed small and only opened when you look.")];
    }
    let label = |y: i32| format!("{y}/{:02}", (y + 1) % 100);
    let pick = args.get("season").and_then(|v| v.as_str()).and_then(|s| s.parse::<i32>().ok()).unwrap_or(seasons[0].0);
    let mut out = vec![
        table(
            "Seasons",
            &["Season", "Posts", "Messages", "Conversations"],
            seasons
                .iter()
                .map(|(y, c)| row(vec![cell(label(*y)), cell(c.posts.to_string()), cell(c.messages.to_string()), cell(c.chats.to_string())]))
                .collect(),
            "",
        ),
        actions(
            "",
            vec![act("Open", "show")
                .input(select("season", "Season", seasons.iter().map(|(y, _)| (y.to_string(), label(*y))).collect(), &pick.to_string()))
                .primary()],
        ),
    ];
    // The only place a pack is opened.
    let s = archive::open(career, pick);
    let name = |a: &crate::career::kickfeed::Author| crate::career::kickfeed::name(world, career, *a);
    out.push(table(
        &format!("Messages, {}", label(pick)),
        &["Date", "From", "Subject"],
        s.messages.iter().rev().take(200).map(|m| row(vec![cell(m.date.to_string()), cell(m.from.clone()), cell(m.subject.clone())])).collect(),
        "No messages.",
    ));
    out.push(table(
        &format!("Conversations, {}", label(pick)),
        &["Date", "With", "Lines"],
        s.chats.iter().rev().take(200).map(|c| row(vec![cell(c.date.to_string()), cell(c.with_name.clone()), cell(c.turns.len().to_string())])).collect(),
        "No conversations.",
    ));
    out.push(table(
        &format!("Kickfeed posts, {}", label(pick)),
        &["Date", "By", "Post"],
        s.posts.iter().rev().take(200).map(|p| row(vec![cell(p.d.to_string()), cell(name(&p.by)), cell(p.text.clone())])).collect(),
        "No posts.",
    ));
    out
}

pub fn page(world: &World, career: &Career, args: &Value) -> Page {
    Page {
        title: "Game speed and archive".into(),
        intro: "How much of the world is simulated in detail, fast-forward on holidays, and old posts, messages and chats packed away by season.".into(),
        tabs: vec![tab("speed", "Speed", speed_tab(world, career)), tab("archive", "Archive", archive_tab(world, career, args))],
        ..Default::default()
    }
}

pub fn run(_world: &mut World, career: &mut Career, command: &str, args: &Value) -> Result<String, String> {
    match command {
        "settings" => {
            let detail = match args.get("detail").and_then(|v| v.as_str()) {
                Some("full") => Detail::Full,
                _ => Detail::Balanced,
            };
            let fast = args.get("fast").and_then(|v| v.as_str()) != Some("off");
            speed::set(career, detail, fast);
            Ok("Speed settings saved.".into())
        }
        _ => Err(format!("Unknown action {command}.")),
    }
}
