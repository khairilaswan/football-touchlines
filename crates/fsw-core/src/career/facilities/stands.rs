//! Stand work uses the facilities ledger and board agenda, with the closure
//! stored on the venue so ground sharers see the same restricted capacity.
use super::*;
use crate::model::{Bowl, Stadium, StandWorks};

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct ChangeSet {
    pub venue: Id,
    pub original: Bowl,
    pub design: Bowl,
}

pub(super) fn stadium(w: &World, club: Id) -> Option<&Stadium> {
    w.club(club).and_then(|c| w.stadium(c.stadium_id))
}
pub(super) fn busy(w: &World, club: Id) -> bool {
    stadium(w, club).is_some_and(|s| s.record.venue.stand_works.is_some())
}

fn assess(w: &World, c: &Career, plan: &ChangeSet, expected: i64) -> Result<StandWorks, String> {
    let id = c.club_id;
    let s = stadium(w, id).ok_or("There is no home stadium.")?;
    if active_user_club(c) != Some(id) || s.id != plan.venue || plan.original != s.bowl() {
        return Err("The club or stadium has changed. Refresh the estate.".into());
    }
    if crate::career::extra::clubhouse::takeover_freeze(c).is_some() {
        return Err("Stadium work is paused during takeover talks.".into());
    }
    if busy(w, id)
        || c.facilities.proposals.iter().any(|p| p.kind == Kind::Stadium)
        || w.clubs.iter().filter(|a| a.stadium_id == s.id).any(|a| projects_of(c, a.id).iter().any(|p| p.kind == Kind::Stadium))
    {
        return Err("There is already work or a proposal at this ground.".into());
    }
    let a = &plan.original;
    let b = &plan.design;
    b.validate(s.limit())?;
    if a == b {
        return Err("Change at least one part of the ground.".into());
    }
    let mut cost = 0;
    let mut days = 7;
    let mut closed = [false; 4];
    let u = unit(w, id);
    for (i, (x, y)) in a.sides.iter().zip(&b.sides).enumerate() {
        let seats = i64::from(x.capacity.abs_diff(y.capacity));
        let tiers = i64::from(x.tiers.abs_diff(y.tiers));
        let roof = i64::from(x.cover.abs_diff(y.cover));
        let corner = i64::from(a.corners[i] != b.corners[i]);
        let boxes = i64::from(x.hospitality != y.hospitality);
        cost += seats * 850
            + tiers * 4 * u
            + roof * u / 50
            + corner * 2 * u
            + boxes * u
            + i64::from(x.colour != y.colour) * u / 4
            + i64::from(x.name != y.name) * 1000;
        if seats + tiers + roof + corner + boxes > 0 {
            closed[i] = true;
            days = days.max(28 + tiers * 40 + roof / 2 + (seats / 80).min(210) + corner * 21 + boxes * 14);
        }
    }
    if a.style != b.style {
        cost += 3 * u;
        days = days.max(56)
    }
    cost += i64::from(a.screens.abs_diff(b.screens)) * u / 2
        + i64::from(a.towers != b.towers) * u
        + i64::from(a.tunnel != b.tunnel) * u / 2
        + i64::from(a.dugouts != b.dugouts) * u / 4
        + i64::from(a.digital != b.digital) * u / 2;
    if cost != expected || cost <= 0 {
        return Err("The stadium quote changed. Review the costs again.".into());
    }
    Ok(StandWorks { club: id, design: b.clone(), closed, started: c.date, done: c.date.add_days(days), cost })
}

pub(super) fn commission(w: &mut World, c: &mut Career, plan: ChangeSet, expected: i64) -> Result<String, String> {
    let work = assess(w, c, &plan, expected)?;
    if w.club(c.club_id).unwrap().finances.balance < work.cost {
        return Err("The club cannot fund these works.".into());
    }
    let msg = format!("Stadium works commissioned for {}. Handover {}.", money(expected), talk::day_text(work.done));
    pay(w, c, expected);
    w.stadiums.iter_mut().find(|s| s.id == plan.venue).unwrap().record.venue.stand_works = Some(Box::new(work));
    note(c, msg.clone());
    Ok(msg)
}

pub(super) fn submit(w: &mut World, c: &mut Career, club: Id, plan: ChangeSet, expected: i64) -> Result<String, String> {
    if c.club_id != club || c.facilities.estate_request.is_some() {
        return Err("Refresh the estate or withdraw the pending proposal.".into());
    }
    if c.seat.owner {
        return commission(w, c, plan, expected);
    }
    let work = assess(w, c, &plan, expected)?;
    let layout = estate::current(w, c).layout;
    c.facilities.next_id += 1;
    c.facilities.estate_request =
        Some(estate::Request { id: c.facilities.next_id, layout, stadium: Some(plan), cost: work.cost, proposed: c.date, meeting: None });
    let when = attach_meeting(w, c).unwrap_or_else(|| "book a meeting in Board requests".into());
    let msg = format!("Stadium plan submitted for {} ({when}).", money(work.cost));
    note(c, msg.clone());
    Ok(msg)
}

pub(super) fn daily(w: &mut World, c: &mut Career) {
    for s in &mut w.stadiums {
        if s.record.venue.stand_works.as_ref().is_some_and(|a| a.done <= c.date) {
            let job = s.record.venue.stand_works.take().unwrap();
            s.install(job.design);
            if job.club == c.club_id {
                let msg = format!("{} reopens with capacity for {} spectators.", s.name, s.available());
                note(c, msg.clone());
                c.message("Club estate", "Stadium works complete", msg);
            }
        }
    }
}
