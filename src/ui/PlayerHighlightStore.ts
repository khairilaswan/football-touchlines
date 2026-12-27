import { useEffect, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import type { Id } from "../types";

export interface PlayerInterestMarkers {
  scouted: Id[];
  scouting_active?: Id[];
  shortlisted: Id[];
  active_bid: Id[];
}

export type PlayerHighlightKind = "bid" | "shortlisted" | "scouted" | null;

interface HighlightSets {
  scouted: Set<Id>;
  scoutingActive: Set<Id>;
  shortlisted: Set<Id>;
  activeBid: Set<Id>;
}

let state: HighlightSets = {
  scouted: new Set(),
  scoutingActive: new Set(),
  shortlisted: new Set(),
  activeBid: new Set(),
};

const listeners = new Set<() => void>();
let inflight: Promise<void> | null = null;

function notify() {
  for (const fn of listeners) fn();
}

/** Reloads scouted / actively-scouting / shortlisted / active-bid external player IDs from backend. */
export function refreshPlayerHighlights(): Promise<void> {
  if (inflight) return inflight;
  inflight = invoke<PlayerInterestMarkers>("player_interest_markers")
    .then((m) => {
      state = {
        scouted: new Set(m.scouted),
        scoutingActive: new Set(m.scouting_active ?? []),
        shortlisted: new Set(m.shortlisted),
        activeBid: new Set(m.active_bid),
      };
      notify();
    })
    .catch(() => {
      /* career may not be loaded yet */
    })
    .finally(() => {
      inflight = null;
    });
  return inflight;
}

export function clearPlayerHighlights() {
  state = { scouted: new Set(), scoutingActive: new Set(), shortlisted: new Set(), activeBid: new Set() };
  notify();
}

export function isActivelyScouting(id: Id): boolean {
  return state.scoutingActive.has(id);
}

export function getPlayerHighlight(id: Id): PlayerHighlightKind {
  if (state.activeBid.has(id)) return "bid";
  if (state.shortlisted.has(id)) return "shortlisted";
  if (state.scouted.has(id) || state.scoutingActive.has(id)) return "scouted";
  return null;
}

export function highlightReason(id: Id): string | undefined {
  const tags: string[] = [];
  if (state.activeBid.has(id)) tags.push("Active bid");
  if (state.shortlisted.has(id)) tags.push("Shortlisted");
  if (state.scoutingActive.has(id)) tags.push("Scouting in progress");
  else if (state.scouted.has(id)) tags.push("Scouted");
  return tags.length > 0 ? tags.join(" · ") : undefined;
}

/** Reactive hook returning whether an external player should be highlighted yellow. */
export function usePlayerHighlight(id: Id, enabled = true): { kind: PlayerHighlightKind; scoutingActive: boolean; title?: string } {
  const [, bump] = useState(0);
  useEffect(() => {
    if (!enabled) return;
    const onChange = () => bump((n) => n + 1);
    listeners.add(onChange);
    return () => {
      listeners.delete(onChange);
    };
  }, [enabled]);
  if (!enabled) return { kind: null, scoutingActive: false };
  return { kind: getPlayerHighlight(id), scoutingActive: state.scoutingActive.has(id), title: highlightReason(id) };
}

/** Subscribes a container (such as a market table) to highlight store updates. */
export function useHighlightVersion(): number {
  const [version, setVersion] = useState(0);
  useEffect(() => {
    const onChange = () => setVersion((n) => n + 1);
    listeners.add(onChange);
    return () => {
      listeners.delete(onChange);
    };
  }, []);
  return version;
}
