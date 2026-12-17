import { useEffect, useMemo, useState } from "react";
import type { EntryView } from "./types";
import { PLACE_TITLE, SLOT_TITLE, clockOf } from "./types";
import { MeetingReport } from "./MeetingReport";
import {
  type MeetingCategory,
  filterMeetings,
  formatMeetingDate,
  groupUpcomingMeetings,
  meetingCategoryLabel,
  meetingCategoryOf,
} from "./meetingsHelpers";

interface MeetingsBoardProps {
  todayDate: string;
  upcoming: EntryView[];
  recent: EntryView[];
  onHold?: (entry: EntryView) => void;
  onHandOver?: (entry: EntryView) => void;
  onCancel?: (entry: EntryView) => void;
  onAuto?: (entry: EntryView, auto: boolean) => void;
  onBookNew?: (urgent?: boolean) => void;
}

const CATEGORIES: [MeetingCategory, string][] = [
  ["all", "All"],
  ["press", "Press"],
  ["staff", "Staff"],
  ["squad", "Squad"],
  ["board", "Board"],
];

function entryTimeLabel(e: EntryView): string {
  return e.minute != null ? clockOf(e.minute) : SLOT_TITLE[e.slot];
}

/**
 * 65/35 Master–Detail Meetings Workspace:
 * Left: compact date-grouped list with Upcoming / Past & Reports toggle,
 * category filters, hide-routine toggle, and instant search.
 * Right: sticky inspector showing full invitees, agenda/topics, controls,
 * and inline post-meeting reports.
 */
export default function MeetingsBoard({
  todayDate,
  upcoming,
  recent,
  onHold,
  onHandOver,
  onCancel,
  onAuto,
  onBookNew,
}: MeetingsBoardProps) {
  const [scope, setScope] = useState<"upcoming" | "past">("upcoming");
  const [category, setCategory] = useState<MeetingCategory>("all");
  const [specialOnly, setSpecialOnly] = useState(false);
  const [hideRoutine, setHideRoutine] = useState(false);
  const [query, setQuery] = useState("");
  const [selectedId, setSelectedId] = useState<number | null>(null);

  const sourceList = scope === "upcoming" ? upcoming : recent;

  const filtered = useMemo(
    () => filterMeetings(sourceList, { category, specialOnly, hideRoutine, query }),
    [sourceList, category, specialOnly, hideRoutine, query],
  );

  const groupedUpcoming = useMemo(
    () => (scope === "upcoming" ? groupUpcomingMeetings(filtered, todayDate) : []),
    [scope, filtered, todayDate],
  );

  // Keep selected entry synced with visible list
  useEffect(() => {
    if (filtered.length === 0) {
      setSelectedId(null);
      return;
    }
    if (selectedId === null || !filtered.some((e) => e.id === selectedId)) {
      setSelectedId(filtered[0].id);
    }
  }, [filtered, selectedId]);

  const selected = useMemo(
    () => filtered.find((e) => e.id === selectedId) ?? filtered[0] ?? null,
    [filtered, selectedId],
  );

  const canHoldNow = (e: EntryView) =>
    e.status === "planned" && e.date === todayDate && e.topics.length > 0 && Boolean(onHold);

  const renderRow = (e: EntryView) => {
    const cat = meetingCategoryOf(e.kind);
    const active = selected?.id === e.id;
    const isPast = scope === "past";
    const peoplePreview =
      e.invitee_names.length <= 2
        ? e.invitee_names.join(", ")
        : `${e.invitee_names.slice(0, 2).join(", ")} +${e.invitee_names.length - 2}`;

    return (
      <button
        key={e.id}
        type="button"
        className={`mtb-row ${active ? "is-selected" : ""} ${e.status === "missed" ? "is-missed" : ""}`}
        onClick={() => setSelectedId(e.id)}
      >
        <div className="mtb-row-when">
          <span className="mtb-row-time">{entryTimeLabel(e)}</span>
          <span className="mtb-row-date">{formatMeetingDate(e.date)}</span>
        </div>

        <div className="mtb-row-main">
          <div className="mtb-row-title-line">
            <strong className="mtb-row-title">{e.title}</strong>
            {e.urgent && <span className="mtb-flag is-urgent">Urgent</span>}
            {!e.routine && !e.urgent && <span className="mtb-flag is-special">Special</span>}
          </div>
          <div className="mtb-row-sub">
            <span>{PLACE_TITLE[e.place] ?? e.place}</span>
            {peoplePreview && (
              <>
                <span aria-hidden="true">·</span>
                <span className="mtb-row-people">{peoplePreview}</span>
              </>
            )}
          </div>
        </div>

        <div className="mtb-row-meta">
          <span className={`mtb-cat is-${cat}`}>{meetingCategoryLabel(cat)}</span>
          {!isPast && e.auto && <span className="mtb-cover-note">Asst. cover</span>}
          {isPast && (
            <span className={`mtb-status is-${e.status}`}>
              {e.status === "done" ? (e.report ? "Report" : "Held") : e.status === "missed" ? "Missed" : "Cancelled"}
            </span>
          )}
        </div>
      </button>
    );
  };

  return (
    <div className="mtb-shell">
      {/* Compact Toolbar */}
      <div className="mtb-toolbar">
        <div className="mtb-toolbar-left">
          <div className="mtb-seg" role="tablist" aria-label="Meeting scope">
            <button
              type="button"
              role="tab"
              aria-selected={scope === "upcoming"}
              className={`mtb-seg-btn ${scope === "upcoming" ? "is-active" : ""}`}
              onClick={() => setScope("upcoming")}
            >
              Upcoming <span className="mtb-seg-num">{upcoming.length}</span>
            </button>
            <button
              type="button"
              role="tab"
              aria-selected={scope === "past"}
              className={`mtb-seg-btn ${scope === "past" ? "is-active" : ""}`}
              onClick={() => setScope("past")}
            >
              Past &amp; Reports <span className="mtb-seg-num">{recent.length}</span>
            </button>
          </div>

          <div className="mtb-cats" role="group" aria-label="Filter by meeting type">
            {CATEGORIES.map(([id, label]) => (
              <button
                key={id}
                type="button"
                className={`mtb-cat-btn ${category === id && !specialOnly ? "is-active" : ""}`}
                onClick={() => {
                  setCategory(id);
                  setSpecialOnly(false);
                }}
              >
                {label}
              </button>
            ))}
            <button
              type="button"
              className={`mtb-cat-btn ${specialOnly ? "is-active" : ""}`}
              onClick={() => setSpecialOnly((v) => !v)}
              title="Show non-routine or urgent meetings only"
            >
              Special only
            </button>
          </div>
        </div>

        <div className="mtb-toolbar-right">
          <label className="check mtb-hide-routine">
            <input
              type="checkbox"
              checked={hideRoutine}
              onChange={(e) => setHideRoutine(e.target.checked)}
            />
            Hide routine
          </label>
          <input
            type="search"
            className="mtb-search"
            placeholder="Search title, venue, attendee…"
            value={query}
            onChange={(e) => setQuery(e.target.value)}
            aria-label="Search meetings"
          />
        </div>
      </div>

      {/* 65 / 35 Master–Detail Split */}
      <div className="mtb-split">
        {/* Master List (65%) */}
        <section className="card mtb-master" aria-label={scope === "upcoming" ? "Upcoming meetings" : "Past meetings"}>
          {filtered.length === 0 ? (
            <div className="mtb-empty">
              <p className="muted small">
                {sourceList.length === 0
                  ? scope === "upcoming"
                    ? "No upcoming meetings booked."
                    : "No recent meetings recorded yet."
                  : "No meetings match the current filters."}
              </p>
              {sourceList.length === 0 && scope === "upcoming" && onBookNew && (
                <button type="button" className="secondary small" onClick={() => onBookNew(false)}>
                  Schedule a meeting…
                </button>
              )}
            </div>
          ) : scope === "upcoming" ? (
            <div className="mtb-groups">
              {groupedUpcoming.map((group) => (
                <div key={group.key} className="mtb-group">
                  <div className="mtb-group-head">
                    <span>{group.label}</span>
                    <span className="mtb-group-count">{group.items.length}</span>
                  </div>
                  <div className="mtb-list">{group.items.map(renderRow)}</div>
                </div>
              ))}
            </div>
          ) : (
            <div className="mtb-groups">
              <div className="mtb-group">
                <div className="mtb-group-head">
                  <span>Recent meetings &amp; reports</span>
                  <span className="mtb-group-count">{filtered.length}</span>
                </div>
                <div className="mtb-list">{filtered.map(renderRow)}</div>
              </div>
            </div>
          )}
        </section>

        {/* Detail Inspector (35%) */}
        <aside className="card mtb-detail" aria-label="Meeting details">
          {!selected ? (
            <div className="mtb-detail-empty">
              <p className="muted small">Select a meeting on the left to inspect its agenda, attendees, and delegation options.</p>
            </div>
          ) : (
            <div className="mtb-detail-body">
              <div className="mtb-detail-top">
                <div className="mtb-detail-kicker">
                  <span className={`mtb-cat is-${meetingCategoryOf(selected.kind)}`}>
                    {meetingCategoryLabel(meetingCategoryOf(selected.kind))}
                  </span>
                  <span className="muted">·</span>
                  <span>{selected.routine ? "Routine" : selected.urgent ? "Urgent" : "Special"}</span>
                  {selected.status !== "planned" && (
                    <>
                      <span className="muted">·</span>
                      <span className={`mtb-status is-${selected.status}`}>
                        {selected.status === "done" ? "Completed" : selected.status === "missed" ? "Missed" : "Cancelled"}
                      </span>
                    </>
                  )}
                </div>

                <h3 className="mtb-detail-title">{selected.title}</h3>

                <dl className="mtb-facts">
                  <dt>When</dt>
                  <dd className="mtb-mono">
                    {formatMeetingDate(selected.date)} · {entryTimeLabel(selected)}
                  </dd>
                  <dt>Venue</dt>
                  <dd>{PLACE_TITLE[selected.place] ?? selected.place}</dd>
                  {selected.invitee_names.length > 0 && (
                    <>
                      <dt>Attendees</dt>
                      <dd>
                        {selected.invitee_names.length <= 6
                          ? selected.invitee_names.join(", ")
                          : `${selected.invitee_names.slice(0, 6).join(", ")} and ${selected.invitee_names.length - 6} more`}
                      </dd>
                    </>
                  )}
                </dl>
              </div>

              {/* Upcoming controls & topics */}
              {selected.status === "planned" && (
                <>
                  {selected.topics.length > 0 && (
                    <div className="mtb-detail-sec">
                      <h4>Agenda topics</h4>
                      <ul className="mtb-topic-list">
                        {selected.topics.map(([key, label, blurb]) => (
                          <li key={key}>
                            <strong>{label}</strong>
                            {blurb && <span className="muted"> — {blurb}</span>}
                          </li>
                        ))}
                      </ul>
                    </div>
                  )}

                  {onAuto && (
                    <div className="mtb-detail-sec mtb-cover-box">
                      <label className="check">
                        <input
                          type="checkbox"
                          checked={selected.auto}
                          onChange={(e) => onAuto(selected, e.target.checked)}
                        />
                        <span>Let assistant / staff hold it if I&apos;m busy</span>
                      </label>
                      <p className="small muted">
                        {selected.auto
                          ? "If you don't attend in person, staff will run the session and send you a report."
                          : "Nobody will cover for you — skipping it marks the meeting as missed."}
                      </p>
                    </div>
                  )}

                  <div className="mtb-detail-actions">
                    {canHoldNow(selected) && (
                      <button type="button" onClick={() => onHold?.(selected)}>
                        {selected.kind === "press_conference" ? "Hold press conference" : "Start meeting"}
                      </button>
                    )}
                    {selected.date === todayDate && onHandOver && (
                      <button type="button" className="secondary" onClick={() => onHandOver(selected)}>
                        Hand over to staff
                      </button>
                    )}
                    {onCancel && (
                      <button type="button" className="secondary" onClick={() => onCancel(selected)}>
                        Call off
                      </button>
                    )}
                  </div>
                </>
              )}

              {/* Completed / Missed Outcome & Inline Report */}
              {selected.status !== "planned" && (
                <div className="mtb-detail-sec">
                  {selected.outcome && <p className="mtb-outcome">{selected.outcome}</p>}
                  {selected.report ? (
                    <div className="mtb-inline-report">
                      <MeetingReport report={selected.report} />
                    </div>
                  ) : (
                    !selected.outcome && <p className="small muted">No detailed meeting report recorded.</p>
                  )}
                </div>
              )}
            </div>
          )}
        </aside>
      </div>
    </div>
  );
}
