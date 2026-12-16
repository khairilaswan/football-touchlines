import type { Id, KitView } from "../types";

export interface YouthTableRowView {
  position: number;
  club_id: Id;
  team: string;
  kit: KitView;
  played: number;
  won: number;
  drawn: number;
  lost: number;
  goals_for: number;
  goals_against: number;
  gd: number;
  points: number;
  form: string[];
  is_mine: boolean;
  in_playoff: boolean;
}

export interface YouthGroupTableView {
  name: string;
  rows: YouthTableRowView[];
}

export interface YouthFixtureView {
  id: number;
  date: string;
  round: number;
  stage: string;
  round_label: string;
  group: number;
  home_id: Id;
  home_name: string;
  home_kit: KitView;
  away_id: Id;
  away_name: string;
  away_kit: KitView;
  home_goals: number | null;
  away_goals: number | null;
  penalties: [number, number] | null;
  extra_time: boolean;
  involves_mine: boolean;
}

export interface YouthStatLeaderView {
  player_id: Id;
  player_name: string;
  club_id: Id;
  club_name: string;
  position: string;
  age: number;
  apps: number;
  minutes: number;
  goals: number;
  assists: number;
  avg_rating: number | null;
  is_mine: boolean;
}

export interface YouthOurPlayerView {
  player_id: Id;
  player_name: string;
  position: string;
  age: number;
  comp_id: Id;
  comp_name: string;
  apps: number;
  minutes: number;
  goals: number;
  assists: number;
  avg_rating: number | null;
  trialist: boolean;
}

export interface YouthKoRoundView {
  key: string;
  name: string;
  fixtures: YouthFixtureView[];
}

export interface YouthCompDetailView {
  id: Id;
  name: string;
  age: string;
  tier: string;
  nation: string;
  nation_name: string;
  format_text: string;
  stage: string;
  stage_label: string;
  playoff: number;
  is_mine: boolean;
  winner_name: string | null;
  groups: YouthGroupTableView[];
  fixtures: YouthFixtureView[];
  knockouts: YouthKoRoundView[];
  top_scorers: YouthStatLeaderView[];
  top_assists: YouthStatLeaderView[];
  top_ratings: YouthStatLeaderView[];
}

export interface YouthIntlGroupRowView {
  position: number;
  code: string;
  name: string;
  played: number;
  gf: number;
  ga: number;
  points: number;
}

export interface YouthIntlGroupView {
  name: string;
  rows: YouthIntlGroupRowView[];
}

export interface YouthIntlMatchView {
  date: string;
  stage: string;
  home_code: string;
  home_name: string;
  away_code: string;
  away_name: string;
  score: string;
}

export interface YouthIntlEditionView {
  key: string;
  name: string;
  year: number;
  stage_label: string;
  hosts: string;
  size: number;
  winner: string | null;
  groups: YouthIntlGroupView[];
  matches: YouthIntlMatchView[];
}

export interface YouthCapView {
  player_id: Id;
  player_name: string;
  nation: string;
  nation_name: string;
  caps: number;
  goals: number;
}

export interface YouthHonourView {
  year: number;
  comp_id: Id;
  competition: string;
  winner_id: Id;
  winner: string;
  runner_up: string;
}

export interface YouthIntlHonourView {
  year: number;
  tournament: string;
  winner_code: string;
  winner: string;
  runner_up: string;
}

export interface YouthCompsHubView {
  my_club_id: Id;
  my_club_name: string;
  season: number;
  comps: YouthCompDetailView[];
  our_players: YouthOurPlayerView[];
  internationals: YouthIntlEditionView[];
  our_youth_caps: YouthCapView[];
  club_honours: YouthHonourView[];
  intl_honours: YouthIntlHonourView[];
}

export type FixtureStatusFilter = "all" | "upcoming" | "results";

export function isPlayedFixture(f: YouthFixtureView): boolean {
  return f.home_goals !== null && f.away_goals !== null;
}

export function getUpcomingFixtures(
  fixtures: YouthFixtureView[],
  preferMine: boolean,
  limit = 6,
): YouthFixtureView[] {
  const upcoming = fixtures.filter((f) => !isPlayedFixture(f));
  const mine = preferMine ? upcoming.filter((f) => f.involves_mine) : [];
  const pool = mine.length > 0 ? mine : upcoming;
  return [...pool]
    .sort((a, b) => a.date.localeCompare(b.date) || a.id - b.id)
    .slice(0, limit);
}

export function getRecentResults(
  fixtures: YouthFixtureView[],
  preferMine: boolean,
  limit = 6,
): YouthFixtureView[] {
  const played = fixtures.filter(isPlayedFixture);
  const mine = preferMine ? played.filter((f) => f.involves_mine) : [];
  const pool = mine.length > 0 ? mine : played;
  return [...pool]
    .sort((a, b) => b.date.localeCompare(a.date) || b.id - a.id)
    .slice(0, limit);
}

export function getUniqueRounds(fixtures: YouthFixtureView[]): string[] {
  const seen = new Set<string>();
  const out: string[] = [];
  for (const f of fixtures) {
    if (!seen.has(f.round_label)) {
      seen.add(f.round_label);
      out.push(f.round_label);
    }
  }
  return out;
}

export function filterYouthFixtures(
  fixtures: YouthFixtureView[],
  opts: { myClubOnly: boolean; roundLabel: string; status: FixtureStatusFilter },
): YouthFixtureView[] {
  return fixtures.filter((f) => {
    if (opts.myClubOnly && !f.involves_mine) return false;
    if (opts.roundLabel && f.round_label !== opts.roundLabel) return false;
    if (opts.status === "upcoming" && isPlayedFixture(f)) return false;
    if (opts.status === "results" && !isPlayedFixture(f)) return false;
    return true;
  });
}

export function findMyStanding(comp: YouthCompDetailView): YouthTableRowView | null {
  for (const g of comp.groups) {
    const found = g.rows.find((r) => r.is_mine);
    if (found) return found;
  }
  return null;
}

export function formatScoreline(f: YouthFixtureView): string {
  if (f.home_goals === null || f.away_goals === null) return "v";
  let s = `${f.home_goals} – ${f.away_goals}`;
  if (f.penalties) s += ` (${f.penalties[0]}–${f.penalties[1]}p)`;
  else if (f.extra_time) s += " (aet)";
  return s;
}
