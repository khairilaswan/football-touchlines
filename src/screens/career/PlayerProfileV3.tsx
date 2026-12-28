import { useId, useMemo } from "react";
import PortraitFrame from "../../studio/PortraitFrame";
import Face from "../../components/Face";
import { NationLink } from "../../intl/NationLink";
import { ClubLink, CompetitionLink } from "../../ui/GameNav";
import { label, money, niceDate } from "../../api";
import { formatAttr } from "../../ui/prefs";
import type { AttrScale } from "../../ui/prefs";
import { boostClass } from "../../pds/StateChips";
import type { PlayerPds } from "../../pds/types";
import { loadPrefs } from "../../ui/prefs";
import type { PlayerAnalysisView } from "../../analytics/types";
import type {
  Catalogue,
  Id,
  PlayerProfile as Profile,
  Position,
} from "../../types";
import { COLUMNS, TIPS } from "./PlayerProfile";
import "./player-profile-v3.css";

type ProfileTab =
  | "overview"
  | "analysis"
  | "matchlog"
  | "charts"
  | "background"
  | "stats"
  | "history"
  | "contract"
  | "states";

const POS_FULL: Record<Position, string> = {
  GK: "Goalkeeper",
  LB: "Left-Back",
  CB: "Centre-Back",
  RB: "Right-Back",
  DM: "Defensive Midfielder",
  CM: "Central Midfielder",
  LW: "Left Winger",
  AM: "Attacking Midfielder",
  RW: "Right Winger",
  ST: "Striker",
};

/** Horizontal pitch coordinates [left%, top%] matching FM24 left-to-right pitch. */
const POS_HORIZ: Record<Position, [number, number]> = {
  GK: [9, 50],
  LB: [28, 17],
  CB: [25, 50],
  RB: [28, 83],
  DM: [43, 50],
  CM: [56, 50],
  LW: [73, 17],
  AM: [71, 50],
  RW: [73, 83],
  ST: [88, 50],
};

const GK_PRIMARY_ATTRS = [
  "aerial_reach",
  "command_of_area",
  "communication",
  "eccentricity",
  "first_touch",
  "handling",
  "kicking",
  "one_on_ones",
  "passing",
  "tendency_to_punch",
  "reflexes",
  "rushing_out",
  "throwing",
  "gk_positioning",
];

const GK_TECH_ATTRS = ["free_kick_taking", "penalty_taking", "technique"];

function attrDisplayName(key: string): string {
  if (key === "tendency_to_punch") return "Punching (Tendency)";
  if (key === "rushing_out") return "Rushing Out (Tendency)";
  if (key === "gk_positioning") return "Positioning (GK)";
  return label(key);
}

function v3Tier(v: number): string {
  if (v >= 80) return "v3p-tier-elite";
  if (v >= 65) return "v3p-tier-good";
  if (v >= 50) return "v3p-tier-mid";
  return "v3p-tier-low";
}

function ratingPillTone(r: number | null | undefined): string {
  if (r == null) return "none";
  if (r >= 7.15) return "elite";
  if (r >= 6.8) return "good";
  if (r >= 6.4) return "mid";
  return "low";
}

function toHalfStars(score100: number): number {
  const raw = Math.max(0.5, Math.min(5, score100 / 20));
  return Math.round(raw * 2) / 2;
}

function estimatePotentialStars(p: Profile, currentAbility: number): { solid: number; ceiling: number } {
  if (p.potential_range) {
    const lo = toHalfStars(p.potential_range[0]);
    const hi = toHalfStars(p.potential_range[1]);
    return { solid: Math.min(lo, hi), ceiling: Math.max(lo, hi) };
  }
  const hint = p.potential_hint.toLowerCase();
  const base = toHalfStars(currentAbility);
  if (hint.includes("world") || hint.includes("generational") || hint.includes("special")) {
    return { solid: Math.min(5, Math.max(base, 4.5)), ceiling: 5 };
  }
  if (hint.includes("star") || hint.includes("huge") || hint.includes("great") || hint.includes("lot of room")) {
    return { solid: Math.min(5, base + 0.5), ceiling: Math.min(5, base + 1.5) };
  }
  if (hint.includes("improve") || hint.includes("room") || hint.includes("grow") || hint.includes("promising")) {
    return { solid: Math.min(5, base + 0.5), ceiling: Math.min(5, base + 1) };
  }
  if (hint.includes("peak") || hint.includes("limit") || hint.includes("best") || hint.includes("decline")) {
    return { solid: base, ceiling: base };
  }
  return { solid: base, ceiling: Math.min(5, base + 0.5) };
}

function reputationTier(rep?: { home: number; current: number; world: number }): string {
  if (!rep) return "Local";
  const val = Math.max(rep.world ?? 0, rep.current ?? 0);
  if (val >= 80) return "Worldwide";
  if (val >= 65) return "Continental";
  if (val >= 45) return "National";
  if (val >= 25) return "Regional";
  return "Local";
}

function mediaDescription(p: Profile): string {
  const pl = p.detail.player;
  const age = p.detail.age;
  const ab = p.ability_range ? (p.ability_range[0] + p.ability_range[1]) / 2 : pl.ability;
  const posWord = POS_FULL[pl.position].toLowerCase();
  if (age <= 20 && ab >= 72) return `Wonderkid ${posWord}`;
  if (age <= 21 && ab >= 58) return `Promising ${posWord}`;
  if (pl.position === "GK") {
    if ((pl.attributes.command_of_area ?? 0) >= 75) return "Commanding goalkeeper";
    if ((pl.attributes.reflexes ?? 0) >= 78) return "Shot-stopping goalkeeper";
    return age >= 30 ? "Veteran goalkeeper" : "Goalkeeper";
  }
  if (ab >= 82) return `World-class ${posWord}`;
  if (ab >= 72) return `Elite ${posWord}`;
  if (age >= 31) return `Experienced ${posWord}`;
  return POS_FULL[pl.position];
}

function StarBar({
  solid,
  ceiling,
  small = false,
}: {
  solid: number;
  ceiling?: number;
  small?: boolean;
}) {
  const uid = useId();
  const maxCeil = ceiling ?? solid;
  return (
    <span className="v3p-stars" aria-label={`${solid} out of 5 stars`}>
      {[1, 2, 3, 4, 5].map((i) => {
        const isFullGold = solid >= i;
        const isHalfGold = !isFullGold && solid >= i - 0.5;
        const isSilver = !isFullGold && !isHalfGold && maxCeil >= i;
        const isHalfSilver = !isFullGold && !isHalfGold && !isSilver && maxCeil >= i - 0.5;
        const fill = isFullGold
          ? "#f5b82e"
          : isHalfGold
            ? `url(#${uid}-hg-${i})`
            : isSilver
              ? "#9ca3af"
              : isHalfSilver
                ? `url(#${uid}-hs-${i})`
                : "#343746";
        return (
          <svg
            key={i}
            className={`v3p-star ${small ? "sm" : ""}`}
            viewBox="0 0 20 20"
            aria-hidden="true"
          >
            {isHalfGold && (
              <defs>
                <linearGradient id={`${uid}-hg-${i}`}>
                  <stop offset="50%" stopColor="#f5b82e" />
                  <stop offset="50%" stopColor={maxCeil >= i ? "#9ca3af" : "#343746"} />
                </linearGradient>
              </defs>
            )}
            {isHalfSilver && (
              <defs>
                <linearGradient id={`${uid}-hs-${i}`}>
                  <stop offset="50%" stopColor="#9ca3af" />
                  <stop offset="50%" stopColor="#343746" />
                </linearGradient>
              </defs>
            )}
            <path
              d="M10 1.4l2.55 5.18 5.72.83-4.14 4.03.98 5.7L10 14.44 4.89 17.14l.98-5.7L1.73 7.41l5.72-.83L10 1.4z"
              fill={fill}
            />
          </svg>
        );
      })}
    </span>
  );
}

interface CareerSpell {
  fromYear: number;
  toYear: number;
  club_id: Id;
  club: string;
  apps: number;
  goals: number;
  assists: number;
  ratingSum: number;
  ratingApps: number;
}

export default function PlayerProfileV3Overview({
  playerId,
  p,
  portrait,
  pds,
  analysis,
  catalogue,
  focusRole,
  setFocusRole,
  attrScale,
  onSelectTab,
  hideIdentityBar = false,
}: {
  playerId: Id;
  p: Profile;
  portrait: string | null;
  pds: PlayerPds | null;
  analysis: PlayerAnalysisView | null;
  catalogue: Catalogue | null;
  focusRole: string;
  setFocusRole: (role: string) => void;
  attrScale: AttrScale;
  onSelectTab: (tab: ProfileTab) => void;
  hideIdentityBar?: boolean;
}) {
  const d = p.detail;
  const pl = d.player;
  const a = pl.attributes;
  const gk = pl.position === "GK";
  const fog = p.attribute_ranges;

  const { primaryKeyAttrs, preferableAttrs } = useMemo(() => {
    const entry = catalogue?.roles.find((r) => r.role === focusRole);
    const keys = entry?.key ?? [];
    const split = Math.ceil(keys.length * 0.6);
    return {
      primaryKeyAttrs: new Set(keys.slice(0, split)),
      preferableAttrs: new Set(keys.slice(split)),
    };
  }, [catalogue, focusRole]);

  // Ability & star ratings
  const effAbility = p.ability_range
    ? (p.ability_range[0] + p.ability_range[1]) / 2
    : pl.ability;
  const caStars = toHalfStars(effAbility);
  const potStars = estimatePotentialStars(p, effAbility);

  // Season totals
  const seasonTotals = useMemo(() => {
    return p.season.reduce(
      (t, l) => ({
        apps: t.apps + l.apps,
        starts: t.starts + l.starts,
        minutes: t.minutes + l.minutes,
        goals: t.goals + l.goals,
        assists: t.assists + l.assists,
        cleanSheets: t.cleanSheets + l.clean_sheets,
        best: t.best + l.best,
        yellow: t.yellow + l.yellow,
        red: t.red + l.red,
        ratingSum: t.ratingSum + (l.average_rating ?? 0) * l.apps,
        ratingApps: t.ratingApps + (l.average_rating != null ? l.apps : 0),
      }),
      {
        apps: 0,
        starts: 0,
        minutes: 0,
        goals: 0,
        assists: 0,
        cleanSheets: 0,
        best: 0,
        yellow: 0,
        red: 0,
        ratingSum: 0,
        ratingApps: 0,
      },
    );
  }, [p.season]);

  const seasonAvgRat =
    seasonTotals.ratingApps > 0
      ? seasonTotals.ratingSum / seasonTotals.ratingApps
      : null;

  // Career spells grouped by consecutive club stints (newest first).
  // `p.history` arrives newest-first from the backend, so sort ascending first
  // to keep `fromYear <= toYear` before reversing into newest-first display order.
  const { careerSpells, careerTotals, uniqueClubCount } = useMemo(() => {
    const chronological = [...p.history].sort((a, b) => a.year - b.year);
    const spells: CareerSpell[] = [];
    const clubIds = new Set<Id>();
    for (const h of chronological) {
      clubIds.add(h.club_id);
      const last = spells[spells.length - 1];
      if (last && last.club_id === h.club_id) {
        last.toYear = h.year;
        last.apps += h.apps;
        last.goals += h.goals;
        last.assists += h.assists;
        if (h.average_rating != null) {
          last.ratingSum += h.average_rating * h.apps;
          last.ratingApps += h.apps;
        }
      } else {
        spells.push({
          fromYear: h.year,
          toYear: h.year,
          club_id: h.club_id,
          club: h.club,
          apps: h.apps,
          goals: h.goals,
          assists: h.assists,
          ratingSum: h.average_rating != null ? h.average_rating * h.apps : 0,
          ratingApps: h.average_rating != null ? h.apps : 0,
        });
      }
    }
    const totals = spells.reduce(
      (t, s) => ({
        apps: t.apps + s.apps,
        goals: t.goals + s.goals,
        ratingSum: t.ratingSum + s.ratingSum,
        ratingApps: t.ratingApps + s.ratingApps,
      }),
      { apps: 0, goals: 0, ratingSum: 0, ratingApps: 0 },
    );
    return {
      careerSpells: spells.reverse(),
      careerTotals: totals,
      uniqueClubCount: clubIds.size,
    };
  }, [p.history]);

  // Recent 5-match form sparkline data
  const formPoints = useMemo(() => {
    if (!analysis?.match_log) return [];
    return analysis.match_log
      .filter((m) => m.played && m.rating != null)
      .slice()
      .sort((x, y) => x.date.localeCompare(y.date))
      .slice(-5);
  }, [analysis]);

  const formAvg = useMemo(() => {
    if (formPoints.length === 0) return seasonAvgRat;
    const sum = formPoints.reduce((s, m) => s + (m.rating ?? 0), 0);
    return sum / formPoints.length;
  }, [formPoints, seasonAvgRat]);

  const formGoals = formPoints.reduce((s, m) => s + (m.goals ?? 0), 0);
  const formConceded = formPoints.reduce((s, m) => {
    const oppGoals = m.player_team === 0 ? m.away_goals : m.home_goals;
    return s + oppGoals;
  }, 0);

  // Fitness & Dynamics derived readouts
  const condPct = Math.round(p.condition * 100);
  const fitHeadline =
    p.injury_days > 0
      ? `Injured (${p.injury_days}d)`
      : condPct >= 85
        ? "Match fit"
        : condPct >= 68
          ? "Tiring"
          : "Fatigued";
  const fitTone =
    p.injury_days > 0 ? "bad" : condPct >= 85 ? "good" : condPct >= 68 ? "warn" : "bad";
  const sharpnessLabel =
    p.injury_days > 0
      ? "Out"
      : seasonTotals.apps >= 5 && condPct >= 75
        ? "Sharp"
        : seasonTotals.apps >= 1
          ? "Match fit"
          : "Building";
  const injuryRisk =
    p.injury_days > 0
      ? "Injured"
      : condPct < 60
        ? "High"
        : condPct < 82
          ? "Normal"
          : "Low";

  const goodStates = pds?.states.filter((s) => !s.passive && s.good).length ?? 0;
  const badStates = pds?.states.filter((s) => !s.passive && !s.good).length ?? 0;
  const dynHeadline =
    goodStates >= 2 && badStates === 0
      ? "Perfect"
      : goodStates >= 1 && badStates === 0
        ? "Very Good"
        : goodStates > badStates
          ? "Good"
          : goodStates === 0 && badStates === 0
            ? "Settled"
            : goodStates === badStates
              ? "Mixed"
              : "Concerned";
  const dynTone = badStates > goodStates ? "bad" : goodStates > 0 ? "good" : "good";

  // Plans derived from real background facts & listing flags
  const planFacts = (d.background ?? []).filter((f) => f.group === "Plans");
  const shortTermPlan = p.listed
    ? "Transfer listed by club"
    : p.loan_listed
      ? "Available for loan move"
      : pl.loan
        ? `On loan until ${niceDate(pl.loan.until, false)}`
        : planFacts[0]
          ? `${planFacts[0].label}: ${planFacts[0].value}`
          : "No short term plans";
  const longTermPlan = planFacts[1]
    ? `${planFacts[1].label}: ${planFacts[1].value}`
    : planFacts.find((f) => f.label === "After playing")?.value
      ? `After playing: ${planFacts.find((f) => f.label === "After playing")!.value}`
      : "No long term plans";

  const clubInitials = d.club
    ? d.club[1]
        .split(/\s+/)
        .map((w) => w[0])
        .join("")
        .slice(0, 3)
        .toUpperCase()
    : "FA";

  const renderAttrRow = (n: string) => {
    const isKey = primaryKeyAttrs.has(n);
    const isPref = !isKey && preferableAttrs.has(n);
    const rowCls = `v3p-attr-row ${isKey ? "is-key" : isPref ? "is-pref" : ""}`;
    const tipBase = TIPS[n] ?? attrDisplayName(n);
    const roleHint = isKey
      ? " · Key attribute for highlighted role"
      : isPref
        ? " · Preferable attribute for highlighted role"
        : "";

    if (fog?.[n]) {
      return (
        <div key={n} className={rowCls} data-tip={`${tipBase}${roleHint}`}>
          <span className="v3p-attr-name">{attrDisplayName(n)}</span>
          <span
            className={`v3p-attr-val range ${v3Tier(a[n])}`}
            data-tip={`Estimated between ${formatAttr(fog[n][0], attrScale)} and ${formatAttr(fog[n][1], attrScale)}`}
          >
            {formatAttr(fog[n][0], attrScale)}–{formatAttr(fog[n][1], attrScale)}
          </span>
        </div>
      );
    }

    const pdsNumbers = loadPrefs().pdsNumbers;
    const showPdsAttr = Boolean(pds && (pds.is_matchday || pdsNumbers));
    const e = showPdsAttr ? pds?.effective?.[n] : undefined;
    const pdsDelta = e !== undefined ? e - a[n] : 0;
    const trainDelta = p.training_deltas?.[n] ?? 0;
    const boosted = pdsDelta !== 0;
    const combinedScore = pdsDelta + trainDelta * 3;
    const arrow =
      combinedScore >= 6
        ? { sym: "▲", cls: "strong-up" }
        : combinedScore > 0
          ? { sym: "↗", cls: "up" }
          : combinedScore <= -6
            ? { sym: "▼", cls: "strong-down" }
            : combinedScore < 0
              ? { sym: "↘", cls: "down" }
              : null;

    const effVal = boosted && pdsNumbers ? e! : a[n];
    const shownVal = formatAttr(effVal, attrScale);
    const baseVal = formatAttr(a[n], attrScale);
    const tipParts: string[] = [];
    if (trainDelta !== 0) {
      tipParts.push(
        `Training: ${
          trainDelta >= 2
            ? "rising strongly"
            : trainDelta > 0
              ? "rising"
              : trainDelta <= -2
                ? "declining sharply"
                : "dipping"
        }`,
      );
    }
    if (boosted) {
      if (pdsNumbers) {
        const sign = pdsDelta > 0 ? "+" : "";
        tipParts.push(`Active state: ${shownVal} (base ${baseVal}, ${sign}${pdsDelta})`);
      } else {
        tipParts.push(`Matchday ${pdsDelta > 0 ? "lift" : "dip"}`);
      }
    }

    return (
      <div key={n} className={rowCls} data-tip={`${tipBase}${roleHint}`}>
        <span className="v3p-attr-name">{attrDisplayName(n)}</span>
        <span
          className={`v3p-attr-val ${v3Tier(effVal)} ${boostClass(a[n], e)}`}
          data-tip={tipParts.length > 0 ? tipParts.join(" · ") : undefined}
        >
          {arrow && (
            <span className={`v3p-trend ${arrow.cls}`} aria-hidden="true">
              {arrow.sym}
            </span>
          )}
          {shownVal}
        </span>
      </div>
    );
  };

  return (
    <div className="v3p-overview">
      {/* =================================================================
          1. THREE-ZONE IDENTITY BAR (omitted in Theme V4 where V4PlayerBroadcastHeader leads)
         ================================================================= */}
      {!hideIdentityBar && (
      <section className="v3p-identity">
        {/* Zone 1: Portrait, Nation, Age, Caps */}
        <div className="v3p-id-zone">
          <div className="v3p-portrait-wrap">
            <PortraitFrame
              target={{ kind: "player", id: playerId }}
              width={66}
              label={`${pl.person.first_name} ${pl.person.last_name}`}
              fallback={
                <Face
                  look={pl.appearance}
                  shirt={d.kit?.[0]}
                  collar={d.kit?.[1]}
                  size={66}
                  portrait={portrait}
                  title={`${pl.person.first_name} ${pl.person.last_name}`}
                />
              }
            />
          </div>
          <div className="v3p-id-meta">
            <div className="v3p-nation-row">
              <NationLink code={pl.person.nationality} name={pl.person.nationality} />
            </div>
            <div className="v3p-age-line">
              <strong>{d.age} years old</strong>{" "}
              <span>({niceDate(pl.person.birth_date, false)})</span>
            </div>
            <div className="v3p-caps-line">
              {pl.caps ?? 0} {pl.caps === 1 ? "cap" : "caps"}
              {(p.youth_caps ?? 0) > 0 ? ` · ${p.youth_caps} youth caps` : ""}
              {(p.awards_won ?? 0) > 0
                ? ` · 🏆 ${p.awards_won}`
                : ""}
            </div>
          </div>
        </div>

        {/* Zone 2: Club, Transfer Value Pill, Wage & Expiry */}
        <div className="v3p-id-zone">
          <div
            className="v3p-club-crest"
            style={{
              background: d.kit?.[0] ?? "#2c3142",
              color: d.kit?.[1] ?? "#ffffff",
            }}
            aria-hidden="true"
          >
            {clubInitials}
          </div>
          <div className="v3p-id-meta">
            <div className="v3p-club-line">
              {d.club ? (
                <>
                  Contracted to <ClubLink id={d.club[0]} name={d.club[1]} />
                </>
              ) : (
                <strong>Free agent</strong>
              )}
            </div>
            <div className="v3p-val-pill" data-tip="Estimated market transfer value">
              {money(pl.value)}
            </div>
            <div className="v3p-wage-line">
              {pl.contract
                ? `${money(pl.contract.wage_weekly)} p/w until ${niceDate(pl.contract.expires, false)}`
                : "Uncontracted"}
            </div>
            <div
              className={`v3p-status-sub ${p.injury_days > 0 || p.suspended > 0 ? "warn" : ""}`}
            >
              {p.injury_days > 0
                ? `Injured (${p.injury_days} days)`
                : p.suspended > 0
                  ? `Suspended (${p.suspended} ${p.suspended === 1 ? "match" : "matches"})`
                  : pl.loan
                    ? `On loan until ${niceDate(pl.loan.until, false)}`
                    : d.club
                      ? "First-Team Squad"
                      : "Available on free transfer"}
            </div>
          </div>
        </div>

        {/* Zone 3: Coach / Scout Summary & Star Ratings */}
        <div
          className="v3p-id-zone"
          data-tip={
            p.ability_range
              ? `Scout estimate: Ability ${p.ability_range[0]}–${p.ability_range[1]}${p.potential_range ? ` · Potential ${p.potential_range[0]}–${p.potential_range[1]}` : ""}`
              : `Current Ability: ${pl.ability}/100 · ${p.potential_hint}`
          }
        >
          <div className="v3p-badge-icon amber" aria-hidden="true">
            ★
          </div>
          <div className="v3p-id-meta" style={{ flex: 1 }}>
            <div className="v3p-summary-title">
              {p.own ? "Coach Summary" : "Scout Summary"}
            </div>
            <div className="v3p-summary-row">
              <StarBar solid={caStars} />
              <span className="v3p-summary-text">{p.potential_hint}</span>
            </div>
            <div className="v3p-pot-label">Potential Ability</div>
            <div className="v3p-summary-row">
              <StarBar solid={potStars.solid} ceiling={potStars.ceiling} />
              <span className="v3p-caps-line">
                {p.ability_range
                  ? `Est. ${p.ability_range[0]}–${p.ability_range[1]}`
                  : `CA ${pl.ability}`}
              </span>
            </div>
          </div>
        </div>
      </section>
      )}

      {/* =================================================================
          2. FIVE-COLUMN MAIN GRID (POSITIONS | 3x ATTRIBUTES | BIO RAIL)
         ================================================================= */}
      <section className="v3p-main">
        {/* Col 1: Positions Mini-Pitch & Role and Duty */}
        <div className="v3p-col-pos">
          <div className="v3p-pos-head">
            <span className="v3p-sec-kicker static">POSITIONS ›</span>
          </div>

          <div className="v3p-pitch" aria-label="Positional familiarity pitch">
            <svg
              className="v3p-pitch-svg"
              viewBox="0 0 200 118"
              preserveAspectRatio="none"
              aria-hidden="true"
            >
              {/* Pitch outline & markings */}
              <rect
                x="6"
                y="6"
                width="188"
                height="106"
                fill="none"
                stroke="rgba(255,255,255,0.22)"
                strokeWidth="1.2"
              />
              <line
                x1="100"
                y1="6"
                x2="100"
                y2="112"
                stroke="rgba(255,255,255,0.2)"
                strokeWidth="1.1"
              />
              <circle
                cx="100"
                cy="59"
                r="16"
                fill="none"
                stroke="rgba(255,255,255,0.2)"
                strokeWidth="1.1"
              />
              <circle cx="100" cy="59" r="1.6" fill="rgba(255,255,255,0.3)" />
              {/* Left penalty & 6-yard box */}
              <rect
                x="6"
                y="26"
                width="28"
                height="66"
                fill="none"
                stroke="rgba(255,255,255,0.2)"
                strokeWidth="1.1"
              />
              <rect
                x="6"
                y="43"
                width="10"
                height="32"
                fill="none"
                stroke="rgba(255,255,255,0.2)"
                strokeWidth="1.1"
              />
              {/* Right penalty & 6-yard box */}
              <rect
                x="166"
                y="26"
                width="28"
                height="66"
                fill="none"
                stroke="rgba(255,255,255,0.2)"
                strokeWidth="1.1"
              />
              <rect
                x="184"
                y="43"
                width="10"
                height="32"
                fill="none"
                stroke="rgba(255,255,255,0.2)"
                strokeWidth="1.1"
              />
            </svg>

            {p.positions.map(([pos, rating]) => {
              const [x, y] = POS_HORIZ[pos];
              const fam = pos === pl.position ? 100 : pl.familiarity?.[pos];
              const isNatural = pos === pl.position;
              const isAccomplished = !isNatural && (pl.other_positions.includes(pos) || (fam ?? 0) >= 75);
              const isCompetent = !isNatural && !isAccomplished && ((fam ?? 0) >= 40 || rating >= 55);
              if (!isNatural && !isAccomplished && !isCompetent) return null;
              const cls = isNatural
                ? "natural"
                : isAccomplished
                  ? "accomplished"
                  : "competent";
              const levelWord = isNatural
                ? "Natural"
                : isAccomplished
                  ? "Accomplished"
                  : "Competent";
              return (
                <span
                  key={pos}
                  className={`v3p-pitch-dot ${cls}`}
                  style={{ left: `${x}%`, top: `${y}%` }}
                  data-tip={`${POS_FULL[pos]} (${pos}) · ${levelWord} · Suitability ${rating}`}
                />
              );
            })}
          </div>

          <div className="v3p-pitch-caption">
            {POS_FULL[pl.position]}
            {pl.other_positions.length > 0 && (
              <small>Also: {pl.other_positions.join(", ")}</small>
            )}
          </div>

          <div className="v3p-roles-block">
            <h4 className="v3p-subhead">ROLE AND DUTY</h4>
            {p.roles.slice(0, 5).map((r) => {
              const active = focusRole === r.role;
              const roleDesc = catalogue?.roles.find((x) => x.role === r.role)?.description;
              return (
                <button
                  key={r.role}
                  type="button"
                  className={`v3p-role-btn ${active ? "active" : ""}`}
                  onClick={() => setFocusRole(active ? "" : r.role)}
                  data-tip={
                    roleDesc
                      ? `${r.name} (Suitability ${r.rating}) — ${roleDesc}`
                      : `${r.name} · Suitability ${r.rating}`
                  }
                >
                  <StarBar solid={toHalfStars(r.rating)} small />
                  <span className="v3p-role-info" aria-hidden="true">
                    i
                  </span>
                  <span className="v3p-role-name">{r.name}</span>
                  <span className="v3p-role-chev" aria-hidden="true">
                    ⌄
                  </span>
                </button>
              );
            })}
            {focusRole && (
              <div className="v3p-hl-legend">
                <span className="v3p-hl-swatch">
                  <i className="key" /> Key
                </span>
                <span className="v3p-hl-swatch">
                  <i className="pref" /> Preferable
                </span>
              </div>
            )}
          </div>
        </div>

        {/* Cols 2–4: 3 Attribute Columns */}
        <div className="v3p-attrs-wrap">
          {fog && (
            <div
              className="v3p-fog-bar"
              data-tip="Scout the player to narrow attribute ranges. Exact numbers unlock at 75% knowledge."
            >
              <span className="knowledge">
                <span style={{ width: `${p.knowledge}%` }} />
              </span>
              <span>
                Known <strong>{p.knowledge}%</strong> — scouted ranges shown
              </span>
            </div>
          )}

          <div className="v3p-attr-grid">
            {/* Column 2: Goalkeeping (GK) or Technical (Outfield) */}
            <div className="v3p-attr-col">
              <h4>{gk ? "GOALKEEPING" : "TECHNICAL"}</h4>
              {(gk ? GK_PRIMARY_ATTRS : COLUMNS[0][1]).map(renderAttrRow)}
            </div>

            {/* Column 3: Mental */}
            <div className="v3p-attr-col">
              <h4>MENTAL</h4>
              {COLUMNS[1][1].map(renderAttrRow)}
            </div>

            {/* Column 4: Physical + (GK Technical) + Height & Weight + Outfield S/W */}
            <div className="v3p-attr-col">
              <h4>PHYSICAL</h4>
              {COLUMNS[2][1].map(renderAttrRow)}

              {gk && (
                <>
                  <h4 className="sub">TECHNICAL</h4>
                  {GK_TECH_ATTRS.map(renderAttrRow)}
                </>
              )}

              <div className="v3p-phys-facts">
                <div className="v3p-phys-fact">
                  <span>Height</span>
                  <strong>{pl.appearance.height_cm} cm</strong>
                </div>
                <div className="v3p-phys-fact">
                  <span>Weight</span>
                  <strong>{pl.appearance.weight_kg} kg</strong>
                </div>
              </div>

              {!gk && (p.strengths.length > 0 || p.weaknesses.length > 0) && (
                <div className="v3p-sw-mini">
                  {p.strengths.length > 0 && (
                    <div className="v3p-sw-group">
                      <span className="v3p-sw-lbl">Strengths</span>
                      <div className="v3p-sw-tags">
                        {p.strengths.slice(0, 3).map((s) => (
                          <span key={s} className="v3p-sw-pill good">
                            {label(s)}
                          </span>
                        ))}
                      </div>
                    </div>
                  )}
                  {p.weaknesses.length > 0 && (
                    <div className="v3p-sw-group">
                      <span className="v3p-sw-lbl">Weaknesses</span>
                      <div className="v3p-sw-tags">
                        {p.weaknesses.slice(0, 3).map((w) => (
                          <span key={w} className="v3p-sw-pill bad">
                            {label(w)}
                          </span>
                        ))}
                      </div>
                    </div>
                  )}
                </div>
              )}
            </div>
          </div>
        </div>

        {/* Col 5: Bio & Traits Right Rail */}
        <aside className="v3p-rail">
          <div
            className="v3p-rail-item"
            data-tip={
              pl.reputation
                ? `Home ${pl.reputation.home} · Current ${pl.reputation.current} · Worldwide ${pl.reputation.world}`
                : undefined
            }
          >
            <span className="v3p-rail-lbl">REPUTATION</span>
            <span className="v3p-rail-val">{reputationTier(pl.reputation)}</span>
          </div>

          <div
            className="v3p-rail-item"
            data-tip={
              pl.left_foot
                ? `Left foot ${pl.left_foot}/100 · Right foot ${pl.right_foot}/100`
                : undefined
            }
          >
            <span className="v3p-rail-lbl">PREFERRED FOOT</span>
            <span className="v3p-rail-val">{label(pl.foot)}</span>
          </div>

          <div className="v3p-rail-item">
            <span className="v3p-rail-lbl">PERSONALITY</span>
            <span className="v3p-rail-val">
              {p.personality.length > 0 ? p.personality[0] : "Balanced"}
            </span>
            {p.personality.length > 1 && (
              <span className="v3p-caps-line">{p.personality.slice(1, 3).join(" · ")}</span>
            )}
          </div>

          <div className="v3p-rail-item">
            <span className="v3p-rail-lbl">MEDIA DESCRIPTION</span>
            <span className="v3p-rail-val">{mediaDescription(p)}</span>
          </div>

          {pl.languages && pl.languages.length > 0 && (
            <div
              className="v3p-rail-item"
              data-tip={pl.languages
                .map((l) => `${l.name}: ${l.level === 100 ? "native" : `${l.level}%`}`)
                .join("\n")}
            >
              <span className="v3p-rail-lbl">LANGUAGES</span>
              <span className="v3p-rail-val">
                {pl.languages.map((l) => l.name).join(", ")}
              </span>
            </div>
          )}

          <div className="v3p-rail-item">
            <span className="v3p-rail-lbl">PLAYER TRAITS ›</span>
            {p.traits.length > 0 ? (
              <ul className="v3p-rail-list">
                {p.traits.map(([k, txt]) => (
                  <li key={k}>{txt}</li>
                ))}
              </ul>
            ) : (
              <span className="v3p-caps-line">None recorded</span>
            )}
          </div>
        </aside>
      </section>

      {/* =================================================================
          3. FOUR-CARD STATUS ROW (FITNESS | DYNAMICS | PLANS | SUSPENSIONS)
         ================================================================= */}
      <section className="v3p-status-row">
        {/* Card 1: Fitness */}
        <div className="v3p-stat-card">
          <div className="v3p-card-top">
            <span className="v3p-badge-icon amber" aria-hidden="true">
              ♥
            </span>
            <div className="v3p-card-titles">
              <span className="v3p-sec-kicker static">FITNESS ›</span>
              <span className={`v3p-card-headline ${fitTone}`}>{fitHeadline}</span>
            </div>
          </div>
          <div className="v3p-fit-grid">
            <div className="v3p-fit-metric" data-tip="Overall match condition">
              <small>CONDITION</small>
              <span className="v3p-fit-val">
                <span
                  style={{
                    color:
                      condPct >= 82 ? "#22c55e" : condPct >= 65 ? "#facc15" : "#f87171",
                  }}
                >
                  ♥
                </span>
                {condPct}%
              </span>
            </div>
            <div className="v3p-fit-metric" data-tip="Match sharpness from recent minutes">
              <small>SHARPNESS</small>
              <span className="v3p-fit-val">
                <span style={{ color: p.injury_days > 0 ? "#f87171" : "#22c55e" }}>●</span>
                {sharpnessLabel}
              </span>
            </div>
            <div className="v3p-fit-metric" data-tip="Current injury risk">
              <small>INJURY RISK</small>
              <span className="v3p-fit-val">{injuryRisk}</span>
            </div>
          </div>
        </div>

        {/* Card 2: Dynamics (PDS live states) */}
        <div className="v3p-stat-card">
          <div className="v3p-card-top">
            <span className="v3p-badge-icon mint" aria-hidden="true">
              PR
            </span>
            <div className="v3p-card-titles">
              <button
                type="button"
                className="v3p-sec-kicker"
                onClick={() => onSelectTab("states")}
              >
                DYNAMICS ›
              </button>
              <span className={`v3p-card-headline ${dynTone}`}>{dynHeadline}</span>
            </div>
          </div>
          <div className="v3p-dyn-body">
            <span className="v3p-dyn-sub">
              {pds?.states.find((s) => !s.passive)
                ? (() => {
                    const st = pds.states.find((s) => !s.passive)!;
                    return `${st.name} — ${st.cause}`;
                  })()
                : pds?.clues?.[0]
                  ? `${pds.clues[0].role}: "${pds.clues[0].text}"`
                  : pds?.sensitivity
                    ? `Temperament: ${pds.sensitivity}`
                    : "No active morale modifiers"}
            </span>
            <span className="v3p-dyn-counts">
              <span className="pos">
                {goodStates} {goodStates === 1 ? "Positive" : "Positives"}
              </span>{" "}
              /{" "}
              <span className="neg">
                {badStates} {badStates === 1 ? "Negative" : "Negatives"}
              </span>
            </span>
          </div>
        </div>

        {/* Card 3: Plans */}
        <div className="v3p-stat-card">
          <div className="v3p-card-top">
            <span className="v3p-badge-icon amber" aria-hidden="true">
              ›
            </span>
            <div className="v3p-card-titles">
              <button
                type="button"
                className="v3p-sec-kicker"
                onClick={() => onSelectTab("background")}
              >
                PLANS ›
              </button>
              <span className="v3p-card-headline">{shortTermPlan}</span>
            </div>
          </div>
          <div className="v3p-plans-body">
            <span className="muted-line">{longTermPlan}</span>
          </div>
        </div>

        {/* Card 4: Suspensions */}
        <div className="v3p-stat-card">
          <div className="v3p-card-top">
            <span className="v3p-badge-icon amber" aria-hidden="true">
              ▯
            </span>
            <div className="v3p-card-titles">
              <span className="v3p-sec-kicker static">SUSPENSIONS</span>
              {p.suspended > 0 && (
                <span className="v3p-susp-alert">
                  Banned ({p.suspended} {p.suspended === 1 ? "match" : "matches"})
                </span>
              )}
            </div>
          </div>
          <div className="v3p-susp-list">
            {p.season.length === 0 ? (
              <span className="v3p-caps-line">Clean disciplinary record</span>
            ) : (
              p.season.slice(0, 4).map((l) => {
                const yelCount = Math.min(5, l.yellow);
                return (
                  <div
                    key={l.competition_id}
                    className="v3p-susp-row"
                    data-tip={`${l.competition}: ${l.yellow} yellow, ${l.red} red`}
                  >
                    <span className="v3p-card-bars" aria-hidden="true">
                      {[0, 1, 2, 3, 4].map((idx) => (
                        <span
                          key={idx}
                          className={`v3p-card-seg ${
                            idx === 4 && l.red > 0
                              ? "red"
                              : idx < yelCount
                                ? "yel"
                                : ""
                          }`}
                        />
                      ))}
                    </span>
                    <span className="v3p-susp-comp">{l.competition}</span>
                  </div>
                );
              })
            )}
          </div>
        </div>
      </section>

      {/* =================================================================
          4. THREE-CARD BOTTOM TELEMETRY ROW (FORM | SEASON | CAREER)
         ================================================================= */}
      <section className="v3p-bottom-row">
        {/* Card 1: Form Sparkline */}
        <div className="v3p-bot-card">
          <div className="v3p-bot-head">
            <span className="v3p-badge-icon amber" aria-hidden="true">
              ∿
            </span>
            <button
              type="button"
              className="v3p-sec-kicker"
              onClick={() => onSelectTab("matchlog")}
            >
              FORM ›
            </button>
          </div>

          <svg
            className="v3p-form-chart"
            viewBox="0 0 220 76"
            preserveAspectRatio="none"
            aria-label="Recent 5-match rating trend"
          >
            {/* Horizontal grid lines */}
            <line x1="12" y1="14" x2="208" y2="14" stroke="rgba(255,255,255,0.06)" strokeWidth="1" />
            <line x1="12" y1="38" x2="208" y2="38" stroke="rgba(255,255,255,0.09)" strokeWidth="1" />
            <line x1="12" y1="62" x2="208" y2="62" stroke="rgba(255,255,255,0.06)" strokeWidth="1" />
            {/* 5 vertical match tick lines */}
            {[20, 65, 110, 155, 200].map((vx) => (
              <line
                key={vx}
                x1={vx}
                y1="10"
                x2={vx}
                y2="66"
                stroke="rgba(255,255,255,0.045)"
                strokeWidth="1"
              />
            ))}

            {formPoints.length > 0 ? (
              (() => {
                const n = formPoints.length;
                const coords = formPoints.map((m, idx) => {
                  const x = n === 1 ? 110 : 20 + (idx * 180) / (n - 1);
                  const clamped = Math.max(5.2, Math.min(8.8, m.rating ?? 6.5));
                  const y = 64 - ((clamped - 5.2) / 3.6) * 52;
                  return { x, y, m };
                });
                const poly = coords.map((c) => `${c.x.toFixed(1)},${c.y.toFixed(1)}`).join(" ");
                return (
                  <>
                    <polyline
                      fill="none"
                      stroke="rgba(255,255,255,0.88)"
                      strokeWidth="1.75"
                      strokeLinejoin="round"
                      strokeLinecap="round"
                      points={poly}
                    />
                    {coords.map(({ x, y, m }) => {
                      const r = m.rating ?? 6.5;
                      const dotColor =
                        r >= 7.0 ? "#4ade80" : r >= 6.4 ? "#facc15" : "#f87171";
                      const opp =
                        m.player_team === 0 ? m.away_name : m.home_name;
                      return (
                        <g key={m.fixture_id}>
                          <circle
                            cx={x}
                            cy={y}
                            r="4"
                            fill={dotColor}
                            stroke="#191a23"
                            strokeWidth="1.4"
                          >
                            <title>{`${m.date_short} vs ${opp} (${m.result_text}) — Rating ${r.toFixed(2)}`}</title>
                          </circle>
                        </g>
                      );
                    })}
                  </>
                );
              })()
            ) : (
              <text
                x="110"
                y="42"
                textAnchor="middle"
                fill="#788096"
                fontSize="10"
                fontWeight="600"
              >
                {analysis ? "No recent rated matches" : "Loading form…"}
              </text>
            )}
          </svg>

          <div className="v3p-form-foot">
            <span>
              <strong style={{ color: "#f5b82e" }}>★</strong> Av Rat:{" "}
              <strong style={{ color: "#ffffff" }}>
                {formAvg != null ? formAvg.toFixed(2) : "–"}
              </strong>
            </span>
            <span>
              {gk ? (
                <>
                  ⚽{" "}
                  {formPoints.length > 0
                    ? `${formConceded} conceded`
                    : `${seasonTotals.cleanSheets} CS`}
                </>
              ) : (
                <>
                  ⚽{" "}
                  {formPoints.length > 0
                    ? `${formGoals} ${formGoals === 1 ? "goal" : "goals"}`
                    : `${seasonTotals.goals} ${seasonTotals.goals === 1 ? "goal" : "goals"}`}
                </>
              )}
            </span>
          </div>
        </div>

        {/* Card 2: Season Stats Table */}
        <div className="v3p-bot-card">
          <div className="v3p-bot-head">
            <span className="v3p-badge-icon amber" aria-hidden="true">
              ⚽
            </span>
            <button
              type="button"
              className="v3p-sec-kicker"
              onClick={() => onSelectTab("stats")}
            >
              SEASON STATS ›
            </button>
          </div>

          <div className="v3p-table-wrap">
            <table className="v3p-table">
              <thead>
                <tr>
                  <th className="left">Competition</th>
                  <th data-tip="Starts (Sub appearances)">APPS</th>
                  <th>MINS</th>
                  <th>{gk ? "CS" : "GLS"}</th>
                  <th>AST</th>
                  <th data-tip="Player of the Match">POM</th>
                  <th>YEL</th>
                  <th>RED</th>
                  <th>AV RAT</th>
                </tr>
              </thead>
              <tbody>
                {p.season.length === 0 ? (
                  <tr>
                    <td colSpan={9} className="left" style={{ color: "#7d859c", paddingTop: 10 }}>
                      No appearances recorded yet this season.
                    </td>
                  </tr>
                ) : (
                  <>
                    {p.season.map((l) => {
                      const subs = Math.max(0, l.apps - l.starts);
                      return (
                        <tr key={l.competition_id}>
                          <td className="left comp-cell">
                            <CompetitionLink id={l.competition_id} name={l.competition} />
                          </td>
                          <td data-tip={`${l.apps} appearances (${l.starts} starts, ${subs} sub)`}>
                            {l.starts} ({subs})
                          </td>
                          <td>{l.minutes}</td>
                          <td>{gk ? l.clean_sheets : l.goals}</td>
                          <td>{l.assists}</td>
                          <td>{l.best}</td>
                          <td>{l.yellow}</td>
                          <td>{l.red}</td>
                          <td>
                            <span
                              className={`v3p-rat-pill ${ratingPillTone(l.average_rating)}`}
                            >
                              {l.average_rating != null
                                ? l.average_rating.toFixed(2)
                                : "–"}
                            </span>
                          </td>
                        </tr>
                      );
                    })}
                    <tr className="v3p-total-row">
                      <td className="left">Total</td>
                      <td>
                        {seasonTotals.starts} (
                        {Math.max(0, seasonTotals.apps - seasonTotals.starts)})
                      </td>
                      <td>{seasonTotals.minutes}</td>
                      <td>{gk ? seasonTotals.cleanSheets : seasonTotals.goals}</td>
                      <td>{seasonTotals.assists}</td>
                      <td>{seasonTotals.best}</td>
                      <td>{seasonTotals.yellow}</td>
                      <td>{seasonTotals.red}</td>
                      <td>
                        <span
                          className={`v3p-rat-pill ${ratingPillTone(seasonAvgRat)}`}
                        >
                          {seasonAvgRat != null ? seasonAvgRat.toFixed(2) : "–"}
                        </span>
                      </td>
                    </tr>
                  </>
                )}
              </tbody>
            </table>
          </div>
        </div>

        {/* Card 3: Career Stats */}
        <div className="v3p-bot-card">
          <div className="v3p-bot-head">
            <span className="v3p-badge-icon mint" aria-hidden="true">
              PR
            </span>
            <button
              type="button"
              className="v3p-sec-kicker"
              onClick={() => onSelectTab("history")}
            >
              CAREER STATS ›
            </button>
          </div>

          <div className="v3p-table-wrap">
            <table className="v3p-table">
              <thead>
                <tr>
                  <th className="left">YEAR</th>
                  <th className="left">TEAM</th>
                  <th>APPS</th>
                  <th>{gk ? "RAT" : "GLS"}</th>
                </tr>
              </thead>
              <tbody>
                {careerSpells.length === 0 ? (
                  <tr>
                    <td colSpan={4} className="left" style={{ color: "#7d859c", paddingTop: 10 }}>
                      Completed seasons appear here.
                    </td>
                  </tr>
                ) : (
                  <>
                    {careerSpells.slice(0, 5).map((s, idx) => {
                      const yrFrom = String(s.fromYear % 100).padStart(2, "0");
                      const yrTo = String((s.toYear + 1) % 100).padStart(2, "0");
                      const spellAvg =
                        s.ratingApps > 0
                          ? (s.ratingSum / s.ratingApps).toFixed(2)
                          : "–";
                      return (
                        <tr key={`${s.club_id}-${idx}`}>
                          <td className="left" style={{ color: "#8d95aa" }}>
                            {yrFrom}-{yrTo}
                          </td>
                          <td className="left comp-cell">
                            <span className="v3p-career-club">
                              <span className="v3p-career-dot" aria-hidden="true" />
                              <ClubLink id={s.club_id} name={s.club} />
                            </span>
                          </td>
                          <td>{s.apps}</td>
                          <td>{gk ? spellAvg : s.goals}</td>
                        </tr>
                      );
                    })}
                    <tr className="v3p-total-row">
                      <td className="left">Overall</td>
                      <td className="left">
                        {uniqueClubCount}{" "}
                        {uniqueClubCount === 1 ? "Club" : "Clubs"}
                      </td>
                      <td>{careerTotals.apps}</td>
                      <td>
                        {gk
                          ? careerTotals.ratingApps > 0
                            ? (
                                careerTotals.ratingSum / careerTotals.ratingApps
                              ).toFixed(2)
                            : "–"
                          : careerTotals.goals}
                      </td>
                    </tr>
                  </>
                )}
              </tbody>
            </table>
          </div>
        </div>
      </section>
    </div>
  );
}
