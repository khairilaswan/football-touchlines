import { invoke } from "@tauri-apps/api/core";
import { inDesktop } from "../api";
import type { LayoutBootstrap, LayoutConfig, LayoutPreset, LayoutPresetSummary, LayoutScope } from "./types";

const LS_GLOBAL = "fsw.layout.global.v1";
const LS_PRESETS = "fsw.layout.presets.v1";

function readLs<T>(key: string, fallback: T): T {
  try {
    const raw = localStorage.getItem(key);
    return raw ? (JSON.parse(raw) as T) : fallback;
  } catch {
    return fallback;
  }
}

export const layoutApi = {
  async loadState(): Promise<LayoutBootstrap> {
    if (!inDesktop) {
      const saved = readLs<{ layout: LayoutConfig; preset: string | null } | null>(LS_GLOBAL, null);
      return {
        global: saved?.layout ?? null,
        global_preset: saved?.preset ?? null,
        career_id: null,
        career_override: null,
        career_preset: null,
        folder: "localStorage",
      };
    }
    return invoke<LayoutBootstrap>("layout_load_state");
  },

  async saveActive(scope: LayoutScope, layout: LayoutConfig, preset: string | null): Promise<void> {
    if (!inDesktop) {
      localStorage.setItem(LS_GLOBAL, JSON.stringify({ layout, preset }));
      return;
    }
    return invoke<void>("layout_save_active", { scope, layout, preset });
  },

  async clearCareerOverride(): Promise<void> {
    if (!inDesktop) return;
    return invoke<void>("layout_clear_career_override");
  },

  async resetGlobal(): Promise<void> {
    if (!inDesktop) {
      localStorage.removeItem(LS_GLOBAL);
      return;
    }
    return invoke<void>("layout_reset_global");
  },

  async listPresets(): Promise<LayoutPresetSummary[]> {
    if (!inDesktop) {
      const list = readLs<LayoutPreset[]>(LS_PRESETS, []);
      return list.map((p) => ({
        name: p.name,
        description: p.description,
        author: p.author,
        tags: p.tags,
        saved: p.saved,
        menu_count: p.layout.menus.length,
        page_count: Object.keys(p.layout.pages ?? {}).length,
      }));
    }
    return invoke<LayoutPresetSummary[]>("layout_presets_list");
  },

  async savePreset(preset: LayoutPreset): Promise<LayoutPresetSummary> {
    if (!inDesktop) {
      const list = readLs<LayoutPreset[]>(LS_PRESETS, []).filter((x) => x.name !== preset.name);
      list.push(preset);
      localStorage.setItem(LS_PRESETS, JSON.stringify(list));
      return {
        name: preset.name,
        description: preset.description,
        author: preset.author,
        tags: preset.tags,
        saved: preset.saved,
        menu_count: preset.layout.menus.length,
        page_count: Object.keys(preset.layout.pages ?? {}).length,
      };
    }
    return invoke<LayoutPresetSummary>("layout_preset_save", { preset });
  },

  async getPreset(name: string): Promise<LayoutPreset> {
    if (!inDesktop) {
      const found = readLs<LayoutPreset[]>(LS_PRESETS, []).find((x) => x.name === name);
      if (!found) throw new Error(`No layout preset called ${name}`);
      return found;
    }
    return invoke<LayoutPreset>("layout_preset_get", { name });
  },

  async deletePreset(name: string): Promise<void> {
    if (!inDesktop) {
      const list = readLs<LayoutPreset[]>(LS_PRESETS, []).filter((x) => x.name !== name);
      localStorage.setItem(LS_PRESETS, JSON.stringify(list));
      return;
    }
    return invoke<void>("layout_preset_delete", { name });
  },

  async exportPreset(name?: string, rawJson?: string): Promise<string | null> {
    if (!inDesktop) return null;
    return invoke<string | null>("layout_preset_export", {
      name: name ?? null,
      rawJson: rawJson ?? null,
    });
  },

  async importPreset(): Promise<LayoutPresetSummary | null> {
    if (!inDesktop) return null;
    return invoke<LayoutPresetSummary | null>("layout_preset_import");
  },

  async importPresetJson(json: string): Promise<LayoutPresetSummary> {
    if (!inDesktop) {
      const parsed = JSON.parse(json) as LayoutPreset;
      return layoutApi.savePreset(parsed);
    }
    return invoke<LayoutPresetSummary>("layout_preset_import_json", { json });
  },
};
