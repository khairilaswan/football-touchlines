import type { Presser } from "../types";
import { ANGLE, STYLE } from "./PressRoom";
import { CHOICE, type PressFloor } from "./usePressFloor";
import "./pressFloor.css";

/** Stands where the answer is typed, between two questions: who is next? */
export function PressHands({ presser, floor, busy, onCall }: { presser: Presser; floor: PressFloor; busy: boolean; onCall: (reporter: number | null) => void }) {
  const time = presser.planned - presser.asked,
    up = floor.hands.length > 0;
  return (
    <section className="press-hands" aria-label="Who asks next">
      <header>
        <strong role="status">{up ? "✋ Hands are up. Who's next?" : "Who's next?"}</strong>
        <span className="small muted">
          {time === 1 ? "Time for 1 more question" : `Time for ${time} more questions`}
        </span>
      </header>
      <ul className="plain" onPointerEnter={() => floor.look(true)} onPointerLeave={() => floor.look(false)}>
        {(presser.hands ?? []).map((i) => {
          const r = presser.reporters[i];
          return (
            <li key={r.id}>
              <button type="button" className="secondary" disabled={busy} data-tip={STYLE[r.style][1]} onClick={() => onCall(i)} onFocus={(e) => floor.look(e.currentTarget.matches(":focus-visible"))} onBlur={() => floor.look(false)}>
                <b>{r.name}</b>
                <small>
                  {r.outlet} · {ANGLE[r.angle] ?? r.angle}
                </small>
              </button>
            </li>
          );
        })}
      </ul>
      <footer>
        <span className="time" aria-hidden="true">
          <i style={{ transform: `scaleX(${floor.left / CHOICE})` }} />
        </span>
        <span className="small muted" aria-hidden="true">
          {!up ? "The room takes that in…" : floor.eyed ? "Take your time" : `The press officer picks in ${Math.ceil(floor.left)} s`}
        </span>
        <button type="button" className="secondary small" disabled={busy} onClick={() => onCall(null)}>
          Let the press officer pick
        </button>
      </footer>
    </section>
  );
}
