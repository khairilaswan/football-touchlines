import { invoke } from "@tauri-apps/api/core";
import type { CareerHeader, Id, Seat } from "../types";
import type { ClubChoice, FoundServer, LeagueChoice, MyProfile, Profile } from "./types";
import type { AiTest } from "../types";

export const introApi = {
  leagues: () => invoke<LeagueChoice[]>("intro_leagues"),
  clubs: (leagues: Id[]) => invoke<ClubChoice[]>("intro_clubs", { leagues }),
  start: (clubId: Id, seat: Seat, profile: Profile, active: Id[]) => invoke<CareerHeader>("new_career", { clubId, seat, profile, active }),
  myProfile: () => invoke<MyProfile>("my_profile"),
  detect: () => invoke<FoundServer[]>("ai_detect"),
  test: (name?: string) => invoke<AiTest>("ai_test", { name: name ?? null }),
};
