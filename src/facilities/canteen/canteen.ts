import type { TalkView } from "../../types";

/** Where the choice between the picture and the list is kept. */
export const CANTEEN_VIEW = "fsw.canteen.view";

/** A chat at one of the tables. The game gives it this label, see `SETTING` in canteen.rs. */
export const atLunch = (view: Pick<TalkView, "micro" | "micro_label">) => !!view.micro && view.micro_label === "Canteen";

/** What the food does, in words. */
export function foodEffects({ recovery, morale }: { recovery: number; morale: number }) {
  const percent = Math.round(Math.abs(recovery - 1) * 100);
  return [
    percent ? `${percent}% ${recovery > 1 ? "faster" : "slower"} recovery overnight` : "Normal recovery overnight",
    morale ? `${morale > 0 ? "+" : "−"}${Math.abs(morale)} to happiness` : "no effect on happiness",
  ].join(", ");
}

/** Lifts the names of those at the back above the names in front of them. `height` is in pixels. */
export function spread(places: ([number, number] | null)[], names: (HTMLElement | null)[], height: number) {
  const wide = names.map((el) => el?.offsetWidth ?? 0),
    done: number[] = [],
    order = places.map((_, i) => i).filter((i) => places[i]);
  for (const i of order.sort((a, b) => places[b]![1] - places[a]![1])) {
    const [x, y] = places[i]!,
      near = done.filter((j) => Math.abs(places[j]![0] - x) < (wide[i] + wide[j]) / 2 + 4);
    places[i] = [x, near.reduce((top, j) => Math.min(top, places[j]![1] - height), y)];
    done.push(i);
  }
  return places;
}
