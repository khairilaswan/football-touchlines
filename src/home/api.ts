import { invoke } from "@tauri-apps/api/core";
import type { HomeLook, HomeView } from "./types";

export const homeApi = {
  /** The home that the player lives in now. */
  view: () => invoke<HomeView>("home_view"),
  /** Keep this look. `null` brings back the first one. */
  decorate: (look: HomeLook | null) => invoke<HomeView>("home_decorate", { look }),
};
