import { invoke } from "@tauri-apps/api/core";
import type { ClubInfo, FacilitiesChange, FacilitiesResult, FacilitiesView } from "./types";

export const facilitiesApi = {
  view: () => invoke<FacilitiesView>("facilities_view"),
  change: (change: FacilitiesChange) => invoke<FacilitiesResult>("facilities_change", { change }),
  info: () => invoke<ClubInfo>("club_info"),
  requestStatue: (honouree: string, role: string) => invoke<FacilitiesResult>("facilities_request_statue", { honouree, role }),
  requestSatellite: (nation: string, city: string) => invoke<FacilitiesResult>("facilities_request_satellite", { nation, city }),
};
