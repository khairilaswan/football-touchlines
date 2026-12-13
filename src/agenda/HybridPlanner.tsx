import { useMemo, useState } from "react";
import { niceDate } from "../api";
import type { AgendaView, EntryView, Kind, Slot } from "./types";
import { SLOTS, SLOT_TITLE, clockOf } from "./types";
import {
  HOURLY_ROWS,
  activityMeta,
  buildDayHourlyCells,
  clubSuggestionsForDay,
  entriesInCell,
  entryStartMinute,
  slotForMinute,
  squadHoursInSlot,
  suggestNextFreeMinute,
} from "./plannerHelpers";

export type PlannerMode = "grid" | "hourly";

const SLOT_RANGE: Record<Slot, string> = {
  morning: "08:00–12:00",
  afternoon: "12:00–18:00",
  evening: "18:00–22:00",
};

const LEGEND_ITEMS: { kind: Kind | "match" | "recovery"; label: string }[] = [
  { kind: "training", label: "Training" },
  { kind: "match", label: "Match" },
  { kind: "team_meeting", label: "Team" },
  { kind: "club_meeting", label: "Staff" },
  { kind: "press_conference", label: "Press" },
  { kind: "travel", label: "Travel" },
  { kind: "recovery", label: "Recovery" },
];

export interface HybridPlannerProps {
  view: AgendaView;
  onBook: (opts: { date: string; slot: Slot; minute?: number; kind?: Kind }) => void;
  onOpen: (e: EntryView) => void;
}

export default function HybridPlanner({ view, onBook, onOpen }: HybridPlannerProps) {
  const [mode, setMode] = useState<PlannerMode>("grid");
  const [weekPage, setWeekPage] = useState<0 | 1>(0);
  const [focusDate, setFocusDate] = useState<string | null>(null);

  const n = view.now;
  const allEntries = useMemo(() => [...view.today, ...view.upcoming], [view.today, view.upcoming]);

  const hourlyDays = useMemo(() => {
    const start = weekPage * 7;
    return view.week.slice(start, start + 7).map((day, offset) => ({
      day,
      index: start + offset,
      cells: buildDayHourlyCells(start + offset, view.week, allEntries, n.date, n.minute, n.day_over),
    }));
  }, [view.week, weekPage, allEntries, n.date, n.minute, n.day_over]);

  const jumpToHourlyDay = (dayIdx: number, isoDate: string) => {
    setWeekPage(dayIdx >= 7 ? 1 : 0);
    setFocusDate(isoDate);
    setMode("hourly");
  };

  return (
    <section className="card planner-card">
      <div className="planner-toolbar">
        <div className="planner-toolbar-left">
          <p className="small muted planner-sub">
            {mode === "grid"
              ? "Your diary mirrors the First Team Squad Schedule by default; board, press, staff, and personal activities take priority. Click any date for the hourly view."
              : "Mirrors the First Team Squad Schedule hour-by-hour, with your board, press, staff, and personal activities taking priority. Click any hour to add a personal exception."}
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

        <div className="planner-toolbar-right">
          {mode === "hourly" && view.week.length > 7 && (
            <div className="planner-seg" role="group" aria-label="Week selector">
              <button
                type="button"
                className={`planner-seg-btn ${weekPage === 0 ? "is-active" : ""}`}
                aria-pressed={weekPage === 0}
                onClick={() => setWeekPage(0)}
              >
                Week 1
              </button>
              <button
                type="button"
                className={`planner-seg-btn ${weekPage === 1 ? "is-active" : ""}`}
                aria-pressed={weekPage === 1}
                onClick={() => setWeekPage(1)}
              >
                Week 2
              </button>
            </div>
          )}
          <div className="planner-seg" role="group" aria-label="Planner view mode">
            <button
              type="button"
              className={`planner-seg-btn ${mode === "grid" ? "is-active" : ""}`}
              aria-pressed={mode === "grid"}
              onClick={() => setMode("grid")}
            >
              2-Week Grid
            </button>
            <button
              type="button"
              className={`planner-seg-btn ${mode === "hourly" ? "is-active" : ""}`}
              aria-pressed={mode === "hourly"}
              onClick={() => setMode("hourly")}
            >
              Hourly Week
            </button>
          </div>
        </div>
      </div>

      {mode === "grid" ? (
        <div className="planner planner-hybrid">
          <div className="planner-head">Day</div>
          {SLOTS.map((s) => (
            <div key={s} className="planner-head">
              {SLOT_TITLE[s]} <span className="planner-head-range">{SLOT_RANGE[s]}</span>
            </div>
          ))}

          {view.week.map((day, dayIdx) => {
            const isToday = day.date === n.date;
            const gone = isToday ? (n.day_over ? 3 : SLOTS.indexOf(n.slot)) : 0;
            const suggestions = clubSuggestionsForDay(dayIdx, view.week, allEntries);

            return (
              <div key={day.date} className="planner-row-group">
                <button
                  type="button"
                  className={`planner-day planner-day-btn ${isToday ? "today" : ""} ${day.matchday ? "is-matchday" : ""}`}
                  onClick={() => jumpToHourlyDay(dayIdx, day.date)}
                  title="Open hourly schedule for this day"
                >
                  <span>{niceDate(day.date, false)}</span>
                  <span className="row tight" style={{ gap: 4 }}>
                    {!day.matchday && day.md_tag && (
                      <span className={`planner-day-md ${day.rest_day ? "is-rest" : ""}`}>{day.md_tag}</span>
                    )}
                    {day.matchday && <span className="planner-day-badge">⚽</span>}
                  </span>
                </button>

                {SLOTS.map((s, slotIdx) => {
                  const label = day.slots[slotIdx];
                  const cellEntries = entriesInCell(day.date, s, allEntries);
                  const cellSuggestions = suggestions.filter((sg) => sg.slot === s);
                  const { following: squadFollowing, covered: squadCovered } = squadHoursInSlot(day, s, allEntries);
                  const isRestMorning = Boolean(day.rest_day && s === "morning" && cellEntries.length === 0);
                  const isPastSlot = slotIdx < gone;
                  const isMatch = label === "Match";
                  const nextFree = !isPastSlot && !isMatch ? suggestNextFreeMinute(day.date, s, allEntries, 60) : null;

                  if (isMatch && cellEntries.length === 0) {
                    const mm = activityMeta("match");
                    return (
                      <div
                        key={s}
                        className="planner-slot-cell is-match"
                        style={{ borderLeftColor: mm.color, background: mm.bg }}
                      >
                        <span className="planner-chip-icon" aria-hidden="true">
                          {mm.icon}
                        </span>
                        <span className="planner-chip-title">Match</span>
                      </div>
                    );
                  }

                  if (isPastSlot && cellEntries.length === 0 && squadFollowing.length === 0 && !isRestMorning) {
                    return <div key={s} className="planner-slot-cell is-past" />;
                  }

                  const hasItems =
                    cellEntries.length > 0 ||
                    squadFollowing.length > 0 ||
                    cellSuggestions.length > 0 ||
                    isRestMorning ||
                    isMatch;

                  return (
                    <div key={s} className={`planner-slot-cell ${hasItems ? "has-items" : "is-empty"}`}>
                      {isMatch && (
                        <div
                          className="planner-chip is-match-chip"
                          style={{ borderLeftColor: activityMeta("match").color, background: activityMeta("match").bg }}
                        >
                          <span className="planner-chip-icon" aria-hidden="true">
                            ⚽
                          </span>
                          <span className="planner-chip-title">Match</span>
                        </div>
                      )}

                      {isRestMorning && (
                        <div className="ph-rest-day-chip" title="Auto squad rest day (+2MD) — First Team is off">
                          💤 Squad rest day (+2MD)
                        </div>
                      )}

                      {cellEntries.map((e) => {
                        const meta = activityMeta(e.kind);
                        const startClock = clockOf(entryStartMinute(e));
                        return (
                          <button
                            key={e.id}
                            type="button"
                            className={`planner-chip k-${e.kind}`}
                            style={{ borderLeftColor: meta.color, background: meta.bg }}
                            onClick={() => onOpen(e)}
                            data-tip={e.outcome ?? (e.invitee_names.length > 0 ? e.invitee_names.slice(0, 8).join(", ") : `${e.title} at ${startClock}`)}
                          >
                            <span className="planner-chip-time">{startClock}</span>
                            <span className="planner-chip-icon" aria-hidden="true">
                              {meta.icon}
                            </span>
                            <span className="planner-chip-title">{e.title}</span>
                            {e.routine && <i className="routine-dot" title="Routine activity" />}
                          </button>
                        );
                      })}

                      {squadFollowing.map((sq) => {
                        const meta = activityMeta(sq.kind);
                        return (
                          <button
                            key={`sq-${day.date}-${sq.minute}-${sq.title}`}
                            type="button"
                            className="planner-chip is-squad-follow"
                            style={{ borderLeftColor: meta.color, background: meta.bg }}
                            onClick={() =>
                              onBook({
                                date: day.date,
                                slot: s,
                                minute: sq.minute,
                                kind: "office",
                              })
                            }
                            title={`First Team Squad Schedule: ${sq.title} (${clockOf(sq.minute)})${sq.detail ? ` · ${sq.detail}` : ""}. Click to book a personal exception at this hour.`}
                          >
                            <span className="planner-chip-time">{clockOf(sq.minute)}</span>
                            <span className="planner-chip-icon" aria-hidden="true">
                              {meta.icon}
                            </span>
                            <span className="planner-chip-title">{sq.title}</span>
                            <span className="planner-chip-tag is-squad">1st Team</span>
                          </button>
                        );
                      })}

                      {squadCovered.length > 0 && (
                        <span
                          className="ph-asst-cover"
                          title={`Assistant covers ${squadCovered.map((x) => `${x.title} (${clockOf(x.minute)})`).join(", ")} while you have another commitment`}
                        >
                          Asst. covering: {squadCovered.map((x) => x.title).join(", ")}
                        </span>
                      )}

                      {cellSuggestions.map((sg) => {
                        const meta = activityMeta(sg.styleKind);
                        return (
                          <button
                            key={`${sg.date}-${sg.minute}-${sg.title}`}
                            type="button"
                            className="planner-chip is-suggested"
                            style={{ borderLeftColor: meta.color, background: meta.bg }}
                            onClick={() => onBook({ date: sg.date, slot: sg.slot, minute: sg.minute, kind: sg.kind })}
                            title={`${sg.title} (${clockOf(sg.minute)}) — ${sg.subtitle}`}
                          >
                            <span className="planner-chip-time">{clockOf(sg.minute)}</span>
                            <span className="planner-chip-icon" aria-hidden="true">
                              {meta.icon}
                            </span>
                            <span className="planner-chip-title">{sg.title}</span>
                            <span className="planner-chip-tag">Attend</span>
                          </button>
                        );
                      })}

                      {nextFree !== null && (
                        <button
                          type="button"
                          className={`planner-add-btn ${hasItems ? "is-compact" : ""}`}
                          onClick={() =>
                            onBook({
                              date: day.date,
                              slot: s,
                              minute: nextFree,
                              kind: cellEntries.some((e) => e.kind === "training") || squadFollowing.length > 0 ? "team_meeting" : "training",
                            })
                          }
                          aria-label={`Book ${niceDate(day.date, false)} ${SLOT_TITLE[s].toLowerCase()} at ${clockOf(nextFree)}`}
                          title={`Schedule at ${clockOf(nextFree)}`}
                        >
                          {hasItems ? `+ ${clockOf(nextFree)}` : "+"}
                        </button>
                      )}
                    </div>
                  );
                })}
              </div>
            );
          })}
        </div>
      ) : (
        <div className="planner-hourly-wrap">
          <div className="planner-hourly-grid">
            <div className="ph-corner">Time</div>
            {hourlyDays.map(({ day }) => {
              const isToday = day.date === n.date;
              const isFocused = focusDate === day.date;
              return (
                <div
                  key={day.date}
                  className={`ph-day-head ${isToday ? "today" : ""} ${isFocused ? "is-focused" : ""}`}
                >
                  <span>{niceDate(day.date, false)}</span>
                  {day.matchday ? (
                    <span className="ph-match-tag">⚽ Matchday</span>
                  ) : day.md_tag ? (
                    <span className={`ph-md-tag ${day.rest_day ? "is-rest" : ""}`}>{day.md_tag}</span>
                  ) : null}
                </div>
              );
            })}

            {HOURLY_ROWS.map((hour, rowIdx) => (
              <div key={hour} className="ph-row-group">
                <div className="ph-time-cell">{clockOf(hour * 60)}</div>
                {hourlyDays.map(({ day, cells }) => {
                  const cell = cells[rowIdx];
                  const isFocused = focusDate === day.date;
                  return (
                    <div
                      key={`${day.date}-${hour}`}
                      className={`ph-cell ${cell.isMatchWindow ? "is-match-win" : ""} ${cell.isPast ? "is-past" : ""} ${isFocused ? "is-focused" : ""}`}
                    >
                      {cell.isMatchStart && (
                        <div
                          className="planner-chip is-match-chip"
                          style={{ borderLeftColor: activityMeta("match").color, background: activityMeta("match").bg }}
                        >
                          <span className="planner-chip-icon" aria-hidden="true">
                            ⚽
                          </span>
                          <span className="planner-chip-title">Match</span>
                        </div>
                      )}

                      {cell.isSquadRestDay && (
                        <div className="ph-rest-day-chip" title="Auto squad rest day (+2MD) — First Team is off">
                          💤 Squad rest day (+2MD)
                        </div>
                      )}

                      {cell.entries.map((e) => {
                        const meta = activityMeta(e.kind);
                        return (
                          <button
                            key={e.id}
                            type="button"
                            className={`planner-chip k-${e.kind}`}
                            style={{ borderLeftColor: meta.color, background: meta.bg }}
                            onClick={() => onOpen(e)}
                            title={`${clockOf(entryStartMinute(e))} · ${e.title}`}
                          >
                            <span className="planner-chip-icon" aria-hidden="true">
                              {meta.icon}
                            </span>
                            <span className="planner-chip-title">{e.title}</span>
                          </button>
                        );
                      })}

                      {cell.squadSession && (
                        <button
                          type="button"
                          className="planner-chip is-squad-follow"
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
                          title={`First Team Squad Schedule: ${cell.squadSession.title} (${cell.clock})${cell.squadSession.detail ? ` · ${cell.squadSession.detail}` : ""} — click to add a personal exception at this hour`}
                        >
                          <span className="planner-chip-icon" aria-hidden="true">
                            {activityMeta(cell.squadSession.kind).icon}
                          </span>
                          <span className="planner-chip-title">{cell.squadSession.title}</span>
                          <span className="ph-squad-tag" aria-label="First Team">1st</span>
                        </button>
                      )}

                      {cell.squadCoveredByAsst && (
                        <span
                          className="ph-asst-cover"
                          title={`Assistant covers ${cell.squadCoveredByAsst.title} (${cell.clock}) while you are otherwise engaged`}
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
                          <button
                            type="button"
                            className="ph-slot-add"
                            onClick={() =>
                              onBook({
                                date: day.date,
                                slot: slotForMinute(hour * 60),
                                minute: hour * 60,
                                kind: hour < 15 ? "training" : "team_meeting",
                              })
                            }
                            aria-label={`Schedule on ${niceDate(day.date, false)} at ${cell.clock}`}
                          >
                            + {cell.clock}
                          </button>
                        )}
                    </div>
                  );
                })}
              </div>
            ))}
          </div>
        </div>
      )}
    </section>
  );
}
