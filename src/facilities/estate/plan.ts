import type { ClubInfo, FacilitiesView, FacilityKind, FacilityRow } from "../types";

// Version the generated footprints, not the career. This projection owns no
// simulation state. Levels, repairs and construction must never move a plot.
export interface Plot {
  row: FacilityRow;
  x: number;
  z: number;
  width: number;
  depth: number;
  issues: number;
}
export type Identity = Pick<ClubInfo, "id" | "kit" | "town" | "tier">;
export type Plan = ReturnType<typeof estatePlan>;

function seedFor(key: string) {
  let hash = 2166136261;
  for (let i = 0; i < key.length; ++i) hash = Math.imul(hash ^ key.charCodeAt(i), 16777619);
  return hash >>> 0;
}

export function estatePlan(view: FacilitiesView, info: Identity | null) {
  const seed = seedFor("estate-v1/" + (info?.id ?? view.club));
  const side = seed & 1 ? 1 : -1;
  const front = seed & 2 ? 1 : -1;
  const wings = seed & 4 ? 1 : -1;
  const ground = view.stadium;
  const length = Math.max(90, Math.min(120, ground?.pitch_length_m || 105));
  const width = Math.max(45, Math.min(90, ground?.pitch_width_m || 68));
  // Metres from the boulevard. The match pitch is nested inside the
  // stands. Each other asset has an independent address, even at level 0.
  const plots: Record<FacilityKind, [number, number, number, number]> = {
    stadium: [-103, -23, 190, 154],
    pitch: [-103, -23, length, width],
    locker_room: [-103, 84, 42, 24],
    office: [-103 + front * 61, 84, 46, 30],
    club_shop: [-103 - front * 61, 84, 42, 25],
    training_ground: [76, -51, 119, 83],
    training_equipment: [164, -51, 46, 55],
    gym: [76 - 32 * wings, 23, 50, 34],
    medical_centre: [76 + 32 * wings, 23, 50, 34],
    canteen: [167, 23, 44, 28],
    guest_house: [159, 83, 57, 32],
    team_bus: [91, 83, 30, 17],
  };
  const lots: Plot[] = view.facilities.map((row) => {
    const [x, z, w, d] = plots[row.kind];
    return { row, x: x * side, z, width: w, depth: d, issues: view.situations.filter((s) => s.kind === row.kind).length };
  });
  return {
    version: 1,
    seed,
    side,
    lots,
    length,
    width,
    ground,
    club: view.club,
    training: view.training_ground,
    town: info?.town,
    primary: info?.kit?.primary || "#185987",
    secondary: info?.kit?.secondary || "#f4f2db",
    statues: view.statues ?? [],
  };
}
