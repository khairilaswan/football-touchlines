import * as T from "three";
import type { Id, MatchConditions, MatchPlayer } from "../../../../types";
import type { MatchFrame } from "../matchFrame";
import { randomStream } from "./surfaces";

export interface Wear {
  sleeves: boolean;
  gloves: boolean;
}

// Keepers always wear long sleeves. Outfield players choose for themselves:
// hardly anyone above 13 degrees, most at freezing, and one in eight never.
export function coldWear(
  id: Id,
  keeper: boolean,
  official: boolean,
  conditions?: Pick<MatchConditions, "temperature" | "weather"> | null,
): Wear {
  const degrees = (conditions?.temperature ?? 15) - (conditions?.weather === "snow" ? 4 : 0);
  if (keeper) return { sleeves: true, gloves: false };
  if (official) return { sleeves: degrees < 9, gloves: false };
  const random = randomStream(Math.imul(id, 40503) ^ 0x5bd1);
  random();
  const hardy = random();
  const sleeves = hardy < 0.875 && hardy < (13 - degrees) / 15;
  return { sleeves, gloves: sleeves && random() < (6 - degrees) / 14 };
}

/** The first armband that stands out from the shirt, and the colour of its letter. */
export function armbandColour(shirt: string, trim: string): [string, string] {
  const options: [string, string][] = [
    ["#f2d22e", "#14161a"],
    ["#f5f6f4", "#14161a"],
    ["#c8202f", "#ffffff"],
  ];
  const hsl = (colour: string) => new T.Color(colour).getHSL({ h: 0, s: 0, l: 0 }, T.SRGBColorSpace);
  const far = ([band]: [string, string], from: string) => {
    const a = hsl(band),
      b = hsl(from);
    const hue = Math.abs(((a.h - b.h + 1.5) % 1) - 0.5) * 2 * Math.min(a.s, b.s);
    return hue + 1.6 * Math.abs(a.l - b.l);
  };
  return (
    options.find((option) => far(option, shirt) > 0.55 && far(option, trim) > 0.2) ??
    options.reduce((a, b) => (far(b, shirt) > far(a, shirt) ? b : a))
  );
}

/** The slot wearing each side's armband: the captain, or the best leader left on the pitch. */
export function captains(f: Pick<MatchFrame, "slots" | "coords">, named: (Id | undefined)[], people: Map<Id, MatchPlayer>) {
  return named.map((id, team) => {
    let best = -1,
      most = -1;
    for (let i = team * 11; i < team * 11 + 11; i++) {
      if (!f.coords[i]) continue;
      if (f.slots[i] === id) return i;
      const leads = people.get(f.slots[i])?.attributes.leadership ?? 0;
      if (leads > most) {
        most = leads;
        best = i;
      }
    }
    return best;
  });
}
