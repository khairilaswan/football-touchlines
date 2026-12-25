import { invoke } from "@tauri-apps/api/core";
import type { Id } from "../types";
import type { Row } from "./types";

export type ShortlistPriority = "high" | "medium" | "watch";

export interface ShortlistDef {
  id: number;
  name: string;
}

export interface ShortlistItemView extends Row {
  lists: number[];
  priority: ShortlistPriority;
  note: string;
  added: string;
  until: string | null;
  keep_scouted: boolean;
  transfer_listed: boolean;
  loan_listed: boolean;
  injured_days: number;
  has_external_bid: boolean;
  contract_days_left: number | null;
}

export interface ShortlistView {
  lists: ShortlistDef[];
  items: ShortlistItemView[];
  default_list_id: number;
}

export interface EntryPatch {
  priority?: ShortlistPriority;
  note?: string;
  lists?: number[];
  keep_scouted?: boolean;
  /** 0 = indefinite, -1 = end of season, >0 = N days from today */
  expiry_days?: number;
}

export interface BulkScoutResult {
  started: number;
  skipped: number;
  failed: number;
  message: string;
}

const refreshHighlights = () => {
  import("../ui/PlayerHighlightStore").then((m) => m.refreshPlayerHighlights()).catch(() => {});
};

export const shortlistApi = {
  view: () => invoke<ShortlistView>("shortlist_view"),
  createList: (name: string) => invoke<ShortlistDef>("shortlist_create_list", { name }),
  renameList: (listId: number, name: string) => invoke<void>("shortlist_rename_list", { listId, name }),
  deleteList: (listId: number) => invoke<void>("shortlist_delete_list", { listId }),
  updateEntry: (playerId: Id, patch: EntryPatch) => invoke<void>("shortlist_update_entry", { playerId, patch }),
  bulkRemove: async (ids: Id[]) => {
    const n = await invoke<number>("shortlist_bulk_remove", { ids });
    refreshHighlights();
    return n;
  },
  bulkList: (ids: Id[], listId: number, add: boolean) => invoke<number>("shortlist_bulk_list", { ids, listId, add }),
  bulkPriority: (ids: Id[], priority: ShortlistPriority) => invoke<number>("shortlist_bulk_priority", { ids, priority }),
  bulkScout: async (ids: Id[]) => {
    const res = await invoke<BulkScoutResult>("shortlist_bulk_scout", { ids });
    refreshHighlights();
    return res;
  },
};
