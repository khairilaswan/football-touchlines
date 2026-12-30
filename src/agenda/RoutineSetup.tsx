import { useMemo, useState } from "react";
import type { DailyBlocks } from "../types";
import type { AgendaView, Attendance, Cadence, DayStart, Place, Preset, Routine, RoutineCard, Slot, Topic } from "./types";
import { PLACE_TITLE, SLOTS, SLOT_TITLE, clockOf } from "./types";
import {
  ATTENDANCE_OPTIONS,
  CADENCE_OPTIONS,
  DAY_START_TIME_OPTIONS,
  DEFAULT_DAILY_BLOCKS,
  DEFAULT_DAY_START_MINUTE,
  effectiveDayStart,
  formatBlockRange,
  groupRoutineCards,
  resolvePreviewDayStart,
} from "./routineHelpers";

const DAYS = ["Mon", "Tue", "Wed", "Thu", "Fri", "Sat", "Sun"];

interface RoutineSetupProps {
  view: AgendaView;
  onSet: (r: Routine) => void;
  onPreset: (p: Preset) => void;
  onDayStart?: (dayStart: DayStart) => void;
  onStartPlace?: (place: Place | null) => void;
  dailyBlocks?: DailyBlocks;
  onDailyBlocks?: (blocks: DailyBlocks) => void;
}

/** Infer which preset most closely matches the current routine cards. */
function inferPreset(cards: RoutineCard[], presets: [Preset, string, string][]): Preset | null {
  if (cards.length === 0 || presets.length === 0) return null;
  const active = cards.filter((c) => c.routine.on);
  if (active.length === 0) {
    return presets.find(([p]) => p === "off")?.[0] ?? null;
  }
  const meetings = active.filter((c) => c.meeting);
  if (meetings.length > 0 && meetings.every((c) => !c.routine.auto)) {
    return presets.find(([p]) => p === "hands_on")?.[0] ?? null;
  }
  if (active.length <= Math.max(2, Math.floor(cards.length * 0.55))) {
    return presets.find(([p]) => p === "light")?.[0] ?? null;
  }
  return presets.find(([p]) => p === "recommended")?.[0] ?? presets[0]?.[0] ?? null;
}

/**
 * Manager routine setup: compact preset selector, inline daily club blocks +
 * morning start location, and a clean grouped horizontal row matrix.
 */
export default function RoutineSetup({ view, onSet, onPreset, onDayStart, onStartPlace, dailyBlocks }: RoutineSetupProps) {
  const groups = useMemo(() => groupRoutineCards(view.routine_cards), [view.routine_cards]);
  const blocks = dailyBlocks ?? DEFAULT_DAILY_BLOCKS;
  const [selectedPreset, setSelectedPreset] = useState<Preset | null>(null);
  const currentDayStart = effectiveDayStart(view);
  const defaultPlace: Place = view.start_default ?? "training_ground";
  const startPlaces: Place[] =
    view.start_places && view.start_places.length > 0
      ? view.start_places
      : ["training_ground", "office", "academy", "home"];
  const tomorrowPreview =
    view.next_day_start ?? resolvePreviewDayStart(currentDayStart, defaultPlace, view.week?.[1], blocks);
  const [lastCustom, setLastCustom] = useState<{ minute: number; place: Place }>(() =>
    currentDayStart.mode === "custom"
      ? { minute: currentDayStart.minute, place: currentDayStart.place }
      : { minute: DEFAULT_DAY_START_MINUTE, place: defaultPlace },
  );

  const activePreset = selectedPreset ?? inferPreset(view.routine_cards, view.presets);
  const totalActive = view.routine_cards.filter((c) => c.routine.on).length;

  const handlePreset = (p: Preset) => {
    setSelectedPreset(p);
    onPreset(p);
  };

  const handleSet = (r: Routine) => {
    setSelectedPreset(null);
    onSet(r);
  };

  const applyDayStart = (next: DayStart) => {
    if (next.mode === "custom") {
      setLastCustom({ minute: next.minute, place: next.place });
    }
    if (onDayStart) {
      onDayStart(next);
    } else if (onStartPlace) {
      onStartPlace(next.mode === "custom" ? next.place : null);
    }
  };

  return (
    <section className="card routine-setup rmx-shell">
      <div className="rmx-top-head">
        <p className="small muted rmx-intro-copy">
          Routines schedule recurring press duties, staff &amp; squad meetings, board reviews, and training presence four weeks ahead.
          Congested two-match weeks auto-trim non-essential sessions; recruitment boosts to weekly during open transfer windows.
        </p>
        <span className="rmx-active-summary">
          <strong>{totalActive}</strong> / {view.routine_cards.length} active
        </span>
      </div>

      {/* Compact Preset Bar */}
      <div className="rmx-presets" role="group" aria-label="Routine presets">
        {view.presets.map(([p, label, tip]) => {
          const isCurrent = activePreset === p;
          return (
            <button
              key={p}
              type="button"
              aria-pressed={isCurrent}
              className={`rmx-preset ${isCurrent ? "is-active" : ""}`}
              onClick={() => handlePreset(p)}
            >
              <span className="rmx-preset-head">
                <strong>{label}</strong>
                {isCurrent && <span className="rmx-preset-dot">Active</span>}
              </span>
              <span className="rmx-preset-tip">{tip}</span>
            </button>
          );
        })}
      </div>

      {/* Inline Daily Schedule Blocks + Start Location */}
      <div className="rmx-day-strip" aria-label="Professional club daily training routine">
        <div className="rmx-blocks-inline">
          <span className="rmx-strip-kicker">Club day</span>
          <span className="rmx-block-chip">
            <span className="rmx-block-time">{formatBlockRange(blocks.morning_start, blocks.morning_end)}</span>
            <span className="rmx-block-lbl">Morning</span>
          </span>
          <span className="rmx-block-chip is-break">
            <span className="rmx-block-time">{formatBlockRange(blocks.break_start, blocks.break_end)}</span>
            <span className="rmx-block-lbl">Free &amp; easy</span>
          </span>
          <span className="rmx-block-chip">
            <span className="rmx-block-time">{formatBlockRange(blocks.afternoon_start, blocks.afternoon_end)}</span>
            <span className="rmx-block-lbl">Afternoon</span>
          </span>
          <span className="rmx-block-chip is-extra">
            <span className="rmx-block-time">{formatBlockRange(blocks.extra_start, blocks.extra_end)}</span>
            <span className="rmx-block-lbl">Extra hours</span>
          </span>
        </div>

        {(onDayStart || onStartPlace) && (
          <div
            className="rmx-day-start"
            data-tip="By default each morning starts at your first meaningful event (09:00 at the training ground, 09:00 at the stadium on home matchdays, or earlier for booked morning meetings). Stays in the morning on rest days. Takes effect from tomorrow."
          >
            <span className="rmx-strip-kicker">Day start</span>
            <div className="rmx-start-toggle" role="group" aria-label="Day start mode">
              <button
                type="button"
                className={`rmx-start-btn ${currentDayStart.mode === "first_event" ? "is-active" : ""}`}
                aria-pressed={currentDayStart.mode === "first_event"}
                onClick={() => applyDayStart({ mode: "first_event" })}
              >
                First event (auto)
              </button>
              <button
                type="button"
                className={`rmx-start-btn ${currentDayStart.mode === "custom" ? "is-active" : ""}`}
                aria-pressed={currentDayStart.mode === "custom"}
                onClick={() =>
                  applyDayStart({
                    mode: "custom",
                    minute: currentDayStart.mode === "custom" ? currentDayStart.minute : lastCustom.minute,
                    place: currentDayStart.mode === "custom" ? currentDayStart.place : lastCustom.place,
                  })
                }
              >
                Custom
              </button>
            </div>

            {currentDayStart.mode === "first_event" ? (
              <span className="rmx-start-preview" title={tomorrowPreview.reason}>
                Tomorrow: <strong>{tomorrowPreview.clock}</strong> · {PLACE_TITLE[tomorrowPreview.place]}
              </span>
            ) : (
              <div className="rmx-start-custom">
                <select
                  aria-label="Custom day start time"
                  value={currentDayStart.minute}
                  onChange={(e) =>
                    applyDayStart({
                      mode: "custom",
                      minute: Number(e.target.value),
                      place: currentDayStart.place,
                    })
                  }
                >
                  {DAY_START_TIME_OPTIONS.map((m) => (
                    <option key={m} value={m}>
                      {clockOf(m)}
                    </option>
                  ))}
                </select>
                <select
                  aria-label="Custom day start location"
                  value={currentDayStart.place}
                  onChange={(e) =>
                    applyDayStart({
                      mode: "custom",
                      minute: currentDayStart.minute,
                      place: e.target.value as Place,
                    })
                  }
                >
                  {startPlaces.map((p) => (
                    <option key={p} value={p}>
                      {PLACE_TITLE[p]}
                    </option>
                  ))}
                </select>
                <span className="rmx-start-hint">From tomorrow</span>
              </div>
            )}
          </div>
        )}
      </div>

      {/* Grouped Horizontal Row Matrix (no typical week preview strip) */}
      <div className="rmx-sections">
        {groups.map(({ section, cards }) => {
          const activeInGroup = cards.filter((c) => c.routine.on).length;
          return (
            <div key={section.id} className="rmx-section">
              <div className="rmx-section-head">
                <div className="rmx-section-title">
                  <h3>{section.title}</h3>
                  <span className="small muted">{section.subtitle}</span>
                </div>
                <span className="rmx-section-count">
                  {activeInGroup}/{cards.length} active
                </span>
              </div>

              {section.note && <p className="rmx-section-note small">{section.note}</p>}

              <div className="rmx-table" role="region" aria-label={section.title}>
                <div className="rmx-head-row" aria-hidden="true">
                  <span>On</span>
                  <span>Routine</span>
                  <span>Cadence</span>
                  <span>Day &amp; Time</span>
                  <span>Attendance / Cover</span>
                  <span className="rmx-col-right">Next booked</span>
                </div>

                {cards.map((c) => (
                  <RoutineMatrixRow
                    key={c.routine.key ?? c.routine.kind}
                    card={c}
                    blocks={blocks}
                    onSet={handleSet}
                  />
                ))}
              </div>
            </div>
          );
        })}
      </div>
    </section>
  );
}

function RoutineMatrixRow({
  card,
  blocks,
  onSet,
}: {
  card: RoutineCard;
  blocks: DailyBlocks;
  onSet: (r: Routine) => void;
}) {
  const r = card.routine;
  const set = (patch: Partial<Routine>) => onSet({ ...r, ...patch });

  const allowed: Cadence["every"][] =
    card.allowed_cadences && card.allowed_cadences.length > 0 ? card.allowed_cadences : [r.cadence.every];

  const weekday =
    r.cadence.every === "weekly" || r.cadence.every === "weekly_if_quiet" || r.cadence.every === "fortnightly"
      ? r.cadence.weekday
      : null;

  const setOften = (o: Cadence["every"]) => {
    const day = weekday ?? 0;
    const cadence: Cadence =
      o === "weekly" || o === "weekly_if_quiet" || o === "fortnightly" ? { every: o, weekday: day } : { every: o };
    set({ cadence });
  };

  const showSlot = r.cadence.every !== "milestones" && r.cadence.every !== "match_day";
  const slotHours: Record<Slot, string> = {
    morning: `${clockOf(blocks.morning_start)}–${clockOf(blocks.morning_end)}`,
    afternoon: `${clockOf(blocks.afternoon_start)}–${clockOf(blocks.afternoon_end)}`,
    evening: `${clockOf(blocks.extra_start)}–${clockOf(blocks.extra_end)}`,
  };

  const hasExtras =
    r.on &&
    ((card.meeting && r.auto && card.topics.length > 1) ||
      card.supports_auto_trim ||
      card.supports_window_boost);

  return (
    <div className={`rmx-row-wrap ${r.on ? "" : "is-off"}`}>
      <div className="rmx-row">
        {/* Toggle */}
        <div className="rmx-cell-toggle">
          <label
            className="switch"
            data-tip={r.on ? "Switch off: future ones are taken out of the diary" : "Switch on: the next four weeks are booked"}
          >
            <input
              type="checkbox"
              checked={r.on}
              onChange={(e) => set({ on: e.target.checked })}
              aria-label={`${card.title} enabled`}
            />
          </label>
        </div>

        {/* Routine Title & concise blurb */}
        <div className="rmx-cell-title">
          <div className="rmx-title-line">
            <strong className="rmx-name">{card.title}</strong>
            {card.window_boost_active && r.on && <span className="rmx-inline-flag is-accent">Window boost</span>}
            {card.trimmed_note && r.on && r.auto_trim && <span className="rmx-inline-flag is-warn">{card.trimmed_note}</span>}
          </div>
          <span className="rmx-blurb">{card.blurb}</span>
        </div>

        {/* Cadence */}
        <div className="rmx-cell-ctrl">
          {allowed.length > 1 ? (
            <select
              className="rmx-select"
              aria-label={`${card.title} cadence`}
              disabled={!r.on}
              value={r.cadence.every}
              onChange={(e) => setOften(e.target.value as Cadence["every"])}
              title={CADENCE_OPTIONS[r.cadence.every]?.tip}
            >
              {allowed.map((o) => (
                <option key={o} value={o}>
                  {CADENCE_OPTIONS[o].label}
                </option>
              ))}
            </select>
          ) : (
            <span className="rmx-static-val" title={CADENCE_OPTIONS[r.cadence.every]?.tip}>
              {CADENCE_OPTIONS[r.cadence.every]?.label ?? r.cadence.every}
            </span>
          )}
        </div>

        {/* Day & Time Slot */}
        <div className="rmx-cell-ctrl rmx-dual-ctrl">
          {weekday !== null && (
            <select
              className="rmx-select rmx-select-day"
              aria-label={`${card.title} weekday`}
              disabled={!r.on}
              value={weekday}
              onChange={(e) =>
                set({
                  cadence: {
                    every: r.cadence.every as "weekly" | "weekly_if_quiet" | "fortnightly",
                    weekday: Number(e.target.value),
                  },
                })
              }
            >
              {DAYS.map((d, i) => (
                <option key={d} value={i}>
                  {d}
                </option>
              ))}
            </select>
          )}
          {showSlot ? (
            <select
              className="rmx-select"
              aria-label={`${card.title} time slot`}
              disabled={!r.on}
              value={r.slot}
              onChange={(e) => set({ slot: e.target.value as Slot })}
              title={slotHours[r.slot]}
            >
              {SLOTS.map((s) => (
                <option key={s} value={s}>
                  {SLOT_TITLE[s]}
                </option>
              ))}
            </select>
          ) : (
            <span className="rmx-static-val muted">Auto</span>
          )}
        </div>

        {/* Attendance / If busy */}
        <div className="rmx-cell-ctrl">
          {card.supports_attendance ? (
            <select
              className="rmx-select"
              aria-label={`${card.title} attendance`}
              disabled={!r.on}
              value={r.attendance ?? "always"}
              onChange={(e) => {
                const att = e.target.value as Attendance;
                set({ attendance: att, auto: att !== "always" });
              }}
            >
              {ATTENDANCE_OPTIONS.map(([att, label]) => (
                <option key={att} value={att}>
                  {label}
                </option>
              ))}
            </select>
          ) : card.meeting ? (
            <select
              className="rmx-select"
              aria-label={`${card.title} if busy`}
              disabled={!r.on}
              value={r.auto ? "cover" : "miss"}
              onChange={(e) => set({ auto: e.target.value === "cover" })}
            >
              <option value="cover">{card.chair ?? "Staff"} covers if busy</option>
              <option value="miss">Missed if busy</option>
            </select>
          ) : (
            <span className="rmx-static-val muted">Personal presence</span>
          )}
        </div>

        {/* Next booked */}
        <div className="rmx-cell-next">
          {!r.on ? (
            <span className="muted">Off</span>
          ) : card.next.length > 0 ? (
            <span className="rmx-next-val" title={card.next.join(" · ")}>
              {card.next[0]}
              {card.next.length > 1 && <span className="muted"> +{card.next.length - 1}</span>}
            </span>
          ) : (
            <span className="muted">None in 4 wks</span>
          )}
        </div>
      </div>

      {/* Slim inline options sub-bar for auto-trim, window boost, or delegate focus */}
      {hasExtras && (
        <div className="rmx-subbar">
          {card.meeting && r.auto && card.topics.length > 1 && (
            <label className="rmx-sub-select">
              <span>Delegate focus</span>
              <select
                aria-label={`${card.title} delegate focus`}
                value={r.topic ?? ""}
                onChange={(e) => set({ topic: (e.target.value || null) as Topic | null })}
              >
                <option value="">Whatever fits at the time</option>
                {card.topics.map(([t, label, tip]) => (
                  <option key={t} value={t} title={tip}>
                    {label}
                  </option>
                ))}
              </select>
            </label>
          )}

          {card.supports_auto_trim && (
            <label className="check rmx-sub-check" data-tip="Automatically skip or merge this session during weeks with 2+ fixtures">
              <input
                type="checkbox"
                checked={Boolean(r.auto_trim)}
                onChange={(e) => set({ auto_trim: e.target.checked })}
                aria-label={`${card.title} auto-trim in congested weeks`}
              />
              Auto-trim in 2+ match weeks
            </label>
          )}

          {card.supports_window_boost && (
            <label className="check rmx-sub-check" data-tip="Automatically switch to weekly meetings whenever a transfer window is open">
              <input
                type="checkbox"
                checked={Boolean(r.window_boost)}
                onChange={(e) => set({ window_boost: e.target.checked })}
                aria-label={`${card.title} boost weekly in transfer windows`}
              />
              Weekly while transfer window is open
            </label>
          )}
        </div>
      )}
    </div>
  );
}
