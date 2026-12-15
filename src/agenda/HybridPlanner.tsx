import { useMemo, useRef, useState } from "react";
import type { AgendaView, EntryView, Kind, Slot } from "./types";
import { PLACE_TITLE, clockOf } from "./types";
import {
  HOURLY_ROWS,
  activityMeta,
  buildDayHourlyCells,
  entryStartMinute,
  exceptionVenueTag,
  slotForMinute,
  venueIconFor,
} from "./plannerHelpers";
import { formatDateRangeLabel, formatShortDayDate } from "./routineHelpers";
import { computeManagerTravelConflicts, formatClockMin } from "./npcScheduleHelpers";

const LEGEND_ITEMS: { kind: Kind | "match" | "recovery"; label: string }[] = [
  { kind: "training", label: "Training" },
  { kind: "match", label: "Match" },
  { kind: "team_meeting", label: "Team" },
  { kind: "club_meeting", label: "Staff" },
  { kind: "board_meeting", label: "Board" },
  { kind: "press_conference", label: "Press" },
  { kind: "travel", label: "Travel" },
  { kind: "recovery", label: "Recovery" },
];

export interface HybridPlannerProps {
  view: AgendaView;
  onBook: (opts: { date: string; slot: Slot; minute?: number; kind?: Kind }) => void;
  onOpen: (e: EntryView) => void;
  /** Optional quick-shift handler (e.g., move a 16:00 entry to 16:30 to clear a travel warning). */
  onShiftEntry?: (entry: EntryView, nextMinute: number) => void;
}

/**
 * Full-season Personal Diary hourly calendar:
 * - Hourly-only view (2-week broad grid removed)
 * - Real date-range navigator, date picker, Today / Week 3+ jumps, and smooth horizontal side-scroll
 * - Idea 1 venue display: primary day venue under each column header, exception-only `@ Venue` micro-tags on off-site slots
 * - Mirrors First Team Squad Schedule across the rolling 2-week horizon; Week 3+ shows confirmed matches, meetings & events only
 */
export default function HybridPlanner({ view, onBook, onOpen, onShiftEntry }: HybridPlannerProps) {
  const n = view.now;
  const allDays = view.week;
  const firstDate = allDays[0]?.date ?? n.date;
  const lastDate = allDays[allDays.length - 1]?.date ?? firstDate;

  const WINDOW_SIZE = 14;
  const maxStart = Math.max(0, allDays.length - 7);
  const [windowStartIdx, setWindowStartIdx] = useState(0);
  const [pickedDate, setPickedDate] = useState<string>(firstDate);
  const scrollRef = useRef<HTMLDivElement | null>(null);

  const clampedStart = Math.min(windowStartIdx, maxStart);
  const allEntries = useMemo(() => [...view.today, ...view.upcoming], [view.today, view.upcoming]);

  const hourlyDays = useMemo(() => {
    const slice = allDays.slice(clampedStart, clampedStart + WINDOW_SIZE);
    return slice.map((day, offset) => ({
      day,
      index: clampedStart + offset,
      cells: buildDayHourlyCells(clampedStart + offset, allDays, allEntries, n.date, n.minute, n.day_over),
      travelWarnings: computeManagerTravelConflicts(day, allEntries),
    }));
  }, [allDays, clampedStart, allEntries, n.date, n.minute, n.day_over]);

  const hasUnplannedVisible = useMemo(
    () => hourlyDays.some(({ day }) => day.planned === false),
    [hourlyDays],
  );

  const jumpToIndex = (nextIdx: number, focusIso?: string) => {
    const safe = Math.max(0, Math.min(maxStart, nextIdx));
    setWindowStartIdx(safe);
    if (focusIso) setPickedDate(focusIso);
    else if (allDays[safe]) setPickedDate(allDays[safe].date);
    if (scrollRef.current) {
      scrollRef.current.scrollTo({ left: 0, behavior: "smooth" });
    }
  };

  const jumpToDate = (iso: string) => {
    if (!iso || allDays.length === 0) return;
    let idx = allDays.findIndex((d) => d.date >= iso);
    if (idx < 0) idx = Math.max(0, allDays.length - 7);
    jumpToIndex(idx, allDays[idx]?.date ?? iso);
  };

  const rangeStart = hourlyDays[0]?.day.date ?? firstDate;
  const rangeEnd = hourlyDays[hourlyDays.length - 1]?.day.date ?? rangeStart;

  return (
    <section className="card planner-card">
      <div className="planner-toolbar">
        <div className="planner-toolbar-left">
          <p className="small muted planner-sub">
            Mirrors the First Team Squad Schedule hour-by-hour, with your board, press, staff, and personal activities taking priority. Click any hour to add a personal exception.
          </p>
          <div className="planner-legend" aria-label="Activity colour legend">
            {LEGEND_ITEMS.map((item) => {
              const m = activityMeta(item.kind);
              return (
                <span key={item.kind} className="planner-legend-item">
                  <span className="planner-legend-dot" style={{ background: m.color }} aria-hidden="true" />
                  <span aria-hidden="true">{m.icon}</span>
                  <span>{item.label}</span>
                </span>
              );
            })}
          </div>
        </div>
      </div>

      <div className="cal-nav-bar" aria-label="Personal diary date navigation">
        <div className="cal-nav-left">
          <div className="cal-nav-group">
            <button
              type="button"
              className="cal-nav-btn"
              disabled={clampedStart <= 0}
              onClick={() => jumpToIndex(clampedStart - 7)}
              aria-label="Previous week"
              title="Back 7 days"
            >
              ‹
            </button>
            <strong className="cal-range-label">{formatDateRangeLabel(rangeStart, rangeEnd)}</strong>
            <button
              type="button"
              className="cal-nav-btn"
              disabled={clampedStart >= maxStart}
              onClick={() => jumpToIndex(clampedStart + 7)}
              aria-label="Next week"
              title="Forward 7 days"
            >
              ›
            </button>
          </div>
          <label className="cal-date-picker-label" title="Jump to any date in the current season">
            <span>Jump to</span>
            <input
              type="date"
              className="cal-date-input"
              aria-label="Jump diary to date"
              min={firstDate}
              max={lastDate}
              value={pickedDate}
              onChange={(e) => jumpToDate(e.target.value)}
            />
          </label>
          <button
            type="button"
            className={`cal-nav-chip ${clampedStart === 0 ? "is-active" : ""}`}
            onClick={() => jumpToIndex(0, firstDate)}
          >
            Today
          </button>
          {allDays.length > 14 && (
            <button
              type="button"
              className={`cal-nav-chip ${clampedStart >= 14 ? "is-active" : ""}`}
              onClick={() => jumpToIndex(14)}
              title="Jump to Week 3+ (confirmed fixtures, meetings & events)"
            >
              Week 3+
            </button>
          )}
        </div>
        <span className="cal-nav-hint">
          1-hour grid with :00 &amp; :30 starts · Travel warnings flag tight cross-venue hops
        </span>
      </div>

      {hasUnplannedVisible && (
        <div className="unplanned-week-banner is-compact" role="status">
          <div className="unplanned-week-copy">
            <strong>Week 3+</strong>
            <span>Showing confirmed matches, meetings &amp; club events only — training is planned 2 weeks ahead in Squad Schedule.</span>
          </div>
        </div>
      )}

      <div className="planner-hourly-wrap cal-scroll-wrap" ref={scrollRef} aria-label="Scrollable personal hourly diary">
        <div
          className="planner-hourly-grid season-diary-grid"
          style={{
            gridTemplateColumns: `64px repeat(${hourlyDays.length}, 194px)`,
          }}
        >
          <div className="ph-corner sticky-time-col">Time</div>
          {hourlyDays.map(({ day }) => {
            const isToday = day.date === n.date;
            const isUnplanned = day.planned === false;
            const fDate = formatShortDayDate(day.date);
            const vKey = day.venue_key ?? (day.matchday ? "stadium" : day.rest_day ? "home" : "training_ground");
            const vLabel = day.venue ?? (day.matchday ? "Matchday Stadium" : day.rest_day ? "Rest Day" : "Training Ground");
            return (
              <div
                key={day.date}
                className={`ph-day-head ${isToday ? "today" : ""} ${day.matchday ? "is-matchday" : ""} ${isUnplanned ? "is-unplanned-head" : ""}`}
              >
                <div className="ph-day-head-top">
                  <span>{fDate.full}</span>
                  {day.matchday ? (
                    <span className="ph-match-tag">⚽ {day.match_label ?? "Matchday"}</span>
                  ) : day.md_tag ? (
                    <span className={`ph-md-tag ${day.rest_day ? "is-rest" : ""}`}>{day.md_tag}</span>
                  ) : null}
                </div>
                <div className={`day-venue-line v-${vKey}`} title={`Primary day location: ${vLabel}`}>
                  <span aria-hidden="true">{venueIconFor(vKey)}</span>
                  <span>{vLabel}</span>
                </div>
              </div>
            );
          })}

          {HOURLY_ROWS.map((hour, rowIdx) => (
            <div key={hour} className="ph-row-group">
              <div className="ph-time-cell sticky-time-col">{clockOf(hour * 60)}</div>
              {hourlyDays.map(({ day, cells, travelWarnings }) => {
                const cell = cells[rowIdx];
                const isUnplanned = day.planned === false;
                const primaryVenueKey = day.venue_key ?? (day.matchday ? "stadium" : day.rest_day ? "home" : "training_ground");
                const koClock = clockOf(day.match_kickoff ?? 15 * 60);
                const squadWarn = cell.squadSession ? travelWarnings.get(`squad:${cell.squadSession.minute}`) : undefined;
                return (
                  <div
                    key={`${day.date}-${hour}`}
                    className={`ph-cell ${cell.isMatchWindow ? "is-match-win" : ""} ${cell.isPast ? "is-past" : ""} ${isUnplanned ? "is-unplanned" : ""}`}
                  >
                    {cell.isMatchStart && (
                      <div
                        className="planner-chip is-match-chip"
                        style={{ borderLeftColor: activityMeta("match").color, background: activityMeta("match").bg }}
                        title={`Kick-off ${koClock} · ${day.venue ?? "Stadium"}`}
                      >
                        <span className="planner-chip-icon" aria-hidden="true">
                          ⚽
                        </span>
                        <span className="planner-chip-title">{day.match_label ? `Match ${day.match_label}` : "Match"}</span>
                        <span className="ph-squad-tag">{koClock}</span>
                      </div>
                    )}

                    {cell.isSquadRestDay && (
                      <div className="ph-rest-day-chip" title="Auto squad rest day (+2MD) — First Team is off">
                        💤 Squad rest day (+2MD)
                      </div>
                    )}

                    {cell.entries.map((e) => {
                      const meta = activityMeta(e.kind);
                      const startMin = entryStartMinute(e);
                      const isHalfHour = startMin % 60 !== 0;
                      const exVenue = exceptionVenueTag(e.place, primaryVenueKey);
                      const fullPlace = PLACE_TITLE[e.place] ?? e.place;
                      const warn = travelWarnings.get(`entry:${e.id}`);
                      return (
                        <div key={e.id} className="ph-entry-wrap">
                          <button
                            type="button"
                            className={`planner-chip k-${e.kind} ${warn ? "has-travel-warn" : ""}`}
                            style={{ borderLeftColor: meta.color, background: meta.bg }}
                            onClick={() => onOpen(e)}
                            title={`${clockOf(startMin)} · ${e.title} · ${fullPlace}${warn ? ` · ⚠️ ${warn.travelMinutes}m travel from ${warn.fromLabel} (arrives ${formatClockMin(warn.arriveMin)})` : ""}`}
                          >
                            <span className="planner-chip-icon" aria-hidden="true">
                              {meta.icon}
                            </span>
                            {isHalfHour && (
                              <span className="ph-time-subtag" data-testid={`half-hour-tag-${e.id}`}>
                                {formatClockMin(startMin)}
                              </span>
                            )}
                            <span className="planner-chip-title">{e.title}</span>
                            {exVenue && <span className="ph-venue-tag">@ {exVenue}</span>}
                          </button>
                          {warn && (
                            <div
                              className="ph-travel-warn"
                              data-testid={`travel-warn-entry-${e.id}`}
                              title={`${warn.travelMinutes}m transit from ${warn.fromLabel} to ${warn.toLabel} — you arrive at ${formatClockMin(warn.arriveMin)} (${warn.lateMinutes}m late).`}
                            >
                              <span>
                                ⚠️ {warn.travelMinutes}m travel · arrives {formatClockMin(warn.arriveMin)}
                              </span>
                              {onShiftEntry && (
                                <button
                                  type="button"
                                  className="ph-shift-btn"
                                  data-testid={`shift-entry-${e.id}`}
                                  onClick={(ev) => {
                                    ev.stopPropagation();
                                    onShiftEntry(e, warn.suggestedStartMin);
                                  }}
                                  title={`Move to ${formatClockMin(warn.suggestedStartMin)} to clear travel warning`}
                                >
                                  → {formatClockMin(warn.suggestedStartMin)}
                                </button>
                              )}
                            </div>
                          )}
                        </div>
                      );
                    })}

                    {cell.squadSession && (
                      <div className="ph-entry-wrap">
                        <button
                          type="button"
                          className={`planner-chip is-squad-follow ${squadWarn ? "has-travel-warn" : ""}`}
                          style={{
                            borderLeftColor: activityMeta(cell.squadSession.kind).color,
                            background: activityMeta(cell.squadSession.kind).bg,
                          }}
                          onClick={() =>
                            onBook({
                              date: day.date,
                              slot: slotForMinute(hour * 60),
                              minute: hour * 60,
                              kind: "office",
                            })
                          }
                          title={`First Team Squad Schedule: ${cell.squadSession.title} (${cell.clock}) · Training ground${cell.squadSession.detail ? ` · ${cell.squadSession.detail}` : ""} — click to add a personal exception`}
                        >
                          <span className="planner-chip-icon" aria-hidden="true">
                            {activityMeta(cell.squadSession.kind).icon}
                          </span>
                          <span className="planner-chip-title">{cell.squadSession.title}</span>
                          <span className="ph-squad-tag" aria-label="First Team">
                            1st
                          </span>
                        </button>
                        {squadWarn && (
                          <div
                            className="ph-travel-warn"
                            title={`${squadWarn.travelMinutes}m transit from ${squadWarn.fromLabel} to ${squadWarn.toLabel} — arrives ${formatClockMin(squadWarn.arriveMin)}.`}
                          >
                            <span>
                              ⚠️ {squadWarn.travelMinutes}m travel · arrives {formatClockMin(squadWarn.arriveMin)}
                            </span>
                          </div>
                        )}
                      </div>
                    )}

                    {cell.squadCoveredByAsst && (
                      <span
                        className="ph-asst-cover"
                        title={`Assistant covers ${cell.squadCoveredByAsst.title} (${cell.clock}) at Training Ground while you are otherwise engaged`}
                      >
                        Asst. covering: {cell.squadCoveredByAsst.title}
                      </span>
                    )}

                    {cell.suggestion && (
                      <button
                        type="button"
                        className="planner-chip is-suggested"
                        style={{
                          borderLeftColor: activityMeta(cell.suggestion.styleKind).color,
                          background: activityMeta(cell.suggestion.styleKind).bg,
                        }}
                        onClick={() =>
                          onBook({
                            date: cell.suggestion!.date,
                            slot: cell.suggestion!.slot,
                            minute: cell.suggestion!.minute,
                            kind: cell.suggestion!.kind,
                          })
                        }
                        title={`${cell.suggestion.title} — ${cell.suggestion.subtitle}`}
                      >
                        <span className="planner-chip-icon" aria-hidden="true">
                          {activityMeta(cell.suggestion.styleKind).icon}
                        </span>
                        <span className="planner-chip-title">{cell.suggestion.title}</span>
                      </button>
                    )}

                    {!cell.isPast &&
                      !cell.isMatchWindow &&
                      cell.entries.length === 0 &&
                      !cell.squadSession &&
                      !cell.isSquadRestDay &&
                      !cell.suggestion && (
                        <div className="ph-slot-add-group">
                          <button
                            type="button"
                            className="ph-slot-add"
                            onClick={() =>
                              onBook({
                                date: day.date,
                                slot: slotForMinute(hour * 60),
                                minute: hour * 60,
                                kind: hour < 15 ? "club_meeting" : "team_meeting",
                              })
                            }
                            aria-label={`Schedule on ${formatShortDayDate(day.date).full} at ${cell.clock}`}
                          >
                            + {cell.clock}
                          </button>
                          <button
                            type="button"
                            className="ph-slot-add ph-slot-add-half"
                            onClick={() =>
                              onBook({
                                date: day.date,
                                slot: slotForMinute(hour * 60 + 30),
                                minute: hour * 60 + 30,
                                kind: hour < 15 ? "club_meeting" : "team_meeting",
                              })
                            }
                            aria-label={`Schedule on ${formatShortDayDate(day.date).full} at ${formatClockMin(hour * 60 + 30)}`}
                            title={`Book with :30 travel buffer (${formatClockMin(hour * 60 + 30)})`}
                          >
                            :30
                          </button>
                        </div>
                      )}
                  </div>
                );
              })}
            </div>
          ))}
        </div>
      </div>
    </section>
  );
}
