//! Video clips for a scouting report: the 2D engine plays a match between
//! the player's club and a similar side, and the moments he was involved
//! in are cut out as short clips (ball and 22 dots, ten frames a second).

use serde::Serialize;

use crate::matchsim::analysis::ActionKind;
use crate::matchsim::{engine, EventKind, MatchConditions, Weather};
use crate::model::{Id, World};
use crate::rng::hash_str;

use super::super::sheets;
use super::Career;

#[derive(Debug, Clone, Serialize)]
pub struct Clip {
    pub label: String,
    pub minute: u16,
    /// Frames, each `frame_len` numbers: ball x, y, height, then x, y for
    /// the 22 slots (home 0 to 10, away 11 to 21), in decimetres.
    pub frames: Vec<i16>,
    /// Frame (within the clip) of the moment itself.
    pub key_frame: usize,
}

#[derive(Debug, Clone, Serialize)]
pub struct Clips {
    pub player: Id,
    pub name: String,
    /// The player's slot (0 to 21) in the frames.
    pub slot: usize,
    pub fps: f32,
    pub frame_len: usize,
    pub pitch_length: f32,
    pub pitch_width: f32,
    pub home: String,
    pub away: String,
    pub home_colour: String,
    pub away_colour: String,
    pub score: String,
    pub clips: Vec<Clip>,
    /// What he did in the whole match.
    pub summary: String,
}

const BEFORE: f32 = 6.0;
const AFTER: f32 = 3.0;
const MAX_CLIPS: usize = 5;

/// Draws the clips. Needs the player at a club; takes a moment, so the UI
/// asks for it only when the Clips tab is opened.
pub fn clips(world: &World, career: &Career, player_id: Id) -> Result<Clips, String> {
    let p = world.player(player_id).ok_or("unknown player")?;
    let club = p.club_id.ok_or("He has no club, so there is no match footage. Invite him on trial instead.")?;
    let comp = world.club(club).map(|c| c.competition_id);
    let rep = world.club(club).map(|c| c.reputation).unwrap_or(50);
    // A league rival of a similar level as the opponent.
    let opp = world
        .clubs
        .iter()
        .filter(|c| c.id != club && Some(c.competition_id) == comp && world.squad(c.id).count() >= 14)
        .min_by_key(|c| ((i32::from(c.reputation) - i32::from(rep)).abs(), c.id))
        .map(|c| c.id)
        .ok_or("No opponent to watch him against.")?;
    let seed = hash_str(&format!("clips-{player_id}-{}", career.date.to_days() / 14));
    let home_first = seed % 2 == 0;
    let (h, a) = if home_first { (club, opp) } else { (opp, club) };
    let mut hs = sheets::build_sheet(world, career, h, false);
    let mut as_ = sheets::build_sheet(world, career, a, true);
    // Make sure he starts.
    let sheet = if home_first { &mut hs } else { &mut as_ };
    if !sheet.starters.iter().any(|m| m.id == player_id) {
        if sheets::available(career, player_id) && !sheet.bench.iter().any(|m| m.id == player_id) {
            // Outside the matchday squad but fit: the scout saw him in a reserve or cup game.
            let number = sheet.bench.iter().chain(sheet.starters.iter()).map(|m| m.number).max().unwrap_or(30).saturating_add(1);
            sheet.bench.push(sheets::match_player(p, sheets::condition(career, player_id), number));
        }
        if let Some(bi) = sheet.bench.iter().position(|m| m.id == player_id) {
            let pos = p.position;
            let si = sheet
                .slots
                .iter()
                .position(|s| s.position == pos)
                .or_else(|| sheet.starters.iter().position(|m| m.natural_position == pos))
                .unwrap_or(if pos == crate::model::Position::GK { 0 } else { 10 });
            let si = si.min(sheet.starters.len().saturating_sub(1));
            let on = sheet.bench.remove(bi);
            let off = std::mem::replace(&mut sheet.starters[si], on);
            sheet.bench.push(off);
        } else {
            return Err("He is injured or suspended, so there is no recent footage.".into());
        }
    }
    let team = if home_first { 0u8 } else { 1u8 };
    let slot_in_team = sheet.starters.iter().position(|m| m.id == player_id).unwrap_or(0);
    let slot = slot_in_team + if home_first { 0 } else { 11 };
    let cond = MatchConditions {
        pitch_length: 105.0,
        pitch_width: 68.0,
        weather: Weather::Clear,
        home_advantage: true,
        referee_strictness: 50,
        referee: Default::default(),
        pitch: crate::matchsim::NEUTRAL_PITCH,
        temperature: 14,
        knockout: false,
        seed,
        aggregate: [0, 0],
    };
    let out = engine::simulate_with(&hs, &as_, &cond, true);
    let replay = out.replay.as_ref().ok_or("The engine did not record the match.")?;
    let fps = replay.fps;
    let fl = replay.frame_len;
    let total = replay.frames.len() / fl.max(1);
    let frame_of_minute = |m: u16| -> u32 {
        let per = replay.periods.iter().rev().find(|x| x.start_minute <= m).copied();
        match per {
            Some(x) => x.frame + (f32::from(m - x.start_minute) * 60.0 * fps) as u32,
            None => (f32::from(m) * 60.0 * fps) as u32,
        }
    };
    // His moments: goals, assists, shots, saves, then defensive actions.
    let mut moments: Vec<(u32, u16, String, u8)> = Vec::new();
    for e in &out.events {
        let (label, prio) = match &e.kind {
            EventKind::Goal { scorer, .. } if *scorer == player_id => ("Goal".to_string(), 0),
            EventKind::Goal { assist: Some(x), .. } if *x == player_id => ("Assist".to_string(), 1),
            EventKind::Shot { player, on_target, .. } if *player == player_id => (if *on_target { "Shot on target" } else { "Shot" }.to_string(), 2),
            EventKind::Save { keeper } if *keeper == player_id => ("Save".to_string(), 1),
            _ => continue,
        };
        moments.push((e.frame, e.minute, label, prio));
    }
    if let Some(an) = out.analysis.as_ref() {
        for act in an.actions.iter().filter(|x| x.player == player_id) {
            let label = match act.kind {
                ActionKind::Tackle => "Tackle",
                ActionKind::Interception => "Interception",
                ActionKind::Clearance => "Clearance",
                ActionKind::Foul | ActionKind::Recovery => continue,
            };
            moments.push((frame_of_minute(act.minute) + (fps * 30.0) as u32, act.minute, label.to_string(), 3));
        }
    }
    // Nothing notable: moments with the ball at his feet.
    if moments.len() < 3 {
        let mut last = 0usize;
        for f in (0..total).step_by((fps * 20.0) as usize) {
            let base = f * fl;
            let (bx, by) = (replay.frames[base], replay.frames[base + 1]);
            let (px, py) = (replay.frames[base + 3 + slot * 2], replay.frames[base + 4 + slot * 2]);
            if px >= 0 && (i32::from(bx) - i32::from(px)).abs() + (i32::from(by) - i32::from(py)).abs() < 25 && f > last + (fps * 120.0) as usize {
                let minute = (f as f32 / fps / 60.0) as u16;
                moments.push((f as u32, minute, "On the ball".into(), 4));
                last = f;
            }
        }
    }
    moments.sort_by_key(|m| (m.3, m.0));
    let mut chosen: Vec<(u32, u16, String, u8)> = Vec::new();
    for m in moments {
        if chosen.iter().any(|c| (i64::from(c.0) - i64::from(m.0)).abs() < (fps * 12.0) as i64) {
            continue;
        }
        chosen.push(m);
        if chosen.len() >= MAX_CLIPS {
            break;
        }
    }
    chosen.sort_by_key(|m| m.0);
    let clips: Vec<Clip> = chosen
        .into_iter()
        .map(|(frame, minute, label, _)| {
            let start = (frame as i64 - (BEFORE * fps) as i64).max(0) as usize;
            let end = ((frame as usize) + (AFTER * fps) as usize).min(total);
            Clip { label, minute, frames: replay.frames[start * fl..end * fl].to_vec(), key_frame: frame as usize - start }
        })
        .collect();
    let stats = out.analysis.as_ref().and_then(|an| an.players.iter().find(|x| x.id == player_id));
    let line = out.players.iter().find(|l| l.id == player_id);
    let summary = match (stats, line) {
        (Some(s), Some(l)) => format!(
            "{} minutes, rating {:.1}: {} touches, {} of {} passes, {} tackles, {} interceptions, {} shots ({:.2} xG){}.",
            l.minutes,
            l.rating,
            s.touches,
            s.passes_completed,
            s.passes,
            s.tackles,
            s.interceptions,
            s.shots,
            s.xg,
            if l.goals > 0 { format!(", {} goals", l.goals) } else { String::new() }
        ),
        _ => String::new(),
    };
    let _ = team;
    Ok(Clips {
        player: player_id,
        name: p.person.full_name(),
        slot,
        fps,
        frame_len: fl,
        pitch_length: replay.pitch_length,
        pitch_width: replay.pitch_width,
        home: hs.short_name.clone(),
        away: as_.short_name.clone(),
        home_colour: hs.kit_primary.clone(),
        away_colour: as_.kit_primary.clone(),
        score: format!("{} {}-{} {}", hs.short_name, out.home_goals, out.away_goals, as_.short_name),
        clips,
        summary,
    })
}
