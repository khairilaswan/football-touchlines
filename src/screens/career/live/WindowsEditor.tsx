import { useState } from "react";
import Modal from "../../../ui/Modal";
import { info, PRESETS, resetWindows, STAT_ROWS, type Place, type WinId, type WinOpts, type WinPref } from "./windows";

const PLACES: [Place, string, string][] = [
  ["left", "Left", "A tab in the left column"],
  ["right", "Right", "A panel in the right column, always in view"],
  ["off", "Off", "Hidden"],
];

/** The options a window has, as small controls. */
function Options({ id, opts, onChange }: { id: WinId; opts: WinOpts; onChange: (o: WinOpts) => void }) {
  const set = (o: Partial<WinOpts>) => onChange({ ...opts, ...o });
  const check = (k: "energy" | "rating" | "role" | "facts", label: string) => (
    <label className="check small" key={k}>
      <input type="checkbox" checked={opts[k] !== false} onChange={(e) => set({ [k]: e.target.checked })} />
      {label}
    </label>
  );
  switch (id) {
    case "stats": {
      const rows = opts.rows ?? [];
      const on = (r: string) => rows.length === 0 || rows.includes(r);
      return (
        <div className="win-opts">
          {STAT_ROWS.map((r) => (
            <label key={r} className="check small">
              <input
                type="checkbox"
                checked={on(r)}
                onChange={(e) => {
                  const now = rows.length === 0 ? [...STAT_ROWS] : [...rows];
                  const next = e.target.checked ? [...now, r] : now.filter((x) => x !== r);
                  set({ rows: next.length === STAT_ROWS.length ? [] : next.length === 0 ? [r === STAT_ROWS[0] ? STAT_ROWS[1] : STAT_ROWS[0]] : next });
                }}
              />
              {r}
            </label>
          ))}
          {check("facts", "Match facts")}
        </div>
      );
    }
    case "ratings":
      return (
        <div className="win-opts seg small">
          {(["both", "mine", "theirs"] as const).map((s) => (
            <button key={s} className={(opts.side ?? "both") === s ? "on" : ""} onClick={() => set({ side: s })}>
              {s === "both" ? "Both teams" : s === "mine" ? "Your team" : "Their team"}
            </button>
          ))}
        </div>
      );
    case "table":
      return (
        <div className="win-opts seg small">
          <button className={!opts.around ? "on" : ""} onClick={() => set({ around: false })}>
            Whole table
          </button>
          <button className={opts.around ? "on" : ""} onClick={() => set({ around: true })}>
            Around you
          </button>
        </div>
      );
    case "scores":
      return (
        <div className="win-opts seg small">
          <button className={!opts.mine ? "on" : ""} onClick={() => set({ mine: false })}>
            All matches
          </button>
          <button className={opts.mine ? "on" : ""} onClick={() => set({ mine: true })}>
            Your competition
          </button>
        </div>
      );
    case "team":
    case "opposition":
      return <div className="win-opts">{[check("role", "Role"), check("energy", "Energy"), check("rating", "Rating")]}</div>;
    case "momentum":
      return (
        <div className="win-opts seg small">
          {[5, 10, 15].map((m) => (
            <button key={m} className={(opts.span ?? 10) === m ? "on" : ""} onClick={() => set({ span: m })}>
              Last {m} min
            </button>
          ))}
        </div>
      );
    default:
      return null;
  }
}

/**
 * Choose the match screen's windows: which show, in which column, in what
 * order, and their options. Changes show straight away and are saved.
 */
export default function WindowsEditor({
  value,
  onChange,
  onClose,
  unavailable,
}: {
  value: WinPref[];
  onChange: (w: WinPref[]) => void;
  onClose: () => void;
  /** Windows that have nothing to show in this match, with why. */
  unavailable: Partial<Record<WinId, string>>;
}) {
  const [open, setOpen] = useState<WinId | null>(null);
  const move = (i: number, d: number) => {
    const j = i + d;
    if (j < 0 || j >= value.length) return;
    const next = [...value];
    [next[i], next[j]] = [next[j], next[i]];
    onChange(next);
  };
  const put = (i: number, w: Partial<WinPref>) => onChange(value.map((x, k) => (k === i ? { ...x, ...w } : x)));
  const counts = { left: value.filter((w) => w.place === "left").length, right: value.filter((w) => w.place === "right").length };

  return (
    <Modal
      title="Match windows"
      onClose={onClose}
      size="wide"
      footer={
        <>
          <button className="secondary" onClick={() => onChange(resetWindows())}>
            Reset to default
          </button>
          <button onClick={onClose}>Done</button>
        </>
      }
    >
      <p className="muted small">
        Pick what the match screen shows. Left windows are tabs; right windows stay in view, stacked in this order. A column with nothing in it folds away
        and the pitch gets the room. On a narrow window the right column joins the left tabs. Saved for every match.
      </p>
      <div className="row tight wrap win-presets">
        <strong className="small">Layouts:</strong>
        {PRESETS.map(([name, tip, make]) => (
          <button key={name} className="secondary small" data-tip={tip} onClick={() => onChange(make())}>
            {name}
          </button>
        ))}
      </div>
      <p className="muted small">
        Left: {counts.left} tab{counts.left === 1 ? "" : "s"} · Right: {counts.right} panel{counts.right === 1 ? "" : "s"}
      </p>
      <ol className="win-list">
        {value.map((w, i) => {
          const meta = info(w.id);
          const why = unavailable[w.id];
          const hasOpts = ["stats", "ratings", "table", "scores", "team", "opposition", "momentum"].includes(w.id);
          return (
            <li key={w.id} className={`win-row place-${w.place}`}>
              <div className="win-main">
                <span className="win-order">
                  <button className="link small" aria-label="Move up" disabled={i === 0} onClick={() => move(i, -1)}>
                    ▲
                  </button>
                  <button className="link small" aria-label="Move down" disabled={i === value.length - 1} onClick={() => move(i, 1)}>
                    ▼
                  </button>
                </span>
                <span className="win-name">
                  <strong>{meta.label}</strong>
                  <span className="muted small">
                    {meta.tip}
                    {why && <em> · {why}</em>}
                  </span>
                </span>
                <span className="seg small" role="radiogroup" aria-label={`Where ${meta.label} goes`}>
                  {PLACES.map(([p, label, tip]) => (
                    <button key={p} role="radio" aria-checked={w.place === p} className={w.place === p ? "on" : ""} data-tip={tip} onClick={() => put(i, { place: p })}>
                      {label}
                    </button>
                  ))}
                </span>
                {hasOpts ? (
                  <button className="link small" aria-expanded={open === w.id} onClick={() => setOpen(open === w.id ? null : w.id)}>
                    {open === w.id ? "Hide options" : "Options"}
                  </button>
                ) : (
                  <span />
                )}
              </div>
              {open === w.id && <Options id={w.id} opts={w.opts} onChange={(o) => put(i, { opts: o })} />}
            </li>
          );
        })}
      </ol>
    </Modal>
  );
}
