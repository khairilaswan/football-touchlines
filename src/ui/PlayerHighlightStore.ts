import { useEffect, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import type { Id } from "../types";

export interface PlayerInterestMarkers {
  scouted: Id[];
  shortlisted: Id[];
  active_bid: Id[];
}

export type PlayerHighlightKind = "bid" | "shortlisted" | "scouted" | null;

interface HighlightSets {
  scouted: Set<Id>;
  shortlisted: Set<Id>;
  activeBid: Set<Id>;
}

let state: HighlightSets = {
  scouted: new Set(),
  shortlisted: new Set(),
  activeBid: new Set(),
};

const listeners = new Set<() => void>();
let inflight: Promise<void> | null = null;

function notify() {
  for (const fn of listeners) fn();
}

/** Reloads scouted / shortlisted / active-bid external player IDs from backend. */
export function refreshPlayerHighlights(): Promise<void> {
  if (inflight) return inflight;
  inflight = invoke<PlayerInterestMarkers>("player_interest_markers")
    .then((m) => {
      state = {
        scouted: new Set(m.scouted),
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
  state = { scouted: new Set(), shortlisted: new Set(), activeBid: new Set() };
  notify();
}

export function getPlayerHighlight(id: Id): PlayerHighlightKind {
  if (state.activeBid.has(id)) return "bid";
  if (state.shortlisted.has(id)) return "shortlisted";
  if (state.scouted.has(id)) return "scouted";
  return null;
}

export function highlightReason(id: Id): string | undefined {
  const tags: string[] = [];
  if (state.activeBid.has(id)) tags.push("Active bid");
  if (state.shortlisted.has(id)) tags.push("Shortlisted");
  if (state.scouted.has(id)) tags.push("Scouted");
  return tags.length > 0 ? tags.join(" · ") : undefined;
}

/** Reactive hook returning whether an external player should be highlighted yellow. */
export function usePlayerHighlight(id: Id, enabled = true): { kind: PlayerHighlightKind; title?: string } {
  const [, bump] = useState(0);
  useEffect(() => {
    if (!enabled) return;
    const onChange = () => bump((n) => n + 1);
    listeners.add(onChange);
    return () => {
      listeners.delete(onChange);
    };
  }, [enabled]);
  if (!enabled) return { kind: null };
  return { kind: getPlayerHighlight(id), title: highlightReason(id) };
}
