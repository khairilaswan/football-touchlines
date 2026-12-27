import type { Contact } from "./types";

export type PeopleCategory = "all" | "attention" | Contact["group"];

export const PEOPLE_GROUPS: [Contact["group"], string][] = [
  ["squad", "Squad"],
  ["staff", "Staff"],
  ["board", "Board"],
  ["agents", "Agents"],
];

export interface TrustMeta {
  band: "strained" | "cool" | "neutral" | "warm" | "loyal";
  label: string;
  /** 0..100 normalized width for the visual meter bar (-100..+100 -> 0..100). */
  pct: number;
  /** Signed display string, e.g. "+19", "0", "-3". */
  signed: string;
}

export function trustMeta(trust: number): TrustMeta {
  const clamped = Math.max(-100, Math.min(100, Math.round(trust)));
  const pct = Math.round(((clamped + 100) / 200) * 100);
  const signed = clamped > 0 ? `+${clamped}` : String(clamped);
  if (clamped <= -10) return { band: "strained", label: "Strained", pct, signed };
  if (clamped < 0) return { band: "cool", label: "Wary", pct, signed };
  if (clamped < 15) return { band: "neutral", label: "Neutral", pct, signed };
  if (clamped < 40) return { band: "warm", label: "Warm", pct, signed };
  return { band: "loyal", label: "Strong", pct, signed };
}

export function needsAttention(c: Contact): boolean {
  return c.wants_talk || c.trust < 0 || (c.mood !== null && c.mood <= -15);
}

export function countPeopleCategories(contacts: Contact[]): Record<PeopleCategory, number> {
  const counts: Record<PeopleCategory, number> = {
    all: contacts.length,
    attention: 0,
    squad: 0,
    staff: 0,
    board: 0,
    agents: 0,
  };
  for (const c of contacts) {
    counts[c.group] = (counts[c.group] ?? 0) + 1;
    if (needsAttention(c)) counts.attention += 1;
  }
  return counts;
}

export interface PeopleGroupSection {
  group: Contact["group"];
  label: string;
  contacts: Contact[];
}

/**
 * Filters contacts by category and search query, orders groups Squad -> Staff -> Board -> Agents,
 * and sorts within each group so people wanting a word appear first, then by trust / name.
 */
export function filterAndGroupContacts(
  contacts: Contact[],
  category: PeopleCategory,
  query: string,
): PeopleGroupSection[] {
  const q = query.trim().toLowerCase();
  const matches = contacts.filter((c) => {
    if (category === "attention" && !needsAttention(c)) return false;
    if (category !== "all" && category !== "attention" && c.group !== category) return false;
    if (q && !c.name.toLowerCase().includes(q) && !c.role.toLowerCase().includes(q)) return false;
    return true;
  });

  const sections: PeopleGroupSection[] = [];
  for (const [group, label] of PEOPLE_GROUPS) {
    const rows = matches
      .filter((c) => c.group === group)
      .sort((a, b) => {
        if (a.wants_talk !== b.wants_talk) return a.wants_talk ? -1 : 1;
        if ((a.trust < 0) !== (b.trust < 0)) return a.trust < 0 ? -1 : 1;
        return a.name.localeCompare(b.name);
      });
    if (rows.length > 0) {
      sections.push({ group, label, contacts: rows });
    }
  }
  return sections;
}

export function shirtColorForGroup(group: Contact["group"]): string {
  switch (group) {
    case "squad":
      return "#1d4ed8";
    case "staff":
      return "#0f766e";
    case "board":
      return "#334155";
    case "agents":
      return "#6d28d9";
  }
}
