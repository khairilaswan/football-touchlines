//! Retired legends become named role variants. When a great player
//! retires, the role he made his own lives on as a custom role named after
//! him ("The Pirlo": a regista who takes more risks and roams), built from
//! the role he played and what he did best. Every club can pick it.

use crate::career::news::{self, Category};
use crate::career::Career;
use crate::model::{Id, Player, World};
use crate::tactics::roles::{role_rating, roles_for};
use crate::tactics::{CustomRole, Role, RoleTweaks};

crate::knobs! {
    KNOBS in "roles.legends", group "tactics", section "Legend roles";
    /// Ability (1 to 100) at retirement that makes a player a legend.
    pub MIN_ABILITY: u8 = 76 => [40, 100];
    /// World reputation that makes a player a legend whatever his ability now.
    pub MIN_REPUTATION: u8 = 85 => [40, 100];
    /// Most new legend roles a summer.
    pub PER_SEASON: usize = 5 => [0, 20];
    /// Most legend roles kept.
    pub MAX_KEPT: usize = 60 => [5, 300];
    /// Attribute (1 to 100) that earns a tweak to the legend's role.
    pub TRAIT_FROM: u8 = 78 => [50, 100];
}

/// The role he played most this season, else the one he suits best.
fn his_role(career: &Career, p: &Player) -> Role {
    let played = career
        .extra
        .tactics_plus
        .stats
        .players
        .get(&p.id)
        .and_then(|pr| pr.roles.iter().max_by_key(|(_, l)| l.apps).map(|(r, _)| *r))
        .filter(|r| r.in_possession());
    played.unwrap_or_else(|| roles_for(p.position).into_iter().max_by_key(|r| role_rating(p, *r)).unwrap_or(crate::tactics::roles::default_role(p.position)))
}

/// What he did best, as changes to the role.
pub fn tweaks_for(p: &Player) -> RoleTweaks {
    let a = &p.attributes;
    let from = TRAIT_FROM();
    let step = |v: u8| if v >= from.saturating_add(10) { 2 } else { 1 };
    let mut cands: Vec<(u8, &str)> = vec![
        (a.dribbling, "dribble"),
        (a.long_shots.max(a.finishing), "shoot"),
        ((u16::from(a.vision) + u16::from(a.passing)) as u8 / 2, "risk"),
        (a.work_rate, "press"),
        (a.off_ball, "runs"),
        (a.flair, "roam"),
    ];
    cands.retain(|(v, _)| *v >= from);
    cands.sort_by(|x, y| y.0.cmp(&x.0));
    let mut t = RoleTweaks::default();
    for (v, k) in cands.into_iter().take(3) {
        t.set(k, step(v));
    }
    t
}

fn is_legend(p: &Player) -> bool {
    p.ability >= MIN_ABILITY() || p.reputation.world >= MIN_REPUTATION()
}

/// Players retiring this summer: the greatest become legend roles.
pub fn retiring(world: &World, career: &mut Career, retired: &[Id]) {
    let mut greats: Vec<&Player> = retired.iter().filter_map(|id| world.player(*id)).filter(|p| is_legend(p)).collect();
    greats.sort_by_key(|p| std::cmp::Reverse((p.reputation.world, p.ability)));
    for p in greats.into_iter().take(PER_SEASON()) {
        let name = p.person.full_name();
        if career.extra.tactics_plus.legends.iter().any(|l| l.legend.as_deref() == Some(&name)) {
            continue;
        }
        let surname = p.person.last_name.clone();
        let base = his_role(career, p);
        let role = CustomRole {
            id: format!("legend-{}", p.id),
            name: format!("The {surname}"),
            base,
            tweaks: tweaks_for(p),
            note: format!("Named after {name}, who retired in {}.", career.season.year + 1),
            legend: Some(name.clone()),
        };
        let Ok(role) = role.cleaned() else { continue };
        let summary = role.summary();
        let t = &mut career.extra.tactics_plus.legends;
        t.push(role);
        let n = t.len();
        if n > MAX_KEPT() {
            t.drain(..n - MAX_KEPT());
        }
        let club = p.club_id.and_then(|c| world.club(c)).map(|c| c.short_name.clone()).unwrap_or_else(|| "the game".into());
        news::club_story(
            world,
            career,
            Category::Press,
            &format!("{name} retires: \"The {surname}\" lives on"),
            &format!(
                "{name} has played his last match for {club}. Coaches already speak of \"The {surname}\": {} Any club can now pick the role.",
                lower_first(&summary)
            ),
            if p.club_id == Some(career.club_id) { 3 } else { 2 },
        );
    }
}

fn lower_first(s: &str) -> String {
    let mut c = s.chars();
    match c.next() {
        Some(f) => f.to_lowercase().collect::<String>() + c.as_str(),
        None => String::new(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn legends_are_named_after_retired_greats() {
        let (mut world, mut career) = super::super::tests::setup();
        let best = world.players.iter_mut().max_by_key(|p| p.ability).unwrap();
        best.attributes.dribbling = 95;
        best.ability = 90;
        let id = best.id;
        let surname = best.person.last_name.clone();
        retiring(&world, &mut career, &[id]);
        let l = &career.extra.tactics_plus.legends[0];
        assert_eq!(l.name, format!("The {surname}"));
        assert_eq!(l.tweaks.dribble, 2);
        assert!(super::super::library::roles(&career).iter().any(|r| r.id == l.id));
    }
}
