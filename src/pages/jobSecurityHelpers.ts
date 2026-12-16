import type { Id, KitView } from "../types";

export interface JobSecurityRow {
  club_id: Id;
  club: string;
  kit: KitView;
  manager_id: Id | null;
  manager_name: string;
  reputation: number;
  nation: string;
  nation_name: string;
  competition_id: Id;
  division: string;
  tier: number;
  position: number;
  played: number;
  points: number;
  form: string[];
  confidence: number;
  status: string;
  finances: string;
  is_mine: boolean;
  open_vacancy: boolean;
  applied: boolean;
}

export interface JobSecurityView {
  rows: JobSecurityRow[];
  open_vacancies: number;
  under_pressure: number;
  my_status: string;
  my_confidence: number;
}

export type JobSecuritySortKey =
  | "manager"
  | "club"
  | "rating"
  | "nation"
  | "division"
  | "position"
  | "status"
  | "finances";

export type SortDir = "asc" | "desc";

export interface JobSecurityFilter {
  search: string;
  nation: string;
  division: string;
  status: string;
  onlyWatchlist: boolean;
}

const STATUS_RANK: Record<string, number> = {
  Vacant: 0,
  Precarious: 1,
  "Very Insecure": 2,
  Insecure: 3,
  Stable: 4,
  Secure: 5,
  "Very Secure": 6,
  Untouchable: 7,
};

const FINANCE_RANK: Record<string, number> = {
  "In Debt": 0,
  Insecure: 1,
  Okay: 2,
  Secure: 3,
  Rich: 4,
};

/** Maps club reputation (1..100) to FM-style half-star steps (1..10, i.e. 0.5 to 5.0 stars). */
export function reputationToHalfStars(reputation: number): number {
  const clamped = Math.max(1, Math.min(100, Math.round(reputation)));
  return Math.max(1, Math.min(10, Math.round(clamped / 10)));
}

export function jobStatusRank(status: string): number {
  return STATUS_RANK[status] ?? 4;
}

export function jobStatusTone(status: string): "vacant" | "bad" | "warn" | "ok" | "good" {
  switch (status) {
    case "Vacant":
      return "vacant";
    case "Precarious":
    case "Very Insecure":
      return "bad";
    case "Insecure":
      return "warn";
    case "Untouchable":
    case "Very Secure":
      return "good";
    default:
      return "ok";
  }
}

export function financeTone(finances: string): "good" | "ok" | "warn" | "bad" {
  switch (finances) {
    case "Rich":
      return "good";
    case "In Debt":
      return "bad";
    case "Insecure":
      return "warn";
    default:
      return "ok";
  }
}

export function ordinalPos(n: number): string {
  if (!n || n <= 0) return "—";
  const mod100 = n % 100;
  if (mod100 >= 11 && mod100 <= 13) return `${n}th`;
  switch (n % 10) {
    case 1:
      return `${n}st`;
    case 2:
      return `${n}nd`;
    case 3:
      return `${n}rd`;
    default:
      return `${n}th`;
  }
}

export function filterAndSortJobSecurity(
  rows: JobSecurityRow[],
  filter: JobSecurityFilter,
  sortKey: JobSecuritySortKey,
  sortDir: SortDir,
): JobSecurityRow[] {
  const q = filter.search.trim().toLowerCase();
  const filtered = rows.filter((r) => {
    if (filter.nation && r.nation !== filter.nation) return false;
    if (filter.division && r.division !== filter.division) return false;
    if (filter.status && r.status !== filter.status) return false;
    if (filter.onlyWatchlist) {
      const rank = jobStatusRank(r.status);
      if (rank > 3) return false; // Vacant, Precarious, Very Insecure, Insecure
    }
    if (q) {
      const hay = `${r.manager_name} ${r.club} ${r.division} ${r.nation} ${r.nation_name}`.toLowerCase();
      if (!hay.includes(q)) return false;
    }
    return true;
  });

  const dir = sortDir === "asc" ? 1 : -1;
  return [...filtered].sort((a, b) => {
    let cmp = 0;
    switch (sortKey) {
      case "manager":
        cmp = a.manager_name.localeCompare(b.manager_name);
        break;
      case "club":
        cmp = a.club.localeCompare(b.club);
        break;
      case "rating":
        cmp = a.reputation - b.reputation;
        break;
      case "nation":
        cmp = a.nation.localeCompare(b.nation);
        break;
      case "division":
        cmp = a.division.localeCompare(b.division);
        break;
      case "position":
        cmp = (a.position || 99) - (b.position || 99);
        break;
      case "status":
        cmp = jobStatusRank(a.status) - jobStatusRank(b.status) || a.confidence - b.confidence;
        break;
      case "finances":
        cmp = (FINANCE_RANK[a.finances] ?? 2) - (FINANCE_RANK[b.finances] ?? 2);
        break;
    }
    if (cmp !== 0) return cmp * dir;
    return a.club.localeCompare(b.club);
  });
}
