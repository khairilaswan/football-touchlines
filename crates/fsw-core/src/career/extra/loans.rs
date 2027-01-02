//! Players out on loan: how they are doing, monthly reports, recalls and
//! where to send the next one.

use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::career::pages::{self, act, ccell, cell, note, pcell, row, tab, table, toned, Page};
use crate::career::{market, Career, FixtureKind};
use crate::date::Date;
use crate::model::{Id, Player, SquadRole, StaffRole, World};

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
pub struct Loans {
    /// The month (year * 12 + month) of the last report.
    #[serde(default)]
    pub reported: i32,
}

crate::knobs! {
    KNOBS in "loans", group "transfers", section "Loans";
    /// Days after the start of a loan before the parent may recall.
    pub RECALL_AFTER: i64 = 90;
}

pub fn out_on_loan<'a>(world: &'a World, club: Id) -> impl Iterator<Item = &'a Player> {
    world.players.iter().filter(move |p| p.loan.as_ref().is_some_and(|l| l.parent_id == club) && p.club_id != Some(club))
}

fn loan_manager(world: &World, club: Id) -> Option<String> {
    world.club_staff(club).find(|s| s.role == StaffRole::LoanManager).map(|s| s.person.full_name())
}

/// Matches the borrowing club has played since the season began.
fn club_games(career: &Career, club: Id) -> usize {
    career.season.fixtures.iter().filter(|f| f.kind != FixtureKind::Friendly && f.result.is_some() && (f.home == club || f.away == club)).count()
}

fn rating(career: &Career, id: Id) -> Option<f32> {
    career.players.get(&id).filter(|s| s.apps > 0).map(|s| s.rating_sum / f32::from(s.apps))
}

fn can_act(career: &Career) -> bool {
    career.seat.trades() && !career.sacked
}

/// Competitive appearances and borrower matches elapsed *since the loan began*.
/// Falls back to season totals for legacy saves without baseline snapshots.
pub(crate) fn spell_stats(career: &Career, p: &Player) -> (usize, usize) {
    let total_games = p.club_id.map(|c| club_games(career, c)).unwrap_or(0);
    let total_apps = career.players.get(&p.id).map(|s| usize::from(s.apps)).unwrap_or(0);
    let (base_apps, base_games) = p
        .loan
        .as_ref()
        .map(|l| (l.clauses.start_apps.map(usize::from).unwrap_or(0), l.clauses.start_club_games.map(usize::from).unwrap_or(0)))
        .unwrap_or((0, 0));
    (total_apps.saturating_sub(base_apps), total_games.saturating_sub(base_games))
}

pub fn recall(world: &mut World, career: &mut Career, player: Id) -> Result<String, String> {
    if !can_act(career) {
        return Err("Whoever runs the club's transfers recalls loans.".into());
    }
    let club = career.club_id;
    let today = career.date;
    if market::window_closes_now(career).is_none() {
        return Err(format!("A recalled player can only be registered again while the window is open; it opens on {}.", market::next_window_opens_now(career)));
    }
    let (apps, games, returning_senior) = {
        let p = world.player(player).ok_or("No such player.")?;
        let loan = p.loan.as_ref().filter(|l| l.parent_id == club).ok_or("He is not out on loan from your club.")?;
        if loan.clauses.mandatory_buy.is_some() {
            return Err("This loan includes an obligation to buy and cannot be recalled.".into());
        }
        let (a, g) = spell_stats(career, p);
        let returning_role = loan.clauses.original_squad.unwrap_or(p.squad);
        (a, g, returning_role == SquadRole::Senior)
    };
    if returning_senior && world.squad(club).filter(|p| p.squad == SquadRole::Senior).count() >= market::MAX_SENIORS() {
        return Err(format!("The squad is full ({} senior players). Make room before recalling him.", market::MAX_SENIORS()));
    }
    let p = world.players.iter_mut().find(|p| p.id == player).ok_or("No such player.")?;
    let loan = p.loan.clone().filter(|l| l.parent_id == club).ok_or("He is not out on loan from your club.")?;
    let name = p.person.full_name();
    let clause = loan.clauses.recall_from.is_some_and(|d| d <= today);
    // Without a clause the borrower must agree: they do when he is not playing.
    let unused = games >= 6 && apps * 3 < games;
    if !clause && !unused {
        return Err(match loan.clauses.recall_from {
            Some(d) => format!("{name} can be recalled from {d}; until then his club will only let him go if he is not playing."),
            None => format!("There is no recall clause, and {name} is playing too often for his club to let him go."),
        });
    }
    p.club_id = Some(club);
    if let Some(orig) = loan.clauses.original_squad {
        p.squad = orig;
    }
    p.loan = None;
    career.extra.registration.ai_left_out.remove(&player);
    career.extra.registration.ai_synced_day = None;
    let unregistered = if super::registration::problem(world, career).is_some() {
        career.extra.registration.left_out.insert(player);
        true
    } else {
        false
    };
    let detail = if unregistered {
        format!("{name} is back from his loan, but the registered squad is full — register him on the Registration screen before he can play.")
    } else {
        format!("{name} is back from his loan and available to you again.")
    };
    career.message("Club secretary", &format!("{name} recalled"), detail);
    Ok(if unregistered {
        format!("{name} has been recalled (left unregistered until a squad place is open).")
    } else {
        format!("{name} has been recalled.")
    })
}

/// Clubs a level or two down where he would play, best first.
pub fn suggestions(world: &World, career: &Career, player: &Player, n: usize) -> Vec<(Id, &'static str)> {
    let Some(me) = world.club(career.club_id) else { return vec![] };
    let mut v: Vec<(i32, Id, &'static str)> = Vec::new();
    for c in world.clubs.iter().filter(|c| c.id != me.id && c.tier >= me.tier) {
        let level = market::first_eleven_level(world, c.id);
        let gap = f64::from(player.ability) - level;
        if !(-4.0..=10.0).contains(&gap) {
            continue;
        }
        let word = if gap >= 3.0 {
            "Would be a key player"
        } else if gap >= 0.0 {
            "Would start most weeks"
        } else {
            "Would compete for a place"
        };
        v.push(((gap * 10.0) as i32 - i32::from(c.reputation) / 4, c.id, word));
    }
    v.sort_by(|a, b| b.0.cmp(&a.0).then(a.1.cmp(&b.1)));
    v.into_iter().take(n).map(|x| (x.1, x.2)).collect()
}

fn verdict(career: &Career, world: &World, p: &Player) -> (String, &'static str) {
    let (apps, games) = spell_stats(career, p);
    let _ = world;
    if games < 4 {
        ("Too early to say".into(), "")
    } else if apps * 3 < games {
        ("Hardly playing".into(), "bad")
    } else if apps * 3 < games * 2 {
        ("In and out of the side".into(), "ok")
    } else {
        match rating(career, p.id) {
            Some(r) if r >= 7.0 => ("Playing and doing well".into(), "good"),
            Some(r) if r < 6.3 => ("Playing, but struggling".into(), "ok"),
            _ => ("Playing regularly".into(), "good"),
        }
    }
}

/// The monthly report on the players out on loan.
pub fn monthly(world: &World, career: &mut Career) {
    if !career.seat.trades() || career.sacked {
        return;
    }
    let stamp = career.date.year * 12 + i32::from(career.date.month);
    if career.extra.loans.reported == stamp {
        return;
    }
    career.extra.loans.reported = stamp;
    let lines: Vec<String> = out_on_loan(world, career.club_id)
        .map(|p| {
            let s = career.players.get(&p.id);
            let (word, _) = verdict(career, world, p);
            format!(
                "{} ({}): {} games, {} goals{}. {word}.",
                p.person.full_name(),
                p.club_id.and_then(|c| world.club(c)).map(|c| c.name.clone()).unwrap_or_default(),
                s.map(|s| s.apps).unwrap_or(0),
                s.map(|s| s.goals).unwrap_or(0),
                rating(career, p.id).map(|r| format!(", average rating {r:.2}")).unwrap_or_default()
            )
        })
        .collect();
    if lines.is_empty() {
        return;
    }
    let from = if loan_manager(world, career.club_id).is_some() { "Loan manager" } else { "Assistant manager" };
    career.message(from, "Players out on loan", lines.join(" "));
}

/// Sets a recall date (unless the loan carries an obligation to buy) and
/// snapshots baseline appearances and club matches for the loan spell.
pub fn started_in(world: &mut World, career: &Career, player: Id, today: Date) {
    let base_apps = career.players.get(&player).map(|s| s.apps).unwrap_or(0);
    let base_games = world
        .player(player)
        .and_then(|p| p.club_id)
        .map(|c| club_games(career, c).min(usize::from(u16::MAX)) as u16)
        .unwrap_or(0);
    if let Some(l) = world.players.iter_mut().find(|p| p.id == player).and_then(|p| p.loan.as_mut()) {
        if l.clauses.mandatory_buy.is_some() {
            l.clauses.recall_from = None;
        } else if l.clauses.recall_from.is_none() {
            l.clauses.recall_from = Some(today.add_days(RECALL_AFTER()));
        }
        l.clauses.start_apps = Some(base_apps);
        l.clauses.start_club_games = Some(base_games);
    }
}

/// Every new loan (without a mandatory buy) gets a recall date. Called when a loan starts.
pub fn started(world: &mut World, player: Id, today: Date) {
    if let Some(l) = world.players.iter_mut().find(|p| p.id == player).and_then(|p| p.loan.as_mut()) {
        if l.clauses.mandatory_buy.is_some() {
            l.clauses.recall_from = None;
        } else if l.clauses.recall_from.is_none() {
            l.clauses.recall_from = Some(today.add_days(RECALL_AFTER()));
        }
    }
}

pub fn page(world: &World, career: &Career) -> Page {
    let club = career.club_id;
    let can = can_act(career);
    let mut rows = Vec::new();
    for p in out_on_loan(world, club) {
        let Some(l) = &p.loan else { continue };
        let s = career.players.get(&p.id);
        let (word, tone) = verdict(career, world, p);
        let recall_cell = if l.clauses.mandatory_buy.is_some() {
            "Obligation".to_string()
        } else {
            l.clauses.recall_from.map(|d| if d <= career.date { "Now".to_string() } else { d.to_string() }).unwrap_or_else(|| "No clause".into())
        };
        let mut r = row(vec![
            pcell(world, p.id),
            p.club_id.map(|c| ccell(world, c)).unwrap_or_else(|| cell("")),
            cell(l.until.to_string()),
            cell(s.map(|s| s.apps.to_string()).unwrap_or_default()),
            cell(s.map(|s| s.goals.to_string()).unwrap_or_default()),
            cell(rating(career, p.id).map(|r| format!("{r:.2}")).unwrap_or_else(|| "-".into())),
            cell(word).tone(tone),
            cell(recall_cell),
            cell(l.clauses.mandatory_buy.or(l.option_to_buy).map(market::money).unwrap_or_else(|| "-".into())),
        ]);
        if can {
            r = r.act(
                act("Recall", "recall")
                    .arg("player", p.id)
                    .confirm("Bring him back from his loan now?")
                    .off(l.clauses.mandatory_buy.is_some().then(|| "This loan carries an obligation to buy and cannot be recalled.".to_string())),
            );
        }
        rows.push(r);
    }
    // Who should go out: young seniors short of games.
    let games = club_games(career, club);
    let lm = loan_manager(world, club);
    let mut cand = Vec::new();
    let mut young: Vec<&Player> =
        world.squad(club).filter(|p| p.loan.is_none() && world.age(&p.person) <= 23 && (p.squad == SquadRole::Senior || world.age(&p.person) >= 18)).collect();
    young.sort_by(|a, b| b.hidden.potential.cmp(&a.hidden.potential).then(a.id.cmp(&b.id)));
    for p in young.into_iter().take(40) {
        let apps = career.players.get(&p.id).map(|s| usize::from(s.apps)).unwrap_or(0);
        if games >= 6 && apps * 2 >= games {
            continue;
        }
        let listed = career.market.loan_listed.contains(&p.id);
        let sug = suggestions(world, career, p, if lm.is_some() { 3 } else { 1 });
        let text = if sug.is_empty() {
            "No club fits right now".to_string()
        } else {
            sug.iter()
                .map(|(id, w)| format!("{} ({})", world.club(*id).map(|c| c.name.clone()).unwrap_or_default(), w.to_lowercase()))
                .collect::<Vec<_>>()
                .join("; ")
        };
        let mut r = row(vec![
            pcell(world, p.id),
            cell(world.age(&p.person).to_string()),
            cell(format!("{apps} of {games}")),
            cell(text),
            cell(if listed { "Offered for loan" } else { "" }).tone("good"),
        ]);
        if can {
            r = r.act(if listed {
                act("Stop offering", "list").arg("player", p.id).arg("on", false)
            } else {
                act("Offer on loan", "list").arg("player", p.id).arg("on", true).tip("Clubs that want him will ask in the Transfers screen.")
            });
        }
        cand.push(r);
        if cand.len() >= 14 {
            break;
        }
    }
    let staff_note = match lm {
        Some(name) => note(format!("{name}, your loan manager, keeps in touch with the players and names up to three clubs for each candidate.")),
        None => toned("The club has no loan manager, so only one club is suggested for each candidate and reports come from your assistant.", "ok"),
    };
    Page {
        title: "Loans".into(),
        intro: "Your players at other clubs, and who should go out next.".into(),
        tabs: vec![
            tab(
                "out",
                "Out on loan",
                vec![
                    table("Players at other clubs", &["Player", "At", "Until", "Games", "Goals", "Rating", "How it is going", "Recall from", "Option to buy"], rows, "Nobody is out on loan."),
                    note("A player can be recalled once his recall date has passed. Before then his club only lets him go if he has played less than a third of their matches."),
                ],
            ),
            tab("next", "Who to loan out", vec![staff_note, table("Young players short of games", &["Player", "Age", "Games played", "Clubs that suit him", "Status"], cand, "Nobody needs a loan right now.")]),
        ],
        ..Default::default()
    }
}

pub fn run(world: &mut World, career: &mut Career, command: &str, args: &Value) -> Result<String, String> {
    match command {
        "recall" => recall(world, career, pages::arg_id(args, "player")?),
        "list" => {
            let id = pages::arg_id(args, "player")?;
            let on = args.get("on").and_then(|v| v.as_bool()).unwrap_or(true);
            let transfer = career.market.listed.contains(&id);
            market::set_listing(world, career, id, transfer, on)?;
            Ok(if on { "He is now offered for loan.".into() } else { "He is no longer offered for loan.".into() })
        }
        _ => Err("Unknown loans command.".into()),
    }
}
