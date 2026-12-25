//! Each scout's own view of a player: his guesses at ability and potential,
//! stars against the club's side, a recommendation and how sure he is.
//! Guesses come from the truth plus noise (narrower for good judges, for
//! players he has seen a lot of, in nations he knows, and in person) plus
//! his blind spot.

use crate::model::{Id, Player, World};
use crate::rng::{hash_str, Rng};

use super::people;
use super::tune::judge;
use super::{level, nation_of, recruit, Career, Opinion, Philosophy, Rec, Tag};

fn staff<'w>(world: &'w World, id: Id) -> Option<&'w crate::model::Staff> {
    world.staff.iter().find(|s| s.id == id)
}

/// The recommendation for guesses `now` and `pot` (ability points).
pub fn recommend(world: &World, career: &Career, p: &Player, now: f64, pot: f64) -> Rec {
    let lvl = level(world, career);
    let age = world.age(&p.person);
    let value = p.value as f64 * career.market.inflation;
    let budget = world.club(career.club_id).map(|c| c.finances.transfer_budget).unwrap_or(0) as f64;
    let dear = p.club_id.is_some() && budget > 0.0 && value > budget * 1.5;
    let mut rec = if now >= lvl + 1.0 || (age <= 21 && pot >= lvl + 5.0) {
        Rec::Sign
    } else if now >= lvl - 4.0 || (age <= 23 && pot >= lvl + 1.0) {
        Rec::Consider
    } else if age <= 20 && pot >= lvl - 3.0 {
        Rec::Monitor
    } else {
        Rec::Avoid
    };
    if dear && rec == Rec::Sign {
        rec = Rec::Consider;
    }
    if career.scouting.philosophy == Philosophy::Bargain && rec == Rec::Consider && (p.club_id.is_none() || value < budget * 0.3) {
        rec = Rec::Sign;
    }
    rec
}

/// How sure a scout is, 0 to 100.
pub fn confidence(world: &World, career: &Career, scout: Option<&crate::model::Staff>, p: &Player, in_person: bool) -> u8 {
    let k = f64::from(recruit::knowledge(world, career, p));
    let (judge_a, fam) = match scout {
        Some(s) => (f64::from(s.attributes.judging_ability), f64::from(people::familiarity(world, career, s, &nation_of(world, p)))),
        None => (45.0, 40.0),
    };
    let seen = f64::from(career.scouting.seen_live.get(&p.id).copied().unwrap_or(0).min(3));
    let eye = if career.scouting.philosophy == Philosophy::Eye { 6.0 } else { 0.0 };
    (12.0 + k * 0.45 + (judge_a - 50.0) * 0.35 + fam * 0.15 + if in_person { 8.0 } else { 0.0 } + seen * 3.0 + eye).clamp(8.0, 97.0) as u8
}

/// A scout (or the network) forms a view of a player and files it.
pub fn form(world: &World, career: &mut Career, scout: Option<Id>, p: &Player, in_person: bool, tags: &[Tag]) -> Opinion {
    let s = scout.and_then(|id| staff(world, id));
    let lvl = level(world, career);
    let k = f64::from(recruit::knowledge(world, career, p));
    let (ja, jp, fam) = match s {
        Some(s) => (
            f64::from(s.attributes.judging_ability),
            f64::from(s.attributes.judging_potential),
            f64::from(people::familiarity(world, career, s, &nation_of(world, p))),
        ),
        None => (45.0, 45.0, 40.0),
    };
    // Narrower with judging, knowledge, familiarity and seeing him live.
    let mut cut = (1.0 - judge::KNOWLEDGE_CUT() * k / 100.0) * (1.0 + judge::ABROAD_WIDEN() * (1.0 - fam / 100.0));
    if in_person {
        cut *= 1.0 - judge::IN_PERSON_CUT();
    }
    let sd_a = (judge::NOISE() * (1.0 - judge::JUDGE_CUT() * (ja - 50.0)) * cut).max(0.6);
    let sd_p = (judge::POT_NOISE() * (1.0 - judge::JUDGE_CUT() * (jp - 50.0)) * cut).max(0.8);
    let week = career.date.to_days() / 7;
    let mut rng = Rng::new(career.seed ^ hash_str(&format!("opinion-{}-{}-{week}", scout.unwrap_or(0), p.id)));
    let bias = s.and_then(people::bias);
    let (lean_a, lean_p) = match (bias, s) {
        (Some(b), Some(s)) => b.lean(world, s, p),
        _ => (0.0, 0.0),
    };
    let age = world.age(&p.person);
    let true_pot = if age >= 29 { f64::from(p.ability) } else { f64::from(p.hidden.potential.max(p.ability)) };
    let ability = (f64::from(p.ability) + rng.normal(0.0, sd_a) + lean_a).clamp(1.0, 99.0);
    let potential = (true_pot + rng.normal(0.0, sd_p) + lean_p).clamp(ability, 99.0);
    let now = recruit::stars(ability, lvl);
    let later = recruit::stars(potential, lvl);
    let rec = recommend(world, career, p, ability, potential);
    let conf = confidence(world, career, s, p, in_person);
    let by = s.map(|s| s.person.full_name()).unwrap_or_else(|| "Scouting network".into());
    let note = note_for(world, p, rec, ability, potential, lvl, in_person, k);
    let mut tags = tags.to_vec();
    if in_person && !tags.contains(&Tag::InPerson) {
        tags.push(Tag::InPerson);
    }
    let o = Opinion {
        player: p.id,
        scout,
        by,
        date: career.date,
        ability: ability.round() as u8,
        potential: potential.round() as u8,
        now,
        later,
        rec,
        confidence: conf,
        bias: bias.filter(|_| lean_a != 0.0 || lean_p != 0.0),
        in_person,
        tags,
        note,
    };
    file(career, o.clone());
    if rec != Rec::Avoid || k >= 50.0 {
        people::note_call(career, scout, p, rec);
    }
    o
}

/// Keeps one opinion per scout and player (the latest), merging tags.
pub(crate) fn file(career: &mut Career, mut o: Opinion) {
    let ops = &mut career.scouting.opinions;
    if let Some(i) = ops.iter().position(|x| x.player == o.player && x.scout == o.scout && x.by == o.by) {
        for t in &ops[i].tags {
            if !o.tags.contains(t) {
                o.tags.push(*t);
            }
        }
        o.in_person |= ops[i].in_person;
        ops.remove(i);
    }
    ops.push(o);
    let max = judge::MAX_OPINIONS();
    if ops.len() > max {
        let keep = career.market.shortlist.clone();
        let mut excess = ops.len() - max;
        ops.retain(|x| {
            if excess > 0 && !keep.contains(&x.player) {
                excess -= 1;
                false
            } else {
                true
            }
        });
    }
}

fn note_for(world: &World, p: &Player, rec: Rec, ability: f64, potential: f64, lvl: f64, in_person: bool, knowledge: f64) -> String {
    let first = &p.person.first_name;
    let age = world.age(&p.person);
    let seen = if in_person { "Saw him live. " } else { "" };
    let line = match rec {
        Rec::Sign if ability >= lvl + 4.0 => format!("{first} would walk into our side. Go and get him."),
        Rec::Sign if ability >= lvl => format!("{first} is ready for us now and I'd move quickly."),
        Rec::Sign => format!("{first} is raw, but at {age} he could become a top player for us. Sign him before someone else does."),
        Rec::Consider if potential >= lvl + 3.0 && age <= 23 => format!("{first} isn't quite there yet, but he has a lot of growing to do."),
        Rec::Consider => format!("{first} could do a job for us. Worth a closer look at the right price."),
        Rec::Monitor => format!("{first} is one for the future. Keep an eye on him."),
        Rec::Avoid => format!("{first} isn't at our level. I wouldn't spend the money."),
    };
    let curve_hint = if knowledge >= f64::from(recruit::POTENTIAL_SHOWS()) {
        match p.hidden.development_curve.effective(p.id) {
            crate::model::DevelopmentCurve::EarlyBloomer if age <= 24 => " Looks mature already and may be close to his ceiling.",
            crate::model::DevelopmentCurve::LateBloomer if age <= 25 => " Raw in spells, but his best years may still be ahead of him.",
            crate::model::DevelopmentCurve::Longevity if age >= 24 => " Keeps himself in great shape — looks built to last well into his thirties.",
            _ => "",
        }
    } else {
        ""
    };
    format!("{seen}{line}{curve_hint}")
}

/// All opinions on a player, most confident first.
pub fn of(career: &Career, player: Id) -> Vec<&Opinion> {
    let mut v: Vec<&Opinion> = career.scouting.opinions.iter().filter(|o| o.player == player).collect();
    v.sort_by(|a, b| b.confidence.cmp(&a.confidence).then(b.date.cmp(&a.date)));
    v
}

/// The view the report leads with: the scout the player chose to believe,
/// else the most confident.
pub fn headline(career: &Career, player: Id) -> Option<&Opinion> {
    let all = of(career, player);
    if let Some(&s) = career.scouting.trusted.get(&player) {
        if let Some(o) = all.iter().find(|o| o.scout == Some(s)) {
            return Some(o);
        }
    }
    all.into_iter().next()
}

/// Whether the scouts disagree about a player.
pub fn disagree(career: &Career, player: Id) -> bool {
    let all = of(career, player);
    let (lo, hi) = all.iter().fold((10u8, 0u8), |(lo, hi), o| (lo.min(o.later.max(o.now)), hi.max(o.later.max(o.now))));
    all.len() >= 2
        && (hi.saturating_sub(lo) >= judge::DISAGREE() || all.iter().any(|o| o.rec != all[0].rec && (o.rec == Rec::Avoid || all[0].rec == Rec::Avoid)))
}

/// The player chooses whose report to believe.
pub fn trust(career: &mut Career, player: Id, scout: Id) -> Result<(), String> {
    super::can_act(career)?;
    if !career.scouting.opinions.iter().any(|o| o.player == player && o.scout == Some(scout)) {
        return Err("that scout has not reported on him".into());
    }
    career.scouting.trusted.insert(player, scout);
    Ok(())
}
