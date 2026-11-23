import { invoke } from "@tauri-apps/api/core";
import type { Id } from "../types";
import type { Brief, ClubPage, Focus, FullReport, Paging, PlayerSearch, RecruitView, SearchPage, SearchRow, StaffCandidate, StaffSearch } from "./types";

export const recruitApi = {
  clubPage: (clubId: Id) => invoke<ClubPage>("club_page", { clubId }),
  view: () => invoke<RecruitView>("recruit_view"),
  search: (search: PlayerSearch) => invoke<SearchRow[]>("recruit_search", { search }),
  /** The search a page at a time (200 a page), sorted by any column. */
  searchPage: (search: PlayerSearch & { paging: Paging }) => invoke<SearchPage>("recruit_search_page", { search }),
  nationalities: () => invoke<string[]>("recruit_nationalities"),
  report: (playerId: Id) => invoke<FullReport>("scout_report", { playerId }),
  reportsSeen: () => invoke<RecruitView>("reports_seen"),
  assign: (scoutId: Id, focus: Focus, brief: Brief, months: number | null) => invoke<RecruitView>("scout_assign", { scoutId, focus, brief, months }),
  cancel: (assignment: number) => invoke<RecruitView>("scout_cancel", { assignment }),
  staffSearch: (search: StaffSearch) => invoke<StaffCandidate[]>("staff_search", { search }),
  myStaff: () => invoke<StaffCandidate[]>("my_staff"),
  hireStaff: (staffId: Id, wage: number, years: number) => invoke<string>("hire_staff", { staffId, wage, years }),
  releaseStaff: (staffId: Id) => invoke<string>("release_staff", { staffId }),
  toggleStaffShortlist: (staffId: Id) => invoke<void>("toggle_staff_shortlist", { staffId }),
};
