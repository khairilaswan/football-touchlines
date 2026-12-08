import type { Seat } from "../types";

export type RoleKey = "owner" | "manager" | "both";

export interface RoleOption {
  key: RoleKey;
  title: string;
  body: string;
  available: boolean;
  badge?: string;
  tip?: string;
}

/** During Early Access, only the Manager role is playable. */
export const DEFAULT_EARLY_ACCESS_ROLE: RoleKey = "manager";

export const EARLY_ACCESS_LOCK_TIP = "Not available in Early Access — coming in a later update";

export const EARLY_ACCESS_ROLES: readonly RoleOption[] = [
  {
    key: "manager",
    title: "Manager",
    body: "Pick the team, set the tactics and run training. The owner sets the budget, and the board can sack you.",
    available: true,
  },
  {
    key: "owner",
    title: "Owner",
    body: "Set prices and budgets, invest your own money, and hire or fire the manager. The AI picks the team.",
    available: false,
    badge: "Coming soon",
    tip: EARLY_ACCESS_LOCK_TIP,
  },
  {
    key: "both",
    title: "Owner and manager",
    body: "Run everything: the money, the stadium and the team you pick every week. Nobody can sack you.",
    available: false,
    badge: "Coming soon",
    tip: EARLY_ACCESS_LOCK_TIP,
  },
];

export function isRoleAvailable(key: string): boolean {
  return key === "manager";
}

export function selectRole(current: RoleKey, candidate: RoleKey): RoleKey {
  if (isRoleAvailable(candidate)) return candidate;
  return isRoleAvailable(current) ? current : DEFAULT_EARLY_ACCESS_ROLE;
}

export function roleToSeat(role: RoleKey): Seat {
  const effective = selectRole(DEFAULT_EARLY_ACCESS_ROLE, role);
  return { owner: effective !== "manager", manager: effective !== "owner" };
}
