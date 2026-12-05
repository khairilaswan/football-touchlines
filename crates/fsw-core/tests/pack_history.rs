//! History and opening-day state from a real-data world pack: read on
//! import, kept through export and saves, checked, and taken over by a new
//! career (injuries, bans, agreed moves, clauses, sanctions).

use fsw_core::career::{self, market::Stage, sheets, Seat};
use fsw_core::editor;
use fsw_core::model::{Id, SquadRole, World};
use fsw_core::{generate, Pack};
use serde_json::{json, Value};

/// A generated world's pack with history sections added, as a real-data
/// pack writes them.
fn pack_with_history(world: &World) -> (Value, Ids) {
    let mut v: Value = serde_json::from_str(&editor::export_json(world, "test").unwrap()).unwrap();
    let league = world.competitions.iter().find(|c| c.playable && c.tier == Some(1)).unwrap();
    let clubs: Vec<Id> = league.club_ids.clone();
    let (home, other) = (clubs[0], clubs[1]);
    let senior = |club: Id| -> Vec<Id> { world.squad(club).filter(|p| p.squad == SquadRole::Senior).map(|p| p.id).collect() };
    let ours = senior(home);
    let theirs = senior(other);
    let ids = Ids {
        home,
        other,
        league: league.id,
        cup: world.competitions.iter().find(|c| c.nation == league.nation && c.kind == fsw_core::model::CompetitionKind::Cup).map(|c| c.id).unwrap(),
        injured: ours[0],
        cup_banned: ours[1],
        fifa_banned: ours[2],
        league_banned: ours[3],
        mover: theirs[0],
    };
    let start = world.meta.start_date;
    let w = &mut v["world"];
    w["player_history"] = json!({
        ids.injured.to_string(): [
            { "year": 2024, "club_id": other, "club_name": null, "competition_id": league.id, "loan": false, "apps": 30, "goals": 4, "assists": 2, "average_rating": 6.9 },
            { "year": 2025, "club_id": null, "club_name": "Somewhere Abroad", "competition_id": null, "loan": true, "apps": 12, "goals": 1, "assists": 0, "average_rating": 6.5 }
        ]
    });
    w["competition_history"] = json!({ league.id.to_string(): [ { "year": 2025, "winner_id": home, "winner_name": null, "runner_up_id": null, "runner_up_name": "Old Club", "top_scorer_name": "A Striker", "top_scorer_player_id": null, "top_scorer_goals": 25 } ] });
    w["club_records"] = json!({ home.to_string(): { "record_scorer": null, "record_attendance": { "date": "2019-11-02", "opponent_name": "Rivals", "attendance": 50000 } } });
    w["transfer_history"] = json!([ { "date": "2025-07-01", "player_id": ids.mover, "from_club_id": null, "from_club_name": "Abroad FC", "to_club_id": other, "to_club_name": null, "kind": "permanent", "fee": 5000000 } ]);
    w["past_awards"] = json!([ { "year": 2025, "competition_id": league.id, "kind": "golden_boot", "person": { "kind": "player", "id": ids.mover }, "club_id": other, "detail": "25 goals" } ]);
    w["future_transfers"] = json!([ {
        "player_id": ids.mover, "from_club_id": other, "to_club_id": home, "kind": "permanent",
        "agreed": "2026-05-15", "completes": start.add_days(3).to_string(), "fee": 9000000, "installments": 2,
        "sell_on_pct": 15, "buy_back_fee": null, "wage_weekly": 20000, "contract_years": 4, "role": "regular"
    } ]);
    w["active_clauses"] = json!({
        "sell_on": [ { "player_id": ours[4], "beneficiary_club_id": other, "pct": 10 } ],
        "buy_back": [ { "player_id": ours[5], "club_id": other, "fee": 3000000, "until": "2027-06-30" } ],
        "installments": [ { "from_club_id": home, "to_club_id": other, "amount": 1000000, "due": "2027-01-01", "player_name": "Someone" } ]
    });
    w["starting_injuries"] = json!([ { "player_id": ids.injured, "name": "Torn knee ligaments", "part": "knee", "days_remaining": 120, "total_days": 200, "since": "2026-03-15", "recurrence": false } ]);
    w["starting_bans"] = json!([
        { "player_id": ids.cup_banned, "matches": 2, "scope": "competition", "competition_id": ids.cup, "reason": "Red card in last season's cup", "since": "2026-05-01" },
        { "player_id": ids.fifa_banned, "matches": 1, "scope": "all", "competition_id": null, "reason": "FIFA ban", "since": "2026-06-15" },
        { "player_id": ids.league_banned, "matches": 3, "scope": "domestic", "competition_id": null, "reason": "Red card on the final day", "since": "2026-05-24" }
    ]);
    w["starting_sanctions"] = json!([ { "club_id": other, "competition_id": league.id, "points_deduction": -6, "transfer_embargo_until": "2027-01-01", "reason": "PSR breach" } ]);
    // A source database's trait names, one with no match in the game.
    w["players"][0]["traits"] = json!(["rushes_out_of_goal", "comes_off_line", "dictates_tempo"]);
    w["players"][1]["person"]["birth_date"] = json!("2006-00-00");
    (v, ids)
}

#[derive(Clone, Copy)]
struct Ids {
    home: Id,
    other: Id,
    league: Id,
    cup: Id,
    injured: Id,
    cup_banned: Id,
    fifa_banned: Id,
    league_banned: Id,
    mover: Id,
}

fn import(v: &Value, pack: &Pack) -> (World, Vec<String>) {
    editor::import_json(&v.to_string(), pack).unwrap()
}

#[test]
fn history_sections_survive_import_export_and_saves() {
    let pack = Pack::england();
    let (v, ids) = pack_with_history(&generate(&pack, 3));
    let (world, warnings) = import(&v, &pack);
    assert!(!warnings.iter().any(|w| w.starts_with("History:")), "{warnings:?}");
    assert_eq!(world.player_history[&ids.injured].len(), 2);
    assert_eq!(world.future_transfers.len(), 1);
    assert_eq!(world.starting_bans.len(), 3);
    assert_eq!(world.starting_sanctions[0].points_deduction, -6);
    assert_eq!(world.club_records[&ids.home].record_attendance.as_ref().unwrap().attendance, 50000);

    // Trait synonyms read as the game's own; the unmatched one is kept.
    let p = &world.players[0];
    assert_eq!(p.traits, vec![fsw_core::model::PlayerTrait::ComesOffLine]);
    assert_eq!(p.record.source_traits, vec!["rushes_out_of_goal", "comes_off_line", "dictates_tempo"]);
    assert_eq!(world.players[1].person.birth_date.to_string(), "2006-07-01");

    let (again, _) = editor::import_json(&editor::export_json(&world, "again").unwrap(), &pack).unwrap();
    assert_eq!(again.player_history, world.player_history);
    assert_eq!(again.active_clauses, world.active_clauses);
    assert_eq!(again.starting_sanctions, world.starting_sanctions);

    let path = std::env::temp_dir().join(format!("pack_history_{}.fsw", std::process::id()));
    fsw_core::db::save_world(&path, &world).unwrap();
    let loaded = fsw_core::db::load_world(&path).unwrap();
    let _ = std::fs::remove_file(&path);
    assert_eq!(loaded.player_history, world.player_history);
    assert_eq!(loaded.competition_history, world.competition_history);
    assert_eq!(loaded.future_transfers, world.future_transfers);
    assert_eq!(loaded.starting_injuries, world.starting_injuries);
    assert_eq!(loaded.starting_bans, world.starting_bans);
    assert_eq!(loaded.starting_sanctions, world.starting_sanctions);
}

#[test]
fn a_generated_world_has_no_history_and_saves_none() {
    let pack = Pack::england();
    let world = generate(&pack, 4);
    assert!(!world.has_history());
    let json = editor::export_json(&world, "plain").unwrap();
    for key in ["player_history", "future_transfers", "starting_bans", "starting_sanctions", "youth_competitions"] {
        assert!(!json.contains(&format!("\"{key}\"")), "{key} written for a generated world");
    }
}

#[test]
fn bad_history_is_reported() {
    let pack = Pack::england();
    let (mut v, ids) = pack_with_history(&generate(&pack, 3));
    let w = &mut v["world"];
    w["starting_bans"][0]["competition_id"] = json!(999_999);
    w["starting_injuries"][0]["days_remaining"] = json!(500);
    w["future_transfers"][0]["from_club_id"] = json!(ids.home);
    w["starting_sanctions"][0]["points_deduction"] = json!(6);
    let (_, warnings) = import(&v, &pack);
    let history: Vec<&String> = warnings.iter().filter(|w| w.starts_with("History:")).collect();
    assert!(history.iter().any(|w| w.contains("competition bans in a competition not in the world")), "{history:?}");
    assert!(history.iter().any(|w| w.contains("more days left than in total")), "{history:?}");
    assert!(history.iter().any(|w| w.contains("not at the selling club")), "{history:?}");
    assert!(history.iter().any(|w| w.contains("positive points deduction")), "{history:?}");
}

#[test]
fn a_new_career_takes_over_the_opening_day_state() {
    let pack = Pack::england();
    let (v, ids) = pack_with_history(&generate(&pack, 3));
    let (mut world, _) = import(&v, &pack);
    let c = career::new_career(&mut world, ids.home, Seat::club(true, true)).unwrap();

    // Injury, with the pack's own name.
    assert_eq!(c.players[&ids.injured].injury_days, 120);
    assert_eq!(c.extra.medical.open[&ids.injured].name, "Torn knee ligaments");
    assert!(!sheets::available(&c, ids.injured));

    // Bans: a cup ban only in the cup, a FIFA ban everywhere, a domestic
    // ban in the club's league.
    assert_eq!(c.players[&ids.cup_banned].competition_bans.get(&ids.cup), Some(&2));
    assert_eq!(c.players[&ids.fifa_banned].global_ban, 1);
    assert_eq!(c.players[&ids.league_banned].competition_bans.get(&ids.league), Some(&3));
    assert!(sheets::available(&c, ids.cup_banned));
    assert!(!sheets::available(&c, ids.fifa_banned));
    let picked = |comp: Id| {
        let s = sheets::build_sheet_vs(&world, &c, ids.home, false, Some((ids.other, comp == ids.league, comp)));
        s.starters.iter().chain(&s.bench).map(|p| p.id).collect::<Vec<Id>>()
    };
    let in_cup = picked(ids.cup);
    let in_league = picked(ids.league);
    assert!(!in_cup.contains(&ids.cup_banned));
    assert!(!in_league.contains(&ids.league_banned));
    assert!(!in_league.contains(&ids.fifa_banned) && !in_cup.contains(&ids.fifa_banned));

    // History, the agreed move, clauses and the sanction.
    let past = &c.player_history[&ids.injured];
    assert_eq!(past.len(), 2);
    assert_eq!(past[1].club_name.as_deref(), Some("Somewhere Abroad"));
    assert!(past[1].loan);
    let deal = c.market.deals.iter().find(|d| d.player_id == ids.mover).unwrap();
    assert_eq!((deal.stage, deal.to, deal.offer.fee, deal.offer.installments), (Stage::Agreed, ids.home, 9_000_000, 2));
    assert_eq!(c.market.history.len(), 1);
    assert_eq!(c.market.sell_on.len(), 1);
    assert_eq!(c.market.buy_back.len(), 1);
    assert_eq!(c.market.installments.len(), 1);
    assert_eq!(c.extra.fairplay.deductions.get(&ids.other), Some(&6));
    assert!(c.extra.fairplay.embargoes.contains_key(&ids.other));
}

#[test]
fn bans_are_served_and_agreed_moves_complete() {
    let pack = Pack::england();
    let (v, ids) = pack_with_history(&generate(&pack, 3));
    let (mut world, _) = import(&v, &pack);
    let mut c = career::new_career(&mut world, ids.home, Seat::club(true, true)).unwrap();
    let mut guard = 0;
    while (c.players[&ids.league_banned].competition_bans.contains_key(&ids.league) || c.players[&ids.fifa_banned].global_ban > 0) && guard < 400 {
        if let career::Stop::MatchDay { .. } = career::advance(&mut world, &mut c, &pack) {
            career::play_match(&mut world, &mut c, &pack, false).unwrap();
        }
        guard += 1;
    }
    assert!(guard < 400, "bans never ran out");
    assert_eq!(c.players[&ids.fifa_banned].global_ban, 0);
    // The agreed move went through on its date.
    assert_eq!(world.player(ids.mover).unwrap().club_id, Some(ids.home));
    // The sanctioned club's table shows the deduction.
    let row = c.table(ids.league).into_iter().find(|r| r.club_id == ids.other).unwrap();
    assert_eq!(row.points, (3 * row.won + row.drawn).saturating_sub(6));
}
