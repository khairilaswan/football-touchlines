import test from "node:test";
import assert from "node:assert/strict";
import {
  buildClubHeaderData,
  buildCompetitionHeaderData,
  buildPlayerHeaderData,
  deriveClubCaptain,
  deriveCompetitionReputation,
  formatShortDate,
} from "./broadcastEntityAdapters";
import type { CompetitionDetail, LeagueStats, PlayerProfile } from "../types";
import type { ClubPage } from "../recruitment/types";

test("deriveClubCaptain prefers explicit tactics captainId and falls back to senior established regular", () => {
  const squad = [
    { id: 1, name: "Teen Wonder", age: 18, apps: 25, ability: 82 },
    { id: 2, name: "Senior Regular", age: 29, apps: 30, ability: 85 },
    { id: 3, name: "Club Captain", age: 27, apps: 18, ability: 84 },
  ];
  assert.deepEqual(deriveClubCaptain(squad, 3), { id: 3, name: "Club Captain" });
  assert.deepEqual(deriveClubCaptain(squad, null), { id: 2, name: "Senior Regular" });
  assert.deepEqual(deriveClubCaptain([], null), { id: null, name: "Unassigned" });
});

test("buildClubHeaderData maps Manager & Captain, Reputation, Budgets, and Predicted Finish", () => {
  const page = {
    club: {
      id: 1,
      name: "North London FC",
      short_name: "NLD",
      code: "NLD",
      nickname: "The Gunners",
      town: "London",
      region: "London",
      nation: "ENG",
      founded: 1886,
      tier: 1,
      reputation: 92,
      fan_base: 120000,
      colours: ["Red", "White"],
      home_kit: { primary: "#dc2626", secondary: "#ffffff", pattern: "plain" },
      away_kit: { primary: "#0f172a", secondary: "#d4ff00", pattern: "plain" },
      finances: { balance: 142_000_000, wage_budget_weekly: 3_100_000, transfer_budget: 84_500_000 },
      stadium_id: 1,
      rival_ids: [],
    },
    own: true,
    kit: { primary: "#dc2626", secondary: "#ffffff", pattern: "plain", crest: 1, code: "NLD" },
    away_kit: { primary: "#0f172a", secondary: "#d4ff00", pattern: "plain", crest: 1, code: "NLD" },
    competition_id: 1,
    competition: "Premier Division",
    reputation_word: "Worldwide",
    standing: {
      competition_id: 1,
      competition: "Premier Division",
      position: 1,
      of: 20,
      played: 28,
      points: 68,
      goal_difference: 41,
      form: "WWDWL",
    },
    expected_position: 2,
    manager: [10, "M. Alvarez"],
    stadium: { name: "Ashburton Park", capacity: 60704, pitch_length_m: 105, pitch_width_m: 68, surface: "grass", covered_pct: 100, opened: 2006, town: "London" },
    owner: null,
    location: { town: "London", region: "London", country: "England", population_k: 9000, half: "South", neighbours: [] },
    rivals: [],
    finances: { balance: 142_000_000, wage_budget_weekly: 3_100_000, transfer_budget: 84_500_000 },
    finance_word: "Rich",
    wage_bill_weekly: 2_800_000,
    squad_value: 800_000_000,
    average_age: 25.4,
    squad: [
      { id: 101, name: "M. Lindholm", age: 26, apps: 28, ability: 90 } as unknown as ClubPage["squad"][number],
    ],
    youth: [],
    loaned_out: [],
    staff: [],
    fixtures: [],
    history: [],
    honours: [],
    moves: [],
    biggest_win: null,
    worst_defeat: null,
    can_scout: false,
    scouted_by: null,
  } as ClubPage;

  const data = buildClubHeaderData(page, 101);
  assert.equal(data.managerName, "M. Alvarez");
  assert.equal(data.captainName, "M. Lindholm");
  assert.equal(data.reputationWord, "Worldwide");
  assert.equal(data.reputationStars, 4.5);
  assert.equal(data.predictedFinishText, "2nd");
  assert.deepEqual(data.formPips, ["W", "W", "D", "W", "L"]);
  assert.equal(data.fedCode, "FA");
});

test("buildCompetitionHeaderData selects Best GK, Best DEF, Best MID, Best ST, Best Team, and Reputation", () => {
  const detail: CompetitionDetail = {
    title: "Premier Division",
    subtitle: "Top flight · England",
    kind: "league",
    nation: "ENG",
    nation_name: "England",
    intl_key: null,
    competition_id: 1,
    rules: [["Reputation", "195"]],
    table: {
      competition_id: 1,
      name: "Premier Division",
      rows: [
        { position: 1, club_id: 1, club: "North London FC", played: 28, won: 21, drawn: 5, lost: 2, goals_for: 64, goals_against: 23, goal_difference: 41, points: 68, form: "WWDWW", zone: "champions" },
      ],
    },
    cup: null,
    fixtures: [],
    intl_groups: [],
    intl_fixtures: [],
    top_scorers: [],
    top_assists: [],
    top_rated: [],
    past_winners: [],
  };

  const stats: LeagueStats = {
    competition_id: 1,
    name: "Premier Division",
    players: [
      { player_id: 1, name: "D. Rayera", club_id: 1, club: "North London FC", position: "GK", age: 29, apps: 28, starts: 28, minutes: 2520, goals: 0, assists: 0, average_rating: 7.42, yellow: 1, red: 0, clean_sheets: 15, best: 2, overall: 86 },
      { player_id: 11, name: "A. Becker", club_id: 2, club: "Merseyside Reds", position: "GK", age: 31, apps: 20, starts: 20, minutes: 1800, goals: 0, assists: 0, average_rating: 7.10, yellow: 0, red: 0, clean_sheets: 9, best: 1, overall: 91 },
      { player_id: 2, name: "W. Salibane", club_id: 1, club: "North London FC", position: "CB", age: 24, apps: 27, starts: 27, minutes: 2430, goals: 2, assists: 1, average_rating: 7.64, yellow: 3, red: 0, clean_sheets: 14, best: 4, overall: 89 },
      { player_id: 3, name: "M. Lindholm", club_id: 1, club: "North London FC", position: "CM", age: 26, apps: 26, starts: 26, minutes: 2290, goals: 8, assists: 14, average_rating: 7.75, yellow: 2, red: 0, clean_sheets: 0, best: 6, overall: 90 },
      { player_id: 4, name: "K. Moreau", club_id: 2, club: "Merseyside Reds", position: "ST", age: 27, apps: 28, starts: 27, minutes: 2410, goals: 24, assists: 6, average_rating: 7.68, yellow: 1, red: 0, clean_sheets: 0, best: 7, overall: 93 },
    ],
    teams: [],
    home: [],
    away: [],
    form: [],
  };

  // Default mode ("ovr") selects highest OVR even when another player has better average rating
  const ovrOut = buildCompetitionHeaderData(detail, stats);
  assert.equal(ovrOut.bestGk.name, "A. Becker");
  assert.equal(ovrOut.bestGk.subtext, "91 OVR · Merseyside Reds");
  assert.equal(ovrOut.bestDef.name, "W. Salibane");
  assert.equal(ovrOut.bestMid.name, "M. Lindholm");
  assert.equal(ovrOut.bestFwd.name, "K. Moreau");
  assert.equal(ovrOut.bestTeam.name, "North London FC");
  assert.equal(ovrOut.bestTeam.subtext, "68 pts · +41 GD");
  assert.equal(ovrOut.reputationScore, 195);
  assert.equal(ovrOut.reputationStars, 5);

  // Explicit ovr_leaders on detail works even at 0 matches played (no leagueStats)
  const preSeasonDetail: CompetitionDetail = {
    ...detail,
    ovr_leaders: [
      { bucket: "gk", player_id: 11, name: "A. Becker", club_id: 2, club: "Merseyside Reds", position: "GK", overall: 91 },
      { bucket: "def", player_id: 2, name: "W. Salibane", club_id: 1, club: "North London FC", position: "CB", overall: 89 },
      { bucket: "mid", player_id: 3, name: "M. Lindholm", club_id: 1, club: "North London FC", position: "CM", overall: 90 },
      { bucket: "fwd", player_id: 4, name: "K. Moreau", club_id: 2, club: "Merseyside Reds", position: "ST", overall: 93 },
    ],
  };
  const preOut = buildCompetitionHeaderData(preSeasonDetail, null, "ovr");
  assert.equal(preOut.bestGk.name, "A. Becker");
  assert.equal(preOut.bestFwd.subtext, "93 OVR · Merseyside Reds");

  // Form mode selects season rating & stat leaders
  const formOut = buildCompetitionHeaderData(detail, stats, "form");
  assert.equal(formOut.bestGk.name, "D. Rayera");
  assert.equal(formOut.bestGk.subtext, "15 CS · 7.42 Avg");
  assert.equal(formOut.bestDef.name, "W. Salibane");
  assert.equal(formOut.bestMid.name, "M. Lindholm");
  assert.equal(formOut.bestFwd.name, "K. Moreau");

  const cupRep = deriveCompetitionReputation({ ...detail, kind: "continental", rules: [], cup: { level: 1 } as unknown as CompetitionDetail["cup"] });
  assert.equal(cupRep.score, 196);
  assert.equal(cupRep.stars, 5);
});

test("buildPlayerHeaderData computes Appearance, Goal & Assist, Est. Cost, Contract, and Reputation", () => {
  const profile = {
    detail: {
      player: {
        id: 42,
        person: { first_name: "Kylian", last_name: "Moreau", birth_date: "1998-12-20", nationality: "FRA" },
        position: "ST",
        other_positions: ["LW", "AM"],
        foot: "right",
        ability: 96,
        attributes: {},
        hidden: {},
        appearance: { height_cm: 178, weight_kg: 75, build: "athletic", skin_tone: 4, hair_style: "Buzz", hair_colour: "Black", face_seed: 1 },
        contract: { wage_weekly: 577_000, expires: "2029-06-30", squad_number: 10 },
        value: 150_000_000,
        reputation: { home: 98, current: 97, world: 97 },
      },
      age: 27,
      club: [1, "Castilla Royal C.F."],
      agent: "F. Lamari",
      attribute_names: [],
      kit: ["#1e40af", "#facc15"],
    },
    own: false,
    condition: 0.94,
    injury_days: 0,
    suspended: 0,
    season: [
      { competition_id: 1, competition: "League", apps: 26, starts: 24, minutes: 2160, goals: 19, assists: 7, average_rating: 7.7, yellow: 2, red: 0, clean_sheets: 0, best: 6 },
      { competition_id: 2, competition: "Cup", apps: 8, starts: 7, minutes: 580, goals: 5, assists: 2, average_rating: 7.6, yellow: 0, red: 0, clean_sheets: 0, best: 2 },
    ],
    history: [],
    positions: [],
    roles: [],
    strengths: [],
    weaknesses: [],
    personality: [],
    potential_hint: "World-class",
    listed: false,
    loan_listed: false,
    knowledge: 100,
    attribute_ranges: null,
    ability_range: null,
    potential_range: null,
    traits: [],
    hidden_known: true,
  } as unknown as PlayerProfile;

  const out = buildPlayerHeaderData(profile);
  assert.equal(out.fullName, "Kylian Moreau");
  assert.equal(out.plateLabel, "ST");
  assert.equal(out.plateTone, "att");
  assert.equal(out.appearanceValue, "34");
  assert.match(out.appearanceSubtext, /31 starts/);
  assert.equal(out.goalAssistValue, "24G · 9A");
  assert.match(out.goalAssistSubtext, /7\.68 Avg/);
  assert.match(out.estCostSubtext, /Wage/);
  assert.equal(out.contractValue, "30 Jun 2029");
  assert.equal(formatShortDate("2001-09-05"), "5 Sep 2001");
  assert.equal(out.reputationLabelText, "Worldwide");
  assert.equal(out.reputationStars, 5);
  assert.equal(out.statusTag, null);
});
