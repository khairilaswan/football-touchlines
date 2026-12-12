import type { CSSProperties, ReactNode } from "react";
import { clampPercent, normalizeTintHex, type PositionTone } from "./broadcastHeaderHelpers";
import "./broadcast-entity-header.css";

export type BroadcastEntityKind = "club" | "competition" | "player";

export interface BroadcastMeterRow {
  label: string;
  valueText: string;
  pct: number;
  tone?: "primary" | "secondary" | "warning" | "muted";
  /** Optional fog-of-war uncertainty span [minPct, maxPct]. */
  rangePct?: [number, number];
}

export interface BroadcastPairRow {
  role: string;
  value: ReactNode;
  tone?: "primary" | "secondary";
}

export interface BroadcastStatColumn {
  id: string;
  label: string;
  /** Optional dual or single broadcast progress meters. */
  meters?: BroadcastMeterRow[];
  /** Optional compact role-value stack (e.g. Manager & Captain). */
  pairs?: BroadcastPairRow[];
  /** Primary headline metric value (e.g. "Worldwide", "£43M", "1st", "30 Jun 2029"). */
  value?: ReactNode;
  /** Optional star rating rendered right under/alongside the headline. */
  stars?: {
    solid: number;
    ceiling?: number;
    label?: string;
  };
  /** Secondary star row (e.g. "Potential ★★★★★"). */
  subStars?: {
    prefix: string;
    solid: number;
    ceiling?: number;
  };
  /** Optional caption beneath the headline value. */
  subtext?: ReactNode;
  /** Optional accent highlight on the headline value. */
  valueAccent?: boolean;
}

export interface BroadcastEntityHeaderProps {
  kind: BroadcastEntityKind;
  /** Short label inside the signature -10deg skewed broadcast plate (e.g. "CLUB", "LEAGUE", "ST (C)"). */
  plateLabel: string;
  /** Optional tone override for the skewed plate (e.g. position group or continental tier). */
  plateTone?: "accent" | "cyan" | "gold" | "crimson" | PositionTone;
  /** Unboxed kicker text beside the plate (separated with ·). */
  kickerItems?: ReactNode[];
  /** Primary display title (Club name, Competition title, Player full name). */
  title: string;
  /** Optional inline broadcast status marker beside title (only for active states like INJ / LIVE). */
  titleAside?: ReactNode;
  /** Clean unboxed sub-metadata items under the title. */
  metaItems?: ReactNode[];
  /** Left visual anchor (Crest, Competition emblem, or Framed Player portrait). */
  emblem: ReactNode;
  /** Optional right-side foreground showcase (Kits, Trophy + Federation, Club Crest + Flag). */
  showcase?: ReactNode;
  /** Optional top-right interactive actions (Follow, Scout, Contact, Compare). */
  actions?: ReactNode;
  /** Optional right-fading background image URL (e.g. /v2/stadium.jpg). */
  backdropImage?: string;
  /** Optional custom right-fading background visual element (e.g. trophy glow or player portrait echo). */
  backdropOverlay?: ReactNode;
  /** Entity colour hex softly tinting the left studio floodlight wash. */
  tintHex?: string | null;
  /** Secondary entity hex used for subtle rim gradient. */
  secondaryHex?: string | null;
  /** 5-column lower-third broadcast telemetry dock. */
  stats: BroadcastStatColumn[];
  /** Compact container hint (for modal previews). */
  compact?: boolean;
  /** Flush edge-to-edge placement inside a V4 profile modal. */
  modalBleed?: boolean;
  /** Optional test identifier. */
  testId?: string;
}

/** Crisp 5-star vector bar supporting full, half, and uncertain ceiling stars. */
export function BroadcastStars({
  solid,
  ceiling,
  small = false,
  label,
}: {
  solid: number;
  ceiling?: number;
  small?: boolean;
  label?: string;
}) {
  const cap = ceiling ?? solid;
  const size = small ? 12 : 15;
  return (
    <span
      className={`beh-stars ${small ? "is-small" : ""}`}
      role="img"
      aria-label={label ?? `${solid} out of 5 stars`}
    >
      {[1, 2, 3, 4, 5].map((i) => {
        const isFull = solid >= i;
        const isHalf = !isFull && solid >= i - 0.5;
        const isCeiling = !isFull && !isHalf && cap >= i - 0.5;
        return (
          <svg
            key={i}
            width={size}
            height={size}
            viewBox="0 0 20 20"
            className={`beh-star ${isFull ? "is-full" : isHalf ? "is-half" : isCeiling ? "is-ceiling" : "is-empty"}`}
            aria-hidden="true"
          >
            {isHalf && (
              <defs>
                <linearGradient id={`beh-half-${i}-${size}`} x1="0" x2="1" y1="0" y2="0">
                  <stop offset="50%" stopColor="currentColor" />
                  <stop offset="50%" stopColor="rgba(255,255,255,0.16)" />
                </linearGradient>
              </defs>
            )}
            <path
              d="M10 1.6l2.58 5.23 5.77.84-4.18 4.07.99 5.74L10 14.77l-5.16 2.71.99-5.74L1.65 7.67l5.77-.84L10 1.6z"
              fill={
                isHalf
                  ? `url(#beh-half-${i}-${size})`
                  : isFull
                    ? "currentColor"
                    : isCeiling
                      ? "rgba(255, 255, 255, 0.34)"
                      : "rgba(255, 255, 255, 0.13)"
              }
            />
          </svg>
        );
      })}
    </span>
  );
}

/** Metallic SVG championship trophy for League / Cup / Continental Broadcast Headers. */
export function BroadcastTrophySvg({
  variant = "league",
  size = 96,
}: {
  variant?: "league" | "continental" | "cup";
  size?: number;
}) {
  const isGold = variant === "continental";
  const isBronze = variant === "cup";
  const stop1 = isGold ? "#fff4c2" : isBronze ? "#fde68a" : "#f8fafc";
  const stop2 = isGold ? "#eab308" : isBronze ? "#f59e0b" : "#94a3b8";
  const stop3 = isGold ? "#854d0e" : isBronze ? "#92400e" : "#334155";
  const ribbon = isGold ? "#00e5ff" : isBronze ? "#ef4444" : "#e11d48";
  const id = `beh-tr-${variant}-${size}`;

  return (
    <svg
      width={size}
      height={size}
      viewBox="0 0 120 120"
      className="beh-trophy-svg"
      aria-hidden="true"
    >
      <defs>
        <linearGradient id={`${id}-metal`} x1="0" y1="0" x2="1" y2="1">
          <stop offset="0%" stopColor={stop1} />
          <stop offset="48%" stopColor={stop2} />
          <stop offset="100%" stopColor={stop3} />
        </linearGradient>
        <linearGradient id={`${id}-shine`} x1="0" y1="0" x2="0" y2="1">
          <stop offset="0%" stopColor="rgba(255,255,255,0.65)" />
          <stop offset="100%" stopColor="rgba(255,255,255,0)" />
        </linearGradient>
      </defs>
      {/* Handles */}
      <path
        d="M34 28 C16 28 15 54 35 61 M86 28 C104 28 105 54 85 61"
        fill="none"
        stroke={`url(#${id}-metal)`}
        strokeWidth="6.5"
        strokeLinecap="round"
      />
      {/* Championship Ribbons */}
      <path d="M29 44 L20 76 L28 72 L34 50 Z" fill={ribbon} opacity="0.88" />
      <path d="M91 44 L100 76 L92 72 L86 50 Z" fill={ribbon} opacity="0.88" />
      {/* Cup Body */}
      <path
        d="M32 18 H88 V46 C88 67 74 79 60 82 C46 79 32 67 32 46 Z"
        fill={`url(#${id}-metal)`}
        stroke="rgba(255,255,255,0.35)"
        strokeWidth="1.2"
      />
      {/* Specular Reflection Band */}
      <path d="M40 22 H50 V52 C50 64 53 72 56 76 C47 72 40 62 40 48 Z" fill={`url(#${id}-shine)`} opacity="0.55" />
      {/* Rim */}
      <rect x="28" y="14" width="64" height="7" rx="3.5" fill={stop1} opacity="0.95" />
      {/* Stem & Plinth */}
      <path d="M53 81 H67 L64 96 H56 Z" fill={`url(#${id}-metal)`} />
      <rect x="40" y="95" width="40" height="7" rx="2.5" fill={`url(#${id}-metal)`} />
      <rect x="34" y="102" width="52" height="10" rx="3" fill="#0f172a" stroke="rgba(255,255,255,0.22)" strokeWidth="1" />
      <rect x="46" y="105" width="28" height="4" rx="1.5" fill={stop2} opacity="0.85" />
    </svg>
  );
}

/** Crisp geometric League Emblem for domestic competitions without a dedicated EuroBadge. */
export function LeagueEmblemSvg({
  code,
  primary = "#00e5ff",
  secondary = "#d4ff00",
  size = 76,
  title,
}: {
  code: string;
  primary?: string;
  secondary?: string;
  size?: number;
  title?: string;
}) {
  const id = `beh-lg-${code.replace(/[^a-z0-9]/gi, "")}-${size}`;
  return (
    <svg
      width={size}
      height={size}
      viewBox="0 0 100 100"
      className="beh-league-emblem"
      role={title ? "img" : undefined}
      aria-label={title}
    >
      <defs>
        <linearGradient id={`${id}-bg`} x1="0" y1="0" x2="1" y2="1">
          <stop offset="0%" stopColor={primary} />
          <stop offset="100%" stopColor="#090f20" />
        </linearGradient>
        <linearGradient id={`${id}-edge`} x1="0" y1="0" x2="1" y2="1">
          <stop offset="0%" stopColor={secondary} />
          <stop offset="100%" stopColor={primary} />
        </linearGradient>
      </defs>
      <path
        d="M50 5 L90 21 V54 C90 77 72 90 50 96 C28 90 10 77 10 54 V21 Z"
        fill={`url(#${id}-bg)`}
        stroke={`url(#${id}-edge)`}
        strokeWidth="3.5"
      />
      {/* Diagonal broadcast speed slash */}
      <path d="M22 72 L46 22 H59 L35 72 Z" fill={secondary} opacity="0.24" />
      <path d="M52 72 L76 22 H84 L60 72 Z" fill="#ffffff" opacity="0.14" />
      {/* Crown / Star */}
      <path
        d="M50 18 L53 25 L60 25 L54.5 29.5 L56.5 36.5 L50 32.2 L43.5 36.5 L45.5 29.5 L40 25 L47 25 Z"
        fill={secondary}
      />
      <text
        x="50"
        y="65"
        textAnchor="middle"
        fill="#ffffff"
        fontSize="24"
        fontWeight="800"
        fontFamily="'Barlow Condensed', sans-serif"
        letterSpacing="1.5"
      >
        {code.slice(0, 4).toUpperCase()}
      </text>
      <rect x="30" y="73" width="40" height="3" rx="1.5" fill={secondary} />
    </svg>
  );
}

/**
 * Reusable Theme V4 — Super Sunday Broadcast Entity Header.
 * Shared architecture for Club, Competition/League, and Player profile headers.
 */
export default function BroadcastEntityHeader({
  kind,
  plateLabel,
  plateTone = "accent",
  kickerItems = [],
  title,
  titleAside,
  metaItems = [],
  emblem,
  showcase,
  actions,
  backdropImage,
  backdropOverlay,
  tintHex,
  secondaryHex,
  stats,
  compact = false,
  modalBleed = false,
  testId,
}: BroadcastEntityHeaderProps) {
  const styleVars = {
    "--beh-tint": normalizeTintHex(tintHex, "#00e5ff"),
    "--beh-tint-2": normalizeTintHex(secondaryHex ?? tintHex, "#d4ff00"),
  } as CSSProperties;

  return (
    <section
      className={`beh-card beh-kind-${kind} ${compact ? "is-compact" : ""} ${modalBleed ? "is-modal-bleed" : ""}`}
      style={styleVars}
      data-testid={testId ?? `broadcast-header-${kind}`}
      aria-label={`${title} broadcast header`}
    >
      {/* Top 3px Broadcast Energy Beam */}
      <div className="beh-top-beam" aria-hidden="true" />

      {/* Upper Atmospheric Hero Band */}
      <div className="beh-hero">
        {/* Layered Studio Backdrop (Photo + Custom Echo/Trophy + Floodlight Scrim + Carbon Weave) */}
        <div className="beh-backdrop" aria-hidden="true">
          {backdropImage && (
            <img
              src={backdropImage}
              alt=""
              className="beh-backdrop-img"
              draggable={false}
            />
          )}
          {backdropOverlay && <div className="beh-backdrop-overlay">{backdropOverlay}</div>}
          <div className="beh-backdrop-scrim" />
          <div className="beh-backdrop-beams" />
          <div className="beh-backdrop-carbon" />
          <div className="beh-sheen" />
        </div>

        {/* Hero Foreground Content */}
        <div className="beh-hero-inner">
          <div className="beh-left">
            <div className={`beh-emblem beh-emblem-${kind}`}>{emblem}</div>

            <div className="beh-identity">
              <div className="beh-kicker-row">
                <span className={`beh-plate beh-plate-${plateTone}`}>
                  <span>{plateLabel}</span>
                </span>
                {kickerItems.length > 0 && (
                  <div className="beh-kicker-text">
                    {kickerItems.map((item, idx) => (
                      <span key={idx} className="beh-inline-item">
                        {idx > 0 && (
                          <span className="beh-sep" aria-hidden="true">
                            ·
                          </span>
                        )}
                        {item}
                      </span>
                    ))}
                  </div>
                )}
              </div>

              <div className="beh-title-row">
                <h2 className="beh-title">{title}</h2>
                {titleAside && <div className="beh-title-aside">{titleAside}</div>}
              </div>

              {metaItems.length > 0 && (
                <div className="beh-meta-row">
                  {metaItems.map((item, idx) => (
                    <span key={idx} className="beh-meta-item">
                      {idx > 0 && (
                        <span className="beh-sep" aria-hidden="true">
                          ·
                        </span>
                      )}
                      {item}
                    </span>
                  ))}
                </div>
              )}
            </div>
          </div>

          {(actions || showcase) && (
            <div className="beh-right">
              {actions && <div className="beh-actions">{actions}</div>}
              {showcase && <div className="beh-showcase">{showcase}</div>}
            </div>
          )}
        </div>
      </div>

      {/* Lower-Third Broadcast Telemetry Dock (5 or 6 columns) */}
      <div
        className={`beh-dock ${stats.length >= 6 ? "is-six" : ""}`}
        style={{ "--beh-cols": Math.max(1, stats.length) } as CSSProperties}
      >
        {stats.map((col) => (
          <div key={col.id} className="beh-stat-col">
            <span className="beh-stat-label">{col.label}</span>

            {col.pairs && col.pairs.length > 0 && (
              <div className="beh-pairs">
                {col.pairs.map((row) => (
                  <div key={row.role} className="beh-pair-row">
                    <span className={`beh-pair-role is-${row.tone ?? "primary"}`}>
                      {row.role}
                    </span>
                    <span className="beh-pair-val">{row.value}</span>
                  </div>
                ))}
              </div>
            )}

            {col.meters && col.meters.length > 0 && (
              <div className="beh-meters">
                {col.meters.map((m) => {
                  const pct = clampPercent(m.pct);
                  const rMin = m.rangePct ? clampPercent(m.rangePct[0]) : null;
                  const rMax = m.rangePct ? clampPercent(m.rangePct[1]) : null;
                  return (
                    <div key={m.label} className="beh-meter-row">
                      <span className="beh-meter-key">{m.label}</span>
                      <div className="beh-meter-track" aria-hidden="true">
                        {rMin !== null && rMax !== null ? (
                          <>
                            <span
                              className={`beh-meter-fill is-${m.tone ?? "primary"} is-soft`}
                              style={{ width: `${rMin}%` }}
                            />
                            <span
                              className={`beh-meter-range is-${m.tone ?? "primary"}`}
                              style={{
                                left: `${rMin}%`,
                                width: `${Math.max(4, rMax - rMin)}%`,
                              }}
                            />
                          </>
                        ) : (
                          <span
                            className={`beh-meter-fill is-${m.tone ?? "primary"}`}
                            style={{ width: `${pct}%` }}
                          />
                        )}
                      </div>
                      <span className="beh-meter-val">{m.valueText}</span>
                    </div>
                  );
                })}
              </div>
            )}

            {col.value !== undefined && (
              <div className={`beh-stat-value ${col.valueAccent ? "is-accent" : ""}`}>
                {col.value}
              </div>
            )}

            {col.stars && (
              <div className="beh-stat-stars-row">
                <BroadcastStars
                  solid={col.stars.solid}
                  ceiling={col.stars.ceiling}
                  label={col.stars.label}
                />
              </div>
            )}

            {col.subStars && (
              <div className="beh-stat-sub-stars">
                <span className="beh-stat-sub-prefix">{col.subStars.prefix}</span>
                <BroadcastStars
                  solid={col.subStars.solid}
                  ceiling={col.subStars.ceiling}
                  small
                />
              </div>
            )}

            {col.subtext && <div className="beh-stat-sub">{col.subtext}</div>}
          </div>
        ))}
      </div>
    </section>
  );
}
