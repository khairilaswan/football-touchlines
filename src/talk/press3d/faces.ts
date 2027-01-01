import { lookFromSeed } from "../../components/Face";
import type { PressBoard } from "../../facilities/types";
import { loadBrands } from "../../screens/career/live/three/brandArt";
import type { Who } from "../../types";
import { loadEntityCard } from "../../ui/EntityCard";
import type { Person } from "./person";
import { isWoman } from "./plan";

// What the clubs and the people of the game look like, for the rooms where they sit.

export async function crest({ club_id, kit, brand }: PressBoard, signal: AbortSignal) {
  if (!brand) return undefined;
  const side = { club_id, kit } as Parameters<typeof loadBrands>[0]["home"];
  return (await loadBrands({ home: side, away: side, visuals: { brands: [brand, brand] } }, signal).catch(() => undefined))?.[0];
}

/** The face from the rest of the game. */
export async function faceOf({ kind, id }: Exclude<Who, { kind: "user" }>, name: string): Promise<{ sex: Person["sex"]; look: Person["look"] }> {
  const player = kind === "player",
    card = player || kind === "staff" ? await loadEntityCard(kind, id).catch(() => null) : null;
  return { sex: !player && isWoman(name) ? "woman" : "man", look: card?.look ?? lookFromSeed(`${kind}-${id}`) };
}
