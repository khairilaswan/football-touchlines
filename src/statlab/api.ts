import { invoke } from "@tauri-apps/api/core";
import type { ImpactView, Query, QueryResult, SavedView, StatLabView } from "./types";

export const statApi = {
  view: () => invoke<StatLabView>("statlab_view"),
  query: (query: Query) => invoke<QueryResult>("statlab_query", { query }),
  impact: (query: Query) => invoke<ImpactView>("statlab_impact", { query }),
  save: (name: string, query: Query) => invoke<SavedView[]>("statlab_save", { name, query }),
  unsave: (id: number) => invoke<SavedView[]>("statlab_unsave", { id }),
};
