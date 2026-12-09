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

/**
 * Estimates simulation turn speed from active player/league load weighted
 * against the player's actual PC hardware (CPU threads + RAM).
 */
export function estimateGameSpeed(
  leagues: readonly LeagueChoice[],
  activeIds: ReadonlySet<Id>,
  spec: PcSpec,
): SpeedEstimate {
  const active = leagues.filter((l) => activeIds.has(l.id));
  const activePlayers = active.reduce((s, l) => s + l.players, 0);
  const totalPlayers = leagues.reduce((s, l) => s + l.players, 0);
  const activeNations = new Set(active.map((l) => l.nation)).size;

  // Hardware capacity score: baseline 1.0 = 8 threads & 16 GB RAM
  const cpuFactor = Math.max(0.55, Math.min(1.65, (spec.cpuThreads || 8) / 8));
  const ramFactor = Math.max(0.65, Math.min(1.4, (spec.ramGb || 16) / 16));
  const capacity = cpuFactor * 0.65 + ramFactor * 0.35;

  // Normalized load score
  const rawLoad = activePlayers + active.length * 140;
  const effectiveLoad = rawLoad / capacity;

  let stars: 1 | 2 | 3 | 4 | 5 = 5;
  let label: SpeedEstimate["label"] = "Very Fast";
  let detail = `Instant turn transitions — comfortably within your PC's ${spec.ramGb} GB RAM and ${spec.cpuThreads}-thread capacity.`;

  if (effectiveLoad > 12000) {
    stars = 1;
    label = "Heavy";
    detail = `High simulation load for ${spec.cpuThreads} threads / ${spec.ramGb} GB RAM. Expect longer pauses between matchdays.`;
  } else if (effectiveLoad > 8000) {
    stars = 2;
    label = "Demanding";
    detail = `Dense world detail. Weekly processing will be noticeably slower on ${spec.cpuThreads} threads.`;
  } else if (effectiveLoad > 4800) {
    stars = 3;
    label = "Balanced";
    detail = `Good depth with moderate processing breaks on your ${spec.ramGb} GB RAM / ${spec.cpuThreads}-thread PC.`;
  } else if (effectiveLoad > 2400) {
    stars = 4;
    label = "Fast";
    detail = `Brief processing breaks — your PC handles this database size smoothly.`;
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
