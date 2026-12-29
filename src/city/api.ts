import { invoke } from "@tauri-apps/api/core";
import type { AgendaView } from "../agenda/types";
import type { CityView, Errand } from "./types";

export const cityApi = {
  view: () => invoke<CityView>("city_view"),
  run: (errand: Errand) => invoke<{ message: string; view: AgendaView }>("city_run", { errand }),
};
