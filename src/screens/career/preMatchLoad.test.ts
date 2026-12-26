import assert from "node:assert/strict";
import test from "node:test";
import type { MatchForecast } from "../../types";
import type { MatchdayOverview } from "../../pds/types";
import {
  canUseFastMatchdayStep,
  clearPreMatchCache,
  getCachedPreMatch,
  preMatchCacheKey,
  prefetchPreMatch,
  shouldWaitCalendarBeat,
} from "./preMatchLoad";

const SAMPLE_FORECAST: MatchForecast = {
  confidence: 100,
  days_ahead: 0,
  referee_named: true,
  conditions: {
    weather: "clear",
    weather_label: "Clear",
    temperature: 26,
    pitch: 82,
    pitch_label: "Very good",
    referee: 12,
    referee_name: "Reece Sharples",
    referee_strictness: 78,
    referee_type: "Card-happy disciplinarian",
    referee_style: { whistle: 80, advantage: 45, consistency: 72, accuracy: 74, home_bias: 50 },
    advice: ["A strict referee; tell your players to stay on their feet."],
  },
};

const SAMPLE_MD: MatchdayOverview = {
  fixture_id: 101,
  opponent_name: "Burnley",
  team: [],
  players: [],
  opponent_team: [],
  opponent_intel: [],
};

test("prefetchPreMatch deduplicates in-flight requests and caches results by date+fixture", async () => {
  clearPreMatchCache();
  const key = preMatchCacheKey("2026-07-04", 101);
  let forecastCalls = 0;
  let mdCalls = 0;

  const fetchForecast = async () => {
    forecastCalls += 1;
    await new Promise((r) => setTimeout(r, 10));
    return SAMPLE_FORECAST;
  };
  const fetchMd = async () => {
    mdCalls += 1;
    await new Promise((r) => setTimeout(r, 10));
    return SAMPLE_MD;
  };

  const [a, b] = await Promise.all([
    prefetchPreMatch(key, fetchForecast, fetchMd),
    prefetchPreMatch(key, fetchForecast, fetchMd),
  ]);

  assert.equal(forecastCalls, 1);
  assert.equal(mdCalls, 1);
  assert.deepEqual(a, b);
  assert.deepEqual(getCachedPreMatch(key), { forecast: SAMPLE_FORECAST, md: SAMPLE_MD });

  // Subsequent prefetch hits cache without invoking fetchers again.
  const c = await prefetchPreMatch(key, fetchForecast, fetchMd);
  assert.equal(forecastCalls, 1);
  assert.equal(mdCalls, 1);
  assert.deepEqual(c, a);
});

test("prefetchPreMatch does not cache when both fetches fail", async () => {
  clearPreMatchCache();
  const key = preMatchCacheKey("2026-07-04", 999);
  const res = await prefetchPreMatch(
    key,
    async () => {
      throw new Error("no backend");
    },
    async () => null,
  );
  assert.deepEqual(res, { forecast: null, md: null });
  assert.equal(getCachedPreMatch(key), undefined);
});

test("canUseFastMatchdayStep enables fast path only on matchday with clear agenda", () => {
  const clearView = { ongoing: null, in_person: [], match_today: null };

  assert.equal(canUseFastMatchdayStep({ matchToday: true, mode: "matchday", agendaView: clearView }), true);
  assert.equal(canUseFastMatchdayStep({ matchToday: true, mode: "smart", agendaView: clearView }), true);
  assert.equal(canUseFastMatchdayStep({ matchToday: true, mode: "next_day", agendaView: clearView }), false);
  assert.equal(canUseFastMatchdayStep({ matchToday: false, mode: "matchday", agendaView: clearView }), false);
  assert.equal(canUseFastMatchdayStep({ matchToday: true, mode: "matchday", agendaView: null }), false);
  assert.equal(
    canUseFastMatchdayStep({
      matchToday: true,
      mode: "matchday",
      agendaView: { ...clearView, ongoing: { entry: 1, title: "Presser", place: "Press Room", left: 20 } as never },
    }),
    false,
  );
  assert.equal(
    canUseFastMatchdayStep({
      matchToday: true,
      mode: "matchday",
      agendaView: { ...clearView, in_person: [{ name: "Chair" } as never] },
    }),
    false,
  );
});

test("shouldWaitCalendarBeat skips 380ms beat when opening PreMatch, intra-day, or using fast matchday", () => {
  assert.equal(shouldWaitCalendarBeat({ isAdvancing: true, fastMatchday: false, openedPreMatch: false }), true);
  assert.equal(shouldWaitCalendarBeat({ isAdvancing: true, fastMatchday: false, openedPreMatch: false, showOverlay: true }), true);
  assert.equal(shouldWaitCalendarBeat({ isAdvancing: true, fastMatchday: false, openedPreMatch: false, showOverlay: false }), false);
  assert.equal(shouldWaitCalendarBeat({ isAdvancing: true, fastMatchday: true, openedPreMatch: false }), false);
  assert.equal(shouldWaitCalendarBeat({ isAdvancing: true, fastMatchday: false, openedPreMatch: true }), false);
  assert.equal(shouldWaitCalendarBeat({ isAdvancing: false, fastMatchday: false, openedPreMatch: false }), false);
});
