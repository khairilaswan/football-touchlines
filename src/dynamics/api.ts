import { invoke } from "@tauri-apps/api/core";
import type { DynamicsView } from "./types";

export const dynamicsApi = {
  view: () => invoke<DynamicsView>("dynamics_view"),
};
