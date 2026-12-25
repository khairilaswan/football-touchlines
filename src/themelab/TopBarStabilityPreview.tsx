import { useEffect, useMemo, useState } from "react";
import {
  HUD_PREVIEW_STEPS,
  type HudOptionId,
  type HudStepState,
  computeMaxHorizontalShift,
  nextHudStepIndex,
  prevHudStepIndex,
} from "./topBarStabilityData";
import "./top-bar-stability-preview.css";

interface TopBarStabilityPreviewProps {
  onOpenV4Preview: () => void;
  onOpenThemeLab: () => void;
}

const PILLARS = [
  { key: "PORTAL", label: "PORTAL", badge: 30 },
  { key: "TEAM", label: "TEAM" },
  { key: "ACADEMY", label: "ACADEMY" },
  { key: "COMPETITIONS", label: "COMPETITIONS" },
  { key: "DATA", label: "DATA" },
  { key: "TRANSFERS", label: "TRANSFERS" },
  { key: "CLUB", label: "CLUB" },
  { key: "SOCIAL", label: "SOCIAL" },
  { key: "WORLD", label: "WORLD" },
] as const;

const PORTAL_SUBS = ["Overview", "Location", "Diary & Schedule", "Inbox", "People & Talk", "My Career"];
const TEAM_SUBS = ["Overview", "Squad", "Tactics", "Dynamics", "Weekly Timetable", "Development"];

function BookmarkIcons({ count, fixed }: { count: number; fixed: boolean }) {
  const icons = ["Sq", "Tc", "Tr", "Cp"].slice(0, count);
  return (
    <div className={`hud-bookmarks${fixed ? " is-fixed" : ""}`} aria-label="Quick bookmarks">
      {icons.map((code) => (
        <span key={code} className="hud-bm-icon" aria-hidden="true">
          {code}
        </span>
      ))}
    </div>
  );
}

function PreviewDualHeader({
  option,
  step,
  showGuides,
  onStepNext,
}: {
  option: HudOptionId;
  step: HudStepState;
  showGuides: boolean;
  onStepNext: () => void;
}) {
  const [locOpen, setLocOpen] = useState(false);
  const isFixed = option !== "current";
  const subs = step.activePillar === "TEAM" ? TEAM_SUBS : PORTAL_SUBS;

  const isUrgent = step.tier2EventKind === "match" || step.tier2EventKind === "ongoing";
  const isOngoing = step.tier2EventKind === "ongoing";

  // Guide positions measured from the right edge of each tier:
  // Tier 1: right padding (12) + Continue (204) + gap (8) + Date (196) = 420px
  // Tier 2: right padding (14) + Location (248) [+ gap (8) + Event slot (196) in Option 2]
  const tier1GuideRight = 420;
  const tier2GuideRight = option === "option2" ? 466 : 262;

  return (
    <div className="hud-bar-stage" data-testid={`hud-stage-${option}`}>
      {/* TIER 1 */}
      <div className="hud-tier1">
        {showGuides && <div className="hud-guide-line" style={{ right: tier1GuideRight }} aria-hidden="true" />}
        <div className="hud-t1-left">
          <div className="hud-hist-group" aria-hidden="true">
            <span className="hud-hist-btn">‹</span>
            <span className="hud-hist-btn">›</span>
          </div>
          <span className="hud-crest" aria-hidden="true">CHE</span>
          <div className="hud-pillars" aria-label="Primary navigation">
            {PILLARS.map((p) => (
              <span key={p.key} className={`hud-pillar${step.activePillar === p.key ? " is-active" : ""}`}>
                <span>{p.label}</span>
                {"badge" in p && <span className="hud-pillar-badge">{p.badge}</span>}
              </span>
            ))}
          </div>
        </div>

        <div className="hud-t1-right">
          <span className="hud-search-btn">Search</span>
          <div className="hud-tools" aria-hidden="true">
            <span className="hud-icon-btn">💾</span>
            <span className="hud-icon-btn">📁</span>
            <span className="hud-icon-btn">⚙</span>
            <span className="hud-icon-btn">⏻</span>
          </div>

          <div className={`hud-date-box${isFixed ? " is-fixed" : ""}`}>
            <div className="hud-date-meta">
              <strong className="hud-date-main">{step.dateLabel}</strong>
              <span className="hud-date-sub">
                <span className="hud-date-opp">{step.opponent}</span>
                <span className={`hud-when${step.isMatchToday ? " is-today" : ""}`}>{step.whenLabel}</span>
              </span>
            </div>
            <span className="hud-season-tag">{step.seasonTag}</span>
          </div>

          <div className="hud-continue-split">
            <button
              type="button"
              className={`hud-continue-main${isFixed ? " is-fixed" : ""}${step.busyLabel ? " is-busy" : ""}`}
              onClick={onStepNext}
              aria-label={`Advance preview (${option})`}
            >
              <span className="hud-continue-copy">
                {isFixed && step.busyLabel && <span className="hud-spinner" aria-hidden="true" />}
                <span className="hud-continue-label">{step.busyLabel ?? step.continueLabel}</span>
                {!step.busyLabel && step.continueBadge && (
                  <span className="hud-continue-badge">{step.continueBadge}</span>
                )}
              </span>
              {!step.busyLabel ? (
                <span className="hud-continue-chev" aria-hidden="true">»</span>
              ) : isFixed ? (
                <span className="hud-continue-chev" aria-hidden="true" style={{ opacity: 0.35 }}>»</span>
              ) : null}
            </button>
            <button
              type="button"
              className="hud-continue-caret"
              onClick={onStepNext}
              aria-label={`Advance options (${option})`}
            >
              ▾
            </button>
          </div>
        </div>
      </div>

      {/* TIER 2 */}
      <div className="hud-tier2">
        {showGuides && <div className="hud-guide-line" style={{ right: tier2GuideRight }} aria-hidden="true" />}
        <div className="hud-t2-left">
          <span className="hud-sub-pillar">{step.activePillar === "TEAM" ? "Team" : "Portal"}</span>
          <div className="hud-sub-links">
            {subs.map((label) => (
              <span key={label} className={`hud-sub-link${step.activeSubtab === label ? " is-active" : ""}`}>
                {label}
              </span>
            ))}
          </div>
        </div>

        <div className="hud-t2-right">
          <BookmarkIcons count={step.bookmarkCount} fixed={isFixed} />

          {option === "current" ? (
            <div className="hud-loc-current">
              <span className="hud-loc-current-btn">
                <span>📍</span>
                <span>{step.locationPlace}</span>
                <span style={{ opacity: 0.72 }}>{step.locationTown}</span>
                <span className="hud-clock-chip">{step.clock}</span>
                <span style={{ fontSize: 10, opacity: 0.7 }}>▾</span>
              </span>
              {step.tier2EventKind !== "none" && (
                <span
                  className={`hud-loc-current-event${step.tier2EventKind === "match" ? " is-match" : ""}${
                    step.tier2EventKind === "ongoing" ? " is-ongoing" : ""
                  }`}
                >
                  <span className="hud-event-kicker">{step.tier2Kicker}</span>
                  <strong>{step.rawCurrentTitle ?? step.tier2Title}</strong>
                  <span>{step.tier2Time}</span>
                </span>
              )}
            </div>
          ) : (
            <div className="hud-loc-fixed-wrap">
              <button
                type="button"
                className={`hud-loc-fixed-btn${option === "option1" && isUrgent ? (isOngoing ? " is-ongoing" : " is-urgent") : ""}`}
                onClick={() => setLocOpen((v) => !v)}
                aria-expanded={locOpen}
                aria-label={`Location menu (${option})`}
              >
                <span className="hud-loc-fixed-left">
                  {option === "option1" && isUrgent ? (
                    <span className={`hud-urgent-dot${isOngoing ? " is-ongoing" : ""}`} aria-hidden="true" />
                  ) : (
                    <span aria-hidden="true">📍</span>
                  )}
                  <span className="hud-loc-fixed-place">
                    {option === "option1" && isOngoing
                      ? `NOW · ${step.tier2Title}`
                      : option === "option1" && step.tier2EventKind === "match"
                        ? `Matchday · ${step.locationTown}`
                        : `${step.locationPlace} · ${step.locationTown}`}
                  </span>
                </span>
                <span className="hud-loc-fixed-right">
                  <span className="hud-clock-chip">{step.clock}</span>
                  <span style={{ fontSize: 10, opacity: 0.72 }}>▾</span>
                </span>
              </button>

              {option === "option2" && (
                <div
                  className={`hud-event-fixed-slot${step.tier2EventKind === "none" ? " is-idle" : ""}${
                    step.tier2EventKind === "match" ? " is-match" : ""
                  }${step.tier2EventKind === "ongoing" ? " is-ongoing" : ""}`}
                >
                  {step.tier2EventKind === "none" ? (
                    <span>No upcoming events</span>
                  ) : (
                    <>
                      <span className="hud-event-slot-left">
                        <span className="hud-event-kicker">{step.tier2Kicker}</span>
                        <span className="hud-event-title">{step.tier2Title}</span>
                      </span>
                      <span className="hud-event-time">{step.tier2Time}</span>
                    </>
                  )}
                </div>
              )}

              {locOpen && (
                <div className="hud-loc-popover" role="menu" aria-label={`Location details (${option})`}>
                  <div className="hud-loc-popover-head">
                    <strong>{step.locationPlace}</strong>
                    <span style={{ opacity: 0.75 }}>{step.locationTown} · {step.clock}</span>
                  </div>
                  <div className="hud-loc-popover-next">
                    {step.tier2EventKind === "none"
                      ? "Schedule clear — evening free time"
                      : `${step.tier2Kicker}: ${step.tier2Title} (${step.tier2Time})`}
                  </div>
                </div>
              )}
            </div>
          )}
        </div>
      </div>
    </div>
  );
}

export default function TopBarStabilityPreview({
  onOpenV4Preview,
  onOpenThemeLab,
}: TopBarStabilityPreviewProps) {
  const [stepIndex, setStepIndex] = useState(0);
  const [autoCycle, setAutoCycle] = useState(false);
  const [showGuides, setShowGuides] = useState(true);

  const step = HUD_PREVIEW_STEPS[stepIndex] ?? HUD_PREVIEW_STEPS[0];

  useEffect(() => {
    if (!autoCycle) return;
    const id = window.setInterval(() => {
      setStepIndex((i) => nextHudStepIndex(i));
    }, 1500);
    return () => window.clearInterval(id);
  }, [autoCycle]);

  const currentShift = useMemo(() => computeMaxHorizontalShift("current"), []);
  const opt1Shift = useMemo(() => computeMaxHorizontalShift("option1"), []);
  const opt2Shift = useMemo(() => computeMaxHorizontalShift("option2"), []);

  const handleNext = () => setStepIndex((i) => nextHudStepIndex(i));
  const handlePrev = () => setStepIndex((i) => prevHudStepIndex(i));

  return (
    <main className="hud-prev-page">
      <div className="hud-prev-inner">
        <header className="hud-prev-controls">
          <div className="hud-prev-heading">
            <h1>Top-Right HUD Stability &amp; V4 Performance Preview</h1>
            <p>
              Step through the exact Chelsea vs Nottingham Forest sequence from your video and compare layout stability live.
            </p>
          </div>
          <div className="hud-prev-actions">
            <button type="button" className="hud-prev-btn" onClick={handlePrev}>
              ◀ Prev
            </button>
            <button type="button" className="hud-prev-btn is-primary" onClick={handleNext}>
              Step Continue ▶
            </button>
            <button
              type="button"
              className={`hud-prev-btn${autoCycle ? " is-active" : ""}`}
              aria-pressed={autoCycle}
              onClick={() => setAutoCycle((v) => !v)}
            >
              {autoCycle ? "Pause Auto-Cycle" : "Auto-Cycle"}
            </button>
            <button
              type="button"
              className={`hud-prev-btn${showGuides ? " is-active" : ""}`}
              aria-pressed={showGuides}
              onClick={() => setShowGuides((v) => !v)}
            >
              {showGuides ? "Hide Guides" : "Show Guides"}
            </button>
            <button type="button" className="hud-prev-btn" onClick={onOpenV4Preview}>
              Full V4 Preview
            </button>
            <button type="button" className="hud-prev-btn" onClick={onOpenThemeLab}>
              Theme Lab
            </button>
          </div>
        </header>

        <section className="hud-step-strip" aria-label="Recorded video timeline steps">
          <div className="hud-step-pills" role="tablist" aria-label="Simulation states">
            {HUD_PREVIEW_STEPS.map((s, idx) => (
              <button
                key={s.id}
                type="button"
                role="tab"
                aria-selected={idx === stepIndex}
                className={`hud-step-pill${idx === stepIndex ? " is-active" : ""}`}
                onClick={() => {
                  setAutoCycle(false);
                  setStepIndex(idx);
                }}
              >
                <span>{s.shortLabel}</span>
                <span className="hud-step-stamp">{s.videoStamp}</span>
              </button>
            ))}
          </div>
          <p className="hud-step-note">
            <strong>Active step ({step.videoStamp}):</strong> {step.note}
          </p>
        </section>

        {/* CURRENT (BEFORE) */}
        <section className="hud-compare-card is-current" aria-label="Current behavior from video">
          <div className="hud-compare-meta">
            <div className="hud-compare-title-col">
              <h2>Current (Before — as seen in video)</h2>
              <span className="hud-compare-desc">
                Auto-width Date &amp; Continue, shrinking busy state, popping Tier-2 NEXT pill &amp; 26px block clipping
              </span>
            </div>
            <div className="hud-metric-row">
              <span className="hud-metric-tag is-bad">Tier 1 Jump: {currentShift.tier1MaxShiftPx}px</span>
              <span className="hud-metric-tag is-bad">Tier 2 Jump: {currentShift.tier2MaxShiftPx}px</span>
            </div>
          </div>
          <PreviewDualHeader option="current" step={step} showGuides={showGuides} onStepNext={handleNext} />
        </section>

        {/* OPTION 1 (RECOMMENDED) */}
        <section className="hud-compare-card is-recommended" aria-label="Option 1 recommended layout">
          <div className="hud-compare-meta">
            <div className="hud-compare-title-col">
              <h2>Option 1 (Recommended) — Fixed Tier 1 + Clean Tier 2</h2>
              <span className="hud-compare-desc">
                Locked Date (196px) &amp; Continue (204px) with busy spinner; routine NEXT lives on Continue CTA; urgent NOW/Matchday highlights inside fixed Location pill
              </span>
            </div>
            <div className="hud-metric-row">
              <span className="hud-metric-tag is-good">Applied ✓</span>
              <span className="hud-metric-tag is-good">Tier 1 Jump: {opt1Shift.tier1MaxShiftPx}px</span>
              <span className="hud-metric-tag is-good">Tier 2 Jump: {opt1Shift.tier2MaxShiftPx}px</span>
            </div>
          </div>
          <PreviewDualHeader option="option1" step={step} showGuides={showGuides} onStepNext={handleNext} />
        </section>

        {/* OPTION 2 */}
        <section className="hud-compare-card" aria-label="Option 2 fixed event slot layout">
          <div className="hud-compare-meta">
            <div className="hud-compare-title-col">
              <h2>Option 2 — Fixed Tier 1 + Persistent Fixed-Width Event Slot</h2>
              <span className="hud-compare-desc">
                Same locked Tier 1, plus a permanent 196px aligned Tier-2 event slot (shows subtle &ldquo;No upcoming events&rdquo; when clear so nothing ever shifts)
              </span>
            </div>
            <div className="hud-metric-row">
              <span className="hud-metric-tag is-good">Tier 1 Jump: {opt2Shift.tier1MaxShiftPx}px</span>
              <span className="hud-metric-tag is-good">Tier 2 Jump: {opt2Shift.tier2MaxShiftPx}px</span>
            </div>
          </div>
          <PreviewDualHeader option="option2" step={step} showGuides={showGuides} onStepNext={handleNext} />
        </section>

        {/* V4 GLASS PERFORMANCE PREVIEW */}
        <section className="hud-perf-section" aria-label="V4 backdrop performance comparison">
          <div className="hud-perf-head">
            <h2>V4 Broadcast Surface Comparison (Compositor Load vs Look)</h2>
            <span className="hud-compare-desc">
              Compare animated beams + 18px backdrop blur against static pre-baked glow + crisp glass surface
            </span>
          </div>
          <div className="hud-perf-grid">
            <div className="hud-perf-sample">
              <div className="hud-perf-bg-animated" aria-hidden="true" />
              <div className="hud-perf-card-heavy">
                <div className="hud-compare-title-row">
                  <strong style={{ fontSize: 13 }}>Current V4 (Animated Beams + 18px Blur)</strong>
                  <span className="hud-metric-tag is-bad">Re-blurs every card 60×/sec</span>
                </div>
                <div className="hud-perf-kpis">
                  <div className="hud-perf-kpi">
                    <span>Cohesion</span>
                    <strong>66%</strong>
                  </div>
                  <div className="hud-perf-kpi">
                    <span>Budget</span>
                    <strong>£52.0M</strong>
                  </div>
                  <div className="hud-perf-kpi">
                    <span>Sharpness</span>
                    <strong>82%</strong>
                  </div>
                </div>
              </div>
            </div>

            <div className="hud-perf-sample">
              <div className="hud-perf-bg-static" aria-hidden="true" />
              <div className="hud-perf-card-light">
                <div className="hud-compare-title-row">
                  <strong style={{ fontSize: 13 }}>Optimized V4 (Static Glow + Tinted Glass)</strong>
                  <span className="hud-metric-tag is-good">0 per-frame blur · GPU cached</span>
                </div>
                <div className="hud-perf-kpis">
                  <div className="hud-perf-kpi">
                    <span>Cohesion</span>
                    <strong>66%</strong>
                  </div>
                  <div className="hud-perf-kpi">
                    <span>Budget</span>
                    <strong>£52.0M</strong>
                  </div>
                  <div className="hud-perf-kpi">
                    <span>Sharpness</span>
                    <strong>82%</strong>
                  </div>
                </div>
              </div>
            </div>
          </div>
        </section>
      </div>
    </main>
  );
}
