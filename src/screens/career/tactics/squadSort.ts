import type { Freshness, Position, SquadRow } from "../../../types";

export type TacticsSortKey = "pos_role" | "ability" | "player" | "position" | "con" | "shp";
export type SortDir = "asc" | "desc";

export interface TacticsSortState {
  key: TacticsSortKey;
  dir: SortDir;
}

const POSITION_ORDER: Record<Position, number> = {
  ST: 0,
  LW: 1,
  RW: 2,
  AM: 3,
  CM: 4,
  DM: 5,
  LB: 6,
  CB: 7,
  RB: 8,
  GK: 9,
};

const FRESHNESS_RANK: Record<Freshness, number> = {
  fresh: 3,
  tiring: 2,
  jaded: 1,
};

const DEFAULT_DIR: Record<TacticsSortKey, SortDir> = {
  pos_role: "asc",
  ability: "desc",
  player: "asc",
  position: "asc",
  con: "desc",
  shp: "desc",
};

/**
 * Cycle sort state on column header click:
 * inactive -> default dir -> opposite dir -> reset to null (natural order).
 */
export function nextSortState(current: TacticsSortState | null, key: TacticsSortKey): TacticsSortState | null {
  const def = DEFAULT_DIR[key];
  if (!current || current.key !== key) {
    return { key, dir: def };
  }
  if (current.dir === def) {
    return { key, dir: def === "asc" ? "desc" : "asc" };
  }
  return null;
}

export function positionRank(pos: Position | null | undefined): number {
  if (!pos) return 99;
  return POSITION_ORDER[pos] ?? 50;
}

export function freshnessRank(freshness: Freshness | null | undefined): number {
  if (!freshness) return -1;
  return FRESHNESS_RANK[freshness] ?? 0;
}

export interface SortableSquadItem<T> {
  item: T;
  naturalOrder: number;
  hasPlayer: boolean;
  slotRank: number;
  slotLabel: string;
  ability: number;
  playerName: string;
  position: Position | null;
  condition: number;
  freshness: Freshness | null;
}

/**
 * Sort a single group (Starting XI, Bench, or Reserves) independently.
 * Empty slots always stay at the bottom of their group when sorting by player metrics.
 */
export function sortTacticsGroup<T>(items: SortableSquadItem<T>[], sort: TacticsSortState | null): T[] {
  if (!sort) {
    return [...items].sort((a, b) => a.naturalOrder - b.naturalOrder).map((x) => x.item);
  }
  const mul = sort.dir === "asc" ? 1 : -1;
  return [...items]
    .sort((a, b) => {
      if (sort.key !== "pos_role") {
        if (a.hasPlayer !== b.hasPlayer) return a.hasPlayer ? -1 : 1;
      }
      let cmp = 0;
      switch (sort.key) {
        case "pos_role":
          cmp = a.slotRank - b.slotRank || a.slotLabel.localeCompare(b.slotLabel);
          break;
        case "ability":
          cmp = a.ability - b.ability;
          break;
        case "player":
          cmp = a.playerName.localeCompare(b.playerName, undefined, { sensitivity: "base" });
          break;
        case "position":
          cmp = positionRank(a.position) - positionRank(b.position) || a.playerName.localeCompare(b.playerName);
          break;
        case "con":
          cmp = a.condition - b.condition;
          break;
        case "shp":
          cmp = freshnessRank(a.freshness) - freshnessRank(b.freshness) || a.condition - b.condition;
          break;
      }
      if (cmp !== 0) return cmp * mul;
      return a.naturalOrder - b.naturalOrder;
    })
    .map((x) => x.item);
}

/** Convenience wrapper for sorting reserve/unselected SquadRow arrays. */
export function sortReserveRows(players: SquadRow[], sort: TacticsSortState | null): SquadRow[] {
  return sortTacticsGroup(
    players.map((p, idx) => ({
      item: p,
      naturalOrder: idx,
      hasPlayer: true,
      slotRank: positionRank(p.position),
      slotLabel: p.position,
      ability: p.ability,
      playerName: p.name,
      position: p.position,
      condition: p.condition,
      freshness: p.freshness,
    })),
    sort,
  );
}
