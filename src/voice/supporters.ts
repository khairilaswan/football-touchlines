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
function style(
  name: string,
  countries: string,
  lead: Section,
  answer: Section,
  interval: number,
  claps: number[],
  replyDelay: number,
  dissent: number,
) {
  return { name, countries: countries.split(" "), lead, answer, interval, claps, replyDelay, dissent };
}
export type SupporterStyle = ReturnType<typeof style>;
export const styles = [
  style("British terraces", "gb-eng gb-wls gb-nir gb ie", "terrace", "ovation", 19, [0, 0.34, 0.69, 1.42, 1.76], 3.8, 0.85),
  style("Scottish stands", "gb-sct", "terrace", "curva", 16, [0, 0.52, 0.81, 1.08, 1.64, 2.18], 3.15, 0.92),
  style("Central European stands", "de at ch cz sk", "curva", "terrace", 14, [0, 0.5, 1, 1.5, 1.75, 2], 2.9, 0.82),
  style("Low Countries", "nl be lu", "terrace", "bateria", 16, [0, 0.28, 0.56, 1.14, 1.7], 3.4, 0.78),
  style("Nordic stands", "se no dk is fi", "ovation", "terrace", 18, [0, 1.28, 2.33, 3.21], 4.1, 0.62),
  style("French virages", "fr mc", "curva", "ovation", 15, [0, 0.4, 0.78, 1.56, 1.96, 2.34], 2.65, 0.96),
  style("Iberian stands", "es pt", "ovation", "curva", 17, [0, 0.24, 0.77, 1.02, 1.54], 3.18, 1.24),
  style("Italian curve", "it", "curva", "bateria", 13, [0, 0.46, 0.69, 0.93, 1.86, 2.32], 2.7, 1.12),
  style("Eastern European stands", "pl ua hu ro bg rs hr ba si al", "bateria", "terrace", 12, [0, 0.42, 0.84, 1.27, 1.68, 2.1], 2.54, 1.06),
  style("Eastern Mediterranean", "gr tr cy", "curva", "protest", 11, [0, 0.27, 0.8, 1.07, 1.61, 1.88], 2.37, 1.38),
  style("Latin American stands", "br ar uy co cl pe mx ec py", "bateria", "curva", 12, [0, 0.23, 0.69, 1.03, 1.38, 1.61, 2.07], 2.5, 1.02),
  style(
    "East & Southeast Asian stands",
    "my id th sg vn jp kr cn",
    "bateria",
    "ovation",
    15,
    [0, 0.31, 0.62, 1.24, 1.55, 1.86, 2.48],
    2.76,
    0.76,
  ),
];
export const neutralStyle = style("Mixed stands", "", "terrace", "ovation", 22, [0, 0.46, 1.12, 1.51], 4, 0.9);
export function styleFor(nation?: string) {
  const code = resolveFlagCode(nation);
  return (code && styles.find((s) => s.countries.includes(code))) || neutralStyle;
}

/** Stable club variation follows the same supporters to away fixtures.
 * Clap positions are seconds from the first hit. Add performance jitter at play time. */
export function clubStyle(base: SupporterStyle, id?: number) {
  if (id === undefined) return base;
  let seed = Math.imul(id + 1, 0x9e3779b1);
  const vary = () => {
    seed ^= seed << 13;
    seed ^= seed >>> 17;
    seed ^= seed << 5;
    return (seed >>> 0) / 4294967296;
  };
  const pace = 0.86 + 0.28 * vary();
  const claps = base.claps.map((t) => t * pace);
  if (vary() > 0.5) claps.push(claps[claps.length - 1] + 0.29 * pace);
  return {
    ...base,
    claps,
    interval: base.interval * (0.84 + 0.32 * vary()),
    replyDelay: base.replyDelay * (0.8 + 0.4 * vary()),
    dissent: base.dissent * (0.78 + 0.44 * vary()),
  };
}

export interface StadiumSound {
  weather?: string;
  surface?: "grass" | "hybrid" | "artificial";
  pitchCondition?: number;
  clubs?: [number, number];
  bowl?: import("../facilities/estate/stadium").BowlView;
  coveredPct?: number;
  pitchLength?: number;
  pitchWidth?: number;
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
