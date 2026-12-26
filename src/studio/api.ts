import { invoke } from "@tauri-apps/api/core";
import type { ImageQuality } from "../types";
import type { BrowseFilters, BrowseFound, BrowseSearch, BrowseWho, BulkPlan, BulkRequest, StudioJob, StudioView, Target } from "./types";

export const studioApi = {
  open: (target: Target) => invoke<StudioView>("studio_open", { target }),
  image: (target: Target, id: string) => invoke<string>("studio_image", { target, id }),
  job: () => invoke<StudioJob | null>("studio_job"),
  art: (target: Target, slot: string, full = false) => invoke<{ url: string; focus: [number, number] } | null>("studio_art", { target, slot, full }),
  /** A crest or logo cut out of its white background, for shirts and boards in 3D. */
  logo: (target: Target, slot: string) => invoke<string | null>("studio_logo", { target, slot }),
  generate: (
    target: Target,
    kind: string,
    style: string,
    extra: string,
    count: number,
    quality: ImageQuality,
    opts?: { seed?: number | null; negative?: string | null },
  ) =>
    invoke<StudioView>("studio_generate", {
      target,
      kind,
      style,
      extra,
      count,
      quality,
      seed: opts?.seed ?? null,
      negative: opts?.negative ?? null,
    }),
  edit: (
    target: Target,
    args: {
      source: string | null;
      sourceData: string | null;
      recipe: string;
      extra: string;
      refs: string[];
      kind: string | null;
      quality: ImageQuality;
      seed?: number | null;
      negative?: string | null;
    },
  ) =>
    invoke<StudioView>("studio_edit", {
      target,
      ...args,
      seed: args.seed ?? null,
      negative: args.negative ?? null,
    }),
  improve: (target: Target, id: string) => invoke<StudioView>("studio_improve", { target, id }),
  cancel: () => invoke<void>("studio_cancel"),
  prefs: (p: { quality?: ImageQuality; style?: string }) => invoke<void>("studio_prefs", { quality: p.quality ?? null, style: p.style ?? null }),
  upload: (target: Target, kind: string, data: string, compress?: boolean) => invoke<StudioView>("studio_upload", { target, kind, data, compress: compress ?? null }),
  filters: () => invoke<BrowseFilters>("studio_filters"),
  search: (search: BrowseSearch) => invoke<BrowseFound>("studio_search", { search }),
  kinds: (who: BrowseWho) => invoke<{ key: string; label: string }[]>("studio_kinds", { who }),
  bulkPlan: (bulk: BulkRequest) => invoke<BulkPlan>("studio_bulk_plan", { bulk }),
  bulk: (bulk: BulkRequest) => invoke<BulkPlan>("studio_bulk", { bulk }),
  quickBatch: (
    preset: "starting_xi" | "full_squad" | "staff" | "league_crests" | "club_kits" | "club_brand",
    opts?: { skipDone?: boolean; quality?: ImageQuality; style?: string | null },
  ) =>
    invoke<BulkPlan>("studio_quick_batch", {
      preset,
      skipDone: opts?.skipDone ?? true,
      quality: opts?.quality ?? null,
      style: opts?.style ?? null,
    }),
  storageInfo: () =>
    invoke<{
      total_bytes: number;
      total_pictures: number;
      starred_pictures: number;
      prunable_drafts: number;
      prunable_bytes: number;
      targets_count: number;
    }>("studio_storage_info"),
  pruneDrafts: () => invoke<{ removed_pictures: number; freed_bytes: number }>("studio_prune_drafts"),
  bulkImport: (items: { filename: string; data_url: string }[], mode: "auto" | "faces" | "crests") =>
    invoke<{ imported: number; skipped: number; details: string[] }>("studio_bulk_import", { items, mode }),
  choose: (target: Target, slot: string, id: string | null) => invoke<StudioView>("studio_choose", { target, slot, id }),
  remove: (target: Target, id: string) => invoke<StudioView>("studio_delete", { target, id }),
  removeMany: (target: Target, ids: string[]) => invoke<StudioView>("studio_delete_many", { target, ids }),
  update: (target: Target, id: string, change: { favourite?: boolean; focus?: [number, number] }) =>
    invoke<StudioView>("studio_update", { target, id, favourite: change.favourite ?? null, focus: change.focus ?? null }),
  exportCopy: (target: Target, id: string) => invoke<string | null>("studio_export", { target, id }),
};
