import { invoke } from "@tauri-apps/api/core";
import type { InboxChange, InboxView } from "./types";

export const inboxApi = {
  view: () => invoke<InboxView>("inbox_view"),
  change: (change: InboxChange) => invoke<InboxView>("inbox_change", { change }),
};
