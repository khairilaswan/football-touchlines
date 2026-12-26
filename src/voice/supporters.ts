import { resolveFlagCode } from "../intl/flagCodes";
import type { MatchTrack } from "../types";

/** Source offsets, usable duration and relative level for the regional layers. */
export const sections = {
  terrace: { offset: 0.65, length: 9.6, level: 0.84 },
  curva: { offset: 0.96, length: 9.5, level: 0.89 },
  bateria: { offset: 0, length: 9.6, level: 1.32 },
  ovation: { offset: 0.48, length: 8.6, level: 0.85 },
  protest: { offset: 1.5, length: 9.8, level: 0.75 },
};
export type Section = keyof typeof sections;
export type End = 0 | 1;

// The lead, reply, and typical interval between waves are artistic choices
// for fictional clubs. The same combinations are available in Sound Studio.
function style(name: string, countries: string, lead: Section, answer: Section, interval: number) {
  return { name, countries: countries.split(" "), lead, answer, interval };
}
export type SupporterStyle = ReturnType<typeof style>;
export const styles = [
  style("British terraces", "gb-eng gb-wls gb-nir gb ie", "terrace", "ovation", 19),
  style("Scottish stands", "gb-sct", "terrace", "curva", 16),
  style("Central European stands", "de at ch cz sk", "curva", "terrace", 14),
  style("Low Countries", "nl be lu", "terrace", "bateria", 16),
  style("Nordic stands", "se no dk is fi", "ovation", "terrace", 18),
  style("French virages", "fr mc", "curva", "ovation", 15),
  style("Iberian stands", "es pt", "ovation", "curva", 17),
  style("Italian curve", "it", "curva", "bateria", 13),
  style("Eastern European stands", "pl ua hu ro bg rs hr ba si al", "bateria", "terrace", 12),
  style("Eastern Mediterranean", "gr tr cy", "curva", "protest", 11),
  style("Latin American stands", "br ar uy co cl pe mx ec py", "bateria", "curva", 12),
  style("East & Southeast Asian stands", "my id th sg vn jp kr cn", "bateria", "ovation", 15),
];
export const neutralStyle = style("Mixed stands", "", "terrace", "ovation", 22);
export function styleFor(nation?: string) {
  const code = resolveFlagCode(nation);
  return (code && styles.find((s) => s.countries.includes(code))) || neutralStyle;
}

export interface StadiumSound {
  nations?: [string, string];
  attendance?: number;
  capacity?: number;
  awayAttendance?: number;
  neutral?: boolean;
}

const clamp = (n: number) => Math.max(0, Math.min(1, n));
function fade(n: number, from: number, to: number) {
  const u = clamp((n - from) / (to - from));
  return u * u * (3 - 2 * u);
}

/** Mix adjacent libraries at equal power. Only a populated section can
 * sustain organised chants. Very small groups leave gaps between voices. */
export function population(count: number) {
  const small = fade(count, 25, 180);
  const medium = fade(count, 600, 2200);
  const large = fade(count, 5000, 15000);
  const banks = {
    sideline: count > 0 ? Math.sqrt(1 - small) : 0,
    local: Math.sqrt(small - medium),
    stand: Math.sqrt(medium - large),
    stadium: Math.sqrt(large),
  };
  return {
    banks,
    gap: 4 * (1 - fade(count, 120, 950)),
    interval: 1.65 - 0.65 * fade(count, 100, 3500) - 0.32 * fade(count, 18000, 80000),
    density: fade(count, 20000, 80000),
  };
}

export function supportLevels({ attendance, capacity, awayAttendance, neutral }: StadiumSound) {
  const seats = capacity != null && capacity > 0 && Number.isFinite(capacity) ? capacity : undefined;
  // Old fixtures may have only capacity. Explicit zero is a closed ground.
  const count = Math.max(0, Math.round(attendance != null && Number.isFinite(attendance) ? attendance : (seats ?? 25000) * 0.8));
  const visitors = Math.round(
    Math.max(
      0,
      Math.min(count, awayAttendance != null && Number.isFinite(awayAttendance) ? awayAttendance : count * (neutral ? 0.5 : 0.08)),
    ),
  );
  const away = count ? visitors / count : 0;
  const fill = seats ? clamp(count / seats) : 1;
  const crowd = Math.min(1.34, (count / 20000) ** 0.32) * (0.76 + 0.24 * Math.sqrt(fill));
  const levels: [number, number] = count ? [(1 - away) ** 0.32, away ** 0.32] : [0, 0];
  const ends = [population(count - visitors), population(visitors)] as const;
  return { away, crowd, levels, ends, ground: population(count) };
}

/** Frames are in decimetres, always in engine orientation. Free balls retain
 * the last possession bit. Dead balls and incomplete recordings settle. */
export function pressureAt(track: MatchTrack | undefined, frame: number, length: number, stride = 47) {
  const i = Math.floor(frame);
  const state = track?.ball_state?.[i];
  if (!track || state === undefined || (state & 3) >= 2) return 0;
  const x = track.frames[i * stride] / 10;
  if (!Number.isFinite(x)) return 0;
  const away = (state & 4) !== 0;
  const remaining = away ? x : length - x;
  return (away ? -1 : 1) * Math.max(0, Math.min(1, (35 - remaining) / 25));
}
