import { invoke } from "@tauri-apps/api/core";
import type { AgendaView } from "../agenda/types";
import type { CityView, Errand, TownRow } from "./types";

export const cityApi = {
  /** The town where `club` plays, or the one the player is in. */
  view: (club?: number) => invoke<CityView>("city_view", { club: club ?? null }),
  towns: () => invoke<TownRow[]>("city_towns"),
  /** Travel to the centre of the town where `club` plays. */
  travel: (club: number) => invoke<{ message: string; view: AgendaView }>("city_travel", { club }),
  run: (errand: Errand) => invoke<{ message: string; view: AgendaView }>("city_run", { errand }),
};
