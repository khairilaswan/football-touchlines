//! Game speed, Football Manager–style Match Detail Levels, and archive: how
//! much of the world is simulated in detail, which AI matches run on the full
//! 2D match engine, fast-forward on holidays, the cores in use, how the last
//! save went, and the archive of old posts, messages and chats (see
//! `career::speed` and `career::archive`).
use serde_json::Value;

use crate::career::pages::{act, actions, cell, compcell, fact, facts, ncell, note, row, select, tab, table, Block, Page};
use crate::career::speed::{self, Detail, EngineScope, MatchDetailPreset};
use crate::career::{archive, Career};
use crate::model::{Competition, CompetitionKind, Id, World};

fn load_meter(world: &World, career: &Career) -> (speed::LoadEstimate, Block) {
    let load = speed::estimate_load(world, career);
    let threads = crate::par::threads();
    let text = if load.season_matches == 0 && speed::intl_scope(career) == EngineScope::None {
        "Minimal — own matches only (instant AI results)".to_string()
    } else if load.weekend_matches == 0 {
        format!("{} — ~{} AI full-2D knockout/cup ties per season ({} cores)", load.label, load.season_matches, threads)
    } else {
        format!(
            "{} — ~{} AI full-2D matches on busy weekends (~{:.1}s on {} cores)",
            load.label, load.weekend_matches, load.weekend_secs, threads
        )
    };
    let block = Block::Meter {
        label: "Estimated matchday CPU load".into(),
        value: load.meter.clamp(0.0, 100.0),
        text,
        tone: load.tone.into(),
    };
    (load, block)
}

fn speed_tab(world: &World, career: &Career) -> Vec<Block> {
    let v = speed::view(career);
    let (load, meter_block) = load_meter(world, career);
    let followed = if v.followed == 0 { "Every league".to_string() } else { format!("{} of {}", v.followed, world.competitions.len()) };
    let save = crate::db::last_report();
    let preset_val = if v.custom_overrides > 0 {
        format!("{} (+{} custom)", v.match_detail.label(), v.custom_overrides)
    } else {
        v.match_detail.label().to_string()
    };
    let intl_label = speed::intl_scope(career).short_label();
    let mut preset_buttons = vec![
        {
            let b = act("Fast (own matches only)", "preset")
                .arg("preset", MatchDetailPreset::Fast.key())
                .tip("Only your own club and national-team matches run on the full 2D engine. Fastest turn transitions.");
            if v.match_detail == MatchDetailPreset::Fast && v.custom_overrides == 0 { b.primary() } else { b }
        },
        {
            let b = act("Your division + key ties (Recommended)", "preset")
                .arg("preset", MatchDetailPreset::DivisionAndKeyTies.key())
                .tip("Your current league division runs in full 2D, plus quarter-finals, semi-finals, play-offs and finals of domestic cups, continental cups and major international tournaments.");
            if v.match_detail == MatchDetailPreset::DivisionAndKeyTies && v.custom_overrides == 0 { b.primary() } else { b }
        },
        {
            let b = act("Home nation + major knockouts", "preset")
                .arg("preset", MatchDetailPreset::NationAndMajors.key())
                .tip("Every active tier in your club's nation runs in full 2D, plus domestic cup late knockouts and all main knockout rounds of continental and international tournaments.");
            if v.match_detail == MatchDetailPreset::NationAndMajors && v.custom_overrides == 0 { b.primary() } else { b }
        },
    ];
    if v.custom_overrides > 0 {
        preset_buttons.push(
            act("Reset custom overrides", "reset_overrides")
                .tip("Clear all per-competition Detail Level overrides and return strictly to the active preset."),
        );
    }
    vec![
        note("Your own matches always run on the full 2D engine. Active leagues control career-world depth (squads, transfers, PDS and pre-match build-up), while Match Detail Level independently controls which other teams' matches run on the full 2D physics engine instead of quick sim. Open the Detail Level tab to configure individual competitions."),
        meter_block,
        facts(
            "Now",
            vec![
                fact("Match Detail preset", preset_val).tone(if load.full_comps > 0 { "good" } else { "" }),
                fact("Full-2D club competitions", load.full_comps.to_string()),
                fact("International tournaments", intl_label),
                fact("Est. AI full-2D matches / season", load.season_matches.to_string()),
                fact("Detail far away", if v.detail == Detail::Full { "Full" } else { "Balanced" }),
                fact("Leagues followed in full", followed),
                fact("Fast-forward on holidays", if v.fast_forward { "On" } else { "Off" }),
                fact("Quick-sim AI on holidays", if v.holiday_quick { "On" } else { "Off" }),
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
        actions("Match Detail Level presets", preset_buttons),
        note("Fast-forward rests Kickfeed, pictures and requests for a word during holidays. Turning on 'Quick-sim AI on holidays' also drops AI full-2D fixtures to quick sim while skipping days."),
        actions(
            "General speed settings",
            vec![act("Save speed settings", "settings")
                .input(select(
                    "detail",
                    "Detail far away",
                    vec![("balanced".into(), "Balanced (faster)".into()), ("full".into(), "Full (every league gets full build-up)".into())],
                    if v.detail == Detail::Full { "full" } else { "balanced" },
                ))
                .input(select(
                    "fast",
                    "Fast-forward on holidays",
                    vec![("on".into(), "On".into()), ("off".into(), "Off".into())],
                    if v.fast_forward { "on" } else { "off" },
                ))
                .input(select(
                    "holiday_quick",
                    "Quick-sim AI full-2D matches on holidays",
                    vec![("off".into(), "Off (keep Match Detail during holidays)".into()), ("on".into(), "On (use quick sim while holidaying)".into())],
                    if v.holiday_quick { "on" } else { "off" },
                ))
                .primary()],
        ),
    ]
}

fn scope_options_for_comp(comp: &Competition, inherited: EngineScope) -> Vec<(String, String)> {
    let inherit_label = format!("Inherit preset ({})", inherited.short_label());
    if comp.kind == CompetitionKind::League {
        vec![
            ("inherit".into(), inherit_label),
            (EngineScope::None.key().into(), "Quick sim only".into()),
            (EngineScope::Finals.key().into(), "Play-off finals only (Full 2D)".into()),
            (EngineScope::LateKnockouts.key().into(), "Play-offs only (Full 2D)".into()),
            (EngineScope::All.key().into(), "Every match (Full 2D)".into()),
        ]
    } else {
        vec![
            ("inherit".into(), inherit_label),
            (EngineScope::None.key().into(), "Quick sim only".into()),
            (EngineScope::Finals.key().into(), "Finals only (Full 2D)".into()),
            (EngineScope::LateKnockouts.key().into(), "Quarter-finals, semi-finals & finals (Full 2D)".into()),
            (EngineScope::Knockouts.key().into(), "All main knockout rounds (Full 2D)".into()),
            (EngineScope::All.key().into(), "Every match (Full 2D)".into()),
        ]
    }
}

fn detail_tab(world: &World, career: &Career, args: &Value) -> Vec<Block> {
    let (_, meter_block) = load_meter(world, career);
    let show_all = args.get("all_comps").and_then(|v| v.as_str()) == Some("1");
    let user_comp = speed::user_league(world, career);
    let user_nat = speed::user_nation(world, career).map(str::to_string);

    let active_nations: std::collections::BTreeSet<String> = if career.active_leagues.is_empty() {
        world.competitions.iter().filter(|c| c.kind == CompetitionKind::League).map(|c| c.nation.clone()).collect()
    } else {
        world
            .competitions
            .iter()
            .filter(|c| career.active_leagues.contains(&c.id))
            .map(|c| c.nation.clone())
            .collect()
    };

    let mut comps: Vec<&Competition> = world
        .competitions
        .iter()
        .filter(|c| c.kind != CompetitionKind::International)
        .collect();

    let is_featured = |c: &Competition| -> bool {
        Some(c.id) == user_comp
            || c.is_continental()
            || career.speed.comp_detail.contains_key(&c.id)
            || (c.kind == CompetitionKind::League && (career.active_leagues.is_empty() || career.active_leagues.contains(&c.id)))
            || (c.kind == CompetitionKind::Cup && active_nations.contains(&c.nation))
    };

    let hidden_count = comps.iter().filter(|c| !is_featured(c)).count();
    if !show_all {
        comps.retain(|c| is_featured(c));
    }

    comps.sort_by_key(|c| {
        let rank: u8 = if Some(c.id) == user_comp {
            0
        } else if c.is_continental() {
            1
        } else if user_nat.as_deref().is_some_and(|n| c.nation == n) && c.kind == CompetitionKind::League {
            2
        } else if user_nat.as_deref().is_some_and(|n| c.nation == n) && c.kind == CompetitionKind::Cup {
            3
        } else if career.speed.comp_detail.contains_key(&c.id) {
            4
        } else if c.kind == CompetitionKind::League && (career.active_leagues.is_empty() || career.active_leagues.contains(&c.id)) {
            5
        } else if c.kind == CompetitionKind::Cup {
            6
        } else {
            7
        };
        (rank, c.nation.clone(), c.level, c.tier.unwrap_or(99), c.name.clone(), c.id)
    });

    let mut club_rows = Vec::with_capacity(comps.len());
    for c in comps {
        let preset_scope = speed::preset_comp_scope(world, career, c.id);
        let override_scope = career.speed.comp_detail.get(&c.id).copied();
        let effective = override_scope.unwrap_or(preset_scope);
        let est = speed::estimated_comp_matches(c, effective);
        let scope_text = if override_scope.is_some() {
            format!("{} (Custom)", effective.label())
        } else {
            effective.label().to_string()
        };
        let kind_label = if Some(c.id) == user_comp {
            "Your division".to_string()
        } else if c.is_continental() {
            "Continental".to_string()
        } else if c.kind == CompetitionKind::Cup {
            "Domestic cup".to_string()
        } else {
            match c.tier {
                Some(t) => format!("Tier {t} league"),
                None => "League".to_string(),
            }
        };
        let nation_cell = if c.is_continental() || c.nation.is_empty() {
            cell("Continental")
        } else {
            ncell(world, &c.nation)
        };
        let current_val = override_scope.map(|s| s.key()).unwrap_or("inherit");
        let opts = scope_options_for_comp(c, preset_scope);
        let r = row(vec![
            compcell(world, c.id),
            nation_cell,
            cell(kind_label),
            cell(scope_text).tone(if effective != EngineScope::None { "good" } else { "" }),
            cell(if est == 0 { "—".into() } else { format!("~{est}") }),
        ])
        .act(
            act("Set detail", "comp_detail")
                .arg("comp", c.id)
                .input(select("scope", &format!("Match Detail for {}", c.name), opts, current_val)),
        );
        club_rows.push(r);
    }

    let intl_preset = speed::preset_intl_scope(career.speed.match_detail);
    let intl_override = career.speed.intl_detail;
    let intl_eff = intl_override.unwrap_or(intl_preset);
    let intl_text = if intl_override.is_some() {
        format!("{} (Custom)", intl_eff.label())
    } else {
        intl_eff.label().to_string()
    };
    let intl_opts = vec![
        ("inherit".into(), format!("Inherit preset ({})", intl_preset.short_label())),
        (EngineScope::None.key().into(), "Quick sim only".into()),
        (EngineScope::Finals.key().into(), "Finals only (Full 2D)".into()),
        (EngineScope::LateKnockouts.key().into(), "Quarter-finals, semi-finals & finals (Full 2D)".into()),
        (EngineScope::Knockouts.key().into(), "All knockout rounds (Full 2D)".into()),
        (EngineScope::All.key().into(), "All tournament matches (Full 2D)".into()),
    ];
    let intl_rows = vec![row(vec![
        cell("Major international tournaments"),
        cell("World"),
        cell("Globe Cup, Euro Crown, Continental Crowns, Nations Series"),
        cell(intl_text).tone(if intl_eff != EngineScope::None { "good" } else { "" }),
    ])
    .act(
        act("Set detail", "intl_detail").input(select(
            "scope",
            "Match Detail for international tournaments",
            intl_opts,
            intl_override.map(|s| s.key()).unwrap_or("inherit"),
        )),
    )];

    let mut blocks = vec![
        note("Choose which AI-vs-AI competitions run on the full 2D physics engine (headless, without replay storage). Matches simulated on the full engine produce real tactical battles and exact player telemetry in Competition Analysis and Role Stats."),
        meter_block,
        table(
            "Club competitions",
            &["Competition", "Nation", "Kind", "Match Detail", "Est. Full / Season"],
            club_rows,
            "No competitions available.",
        ),
    ];
    if hidden_count > 0 || show_all {
        let toggle = if show_all {
            act("Show active & major competitions only", "show").arg("all_comps", "0")
        } else {
            act(&format!("Show all world competitions (+{hidden_count} background)"), "show").arg("all_comps", "1")
        };
        blocks.push(actions("", vec![toggle]));
    }
    blocks.push(table(
        "International tournaments",
        &["Scope", "Region", "Covered competitions", "Match Detail"],
        intl_rows,
        "",
    ));
    blocks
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
    let load = speed::estimate_load(world, career);
    let mut detail = tab("detail", "Detail Level", detail_tab(world, career, args));
    detail.badge = load.full_comps as u32;
    Page {
        title: "Game speed and detail level".into(),
        intro: "Control which AI-vs-AI competitions run on the full 2D engine (Detail Level), world build-up far away, holiday fast-forward, and seasonal archives.".into(),
        tabs: vec![tab("speed", "Speed", speed_tab(world, career)), detail, tab("archive", "Archive", archive_tab(world, career, args))],
        ..Default::default()
    }
}

pub fn run(world: &mut World, career: &mut Career, command: &str, args: &Value) -> Result<String, String> {
    match command {
        "settings" => {
            let detail = match args.get("detail").and_then(|v| v.as_str()) {
                Some("full") => Detail::Full,
                _ => Detail::Balanced,
            };
            let fast = args.get("fast").and_then(|v| v.as_str()) != Some("off");
            let holiday_quick = match args.get("holiday_quick").and_then(|v| v.as_str()) {
                Some("on") => true,
                Some("off") => false,
                _ => career.speed.holiday_quick,
            };
            speed::set_general(career, detail, fast, holiday_quick);
            Ok("Speed settings saved.".into())
        }
        "preset" => {
            let key = args.get("preset").and_then(|v| v.as_str()).ok_or("Choose a Match Detail preset.")?;
            let preset = MatchDetailPreset::parse(key).ok_or_else(|| format!("Unknown preset {key}."))?;
            speed::set_preset(career, preset);
            Ok(format!("Match Detail Level set to {}.", preset.label()))
        }
        "reset_overrides" => {
            let preset = career.speed.match_detail;
            speed::set_preset(career, preset);
            Ok(format!("Custom Detail Level overrides cleared (using {}).", preset.label()))
        }
        "comp_detail" => {
            let comp_id: Id = args
                .get("comp")
                .and_then(|v| v.as_u64().or_else(|| v.as_str().and_then(|s| s.parse().ok())))
                .ok_or("Missing competition id.")? as Id;
            let scope_str = args.get("scope").and_then(|v| v.as_str()).ok_or("Choose a Match Detail level.")?;
            let scope = if scope_str == "inherit" {
                None
            } else {
                Some(EngineScope::parse(scope_str).ok_or_else(|| format!("Unknown Match Detail scope {scope_str}."))?)
            };
            speed::set_comp_override(career, comp_id, scope);
            let comp_name = world.competition(comp_id).map(|c| c.name.as_str()).unwrap_or("Competition");
            match scope {
                Some(s) => Ok(format!("{comp_name} Match Detail set to {}.", s.label())),
                None => Ok(format!("{comp_name} now inherits the active preset.")),
            }
        }
        "intl_detail" => {
            let scope_str = args.get("scope").and_then(|v| v.as_str()).ok_or("Choose an international Match Detail level.")?;
            let scope = if scope_str == "inherit" {
                None
            } else {
                Some(EngineScope::parse(scope_str).ok_or_else(|| format!("Unknown Match Detail scope {scope_str}."))?)
            };
            speed::set_intl_override(career, scope);
            match scope {
                Some(s) => Ok(format!("International tournaments Match Detail set to {}.", s.label())),
                None => Ok("International tournaments now inherit the active preset.".into()),
            }
        }
        _ => Err(format!("Unknown action {command}.")),
    }
}

