import { invoke } from "@tauri-apps/api/core";
import type { AgendaView, Who } from "../agenda/types";
import type { Answer, Ask, CityView, Contact, Dining, Errand, InviteForm, TownRow, Venue } from "./types";

export const cityApi = {
  /** The town where `club` plays, or the one the player is in. */
  view: (club?: number) => invoke<CityView>("city_view", { club: club ?? null }),
  /** The restaurant around the player, if they are in one. */
  dining: () => invoke<Dining | null>("city_dining"),
  towns: () => invoke<TownRow[]>("city_towns"),
  /** Travel to the centre of the town where `club` plays. */
  travel: (club: number) => invoke<{ message: string; view: AgendaView }>("city_travel", { club }),
  run: (errand: Errand) => invoke<{ message: string; view: AgendaView }>("city_run", { errand }),
  /** People the player knows, and anybody in football whose name or club has `text` in it. */
  contacts: (text: string) => invoke<Contact[]>("city_contacts", { text }),
  form: (who: Who, venue: Venue | null, club: number | null, ownTown: boolean) => invoke<InviteForm>("city_form", { who, venue, club, ownTown }),
  ask: (ask: Ask) => invoke<{ answer: Answer; view: AgendaView }>("city_ask", { ask }),
  answer: (id: number, yes: boolean) => invoke<{ message: string; view: AgendaView }>("city_answer", { id, yes }),
};
