import { useState } from "react";
import LocationPanel, { type LocationPreviewAction } from "../agenda/LocationPanel";
import { AgendaEntryRow } from "../agenda/AgendaEntryRow";
import { ReportDialog } from "../agenda/MeetingReport";
import { PLACE_TITLE, type EntryView, type Report } from "../agenda/types";
import {
  applyLocationPreviewAction,
  createInitialLocationPreviewState,
  type LocationPreviewState,
} from "./locationPreviewData";
import "./location-preview.css";

type PortalSubTab = "location" | "schedule";
type ScheduleSubTab = "meetings" | "planner" | "routines";

function PinIcon() {
  return (
    <svg width="13" height="13" viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="2.1" strokeLinecap="round" strokeLinejoin="round" aria-hidden="true">
      <path d="M12 21s7-6.2 7-12a7 7 0 0 0-14 0c0 5.8 7 12 7 12z" />
      <circle cx="12" cy="9" r="2.5" />
    </svg>
  );
}

/**
 * Interactive preview of the production Portal -> Location screen and its
 * top-bar + Diary & Schedule integration (Option 01, Real Travel, Clean HUD).
 */
export default function LocationPreview() {
  const [state, setState] = useState<LocationPreviewState>(() => createInitialLocationPreviewState());
  const [portalTab, setPortalTab] = useState<PortalSubTab>("location");
  const [scheduleTab, setScheduleTab] = useState<ScheduleSubTab>("meetings");
  const [report, setReport] = useState<{ title: string; report: Report } | null>(null);

  const handleAction = (action: LocationPreviewAction) => {
    setState((prev) => applyLocationPreviewAction(prev, action));
  };

  const handleReset = () => {
    setState(createInitialLocationPreviewState());
    setPortalTab("location");
    setReport(null);
  };

  const n = state.view.now;
  const openReport = (e: EntryView) => {
    if (e.report) setReport({ title: `Report: ${e.title.toLowerCase()}`, report: e.report });
  };

  return (
    <div className="lp-shell">
      {/* Live Portal Sub-Nav + Top Bar Location Chip (matches production V3TopBar + LocationBar) */}
      <div className="lp-portal-bar" role="navigation" aria-label="Portal section navigation">
        <div className="lp-subnav-links">
          <span className="lp-subnav-item is-muted">Overview</span>
          <button
            type="button"
            className={`lp-subnav-item ${portalTab === "location" ? "is-current" : ""}`}
            aria-current={portalTab === "location" ? "page" : undefined}
            onClick={() => setPortalTab("location")}
          >
            Location
          </button>
          <button
            type="button"
            className={`lp-subnav-item ${portalTab === "schedule" ? "is-current" : ""}`}
            aria-current={portalTab === "schedule" ? "page" : undefined}
            onClick={() => setPortalTab("schedule")}
          >
            Diary &amp; Schedule
          </button>
          <span className="lp-subnav-item is-muted">Inbox</span>
          <span className="lp-subnav-item is-muted">People &amp; Talk</span>
          <span className="lp-subnav-item is-muted">My Career</span>
        </div>

        <div className="lp-topbar-right">
          {/* Direct-jump Top Bar Location Chip (no dropdown popover) */}
          <div className="lp-where-strip">
            <button
              type="button"
              className={`lp-where-chip ${portalTab === "location" ? "is-on-location" : ""}`}
              onClick={() => setPortalTab("location")}
              aria-label={`Current location: ${PLACE_TITLE[n.place]} in ${state.view.town}, ${state.view.clock}. Jump to Location.`}
            >
              <PinIcon />
              <span className="lp-where-place">{PLACE_TITLE[n.place]}</span>
              <span className="lp-where-town">{state.view.town}</span>
              <span className="lp-where-clock loc-mono">{state.view.clock}</span>
            </button>

            {state.view.coming_up && (
              <button
                type="button"
                className="lp-event-chip"
                onClick={() => setPortalTab("location")}
              >
                <span className="lp-event-kicker">NEXT</span>
                <strong>{state.view.coming_up[1]}</strong>
                <span className="loc-mono lp-event-time">{state.view.coming_up[0]}</span>
              </button>
            )}
          </div>

          <button type="button" className="secondary small" onClick={handleReset}>
            Reset 08:00
          </button>
        </div>
      </div>

      {/* Production Portal -> Location Screen */}
      {portalTab === "location" && (
        <LocationPanel
          refresh={0}
          onChange={() => {}}
          onPlayer={() =>
            setState((prev) => ({
              ...prev,
              notice: "Opened player profile card from Here With You.",
            }))
          }
          previewView={state.view}
          previewCandidates={state.candidates}
          previewNotice={state.notice}
          onPreviewAction={handleAction}
          onDismissPreviewNotice={() => setState((prev) => ({ ...prev, notice: null }))}
        />
      )}

      {/* Cleaned-up Diary & Schedule (no duplicate whereabouts modal / pin button) */}
      {portalTab === "schedule" && (
        <section className="card lp-schedule-card" aria-label="Diary and Schedule preview">
          <header className="lp-schedule-head">
            <div>
              <h2>Diary &amp; Schedule</h2>
              <p className="small muted lp-schedule-sub">
                Planner, booked meetings, and routines. Click the top-bar location chip anytime to jump straight back to Location.
              </p>
            </div>
            <div className="row tight" style={{ marginTop: 0 }}>
              <button
                type="button"
                className="secondary small"
                onClick={() => setPortalTab("location")}
              >
                Go to Location
              </button>
            </div>
          </header>

          <div className="loc-zone-tabs" role="tablist" aria-label="Diary views">
            {(
              [
                ["meetings", `Meetings (${state.view.today.length})`],
                ["planner", "Planner"],
                ["routines", "Routines"],
              ] as [ScheduleSubTab, string][]
            ).map(([id, label]) => (
              <button
                key={id}
                type="button"
                role="tab"
                aria-selected={scheduleTab === id}
                className={`loc-zone-btn ${scheduleTab === id ? "is-active" : ""}`}
                onClick={() => setScheduleTab(id)}
              >
                {label}
              </button>
            ))}
          </div>

          {scheduleTab === "meetings" && (
            <ul className="plain entries">
              {state.view.today.map((e) => (
                <AgendaEntryRow
                  key={e.id}
                  e={e}
                  onHold={() => handleAction({ kind: "hold", entryId: e.id })}
                  onHandOver={() => handleAction({ kind: "handOver", entryId: e.id })}
                  onCancel={() => handleAction({ kind: "cancel", entryId: e.id })}
                  onReport={() => openReport(e)}
                />
              ))}
            </ul>
          )}

          {scheduleTab === "planner" && (
            <p className="small muted">
              The two-week planner and hourly diary calendar remain here — without the duplicate whereabouts popup.
            </p>
          )}

          {scheduleTab === "routines" && (
            <p className="small muted">
              Recurring staff debriefs, video reviews, press conferences, and your default morning starting venue live here.
            </p>
          )}
        </section>
      )}

      {report && <ReportDialog title={report.title} report={report.report} onClose={() => setReport(null)} />}
    </div>
  );
}
