import type { Position, SquadRow } from "../../types";

export type DepthMetric = "ability" | "stars" | "age" | "contract";
export type DepthScope = "formation" | "all";
export type DepthHealthStatus = "strong" | "ok" | "thin" | "unused";

export const ALL_POSITIONS: Position[] = ["GK", "LB", "CB", "RB", "DM", "CM", "AM", "LW", "RW", "ST"];

export const DEPTH_BANDS: [string, Position[]][] = [
  ["Attack", ["LW", "ST", "RW"]],
  ["Attacking Midfield", ["AM"]],
  ["Midfield", ["CM", "DM"]],
  ["Defence", ["LB", "CB", "RB"]],
  ["Goalkeeper", ["GK"]],
];

export interface PositionDepthSummary {
  pos: Position;
  needed: number;
  naturalSeniors: SquadRow[];
  secondaryCover: SquadRow[];
  youth: SquadRow[];
  fitNaturalCount: number;
  injuredNaturalCount: number;
  status: DepthHealthStatus;
}

export interface DepthHealthSummary {
  avgXiAbility: number;
  avgXiAge: number;
  xiCount: number;
  thinPositions: PositionDepthSummary[];
  expiringPlayers: SquadRow[];
  injuredSeniors: number;
  suspendedSeniors: number;
}

export function abilityToStars(ability: number): number {
  const raw = 1 + ((ability - 34) / 52) * 4;
  const clamped = Math.max(1, Math.min(5, raw));
  return Math.round(clamped * 2) / 2;
}

export function formatStars(stars: number): string {
  return `${stars.toFixed(1)}★`;
}

export function expiryTone(expires: string | null | undefined, today?: string): "negative" | "warn" | "muted" {
  if (!expires || !today) return "muted";
  const expYear = Number(expires.slice(0, 4));
  const curYear = Number(today.slice(0, 4));
  if (!Number.isFinite(expYear) || !Number.isFinite(curYear)) return "muted";
  const yrs = expYear - curYear;
  if (yrs <= 0) return "negative";
  if (yrs === 1) return "warn";
  return "muted";
}

export function isExpiringSoon(expires: string | null | undefined, today?: string): boolean {
  const tone = expiryTone(expires, today);
  return tone === "negative" || tone === "warn";
}

export function formatShortContract(expires: string | null | undefined): string {
  if (!expires || expires.length < 4) return "—";
  return `'${expires.slice(2, 4)}`;
}

export function buildPositionDepthMap(
  rows: SquadRow[],
  activePositions: Map<Position, number>,
): Map<Position, PositionDepthSummary> {
  const available = rows.filter((p) => !p.loaned_to);
  const map = new Map<Position, PositionDepthSummary>();

  for (const pos of ALL_POSITIONS) {
    const needed = activePositions.get(pos) ?? 0;
    const naturalSeniors = available
      .filter((p) => !p.youth && p.position === pos)
      .sort((a, b) => b.ability - a.ability);
    const secondaryCover = available
      .filter((p) => !p.youth && p.position !== pos && p.other_positions.includes(pos))
      .sort((a, b) => b.ability - a.ability);
    const youth = available
      .filter((p) => p.youth && p.position === pos)
      .sort((a, b) => b.ability - a.ability);

    const fitNaturalCount = naturalSeniors.filter((p) => p.injury_days <= 0 && p.suspended <= 0).length;
    const fitSecondaryCount = secondaryCover.filter((p) => p.injury_days <= 0 && p.suspended <= 0).length;
    const injuredNaturalCount = naturalSeniors.filter((p) => p.injury_days > 0).length;

    let status: DepthHealthStatus;
    if (needed <= 0) {
      status = "unused";
    } else if (fitNaturalCount >= needed + 1) {
      status = "strong";
    } else if (fitNaturalCount >= needed && fitNaturalCount + fitSecondaryCount >= needed + 1) {
      status = "ok";
    } else {
      status = "thin";
    }

    map.set(pos, {
      pos,
      needed,
      naturalSeniors,
      secondaryCover,
      youth,
      fitNaturalCount,
      injuredNaturalCount,
      status,
    });
  }

  return map;
}

export function computeDepthHealth(
  byPos: Map<Position, PositionDepthSummary>,
  rows: SquadRow[],
  activePositions: Map<Position, number>,
  today?: string,
): DepthHealthSummary {
  const availableSeniors = rows.filter((p) => !p.loaned_to && !p.youth);
  const pickedIds = new Set<number>();
  const xiPlayers: SquadRow[] = [];

  if (activePositions.size > 0) {
    for (const pos of ALL_POSITIONS) {
      const need = activePositions.get(pos) ?? 0;
      if (need <= 0) continue;
      const summary = byPos.get(pos);
      if (!summary) continue;
      const candidates = [
        ...summary.naturalSeniors.filter((p) => p.injury_days <= 0 && p.suspended <= 0),
        ...summary.naturalSeniors.filter((p) => p.injury_days > 0 || p.suspended > 0),
        ...summary.secondaryCover,
      ];
      let filled = 0;
      for (const p of candidates) {
        if (filled >= need) break;
        if (pickedIds.has(p.id)) continue;
        pickedIds.add(p.id);
        xiPlayers.push(p);
        filled++;
      }
    }
  } else {
    const top = [...availableSeniors].sort((a, b) => b.ability - a.ability).slice(0, 11);
    xiPlayers.push(...top);
  }

  const xiCount = xiPlayers.length;
  const avgXiAbility =
    xiCount > 0 ? Math.round(xiPlayers.reduce((sum, p) => sum + p.ability, 0) / xiCount) : 0;
  const avgXiAge =
    xiCount > 0 ? Number((xiPlayers.reduce((sum, p) => sum + p.age, 0) / xiCount).toFixed(1)) : 0;

  const thinPositions = ALL_POSITIONS.map((pos) => byPos.get(pos)!)
    .filter((s) => s && s.status === "thin");

  const expiringPlayers = availableSeniors
    .filter((p) => isExpiringSoon(p.contract_expires, today))
    .sort((a, b) => b.ability - a.ability);

  const injuredSeniors = availableSeniors.filter((p) => p.injury_days > 0).length;
  const suspendedSeniors = availableSeniors.filter((p) => p.suspended > 0).length;

  return {
    avgXiAbility,
    avgXiAge,
    xiCount,
    thinPositions,
    expiringPlayers,
    injuredSeniors,
    suspendedSeniors,
  };
}
