import { createContext, ReactNode, useContext } from "react";
import type { CareerHeader, PlayedMatch, PortalBootstrap, SavedMatchInfo, TalkKind } from "../types";
import type { Tab } from "../screens/career/CareerScreen";
import type { AnLink } from "../analytics/AnalyticsScreen";

/**
 * Shared career actions & live state passed down to every Dashboard Widget,
 * Custom Page, and Embedded Full-Screen Module so modules work seamlessly
 * anywhere they are placed.
 */
export interface CareerModuleContextValue {
  header: CareerHeader;
  refresh: number;
  bootstrapPortal?: PortalBootstrap | null;
  busy: boolean;
  busyLabel?: string | null;
  trades: boolean;
  screens: Tab[];
  anLink: AnLink | null;
  compPage: { id: number | null; intlKey: string | null } | null;
  setCompPage: (v: { id: number | null; intlKey: string | null } | null) => void;
  onTab: (t: Tab) => void;
  onChange: () => void | Promise<void>;
  onPlayer: (id: number) => void;
  onManage?: (id: number) => void;
  onResume: (c: { id: number; kind: TalkKind }) => void;
  onContinue: () => void;
  onDeadlineDay: () => void;
  onOpenAnalytics: (section: string, sub: string, args: Record<string, unknown>) => void;
  onWatchSaved: (m: { played: PlayedMatch; info: SavedMatchInfo }) => void;
  onWatchLast?: (played: PlayedMatch) => void;
  onReadKickfeed: () => void;
  /** Lightweight header-only refresh (updates badges without re-indexing world names or re-fetching all panels). */
  onHeaderSync?: () => void;
  pendingInboxKey?: string | null;
  onOpenInboxItem?: (key: string) => void;
  onConsumeInboxKey?: () => void;
}

const Ctx = createContext<CareerModuleContextValue | null>(null);

export function CareerModuleProvider({
  value,
  children,
}: {
  value: CareerModuleContextValue;
  children: ReactNode;
}) {
  return <Ctx.Provider value={value}>{children}</Ctx.Provider>;
}

export function useCareerModule(): CareerModuleContextValue | null {
  return useContext(Ctx);
}
