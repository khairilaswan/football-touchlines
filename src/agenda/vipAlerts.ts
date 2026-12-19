import type { Place, VipArrival, Who } from "./types";
import { PLACE_TITLE } from "./types";

/**
 * Pure mirror of the backend VIP significance rule:
 * - Club owner arriving anywhere on the club campus (training ground, office, academy, boardroom)
 * - Senior board figures dropping into the training ground or academy
 * - Player agents visiting the training ground or club office
 */
export function isSignificantVip(who: Who, role: string, place: Place): boolean {
  if (who.kind === "owner") {
    return place === "training_ground" || place === "office" || place === "academy" || place === "boardroom";
  }
  if (who.kind === "staff") {
    const r = role.toLowerCase();
    const isBoardVip =
      r.includes("chairman") ||
      r.includes("chief executive") ||
      r.includes("ceo") ||
      r.includes("non-executive") ||
      r.includes("director");
    return isBoardVip && (place === "training_ground" || place === "academy");
  }
  if (who.kind === "agent") {
    return place === "training_ground" || place === "office";
  }
  return false;
}

/** Returns only arrivals whose `id` has not yet been surfaced in `seenIds`. */
export function detectNewVipArrivals(seenIds: Set<string>, arrivals: VipArrival[] | null | undefined): VipArrival[] {
  if (!arrivals || arrivals.length === 0) return [];
  return arrivals.filter((a) => !seenIds.has(a.id));
}

/** Builds clean toast/banner copy and primary CTA metadata for a VIP arrival. */
export function formatVipAlertCopy(arrival: VipArrival): {
  title: string;
  body: string;
  primaryActionLabel: string;
  firstName: string;
} {
  const firstName = arrival.name.trim().split(/\s+/)[0] || arrival.name;
  const placeName = arrival.place_title || PLACE_TITLE[arrival.place] || arrival.place;
  const title = `${arrival.name} · ${arrival.role}`;
  const body = arrival.headline || `${arrival.name} has arrived at ${placeName.toLowerCase()}${arrival.doing ? ` — ${arrival.doing}` : ""}.`;
  const primaryActionLabel = arrival.same_place
    ? `Talk to ${firstName}`
    : `Go to ${placeName}`;
  return { title, body, primaryActionLabel, firstName };
}

/** Formats the accompanying KickChat phone heads-up text for previews and tests. */
export function buildVipPhoneMessage(arrival: VipArrival): string {
  const placeName = (arrival.place_title || PLACE_TITLE[arrival.place] || arrival.place).toLowerCase();
  const doingPart = arrival.doing ? ` — ${arrival.doing.toLowerCase()}` : "";
  if (arrival.same_place) {
    return `Heads up boss — ${arrival.name} (${arrival.role}) just arrived at the ${placeName}${doingPart}. Thought you should know straight away.`;
  }
  return `Heads up boss — ${arrival.name} (${arrival.role}) just turned up at the ${placeName}${doingPart}. Might be worth heading over to greet them.`;
}

// ------------------------------------------------------------------ live bus

const seenSessionIds = new Set<string>();
const dismissedSessionIds = new Set<string>();
const vipListeners = new Set<(arrival: VipArrival) => void>();

/**
 * Reports the latest `AgendaView.vip_arrivals` list from LocationBar or LocationPanel.
 * Emits newly arrived VIPs once per session to the global Assistant VIP Toast in CareerScreen.
 */
export function reportVipArrivals(arrivals: VipArrival[] | null | undefined): VipArrival[] {
  const fresh = detectNewVipArrivals(seenSessionIds, arrivals);
  for (const a of fresh) {
    seenSessionIds.add(a.id);
    vipListeners.forEach((fn) => fn(a));
  }
  return fresh;
}

/** Subscribes to newly detected VIP arrival notifications. */
export function subscribeVipArrival(fn: (arrival: VipArrival) => void): () => void {
  vipListeners.add(fn);
  return () => {
    vipListeners.delete(fn);
  };
}

/** Marks a VIP alert dismissed for the current session so banner & toast stay in sync. */
export function dismissVipArrival(id: string): void {
  dismissedSessionIds.add(id);
}

/** True when the user already dismissed this VIP arrival banner. */
export function isVipArrivalDismissed(id: string): boolean {
  return dismissedSessionIds.has(id);
}

/** Resets in-memory deduplication state (used in unit tests). */
export function resetVipAlertState(): void {
  seenSessionIds.clear();
  dismissedSessionIds.clear();
}
