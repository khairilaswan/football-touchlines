import { invoke } from "@tauri-apps/api/core";
import { decodeTrack, type WireTrack } from "../replayCodec";
import type { Replay, TalkView, Who } from "../types";
import type { AcademyTeam, Canteen, ClubInfo, FacilitiesChange, FacilitiesResult, FacilitiesView, GroundTeam, Practice, PressBoard, TrainingGroundView, VisitHour } from "./types";

export const facilitiesApi = {
  view: () => invoke<FacilitiesView>("facilities_view"),
  change: (change: FacilitiesChange) => invoke<FacilitiesResult>("facilities_change", { change }),
  info: () => invoke<ClubInfo>("club_info"),
  requestStatue: (honouree: string, role: string) => invoke<FacilitiesResult>("facilities_request_statue", { honouree, role }),
  requestSatellite: (nation: string, city: string) => invoke<FacilitiesResult>("facilities_request_satellite", { nation, city }),
  /** Null for a career without a club. */
  pressBoard: () => invoke<PressBoard | null>("press_board"),
  trainingGround: (team: GroundTeam) => invoke<TrainingGroundView>("training_ground", { team }),
  canteen: () => invoke<Canteen>("canteen_view"),
  /** Sits down at the table of `who` for a short chat. */
  joinTable: (who: Who) => invoke<TalkView>("canteen_join", { who }),
  /** When the user can watch an academy team in the next two weeks. */
  visitHours: (team: AcademyTeam) => invoke<VisitHour[]>("training_visit_hours", { team }),
  /** The practice match of the session that begins at `start`. */
  practice: (team: GroundTeam, start: number) =>
    invoke<Omit<Practice, "replay"> & { replay: WireTrack<Replay> }>("training_practice", { team, start }).then(
      (p): Practice => ({ ...p, replay: decodeTrack<Replay>(p.replay) }),
    ),
};
