import { useEffect, useRef, useState } from "react";
import { agendaApi } from "./api";
import type { AgendaView, Ongoing, Place, PlaceInfo } from "./types";
import { COMING_SOON_PLACES, PLACE_TITLE, duration, travelDetail } from "./types";
import { DAY_END_MINUTE, evaluateActivityRisk, evaluateMoveRisk, getEventPillState } from "./matchdayGuard";
import { partitionPlaces, publishLocationNotice } from "./locationHelpers";
import { reportVipArrivals } from "./vipAlerts";
import { computeWaitOptions } from "./continueLogic";
import { computeCompactLocationPill } from "./locationPillLogic";
import { useMoveGuard } from "./MoveGuard";
import VisitDialog from "./VisitDialog";
import "./agenda.css";

export type LocationBarPreviewAction =
  | { kind: "go"; place: Place }
  | { kind: "wait"; minutes: number | null }
  | { kind: "attend" }
  | { kind: "visitClub"; label: string };

/**
 * The player's current whereabouts in the top bar.
 * Clicking the location pill opens a quick Campus & Wait popover dropdown
 * (move between venues, wait +10m/+30m/+1h/until next, or open the full Location page).
 */
export default function LocationBar({
  refresh,
  onChange,
  onOpen,
  onOngoing,
  onGoToMatch,
  onNotify,
  externalView,
  onViewUpdate,
  compact = false,
  previewView,
  onPreviewAction,
}: {
  refresh: number;
  onChange?: () => void;
  onOpen: () => void;
  /** The meeting under way was clicked. */
  onOngoing?: (o: Ongoing) => void;
  /** Jump straight to today's match (same flow as Continue on matchday). */
  onGoToMatch?: () => void;
  /** Surface travel/wait messages and matchday warnings to the career toast. */
  onNotify?: (message: string) => void;
  /** Shared live AgendaView from parent (avoids duplicate fetch and keeps Tier 1 & Tier 2 in lockstep). */
  externalView?: AgendaView | null;
  /** Notify parent immediately when travel/wait/attend returns a fresh AgendaView. */
  onViewUpdate?: (view: AgendaView) => void;
  /** Option 1 V3/V4 topbar mode: single fixed-width 248px pill with inline urgent status, no popping event-pill. */
  compact?: boolean;
  /** Optional browser-preview view so V4GamePreview renders the real dropdown. */
  previewView?: AgendaView;
  onPreviewAction?: (action: LocationBarPreviewAction) => void;
}) {
  const isPreview = !!previewView;
  const hasExternalView = externalView !== undefined;
  const [liveView, setLiveView] = useState<AgendaView | null>(null);
  const [open, setOpen] = useState(false);
  const [busy, setBusy] = useState(false);
  const [visiting, setVisiting] = useState(false);
  const wrapRef = useRef<HTMLDivElement>(null);
  const moveGuard = useMoveGuard();

  const view = previewView ?? (hasExternalView ? externalView : liveView);

  useEffect(() => {
    if (isPreview || hasExternalView) return;
    agendaApi
      .view()
      .then((v) => {
        setLiveView(v);
        reportVipArrivals(v.vip_arrivals);
      })
      .catch(() => setLiveView(null));
  }, [refresh, isPreview, hasExternalView]);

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

  if (!view || !view.active) return null;
  const n = view.now;
  const away = view.town !== view.home_town;
  const matchPill = getEventPillState(view);
  const hasEvent = !!(view.ongoing || matchPill || view.coming_up);
  const { corePlaces, quietVenues } = partitionPlaces(view.places, n.place);
  const waitCtx = computeWaitOptions(view);
  const canWatch = (typeof view.can_watch === "boolean" ? view.can_watch : n.place === "academy" && !n.away) && !n.day_over;
  const canUnwind = n.place === "home" && !n.away && !n.day_over;

  const runLive = async (
    task: () => Promise<{ message: string; view: AgendaView }>,
    closeAfter = false,
    openLocationAfter = false,
  ) => {
    setBusy(true);
    try {
      const res = await task();
      setLiveView(res.view);
      onViewUpdate?.(res.view);
      reportVipArrivals(res.view.vip_arrivals);
      if (res.message) {
        if (openLocationAfter) publishLocationNotice(res.message, res.view);
        onNotify?.(res.message);
      }
      onChange?.();
      if (closeAfter) setOpen(false);
      if (openLocationAfter) onOpen();
    } catch (e) {
      onNotify?.(String(e));
    } finally {
      setBusy(false);
    }
  };

  const handleGo = (info: PlaceInfo) => {
    const p = info.place;
    if (p === n.place || COMING_SOON_PLACES.includes(p) || busy) return;
    const matchRisk = evaluateMoveRisk(view, info);
    setOpen(false);
    moveGuard.guard({
      question: `Go to ${p === "town" || p === "home" ? PLACE_TITLE[p].toLowerCase() : `the ${PLACE_TITLE[p].toLowerCase()}`}?`,
      detail: travelDetail(n.minute, info.minutes),
      move: true,
      inPerson: view.in_person,
      matchRisk,
      onGoToMatch,
      run: () => {
        if (isPreview) {
          onPreviewAction?.({ kind: "go", place: p });
          onOpen();
          return;
        }
        return runLive(() => agendaApi.go(p), true, true);
      },
    });
  };

  const handleWait = (minutes: number | null) => {
    if (busy || n.day_over) return;
    if (isPreview) {
      onPreviewAction?.({ kind: "wait", minutes });
      return;
    }
    const estMinutes = minutes ?? 30;
    const label = minutes === null ? "Waiting until next event" : `Waiting ${duration(minutes)}`;
    const matchRisk = evaluateActivityRisk(view, label, estMinutes, "Wait anyway");
    if (matchRisk) {
      setOpen(false);
      moveGuard.guard({
        question: matchRisk.title,
        move: false,
        inPerson: [],
        matchRisk,
        onGoToMatch,
        run: () => runLive(() => agendaApi.wait(minutes), false),
      });
      return;
    }
    void runLive(() => agendaApi.wait(minutes), false);
  };

  const handleQuickAttend = () => {
    if (busy || n.day_over) return;
    if (isPreview) {
      onPreviewAction?.({ kind: "attend" });
      setOpen(false);
      return;
    }
    const dur = canUnwind ? Math.max(60, DAY_END_MINUTE - n.minute) : n.place === "academy" ? 90 : 60;
    const label = canUnwind
      ? "Unwinding and ending the day"
      : n.place === "academy"
        ? "Watching youth teams (90 min)"
        : "Watching training (60 min)";
    const matchRisk = evaluateActivityRisk(view, label, dur, canUnwind ? "Unwind anyway" : "Watch anyway");
    setOpen(false);
    if (matchRisk) {
      moveGuard.guard({
        question: matchRisk.title,
        move: false,
        inPerson: [],
        matchRisk,
        onGoToMatch,
        run: () => runLive(() => agendaApi.attend(), true),
      });
      return;
    }
    void runLive(() => agendaApi.attend(), true);
  };

  const renderVenueRow = (info: PlaceInfo, quiet: boolean) => {
    const here = info.place === n.place;
    const soon = COMING_SOON_PLACES.includes(info.place);
    return (
      <button
        key={info.place}
        type="button"
        role="menuitem"
        className={`campus-card${here ? " here" : ""}${quiet ? " situational-quiet" : ""}${soon ? " soon" : ""}`}
        disabled={here || soon || busy}
        onClick={() => handleGo(info)}
      >
        <div className="campus-body">
          <div className="campus-title-row">
            <strong>{info.title}</strong>
            {here && <span className="tag event-tag">Here</span>}
            {!here && info.active_event && <span className="tag event-tag">{info.active_event}</span>}
          </div>
          <span className="campus-why muted">
            {here
              ? `${view.here.length} ${view.here.length === 1 ? "person" : "people"} here with you`
              : info.status_hint ?? info.blurb}
          </span>
        </div>
        <div className="campus-meta">
          {!here && <span className="small muted loc-mono">{duration(info.minutes)}</span>}
          {info.people > 0 && (
            <span className="campus-people">{info.people} here</span>
          )}
        </div>
      </button>
    );
  };

  const compactPill = compact ? computeCompactLocationPill(view, matchPill) : null;
  const fullPill = !compact ? computeCompactLocationPill(view, matchPill) : null;

  return (
    <div className={`where${compact ? " is-compact" : ""}`} ref={wrapRef}>
      <div className={`where-strip${compact ? " is-compact" : ""}${!compact && hasEvent ? " has-event" : ""}`}>
        {compact && compactPill ? (
          <button
            type="button"
            className={`where-button is-compact is-tone-${compactPill.tone} is-period-${compactPill.period}${open ? " is-open" : ""}`}
            onClick={() => setOpen((prev) => !prev)}
            aria-expanded={open}
            aria-haspopup="menu"
            data-tip={compactPill.tooltip}
            aria-label={`Current location: ${compactPill.primaryText}, ${compactPill.periodLabel} ${view.clock}`}
          >
            <span className="where-compact-left">
              {compactPill.showStatusDot ? (
                <i className={`where-status-dot is-tone-${compactPill.tone}`} aria-hidden="true" />
              ) : (
                <svg className="where-pin" width="12" height="12" viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="2.2" strokeLinecap="round" strokeLinejoin="round" aria-hidden="true">
                  <path d="M12 21s7-6.2 7-12a7 7 0 0 0-14 0c0 5.8 7 12 7 12z" />
                  <circle cx="12" cy="9" r="2.5" />
                </svg>
              )}
              <span className={`where-compact-text${away && compactPill.tone === "normal" ? " away-town" : ""}`}>
                {compactPill.primaryText}
              </span>
            </span>
            <span className="where-compact-right">
              <span className="where-period">{compactPill.periodLabel}</span>
              <span className="where-clock">
                <i className={`where-now-dot is-period-${compactPill.period}`} aria-hidden="true" />
                {view.clock}
              </span>
              <span className="where-caret" aria-hidden="true">▾</span>
            </span>
          </button>
        ) : (
          <>
            <button
              type="button"
              className={`where-button is-period-${fullPill?.period ?? "morning"}${open ? " is-open" : ""}`}
              onClick={() => setOpen((prev) => !prev)}
              aria-expanded={open}
              aria-haspopup="menu"
              data-tip="Quick travel, wait here (+10m / +30m / +1h), or open the full Location view."
              aria-label={`Current location: ${PLACE_TITLE[n.place]}, ${view.town}, ${fullPill?.periodLabel ?? ""} ${view.clock}`}
            >
              <svg className="where-pin" width="13" height="13" viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="2.1" strokeLinecap="round" strokeLinejoin="round" aria-hidden>
                <path d="M12 21s7-6.2 7-12a7 7 0 0 0-14 0c0 5.8 7 12 7 12z" />
                <circle cx="12" cy="9" r="2.5" />
              </svg>
              <span className="where-place">{PLACE_TITLE[n.place]}</span>
              <span className={`where-town ${away ? "away-town" : ""}`}>{view.town}</span>
              {fullPill && <span className="where-period">{fullPill.periodLabel}</span>}
              <span className="where-clock">
                <i className={`where-now-dot is-period-${fullPill?.period ?? "morning"}`} aria-hidden="true" />
                {view.clock}
              </span>
              <span className="where-caret" aria-hidden="true">▾</span>
            </button>

            {view.ongoing ? (
              <button
                type="button"
                className="event-pill ongoing"
                onClick={() => onOngoing?.(view.ongoing!)}
                data-tip="A meeting is under way. Click to rejoin, hand over or skip."
              >
                <i className="event-dot" aria-hidden />
                <span className="event-kicker">NOW</span>
                <strong>{view.ongoing.title}</strong>
                <span className="event-time">until {view.ongoing.ends}</span>
              </button>
            ) : matchPill ? (
              <button
                type="button"
                className={`event-pill match-pill is-${matchPill.severity}`}
                onClick={() => (matchPill.actionDirectToMatch && onGoToMatch ? onGoToMatch() : onOpen())}
                data-tip={matchPill.tooltip}
              >
                {matchPill.severity !== "normal" && <i className={`event-dot is-${matchPill.severity}`} aria-hidden />}
                <span className="event-kicker">{matchPill.kicker}</span>
                <strong>{matchPill.label}</strong>
                <span className="event-time">{matchPill.timeLabel}</span>
              </button>
            ) : (
              view.coming_up && (
                <button
                  type="button"
                  className="event-pill"
                  onClick={onOpen}
                  data-tip="The next scheduled event today. Click to open Location."
                >
                  <span className="event-kicker">NEXT</span>
                  <strong>{view.coming_up[1]}</strong>
                  <span className="event-time">{view.coming_up[0]}</span>
                </button>
              )
            )}
          </>
        )}
      </div>

      {open && (
        <div className="where-menu campus-menu" role="menu" aria-label="Quick location and wait menu">
          {compact && view.ongoing && (
            <div className="where-match-alert is-late" role="status">
              <div>
                <strong>NOW · {view.ongoing.title}</strong>
                <div className="small muted">Under way until {view.ongoing.ends}</div>
              </div>
              {onOngoing && (
                <button
                  type="button"
                  className="small"
                  onClick={() => {
                    setOpen(false);
                    onOngoing(view.ongoing!);
                  }}
                >
                  Rejoin
                </button>
              )}
            </div>
          )}

          {compact && !view.ongoing && matchPill && (
            <div className={`where-match-alert is-${matchPill.severity}`} role="status">
              <div>
                <strong>{matchPill.kicker} · {matchPill.label}</strong>
                <div className="small muted">{matchPill.summary}</div>
              </div>
              <button
                type="button"
                className="small"
                onClick={() => {
                  setOpen(false);
                  if (matchPill.actionDirectToMatch && onGoToMatch) onGoToMatch();
                  else onOpen();
                }}
              >
                {matchPill.actionLabel ?? "Open"}
              </button>
            </div>
          )}

          <div className="campus-intro">
            <div className="campus-intro-row">
              <div>
                <strong>{PLACE_TITLE[n.place]}</strong>
                <span className="small muted"> · {view.town} · <span className="loc-mono">{view.clock}</span></span>
              </div>
              {(canWatch || canUnwind) && (
                <button
                  type="button"
                  className="small"
                  disabled={busy}
                  onClick={handleQuickAttend}
                >
                  {canUnwind ? "Unwind & end day" : n.place === "academy" ? "Watch youth" : "Watch training"}
                </button>
              )}
            </div>
            {compact && compactPill?.nextUpLabel && (
              <p className="small muted" style={{ margin: "2px 0 0" }}>
                Next up: <strong>{compactPill.nextUpLabel}</strong>
              </p>
            )}
            {waitCtx.hint && <p className="small muted">{waitCtx.hint}</p>}
          </div>

          <div className="campus-wait" aria-label="Wait at current location">
            <span className="campus-wait-label">Wait here</span>
            <div className="campus-wait-btns">
              {waitCtx.options.map((opt) => (
                <button
                  key={opt.label}
                  type="button"
                  className={`campus-wait-btn${opt.minutes === null ? " is-until" : ""}`}
                  disabled={opt.disabled || busy}
                  title={opt.title}
                  onClick={() => handleWait(opt.minutes)}
                >
                  {opt.label}
                </button>
              ))}
            </div>
          </div>

          <div className="campus-list">
            {corePlaces.map((info) => renderVenueRow(info, false))}
            {quietVenues.length > 0 && (
              <>
                <div className="campus-divider muted">Event venues</div>
                {quietVenues.map((info) => renderVenueRow(info, true))}
              </>
            )}
          </div>

          <div className="campus-foot">
            <button
              type="button"
              className="link small"
              onClick={() => {
                setOpen(false);
                if (isPreview) {
                  onPreviewAction?.({ kind: "visitClub", label: "Visit another club / scout a match" });
                } else {
                  setVisiting(true);
                }
              }}
            >
              Visit another club…
            </button>
            <button
              type="button"
              className="secondary small"
              onClick={() => {
                setOpen(false);
                onOpen();
              }}
            >
              Open Location →
            </button>
          </div>
        </div>
      )}

      {visiting && !isPreview && (
        <VisitDialog
          onClose={() => setVisiting(false)}
          onGo={(club, meta) => {
            setVisiting(false);
            const mins = meta?.minutes ?? 60;
            const matchRisk = evaluateActivityRisk(
              view,
              meta ? `Visiting ${meta.name} (${mins} min)` : "Visiting another club",
              mins,
              "Travel anyway",
            );
            moveGuard.guard({
              question: meta ? `Visit ${meta.name}?` : "Visit another club?",
              detail: travelDetail(n.minute, mins),
              move: true,
              inPerson: view.in_person,
              matchRisk,
              onGoToMatch,
              run: () => runLive(() => agendaApi.visit(club), true, true),
            });
          }}
          onBook={(club, date) => {
            setVisiting(false);
            void runLive(
              () =>
                agendaApi.book({
                  kind: "trip",
                  date: date ?? view.now.date,
                  slot: "afternoon",
                  invitees: [],
                  urgent: false,
                  auto: false,
                  club,
                }),
              false,
            );
          }}
        />
      )}

      {moveGuard.dialog}
    </div>
  );
}
