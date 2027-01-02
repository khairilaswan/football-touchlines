import { invoke } from "@tauri-apps/api/core";
import type { CareerHeader, Id, Seat } from "../types";
import type { ClubChoice, FoundServer, LeagueChoice, Look, MyProfile, Profile, ResignResult, RetireResult } from "./types";
import type { AiTest } from "../types";
import type { MatchDetailPreset } from "./leagueSetup";

export const introApi = {
  leagues: () => invoke<LeagueChoice[]>("intro_leagues"),
  clubs: (leagues: Id[]) => invoke<ClubChoice[]>("intro_clubs", { leagues }),
  start: (clubId: Id, seat: Seat, profile: Profile, active: Id[], matchDetail?: MatchDetailPreset) =>
    invoke<CareerHeader>("new_career", { clubId, seat, profile, active, matchDetail: matchDetail ?? null }),
  myProfile: () => invoke<MyProfile>("my_profile"),
  saveMyLook: (look: Look) => invoke<MyProfile>("my_look_save", { look }),
  resign: () => invoke<ResignResult>("career_resign"),
  retire: () => invoke<RetireResult>("career_retire"),
  startNewManager: (clubId: Id, firstName?: string | null, lastName?: string | null) =>
    invoke<CareerHeader>("career_start_new_manager", {
      clubId,
      firstName: firstName ?? null,
      lastName: lastName ?? null,
    }),
  detect: () => invoke<FoundServer[]>("ai_detect"),
  test: (name?: string) => invoke<AiTest>("ai_test", { name: name ?? null }),
};
