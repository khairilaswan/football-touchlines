import { invoke } from "@tauri-apps/api/core";
import type { Id } from "../types";
import type { StaffRole } from "../recruitment/types";
import type { StaffProfile, StaffResult, StaffView } from "./types";

export const staffApi = {
  view: () => invoke<StaffView>("staff_view"),
  profile: (staffId: Id) => invoke<StaffProfile>("staff_profile", { staffId }),
  renew: (staffId: Id, wage: number, years: number) => invoke<StaffResult>("staff_renew", { staffId, wage, years }),
  changeRole: (staffId: Id, role: StaffRole) => invoke<StaffResult>("staff_change_role", { staffId, role }),
  autoRenew: (on: boolean) => invoke<StaffView>("staff_auto_renew", { on }),
};
