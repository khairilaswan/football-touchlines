import { invoke } from "@tauri-apps/api/core";
import type { Page, PageInfo, PageResult } from "./types";

export const pagesApi = {
  list: () => invoke<PageInfo[]>("page_list"),
  view: (key: string, args: Record<string, unknown> = {}) => invoke<Page>("page_view", { key, args }),
  act: (key: string, command: string, args: Record<string, unknown>, view: Record<string, unknown> = {}) => invoke<PageResult>("page_act", { key, command, args, view }),
};
