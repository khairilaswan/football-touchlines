import { invoke } from "@tauri-apps/api/core";
import { decodeTrack, type WireTrack } from "../replayCodec";
import type { Replay } from "../types";
import type { ClubInfo, FacilitiesChange, FacilitiesResult, FacilitiesView, Practice, TrainingGroundView } from "./types";

export const facilitiesApi = {
  view: () => invoke<FacilitiesView>("facilities_view"),
  change: (change: FacilitiesChange) => invoke<FacilitiesResult>("facilities_change", { change }),
  info: () => invoke<ClubInfo>("club_info"),
  requestStatue: (honouree: string, role: string) => invoke<FacilitiesResult>("facilities_request_statue", { honouree, role }),
  requestSatellite: (nation: string, city: string) => invoke<FacilitiesResult>("facilities_request_satellite", { nation, city }),
  trainingGround: () => invoke<TrainingGroundView>("training_ground"),
  /** The practice match of the session that begins at `start`. */
  practice: (start: number) =>
    invoke<Omit<Practice, "replay"> & { replay: WireTrack<Replay> }>("training_practice", { start }).then(
      (p): Practice => ({ ...p, replay: decodeTrack<Replay>(p.replay) }),
    ),
};
