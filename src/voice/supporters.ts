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

export function supportLevels({ attendance, capacity, awayAttendance, neutral }: StadiumSound) {
  const away = attendance && awayAttendance != null ? Math.max(0, Math.min(1, awayAttendance / attendance)) : neutral ? 0.5 : 0.08;
  const fill = capacity && attendance != null ? Math.min(1, Math.max(0, attendance / capacity)) : 1;
  // Compress the difference between small travelling blocks and the majority
  // without inventing away fans when their allocation really is zero.
  const crowd = attendance === 0 ? 0 : 0.48 + 0.52 * Math.sqrt(fill);
  const levels: [number, number] = [Math.pow(1 - away, 0.27), Math.pow(away, 0.27)];
  return { away, crowd, levels };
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
