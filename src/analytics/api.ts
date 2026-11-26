import { invoke } from "@tauri-apps/api/core";
import type { Answer, CompareRadarView, CompetitionAnalysisView, Dashboard, Panel, PlayerAnalysisView, SectionView } from "./types";

export const anApi = {
  section: (section: string, tab: string, args: Record<string, unknown>) => invoke<SectionView>("analytics_section", { section, tab, args }),
  visuals: (page: string, args: Record<string, unknown>) => invoke<Panel[]>("page_visuals", { page, args }),
  playerAnalysis: (playerId: number) => invoke<PlayerAnalysisView>("player_analysis", { playerId }),
  playerRadarCompare: (playerId: number, otherId: number) => invoke<CompareRadarView>("player_radar_compare", { playerId, otherId }),
  competitionAnalysis: (compKey?: string | null, entity?: string | null) =>
    invoke<CompetitionAnalysisView>("competition_analysis", { compKey: compKey ?? null, entity: entity ?? null }),
  ask: (question: string) => invoke<Answer>("analytics_ask", { question }),
  dashboard: () => invoke<Dashboard>("analytics_dashboard"),
  pin: (section: string, tab: string, panel: string, args: unknown, title: string) => invoke<void>("analytics_pin", { section, tab, panel, args, title }),
  unpin: (id: number) => invoke<void>("analytics_unpin", { id }),
  movePin: (id: number, up: boolean) => invoke<void>("analytics_move_pin", { id, up }),
  addAlert: (kind: string, player: number | null, n: number) => invoke<void>("analytics_add_alert", { kind, player, n }),
  removeAlert: (id: number) => invoke<void>("analytics_remove_alert", { id }),
};
