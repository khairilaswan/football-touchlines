//! The club's role library (custom roles and legend roles), share codes for
//! tactics and roles, and the one-click left- and right-heavy versions.

use serde::{Deserialize, Serialize};

use crate::career::Career;
use crate::tactics::share::{self, Kind};
use crate::tactics::variants::{self, Side};
use crate::tactics::{CustomRole, SavedTactic, Tactic};

/// Every role the club can pick: its own, then the legends.
pub fn roles(career: &Career) -> Vec<CustomRole> {
    let t = &career.extra.tactics_plus;
    t.roles.iter().chain(t.legends.iter()).cloned().collect()
}

fn find<'a>(career: &'a Career, id: &str) -> Option<&'a CustomRole> {
    let t = &career.extra.tactics_plus;
    t.roles.iter().chain(t.legends.iter()).find(|r| r.id == id)
}

fn unique_name(career: &Career, name: &str, except: &str) -> String {
    let taken = |n: &str| career.extra.tactics_plus.roles.iter().any(|r| r.name == n && r.id != except);
    if !taken(name) {
        return name.to_string();
    }
    (2..).map(|i| format!("{name} ({i})")).find(|n| !taken(n)).unwrap()
}

/// Adds a role to the library, or changes one already there (same id).
pub fn save_role(career: &mut Career, role: CustomRole) -> Result<CustomRole, String> {
    let mut role = role.cleaned()?;
    if career.extra.tactics_plus.legends.iter().any(|l| l.id == role.id) {
        // Editing a legend makes a copy of it in the club's own library.
        role.id = String::new();
        role.legend = None;
    }
    role.name = unique_name(career, &role.name, &role.id);
    let t = &mut career.extra.tactics_plus;
    if let Some(r) = t.roles.iter_mut().find(|r| !role.id.is_empty() && r.id == role.id) {
        *r = role.clone();
    } else {
        if t.roles.len() >= crate::tactics::custom::MAX_LIBRARY() {
            return Err(format!("The library holds {} roles; delete one first.", crate::tactics::custom::MAX_LIBRARY()));
        }
        t.next_id += 1;
        role.id = format!("c{}", t.next_id);
        t.roles.push(role.clone());
    }
    refresh_tactic(career, &role);
    Ok(role)
}

/// Slots that use a changed role pick up the change.
fn refresh_tactic(career: &mut Career, role: &CustomRole) {
    let club = career.club_id;
    if let Some(cs) = career.clubs.get_mut(&club) {
        for p in cs.tactic.plans.iter_mut() {
            if p.custom.as_ref().is_some_and(|c| c.id == role.id) {
                if p.role == role.base {
                    p.custom = Some(role.clone());
                } else {
                    p.custom = None;
                }
            }
        }
    }
}

pub fn delete_role(career: &mut Career, id: &str) -> Result<Vec<CustomRole>, String> {
    let t = &mut career.extra.tactics_plus;
    let before = t.roles.len();
    t.roles.retain(|r| r.id != id);
    if t.roles.len() == before {
        return Err("Legend roles stay in the game; only your own roles can be deleted.".into());
    }
    // Slots keep playing the role it was built on.
    let club = career.club_id;
    if let Some(cs) = career.clubs.get_mut(&club) {
        for p in cs.tactic.plans.iter_mut() {
            if p.custom.as_ref().is_some_and(|c| c.id == id) {
                p.custom = None;
            }
        }
    }
    Ok(roles(career))
}

/// Copies a legend role into the club's own library to edit it.
pub fn copy_legend(career: &mut Career, id: &str) -> Result<String, String> {
    let l = career.extra.tactics_plus.legends.iter().find(|r| r.id == id).cloned().ok_or("There is no legend role of that name.")?;
    let name = l.name.clone();
    save_role(career, CustomRole { id: String::new(), legend: None, ..l })?;
    Ok(format!("{name} is in your role library."))
}

/// A role as a share code.
pub fn role_code(career: &Career, id: &str) -> Result<String, String> {
    let r = find(career, id).ok_or("There is no role of that name.")?;
    let mut r = r.clone();
    r.id = String::new();
    share::encode(Kind::Role, &r)
}

/// Adds a role from a share code to the library.
pub fn import_role(career: &mut Career, code: &str) -> Result<CustomRole, String> {
    let r: CustomRole = share::decode(code, Kind::Role)?;
    save_role(career, CustomRole { id: String::new(), legend: None, ..r })
}

/// What a share code holds.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Shared {
    pub name: String,
    pub tactic: Tactic,
}

/// What a pasted code holds, before it is used.
#[derive(Debug, Clone, Serialize)]
pub struct Peek {
    pub kind: String,
    pub name: String,
    pub summary: String,
}

/// The club's tactic as a share code (the line-up and takers stay at home).
pub fn tactic_code(career: &Career, name: &str) -> Result<String, String> {
    let cs = career.clubs.get(&career.club_id).ok_or("no club")?;
    let name = if name.trim().is_empty() { "Shared tactic".to_string() } else { name.trim().chars().take(40).collect() };
    share::encode(Kind::Tactic, &Shared { name, tactic: crate::career::tactics_lab::shareable(&cs.tactic) })
}

pub fn peek_code(code: &str) -> Result<Peek, String> {
    match share::kind_of(code) {
        Some(Kind::Tactic) => {
            let s: Shared = share::decode(code, Kind::Tactic)?;
            let t = s.tactic.validated()?;
            let i = &t.instructions;
            Ok(Peek {
                kind: "tactic".into(),
                name: s.name,
                summary: format!(
                    "{}{}: mentality {}, pressing {}, tempo {}, width {}.",
                    t.formation,
                    t.oop_formation.as_ref().map(|o| format!(" ({o} without the ball)")).unwrap_or_default(),
                    i.mentality,
                    i.pressing,
                    i.tempo,
                    i.width
                ),
            })
        }
        Some(Kind::Role) => {
            let r: CustomRole = share::decode(code, Kind::Role)?;
            let r = r.cleaned()?;
            Ok(Peek { kind: "role".into(), summary: r.summary(), name: r.name })
        }
        None => Err("That is not a share code. A code starts with FSW and has two dashes.".into()),
    }
}

/// Uses a tactic from a share code: as the club's tactic (the line-up and
/// takers are kept), or saved under its name.
pub fn import_tactic_code(career: &mut Career, code: &str, save: bool) -> Result<String, String> {
    if !career.seat.manager {
        return Err("Only the manager sets tactics.".into());
    }
    let s: Shared = share::decode(code, Kind::Tactic)?;
    let club = career.club_id;
    let cs = career.clubs.get_mut(&club).ok_or("no club")?;
    let mut t = crate::career::tactics_lab::shareable(&s.tactic.validated()?);
    if save {
        let name: String = s.name.trim().chars().take(40).collect();
        let full = cs.saved_tactics.len() >= crate::tactics::MAX_SAVED();
        match cs.saved_tactics.iter_mut().find(|x| x.name == name) {
            Some(x) => x.tactic = t,
            None if full => return Err(format!("Only {} tactics can be kept; delete one first.", crate::tactics::MAX_SAVED())),
            None => cs.saved_tactics.push(SavedTactic { name: name.clone(), tactic: t }),
        }
        return Ok(format!("Saved as \"{name}\"."));
    }
    let keep = cs.tactic.clone();
    t.lineup = keep.lineup;
    t.bench = keep.bench;
    t.auto_select = keep.auto_select;
    t.takers = keep.takers;
    cs.tactic = t.validated()?;
    Ok(format!("Now playing \"{}\".", s.name))
}

/// The club's tactic leaning left or right: applied now, or saved as a
/// new tactic to switch to during a match.
pub fn lean(career: &mut Career, side: &str, save: bool) -> Result<String, String> {
    if !career.seat.manager {
        return Err("Only the manager sets tactics.".into());
    }
    let side = match side {
        "left" => Side::Left,
        "right" => Side::Right,
        _ => return Err("Choose left or right.".into()),
    };
    let club = career.club_id;
    let cs = career.clubs.get_mut(&club).ok_or("no club")?;
    let mut t = variants::lean(&cs.tactic, side).validated()?;
    if save {
        let name = variants::name(&cs.tactic.formation, side);
        t.lineup.clear();
        t.bench.clear();
        t.auto_select = true;
        let full = cs.saved_tactics.len() >= crate::tactics::MAX_SAVED();
        match cs.saved_tactics.iter_mut().find(|x| x.name == name) {
            Some(x) => x.tactic = t,
            None if full => return Err(format!("Only {} tactics can be kept; delete one first.", crate::tactics::MAX_SAVED())),
            None => cs.saved_tactics.push(SavedTactic { name: name.clone(), tactic: t }),
        }
        return Ok(format!("Saved as \"{name}\": switch to it from the tactic list or during a match."));
    }
    cs.tactic = t;
    Ok(format!("The tactic now leans {}.", if side == Side::Left { "left" } else { "right" }))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tactics::{Role, RoleTweaks};

    #[test]
    fn roles_save_share_and_import() {
        let (_, mut c) = super::super::tests::setup();
        let r = CustomRole {
            id: String::new(),
            name: "Shadow ten".into(),
            base: Role::Mezzala,
            tweaks: RoleTweaks { runs: 2, ..Default::default() },
            note: String::new(),
            legend: None,
        };
        let saved = save_role(&mut c, r.clone()).unwrap();
        assert_eq!(saved.id, "c1");
        let code = role_code(&c, "c1").unwrap();
        let again = import_role(&mut c, &code).unwrap();
        assert_eq!(again.name, "Shadow ten (2)");
        assert_eq!(again.tweaks, saved.tweaks);
        assert_eq!(peek_code(&code).unwrap().kind, "role");
        delete_role(&mut c, "c1").unwrap();
        assert_eq!(roles(&c).len(), 1);
    }
}
