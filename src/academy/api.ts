import { invoke } from "@tauri-apps/api/core";
import type { AcademyChange, AcademyResult, AcademyView } from "./types";

export const academyApi = {
  view: () => invoke<AcademyView>("academy_view"),
  change: (change: AcademyChange) => invoke<AcademyResult>("academy_change", { change }),
};
