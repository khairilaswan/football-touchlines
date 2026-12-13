import type { DailyBlocks } from "../types";
import type { AgendaView, Attendance, Cadence, Place, Preset, Routine, RoutineCard, Slot, Topic } from "./types";
import { PLACE_TITLE, SLOTS, SLOT_TITLE, clockOf } from "./types";
import {
  ATTENDANCE_OPTIONS,
  CADENCE_OPTIONS,
  DEFAULT_DAILY_BLOCKS,
  formatBlockRange,
  groupRoutineCards,
} from "./routineHelpers";

const DAYS = ["Mon", "Tue", "Wed", "Thu", "Fri", "Sat", "Sun"];

interface RoutineSetupProps {
  view: AgendaView;
  onSet: (r: Routine) => void;
  onPreset: (p: Preset) => void;
  onStartPlace?: (place: Place | null) => void;
  dailyBlocks?: DailyBlocks;
  onDailyBlocks?: (blocks: DailyBlocks) => void;
}

/**
 * Manager routine setup: quick presets at the top, then structured sections for
 * Press Conferences & Media, Staff Meetings, Squad Meetings, Boardroom, and
 * Training Ground Visits (with professional-club daily time blocks).
 */
export default function RoutineSetup({ view, onSet, onPreset, onStartPlace, dailyBlocks }: RoutineSetupProps) {
  const groups = groupRoutineCards(view.routine_cards);
  const blocks = dailyBlocks ?? DEFAULT_DAILY_BLOCKS;

  return (
    <section className="card routine-setup">
      <div className="routine-intro">
        <p className="small muted">
          Routines schedule your recurring press duties, staff &amp; squad meetings, board reviews, and training presence four weeks ahead.
          Congested two-match weeks automatically trim non-essential sessions, and recruitment boosts to weekly while a transfer window is open.
        </p>
      </div>

      <h3>Quick set-up</h3>
      <div className="routine-presets" role="group" aria-label="Routine presets">
        {view.presets.map(([p, label, tip]) => (
          <button key={p} type="button" className="routine-preset" onClick={() => onPreset(p)}>
            <strong>{label}</strong>
            <span className="small">{tip}</span>
          </button>
        ))}
      </div>

      <div className="daily-blocks-summary" aria-label="Professional club daily training routine">
        <div className="daily-blocks-head">
          <div>
            <strong>Professional club daily schedule blocks</strong>
            <span className="small muted">Default club day blocks (customisable in Squad Schedule)</span>
          </div>
          {view.start_places && onStartPlace && (
            <label
              className="small muted start-place"
              data-tip="Where you are at eight each morning, unless you stayed overnight in another town. Takes effect from tomorrow."
            >
              Start my day at{" "}
              <select
                value={view.start_place ?? ""}
                onChange={(e) => {
                  const v = e.target.value as Place | "";
                  onStartPlace(v === "" ? null : v);
                }}
              >
                <option value="">Usual for my job ({PLACE_TITLE[view.start_default].toLowerCase()})</option>
                {view.start_places.map((p) => (
                  <option key={p} value={p}>
                    {PLACE_TITLE[p]}
                  </option>
                ))}
              </select>
            </label>
          )}
        </div>
        <div className="daily-blocks-strip">
          <div className="daily-block-pill active">
            <span className="daily-block-time">{formatBlockRange(blocks.morning_start, blocks.morning_end)}</span>
            <span className="daily-block-name">Morning session</span>
          </div>
          <div className="daily-block-pill break">
            <span className="daily-block-time">{formatBlockRange(blocks.break_start, blocks.break_end)}</span>
            <span className="daily-block-name">Free &amp; easy</span>
          </div>
          <div className="daily-block-pill active">
            <span className="daily-block-time">{formatBlockRange(blocks.afternoon_start, blocks.afternoon_end)}</span>
            <span className="daily-block-name">Afternoon session</span>
          </div>
          <div className="daily-block-pill active extra">
            <span className="daily-block-time">{formatBlockRange(blocks.extra_start, blocks.extra_end)}</span>
            <span className="daily-block-name">Extra hours</span>
          </div>
        </div>
      </div>

      {groups.map(({ section, cards }) => (
        <div key={section.id} className="routine-section">
          <div className="routine-section-head">
            <div>
              <h3>{section.title}</h3>
              <p className="small muted">{section.subtitle}</p>
            </div>
            <span className="tag">
              {cards.filter((c) => c.routine.on).length}/{cards.length} active
            </span>
          </div>
          {section.note && <p className="routine-section-note small">{section.note}</p>}
          <div className="routine-cards">
            {cards.map((c) => (
              <Card key={c.routine.key ?? c.routine.kind} card={c} blocks={blocks} onSet={onSet} />
            ))}
          </div>
        </div>
      ))}
    </section>
  );
}

function Card({ card, blocks, onSet }: { card: RoutineCard; blocks: DailyBlocks; onSet: (r: Routine) => void }) {
  const r = card.routine;
  const set = (patch: Partial<Routine>) => onSet({ ...r, ...patch });
  const allowed: Cadence["every"][] = card.allowed_cadences && card.allowed_cadences.length > 0 ? card.allowed_cadences : [r.cadence.every];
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

  return (
    <article className={`routine-card ${r.on ? "" : "off"}`}>
      <header>
        <div className="routine-title-wrap">
          <h4>{card.title}</h4>
          <div className="routine-badges">
            {card.window_boost_active && r.on && <span className="tag event-tag">Window boost · Weekly</span>}
            {card.trimmed_note && r.on && r.auto_trim && <span className="tag warn">{card.trimmed_note}</span>}
          </div>
        </div>
        <label className="switch" data-tip={r.on ? "Switch off: future ones are taken out of the diary" : "Switch on: the next four weeks are booked"}>
          <input type="checkbox" checked={r.on} onChange={(e) => set({ on: e.target.checked })} aria-label={`${card.title} on`} />
          {r.on ? "On" : "Off"}
        </label>
      </header>

      <p className="small muted">{card.blurb}</p>

      <div className="routine-body">
        <div className="routine-row">
          <span>Cadence</span>
          <div className="chips">
            {allowed.map((o) => {
              const meta = CADENCE_OPTIONS[o];
              return (
                <button
                  key={o}
                  type="button"
                  aria-pressed={r.cadence.every === o}
                  className={`chip ${r.cadence.every === o ? "on" : ""}`}
                  onClick={() => setOften(o)}
                  data-tip={meta.tip}
                >
                  {meta.label}
                </button>
              );
            })}
          </div>
        </div>

        {weekday !== null && (
          <div className="routine-row">
            <span>Day</span>
            <div className="chips">
              {DAYS.map((d, i) => (
                <button
                  key={d}
                  type="button"
                  aria-pressed={weekday === i}
                  className={`chip ${weekday === i ? "on" : ""}`}
                  onClick={() =>
                    set({
                      cadence: {
                        every: r.cadence.every as "weekly" | "weekly_if_quiet" | "fortnightly",
                        weekday: i,
                      },
                    })
                  }
                >
                  {d}
                </button>
              ))}
            </div>
          </div>
        )}

        {showSlot && (
          <div className="routine-row">
            <span>Time</span>
            <div className="chips">
              {SLOTS.map((s: Slot) => (
                <button
                  key={s}
                  type="button"
                  aria-pressed={r.slot === s}
                  className={`chip ${r.slot === s ? "on" : ""}`}
                  onClick={() => set({ slot: s })}
                  data-tip={slotHours[s]}
                >
                  {SLOT_TITLE[s]}
                </button>
              ))}
            </div>
          </div>
        )}

        {card.supports_attendance && (
          <div className="routine-row">
            <span>Attendance</span>
            <div className="chips">
              {ATTENDANCE_OPTIONS.map(([att, label, tip]) => (
                <button
                  key={att}
                  type="button"
                  aria-pressed={(r.attendance ?? "always") === att}
                  className={`chip ${(r.attendance ?? "always") === att ? "on" : ""}`}
                  onClick={() => set({ attendance: att as Attendance, auto: att !== "always" })}
                  data-tip={tip}
                >
                  {label}
                </button>
              ))}
            </div>
          </div>
        )}

        {card.meeting && !card.supports_attendance && (
          <div className="routine-row">
            <span>If busy</span>
            <div className="chips">
              <button
                type="button"
                aria-pressed={r.auto}
                className={`chip ${r.auto ? "on" : ""}`}
                onClick={() => set({ auto: true })}
                data-tip="They run it with a lighter effect than you would, and send you a report"
              >
                {card.chair ?? "Staff"} holds it
              </button>
              <button
                type="button"
                aria-pressed={!r.auto}
                className={`chip ${!r.auto ? "on" : ""}`}
                onClick={() => set({ auto: false })}
                data-tip="Nobody runs it for you. Skip it and attendees notice."
              >
                It is missed
              </button>
            </div>
          </div>
        )}

        {card.meeting && r.auto && card.topics.length > 1 && (
          <div className="routine-row">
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
          </div>
        )}

        {(card.supports_auto_trim || card.supports_window_boost) && (
          <div className="routine-toggles">
            {card.supports_auto_trim && (
              <label className="check small" data-tip="Automatically skip or merge this session during weeks with 2+ fixtures">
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
              <label className="check small" data-tip="Automatically switch to weekly meetings whenever a transfer window is open">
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

        <p className="routine-summary">{card.summary}</p>
        <div className="routine-next">
          {card.next.length > 0 ? `Next: ${card.next.join(" · ")}` : "Nothing booked in the next four weeks."}
        </div>
      </div>
    </article>
  );
}
