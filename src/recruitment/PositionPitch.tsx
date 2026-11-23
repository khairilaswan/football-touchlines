import { toBoard } from "../screens/career/tactics/ShapeBoard";
import { PITCH_SPOTS } from "../ui/pitchSpots";

/**
 * Pick positions by clicking spots on a pitch (the same named spots as the
 * tactics board, keeper included). `selected` holds spot keys.
 */
export default function PositionPitch({ selected, onChange }: { selected: string[]; onChange: (keys: string[]) => void }) {
  const toggle = (key: string) => onChange(selected.includes(key) ? selected.filter((k) => k !== key) : [...selected, key]);
  return (
    <div className="position-pitch">
      <div className="pitch-diagram small-pitch">
        <div className="box own" />
        <div className="box their" />
        {PITCH_SPOTS.map((s) => {
          const b = toBoard(s.x, s.y);
          const on = selected.includes(s.key);
          return (
            <button
              key={s.key}
              type="button"
              className={`spot-pick ${on ? "on" : ""}`}
              style={{ left: `${b.left}%`, top: `${b.top}%` }}
              onClick={() => toggle(s.key)}
              data-tip={`${s.name} (${s.position} players)`}
              aria-pressed={on}
            >
              {s.label}
            </button>
          );
        })}
      </div>
      <div className="row tight">
        <span className="muted small">{selected.length ? `${selected.length} picked` : "Click spots to pick positions"}</span>
        {selected.length > 0 && (
          <button type="button" className="secondary small" onClick={() => onChange([])}>
            Clear
          </button>
        )}
      </div>
    </div>
  );
}
