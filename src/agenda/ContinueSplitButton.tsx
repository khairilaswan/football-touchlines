import { useEffect, useRef, useState } from "react";
import type { CareerHeader } from "../types";
import type { AgendaView } from "./types";
import {
  EVENING_MINUTE,
  type ContinueMode,
  type ContinuePrefs,
  computeContinuePlan,
} from "./continueLogic";

export interface ContinueSplitButtonProps {
  view: AgendaView | null;
  header: Pick<CareerHeader, "date" | "match_today" | "out_of_work" | "next_fixture" | "seat"> | null;
  busy: string | null;
  disabled: boolean;
  prefs: ContinuePrefs;
  onPrefsChange: (next: ContinuePrefs) => void;
  onAdvance: (mode: ContinueMode) => void;
  onWait?: (minutes: number) => void;
  /** Compact variant for classic non-V3 header. */
  variant?: "v3" | "classic";
}

/**
 * Option A + Option B Dynamic Split-Button Continue:
 * - Primary CTA always shows the explicit next meaningful stop ("Press Conf 10:00",
 *   "Evening 18:00", "Next Day Fri", "Matchday", etc.) instead of a vague "Continue".
 * - Attached caret opens explicit jump targets (+30m, +2h, Evening, Next Day, Matchday)
 *   plus toggles for Option A (Auto-flow routines) and Option B (Pause at evening).
 */
export default function ContinueSplitButton({
  view,
  header,
  busy,
  disabled,
  prefs,
  onPrefsChange,
  onAdvance,
  onWait,
  variant = "v3",
}: ContinueSplitButtonProps) {
  const [open, setOpen] = useState(false);
  const wrapRef = useRef<HTMLDivElement>(null);

  useEffect(() => {
    if (!open) return;
    const onDown = (e: MouseEvent) => {
      if (wrapRef.current && !wrapRef.current.contains(e.target as Node)) {
        setOpen(false);
      }
    };
    const onKey = (e: KeyboardEvent) => {
      if (e.key === "Escape") setOpen(false);
    };
    document.addEventListener("mousedown", onDown);
    document.addEventListener("keydown", onKey);
    return () => {
      document.removeEventListener("mousedown", onDown);
      document.removeEventListener("keydown", onKey);
    };
  }, [open]);

  const plan = computeContinuePlan(view, header, prefs);
  const canClubAgenda = !!view?.active && !header?.out_of_work && !header?.seat?.person;
  const dayOver = !!view?.now.day_over || (view ? view.now.minute >= 23 * 60 : false);
  const alreadyEvening = view ? view.now.minute >= EVENING_MINUTE : false;

  const triggerAdvance = (mode: ContinueMode) => {
    setOpen(false);
    onAdvance(mode);
  };

  const triggerWait = (minutes: number) => {
    setOpen(false);
    onWait?.(minutes);
  };

  return (
    <div className={`v3-continue-split${variant === "classic" ? " is-classic" : ""}${open ? " is-open" : ""}`} ref={wrapRef}>
      <button
        type="button"
        className={`${variant === "classic" ? "primary-action v3-continue-main-classic" : "v3-continue-btn is-split-main"}${busy !== null ? " is-busy" : ""}`}
        onClick={() => triggerAdvance(plan.mode)}
        disabled={disabled || busy !== null}
        data-tip={plan.tooltip}
        aria-label={busy ?? `${plan.kicker} ${plan.label}${plan.badge ? ` ${plan.badge}` : ""}`}
      >
        <span className="v3-continue-copy">
          <span className="v3-continue-kicker">{busy !== null ? "Working" : plan.kicker}</span>
          <span className="v3-continue-main-row">
            {busy !== null && <span className="v3-continue-spinner" aria-hidden="true" />}
            <span className="v3-continue-label">{busy ?? plan.label}</span>
            {!busy && plan.badge && <span className="v3-continue-badge">{plan.badge}</span>}
          </span>
        </span>
        <span className="v3-continue-chev" aria-hidden="true">»</span>
      </button>

      {canClubAgenda && (
        <button
          type="button"
          className={variant === "classic" ? "v3-continue-caret-btn is-classic" : "v3-continue-caret-btn"}
          onClick={() => setOpen((prev) => !prev)}
          disabled={disabled || busy !== null}
          aria-expanded={open}
          aria-haspopup="menu"
          aria-label="Advance time options"
          data-tip="Choose how far to advance (Evening, Next Day, Matchday) or configure auto-flow rules"
        >
          <span aria-hidden="true">▾</span>
        </button>
      )}

      {open && canClubAgenda && (
        <div className="v3-continue-menu" role="menu" aria-label="Advance time options">
          {onWait && (
            <div className="v3-cm-section">
              <span className="v3-cm-heading">Stay in today</span>
              <div className="v3-cm-quick-row">
                <button
                  type="button"
                  role="menuitem"
                  className="v3-cm-chip"
                  disabled={dayOver}
                  onClick={() => triggerWait(30)}
                >
                  +30 min
                </button>
                <button
                  type="button"
                  role="menuitem"
                  className="v3-cm-chip"
                  disabled={dayOver}
                  onClick={() => triggerWait(120)}
                >
                  +2 hours
                </button>
                <button
                  type="button"
                  role="menuitem"
                  className="v3-cm-chip"
                  disabled={dayOver || alreadyEvening}
                  onClick={() => triggerAdvance("evening")}
                >
                  Evening (18:00)
                </button>
              </div>
            </div>
          )}

          <div className="v3-cm-section">
            <span className="v3-cm-heading">Advance to</span>
            <button
              type="button"
              role="menuitem"
              className="v3-cm-item"
              onClick={() => triggerAdvance("smart")}
            >
              <div>
                <strong>Next meaningful stop</strong>
                <span className="v3-cm-sub">
                  {plan.label}{plan.badge ? ` (${plan.badge})` : ""}
                  {plan.autoFlowCount > 0 ? ` · auto-flows ${plan.autoFlowCount} routine` : ""}
                </span>
              </div>
              <span className="v3-cm-key">Space</span>
            </button>
            <button
              type="button"
              role="menuitem"
              className="v3-cm-item"
              onClick={() => triggerAdvance("next_day")}
            >
              <div>
                <strong>Next day (08:00)</strong>
                <span className="v3-cm-sub">Finish today&apos;s routines and wake up tomorrow</span>
              </div>
            </button>
            <button
              type="button"
              role="menuitem"
              className="v3-cm-item is-accent"
              onClick={() => triggerAdvance("matchday")}
            >
              <div>
                <strong>Fast-forward to Matchday</strong>
                <span className="v3-cm-sub">Auto-handle routines until your next match or urgent stop</span>
              </div>
            </button>
          </div>

          <div className="v3-cm-section v3-cm-toggles">
            <span className="v3-cm-heading">Stop rules</span>
            <label className="v3-cm-toggle">
              <input
                type="checkbox"
                checked={prefs.autoFlowRoutines}
                onChange={(e) => onPrefsChange({ ...prefs, autoFlowRoutines: e.target.checked })}
              />
              <div>
                <strong>Auto-flow routine activities</strong>
                <span className="v3-cm-sub">No hourly popups for routine training or delegated meetings</span>
              </div>
            </label>
            <label className="v3-cm-toggle">
              <input
                type="checkbox"
                checked={prefs.pauseAtEvening}
                onChange={(e) => onPrefsChange({ ...prefs, pauseAtEvening: e.target.checked })}
              />
              <div>
                <strong>Pause at evening (18:00)</strong>
                <span className="v3-cm-sub">Stop for evening free time instead of jumping straight to tomorrow</span>
              </div>
            </label>
          </div>
        </div>
      )}
    </div>
  );
}
