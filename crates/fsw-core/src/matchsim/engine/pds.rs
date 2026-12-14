//! Performance Dynamics during a match: states that start and end with what
//! happens on the pitch (a missed penalty, a goal, a booking, the captain
//! gathering the side), on top of the states players brought with them.
//!
//! Each agent keeps `eff`, his attributes with his live states applied;
//! [`Engine::attr`] reads it. Numbers are in `crate::pds::tuning::live`.

use super::*;
use crate::pds::tuning::{catalyst, live as t};
use crate::pds::{self, apply::Ctx, Active, Kind, Length};

/// A state during the match.
#[derive(Clone, Copy, Debug)]
pub(super) struct LiveState {
    pub kind: Kind,
    /// Match clock at which it ends.
    pub until: f32,
    pub power: f32,
}

impl Engine {
    fn pds_ctx(&self, team: usize) -> Ctx {
        let home = self.cond.home_advantage;
        Ctx { home: home && team == 0, away: home && team == 1, cup: self.cond.knockout }
    }

    /// Recomputes what a player plays with after his live states changed.
    pub(super) fn pds_refresh(&mut self, i: usize) {
        let ctx = self.pds_ctx(self.agents[i].team);
        let a = &mut self.agents[i];
        let states: Vec<Active> = a.live.iter().map(|s| Active { kind: s.kind, power: s.power, stacks: 1 }).collect();
        a.eff = pds::effective(&a.player.attributes, &states, ctx);
    }

    fn sens(&self, i: usize) -> f32 {
        self.agents[i].player.pds.sens()
    }

    pub(super) fn has_live(&self, i: usize, kind: Kind) -> bool {
        self.agents[i].live.iter().any(|s| s.kind == kind)
    }

    /// Starts a state on agent `i` (or refreshes it); returns true when it is new.
    pub(super) fn pds_add(&mut self, i: usize, kind: Kind, power: f32) -> bool {
        if !self.agents[i].on_pitch {
            return false;
        }
        let d = pds::def(kind);
        let until = match d.length {
            Length::Minutes(0) => f32::MAX,
            Length::Minutes(m) => self.clock + f32::from(m) * 60.0,
            _ => f32::MAX,
        };
        let power = power.clamp(pds::tuning::POWER_MIN(), pds::tuning::POWER_MAX);
        if let Some(s) = self.agents[i].live.iter_mut().find(|s| s.kind == kind) {
            s.until = s.until.max(until);
            s.power = s.power.max(power);
            return false;
        }
        self.agents[i].live.push(LiveState { kind, until, power });
        self.pds_refresh(i);
        self.pds_mark(i, kind, true);
        true
    }

    pub(super) fn pds_remove(&mut self, i: usize, kind: Kind) -> bool {
        let before = self.agents[i].live.len();
        self.agents[i].live.retain(|s| s.kind != kind);
        if self.agents[i].live.len() == before {
            return false;
        }
        self.pds_refresh(i);
        self.pds_mark(i, kind, false);
        true
    }

    fn pds_mark(&mut self, i: usize, kind: Kind, on: bool) {
        let (minute, _) = self.minute();
        let a = &self.agents[i];
        self.pds_marks.push(PdsMark { minute, team: a.team as u8, player: a.player.id, kind, on });
    }

    /// A roll scaled by the player's sensitivity.
    fn pds_roll(&mut self, i: usize, chance: f32) -> bool {
        let p = (chance * self.sens(i)).clamp(0.0, 0.95);
        self.rng.chance(f64::from(p))
    }

    /// Kick-off: debutants' nerves (a captain with a word can settle them).
    pub(super) fn pds_kickoff(&mut self) {
        for i in 0..self.agents.len() {
            self.pds_refresh(i);
            if self.agents[i].player.pds.debut {
                let p = self.sens(i);
                self.pds_add(i, Kind::NervousDebut, p);
            }
        }
    }

    /// The best leadership on the pitch for a side, and who has it.
    fn leader(&self, team: usize) -> Option<(usize, u8)> {
        self.on_pitch(team).into_iter().map(|i| (i, self.agents[i].eff.leadership)).max_by_key(|x| x.1)
    }

    /// Every match minute: states run out, and the score changes moods.
    pub(super) fn pds_minute(&mut self) {
        let now = self.clock;
        for i in 0..self.agents.len() {
            let gone: Vec<Kind> = self.agents[i].live.iter().filter(|s| s.until <= now).map(|s| s.kind).collect();
            for k in gone {
                self.pds_remove(i, k);
            }
        }
        let minute = now / 60.0;
        for team in 0..2 {
            let diff = i32::from(self.goals[team]) - i32::from(self.goals[1 - team]);
            let on = self.on_pitch(team);
            for &i in &on {
                // Three up: some switch off. Professionals less so.
                let disc = f32::from(self.agents[i].player.discipline.max(1)) / 100.0;
                if diff >= t::COMPLACENT_LEAD() {
                    if !self.has_live(i, Kind::ComplacentLead) && self.step.is_multiple_of(5 * 60 * HZ) && self.pds_roll(i, 0.5 * (1.3 - disc)) {
                        self.pds_add(i, Kind::ComplacentLead, 1.0);
                    }
                } else if self.has_live(i, Kind::ComplacentLead) {
                    self.pds_remove(i, Kind::ComplacentLead);
                }
                // Behind late on: the determined dig in.
                let det = self.agents[i].eff.determination;
                if diff < 0 && minute >= t::COMEBACK_MINUTE() && det >= t::COMEBACK_DETERMINATION() {
                    if !self.has_live(i, Kind::ComebackMentality) {
                        let power = 0.6 + f32::from(det.min(130)) / 100.0 * 0.6;
                        self.pds_add(i, Kind::ComebackMentality, power);
                    }
                } else if self.has_live(i, Kind::ComebackMentality) {
                    self.pds_remove(i, Kind::ComebackMentality);
                }
            }
        }
    }

    /// A goal for `team` by agent `scorer`.
    pub(super) fn pds_goal(&mut self, team: usize, scorer: usize, own_goal: bool) {
        let minute = self.clock / 60.0;
        if own_goal {
            if self.pds_roll(scorer, t::RATTLE()) {
                self.pds_add(scorer, Kind::Rattled, self.sens(scorer));
                self.pds_fear(1 - team, scorer);
            }
        } else {
            if self.pds_roll(scorer, t::RUSH()) {
                self.pds_add(scorer, Kind::AdrenalineRush, self.sens(scorer));
            }
            let rating = match_rating(&self.agents[scorer], self.goals);
            if rating >= t::ZONE_RATING() && self.pds_roll(scorer, t::ZONE()) {
                self.pds_add(scorer, Kind::InTheZone, self.sens(scorer));
            }
            // Scoring cures a striker's nerves — and a debutant who scores rides the wave.
            let was_nervous = self.pds_remove(scorer, Kind::NervousDebut);
            self.pds_remove(scorer, Kind::Rattled);
            if was_nervous {
                self.pds_add(scorer, Kind::AdrenalineRush, self.sens(scorer));
            }
        }
        // A late goal that levels or wins it: tired legs find more.
        let diff = i32::from(self.goals[team]) - i32::from(self.goals[1 - team]);
        if minute >= t::SECOND_WIND_MINUTE() && (0..=1).contains(&diff) {
            for i in self.on_pitch(team) {
                if self.pds_add(i, Kind::SecondWind, 1.0) {
                    self.agents[i].fitness = (self.agents[i].fitness + t::SECOND_WIND_ENERGY()).min(1.0);
                    let cap = energy_cap(self.agents[i].fitness);
                    self.agents[i].burst = (self.agents[i].burst + t::SECOND_WIND_ENERGY() * 2.5).min(cap);
                    self.agents[i].burst_cd = 0.0;
                }
            }
        }
        if team == 0 && self.cond.home_advantage && diff.abs() <= 1 {
            for i in self.on_pitch(0) {
                self.pds_add(i, Kind::CrowdSurge, 1.0);
            }
        }
        // The side that conceded: a leader gathers them, or nobody does.
        let other = 1 - team;
        let recent = self
            .pds_marks
            .iter()
            .rev()
            .any(|m| usize::from(m.team) == other && m.kind == Kind::LeadersShout && minute - f32::from(m.minute) < catalyst::LEADER_SHOUT_GAP());
        // Only when the goal hurts: level or behind now.
        if let (false, true, Some((cap, lead))) = (recent, diff >= 0, self.leader(other)) {
            // Whether the leader speaks up depends on how much of a leader he
            // is, not on how easily he is moved (that favoured hotheads).
            let speaks = 0.5 + f32::from(lead.min(100)) / 200.0;
            if lead >= catalyst::LEADER_SHOUT_MIN() && self.rng.chance(f64::from(speaks.min(0.95))) {
                let power = 0.6 + f32::from(lead.min(130)) / 100.0 * 0.5;
                for i in self.on_pitch(other) {
                    if i != cap || lead >= 85 {
                        self.pds_add(i, Kind::LeadersShout, power);
                    }
                    for k in [Kind::Rattled, Kind::ContagiousFear, Kind::NervousDebut, Kind::Deflated] {
                        if self.has_live(i, k) && self.rng.chance(f64::from(f32::from(lead.min(100)) / 100.0)) {
                            self.pds_remove(i, k);
                        }
                    }
                }
            }
        }
    }

    /// A key man rattled and nobody to steady the side: the fear spreads.
    fn pds_fear(&mut self, team: usize, who: usize) {
        let lead = self.leader(team).map(|x| x.1).unwrap_or(0);
        if lead >= catalyst::FEAR_BELOW() {
            return;
        }
        let key = matches!(self.agents[who].slot.position, GK | CB) || match_rating(&self.agents[who], self.goals) >= 7.0;
        if !key {
            return;
        }
        for i in self.on_pitch(team) {
            if i != who && self.pds_roll(i, 0.45) {
                self.pds_add(i, Kind::ContagiousFear, self.sens(i));
            }
        }
    }

    /// A penalty missed or saved.
    pub(super) fn pds_penalty_missed(&mut self, shooter: usize, keeper: Option<usize>) {
        let nervous = self.pds_remove(shooter, Kind::NervousDebut);
        if nervous || self.pds_roll(shooter, t::RATTLE()) {
            self.pds_add(shooter, Kind::Rattled, self.sens(shooter));
            let team = self.agents[shooter].team;
            self.pds_fear(team, shooter);
        }
        if let Some(k) = keeper {
            if self.pds_roll(k, t::RUSH()) {
                self.pds_add(k, Kind::InTheZone, self.sens(k));
            }
        }
    }

    /// A penalty given away.
    pub(super) fn pds_penalty_conceded(&mut self, fouler: usize) {
        let nervous = self.pds_remove(fouler, Kind::NervousDebut);
        if nervous || self.pds_roll(fouler, 0.5 * t::RATTLE()) {
            self.pds_add(fouler, Kind::Rattled, self.sens(fouler) * 0.8);
        }
    }

    /// A first booking: careful, or wound up if he is a hothead.
    pub(super) fn pds_booked(&mut self, i: usize) {
        if self.agents[i].yellow != 1 {
            return;
        }
        if self.agents[i].player.pds.hothead {
            if self.pds_roll(i, 0.6) {
                self.pds_add(i, Kind::SeeingRed, self.sens(i));
            }
        } else {
            let disc = f32::from(self.agents[i].player.discipline.max(40)) / 100.0;
            if self.rng.chance(f64::from((0.5 + 0.4 * disc).min(0.95))) {
                self.pds_add(i, Kind::BookedAndCareful, 1.0);
            }
        }
    }

    /// A big save.
    pub(super) fn pds_save(&mut self, keeper: usize, xg: f32) {
        // `xg` is on the statistics scale: anything from 0.3 (or a
        // penalty) is a big save.
        if xg >= 0.3 && self.pds_roll(keeper, t::RUSH() * 0.6) {
            self.pds_add(keeper, Kind::InTheZone, self.sens(keeper));
        }
    }

    /// A substitute comes on.
    pub(super) fn pds_sub_on(&mut self, i: usize) {
        self.agents[i].live.clear();
        self.pds_refresh(i);
        if self.agents[i].fitness >= 0.85 {
            self.pds_add(i, Kind::FreshLegsSub, 1.0);
        }
        if self.agents[i].player.pds.debut {
            let p = self.sens(i);
            self.pds_add(i, Kind::NervousDebut, p * 0.8);
        }
    }

    /// A team talk or shout landed with `delta` team mood (after scaling).
    pub(super) fn pds_talk(&mut self, team: usize, delta: f32, talk: bool) {
        let power = self.sheets[team].pds.talk_power;
        if delta >= t::TALK_GOOD() {
            let chance = t::TALK_INSPIRE() * power * if talk { 1.0 } else { 0.5 } * (delta / 0.75).min(1.3);
            for i in self.on_pitch(team) {
                if self.pds_roll(i, chance) {
                    self.pds_add(i, Kind::InspiredTalk, self.sens(i) * power);
                }
                self.pds_remove(i, Kind::Deflated);
            }
        } else if delta <= -0.15 {
            for i in self.on_pitch(team) {
                if self.pds_roll(i, 0.25 / power) {
                    self.pds_add(i, Kind::Deflated, self.sens(i));
                }
            }
        }
    }

    /// A one-to-one word: settle him, or rattle him.
    pub(super) fn pds_word(&mut self, i: usize, shout: Shout, delta: f32) {
        if delta < -0.25 && matches!(shout, Shout::DemandMore | Shout::Rage) {
            let chance = if matches!(shout, Shout::Rage) { 0.85 } else { 0.6 };
            if self.pds_roll(i, chance) {
                self.pds_add(i, Kind::Rattled, self.sens(i));
            }
            return;
        }
        if matches!(shout, Shout::Encourage | Shout::CalmDown | Shout::Focus) {
            let power = self.sheets[self.agents[i].team].pds.talk_power;
            for k in [Kind::Rattled, Kind::SeeingRed, Kind::NervousDebut, Kind::ContagiousFear, Kind::Deflated] {
                if self.has_live(i, k) && self.rng.chance(f64::from((0.65 * power).min(0.95))) {
                    self.pds_remove(i, k);
                }
            }
        }
    }

    /// The states each player has right now, for the live screen.
    pub(super) fn live_tags(&self, i: usize) -> Vec<Kind> {
        self.agents[i].live.iter().map(|s| s.kind).collect()
    }

    /// Whether agent `i` currently carries state `kind` (pre-match or live).
    pub(super) fn has_pds(&self, i: usize, kind: Kind) -> bool {
        let a = &self.agents[i];
        a.live.iter().any(|s| s.kind == kind) || a.player.pds.states.iter().any(|s| s.kind == kind)
    }

    /// On-pitch behavioral modifiers derived from a player's active PDS states:
    /// shot greed, dribble selfishness, duel caution/recklessness, foul risk,
    /// and defensive tracking effort.
    pub(super) fn pds_behavior(&self, i: usize) -> PdsBehavior {
        use crate::pds::tuning::behavior as b;
        let has = |k: Kind| self.has_pds(i, k);
        let selfish = has(Kind::PointToProve) || has(Kind::ContractYear) || has(Kind::MediaDarling);
        let shot_greed = if selfish || has(Kind::HatTrickHero) || has(Kind::LegendNight) {
            b::SHOT_GREED()
        } else {
            1.0
        };
        let dribble_greed = if has(Kind::PointToProve) || has(Kind::MediaDarling) || has(Kind::InTheZone) || has(Kind::LegendNight) || has(Kind::AdrenalineRush) {
            b::DRIBBLE_GREED()
        } else {
            1.0
        };
        let pass_mult = if selfish { b::SELFISH_PASS() } else { 1.0 };
        let duel_commit = if has(Kind::SeeingRed) || has(Kind::RevengeMatch) || has(Kind::DerbyFever) {
            b::RECKLESS_TACKLE()
        } else if has(Kind::FearOfInjury) || has(Kind::BookedAndCareful) {
            b::DUEL_CAUTION()
        } else {
            1.0
        };
        let foul_risk = if has(Kind::SeeingRed) || has(Kind::RevengeMatch) || has(Kind::DerbyFever) || has(Kind::Frustrated) {
            b::RECKLESS_FOUL()
        } else if has(Kind::BookedAndCareful) {
            0.82
        } else {
            1.0
        };
        let def_track = if has(Kind::Complacent) || has(Kind::ComplacentLead) || has(Kind::HolidayMode) || has(Kind::WantsOut) || has(Kind::Exiled) {
            b::LAZY_TRACK()
        } else if has(Kind::ComebackMentality) || has(Kind::SecondWind) || has(Kind::SiegeMentality) {
            1.08
        } else {
            1.0
        };
        PdsBehavior { shot_greed, dribble_greed, pass_mult, duel_commit, foul_risk, def_track }
    }
}

/// On-pitch decision and movement multipliers from PDS states.
#[derive(Clone, Copy, Debug)]
pub(super) struct PdsBehavior {
    pub shot_greed: f32,
    pub dribble_greed: f32,
    pub pass_mult: f32,
    pub duel_commit: f32,
    pub foul_risk: f32,
    pub def_track: f32,
}
