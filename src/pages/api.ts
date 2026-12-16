import { invoke } from "@tauri-apps/api/core";
import type { Page, PageInfo, PageResult } from "./types";
import type { JobSecurityView } from "./jobSecurityHelpers";
import type { YouthCompsHubView } from "./youthCompsHelpers";

export const pagesApi = {
  list: () => invoke<PageInfo[]>("page_list"),
  view: (key: string, args: Record<string, unknown> = {}) => invoke<Page>("page_view", { key, args }),
  act: (key: string, command: string, args: Record<string, unknown>, view: Record<string, unknown> = {}) => invoke<PageResult>("page_act", { key, command, args, view }),
  jobSecurity: () => invoke<JobSecurityView>("job_security_view"),
  youthCompsHub: () => invoke<YouthCompsHubView>("youth_comps_hub"),
};
