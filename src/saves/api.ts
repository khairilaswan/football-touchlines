import { invoke } from "@tauri-apps/api/core";
import type { SaveSettings, SlotsView, SavePreview } from "./types";
import type { SaveInfo } from "../types";

export const savesApi = {
  preview: (path: string) => invoke<SavePreview>("preview_save", { path }),
  deleteSave: (path: string) => invoke<SaveInfo[]>("delete_save", { path }),
  slots: () => invoke<SlotsView>("save_slots"),
  saveTo: (label: string, path: string | null) => invoke<SlotsView>("save_to_slot", { label, path }),
  remove: (path: string) => invoke<SlotsView>("delete_slot", { path }),
  settings: (settings: SaveSettings) => invoke<SlotsView>("set_save_settings", { settings }),
};

/** "3 minutes ago", "yesterday", "12 Mar". */
export function ago(secs: number) {
  if (!secs) return "";
  const d = Date.now() / 1000 - secs;
  if (d < 60) return "just now";
  if (d < 3600) return `${Math.round(d / 60)} min ago`;
  if (d < 86400) return `${Math.round(d / 3600)} h ago`;
  if (d < 2 * 86400) return "yesterday";
  return new Date(secs * 1000).toLocaleDateString(undefined, { day: "numeric", month: "short" });
}
