//! The card shown when the pointer rests on a name anywhere in the game: a
//! player, a member of staff or the board, an owner, an agent, a reporter, a
//! referee, a club or a nation. One builder for all of them, so every hover
//! card looks the same.

use serde::Serialize;

use super::mentions::MentionKind;
use super::{club_of, name, position_word, relations, role_text, Who};
use crate::career::{market, view::KitView, Career};
use crate::model::{Appearance, Id, SquadRole, World};

#[derive(Debug, Clone, Serialize)]
pub struct EntityCard {
    pub kind: MentionKind,
    pub id: Id,
    pub code: Option<String>,
    pub title: String,
    pub subtitle: String,
    /// The club whose colours frame the card (the club itself, or where the person works).
    pub kit: Option<KitView>,
    pub club_id: Option<Id>,
    pub club: Option<String>,
    /// A person's face.
    pub look: Option<Appearance>,
    /// Short facts: ("Age", "27").
    pub facts: Vec<(String, String)>,
    /// Labels such as "Captain", "Injured", "Your club".
    pub badges: Vec<String>,
    pub mood: Option<i8>,
    pub trust: Option<i32>,
    pub respect: Option<i32>,
    /// True when the card is about someone at the player's club.
    pub ours: bool,
    /// Whether the person can be talked to from the card.
    pub can_talk: bool,
}

fn who_of(kind: MentionKind, id: Id) -> Option<Who> {
    Some(match kind {
        MentionKind::Player => Who::Player(id),
        MentionKind::Staff => Who::Staff(id),
        MentionKind::Owner => Who::Owner(id),
        MentionKind::Agent => Who::Agent(id),
        MentionKind::Journalist => Who::Journalist(id),
        MentionKind::Referee => Who::Referee(id),
        _ => return None,
    })
}

fn cap(s: &str) -> String {
    let mut c = s.chars();
    match c.next() {
        Some(f) => f.to_uppercase().collect::<String>() + c.as_str(),
        None => String::new(),
    }
}

fn place_in_league(career: &Career, world: &World, club: Id) -> Option<String> {
    let c = world.club(club)?;
    let table = career.table(c.competition_id);
    let pos = table.iter().position(|r| r.club_id == club)?;
    let row = &table[pos];
    if row.played == 0 {
        return None;
    }
    let n = pos + 1;
    let suffix = match (n % 10, n % 100) {
        (1, x) if x != 11 => "st",
        (2, x) if x != 12 => "nd",
        (3, x) if x != 13 => "rd",
        _ => "th",
    };
    Some(format!("{n}{suffix}, {} pts from {}", row.points, row.played))
}

/// Builds the card. `code` is used for nations.
pub fn card(world: &World, career: &Career, kind: MentionKind, id: Id, code: Option<&str>) -> Option<EntityCard> {
    let mut c = EntityCard {
        kind,
        id,
        code: code.map(str::to_string),
        title: String::new(),
        subtitle: String::new(),
        kit: None,
        club_id: None,
        club: None,
        look: None,
        facts: Vec::new(),
        badges: Vec::new(),
        mood: None,
        trust: None,
        respect: None,
        ours: false,
        can_talk: false,
    };
    let fact = |c: &mut EntityCard, k: &str, v: String| {
        if !v.is_empty() {
            c.facts.push((k.to_string(), v));
        }
    };
    match kind {
        MentionKind::Club => {
            let club = world.club(id)?;
            c.title = club.name.clone();
            let comp = world.competition(club.competition_id).map(|x| x.name.clone()).unwrap_or_default();
            c.subtitle = if comp.is_empty() { club.town.clone() } else { format!("{comp} · {}", club.town) };
            c.kit = Some(crate::career::view::kit(world, id, false));
            c.club_id = Some(id);
            c.ours = id == career.club_id;
            if c.ours {
                c.badges.push("Your club".into());
            }
            if world.club(career.club_id).is_some_and(|me| me.rival_ids.contains(&id)) {
                c.badges.push("Rival".into());
            }
            fact(&mut c, "League", place_in_league(career, world, id).unwrap_or_default());
            let manager = world.club_staff(id).find(|s| s.role == crate::model::StaffRole::Manager).map(|s| s.person.full_name());
            let manager = if c.ours && career.seat.manager { career.profile.name().or(manager) } else { manager };
            fact(&mut c, "Manager", manager.unwrap_or_default());
            fact(&mut c, "Stadium", world.stadium(club.stadium_id).map(|s| format!("{} ({})", s.name, s.capacity)).unwrap_or_default());
            fact(&mut c, "Nickname", club.nickname.clone());
            fact(&mut c, "Reputation", format!("{} / 100", club.reputation));
        }
        MentionKind::Nation => {
            let code = code?;
            let n = world.nations.iter().find(|n| n.code == code)?;
            c.title = n.name.clone();
            c.subtitle = "Nation".into();
            let leagues: Vec<String> = world.competitions.iter().filter(|x| x.nation == n.code && x.playable).map(|x| x.name.clone()).collect();
            let clubs = world.clubs.iter().filter(|x| x.nation == n.code).count();
            fact(&mut c, "Leagues", leagues.join(", "));
            if clubs > 0 {
                fact(&mut c, "Clubs", clubs.to_string());
            }
            let ours = world.squad(career.club_id).filter(|p| p.person.nationality == n.code).count();
            if ours > 0 {
                fact(&mut c, "In your squad", ours.to_string());
            }
            if world.club(career.club_id).is_some_and(|x| x.nation == n.code) {
                c.badges.push("Home nation".into());
            }
        }
        MentionKind::Competition => {
            let comp = world.competition(id)?;
            c.title = comp.name.clone();
            c.subtitle = "Competition".into();
            let teams = career.season.leagues.get(&id).map(|v| v.len()).unwrap_or(0);
            if teams > 0 {
                fact(&mut c, "Clubs", teams.to_string());
            }
        }
        _ => {
            let who = who_of(kind, id)?;
            c.title = name(world, career, who);
            c.subtitle = cap(&role_text(world, career, who));
            let club = club_of(world, career, who);
            c.club_id = club;
            c.club = club.and_then(|i| world.club(i)).map(|x| x.name.clone());
            c.kit = club.map(|i| crate::career::view::kit(world, i, false));
            c.ours = club == Some(career.club_id);
            let rel = relations::get(world, career, who, Who::User);
            c.trust = Some(i32::from(rel.trust));
            c.respect = Some(i32::from(rel.respect));
            c.can_talk = c.ours || matches!(who, Who::Agent(_));
            match who {
                Who::Player(pid) => {
                    let p = world.player(pid)?;
                    c.look = Some(p.appearance.clone());
                    c.subtitle = format!("{} · {}", cap(position_word(p.position)), c.club.clone().unwrap_or_else(|| "No club".into()));
                    fact(&mut c, "Age", world.age(&p.person).to_string());
                    fact(
                        &mut c,
                        "Nationality",
                        world.nations.iter().find(|n| n.code == p.person.nationality).map(|n| n.name.clone()).unwrap_or(p.person.nationality.clone()),
                    );
                    fact(&mut c, "Value", market::money(p.value));
                    if let Some(ct) = &p.contract {
                        fact(&mut c, "Contract", format!("{} a week to {}", market::money(ct.wage_weekly), ct.expires.year));
                    }
                    if c.ours {
                        c.mood = Some(career.talk.mood(pid));
                        if let Some(st) = career.players.get(&pid) {
                            if st.apps > 0 {
                                fact(&mut c, "Season", format!("{} games, {} goals, {:.1} avg", st.apps, st.goals, st.rating_sum / f32::from(st.apps)));
                            }
                            if st.injury_days > 0 {
                                c.badges.push(format!("Injured, {} days", st.injury_days));
                            }
                            fact(&mut c, "Fitness", format!("{}%", (st.condition * 100.0).round()));
                        }
                        let (cap_id, vice, third) = crate::career::extra::captaincy::leaders(world, career);
                        if cap_id == Some(pid) {
                            c.badges.push("Captain".into());
                        } else if vice == Some(pid) {
                            c.badges.push("Vice-captain".into());
                        } else if third == Some(pid) {
                            c.badges.push("Third captain".into());
                        }
                        if p.squad == SquadRole::Youth {
                            c.badges.push("Academy".into());
                        }
                    }
                    if p.loan.is_some() {
                        c.badges.push("On loan".into());
                    }
                }
                Who::Staff(sid) => {
                    let s = world.staff.iter().find(|s| s.id == sid)?;
                    c.look = Some(s.appearance.clone());
                    fact(&mut c, "Age", world.age(&s.person).to_string());
                    if s.role.is_board() {
                        c.badges.push("Board".into());
                    } else {
                        fact(&mut c, "Rating", format!("{} / 100", crate::career::recruit::role_rating(s.role, &s.attributes)));
                    }
                }
                Who::Owner(oid) => {
                    let o = world.owner(oid)?;
                    c.look = Some(o.appearance.clone());
                    fact(&mut c, "Age", world.age(&o.person).to_string());
                    fact(&mut c, "Wealth", market::money(o.wealth));
                }
                Who::Agent(aid) => {
                    let clients = world.players.iter().filter(|p| p.agent_id == Some(aid)).count();
                    fact(&mut c, "Clients", clients.to_string());
                    let ours = world.squad(career.club_id).filter(|p| p.agent_id == Some(aid)).count();
                    if ours > 0 {
                        fact(&mut c, "At your club", ours.to_string());
                    }
                }
                _ => {}
            }
        }
    }
    Some(c)
}
