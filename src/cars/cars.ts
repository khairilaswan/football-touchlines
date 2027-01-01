import type { Finish } from "./surface";
import { paint } from "./finishes";

/** The cars that the dealer has (city/mod.rs). */
export type CarKind = "dart" | "tourer" | "regent" | "gt";

/** Somewhere to sit. Metres in a car with its wheel on the left: to the left, up, and forwards from the middle. */
export interface Seat {
  id: string;
  name: string;
  eye: readonly [number, number, number];
  /** Where somebody looks at first, up or down. */
  tilt: number;
}

/** What the viewer needs to know about one car. Its model comes from tools/cars. */
export interface CarModel {
  kind: CarKind;
  name: string;
  file: string;
  /** On the plates and on the back. */
  badge: string;
  paint: Finish;
  /** Half of the width, the height and half of the length. */
  size: readonly [number, number, number];
  /** Half of the width inside, the height of the roof, how far back the last window is and where the windows begin. */
  cabin: readonly [number, number, number, number];
  seats: readonly Seat[];
}

/** The cars that somebody can look at so far. A car without a model is only listed. */
export const carModels: Partial<Record<CarKind, CarModel>> = {
  dart: {
    kind: "dart",
    name: "Merrow Dart",
    file: new URL("./models/merrow-dart.glb", import.meta.url).href,
    badge: "Merrow Dart",
    paint: paint([0.038, 0.28, 0.34]),
    size: [0.9, 1.45, 2.13],
    cabin: [0.68, 1.36, 1.72, 0.97],
    seats: [
      { id: "driver", name: "Driver's seat", eye: [0.37, 1.165, -0.19], tilt: -0.2 },
      { id: "passenger", name: "Passenger seat", eye: [-0.37, 1.165, -0.19], tilt: -0.2 },
      { id: "back", name: "Back seat", eye: [-0.06, 1.15, -1.0], tilt: -0.2 },
    ],
  },
};

/** The hall is the same for all cars. */
export const hallFile = new URL("./models/showroom.glb", import.meta.url).href;

/** Countries where people drive on the left, by the names that the game gives them. */
const left = new Set(
  (
    "England|Scotland|Wales|Northern Ireland|Ireland|Malta|Cyprus|Australia|New Zealand|Fiji|Papua New Guinea|Solomon Islands|Japan|Hong Kong|Singapore|Malaysia|Indonesia|Thailand|India|" +
    "South Africa|Namibia|Botswana|Zimbabwe|Zambia|Malawi|Mozambique|Tanzania|Kenya|Uganda|Lesotho|Jamaica|Trinidad and Tobago|Guyana|Suriname|Grenada|Saint Lucia|Saint Vincent and the Grenadines|Saint Kitts and Nevis"
  ).split("|"),
);
/** Is the wheel on the right in this country? */
export const wheelOnRight = (nation: string) => left.has(nation);
