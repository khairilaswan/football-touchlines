import { decodeTrack, type WireLab } from "../../replayCodec";
import type { Replay } from "../../types";
import { invoke } from "@tauri-apps/api/core";
import type {
  About,
  Applied,
  ApplyPreview,
  AttrScope,
  Change,
  ClubRow,
  Curve,
  Difference,
  Final,
  Gate,
  Id,
  Impact,
  LabCatalogue,
  LabConditions,
  LabView,
  LiveSnapshot,
  LoadResult,
  MatchCommand,
  Parts,
  PlayerRow,
  PlayerScope,
  Poll,
  Position,
  ReplayView,
  Rules,
  RunSpec,
  SettingsInfo,
  SideSetup,
  Step,
  TuningSet,
  Tweak,
  UndoRecord,
  WatchStart,
} from "./labTypes";

export interface LabUpdate {
  conditions?: LabConditions;
  knobs?: TuningSet;
  /** Single numbers: a value sets it, null puts it back to the default. */
  knob?: Record<string, number | null>;
  knobs_from?: "game" | "defaults";
  switches?: string[];
  rules?: Rules;
}

export interface GroupSummary {
  group: number;
  label: string;
  matches: number;
  results: [number, number, number];
  penalties: number;
  scores: [[number, number], number][];
  metrics: { id: string; home: import("./labTypes").Stat; away: import("./labTypes").Stat; match: import("./labTypes").Stat; band: [number, number] | null; verdict: "low" | "in" | "high" | null }[];
  marks: number;
  ms: number;
}

export const labApi = {
  catalogue: () => invoke<LabCatalogue>("lab_catalogue"),
  open: (source: "game" | "new" | "file", seed?: number, path?: string) => invoke<LabView>("lab_open", { source, seed: seed ?? null, path: path ?? null }),
  view: () => invoke<LabView>("lab_view"),
  close: () => invoke<void>("lab_close"),
  clubs: (filter?: string) => invoke<ClubRow[]>("lab_clubs", { filter: filter ?? null }),
  players: (filter?: string, position?: Position | null, limit?: number) => invoke<PlayerRow[]>("lab_players", { filter: filter ?? null, position: position ?? null, limit: limit ?? null }),
  pickClub: (team: number, club: Id) => invoke<LabView>("lab_pick_club", { teamIndex: team, club }),
  custom: (team: number, name: string, players: Id[], formation?: string) => invoke<LabView>("lab_custom", { teamIndex: team, name, players, formation: formation ?? null }),
  synthetic: (team: number, level: number, name?: string, formation?: string) => invoke<LabView>("lab_synthetic", { teamIndex: team, level, name: name ?? null, formation: formation ?? null }),
  copyPlayer: (team: number, player: Id, copies: number) => invoke<LabView>("lab_copy_player", { teamIndex: team, player, copies }),
  setSide: (team: number, side: SideSetup) => invoke<LabView>("lab_set_side", { teamIndex: team, side }),
  edit: (team: number, player: Id, attr: string, value: number) => invoke<LabView>("lab_edit", { teamIndex: team, player, attr, value }),
  bulk: (team: number, players: PlayerScope, attrs: AttrScope, change: Change) => invoke<LabView>("lab_bulk", { teamIndex: team, players, attrs, change }),
  tweak: (team: number, tweak: Tweak) => invoke<LabView>("lab_tweak", { teamIndex: team, tweak }),
  swap: () => invoke<LabView>("lab_swap"),
  update: (update: LabUpdate) => invoke<LabView>("lab_update", { update }),

  liveStart: (seed?: number | null) => invoke<WatchStart>("lab_live_start", { seed: seed ?? null }),
  liveStep: (seconds: number, frames: "all" | "none" | `thin:${number}`, measure: boolean) => invoke<Step>("lab_live_step", { seconds, frames, measure }),
  liveCommand: (team: number, command: MatchCommand) => invoke<LiveSnapshot>("lab_live_command", { teamIndex: team, command }),
  liveFinish: (playOut = true) => invoke<Final | null>("lab_live_finish", { playOut }),

  runStart: (spec: RunSpec) => invoke<{ groups: Poll["groups"]; total: number | null; threads: number }>("lab_run_start", { spec }),
  runPoll: (rows: number, marks: number) => invoke<Poll | null>("lab_run_poll", { rows, marks }),
  runStop: () => invoke<void>("lab_run_stop"),
  runChange: (label?: string) => invoke<number>("lab_run_change", { label: label ?? null }),
  summary: () => invoke<GroupSummary[]>("lab_run_report", { query: { kind: "summary" } }),
  gates: () => invoke<[number, Gate[]][]>("lab_run_report", { query: { kind: "gates" } }),
  compare: (a: number, b: number, scope = "match") => invoke<Difference[]>("lab_run_report", { query: { kind: "compare", a, b, scope } }),
  curve: (metric: string, scope = "match") => invoke<Curve>("lab_run_report", { query: { kind: "curve", metric, scope } }),
  impact: (metric: string, scope = "home", baseline = 0) => invoke<Impact[]>("lab_run_report", { query: { kind: "impact", metric, scope, a: baseline } }),
  histogram: (metric: string, group = 0, scope = "match", bins = 20) =>
    invoke<{ lo: number; width: number; counts: number[] }>("lab_run_report", { query: { kind: "histogram", metric, group, scope, bins } }),
  /** The settings of the latest run (kept with saved lab settings). */
  runSpec: () => invoke<RunSpec | null>("lab_run_spec"),
  runExport: (summary: boolean, sides = false) => invoke<string | null>("lab_run_export", { summary, sides }),

  replay: (seed: number, group?: number | null) => invoke<WireLab<ReplayView>>("lab_replay", { seed, group: group ?? null }).then(v => ({ ...v, replay: v.replay && decodeTrack<Replay>(v.replay) })),

  settingsList: () => invoke<SettingsInfo[]>("lab_settings_list"),
  settingsSave: (about: About, parts: Parts, run?: unknown, dashboard?: unknown) => invoke<SettingsInfo>("lab_settings_save", { request: { about, parts, run: run ?? null, dashboard: dashboard ?? null } }),
  settingsLoad: (fileName: string, parts?: Parts) => invoke<LoadResult>("lab_settings_load", { fileName, parts: parts ?? null }),
  settingsDelete: (fileName: string) => invoke<void>("lab_settings_delete", { fileName }),
  settingsExport: (fileName: string | null, request?: { about: About; parts: Parts; run?: unknown; dashboard?: unknown }) =>
    invoke<string | null>("lab_settings_export", { fileName, request: request ?? null }),
  settingsImport: (text?: string, parts?: Parts) => invoke<LoadResult | null>("lab_settings_import", { text: text ?? null, keep: true, parts: parts ?? null }),

  applyPreview: (kind: "tactic" | "numbers" | "players", team = 0, name?: string) => invoke<ApplyPreview>("lab_apply_preview", { request: { kind, team, name: name ?? null } }),
  apply: (kind: "tactic" | "numbers" | "players", team = 0, name?: string) => invoke<Applied>("lab_apply", { request: { kind, team, name: name ?? null } }),
  undoList: () => invoke<UndoRecord[]>("lab_undo_list"),
  undo: (id: number) => invoke<{ message: string; warnings: string[] }>("lab_undo", { id }),
};

/** Formats a metric value with its unit. */
export function fmtMetric(v: number | undefined, unit: string, dp: number): string {
  if (v === undefined || !Number.isFinite(v)) return "–";
  const s = v.toFixed(Math.max(0, Math.min(4, dp)));
  if (unit === "pct") return `${s}%`;
  if (unit === "km") return `${s} km`;
  if (unit === "m") return `${s} m`;
  if (unit === "ms") return `${s} m/s`;
  return s;
}

/** The match value of a metric from a row of [home, away] values, as the catalogue combines it. */
export function matchValue(values: [number, number][] | undefined, i: number, defs: import("./labTypes").MetricDef[], index: Map<string, number>): number {
  if (!values) return NaN;
  const d = defs[i];
  const v = values[i] ?? [0, 0];
  switch (d.combine.kind) {
    case "sum":
      return v[0] + v[1];
    case "mean":
      return (v[0] + v[1]) / 2;
    case "home":
      return v[0];
    case "ratio": {
      const n = index.get(d.combine.num);
      const dn = index.get(d.combine.den);
      if (n === undefined || dn === undefined) return NaN;
      const a = values[n] ?? [0, 0];
      const b = values[dn] ?? [0, 0];
      const den = b[0] + b[1];
      return den > 0 ? ((a[0] + a[1]) / den) * d.combine.scale : 0;
    }
  }
}

export function scoped(values: [number, number][] | undefined, i: number, scope: string, defs: import("./labTypes").MetricDef[], index: Map<string, number>): number {
  if (!values) return NaN;
  const v = values[i] ?? [0, 0];
  if (scope === "home") return v[0];
  if (scope === "away") return v[1];
  if (scope === "diff") return v[0] - v[1];
  return matchValue(values, i, defs, index);
}
