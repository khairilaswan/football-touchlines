import { invoke } from "@tauri-apps/api/core";
import type { BenchReport, Diff, Knob, PresetInfo, Sim, Studio, VsReport } from "./types";

export const studioApi = {
  catalogue: () => invoke<Studio>("tuning_catalogue"),
  set: (key: string, value: number) => invoke<Knob>("tuning_set", { key, value }),
  /** Back to the defaults: the keys given, or everything. */
  reset: (keys?: string[]) => invoke<void>("tuning_reset", { keys: keys ?? null }),
  presets: () => invoke<PresetInfo[]>("tuning_presets"),
  savePreset: (preset: { name: string; description: string; author: string; tags: string[]; saved: string }) => invoke<PresetInfo>("tuning_preset_save", { preset }),
  loadPreset: (name: string) => invoke<string[]>("tuning_preset_load", { name }),
  deletePreset: (name: string) => invoke<void>("tuning_preset_delete", { name }),
  presetJson: (name?: string) => invoke<string>("tuning_preset_json", { name: name ?? null }),
  exportPreset: (name?: string) => invoke<string | null>("tuning_preset_export", { name: name ?? null }),
  importPreset: () => invoke<PresetInfo | null>("tuning_preset_import"),
  importJson: (json: string) => invoke<PresetInfo>("tuning_preset_import_json", { json }),
  /** No name = the numbers in use; "" is never sent. */
  compare: (a: string | null, b: string | null) => invoke<Diff[]>("tuning_compare", { a, b }),
  bench: (sim: Sim, matches: number, against: string | null) => invoke<BenchReport>("tuning_bench", { sim, matches, against }),
  /** Your club, with its tactic or a saved one, against any club. */
  benchVs: (sim: Sim, matches: number, opponent: number, home: boolean, tactic: string | null) =>
    invoke<VsReport>("tuning_bench_vs", { sim, matches, opponent, home, tactic }),
};

/** A number as the studio shows it: whole numbers with separators, decimals trimmed. */
export function fmt(v: number, num: "real" | "whole" = "real"): string {
  if (!Number.isFinite(v)) return "–";
  if (num === "whole") return Math.round(v).toLocaleString("en-GB");
  const abs = Math.abs(v);
  if (abs >= 10000) return v.toLocaleString("en-GB", { maximumFractionDigits: 2 });
  return String(Number(v.toPrecision(abs < 1 ? 4 : 6)));
}

/** How far a value is from its default, as a signed percentage (null when the default is 0). */
export function change(v: number, d: number): number | null {
  if (v === d) return 0;
  if (d === 0) return null;
  return ((v - d) / Math.abs(d)) * 100;
}

export function pct(p: number | null): string {
  if (p === null) return "new";
  if (p === 0) return "0%";
  const r = Math.abs(p) >= 10 ? Math.round(p) : Math.round(p * 10) / 10;
  return `${r > 0 ? "+" : ""}${r}%`;
}
