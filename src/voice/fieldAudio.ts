import type { End, StadiumSound } from "./supporters";
import type { Impact } from "./pitchSounds";
import type { Listener } from "./stadiumAcoustics";

// Four ten-second seamless regions, followed by guarded one-shots.
// Offsets refer to the decoded file in seconds, independent of device rate.
export const groundLoops = { rain: 0, roof: 10, wind: 20, traffic: 30 };
export type Loop = keyof typeof groundLoops;
export const groundCuts = {
  wet: [40, 0.5, 3],
  mud: [41.5, 0.5, 3],
  snow: [43, 0.5, 3],
  board: [44.5, 0.65, 2],
  flag: [45.8, 1.25, 2],
  arrive: [48.3, 3, 1],
  depart: [51.3, 3, 1],
} as const;
export type GroundCue = keyof typeof groundCuts;

const unit = (n: number) => Math.max(0, Math.min(1, n));
export function groundConditions(stadium: StadiumSound) {
  const weather = stadium.weather?.toLowerCase() ?? "";
  const rain = /rain|shower|drizzle/.test(weather);
  const snow = /snow|sleet/.test(weather);
  const wind = /wind|gust/.test(weather);
  const stands = stadium.bowl?.design.sides;
  const cover = unit(
    (stands?.length
      ? stands.reduce((sum, s, i) => sum + s.cover * (stadium.bowl?.closed[i] ? 0.5 : 1), 0) / stands.length
      : (stadium.coveredPct ?? 0)) / 100,
  );
  const open = 1 - cover;
  const wear = unit((75 - (stadium.pitchCondition ?? 75)) / 60);
  const surface = stadium.surface ?? "grass";
  const small = unit(1 - (stadium.capacity || stadium.attendance || 25000) / 14000);
  const exposure = 0.25 + 0.75 * open;
  const loops: Record<Loop, number> = {
    rain: rain ? 0.15 + 0.1 * open : 0,
    roof: rain ? 0.29 * cover : 0,
    wind: (wind ? 0.32 : snow ? 0.16 : rain ? 0.1 : 0.028) * exposure,
    traffic: 0.105 * small * exposure,
  };
  const foot: GroundCue | undefined = snow ? "snow" : rain ? (wear > 0.4 && surface === "grass" ? "mud" : "wet") : undefined;
  const bounce = snow ? 0.69 : surface === "artificial" ? 1.11 : 1 - 0.21 * wear - (rain ? 0.13 : 0);
  return { loops, foot, wind, exposure, wear, bounce, small };
}

export function weatherAt(ear: Listener, layer: Loop) {
  const above = Math.min(1, Math.max(0, (ear.y - 20) / 80));
  const stand = ear.angle === "fanPov" || ear.angle === "crowd";
  if (layer === "wind") return stand ? 0.68 : 1 + above * 0.5;
  if (layer === "roof") return stand ? 1.42 : 0.82 - above * 0.5;
  return (stand && layer === "rain" ? 0.58 : 1) * (1 - 0.55 * above);
}

// The five voices occupy distinct ranges in touchline. Pick only calls that
// make sense for this passage of play. Each slot is 1.8 s including a guard.
export const calls = {
  pressure: [0],
  space: [1, 3],
  offer: [2, 4, 5],
  return: [6],
  claim: [7, 11],
  clear: [8, 13],
  step: [9, 12],
  mark: [10, 14, 13],
  defend: [15, 16, 17],
  press: [18, 15],
  build: [19, 20],
  push: [21, 18],
  stop: [22, 26],
  advantage: [23],
  wall: [24],
  calm: [25, 27],
  caution: [26, 27],
  encourage: [28, 29],
  celebrate: [30, 28],
  saved: [31, 32],
  miss: [33, 35],
  appeal: [34],
  breath: [36, 37, 38],
} as const;
export type Call = keyof typeof calls;
export interface FieldCue {
  kind: Call | GroundCue;
  impact: Impact;
  team?: End;
  delay?: number;
}
export function speaker(slot: number) {
  if (slot < 7) return "player";
  if (slot < 15) return "keeper";
  if (slot < 22) return "coach";
  if (slot < 28) return "official";
  if (slot < 36) return "bench";
  return "breath";
}
export function callLevel(slot: number, distance: number) {
  const role = speaker(slot);
  if (role === "breath") return 0.43 * unit(1 - distance / 9);
  // Further distance loss, filtering and travel time are applied by PitchSounds.
  return (role === "official" ? 0.83 : role === "keeper" ? 0.81 : role === "bench" ? 0.65 : 0.69) * unit((102 - distance) / 52);
}

/** Real-time spacing keeps fast playback from becoming a string of shouts.
 * A referee or a goal can interrupt a routine exchange. */
export class CallSpacing {
  private next = new Map<string, number>();
  reset() {
    this.next.clear();
  }
  accept(kind: Call, slot: number, now: number) {
    const role = speaker(slot);
    const urgent = role === "official" || kind === "celebrate";
    const gates: [string, number][] = [
      [role, role === "player" ? 5 : role === "breath" ? 3.5 : role === "coach" ? 11 : role === "official" ? 3 : 6],
      [String(slot), role === "breath" ? 4 : urgent ? 8 : 17],
    ];
    if (role !== "breath") gates.push(["speech", urgent ? 2.4 : 2.9]);
    if (
      gates.some(([key]) => (this.next.get(key) ?? 0) > now && !(urgent && key === "speech") && !(kind === "celebrate" && key === "bench"))
    )
      return false;
    for (const [key, seconds] of gates) this.next.set(key, now + seconds);
    return true;
  }
}
