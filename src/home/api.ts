import { invoke } from "@tauri-apps/api/core";
import type { HomeKind, HomeLook, HomeView } from "./types";

export const homeApi = {
  /** The home that the player lives in now, or one of this kind that the agent has. */
  view: (listed?: HomeKind) => invoke<HomeView>("home_view", { listed: listed ?? null }),
  /** Keep this look. `null` brings back the first one. */
  decorate: (look: HomeLook | null) => invoke<HomeView>("home_decorate", { look }),
};
