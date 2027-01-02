import type { CarKind } from "../cars";
import type { Picture } from "../drawings";
import type { Finish } from "../surface";
import { gt } from "./gt";
import { regent } from "./regent";
import { tourer } from "./tourer";

// What only one car has: its leathers, woods and cloths, and what its screens show. It loads with the viewer.

export interface Look {
  /** Surfaces by the names that its model uses, before those of finishes.ts. */
  finishes: Record<string, Finish>;
  /** What its screens show, by the name of the surface. */
  pictures: Record<string, Picture>;
}

export const looks: Partial<Record<CarKind, Look>> = { tourer, regent, gt };
