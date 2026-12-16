import { invoke } from "@tauri-apps/api/core";
import type { Id } from "../types";
import type { DynamicsView } from "./types";

export const dynamicsApi = {
  view: () => invoke<DynamicsView>("dynamics_view"),
  addMentoring: (mentorId: Id, menteeIds: Id[]) => invoke<string>("dynamics_add_mentoring", { mentorId, menteeIds }),
  removeMentoring: (groupId: number) => invoke<string>("dynamics_remove_mentoring", { groupId }),
  setMentoringDelegate: (delegate: boolean) => invoke<string>("dynamics_set_mentoring_delegate", { delegate }),
};
