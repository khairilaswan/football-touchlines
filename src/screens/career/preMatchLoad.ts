import type { MatchForecast } from "../../types";
import type { MatchdayOverview } from "../../pds/types";
import type { AgendaView } from "../../agenda/types";
import type { ContinueMode } from "../../agenda/continueLogic";

export interface PreMatchBundle {
  forecast: MatchForecast | null;
  md: MatchdayOverview | null;
}

const MAX_CACHE_ENTRIES = 8;
const cache = new Map<string, PreMatchBundle>();
const inflight = new Map<string, Promise<PreMatchBundle>>();

export function preMatchCacheKey(date: string, fixtureId: number): string {
  return `${date}:${fixtureId}`;
}

export function getCachedPreMatch(key: string): PreMatchBundle | undefined {
  return cache.get(key);
}

export function setCachedPreMatch(key: string, bundle: PreMatchBundle): void {
  if (cache.has(key)) cache.delete(key);
  cache.set(key, bundle);
  if (cache.size > MAX_CACHE_ENTRIES) {
    const oldest = cache.keys().next().value;
    if (oldest !== undefined) cache.delete(oldest);
  }
}

export function clearPreMatchCache(): void {
  cache.clear();
  inflight.clear();
}

/**
 * Fetches match forecast and matchday PDS overview with deduplication and caching
 * so opening the PreMatch modal on matchday is instant with zero layout shift.
 */
export function prefetchPreMatch(
  key: string,
  fetchForecast: () => Promise<MatchForecast | null>,
  fetchMd: () => Promise<MatchdayOverview | null>,
): Promise<PreMatchBundle> {
  const cached = cache.get(key);
  if (cached) return Promise.resolve(cached);

  const existing = inflight.get(key);
  if (existing) return existing;

  const job = Promise.all([
    fetchForecast().catch(() => null),
    fetchMd().catch(() => null),
  ]).then(([forecast, md]) => {
    const bundle: PreMatchBundle = { forecast, md };
    // Only cache when at least one payload succeeded so transient failures can retry.
    if (forecast !== null || md !== null) {
      setCachedPreMatch(key, bundle);
    }
    inflight.delete(key);
    return bundle;
  });

  inflight.set(key, job);
  return job;
}

/**
 * Fast-path check for clicking Matchday / Continue when today is already matchday:
 * when we already have an up-to-date agenda snapshot with no ongoing meeting and
 * no in-person conversation, skip the extra `agendaApi.view()` round-trip and
 * skip mounting the 7-day ProcessingCalendarOverlay + its 380ms minimum beat.
 */
export function canUseFastMatchdayStep(opts: {
  matchToday: boolean;
  mode: ContinueMode;
  agendaView: Pick<AgendaView, "ongoing" | "in_person" | "match_today"> | null;
}): boolean {
  if (!opts.matchToday) return false;
  if (opts.mode !== "matchday" && opts.mode !== "smart") return false;
  const v = opts.agendaView;
  if (!v) return false;
  if (v.ongoing) return false;
  if (v.in_person.length > 0) return false;
  return true;
}

/**
 * Whether `guard("Advancing…")` should wait out the 380ms minimum calendar beat.
 * Skip the artificial sleep whenever no full-screen overlay is shown (intra-day
 * steps), we opened the Matchday modal directly, or took the same-day fast path.
 */
export function shouldWaitCalendarBeat(opts: {
  isAdvancing: boolean;
  fastMatchday: boolean;
  openedPreMatch: boolean;
  showOverlay?: boolean;
}): boolean {
  if (!opts.isAdvancing) return false;
  if (opts.showOverlay === false) return false;
  if (opts.fastMatchday || opts.openedPreMatch) return false;
  return true;
}
