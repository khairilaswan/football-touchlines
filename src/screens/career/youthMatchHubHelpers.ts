import type { Id, KitView } from "../../types";
import type {
  YouthCompDetailView,
  YouthCompsHubView,
  YouthFixtureView,
  YouthGroupTableView,
  YouthOurPlayerView,
  YouthTableRowView,
} from "../../pages/youthCompsHelpers";
import { findMyStanding, getRecentResults, getUpcomingFixtures, isPlayedFixture } from "../../pages/youthCompsHelpers";

export interface YouthNextMatchHero {
  fixtureId: number;
  date: string;
  roundLabel: string;
  isHome: boolean;
  myClubId: Id;
  myName: string;
  myKit: KitView;
  opponentId: Id;
  opponentName: string;
  opponentKit: KitView;
}

export interface YouthRecentResultItem {
  fixtureId: number;
  date: string;
  roundLabel: string;
  isHome: boolean;
  opponentId: Id;
  opponentName: string;
  opponentKit: KitView;
  goalsFor: number;
  goalsAgainst: number;
  outcome: "W" | "D" | "L";
}

export interface YouthMatchHubModel {
  comp: YouthCompDetailView | null;
  group: YouthGroupTableView | null;
  standing: YouthTableRowView | null;
  nextMatch: YouthNextMatchHero | null;
  upcoming: YouthFixtureView[];
  recent: YouthRecentResultItem[];
  topPerformers: YouthOurPlayerView[];
}

function matchesTeamAge(comp: YouthCompDetailView, team: "reserve" | "youth"): boolean {
  const age = `${comp.age} ${comp.name}`.toLowerCase();
  if (team === "reserve") {
    return (
      age.includes("u21") ||
      age.includes("u23") ||
      age.includes("premier league 2") ||
      age.includes("reserve") ||
      age.includes("primavera") ||
      age.includes("b team")
    );
  }
  return age.includes("u18") || age.includes("u19") || age.includes("u17") || age.includes("under-18");
}

/**
 * Picks the primary divisional league competition for either the user's U21/Reserves
 * (`team === "reserve"`) or U18 Squad (`team === "youth"`).
 */
export function findYouthCompForTeam(
  hub: YouthCompsHubView | null | undefined,
  team: "reserve" | "youth",
): YouthCompDetailView | null {
  if (!hub || !Array.isArray(hub.comps)) return null;
  const mine = hub.comps.filter((c) => c.is_mine);
  const mineMatch = mine.find((c) => matchesTeamAge(c, team));
  if (mineMatch) return mineMatch;
  if (mine.length > 0) {
    return team === "youth" && mine.length > 1 ? mine[1] : mine[0];
  }
  return hub.comps.find((c) => matchesTeamAge(c, team)) ?? hub.comps[0] ?? null;
}

/** Builds a clean view-model for the Broadcast V4 U21/U18 Match Hub. */
export function buildYouthMatchHubModel(
  hub: YouthCompsHubView | null | undefined,
  team: "reserve" | "youth",
): YouthMatchHubModel {
  const comp = findYouthCompForTeam(hub, team);
  if (!comp) {
    return {
      comp: null,
      group: null,
      standing: null,
      nextMatch: null,
      upcoming: [],
      recent: [],
      topPerformers: [],
    };
  }

  const group =
    comp.groups.find((g) => g.rows.some((r) => r.is_mine)) ??
    comp.groups[0] ??
    null;
  const standing = findMyStanding(comp);
  const myClubId = standing?.club_id ?? null;

  const myUpcoming = getUpcomingFixtures(comp.fixtures, true, 6);
  const myRecentRaw = getRecentResults(comp.fixtures, true, 6);

  let nextMatch: YouthNextMatchHero | null = null;
  if (myUpcoming.length > 0) {
    const f = myUpcoming[0];
    const isHome = myClubId !== null ? f.home_id === myClubId : true;
    nextMatch = {
      fixtureId: f.id,
      date: f.date,
      roundLabel: f.round_label,
      isHome,
      myClubId: isHome ? f.home_id : f.away_id,
      myName: isHome ? f.home_name : f.away_name,
      myKit: isHome ? f.home_kit : f.away_kit,
      opponentId: isHome ? f.away_id : f.home_id,
      opponentName: isHome ? f.away_name : f.home_name,
      opponentKit: isHome ? f.away_kit : f.home_kit,
    };
  }

  const recent: YouthRecentResultItem[] = myRecentRaw
    .filter((f) => isPlayedFixture(f))
    .map((f) => {
      const isHome = myClubId !== null ? f.home_id === myClubId : true;
      const goalsFor = (isHome ? f.home_goals : f.away_goals) ?? 0;
      const goalsAgainst = (isHome ? f.away_goals : f.home_goals) ?? 0;
      const outcome: "W" | "D" | "L" =
        goalsFor > goalsAgainst ? "W" : goalsFor < goalsAgainst ? "L" : "D";
      return {
        fixtureId: f.id,
        date: f.date,
        roundLabel: f.round_label,
        isHome,
        opponentId: isHome ? f.away_id : f.home_id,
        opponentName: isHome ? f.away_name : f.home_name,
        opponentKit: isHome ? f.away_kit : f.home_kit,
        goalsFor,
        goalsAgainst,
        outcome,
      };
    });

  const compPlayers = (hub?.our_players ?? []).filter((p) => p.comp_id === comp.id);
  const pool = compPlayers.length > 0 ? compPlayers : (hub?.our_players ?? []);
  const topPerformers = [...pool]
    .sort((a, b) => {
      const ra = a.avg_rating ?? 0;
      const rb = b.avg_rating ?? 0;
      if (rb !== ra) return rb - ra;
      if (b.goals !== a.goals) return b.goals - a.goals;
      return b.apps - a.apps;
    })
    .slice(0, 5);

  return {
    comp,
    group,
    standing,
    nextMatch,
    upcoming: myUpcoming,
    recent,
    topPerformers,
  };
}
