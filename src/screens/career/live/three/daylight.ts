import type { MatchVisuals } from "../../../../types";

/** The parts of a recording that decide how light it is. */
export interface Matchday {
  visuals?: Pick<MatchVisuals, "kickoff" | "date" | "place" | "supporter_nations" | "floodlights">;
  fixture?: { date: string };
  atmosphere?: string;
}
type Way = [x: number, y: number, z: number];
/** Up, and the pitch from above: x is east and z is north. */
export interface Heaven {
  /** Towards the sun and the moon, also while they are below the horizon. */
  sun: Way;
  moon: Way;
  /** Degrees of the sun above the horizon. */
  altitude: number;
}

const rad = Math.PI / 180;
/** Western Europe on Greenwich time. The rest of it is an hour ahead. */
const greenwich = ["ENG", "SCO", "WAL", "NIR", "IRL", "POR"];
/** A ground without coordinates: the middle of western Europe. */
const somewhere = { nation: "", latitude: 48, longitude: 4 };

/** Day of the year, 0 to 365, and the date as a count of days. */
function dayOf(date: string) {
  const [year, month, day] = date.split("-").map(Number);
  const count = Date.UTC(year, month - 1, day) / 864e5;
  return { year, count, ordinal: count - Date.UTC(year, 0, 1) / 864e5 };
}

/** Clocks go forward on the last Sunday of March and back on the last one of October. */
function summerTime(year: number, count: number) {
  // Day 3 of the count was a Sunday.
  const lastSunday = (month: number) => {
    const end = Date.UTC(year, month, 0) / 864e5;
    return end - ((end - 3) % 7);
  };
  return count >= lastSunday(3) && count < lastSunday(10);
}

/** Where a body stands with this tilt (its latitude on the globe of the sky) and hour angle, seen from a latitude. */
function stand(latitude: number, tilt: number, hour: number): Way {
  const [sinL, cosL, sinT, cosT] = [Math.sin(latitude), Math.cos(latitude), Math.sin(tilt), Math.cos(tilt)];
  return [-cosT * Math.sin(hour), sinL * sinT + cosL * cosT * Math.cos(hour), cosL * sinT - sinL * cosT * Math.cos(hour)];
}

/** Sun and moon over a ground, by the clock on its wall in minutes. */
export function heavens(date: string, place: NonNullable<MatchVisuals["place"]> = somewhere) {
  const { year, count, ordinal } = dayOf(date);
  const { nation, latitude, longitude } = place;
  const europe = latitude > 35 && longitude > -12 && longitude < 40;
  const zone = greenwich.includes(nation) ? 0 : europe && longitude < 20 ? 1 : Math.round(longitude / 15);
  // The sun runs up to a quarter of an hour ahead of an even clock, or behind it.
  const b = ((ordinal - 80) / 365.25) * 2 * Math.PI;
  const even = 9.87 * Math.sin(2 * b) - 7.53 * Math.cos(b) - 1.5 * Math.sin(b);
  const noon = 720 + 60 * (zone + (europe && summerTime(year, count) ? 1 : 0)) - 4 * longitude - even;
  // The moon laps the sun every 29.53 days. It was new on 6 January 2000.
  const lap = (((count - 10962.76) / 29.5306) % 1) * 2 * Math.PI;
  const tilt = (along: number) => Math.asin(Math.sin(23.44 * rad) * Math.sin(along));
  return (clock: number): Heaven => {
    const hour = ((clock - noon) / 4) * rad;
    const sun = stand(latitude * rad, tilt(b), hour);
    return { sun, moon: stand(latitude * rad, tilt(b + lap), hour - lap), altitude: Math.asin(sun[1]) / rad };
  };
}

/** Minutes from kick-off to the end of a match, with half-time and stoppages. */
const length = 115;
/** Minutes that pass before the second half and each half of extra time. */
const breaks = [0, 0, 15, 20, 21];

/** The light of one match. */
export function daylight(match: Matchday, weather: string) {
  const { visuals } = match;
  const date = visuals?.date ?? match.fixture?.date;
  const kickoff = visuals?.kickoff ?? 900;
  const place = visuals?.place ?? { ...somewhere, nation: visuals?.supporter_nations?.[0] ?? "" };
  const above = visuals && date ? heavens(date, place) : undefined;
  // Clubs switch the lamps on before kick-off if the match will need them, and sooner under cloud.
  const gloomy = ["overcast", "rain", "snow"].includes(weather);
  const autoFloodlit = above
    ? Math.min(above(kickoff).altitude, above(kickoff + length).altitude) < (gloomy ? 7 : 3)
    : visuals
      ? kickoff >= 18 * 60
      : match.atmosphere === "electric" || match.atmosphere === "cauldron";
  const floodlit = visuals?.floodlights === "on" ? true : visuals?.floodlights === "off" ? false : autoFloodlit;
  return {
    kickoff,
    /** The lamps are on from start to end. */
    floodlit,
    /** Undefined where the recording has no date: the lamps then stand against a plain night. */
    above: (clock: number) => above?.(clock),
    /** The time on the wall at a moment of the recording. */
    clock: (periods: { frame: number }[], fps: number, frame: number) =>
      kickoff + (frame - (periods[0]?.frame ?? 0)) / fps / 60 + breaks[Math.min(4, periods.filter((p) => p.frame <= frame).length)],
  };
}
export type Daylight = ReturnType<typeof daylight>;
