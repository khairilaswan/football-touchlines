//! The journalist seat: the news cycle. Sources pass on tips (true or not),
//! interviews dig for more, and every story published is checked against
//! what is really happening in the world. True stories build credibility
//! and scoops; false ones sell papers until they are exposed.

use serde::{Deserialize, Serialize};

use crate::date::Date;
use crate::model::{Id, World};
use crate::rng::{hash_str, Rng};

use super::super::market::Stage;
use super::super::Career;
use super::Line;

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Claim {
    /// `club` want to sign `player`.
    Interest { player: Id, club: Id },
    /// `player` wants to leave his club.
    WantsOut { player: Id },
    /// `player` is injured.
    Injured { player: Id },
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Tip {
    pub id: u32,
    pub date: Date,
    pub claim: Claim,
    pub text: String,
    /// Where it came from: a source, an interview, or the reporter's own idea.
    pub source: String,
    pub used: bool,
    /// How many separate sources have said it. Two or more rarely lie.
    #[serde(default = "one")]
    pub sources: u8,
}

fn one() -> u8 {
    1
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Story {
    pub date: Date,
    pub claim: Claim,
    pub headline: String,
    /// Whether it was true when published (hidden from the reporter).
    pub true_then: bool,
    pub confirmed: bool,
    pub exposed: bool,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
pub struct JournalistState {
    pub notebook: Vec<Tip>,
    pub stories: Vec<Story>,
    /// Readers per story, roughly.
    pub readership: i64,
    pub credibility: f32,
    pub scoops: u32,
    pub season_stories: u32,
    pub next_tip: u32,
    /// Last interview day per person, so sources are not pestered.
    #[serde(default)]
    pub interviewed: Vec<(Id, Date)>,
    pub fired: bool,
}

fn journalist(world: &World, id: Id) -> Option<&crate::model::Journalist> {
    world.journalists.iter().find(|j| j.id == id)
}

fn name(world: &World, p: Id) -> String {
    world.player(p).map(|p| p.person.full_name()).unwrap_or_else(|| "a player".into())
}

fn club(world: &World, c: Id) -> String {
    world.club(c).map(|c| c.name.clone()).unwrap_or_else(|| "a club".into())
}

pub fn describe(world: &World, claim: Claim) -> String {
    match claim {
        Claim::Interest { player, club: c } => format!("{} want {}", club(world, c), name(world, player)),
        Claim::WantsOut { player } => {
            format!("{} wants out of {}", name(world, player), world.player(player).and_then(|p| p.club_id).map(|c| club(world, c)).unwrap_or_default())
        }
        Claim::Injured { player } => format!("{} is injured", name(world, player)),
    }
}

/// Whether a claim is true in the world right now.
pub fn is_true(world: &World, career: &Career, claim: Claim) -> bool {
    match claim {
        Claim::Interest { player, club: c } => career.market.deals.iter().any(|d| d.player_id == player && d.to == c && d.open()),
        Claim::WantsOut { player } => world.player(player).is_some() && (career.market.listed.contains(&player) || career.talk.mood(player) < -30),
        Claim::Injured { player } => career.players.get(&player).is_some_and(|s| s.injury_days > 0),
    }
}

pub(crate) fn start(world: &World, career: &mut Career, id: Id) {
    let j = journalist(world, id);
    career.role.journalist.credibility = j.map(|j| f32::from(j.credibility)).unwrap_or(50.0);
    let outlet = j.and_then(|j| world.media_outlets.iter().find(|o| o.id == j.outlet_id)).map(|o| o.name.clone()).unwrap_or_default();
    let beat = club(world, career.club_id);
    career.message(
        "Editor",
        "Welcome to the desk",
        format!(
            "You write for {outlet} and cover {beat}. Sources send tips every week; interview people for more. Publish what you trust. A true story builds your name; a false one sells, until someone proves it wrong. Fall below 10 credibility and you are finished here."
        ),
    );
}

fn add_tip(career: &mut Career, world: &World, claim: Claim, source: &str) {
    if let Some(t) = career.role.journalist.notebook.iter_mut().find(|t| t.claim == claim && !t.used) {
        t.sources = t.sources.saturating_add(1);
        return;
    }
    let st = &mut career.role.journalist;
    st.next_tip += 1;
    let id = st.next_tip;
    let text = describe(world, claim);
    st.notebook.push(Tip { id, date: career.date, claim, text, source: source.into(), used: false, sources: if source == "A source" { 1 } else { 2 } });
    if st.notebook.len() > 50 {
        let n = st.notebook.len() - 50;
        st.notebook.drain(0..n);
    }
}

/// A tip from what is really happening, or (with poorer sources) a false one.
fn source_tip(world: &World, career: &Career, contacts: u8, rng: &mut Rng) -> Option<Claim> {
    let beat = career.club_id;
    if rng.chance(f64::from(100 - contacts.min(99)) / 250.0) {
        // Bad information: a plausible-sounding move that is not happening.
        let squad: Vec<Id> = world.squad(beat).map(|p| p.id).collect();
        let clubs: Vec<Id> = world.clubs.iter().filter(|c| c.id != beat).map(|c| c.id).collect();
        if squad.is_empty() || clubs.is_empty() {
            return None;
        }
        return Some(Claim::Interest { player: *rng.pick(&squad), club: *rng.pick(&clubs) });
    }
    let mut true_claims: Vec<Claim> = career
        .market
        .deals
        .iter()
        .filter(|d| d.open() && matches!(d.stage, Stage::ClubTalks | Stage::PersonalTerms | Stage::AwaitingUser) && (d.to == beat || d.from == Some(beat)))
        .map(|d| Claim::Interest { player: d.player_id, club: d.to })
        .collect();
    for p in world.squad(beat) {
        if career.market.listed.contains(&p.id) {
            true_claims.push(Claim::WantsOut { player: p.id });
        }
        if career.players.get(&p.id).is_some_and(|s| s.injury_days > 10) {
            true_claims.push(Claim::Injured { player: p.id });
        }
    }
    if true_claims.is_empty() {
        return None;
    }
    Some(*rng.pick(&true_claims))
}

pub(crate) fn daily(world: &mut World, career: &mut Career, id: Id, weekly: bool) {
    if !weekly || career.role.journalist.fired {
        return;
    }
    let contacts = journalist(world, id).map(|j| j.contacts).unwrap_or(50);
    let mut rng = Rng::new(career.seed ^ hash_str(&format!("tips-{}", career.date)));
    let n = 1 + usize::from(contacts >= 60) + usize::from(rng.chance(0.3));
    let mut got = 0;
    for _ in 0..n {
        if let Some(c) = source_tip(world, career, contacts, &mut rng) {
            add_tip(career, world, c, "A source");
            got += 1;
        }
    }
    if got > 0 {
        career.message("Notebook", "New tips", format!("{got} new tip(s) from your sources this week."));
    }
    // Stories catch up with the truth.
    let today = career.date;
    let mut exposed = 0;
    let mut confirmed = 0;
    for i in 0..career.role.journalist.stories.len() {
        let s = career.role.journalist.stories[i].clone();
        if s.confirmed || s.exposed {
            continue;
        }
        let now_true = match s.claim {
            Claim::Interest { player, club: c } => world.player(player).is_some_and(|p| p.club_id == Some(c)),
            _ => is_true(world, career, s.claim),
        };
        let story = &mut career.role.journalist.stories[i];
        if now_true && matches!(s.claim, Claim::Interest { .. }) {
            story.confirmed = true;
            confirmed += 1;
        } else if !s.true_then && rng.chance(0.2) {
            story.exposed = true;
            exposed += 1;
        } else if s.true_then && s.date.days_until(today) > 60 {
            // True at the time and never denied: it stands.
            story.confirmed = true;
        }
    }
    let st = &mut career.role.journalist;
    st.scoops += confirmed;
    st.credibility = (st.credibility + confirmed as f32 * 3.0 - exposed as f32 * 6.0).clamp(0.0, 100.0);
    if confirmed > 0 {
        career.message("Editor", "Scoop confirmed", format!("{confirmed} of your stories came true this week. Good work."));
    }
    if exposed > 0 {
        career.message("Editor", "Story exposed", format!("{exposed} of your stories has been shown to be false. Readers notice."));
    }
    let cred = career.role.journalist.credibility.round().clamp(1.0, 99.0) as u8;
    if let Some(j) = world.journalists.iter_mut().find(|j| j.id == id) {
        j.credibility = cred;
    }
    if career.role.journalist.credibility <= 10.0 {
        career.role.journalist.fired = true;
        career.sacked = true;
        career.message("Editor", "Clear your desk", "Nobody believes a word you write any more. You are fired.".into());
    }
}

/// Talks to a player at the beat club. Better credibility opens more doors.
pub fn interview(world: &mut World, career: &mut Career, id: Id, player_id: Id) -> Result<String, String> {
    if career.role.journalist.fired {
        return Err("You no longer have a press pass.".into());
    }
    let p = world.player(player_id).ok_or("unknown player")?.clone();
    if p.club_id != Some(career.club_id) {
        return Err("You only have access to the club you cover.".into());
    }
    let today = career.date;
    if career.role.journalist.interviewed.iter().any(|(who, d)| *who == player_id && d.days_until(today) < 30) {
        return Err(format!("{} spoke to you recently and will not again yet.", p.person.full_name()));
    }
    career.role.journalist.interviewed.retain(|(_, d)| d.days_until(today) < 30);
    career.role.journalist.interviewed.push((player_id, today));
    let writing = journalist(world, id).map(|j| f64::from(j.writing)).unwrap_or(50.0);
    let mut rng = Rng::new(career.seed ^ hash_str(&format!("interview-{player_id}-{today}")));
    let open = f64::from(career.role.journalist.credibility) / 150.0 + writing / 400.0;
    let name = p.person.full_name();
    if !rng.chance(open.clamp(0.1, 0.85)) {
        return Ok(format!("{name} gave you nothing but clichés."));
    }
    let claims: Vec<Claim> = [
        career.market.deals.iter().find(|d| d.open() && d.player_id == player_id).map(|d| Claim::Interest { player: player_id, club: d.to }),
        (career.market.listed.contains(&player_id) || career.talk.mood(player_id) < -20).then_some(Claim::WantsOut { player: player_id }),
    ]
    .into_iter()
    .flatten()
    .collect();
    match claims.first() {
        Some(c) => {
            add_tip(career, world, *c, &format!("Interview with {name}"));
            Ok(format!("{name} let something slip: {}. It is in your notebook.", describe(world, *c)))
        }
        None => Ok(format!("{name} was friendly, but there is no story there.")),
    }
}

/// Publishes a story from a tip, or (with `claim`) one of the reporter's
/// own. Readers come for a big name or a big move.
pub fn publish(world: &World, career: &mut Career, id: Id, tip: Option<u32>, claim: Option<Claim>) -> Result<String, String> {
    if career.role.journalist.fired {
        return Err("You have been fired.".into());
    }
    let claim = match (tip, claim) {
        (Some(t), _) => {
            let tip = career.role.journalist.notebook.iter_mut().find(|x| x.id == t && !x.used).ok_or("That tip has gone.")?;
            tip.used = true;
            tip.claim
        }
        (None, Some(c)) => c,
        _ => return Err("Nothing to publish.".into()),
    };
    if career.role.journalist.stories.iter().any(|s| s.claim == claim && !s.exposed) {
        return Err("You have already run that story.".into());
    }
    let true_then = is_true(world, career, claim);
    let reach = journalist(world, id)
        .and_then(|j| world.media_outlets.iter().find(|o| o.id == j.outlet_id))
        .map(|o| match o.reach {
            crate::model::MediaReach::National => 40_000,
            crate::model::MediaReach::Regional => 12_000,
            _ => 4_000,
        })
        .unwrap_or(5_000);
    let star = match claim {
        Claim::Interest { player, .. } | Claim::WantsOut { player } | Claim::Injured { player } => {
            world.player(player).map(|p| f64::from(p.ability)).unwrap_or(50.0)
        }
    };
    let cred = f64::from(career.role.journalist.credibility);
    let readers = (f64::from(reach) * (0.5 + star / 100.0) * (0.6 + cred / 100.0)) as i64;
    let headline = describe(world, claim);
    let st = &mut career.role.journalist;
    st.readership += readers;
    st.season_stories += 1;
    st.stories.push(Story { date: career.date, claim, headline: headline.clone(), true_then, confirmed: false, exposed: false });
    if true_then {
        st.credibility = (st.credibility + 1.0).min(100.0);
    }
    Ok(format!("Published: \"{headline}\". About {readers} people read it."))
}

pub(crate) fn lines(world: &World, career: &Career, _id: Id) -> Vec<Line> {
    let st = &career.role.journalist;
    let _ = world;
    vec![
        ("Stories".into(), st.season_stories.to_string()),
        ("Readership".into(), st.readership.to_string()),
        ("Credibility".into(), format!("{:.0}", st.credibility)),
        ("Scoops confirmed".into(), st.scoops.to_string()),
        ("Stories exposed".into(), st.stories.iter().filter(|s| s.exposed).count().to_string()),
    ]
}

pub(crate) fn season_closed(world: &mut World, career: &mut Career, id: Id) -> Vec<Line> {
    let out = lines(world, career, id);
    career.role.journalist.season_stories = 0;
    out
}
