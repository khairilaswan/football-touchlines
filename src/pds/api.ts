import { invoke } from "@tauri-apps/api/core";
import type { Id } from "../types";
import type {
  ActionOutcome,
  CatalogueEntry,
  CounterplayAction,
  MatchdayOverview,
  MatchReport,
  PdsOverview,
  PlayerPds,
  StateView,
} from "./types";

let catalogue: Promise<CatalogueEntry[]> | null = null;

export const pdsApi = {
  overview: () => invoke<PdsOverview>("pds_overview"),
  player: (id: Id) => invoke<PlayerPds | null>("pds_player", { id }),
  /** Fixture-aware Matchday readiness and scout-uncovered opponent intel. */
  matchday: (fixture?: number) => invoke<MatchdayOverview | null>("pds_matchday", { fixture: fixture ?? null }),
  /** Run an active counterplay action for a known negative PDS state. */
  action: (player: Id, action: CounterplayAction) => invoke<ActionOutcome>("pds_action", { player, action }),
  /** Known active states per player id; your own club when none is named. */
  clubStates: (club?: Id) => invoke<Record<string, StateView[]>>("pds_club_states", { club: club ?? null }),
  report: (fixtureId: number) => invoke<MatchReport | null>("pds_report", { fixtureId }),
  setOff: (off: boolean) => invoke<void>("pds_set_off", { off }),
  /** Fetched once and kept: it never changes while the app runs. */
  catalogue: () => (catalogue ??= invoke<CatalogueEntry[]>("pds_catalogue").catch((e) => { catalogue = null; throw e; })),
};
