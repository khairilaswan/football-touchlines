import { useEffect, useState } from "react";
import { loadPrefs } from "../ui/prefs";
import { layoutApi } from "./api";
import { cloneLayout, createDefaultLayout, normalizeLayout } from "./defaults";
import type { LayoutConfig, LayoutPreset, LayoutScope } from "./types";

const MAX_HISTORY = 40;

export interface LayoutStoreState {
  loaded: boolean;
  saving: boolean;
  error: string | null;
  folder: string;
  /** Active global layout (default across all careers). */
  globalLayout: LayoutConfig;
  globalPreset: string | null;
  /** Currently loaded career identifier, or null on start/world screen. */
  careerId: string | null;
  /** Optional per-career layout override (null = inherits globalLayout). */
  careerLayout: LayoutConfig | null;
  careerPreset: string | null;
  /** Which scope the developer is currently editing ("global" by default). */
  editScope: LayoutScope;
  /**
   * Career-mode Live Edit toggle.
   * Always OFF by default and only toggleable inside Developer Studio.
   */
  liveEdit: boolean;
  undoCount: number;
  redoCount: number;
}

let state: LayoutStoreState = {
  loaded: false,
  saving: false,
  error: null,
  folder: "",
  globalLayout: createDefaultLayout(),
  globalPreset: "Game Default (6-Pillar)",
  careerId: null,
  careerLayout: null,
  careerPreset: null,
  editScope: "global",
  liveEdit: false,
  undoCount: 0,
  redoCount: 0,
};

let undoStack: { scope: LayoutScope; layout: LayoutConfig; preset: string | null }[] = [];
let redoStack: { scope: LayoutScope; layout: LayoutConfig; preset: string | null }[] = [];
let saveTimer: number | null = null;
let pendingSave: { scope: LayoutScope; layout: LayoutConfig; preset: string | null } | null = null;

const listeners = new Set<(s: LayoutStoreState) => void>();

function emit() {
  state = {
    ...state,
    undoCount: undoStack.length,
    redoCount: redoStack.length,
  };
  listeners.forEach((fn) => fn(state));
}

/** The layout currently rendered by the real game. */
export function getActiveLayout(s: LayoutStoreState = state): LayoutConfig {
  if (s.careerId && s.careerLayout) return s.careerLayout;
  return s.globalLayout;
}

/** The layout currently targeted by Dev Studio / Live Edit mutations. */
export function getEditingLayout(s: LayoutStoreState = state): LayoutConfig {
  if (s.editScope === "career" && s.careerId) {
    return s.careerLayout ?? s.globalLayout;
  }
  return s.globalLayout;
}

export function getActivePresetName(s: LayoutStoreState = state): string | null {
  if (s.editScope === "career" && s.careerId && s.careerLayout) return s.careerPreset;
  return s.globalPreset;
}

async function persistNow(scope: LayoutScope, layout: LayoutConfig, preset: string | null) {
  state = { ...state, saving: true, error: null };
  emit();
  try {
    await layoutApi.saveActive(scope, layout, preset);
    state = { ...state, saving: false, error: null };
    emit();
  } catch (e) {
    state = { ...state, saving: false, error: String(e) };
    emit();
  }
}

function scheduleSave(scope: LayoutScope, layout: LayoutConfig, preset: string | null, immediate = false) {
  if (saveTimer !== null) {
    window.clearTimeout(saveTimer);
    saveTimer = null;
  }
  pendingSave = { scope, layout: cloneLayout(layout), preset };
  if (immediate) {
    const p = pendingSave;
    pendingSave = null;
    void persistNow(p.scope, p.layout, p.preset);
    return;
  }
  saveTimer = window.setTimeout(() => {
    saveTimer = null;
    if (!pendingSave) return;
    const p = pendingSave;
    pendingSave = null;
    void persistNow(p.scope, p.layout, p.preset);
  }, 220);
}

/** Loads active global layout and any per-career override from disk. */
export async function refreshLayoutState(): Promise<void> {
  try {
    const boot = await layoutApi.loadState();
    const globalLayout = boot.global ? normalizeLayout(boot.global) : createDefaultLayout();
    const careerLayout = boot.career_override ? normalizeLayout(boot.career_override) : null;
    const careerId = boot.career_id;
    const editScope: LayoutScope = careerId && careerLayout ? state.editScope : "global";
    const devOn = loadPrefs().devStudio;
    state = {
      ...state,
      loaded: true,
      error: null,
      folder: boot.folder,
      globalLayout,
      globalPreset: boot.global ? boot.global_preset : "Game Default (6-Pillar)",
      careerId,
      careerLayout,
      careerPreset: boot.career_preset,
      editScope: careerId ? editScope : "global",
      liveEdit: devOn && careerId ? state.liveEdit : false,
    };
    emit();
  } catch (e) {
    state = { ...state, loaded: true, error: String(e) };
    emit();
  }
}

/** Applies a layout edit with undo/redo history and automatic persistence. */
export function updateLayout(
  updater: LayoutConfig | ((draft: LayoutConfig) => LayoutConfig | void),
  opts?: { scope?: LayoutScope; preset?: string | null; immediate?: boolean; skipHistory?: boolean },
): void {
  const scope: LayoutScope = opts?.scope ?? (state.editScope === "career" && state.careerId ? "career" : "global");
  const prevLayout = scope === "career" ? (state.careerLayout ?? state.globalLayout) : state.globalLayout;
  const prevPreset = scope === "career" ? state.careerPreset : state.globalPreset;

  let next: LayoutConfig;
  if (typeof updater === "function") {
    const draft = cloneLayout(prevLayout);
    const res = updater(draft);
    next = normalizeLayout(res ?? draft);
  } else {
    next = normalizeLayout(updater);
  }

  if (!opts?.skipHistory) {
    undoStack = [...undoStack.slice(-(MAX_HISTORY - 1)), { scope, layout: cloneLayout(prevLayout), preset: prevPreset }];
    redoStack = [];
  }

  const nextPreset = opts?.preset !== undefined ? opts.preset : null;
  if (scope === "career") {
    state = { ...state, careerLayout: next, careerPreset: nextPreset, error: null };
  } else {
    state = { ...state, globalLayout: next, globalPreset: nextPreset, error: null };
  }
  emit();
  scheduleSave(scope, next, nextPreset, !!opts?.immediate);
}

export function undoLayout(): void {
  const top = undoStack.pop();
  if (!top) return;
  const curLayout = top.scope === "career" ? (state.careerLayout ?? state.globalLayout) : state.globalLayout;
  const curPreset = top.scope === "career" ? state.careerPreset : state.globalPreset;
  redoStack.push({ scope: top.scope, layout: cloneLayout(curLayout), preset: curPreset });

  if (top.scope === "career") {
    state = { ...state, careerLayout: top.layout, careerPreset: top.preset };
  } else {
    state = { ...state, globalLayout: top.layout, globalPreset: top.preset };
  }
  emit();
  scheduleSave(top.scope, top.layout, top.preset, true);
}

export function redoLayout(): void {
  const top = redoStack.pop();
  if (!top) return;
  const curLayout = top.scope === "career" ? (state.careerLayout ?? state.globalLayout) : state.globalLayout;
  const curPreset = top.scope === "career" ? state.careerPreset : state.globalPreset;
  undoStack.push({ scope: top.scope, layout: cloneLayout(curLayout), preset: curPreset });

  if (top.scope === "career") {
    state = { ...state, careerLayout: top.layout, careerPreset: top.preset };
  } else {
    state = { ...state, globalLayout: top.layout, globalPreset: top.preset };
  }
  emit();
  scheduleSave(top.scope, top.layout, top.preset, true);
}

export function setEditScope(scope: LayoutScope): void {
  if (scope === "career" && !state.careerId) return;
  state = { ...state, editScope: scope };
  emit();
}

/** Creates a per-career layout override seeded from the current Global layout. */
export async function enableCareerOverride(): Promise<void> {
  if (!state.careerId) return;
  const copy = cloneLayout(state.globalLayout);
  state = { ...state, careerLayout: copy, careerPreset: state.globalPreset, editScope: "career" };
  emit();
  await persistNow("career", copy, state.globalPreset);
}

/** Removes the current career's override so it returns to Global. */
export async function clearCareerOverride(): Promise<void> {
  await layoutApi.clearCareerOverride();
  state = { ...state, careerLayout: null, careerPreset: null, editScope: "global" };
  emit();
}

/** Copies the current career's override into Global and clears the override. */
export async function promoteCareerToGlobal(): Promise<void> {
  if (!state.careerLayout) return;
  const copy = cloneLayout(state.careerLayout);
  const preset = state.careerPreset;
  state = { ...state, globalLayout: copy, globalPreset: preset, careerLayout: null, careerPreset: null, editScope: "global" };
  emit();
  await persistNow("global", copy, preset);
  await layoutApi.clearCareerOverride();
}

/** Applies a saved or built-in preset to the target scope (defaults to current editScope). */
export function applyLayoutPreset(preset: LayoutPreset, scope?: LayoutScope): void {
  const targetScope: LayoutScope = scope ?? (state.editScope === "career" && state.careerId ? "career" : "global");
  updateLayout(cloneLayout(normalizeLayout(preset.layout)), {
    scope: targetScope,
    preset: preset.name,
    immediate: true,
  });
}

/** Resets Global (or Career) layout back to the built-in 6-pillar default. */
export async function resetLayoutToDefault(scope?: LayoutScope): Promise<void> {
  const targetScope: LayoutScope = scope ?? state.editScope;
  if (targetScope === "career") {
    await clearCareerOverride();
    return;
  }
  const def = createDefaultLayout();
  undoStack = [...undoStack.slice(-(MAX_HISTORY - 1)), { scope: "global", layout: cloneLayout(state.globalLayout), preset: state.globalPreset }];
  redoStack = [];
  state = { ...state, globalLayout: def, globalPreset: "Game Default (6-Pillar)", error: null };
  emit();
  try {
    await layoutApi.resetGlobal();
  } catch (e) {
    state = { ...state, error: String(e) };
    emit();
  }
}

/**
 * Turns Career-mode Live Edit ON or OFF.
 * Never activates when Developer Studio is disabled in Options.
 */
export function setLiveEdit(on: boolean): void {
  const allowed = loadPrefs().devStudio;
  state = { ...state, liveEdit: allowed ? on : false };
  emit();
}

export function setLayoutPresetTag(scope: LayoutScope, presetName: string | null): void {
  if (scope === "career") {
    state = { ...state, careerPreset: presetName };
  } else {
    state = { ...state, globalPreset: presetName };
  }
  emit();
}

export function useLayoutStore(): LayoutStoreState {
  const [snap, setSnap] = useState<LayoutStoreState>(state);
  useEffect(() => {
    listeners.add(setSnap);
    setSnap(state);
    return () => {
      listeners.delete(setSnap);
    };
  }, []);
  return snap;
}
