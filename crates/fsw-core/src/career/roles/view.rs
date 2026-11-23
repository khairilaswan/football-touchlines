//! What the role screens show, and the one entry point for their actions.

use serde::{Deserialize, Serialize};

use crate::model::{Id, Position, World};

use super::super::market::{self, Stage};
use super::super::Career;
use super::{agent, footballer, journalist, staff, Line, PersonSeat, StaffJob, TrainingFocus};

#[derive(Debug, Clone, Serialize)]
pub struct PersonRow {
    pub id: Id,
    pub name: String,
    pub detail: String,
}

/// Who can be played at a club, for the new-career dialog.
#[derive(Debug, Clone, Serialize)]
pub struct SeatOptions {
    pub staff: Vec<(StaffJob, PersonRow)>,
    pub players: Vec<PersonRow>,
    pub agents: Vec<PersonRow>,
    pub journalists: Vec<PersonRow>,
}

pub fn seat_options(world: &World, club_id: Id) -> SeatOptions {
    let today = world.meta.current_date.unwrap_or(world.meta.start_date);
    let staff = [StaffJob::Coach, StaffJob::Scout, StaffJob::Physio, StaffJob::Analyst]
        .into_iter()
        .filter_map(|job| {
            let id = super::staff_for(world, club_id, job)?;
            let s = world.staff.iter().find(|s| s.id == id)?;
            Some((job, PersonRow { id, name: s.person.full_name(), detail: format!("reputation {}", s.reputation) }))
        })
        .collect();
    let mut players: Vec<&crate::model::Player> = world.squad(club_id).collect();
    players.sort_by(|a, b| b.ability.cmp(&a.ability).then(a.id.cmp(&b.id)));
    let players = players
        .into_iter()
        .map(|p| PersonRow {
            id: p.id,
            name: p.person.full_name(),
            detail: format!("{}, {}, ability {}", crate::talk::position_word(p.position), p.person.birth_date.age_on(today), p.ability),
        })
        .collect();
    let mut agents: Vec<(usize, PersonRow)> = world
        .agents
        .iter()
        .map(|a| {
            let n = world.players.iter().filter(|p| p.agent_id == Some(a.id)).count();
            let agency = world.agencies.iter().find(|g| g.id == a.agency_id).map(|g| g.name.clone()).unwrap_or_default();
            (n, PersonRow { id: a.id, name: a.person.full_name(), detail: format!("{agency}, {n} clients") })
        })
        .collect();
    agents.sort_by(|a, b| b.0.cmp(&a.0).then(a.1.id.cmp(&b.1.id)));
    let journalists = world
        .journalists
        .iter()
        .map(|j| {
            let outlet = world.media_outlets.iter().find(|o| o.id == j.outlet_id).map(|o| o.name.clone()).unwrap_or_default();
            PersonRow { id: j.id, name: j.person.full_name(), detail: format!("{outlet}, credibility {}", j.credibility) }
        })
        .collect();
    SeatOptions { staff, players, agents: agents.into_iter().take(40).map(|(_, r)| r).collect(), journalists }
}

#[derive(Debug, Clone, Serialize)]
pub struct PlayerRow {
    pub id: Id,
    pub name: String,
    pub position: Position,
    pub age: u32,
    pub club: String,
    pub ability: u8,
    pub wage: i64,
    pub note: String,
}

fn player_row(world: &World, career: &Career, id: Id, note: String) -> Option<PlayerRow> {
    let p = world.player(id)?;
    Some(PlayerRow {
        id,
        name: p.person.full_name(),
        position: p.position,
        age: p.person.birth_date.age_on(career.date),
        club: p.club_id.and_then(|c| world.club(c)).map(|c| c.name.clone()).unwrap_or_else(|| "Free agent".into()),
        ability: p.ability,
        wage: p.contract.as_ref().map(|c| c.wage_weekly).unwrap_or(0),
        note,
    })
}

/// An offer waiting for the player's answer on personal terms.
#[derive(Debug, Clone, Serialize)]
pub struct TermsOffer {
    pub deal_id: u32,
    pub player: String,
    pub club: String,
    pub wage: i64,
    pub years: u8,
    pub bonus: i64,
    pub note: String,
}

fn offers(world: &World, career: &Career) -> Vec<TermsOffer> {
    let mine = |pid: Id| match career.seat.person {
        Some(PersonSeat::Footballer { id }) => pid == id,
        Some(PersonSeat::Agent { id }) => world.player(pid).is_some_and(|p| p.agent_id == Some(id)),
        _ => false,
    };
    career
        .market
        .deals
        .iter()
        .filter(|d| d.open() && d.stage == Stage::PersonalTerms && d.terms.is_none() && d.ai_next.is_none() && mine(d.player_id))
        .filter_map(|d| {
            let t = d.demand.as_ref()?;
            Some(TermsOffer {
                deal_id: d.id,
                player: d.player_name.clone(),
                club: world.club(d.to).map(|c| c.name.clone()).unwrap_or_default(),
                wage: t.wage_weekly,
                years: t.years,
                bonus: t.signing_bonus,
                note: d.note.clone(),
            })
        })
        .collect()
}

#[derive(Debug, Clone, Serialize)]
pub struct InjuryRow {
    pub id: Id,
    pub name: String,
    pub days: u16,
    pub plan: staff::RecoveryPlan,
}

#[derive(Debug, Clone, Serialize)]
pub struct StaffView {
    pub job: StaffJob,
    pub training: TrainingFocus,
    pub brief: staff::ScoutBrief,
    pub finds: Vec<(PlayerRow, staff::ScoutFind)>,
    pub injuries: Vec<InjuryRow>,
    pub report: Option<staff::Report>,
    pub offer: Option<(String, i64, crate::date::Date)>,
}

#[derive(Debug, Clone, Serialize)]
pub struct FootballerView {
    pub me: Option<PlayerRow>,
    pub training: TrainingFocus,
    pub lifestyle: footballer::Lifestyle,
    pub standing: f32,
    pub agent: Option<String>,
    pub agents: Vec<PersonRow>,
    pub listed: bool,
    pub retired: bool,
    pub can_retire: bool,
}

#[derive(Debug, Clone, Serialize)]
pub struct AgentView {
    pub clients: Vec<PlayerRow>,
    pub prospects: Vec<PlayerRow>,
    pub clubs: Vec<(Id, String, u8)>,
}

#[derive(Debug, Clone, Serialize)]
pub struct JournalistView {
    pub outlet: String,
    pub beat: String,
    pub notebook: Vec<journalist::Tip>,
    pub stories: Vec<journalist::Story>,
    pub squad: Vec<PersonRow>,
    pub fired: bool,
}

#[derive(Debug, Clone, Serialize)]
pub struct RoleView {
    pub title: String,
    pub scoreboard: Vec<Line>,
    pub seasons: Vec<super::RoleSeason>,
    pub offers: Vec<TermsOffer>,
    pub staff: Option<StaffView>,
    pub footballer: Option<FootballerView>,
    pub agent: Option<AgentView>,
    pub journalist: Option<JournalistView>,
}

pub fn role_view(world: &World, career: &Career) -> RoleView {
    let mut v = RoleView {
        title: career.seat.title().to_string(),
        scoreboard: super::scoreboard(world, career),
        seasons: career.role.seasons.clone(),
        offers: offers(world, career),
        staff: None,
        footballer: None,
        agent: None,
        journalist: None,
    };
    match career.seat.person {
        Some(PersonSeat::Staff { job, .. }) => {
            let st = &career.role.staff;
            let finds = st.finds.iter().rev().take(30).filter_map(|f| Some((player_row(world, career, f.player_id, String::new())?, f.clone()))).collect();
            let injuries = world
                .squad(career.club_id)
                .filter_map(|p| {
                    let days = career.players.get(&p.id)?.injury_days;
                    (days > 0).then(|| InjuryRow { id: p.id, name: p.person.full_name(), days, plan: st.plans.get(&p.id).copied().unwrap_or_default() })
                })
                .collect();
            v.staff = Some(StaffView {
                job,
                training: st.training,
                brief: st.brief.clone(),
                finds,
                injuries,
                report: staff::report(world, career),
                offer: st.offer.as_ref().map(|o| (world.club(o.club_id).map(|c| c.name.clone()).unwrap_or_default(), o.wage_weekly, o.expires)),
            });
        }
        Some(PersonSeat::Footballer { id }) => {
            let st = &career.role.footballer;
            let p = world.player(id);
            let mut agents: Vec<PersonRow> = world
                .agents
                .iter()
                .map(|a| PersonRow { id: a.id, name: a.person.full_name(), detail: format!("negotiation {}, network {}", a.negotiation, a.network) })
                .collect();
            agents.sort_by(|a, b| a.name.cmp(&b.name));
            v.footballer = Some(FootballerView {
                me: player_row(world, career, id, String::new()),
                training: st.training,
                lifestyle: st.lifestyle,
                standing: st.standing,
                agent: p.and_then(|p| p.agent_id).and_then(|a| world.agents.iter().find(|x| x.id == a)).map(|a| a.person.full_name()),
                agents,
                listed: career.market.listed.contains(&id),
                retired: st.retired,
                can_retire: p.is_some_and(|p| world.age(&p.person) >= 30),
            });
        }
        Some(PersonSeat::Agent { id }) => {
            let st = &career.role.agent;
            let clients = agent::clients(world, id)
                .into_iter()
                .filter_map(|c| player_row(world, career, c, format!("satisfaction {:.0}", st.satisfaction.get(&c).copied().unwrap_or(60.0))))
                .collect();
            let prospects = agent::prospects(world, career, id)
                .into_iter()
                .take(20)
                .filter_map(|p| {
                    let note = match world.player(p).and_then(|p| p.agent_id) {
                        Some(_) => "has an agent".to_string(),
                        None => "no agent".to_string(),
                    };
                    player_row(world, career, p, note)
                })
                .collect();
            let mut clubs: Vec<(Id, String, u8)> = world
                .clubs
                .iter()
                .filter(|c| world.competition(c.competition_id).is_some_and(|x| x.playable))
                .map(|c| (c.id, c.name.clone(), c.tier))
                .collect();
            clubs.sort_by(|a, b| a.2.cmp(&b.2).then(a.1.cmp(&b.1)));
            v.agent = Some(AgentView { clients, prospects, clubs });
        }
        Some(PersonSeat::Journalist { id }) => {
            let st = &career.role.journalist;
            let j = world.journalists.iter().find(|j| j.id == id);
            let squad = world
                .squad(career.club_id)
                .map(|p| PersonRow { id: p.id, name: p.person.full_name(), detail: crate::talk::position_word(p.position).to_string() })
                .collect();
            v.journalist = Some(JournalistView {
                outlet: j.and_then(|j| world.media_outlets.iter().find(|o| o.id == j.outlet_id)).map(|o| o.name.clone()).unwrap_or_default(),
                beat: world.club(career.club_id).map(|c| c.name.clone()).unwrap_or_default(),
                notebook: st.notebook.iter().rev().filter(|t| !t.used).cloned().collect(),
                stories: st.stories.iter().rev().take(30).cloned().collect(),
                squad,
                fired: st.fired,
            });
        }
        None => {}
    }
    v
}

/// Everything a role screen can do.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "action", rename_all = "snake_case")]
pub enum RoleAction {
    SetTraining { focus: TrainingFocus },
    SetBrief { brief: staff::ScoutBrief },
    Recommend { player: Id },
    SetPlan { player: Id, plan: staff::RecoveryPlan },
    SetFocus { focus: staff::AnalysisFocus },
    AcceptJob,
    DeclineJob,
    SetLifestyle { lifestyle: footballer::Lifestyle },
    AskBoss { ask: footballer::BossAsk },
    ChooseAgent { agent: Option<Id> },
    Retire,
    Approach { player: Id },
    Release { player: Id },
    Pitch { player: Id, club: Id },
    AnswerTerms { deal: u32, accept: bool, wage: Option<i64> },
    Interview { player: Id },
    Publish { tip: Option<u32>, claim: Option<journalist::Claim> },
}

pub fn act(world: &mut World, career: &mut Career, action: RoleAction) -> Result<String, String> {
    if career.sacked {
        return Err("The career is over.".into());
    }
    let seat = career.seat.person.ok_or("This seat has no role actions.")?;
    use PersonSeat as S;
    use RoleAction as A;
    match (seat, action) {
        (S::Staff { .. }, A::SetTraining { focus }) => {
            career.role.staff.training = focus;
            Ok("Training focus set.".into())
        }
        (S::Footballer { .. }, A::SetTraining { focus }) => {
            career.role.footballer.training = focus;
            Ok("Your training focus is set.".into())
        }
        (S::Staff { job: StaffJob::Scout, .. }, A::SetBrief { brief }) => {
            career.role.staff.brief = brief;
            Ok("The brief has gone out to the network.".into())
        }
        (S::Staff { job: StaffJob::Scout, .. }, A::Recommend { player }) => staff::recommend(world, career, player),
        (S::Staff { job: StaffJob::Physio, .. }, A::SetPlan { player, plan }) => staff::set_plan(world, career, player, plan),
        (S::Staff { job: StaffJob::Analyst, .. }, A::SetFocus { focus }) => staff::set_focus(career, focus).map(|_| "The manager has your report.".into()),
        (S::Staff { id, job }, A::AcceptJob) => staff::accept_offer(world, career, id, job),
        (S::Staff { .. }, A::DeclineJob) => {
            career.role.staff.offer = None;
            Ok("You turned the job down.".into())
        }
        (S::Footballer { .. }, A::SetLifestyle { lifestyle }) => {
            career.role.footballer.lifestyle = lifestyle;
            Ok("Noted.".into())
        }
        (S::Footballer { id }, A::AskBoss { ask }) => footballer::ask_boss(world, career, id, ask),
        (S::Footballer { id }, A::ChooseAgent { agent }) => footballer::choose_agent(world, career, id, agent),
        (S::Footballer { id }, A::Retire) => footballer::retire(world, career, id),
        (S::Agent { id }, A::Approach { player }) => agent::approach(world, career, id, player),
        (S::Agent { id }, A::Release { player }) => agent::release(world, career, id, player),
        (S::Agent { id }, A::Pitch { player, club }) => agent::pitch(world, career, id, player, club),
        (S::Agent { .. } | S::Footballer { .. }, A::AnswerTerms { deal, accept, wage }) => market::answer_terms(world, career, deal, accept, wage),
        (S::Journalist { id }, A::Interview { player }) => journalist::interview(world, career, id, player),
        (S::Journalist { id }, A::Publish { tip, claim }) => journalist::publish(world, career, id, tip, claim),
        _ => Err("Your role cannot do that.".into()),
    }
}
