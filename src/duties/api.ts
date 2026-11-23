import { invoke } from "@tauri-apps/api/core";
import type { DutiesResult, DutiesView, DutyChange, PlanView, PromisesView } from "./types";

export const dutiesApi = {
  view: () => invoke<DutiesView>("duties_view"),
  change: (change: DutyChange) => invoke<DutiesResult>("duties_change", { change }),
  plan: () => invoke<PlanView>("duties_plan"),
  promises: () => invoke<PromisesView>("duties_promises"),
};
