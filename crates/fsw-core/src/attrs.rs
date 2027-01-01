//! The attribute expansion: fills every rating, trait and background detail
//! that a record does not have yet.
//!
//! New worlds and older saves go through the same pass, so a save from before
//! the expansion gets the same kind of values a new world does. Each person
//! draws from a random stream of their own (world seed, kind and id), which
//! makes the result the same on every load. Only empty values (0, or an empty
//! list on a record that has never been filled) are written: ratings that
//! already exist, including edits made in the database editor, are never
//! touched. Existing attributes and overall ability do not change.

use crate::model::*;
use crate::rng::Rng;
use std::collections::BTreeMap;

const FORMATIONS: [&str; 9] = ["4-4-2", "4-3-3", "4-2-3-1", "4-1-4-1", "3-5-2", "3-4-3", "5-3-2", "4-4-1-1", "4-3-1-2"];
const ATTACKING_FORMATIONS: [&str; 4] = ["4-3-3", "3-4-3", "4-2-3-1", "4-3-1-2"];
const DEFENSIVE_FORMATIONS: [&str; 4] = ["5-3-2", "4-1-4-1", "4-4-1-1", "4-4-2"];

/// The main language of a nation, by its code or common name.
pub fn native_language(code: &str) -> &'static str {
    match code.trim().to_ascii_uppercase().as_str() {
        "ENG" | "ENGLAND" | "IRL" | "IRELAND" | "SCO" | "SCOTLAND" | "WAL" | "WALES" | "NIR" | "NORTHERN IRELAND"
        | "GBR" | "UK" | "UNITED KINGDOM" | "USA" | "UNITED STATES" | "CAN" | "CANADA" | "AUS" | "AUSTRALIA"
        | "NZL" | "NEW ZEALAND" | "RSA" | "SOUTH AFRICA" | "JAM" | "JAMAICA" | "NGA" | "NIGERIA" | "GHA" | "GHANA" => "English",
        "FRA" | "FRANCE" | "SEN" | "SENEGAL" | "CIV" | "IVORY COAST" | "CMR" | "CAMEROON" | "MLI" | "MALI" => "French",
        "BEL" | "BELGIUM" | "NED" | "NETHERLANDS" | "HOLLAND" => "Dutch",
        "ESP" | "SPAIN" | "ARG" | "ARGENTINA" | "COL" | "COLOMBIA" | "MEX" | "MEXICO" | "URU" | "URUGUAY"
        | "CHI" | "CHILE" | "ECU" | "ECUADOR" | "PER" | "PERU" | "PAR" | "PARAGUAY" | "VEN" | "VENEZUELA" => "Spanish",
        "GER" | "DEU" | "GERMANY" | "AUT" | "AUSTRIA" | "SUI" | "SWITZERLAND" => "German",
        "ITA" | "ITALY" => "Italian",
        "POR" | "PORTUGAL" | "BRA" | "BRAZIL" | "ANG" | "ANGOLA" | "CPV" | "CAPE VERDE" => "Portuguese",
        "POL" | "POLAND" => "Polish",
        "NOR" | "NORWAY" => "Norwegian",
        "DEN" | "DENMARK" => "Danish",
        "SWE" | "SWEDEN" => "Swedish",
        "CRO" | "CROATIA" => "Croatian",
        "SRB" | "SERBIA" | "MNE" | "MONTENEGRO" => "Serbian",
        "CZE" | "CZECHIA" | "CZECH REPUBLIC" => "Czech",
        "SVK" | "SLOVAKIA" => "Slovak",
        "GRE" | "GREECE" | "CYP" | "CYPRUS" => "Greek",
        "HUN" | "HUNGARY" => "Hungarian",
        "ROU" | "ROMANIA" => "Romanian",
        "UKR" | "UKRAINE" => "Ukrainian",
        "BIH" | "BOSNIA" => "Bosnian",
        "TUR" | "TURKEY" => "Turkish",
        "MAR" | "MOROCCO" | "ALG" | "ALGERIA" | "TUN" | "TUNISIA" | "EGY" | "EGYPT" => "Arabic",
        "JPN" | "JAPAN" => "Japanese",
        "KOR" | "SOUTH KOREA" | "KOREA" => "Korean",
        _ => "English",
    }
}

fn r(rng: &mut Rng, mean: f64, sd: f64) -> u8 {
    rng.normal(mean, sd).round().clamp(1.0, 99.0) as u8
}

fn set(slot: &mut u8, v: u8) {
    if *slot == 0 {
        *slot = v;
    }
}

fn mean(xs: &[u8]) -> f64 {
    xs.iter().map(|&x| f64::from(x)).sum::<f64>() / xs.len().max(1) as f64
}

/// Hints that tilt a personality: (trait, shift from 50).
fn fill_personality(p: &mut Personality, rng: &mut Rng, tilt: &[(&str, f64)]) {
    for (name, slot) in p.fields_mut() {
        let base = match name {
            "controversy" => 35.0,
            "impulsiveness" => 42.0,
            _ => 50.0,
        };
        let shift: f64 = tilt.iter().filter(|(n, _)| *n == name).map(|(_, s)| s).sum();
        let v = r(rng, base + shift, 16.0);
        set(slot, v);
    }
}

fn home_code(world: &World) -> String {
    world.nations.iter().find(|n| n.name == world.meta.country).map(|n| n.code.clone()).unwrap_or_default()
}

fn languages(rng: &mut Rng, nationality: &str, works_in: Option<&str>, years_abroad: f64) -> Vec<Language> {
    let mut out = vec![Language { name: native_language(nationality).to_string(), level: 100 }];
    if let Some(w) = works_in {
        let lang = native_language(w);
        if lang != out[0].name {
            out.push(Language { name: lang.to_string(), level: r(rng, 30.0 + years_abroad * 8.0, 15.0).max(10) });
        }
    }
    if out.iter().all(|l| l.name != "English") && rng.chance(0.45) {
        out.push(Language { name: "English".into(), level: r(rng, 45.0, 18.0) });
    }
    out
}

fn neighbours(pos: Position) -> &'static [Position] {
    use Position::*;
    match pos {
        GK => &[],
        LB => &[CB, LW, RB],
        CB => &[DM, LB, RB],
        RB => &[CB, RW, LB],
        DM => &[CB, CM],
        CM => &[DM, AM],
        LW => &[AM, LB, RW, ST],
        AM => &[CM, LW, RW, ST],
        RW => &[AM, RB, LW, ST],
        ST => &[AM, LW, RW],
    }
}

fn traits_for(rng: &mut Rng, p: &Player) -> Vec<PlayerTrait> {
    use PlayerTrait::*;
    use Position::*;
    let a = &p.attributes;
    let mut pool: Vec<(PlayerTrait, f64)> = Vec::new();
    let mut add = |t: PlayerTrait, w: f64| pool.push((t, w.max(0.0)));
    if p.position == GK {
        add(ComesOffLine, f64::from(a.rushing_out) - 50.0);
        add(PunchesRatherThanCatches, f64::from(a.tendency_to_punch) - 45.0);
        add(DistributesQuickly, f64::from(a.throwing.max(a.kicking)) - 55.0);
    } else {
        let wide = matches!(p.position, LW | RW);
        if wide {
            let inverted = (p.position == RW && p.foot == Foot::Left) || (p.position == LW && p.foot == Foot::Right);
            add(if inverted { CutsInside } else { HugsLine }, 25.0);
        }
        add(RunsWithBall, f64::from(a.dribbling) - 55.0);
        add(TriesKillerBalls, f64::from(a.vision) - 58.0);
        add(PlaysShortPasses, 50.0 - f64::from(a.vision) + f64::from(a.teamwork) - 40.0);
        add(LikesToSwitchPlay, f64::from(a.passing) - 60.0);
        add(ShootsFromDistance, f64::from(a.long_shots) - 55.0);
        add(PlacesShots, f64::from(a.finishing) - 58.0);
        add(PowersShots, f64::from(a.strength) - 62.0);
        add(TriesFirstTimeShots, f64::from(a.anticipation) - 62.0);
        add(LobsKeeper, f64::from(a.flair) - 65.0);
        add(GetsForward, if matches!(p.position, LB | RB | CM) { f64::from(a.work_rate) - 50.0 } else { 0.0 });
        add(StaysBack, if matches!(p.position, CB | DM | LB | RB) { 55.0 - f64::from(a.off_ball) } else { 0.0 });
        add(ArrivesLateInBox, if matches!(p.position, CM | AM) { f64::from(a.off_ball) - 55.0 } else { 0.0 });
        add(PlaysWithBackToGoal, if p.position == ST { f64::from(a.strength) - 55.0 } else { 0.0 });
        add(BeatsOffsideTrap, if matches!(p.position, ST | LW | RW) { f64::from(a.off_ball) - 58.0 } else { 0.0 });
        add(DivesIntoTackles, f64::from(a.aggression) - 60.0);
        add(StaysOnFeet, f64::from(a.tackling) - 62.0);
        add(MarksTightly, f64::from(a.marking) - 62.0);
        add(DwellsOnBall, 45.0 - f64::from(a.decisions));
        add(TriesTricks, f64::from(a.flair) - 60.0);
    }
    add(ArguesWithOfficials, 45.0 - f64::from(p.hidden.personality.temperament));
    add(WindsUpOpponents, f64::from(p.hidden.dirtiness) - 60.0);
    let count = [0usize, 1, 1, 2, 2, 3][rng.range_u32(0, 5) as usize];
    let mut out = Vec::new();
    for _ in 0..count {
        let weights: Vec<f64> = pool.iter().map(|(t, w)| if out.contains(t) { 0.0 } else { *w }).collect();
        if weights.iter().sum::<f64>() <= 0.0 {
            break;
        }
        out.push(pool[rng.weighted_index(&weights)].0);
    }
    // Contradictions.
    if out.contains(&GetsForward) && out.contains(&StaysBack) {
        out.retain(|t| *t != StaysBack);
    }
    if out.contains(&DivesIntoTackles) && out.contains(&StaysOnFeet) {
        out.retain(|t| *t != StaysOnFeet);
    }
    out.sort();
    out
}

fn fill_player(p: &mut Player, rng: &mut Rng, tier: Option<u8>, works_in: Option<&str>, age: u32) {
    let fresh = p.left_foot == 0 && p.right_foot == 0;
    let gk = p.position == Position::GK;
    let low = |rng: &mut Rng| rng.uniform(3.0, 18.0).round() as u8;
    let a = &mut p.attributes;
    let h = &p.hidden;
    let v = r(rng, mean(&[a.first_touch, a.dribbling, a.passing]) + 1.0, 6.0);
    set(&mut a.technique, v);
    let v = r(rng, f64::from(a.corners), 6.0);
    set(&mut a.free_kick_taking, v);
    let v = r(rng, mean(&[a.corners, a.finishing, a.composure]), 7.0);
    set(&mut a.penalty_taking, v);
    let fullback = matches!(p.position, Position::LB | Position::RB);
    let v = r(rng, 25.0 + (f64::from(a.strength) - 50.0) * 0.4 + if fullback { 12.0 } else { 0.0 }, 14.0);
    set(&mut a.long_throws, v);
    let v = r(rng, mean(&[a.positioning, a.off_ball, a.decisions]), 6.0);
    set(&mut a.anticipation, v);
    let v = r(rng, 50.0 + (f64::from(h.personality.professionalism) - 50.0) * 0.4, 14.0);
    set(&mut a.determination, v);
    let v = if gk { r(rng, 25.0, 10.0) } else { r(rng, mean(&[a.dribbling, a.vision]) - 6.0, 10.0) };
    set(&mut a.flair, v);
    let v = r(rng, 55.0 + (f64::from(a.stamina) - 50.0) * 0.3, 13.0);
    set(&mut a.natural_fitness, v);
    if gk {
        let v = r(rng, f64::from(a.aerial_reach), 6.0);
        set(&mut a.command_of_area, v);
        let v = r(rng, mean(&[a.aerial_reach, a.leadership]), 8.0);
        set(&mut a.communication, v);
        let v = r(rng, 30.0, 15.0);
        set(&mut a.eccentricity, v);
        let v = r(rng, f64::from(a.one_on_ones), 8.0);
        set(&mut a.rushing_out, v);
        let v = r(rng, 40.0, 15.0);
        set(&mut a.tendency_to_punch, v);
        let v = r(rng, f64::from(a.kicking), 8.0);
        set(&mut a.throwing, v);
    } else {
        for slot in [&mut a.command_of_area, &mut a.communication, &mut a.eccentricity, &mut a.rushing_out, &mut a.tendency_to_punch, &mut a.throwing] {
            let v = low(rng);
            set(slot, v);
        }
    }
    // Hidden.
    let (consistency, aggression, composure, leadership) = (p.hidden.consistency, p.attributes.aggression, p.attributes.composure, p.attributes.leadership);
    let h = &mut p.hidden;
    let v = r(rng, 50.0 + (f64::from(consistency) - 50.0) * 0.3, 16.0);
    set(&mut h.important_matches, v);
    let v = r(rng, 35.0 + (f64::from(aggression) - 50.0) * 0.4, 16.0);
    set(&mut h.dirtiness, v);
    let v = r(rng, 42.0 + 10.0 * p.other_positions.len() as f64, 16.0);
    set(&mut h.versatility, v);
    let dirt = f64::from(h.dirtiness);
    fill_personality(
        &mut h.personality,
        rng,
        &[
            ("sportsmanship", (50.0 - dirt) * 0.5),
            ("pressure", (f64::from(composure) - 50.0) * 0.4),
            ("self_confidence", (f64::from(composure) - 50.0) * 0.3),
            ("extroversion", (f64::from(leadership) - 50.0) * 0.3),
            ("competitiveness", (f64::from(aggression) - 50.0) * 0.3),
        ],
    );
    // Feet.
    let strong = r(rng, 88.0, 5.0).max(75);
    let weak = if p.foot == Foot::Both { r(rng, 80.0, 6.0) } else { r(rng, 38.0, 13.0).min(74) };
    let (l, rt) = match p.foot {
        Foot::Left => (strong, weak),
        Foot::Right => (weak, strong),
        Foot::Both => (strong, weak),
    };
    set(&mut p.left_foot, l);
    set(&mut p.right_foot, rt);
    // Positions.
    if p.familiarity.is_empty() {
        let mut fam = BTreeMap::new();
        for &o in &p.other_positions {
            if o != p.position {
                fam.insert(o, r(rng, 84.0, 6.0).max(ACCOMPLISHED()));
            }
        }
        for &n in neighbours(p.position) {
            if !fam.contains_key(&n) && rng.chance(0.5) {
                fam.insert(n, r(rng, 45.0, 14.0).min(ACCOMPLISHED() - 1));
            }
        }
        p.familiarity = fam;
    }
    if fresh {
        p.traits = traits_for(rng, p);
        // Reputation from ability and level.
        let tier = f64::from(tier.unwrap_or(5));
        let cur = f64::from(p.ability) + (5.0 - tier) * 3.0 - 6.0;
        p.reputation.current = r(rng, cur, 5.0);
        p.reputation.home = r(rng, cur + 4.0, 4.0).max(p.reputation.current);
        p.reputation.world = r(rng, cur - 8.0 - tier * 3.0, 5.0).min(p.reputation.current);
        if p.ability >= 58 && age >= 19 {
            let c = f64::from(p.ability - 57) * f64::from(age - 18) * 0.5 * rng.uniform(0.2, 1.2);
            p.caps = c.round().min(160.0) as u16;
        }
    }
    if p.languages.is_empty() {
        let abroad = works_in.is_some_and(|w| !w.eq_ignore_ascii_case(&p.person.nationality));
        let years = if abroad { rng.uniform(0.0, f64::from(age.saturating_sub(18)).min(8.0)) } else { 0.0 };
        p.languages = languages(rng, &p.person.nationality, works_in, years);
    }
}

fn staff_tilt(role: StaffRole) -> Vec<(&'static str, f64)> {
    use StaffRole::*;
    match role.base() {
        Manager => vec![("ambition", 8.0), ("self_confidence", 8.0), ("competitiveness", 6.0)],
        Scout => vec![("curiosity", 8.0), ("independence", 6.0)],
        Physio | FitnessCoach => vec![("empathy", 8.0), ("patience", 6.0)],
        YouthCoach => vec![("patience", 10.0), ("empathy", 6.0)],
        Analyst => vec![("curiosity", 10.0), ("extroversion", -6.0)],
        _ => vec![("cooperativeness", 6.0)],
    }
}

fn fill_staff(s: &mut Staff, rng: &mut Rng, nation: Option<&str>, region: Option<&str>, home: &str, age: u32) {
    use StaffRole::*;
    let role = s.role;
    let a = &mut s.attributes;
    let c = f64::from(a.coaching);
    let boost = |yes: bool| if yes { 8.0 } else { 0.0 };
    let v = r(rng, c + boost(role == Coach), 8.0);
    set(&mut a.attacking, v);
    let v = r(rng, c, 8.0);
    set(&mut a.defending, v);
    let v = r(rng, c, 8.0);
    set(&mut a.possession, v);
    let v = r(rng, c, 8.0);
    set(&mut a.technical, v);
    let v = r(rng, c + boost(role == SetPieceCoach) * 1.5, 9.0);
    set(&mut a.set_pieces, v);
    let gk = role == GoalkeepingCoach;
    for slot in [&mut a.gk_distribution, &mut a.gk_handling, &mut a.gk_shot_stopping] {
        let v = if gk { r(rng, c + 4.0, 7.0) } else { r(rng, c - 22.0, 9.0) };
        set(slot, v);
    }
    let v = r(rng, 55.0, 14.0);
    set(&mut a.determination, v);
    let v = r(rng, mean(&[a.man_management, a.discipline]), 9.0);
    set(&mut a.authority, v);
    let v = r(rng, f64::from(a.judging_ability) - 6.0 + boost(matches!(role, Manager | DirectorOfFootball | TechnicalDirector)), 10.0);
    set(&mut a.judging_staff, v);
    let v = r(rng, 45.0 + boost(matches!(role, DirectorOfFootball | LoanManager | Manager)) * 1.5, 13.0);
    set(&mut a.negotiating, v);
    let data = matches!(role.base(), Analyst) || role == RecruitmentAnalyst;
    let v = r(rng, f64::from(a.tactical) - 10.0 + boost(data) * 2.0, 11.0);
    set(&mut a.analysing_data, v);
    let v = r(rng, f64::from(a.judging_ability) - 8.0 + boost(data) * 1.5, 11.0);
    set(&mut a.judging_player_data, v);
    let v = r(rng, f64::from(a.tactical) - 8.0 + boost(data) * 1.5, 11.0);
    set(&mut a.judging_team_data, v);
    let v = r(rng, 45.0 + boost(data), 13.0);
    set(&mut a.presenting_data, v);
    let v = r(rng, f64::from(a.fitness) - 5.0 + boost(matches!(role, SportsScientist | HeadOfSportsScience)) * 2.0, 10.0);
    set(&mut a.sports_science, v);
    // Personality; older saves kept adaptability with the attributes.
    if a.adaptability != 0 {
        set(&mut s.personality.adaptability, a.adaptability);
        a.adaptability = 0;
    }
    fill_personality(&mut s.personality, rng, &staff_tilt(role));
    // Preferences and background.
    if !s.profile.filled {
        let pr = &mut s.profile;
        let pick = |rng: &mut Rng, list: &[&str], not: &str| {
            let options: Vec<&str> = list.iter().copied().filter(|f| *f != not).collect();
            rng.pick(&options).to_string()
        };
        pr.secondary_formation = pick(rng, &FORMATIONS, &s.preferred_formation);
        pr.attacking_formation = pick(rng, &ATTACKING_FORMATIONS, "");
        pr.defensive_formation = pick(rng, &DEFENSIVE_FORMATIONS, "");
        let (mentality, pressing, defending) = match s.preferred_style {
            PlayingStyle::Possession => (Mentality::Positive, Pressing::Mid, DefensiveApproach::HighLine),
            PlayingStyle::Direct => (Mentality::Balanced, Pressing::Mid, DefensiveApproach::Standard),
            PlayingStyle::Counter => (Mentality::Defensive, Pressing::Low, DefensiveApproach::DeepBlock),
            PlayingStyle::Pressing => (Mentality::Attacking, Pressing::High, DefensiveApproach::HighLine),
            PlayingStyle::Balanced => (Mentality::Balanced, Pressing::Mid, DefensiveApproach::Standard),
        };
        pr.mentality = if rng.chance(0.25) { nudge(mentality, rng) } else { mentality };
        pr.pressing = pressing;
        pr.defending = defending;
        let q = mean(&[s.attributes.coaching, s.attributes.tactical]) + f64::from(s.reputation) * 0.3;
        pr.badge = match (q + rng.normal(0.0, 8.0)) as i32 {
            ..=35 => Badge::National,
            36..=48 => Badge::C,
            49..=60 => Badge::B,
            61..=72 => Badge::A,
            _ => Badge::Pro,
        };
        if matches!(role.base(), Physio | FitnessCoach | Analyst) && pr.badge > Badge::B {
            pr.badge = Badge::B;
        }
        let nat = s.person.nationality.clone();
        pr.nation_knowledge = vec![(nat.clone(), r(rng, 72.0, 10.0))];
        if let Some(n) = nation {
            if n != nat {
                pr.nation_knowledge.push((n.to_string(), r(rng, 55.0, 15.0)));
            }
        }
        if matches!(role.base(), Scout) && rng.chance(0.5) {
            let extra = rng.pick(&["ESP", "FRA", "GER", "ITA", "POR", "NED", "BRA", "ARG"]).to_string();
            if !pr.nation_knowledge.iter().any(|(c, _)| *c == extra) {
                pr.nation_knowledge.push((extra, r(rng, 45.0, 15.0)));
            }
        }
        pr.regions = region.filter(|r| !r.is_empty()).map(|r| vec![r.to_string()]).unwrap_or_default();
        let years = rng.uniform(0.0, 10.0);
        pr.languages = languages(rng, &nat, nation.or(Some(home)), years);
        pr.aim = match age {
            ..=38 => *rng.pick(&[CareerAim::ClimbTheLadder, CareerAim::TopJob, CareerAim::Management]),
            39..=55 => *rng.pick(&[CareerAim::SteadyJob, CareerAim::ClimbTheLadder, CareerAim::Management, CareerAim::YouthWork]),
            _ => *rng.pick(&[CareerAim::SteadyJob, CareerAim::WindDown, CareerAim::YouthWork]),
        };
        pr.preferred_roles = match role.base() {
            Manager => vec![Manager, DirectorOfFootball],
            AssistantManager => vec![Manager, AssistantManager],
            Coach => vec![Coach, AssistantManager],
            Scout => vec![ChiefScout, Scout],
            Analyst => vec![HeadPerformanceAnalyst, Analyst],
            Physio => vec![HeadPhysio, Physio],
            FitnessCoach => vec![HeadOfSportsScience, FitnessCoach],
            YouthCoach => vec![HeadOfYouthDevelopment, YouthCoach],
            other => vec![other],
        };
        if pr.aim == CareerAim::Management && !pr.preferred_roles.contains(&Manager) {
            pr.preferred_roles.insert(0, Manager);
        }
        pr.preferred_nations = vec![nat];
        pr.retire_at = (rng.normal(66.0, 4.0).round() as u32).clamp(age.max(55) + 1, 80) as u8;
        pr.filled = true;
    }
}

/// A mentality one step either way.
fn nudge(m: Mentality, rng: &mut Rng) -> Mentality {
    use Mentality::*;
    let order = [VeryDefensive, Defensive, Balanced, Positive, Attacking];
    let i = order.iter().position(|x| *x == m).unwrap_or(2) as i32;
    order[(i + if rng.chance(0.5) { 1 } else { -1 }).clamp(0, 4) as usize]
}

fn fill_owner(o: &mut Owner, rng: &mut Rng, tier: Option<u8>) {
    let investor = o.kind == OwnerKind::Investor;
    let trust = o.kind == OwnerKind::FanTrust;
    let p = &o.personality;
    let (ambition, patience) = (f64::from(p.ambition), f64::from(p.patience));
    let v = r(rng, 52.0 + if investor { 10.0 } else { 0.0 }, 15.0);
    set(&mut o.business_acumen, v);
    let v = r(rng, ambition - 5.0 + if trust { -15.0 } else { 0.0 }, 14.0);
    set(&mut o.willingness_to_invest, v);
    let v = r(rng, f64::from(o.involvement) - 8.0, 14.0);
    set(&mut o.interference, v);
    let v = r(rng, 45.0 + (ambition - 50.0) * 0.4, 15.0);
    set(&mut o.risk_tolerance, v);
    let v = r(rng, 100.0 - f64::from(o.risk_tolerance), 10.0);
    set(&mut o.financial_prudence, v);
    let v = r(rng, f64::from(o.business_acumen) - 4.0, 12.0);
    set(&mut o.decision_making, v);
    let v = r(rng, 45.0 + (patience - 50.0) * 0.5, 14.0);
    set(&mut o.trust_in_management, v);
    let v = r(rng, 45.0 + (patience - 50.0) * 0.5, 14.0);
    set(&mut o.long_term_vision, v);
    let v = r(
        rng,
        50.0 + if trust {
            25.0
        } else if investor {
            -10.0
        } else {
            0.0
        },
        14.0,
    );
    set(&mut o.fan_relations, v);
    let v = r(rng, f64::from(o.business_acumen), 12.0);
    set(&mut o.negotiating, v);
    let v = r(rng, f64::from(o.financial_resources()) * 0.6 + (5.0 - f64::from(tier.unwrap_or(5))) * 6.0 + 10.0, 10.0);
    set(&mut o.reputation, v);
    fill_personality(
        &mut o.personality,
        rng,
        &[(
            "loyalty",
            if trust {
                25.0
            } else if investor {
                -10.0
            } else {
                5.0
            },
        )],
    );
}

fn fill_agent(a: &mut Agent, rng: &mut Rng, agency_rep: u8) {
    let honesty = f64::from(a.personality.honesty);
    let v = r(rng, f64::from(a.network), 10.0);
    set(&mut a.influence, v);
    let v = r(rng, mean(&[agency_rep, a.network, a.negotiation]), 8.0);
    set(&mut a.reputation, v);
    let v = r(rng, 45.0 + (honesty - 50.0) * 0.4, 14.0);
    set(&mut a.discretion, v);
    let v = r(rng, 100.0 - honesty, 12.0);
    set(&mut a.manipulativeness, v);
    let v = r(rng, 45.0 + (f64::from(a.greed) - 50.0) * 0.4, 14.0);
    set(&mut a.conflict_tolerance, v);
    let v = r(rng, 50.0 + (honesty - 50.0) * 0.3, 14.0);
    set(&mut a.client_management, v);
    let v = r(rng, f64::from(a.network) - 3.0, 10.0);
    set(&mut a.market_knowledge, v);
    let greed = f64::from(a.greed);
    fill_personality(&mut a.personality, rng, &[("loyalty", (50.0 - greed) * 0.4), ("ambition", (greed - 50.0) * 0.3)]);
}

fn fill_journalist(j: &mut Journalist, rng: &mut Rng, outlet: Option<&MediaOutlet>) {
    let sens = outlet.map(|o| f64::from(o.sensationalism)).unwrap_or(50.0);
    let reach = match outlet.map(|o| o.reach) {
        Some(MediaReach::National) => 15.0,
        Some(MediaReach::Fan) => -10.0,
        _ => 0.0,
    };
    let v = r(rng, 35.0 + if outlet.is_some_and(|o| o.reach == MediaReach::Fan) { 25.0 } else { 0.0 }, 14.0);
    set(&mut j.bias, v);
    let v = r(rng, 55.0, 15.0);
    set(&mut j.persistence, v);
    let v = r(rng, mean(&[j.contacts, j.credibility]), 10.0);
    set(&mut j.investigation, v);
    let v = r(rng, sens, 12.0);
    set(&mut j.sensationalism, v);
    let v = r(rng, f64::from(j.credibility) - 5.0, 12.0);
    set(&mut j.discretion, v);
    let v = r(rng, 45.0 + reach + (f64::from(j.credibility) - 50.0) * 0.3, 12.0);
    set(&mut j.influence, v);
    let v = r(rng, f64::from(j.credibility), 8.0);
    set(&mut j.trustworthiness, v);
    let v = r(rng, f64::from(j.contacts), 10.0);
    set(&mut j.relationships, v);
    fill_personality(&mut j.personality, rng, &[("controversy", (sens - 50.0) * 0.4), ("curiosity", 10.0)]);
}

fn fill_referee(rf: &mut Referee, rng: &mut Rng, age: u32) {
    let top = 5.0 - f64::from(rf.top_tier.clamp(1, 5));
    let v = r(rng, f64::from(rf.accuracy), 6.0);
    set(&mut rf.decision_making, v);
    let v = r(rng, f64::from(rf.accuracy) - 3.0, 8.0);
    set(&mut rf.positioning, v);
    let v = r(rng, 75.0 - f64::from(age.saturating_sub(30)) * 1.2, 9.0);
    set(&mut rf.fitness, v);
    let v = r(rng, 52.0, 13.0);
    set(&mut rf.communication, v);
    let v = r(rng, 45.0 + (f64::from(rf.strictness) - 50.0) * 0.4 + top * 3.0, 12.0);
    set(&mut rf.authority, v);
    let v = r(rng, f64::from(rf.consistency), 8.0);
    set(&mut rf.concentration, v);
    let v = r(rng, 45.0 + top * 5.0, 13.0);
    set(&mut rf.var, v);
    let v = r(rng, 30.0 + top * 10.0 + f64::from(age.saturating_sub(30)), 10.0);
    set(&mut rf.big_match, v);
    let v = r(rng, 72.0, 11.0);
    set(&mut rf.neutrality, v);
    fill_personality(&mut rf.personality, rng, &[("temperament", 8.0), ("pressure", top * 3.0), ("sportsmanship", 10.0)]);
}

fn player_attrs_complete(p: &Player) -> bool {
    let a = &p.attributes;
    let h = &p.hidden;
    p.left_foot != 0
        && p.right_foot != 0
        && !p.languages.is_empty()
        && ((p.position == Position::GK && p.other_positions.is_empty()) || !p.familiarity.is_empty())
        && a.technique != 0
        && a.free_kick_taking != 0
        && a.penalty_taking != 0
        && a.long_throws != 0
        && a.anticipation != 0
        && a.determination != 0
        && a.flair != 0
        && a.natural_fitness != 0
        && a.command_of_area != 0
        && a.communication != 0
        && a.eccentricity != 0
        && a.rushing_out != 0
        && a.tendency_to_punch != 0
        && a.throwing != 0
        && h.important_matches != 0
        && h.dirtiness != 0
        && h.versatility != 0
        && h.personality.is_complete()
}

fn positions_synced(p: &Player) -> bool {
    let acc = ACCOMPLISHED();
    !p.familiarity.contains_key(&p.position)
        && p.familiarity.iter().filter(|(_, v)| **v >= acc).map(|(&k, _)| k).eq(p.other_positions.iter().copied())
}

fn staff_attrs_complete(s: &Staff) -> bool {
    let a = &s.attributes;
    s.profile.filled
        && a.adaptability == 0
        && a.attacking != 0
        && a.defending != 0
        && a.possession != 0
        && a.technical != 0
        && a.set_pieces != 0
        && a.gk_distribution != 0
        && a.gk_handling != 0
        && a.gk_shot_stopping != 0
        && a.determination != 0
        && a.authority != 0
        && a.judging_staff != 0
        && a.negotiating != 0
        && a.analysing_data != 0
        && a.judging_player_data != 0
        && a.judging_team_data != 0
        && a.presenting_data != 0
        && a.sports_science != 0
        && s.personality.is_complete()
}

fn owner_attrs_complete(o: &Owner) -> bool {
    o.business_acumen != 0
        && o.willingness_to_invest != 0
        && o.interference != 0
        && o.risk_tolerance != 0
        && o.financial_prudence != 0
        && o.decision_making != 0
        && o.trust_in_management != 0
        && o.long_term_vision != 0
        && o.fan_relations != 0
        && o.negotiating != 0
        && o.reputation != 0
        && o.personality.is_complete()
}

fn agent_attrs_complete(a: &Agent) -> bool {
    a.influence != 0
        && a.reputation != 0
        && a.discretion != 0
        && a.manipulativeness != 0
        && a.conflict_tolerance != 0
        && a.client_management != 0
        && a.market_knowledge != 0
        && a.personality.is_complete()
}

fn journalist_attrs_complete(j: &Journalist) -> bool {
    j.bias != 0
        && j.persistence != 0
        && j.investigation != 0
        && j.sensationalism != 0
        && j.discretion != 0
        && j.influence != 0
        && j.trustworthiness != 0
        && j.relationships != 0
        && j.personality.is_complete()
}

fn referee_attrs_complete(rf: &Referee) -> bool {
    rf.decision_making != 0
        && rf.positioning != 0
        && rf.fitness != 0
        && rf.communication != 0
        && rf.authority != 0
        && rf.concentration != 0
        && rf.var != 0
        && rf.big_match != 0
        && rf.neutrality != 0
        && rf.personality.is_complete()
}

/// Fills every new attribute that is still empty. Cheap enough to run on
/// every load; records that are already complete skip RNG draws altogether.
pub fn fill_world(world: &mut World) {
    let seed = world.meta.seed;
    let today = world.today();
    let home = home_code(world);
    let stream = |kind: &str, id: Id| Rng::new(seed).fork(&format!("attrs-{kind}-{id}"));

    let need_players = world.players.iter().any(|p| !player_attrs_complete(p) || !positions_synced(p));
    let need_staff = world.staff.iter().any(|s| !staff_attrs_complete(s));

    if need_players || need_staff {
        let club_info: BTreeMap<Id, (u8, String, String)> =
            world.clubs.iter().map(|c| (c.id, (c.tier, if c.nation.is_empty() { home.clone() } else { c.nation.clone() }, c.region.clone()))).collect();

        if need_players {
            let mut players = std::mem::take(&mut world.players);
            crate::par::each_mut(&mut players, 256, |p| {
                if !player_attrs_complete(p) {
                    let mut rng = Rng::new(seed).fork(&format!("attrs-player-{}", p.id));
                    let info = p.club_id.and_then(|c| club_info.get(&c));
                    let age = p.person.birth_date.age_on(today);
                    fill_player(p, &mut rng, info.map(|i| i.0), info.map(|i| i.1.as_str()), age);
                }
                if !positions_synced(p) {
                    sync_positions(p);
                }
            });
            world.players = players;
        }

        if need_staff {
            let mut staff = std::mem::take(&mut world.staff);
            crate::par::each_mut(&mut staff, 256, |s| {
                if !staff_attrs_complete(s) {
                    let mut rng = Rng::new(seed).fork(&format!("attrs-staff-{}", s.id));
                    let info = s.club_id.and_then(|c| club_info.get(&c));
                    let nation = info.map(|i| i.1.as_str());
                    let region = info.map(|i| i.2.as_str());
                    let age = s.person.birth_date.age_on(today);
                    fill_staff(s, &mut rng, nation, region, &home, age);
                }
            });
            world.staff = staff;
        }
    }

    if world.owners.iter().any(|o| !owner_attrs_complete(o)) {
        let owner_tier: BTreeMap<Id, u8> = world.clubs.iter().map(|c| (c.owner_id, c.tier)).collect();
        for o in world.owners.iter_mut() {
            if !owner_attrs_complete(o) {
                let mut rng = stream("owner", o.id);
                fill_owner(o, &mut rng, owner_tier.get(&o.id).copied());
            }
        }
    }
    if world.agents.iter().any(|a| !agent_attrs_complete(a)) {
        let agency_rep: BTreeMap<Id, u8> = world.agencies.iter().map(|a| (a.id, a.reputation)).collect();
        for a in world.agents.iter_mut() {
            if !agent_attrs_complete(a) {
                let mut rng = stream("agent", a.id);
                fill_agent(a, &mut rng, agency_rep.get(&a.agency_id).copied().unwrap_or(50));
            }
        }
    }
    if world.journalists.iter().any(|j| !journalist_attrs_complete(j)) {
        let outlets: BTreeMap<Id, MediaOutlet> = world.media_outlets.iter().map(|o| (o.id, o.clone())).collect();
        for j in world.journalists.iter_mut() {
            if !journalist_attrs_complete(j) {
                let mut rng = stream("journalist", j.id);
                fill_journalist(j, &mut rng, outlets.get(&j.outlet_id));
            }
        }
    }
    for rf in world.referees.iter_mut() {
        if !referee_attrs_complete(rf) {
            let mut rng = stream("referee", rf.id);
            let age = rf.person.birth_date.age_on(today);
            fill_referee(rf, &mut rng, age);
        }
    }
}

/// Fills a player made during generation or a career (youth intakes, top-ups).
pub(crate) fn fill_new_player(p: &mut Player, rng: &Rng, tier: u8, works_in: Option<&str>, age: u32) {
    let mut rng = rng.clone();
    fill_player(p, &mut rng, Some(tier), works_in, age);
    sync_positions(p);
}

/// Fills a staff member created during a career (e.g. a retiring player moving into coaching).
pub(crate) fn fill_new_staff(s: &mut Staff, rng: &Rng, nation: Option<&str>, region: Option<&str>, home: &str, age: u32) {
    let mut rng = rng.clone();
    fill_staff(s, &mut rng, nation, region, home, age);
}

/// Keeps the list of other positions in step with familiarity: positions of
/// [`ACCOMPLISHED`] or more are the ones the rest of the game treats as playable.
pub fn sync_positions(p: &mut Player) {
    p.familiarity.remove(&p.position);
    for &o in &p.other_positions {
        if o != p.position {
            let v = p.familiarity.entry(o).or_insert(ACCOMPLISHED());
            *v = (*v).max(ACCOMPLISHED());
        }
    }
    p.other_positions = p.familiarity.iter().filter(|(_, v)| **v >= ACCOMPLISHED()).map(|(k, _)| *k).collect();
}

/// Sets familiarity in one position, keeping the playable list in step.
pub fn set_familiarity(p: &mut Player, pos: Position, value: u8) {
    if pos == p.position {
        return;
    }
    p.other_positions.retain(|o| *o != pos);
    if value == 0 {
        p.familiarity.remove(&pos);
    } else {
        p.familiarity.insert(pos, value.min(100));
    }
    sync_positions(p);
}

/// Words for a personality: the strongest and weakest few traits, for
/// profiles and for the conversation prompt. Cheap; no AI involved.
pub fn describe(p: &Personality, count: usize) -> Vec<String> {
    let mut scored: Vec<(&str, u8)> = Personality::NAMES.iter().map(|n| (*n, p.get(n).unwrap_or(0))).filter(|(_, v)| *v > 0).collect();
    scored.sort_by_key(|(n, v)| (std::cmp::Reverse((i32::from(*v) - 50).abs()), *n));
    scored.into_iter().filter(|(_, v)| (i32::from(*v) - 50).abs() >= 15).take(count).map(|(n, v)| trait_word(n, v >= 50).to_string()).collect()
}

pub fn trait_word(name: &str, high: bool) -> &'static str {
    match (name, high) {
        ("ambition", true) => "ambitious",
        ("ambition", false) => "content",
        ("professionalism", true) => "professional",
        ("professionalism", false) => "casual",
        ("loyalty", true) => "loyal",
        ("loyalty", false) => "fickle",
        ("temperament", true) => "even-tempered",
        ("temperament", false) => "hot-headed",
        ("pressure", true) => "thrives under pressure",
        ("pressure", false) => "nervous under pressure",
        ("adaptability", true) => "adaptable",
        ("adaptability", false) => "set in their ways",
        ("sportsmanship", true) => "sporting",
        ("sportsmanship", false) => "gamesman",
        ("controversy", true) => "outspoken",
        ("controversy", false) => "discreet",
        ("extroversion", true) => "outgoing",
        ("extroversion", false) => "reserved",
        ("empathy", true) => "empathetic",
        ("empathy", false) => "detached",
        ("sociability", true) => "sociable",
        ("sociability", false) => "private",
        ("patience", true) => "patient",
        ("patience", false) => "impatient",
        ("honesty", true) => "honest",
        ("honesty", false) => "slippery",
        ("self_confidence", true) => "self-assured",
        ("self_confidence", false) => "insecure",
        ("resilience", true) => "resilient",
        ("resilience", false) => "fragile",
        ("curiosity", true) => "curious",
        ("curiosity", false) => "incurious",
        ("competitiveness", true) => "fiercely competitive",
        ("competitiveness", false) => "easy-going",
        ("impulsiveness", true) => "impulsive",
        ("impulsiveness", false) => "deliberate",
        ("cooperativeness", true) => "cooperative",
        ("cooperativeness", false) => "awkward",
        ("independence", true) => "independent",
        ("independence", false) => "needs guidance",
        _ => "",
    }
}

/// End of season: reputation follows ability and the level played at.
pub fn season_update(world: &mut World) {
    let tiers: BTreeMap<Id, u8> = world.clubs.iter().map(|c| (c.id, c.tier)).collect();
    for p in world.players.iter_mut() {
        let tier = f64::from(p.club_id.and_then(|c| tiers.get(&c).copied()).unwrap_or(5));
        let target = f64::from(p.ability) + (5.0 - tier) * 3.0 - 6.0;
        let step = |cur: u8, target: f64| -> u8 {
            let c = f64::from(cur);
            (c + (target - c) * 0.3).round().clamp(1.0, 99.0) as u8
        };
        p.reputation.current = step(p.reputation.current, target);
        p.reputation.home = p.reputation.home.max(step(p.reputation.home, target + 4.0));
        p.reputation.world = step(p.reputation.world, target - 8.0 - tier * 3.0).min(p.reputation.current.max(p.reputation.world));
    }
}

// ------------------------------------------------------------ profile sheets

/// One line of a profile sheet: a rating, or a piece of text.
#[derive(Debug, Clone, serde::Serialize)]
pub struct SheetRow {
    pub label: &'static str,
    pub value: Option<u8>,
    pub text: Option<String>,
    pub tip: &'static str,
}

#[derive(Debug, Clone, serde::Serialize)]
pub struct SheetGroup {
    pub title: &'static str,
    pub rows: Vec<SheetRow>,
}

fn rate(label: &'static str, value: u8, tip: &'static str) -> SheetRow {
    SheetRow { label, value: Some(value), text: None, tip }
}

fn text(label: &'static str, text: impl Into<String>) -> SheetRow {
    SheetRow { label, value: None, text: Some(text.into()), tip: "" }
}

fn group(title: &'static str, rows: Vec<SheetRow>) -> SheetGroup {
    SheetGroup { title, rows: rows.into_iter().filter(|r| r.value != Some(0) && r.text.as_ref().is_none_or(|t| !t.is_empty())).collect() }
}

fn character(p: &Personality) -> SheetGroup {
    let words = describe(p, 5);
    let line = if words.is_empty() { "A balanced character".to_string() } else { capitalise(&words.join(", ")) };
    group("Character", vec![text("Comes across as", line)])
}

fn capitalise(s: &str) -> String {
    let mut c = s.chars();
    c.next().map(|f| f.to_uppercase().collect::<String>() + c.as_str()).unwrap_or_default()
}

fn languages_text(langs: &[Language]) -> String {
    langs
        .iter()
        .map(|l| {
            let level = match l.level {
                100 => "native",
                80..=99 => "fluent",
                55..=79 => "good",
                30..=54 => "basic",
                _ => "a little",
            };
            format!("{} ({level})", l.name)
        })
        .collect::<Vec<_>>()
        .join(", ")
}

/// Plain words for an enum value written in snake case.
fn words<T: serde::Serialize>(v: &T) -> String {
    let raw = serde_json::to_value(v).ok().and_then(|x| x.as_str().map(str::to_string)).unwrap_or_default();
    capitalise(&raw.replace('_', " "))
}

/// The ratings, preferences and character of anyone who is not a player,
/// grouped for the profile card.
pub fn sheet(world: &World, who: crate::talk::Who) -> Vec<SheetGroup> {
    use crate::talk::Who;
    match who {
        Who::Staff(id) => {
            let Some(s) = world.staff_member(id) else { return Vec::new() };
            let a = &s.attributes;
            let pr = &s.profile;
            let nation = |code: &str| world.nations.iter().find(|n| n.code == code).map(|n| n.name.clone()).unwrap_or_else(|| code.to_string());
            vec![
                group(
                    "Coaching",
                    vec![
                        rate("General coaching", a.coaching, "Teaching ability across the board"),
                        rate("Attacking", a.attacking, "Coaching attacking play"),
                        rate("Defending", a.defending, "Coaching defensive play"),
                        rate("Possession", a.possession, "Coaching keeping and moving the ball"),
                        rate("Technical", a.technical, "Coaching technique"),
                        rate("Set pieces", a.set_pieces, "Designing and drilling set pieces"),
                        rate("Goalkeeping", a.goalkeeping(), "Average of the three goalkeeping specialisms"),
                        rate("GK distribution", a.gk_distribution, "Coaching keepers' kicking and throwing"),
                        rate("GK handling", a.gk_handling, "Coaching keepers' handling"),
                        rate("GK shot stopping", a.gk_shot_stopping, "Coaching keepers' shot stopping"),
                        rate("Fitness", a.fitness, "Coaching fitness"),
                        rate("Working with youngsters", a.youth_development, "Developing young players"),
                    ],
                ),
                group(
                    "Mental and management",
                    vec![
                        rate("Determination", a.determination, "Drive to succeed"),
                        rate("Authority", a.authority, "How much players listen"),
                        rate("Discipline", a.discipline, "How strict they are"),
                        rate("Man management", a.man_management, "Handling people"),
                        rate("Motivating", a.motivation, "Lifting players"),
                        rate("Tactical knowledge", a.tactical, "Understanding of tactics"),
                        rate("Judging player ability", a.judging_ability, "Seeing how good a player is now"),
                        rate("Judging player potential", a.judging_potential, "Seeing how good a player could become"),
                        rate("Judging staff ability", a.judging_staff, "Seeing how good a member of staff is"),
                        rate("Negotiating", a.negotiating, "Getting good deals"),
                    ],
                ),
                group(
                    "Data",
                    vec![
                        rate("Analysing data", a.analysing_data, "Finding meaning in match and training data"),
                        rate("Judging player data", a.judging_player_data, "Reading individual numbers"),
                        rate("Judging team data", a.judging_team_data, "Reading team numbers"),
                        rate("Presenting data", a.presenting_data, "Explaining findings clearly"),
                    ],
                ),
                group(
                    "Medical",
                    vec![
                        rate("Physiotherapy", a.medical, "Treating and preventing injuries"),
                        rate("Sports science", a.sports_science, "Managing load and recovery"),
                    ],
                ),
                group(
                    "Preferences and background",
                    vec![
                        text("Formations", format!("{} (main), {} (second)", s.preferred_formation, pr.secondary_formation)),
                        text("When chasing a game", pr.attacking_formation.clone()),
                        text("When protecting a lead", pr.defensive_formation.clone()),
                        text("Mentality", words(&pr.mentality)),
                        text("Pressing", words(&pr.pressing)),
                        text("Defending", words(&pr.defending)),
                        text("Coaching badge", if pr.filled { words(&pr.badge) } else { String::new() }),
                        text("Knows the football of", pr.nation_knowledge.iter().map(|(c, v)| format!("{} ({v})", nation(c))).collect::<Vec<_>>().join(", ")),
                        text("Knows the region", pr.regions.join(", ")),
                        text("Languages", languages_text(&pr.languages)),
                        text("Career aim", if pr.filled { words(&pr.aim) } else { String::new() }),
                        text("Would like to be", pr.preferred_roles.iter().map(|r| r.title()).collect::<Vec<_>>().join(", ")),
                        text("Plans to retire at", if pr.retire_at > 0 { pr.retire_at.to_string() } else { String::new() }),
                    ],
                ),
                character(&s.personality),
            ]
        }
        Who::Owner(id) => {
            let Some(o) = world.owner(id) else { return Vec::new() };
            let p = &o.personality;
            vec![
                group(
                    "Business",
                    vec![
                        rate("Financial resources", o.financial_resources(), "Private wealth on the 1 to 100 scale"),
                        rate("Business acumen", o.business_acumen, "Running the club as a business"),
                        rate("Willingness to invest", o.willingness_to_invest, "Putting their own money in"),
                        rate("Risk tolerance", o.risk_tolerance, "Comfort with gambles"),
                        rate("Financial prudence", o.financial_prudence, "Keeping the books in order"),
                        rate("Decision making", o.decision_making, "Quality of their big calls"),
                        rate("Negotiating", o.negotiating, "Getting good deals"),
                    ],
                ),
                group(
                    "In charge",
                    vec![
                        rate("Ambition", p.ambition, "How high they aim"),
                        rate("Patience", p.patience, "Time they give the manager"),
                        rate("Involvement", o.involvement, "How hands-on they are"),
                        rate("Interference", o.interference, "Meddling in football matters"),
                        rate("Trust in management", o.trust_in_management, "Backing the people they appoint"),
                        rate("Long-term vision", o.long_term_vision, "Planning beyond this season"),
                        rate("Loyalty to the club", p.loyalty, "Commitment to the club"),
                        rate("Fan relations", o.fan_relations, "Standing with supporters"),
                        rate("Reputation", o.reputation, "How well known they are"),
                    ],
                ),
                character(p),
            ]
        }
        Who::Agent(id) => {
            let Some(a) = world.agent(id) else { return Vec::new() };
            let p = &a.personality;
            vec![
                group(
                    "Agent",
                    vec![
                        rate("Negotiation", a.negotiation, "Getting the best deal"),
                        rate("Greed", a.greed, "How much they want for themselves"),
                        rate("Network", a.network, "Who they know"),
                        rate("Influence", a.influence, "Weight they carry with clubs"),
                        rate("Reputation", a.reputation, "Standing in the game"),
                        rate("Market knowledge", a.market_knowledge, "Knowing who wants whom"),
                        rate("Client management", a.client_management, "Looking after their players"),
                        rate("Loyalty to clients", p.loyalty, "Putting clients first"),
                        rate("Honesty", p.honesty, "Telling the truth"),
                        rate("Discretion", a.discretion, "Keeping things quiet"),
                        rate("Manipulativeness", a.manipulativeness, "Playing clubs against each other"),
                        rate("Conflict tolerance", a.conflict_tolerance, "Happy to fall out over a deal"),
                        rate("Patience", p.patience, "Willing to wait for the right move"),
                    ],
                ),
                character(p),
            ]
        }
        Who::Journalist(id) => {
            let Some(j) = world.journalist(id) else { return Vec::new() };
            vec![
                group(
                    "Journalist",
                    vec![
                        rate("Credibility", j.credibility, "Readers believe them"),
                        rate("Contacts", j.contacts, "Sources inside clubs"),
                        rate("Writing", j.writing, "Quality of the writing"),
                        rate("Investigative ability", j.investigation, "Digging out stories"),
                        rate("Persistence", j.persistence, "Keeps chasing a story"),
                        rate("Sensationalism", j.sensationalism, "Hypes a story up"),
                        rate("Bias", j.bias, "Favours some clubs over others"),
                        rate("Discretion", j.discretion, "Protects sources and off-the-record talk"),
                        rate("Influence", j.influence, "How far their stories travel"),
                        rate("Trustworthiness", j.trustworthiness, "Keeps their word"),
                        rate("Relationship building", j.relationships, "Wins people over"),
                        rate("Pressure tolerance", j.personality.pressure, "Copes with deadlines and backlash"),
                    ],
                ),
                group("Beat", vec![text("Covers", j.beat.clone())]),
                character(&j.personality),
            ]
        }
        Who::Referee(id) => {
            let Some(r) = world.referee(id) else { return Vec::new() };
            vec![
                group(
                    "Referee",
                    vec![
                        rate("Accuracy", r.accuracy, "Getting calls right"),
                        rate("Decision making", r.decision_making, "Judgement in the moment"),
                        rate("Positioning", r.positioning, "Being in the right place"),
                        rate("Fitness", r.fitness, "Keeping up with play"),
                        rate("Consistency", r.consistency, "Same call for the same foul"),
                        rate("Concentration", r.concentration, "Focus for 90 minutes"),
                        rate("Strictness", r.strictness, "Quick to show cards"),
                        rate("Advantage", r.advantage, "Lets play run"),
                        rate("Authority", r.authority, "Players accept their decisions"),
                        rate("Communication", r.communication, "Explains decisions"),
                        rate("Temperament", r.personality.temperament, "Stays calm"),
                        rate("Pressure handling", r.personality.pressure, "Unaffected by crowds"),
                        rate("VAR proficiency", r.var, "Working with video review"),
                        rate("Big-match experience", r.big_match, "Used to the biggest games"),
                        rate("Neutrality", r.neutrality, "Free of bias"),
                    ],
                ),
                character(&r.personality),
            ]
        }
        Who::Player(id) | Who::Guardian(id) => world.player(id).map(|p| vec![character(&p.hidden.personality)]).unwrap_or_default(),
        Who::User => Vec::new(),
    }
}
