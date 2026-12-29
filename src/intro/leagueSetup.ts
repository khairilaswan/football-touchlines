import type { Id } from "../types";
import type { LeagueChoice } from "./types";

export interface NationGroup {
  code: string;
  name: string;
  leagues: LeagueChoice[];
  playableLeagues: LeagueChoice[];
  defaultOn: boolean;
}

export interface ActiveNationRow {
  code: string;
  name: string;
  /** All leagues in this nation ordered from top tier down. */
  leagues: LeagueChoice[];
  /** Currently active leagues in this nation. */
  activeLeagues: LeagueChoice[];
  /** Number of top tiers currently active (1..leagues.length). */
  depth: number;
  /** Whether the active leagues in this nation include playable leagues. */
  playable: boolean;
  /** True if the player's selected club plays in this nation. */
  lockedByClub: boolean;
  /** Total players across active leagues in this nation. */
  activePlayers: number;
}

export interface PcSpec {
  ramGb: number;
  cpuThreads: number;
  gpuName: string | null;
}

export interface SpeedEstimate {
  stars: 1 | 2 | 3 | 4 | 5;
  label: "Very Fast" | "Fast" | "Balanced" | "Demanding" | "Heavy";
  detail: string;
  activeLeagues: number;
  totalLeagues: number;
  activePlayers: number;
  totalPlayers: number;
  activeNations: number;
}

export function groupLeaguesByNation(leagues: readonly LeagueChoice[]): NationGroup[] {
  const map = new Map<string, NationGroup>();
  for (const l of leagues) {
    let g = map.get(l.nation);
    if (!g) {
      g = { code: l.nation, name: l.nation_name, leagues: [], playableLeagues: [], defaultOn: false };
      map.set(l.nation, g);
    }
    g.leagues.push(l);
    if (l.playable) g.playableLeagues.push(l);
    if (l.default_on) g.defaultOn = true;
  }
  for (const g of map.values()) {
    g.leagues.sort((a, b) => (a.tier ?? 99) - (b.tier ?? 99) || a.name.localeCompare(b.name));
    g.playableLeagues.sort((a, b) => (a.tier ?? 99) - (b.tier ?? 99) || a.name.localeCompare(b.name));
  }
  return [...map.values()];
}

export function buildActiveNationRows(
  groups: readonly NationGroup[],
  activeIds: ReadonlySet<Id>,
  clubLeagueId: Id | null,
): ActiveNationRow[] {
  const rows: ActiveNationRow[] = [];
  for (const g of groups) {
    const activeLeagues = g.leagues.filter((l) => activeIds.has(l.id));
    const lockedByClub = clubLeagueId !== null && g.leagues.some((l) => l.id === clubLeagueId);
    if (activeLeagues.length === 0 && !lockedByClub) continue;

    // Determine highest active index so the depth dropdown reflects lowest included division
    let depth = activeLeagues.length;
    for (let i = g.leagues.length - 1; i >= 0; i--) {
      if (activeIds.has(g.leagues[i].id) || g.leagues[i].id === clubLeagueId) {
        depth = i + 1;
        break;
      }
    }

    rows.push({
      code: g.code,
      name: g.name,
      leagues: g.leagues,
      activeLeagues,
      depth: Math.max(1, depth),
      playable: activeLeagues.some((l) => l.playable) || lockedByClub,
      lockedByClub,
      activePlayers: activeLeagues.reduce((sum, l) => sum + l.players, 0),
    });
  }
  // Keep user's club nation at the top for clarity
  rows.sort((a, b) => Number(b.lockedByClub) - Number(a.lockedByClub) || a.name.localeCompare(b.name));
  return rows;
}

/** Set how many top divisions of a nation are active (cumulative from tier 1 down). */
export function setNationDepth(
  activeIds: ReadonlySet<Id>,
  group: NationGroup,
  depth: number,
  clubLeagueId: Id | null,
): Set<Id> {
  const next = new Set(activeIds);
  const clamped = Math.max(1, Math.min(group.leagues.length, depth));
  group.leagues.forEach((l, idx) => {
    const mustKeep = clubLeagueId !== null && l.id === clubLeagueId;
    if (idx < clamped || mustKeep) next.add(l.id);
    else next.delete(l.id);
  });
  return next;
}

/** Add a nation with its top tier (or recommended tiers if defaultOn). */
export function addNationToActive(activeIds: ReadonlySet<Id>, group: NationGroup): Set<Id> {
  const next = new Set(activeIds);
  const defaults = group.leagues.filter((l) => l.default_on);
  if (defaults.length > 0) {
    defaults.forEach((l) => next.add(l.id));
  } else if (group.leagues[0]) {
    next.add(group.leagues[0].id);
  }
  return next;
}

/** Remove all leagues of a nation unless it contains the player's selected club. */
export function removeNationFromActive(
  activeIds: ReadonlySet<Id>,
  group: NationGroup,
  clubLeagueId: Id | null,
): Set<Id> {
  if (clubLeagueId !== null && group.leagues.some((l) => l.id === clubLeagueId)) {
    return new Set(activeIds);
  }
  const next = new Set(activeIds);
  group.leagues.forEach((l) => next.delete(l.id));
  return next;
}

/** Filter nation groups by nation name, code, or any league name inside that nation. */
export function filterNationGroups(groups: readonly NationGroup[], query: string): NationGroup[] {
  const q = query.trim().toLowerCase();
  if (!q) return [...groups];
  return groups.filter(
    (g) =>
      g.name.toLowerCase().includes(q) ||
      g.code.toLowerCase().includes(q) ||
      g.leagues.some((l) => l.name.toLowerCase().includes(q)),
  );
}

export type MatchDetailPreset = "fast" | "division_and_key_ties" | "nation_and_majors";

export interface MatchDetailOption {
  value: MatchDetailPreset;
  label: string;
  hint: string;
}

export const MATCH_DETAIL_OPTIONS: readonly MatchDetailOption[] = [
  {
    value: "division_and_key_ties",
    label: "Your division + key ties (Recommended)",
    hint: "Full 2D engine for your league plus cup, continental & international late knockouts.",
  },
  {
    value: "fast",
    label: "Fast (your matches only)",
    hint: "Quick sim for all AI matches — fastest turn transitions.",
  },
  {
    value: "nation_and_majors",
    label: "Home nation + major knockouts",
    hint: "Full 2D engine for every active tier in your nation plus major knockouts.",
  },
];

/**
 * Estimates simulation turn speed from full-detail active players, a small
 * lightweight share for background leagues, and the selected Match Engine
 * Detail preset, weighted against the player's actual PC hardware.
 */
export function estimateGameSpeed(
  leagues: readonly LeagueChoice[],
  activeIds: ReadonlySet<Id>,
  spec: PcSpec,
  matchDetail: MatchDetailPreset = "fast",
): SpeedEstimate {
  const active = leagues.filter((l) => activeIds.has(l.id));
  const activePlayers = active.reduce((s, l) => s + l.players, 0);
  const totalPlayers = leagues.reduce((s, l) => s + l.players, 0);
  const backgroundPlayers = Math.max(0, totalPlayers - activePlayers);
  const activeNations = new Set(active.map((l) => l.nation)).size;

  // Hardware capacity score: baseline 1.0 = 8 CPU threads & 16 GB RAM
  const threads = Math.max(2, spec.cpuThreads || 8);
  const ramGb = Math.max(4, spec.ramGb || 16);
  const cpuFactor = Math.max(0.55, Math.min(2.0, threads / 8));
  const ramFactor = Math.max(0.7, Math.min(1.45, 0.75 + 0.19 * Math.log2(ramGb / 8)));
  const capacity = cpuFactor * 0.72 + ramFactor * 0.28;

  // Full-detail leagues carry full world-sim cost; unselected nations run lightly (~10% overhead).
  // Match Engine Detail adds CPU-bound work (scaled by thread count, not RAM).
  const enginePenalty =
    matchDetail === "nation_and_majors"
      ? 16500 / cpuFactor
      : matchDetail === "division_and_key_ties"
        ? 3800 / cpuFactor
        : 0;
  const rawLoad = activePlayers + backgroundPlayers * 0.1 + active.length * 35;
  const effectiveLoad = rawLoad / capacity + enginePenalty;

  let stars: 1 | 2 | 3 | 4 | 5 = 5;
  let label: SpeedEstimate["label"] = "Very Fast";
  let detail = `Instant turn transitions — easily within your PC's ${ramGb} GB RAM and ${threads}-thread capacity.`;

  if (effectiveLoad > 46000) {
    stars = 1;
    label = "Heavy";
    detail = `Maximum world load for ${threads} threads / ${ramGb} GB RAM. Expect noticeably longer pauses between matchdays.`;
  } else if (effectiveLoad > 35000) {
    stars = 2;
    label = "Demanding";
    detail = `Very dense simulation scope. Weekly processing will slow down on ${threads} threads.`;
  } else if (effectiveLoad > 24500) {
    stars = 3;
    label = "Balanced";
    detail = `Broad global coverage with moderate processing breaks on your ${ramGb} GB RAM / ${threads}-thread PC.`;
  } else if (effectiveLoad > 14500) {
    stars = 4;
    label = "Fast";
    detail = `Brief processing breaks — your ${ramGb} GB RAM / ${threads}-thread PC handles this setup smoothly.`;
  }

  return {
    stars,
    label,
    detail,
    activeLeagues: active.length,
    totalLeagues: leagues.length,
    activePlayers,
    totalPlayers,
    activeNations,
  };
}
