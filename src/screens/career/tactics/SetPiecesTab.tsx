import { useRef, useState } from "react";
import { api } from "../../../api";
import "./analysis.css";
import type { Delivery, Id, Job, Marking, OpponentPlayer, Routine, RoutineKind, RoutineStat, SetPieceAdvice, SetPieces, SetPieceTakers, Slot, SquadRow, Task, Tactic, ThrowStyle } from "../../../types";
import { Seg } from "./controls";

const KIND_NAMES: Record<RoutineKind, string> = { corner: "Corner", free_kick: "Free kick", throw_in: "Long throw" };
const DELIVERIES: [Delivery, string, string?][] = [
  ["mixed", "Mixed", "The taker picks"],
  ["near_post", "Near post"],
  ["centre", "Centre", "The penalty spot area"],
  ["far_post", "Far post"],
  ["short", "Short", "Play it short to a teammate and go again"],
];
const TASKS: [Task, string, string][] = [
  ["auto", "Free", "No set job: goes where the play takes them"],
  ["target", "Target", "The main aerial threat the ball is aimed at"],
  ["near_post", "Near-post run", "Attacks the near post; wins more headers when the ball goes there"],
  ["far_post", "Far-post run", "Attacks the far post"],
  ["blocker", "Blocker", "Gets in the way of the defenders marking the runners"],
  ["edge_of_box", "Edge of the box", "Waits for clearances and second balls"],
  ["stay_back", "Stay back", "Guards against the counter"],
  ["short_option", "Short option", "Comes short for a quick pass"],
  ["decoy", "Decoy", "Makes a run to drag a marker away from the real target"],
];
const TASK_SHORT: Record<Task, string> = { auto: "", target: "T", near_post: "NP", far_post: "FP", blocker: "B", edge_of_box: "E", stay_back: "S", short_option: "SO", decoy: "D" };

/** Default jobs of a new routine (slots of a 4-4-2; reassign in the editor). */
function template(kind: RoutineKind, n: number): Routine {
  const j = (slot: number, task: Task, x: number, y: number): Job => ({ slot, task, x, y });
  const jobs =
    kind === "throw_in"
      ? [j(10, "target", 0.94, 0.5), j(2, "near_post", 0.93, 0.6), j(9, "short_option", 0.85, 0.85)]
      : [j(2, "target", 0.93, 0.58), j(3, "far_post", 0.92, 0.66), j(10, "near_post", 0.94, 0.44), j(9, "blocker", 0.95, 0.52), j(6, "edge_of_box", 0.82, 0.5), j(7, "edge_of_box", 0.83, 0.62), j(1, "stay_back", 0.5, 0.35), j(4, "stay_back", 0.5, 0.65)];
  return { name: `${KIND_NAMES[kind]} ${n}`, kind, delivery: "far_post", choice: kind === "free_kick" ? "cross" : "auto", throw: kind === "throw_in" ? "long" : "auto", jobs };
}

/** The attacking end: x 0.3 to 1 runs bottom to top, y left to right. */
const toBoard = (x: number, y: number) => ({ left: 4 + y * 92, top: 4 + ((1 - x) / 0.7) * 92 });
const fromBoard = (left: number, top: number) => ({ x: 1 - ((top - 4) / 92) * 0.7, y: (left - 4) / 92 });

function RoutineBoard({ routine, slots, names, onChange, disabled }: { routine: Routine; slots: Slot[]; names: (slot: number) => string; onChange: (r: Routine) => void; disabled?: boolean }) {
  const board = useRef<HTMLDivElement>(null);
  const [drag, setDrag] = useState<{ slot: number; left: number; top: number } | null>(null);
  const [picked, setPicked] = useState<number | null>(null);
  const at = (e: React.PointerEvent) => {
    const r = board.current!.getBoundingClientRect();
    return { left: Math.min(98, Math.max(2, ((e.clientX - r.left) / r.width) * 100)), top: Math.min(98, Math.max(2, ((e.clientY - r.top) / r.height) * 100)) };
  };
  const job = routine.jobs.find((j) => j.slot === picked);
  const setJob = (slot: number, patch: Partial<Job>) => {
    const has = routine.jobs.some((j) => j.slot === slot);
    const base: Job = { slot, task: "auto", x: 0.8, y: 0.5 };
    const jobs = has ? routine.jobs.map((j) => (j.slot === slot ? { ...j, ...patch } : j)) : [...routine.jobs, { ...base, ...patch }];
    onChange({ ...routine, jobs: jobs.filter((j) => j.task !== "auto") });
  };
  // The ball: corners from the right corner flag, throws from the right touchline.
  const ball = routine.kind === "corner" ? toBoard(1, 1) : routine.kind === "throw_in" ? toBoard(0.88, 1) : toBoard(0.72, 0.62);
  return (
    <div className="routine-editor">
      <div
        ref={board}
        className="pitch-diagram routine-board"
        onPointerMove={(e) => drag && setDrag({ ...drag, ...at(e) })}
        onPointerUp={() => {
          if (!drag) return;
          const { x, y } = fromBoard(drag.left, drag.top);
          setJob(drag.slot, { x: Math.round(Math.min(0.99, Math.max(0.3, x)) * 100) / 100, y: Math.round(Math.min(0.99, Math.max(0.01, y)) * 100) / 100 });
          setDrag(null);
        }}
        onPointerLeave={() => setDrag(null)}
      >
        <div className="box six" />
        <div className="box eighteen" />
        <svg className="sp-arrows" viewBox="0 0 100 100" preserveAspectRatio="none" aria-hidden="true">
          {(() => {
            const target =
              routine.delivery === "near_post"
                ? toBoard(0.94, 0.62)
                : routine.delivery === "far_post"
                  ? toBoard(0.94, 0.36)
                  : routine.delivery === "short"
                    ? toBoard(0.86, 0.88)
                    : toBoard(0.9, 0.5);
            const mx = (ball.left + target.left) / 2;
            const my = Math.min(ball.top, target.top) - 8;
            return (
              <>
                <path
                  d={`M ${ball.left} ${ball.top} Q ${mx} ${my} ${target.left} ${target.top}`}
                  fill="none"
                  stroke="#ffd65a"
                  strokeWidth="1.2"
                  strokeDasharray="2.5 2"
                  opacity="0.9"
                />
                <circle cx={target.left} cy={target.top} r="3" fill="#ffd65a44" stroke="#ffd65a" strokeWidth="1" />
              </>
            );
          })()}
        </svg>
        <span className="ball" style={{ left: `${ball.left}%`, top: `${ball.top}%` }} data-tip="Where the ball is taken from (the left side is mirrored)" />
        {routine.jobs.map((j) => {
          const p = drag?.slot === j.slot ? drag : toBoard(j.x, j.y);
          return (
            <button
              key={j.slot}
              className={`slot draggable ${picked === j.slot ? "selected" : ""}`}
              style={{ left: `${p.left}%`, top: `${p.top}%` }}
              disabled={disabled}
              onPointerDown={(e) => {
                e.preventDefault();
                setPicked(j.slot);
                setDrag({ slot: j.slot, ...toBoard(j.x, j.y) });
              }}
              data-tip={`${names(j.slot)}: ${TASKS.find((t) => t[0] === j.task)?.[1]}`}
            >
              <span className={`pos pos-${slots[j.slot]?.position}`}>{TASK_SHORT[j.task]}</span>
              <small>{names(j.slot)}</small>
            </button>
          );
        })}
      </div>
      <div style={{ display: "grid", gap: 8, alignContent: "start" }}>
        <p className="muted small" style={{ margin: 0 }}>
          Drag players to where they stand when the ball is delivered. Pick a player below to give them a job; players without one take up their usual set-piece spots.
        </p>
        <table className="lineup-table">
          <tbody>
            {slots.map((s, i) => {
              const j = routine.jobs.find((x) => x.slot === i);
              if (i === 0) return null;
              return (
                <tr key={i} className={`clickable ${picked === i ? "highlight" : ""}`} onClick={() => setPicked(i)}>
                  <td>
                    <span className={`pos pos-${s.position}`}>{s.position}</span>
                  </td>
                  <td>{names(i)}</td>
                  <td>
                    <select aria-label={`Job for ${names(i)}`} disabled={disabled} value={j?.task ?? "auto"} onChange={(e) => setJob(i, { task: e.target.value as Task })}>
                      {TASKS.map(([t, n, tip]) => (
                        <option key={t} value={t} title={tip}>
                          {n}
                        </option>
                      ))}
                    </select>
                  </td>
                </tr>
              );
            })}
          </tbody>
        </table>
        {job && <p className="muted small">{TASKS.find((t) => t[0] === job.task)?.[2]}</p>}
      </div>
    </div>
  );
}

export default function SetPiecesTab({
  tactic,
  slots,
  lineup,
  squad,
  disabled,
  commit,
  opponents,
  stats,
}: {
  tactic: Tactic;
  slots: Slot[];
  lineup: (Id | null)[];
  squad: SquadRow[];
  disabled?: boolean;
  commit: (t: Tactic) => void;
  /** The next opponent's players, for marking jobs. */
  opponents?: OpponentPlayer[];
  /** How each routine has done in past matches. */
  stats?: RoutineStat[];
}) {
  const sp = tactic.set_pieces;
  const [advice, setAdvice] = useState<SetPieceAdvice | null>(null);
  const [adviceError, setAdviceError] = useState<string | null>(null);
  const [editing, setEditing] = useState<number | null>(sp.routines.length ? 0 : null);
  const byId = new Map(squad.map((p) => [p.id, p]));
  const shortName = (id: Id | null | undefined) => (id == null ? "—" : (byId.get(id)?.name ?? "?").split(" ").slice(-1)[0]);
  const slotName = (slot: number) => (lineup[slot] != null ? shortName(lineup[slot]) : slots[slot]?.position ?? "?");
  const setSp = (patch: Partial<SetPieces>) => commit({ ...tactic, set_pieces: { ...sp, ...patch } });
  const setTakers = (patch: Partial<SetPieceTakers>) => commit({ ...tactic, takers: { ...tactic.takers, ...patch } });
  const available = squad.filter((p) => !p.loaned_to);

  const taker = (key: keyof Omit<SetPieceTakers, "penalty_order">, label: string, tip: string) => (
    <label className="instr" data-tip={tip}>
      <span>{label}</span>
      <select value={tactic.takers[key] ?? ""} disabled={disabled} onChange={(e) => setTakers({ [key]: e.target.value === "" ? null : Number(e.target.value) })}>
        <option value="">{key === "long_throws" ? "Nobody: keep throws short" : "Best available on the pitch"}</option>
        {available.map((p) => (
          <option key={p.id} value={p.id}>
            {p.position} {p.name}
          </option>
        ))}
      </select>
    </label>
  );

  const pick = (key: "corner_left" | "corner_right" | "free_kick_left" | "free_kick_right" | "throw_left" | "throw_right", kind: RoutineKind, label: string) => (
    <label className="instr">
      <span>{label}</span>
      <select value={sp[key] ?? ""} disabled={disabled} onChange={(e) => setSp({ [key]: e.target.value === "" ? null : Number(e.target.value) })}>
        <option value="">{kind === "throw_in" ? "Normal throw-ins" : "No routine: the taker decides"}</option>
        {sp.routines.map((r, i) =>
          r.kind === kind ? (
            <option key={i} value={i}>
              {r.name}
            </option>
          ) : null,
        )}
      </select>
    </label>
  );

  const order = tactic.takers.penalty_order.length ? tactic.takers.penalty_order : tactic.takers.penalties != null ? [tactic.takers.penalties] : [];
  const setOrder = (o: Id[]) => setTakers({ penalty_order: o, penalties: o[0] ?? null });

  const addRoutine = (kind: RoutineKind) => {
    const n = sp.routines.filter((r) => r.kind === kind).length + 1;
    const routines = [...sp.routines, template(kind, n)];
    const k = routines.length - 1;
    // A first routine of a kind is used on both sides straight away.
    const sides: Partial<SetPieces> =
      kind === "corner"
        ? { corner_left: sp.corner_left ?? k, corner_right: sp.corner_right ?? k }
        : kind === "free_kick"
          ? { free_kick_left: sp.free_kick_left ?? k, free_kick_right: sp.free_kick_right ?? k }
          : { throw_left: sp.throw_left ?? k, throw_right: sp.throw_right ?? k };
    setSp({ routines, ...sides });
    setEditing(routines.length - 1);
  };
  const removeRoutine = (i: number) => {
    const shift = (v: number | null) => (v === null || v === i ? null : v > i ? v - 1 : v);
    setSp({
      routines: sp.routines.filter((_, k) => k !== i),
      corner_left: shift(sp.corner_left),
      corner_right: shift(sp.corner_right),
      free_kick_left: shift(sp.free_kick_left),
      free_kick_right: shift(sp.free_kick_right),
      throw_left: shift(sp.throw_left),
      throw_right: shift(sp.throw_right),
    });
    setEditing(null);
  };
  const routine = editing !== null ? sp.routines[editing] : undefined;
  const setRoutine = (r: Routine) => setSp({ routines: sp.routines.map((x, k) => (k === editing ? r : x)) });

  return (
    <div style={{ display: "grid", gap: 14 }}>
      <section className="card">
        <h2>Takers</h2>
        <div className="instr-grid">
          {taker("captain", "Captain", "Wears the armband.")}
          {taker("corners_left", "Corners from the left", "Takes corners on the left. Unset means the general corner taker.")}
          {taker("corners_right", "Corners from the right", "Takes corners on the right.")}
          {taker("corners", "Corners (either side)", "Used when no side taker is set.")}
          {taker("free_kicks", "Direct free kicks", "Shoots from free kicks within range.")}
          {taker("free_kicks_left", "Free kicks from the left", "Direct free kicks on the left side.")}
          {taker("free_kicks_right", "Free kicks from the right", "Direct free kicks on the right side.")}
          {taker("free_kicks_indirect", "Crossed free kicks", "Delivers free kicks into the box.")}
          {taker("throws_left", "Throw-ins on the left", "Takes throw-ins on the left touchline.")}
          {taker("throws_right", "Throw-ins on the right", "Takes throw-ins on the right touchline.")}
          {taker("long_throws", "Long throws", "Throws it into the box in the final third when a throw routine is set.")}
        </div>
        <h3 style={{ marginTop: 14 }}>Penalty takers</h3>
        <p className="muted small">First on the pitch takes it. The same order is used in a shoot-out, then the best remaining players.</p>
        <ol className="penalty-order">
          {order.map((id, i) => (
            <li key={id}>
              <span>{byId.get(id)?.name ?? "?"}</span>
              <span className="row tight">
                <button className="secondary small" disabled={disabled || i === 0} onClick={() => setOrder(order.map((x, k) => (k === i - 1 ? id : k === i ? order[i - 1] : x)))} aria-label="Move up">
                  ↑
                </button>
                <button className="secondary small" disabled={disabled || i === order.length - 1} onClick={() => setOrder(order.map((x, k) => (k === i + 1 ? id : k === i ? order[i + 1] : x)))} aria-label="Move down">
                  ↓
                </button>
                <button className="secondary small" disabled={disabled} onClick={() => setOrder(order.filter((x) => x !== id))} aria-label="Remove">
                  ✕
                </button>
              </span>
            </li>
          ))}
        </ol>
        {order.length < 11 && (
          <select aria-label="Add a penalty taker" value="" disabled={disabled} onChange={(e) => e.target.value && setOrder([...order, Number(e.target.value)])}>
            <option value="">Add a penalty taker…</option>
            {available
              .filter((p) => !order.includes(p.id))
              .map((p) => (
                <option key={p.id} value={p.id}>
                  {p.position} {p.name}
                </option>
              ))}
          </select>
        )}
      </section>

      <section className="card">
        <div className="row spread">
          <h2>Attacking routines</h2>
          <span className="row tight">
            {(["corner", "free_kick", "throw_in"] as RoutineKind[]).map((k) => (
              <button key={k} className="secondary small" disabled={disabled || sp.routines.length >= 12} onClick={() => addRoutine(k)}>
                New {KIND_NAMES[k].toLowerCase()}
              </button>
            ))}
          </span>
        </div>
        <div className="instr-grid">
          {pick("corner_left", "corner", "Corners from the left")}
          {pick("corner_right", "corner", "Corners from the right")}
          {pick("free_kick_left", "free_kick", "Wide free kicks on the left")}
          {pick("free_kick_right", "free_kick", "Wide free kicks on the right")}
          {pick("throw_left", "throw_in", "Throws in the final third, left")}
          {pick("throw_right", "throw_in", "Throws in the final third, right")}
        </div>
        {sp.routines.length > 0 && (
          <div className="row tight" style={{ margin: "10px 0", flexWrap: "wrap" }}>
            {sp.routines.map((r, i) => (
              <button key={i} className={editing === i ? "" : "secondary"} onClick={() => setEditing(i)}>
                {r.name}
              </button>
            ))}
          </div>
        )}
        {routine && editing !== null && (
          <div style={{ display: "grid", gap: 10 }}>
            <div className="row tight" style={{ flexWrap: "wrap" }}>
              <label className="field">
                <span className="muted small">Name</span>
                <input key={editing} defaultValue={routine.name} disabled={disabled} maxLength={30} onBlur={(e) => e.target.value.trim() && e.target.value !== routine.name && setRoutine({ ...routine, name: e.target.value.trim() })} />
              </label>
              <div className="instr">
                <span>Delivery</span>
                <Seg value={routine.delivery} disabled={disabled} onChange={(d) => setRoutine({ ...routine, delivery: d })} options={routine.kind === "throw_in" ? DELIVERIES.filter(([d]) => d !== "short") : DELIVERIES} />
              </div>
              {routine.kind === "free_kick" && (
                <div className="instr">
                  <span>In shooting range</span>
                  <Seg
                    value={routine.choice}
                    disabled={disabled}
                    onChange={(c) => setRoutine({ ...routine, choice: c })}
                    options={[
                      ["auto", "Taker decides"],
                      ["shoot", "Shoot"],
                      ["cross", "Cross it in"],
                      ["short", "Play it short", "Roll it to a teammate for a shot or a better angle"],
                    ]}
                  />
                </div>
              )}
              <button className="secondary small" disabled={disabled} onClick={() => removeRoutine(editing)}>
                Delete routine
              </button>
            </div>
            <RoutineBoard routine={routine} slots={slots} names={slotName} onChange={setRoutine} disabled={disabled} />
          </div>
        )}
        {sp.routines.length === 0 && <p className="muted small">No routines yet. Without one, set pieces are taken the usual way.</p>}
      </section>

      <section className="card">
        <h2>Defending set pieces</h2>
        <div className="instr-grid">
          <div className="instr">
            <span>Marking at corners</span>
            <Seg<Marking>
              value={sp.corner_marking}
              disabled={disabled}
              onChange={(v) => setSp({ corner_marking: v })}
              options={[
                ["zonal", "Zonal", "Players guard areas; strong against crowds, beaten by clever runs"],
                ["mixed", "Mixed"],
                ["man", "Man", "Each marker follows a runner; beaten by strong headers"],
              ]}
            />
          </div>
          <div className="instr">
            <span>Marking at free kicks</span>
            <Seg<Marking>
              value={sp.free_kick_marking}
              disabled={disabled}
              onChange={(v) => setSp({ free_kick_marking: v })}
              options={[
                ["zonal", "Zonal"],
                ["mixed", "Mixed"],
                ["man", "Man"],
              ]}
            />
          </div>
          <div className="instr" data-tip="Players left up the pitch when defending a corner, ready for a counter.">
            <span>Left up for the counter</span>
            <Seg
              value={sp.corner_forwards}
              disabled={disabled}
              onChange={(v) => setSp({ corner_forwards: v })}
              options={[
                [0, "Nobody"],
                [1, "One"],
                [2, "Two"],
              ]}
            />
          </div>
          <div className="instr" data-tip="How many players stand in the wall for free kicks in shooting range. More blocks more shots but leaves fewer to mark.">
            <span>Wall</span>
            <Seg
              value={sp.wall}
              disabled={disabled}
              onChange={(v) => setSp({ wall: v })}
              options={[
                [0, "Keeper decides"],
                [2, "2"],
                [3, "3"],
                [4, "4"],
                [5, "5"],
                [6, "6"],
              ]}
            />
          </div>
          <div className="instr">
            <span>Throws in our own third</span>
            <Seg<ThrowStyle>
              value={sp.defensive_throws}
              disabled={disabled}
              onChange={(v) => setSp({ defensive_throws: v })}
              options={[
                ["auto", "Taker decides"],
                ["short", "Keep it", "Throw it short and keep the ball"],
                ["long", "Clear it", "Throw it long down the line"],
              ]}
            />
          </div>
        </div>
        <h3>Marking jobs</h3>
        <p className="muted small">Name who picks up their dangerous players at corners and wide free kicks. These follow the opponent you name; anyone else marks as set above.</p>
        <table className="lineup-table sp-jobs">
          <tbody>
            {[...sp.assignments, ...(sp.assignments.length < 5 ? [null] : [])].map((a, i) => (
              <tr key={i}>
                <td>
                  <select
                    aria-label={`Marker ${i + 1}`}
                    disabled={disabled}
                    value={a?.slot ?? ""}
                    onChange={(e) => {
                      const list = [...sp.assignments];
                      if (e.target.value === "") list.splice(i, 1);
                      else if (a) list[i] = { ...a, slot: Number(e.target.value) };
                      else if (opponents?.[0]) list.push({ slot: Number(e.target.value), player: opponents[0].id });
                      setSp({ assignments: list });
                    }}
                  >
                    <option value="">{a ? "Remove" : "Add a marker…"}</option>
                    {slots.map((s, k) => (
                      <option key={k} value={k}>
                        {s.position} {slotName(k)}
                      </option>
                    ))}
                  </select>
                </td>
                <td className="muted small">marks</td>
                <td>
                  {a && (
                    <select
                      aria-label={`Marked player ${i + 1}`}
                      disabled={disabled}
                      value={a.player}
                      onChange={(e) => setSp({ assignments: sp.assignments.map((x, k) => (k === i ? { ...x, player: Number(e.target.value) } : x)) })}
                    >
                      {!opponents?.some((o) => o.id === a.player) && <option value={a.player}>A player not in their squad now</option>}
                      {opponents?.map((o) => (
                        <option key={o.id} value={o.id}>
                          {o.position} {o.name}
                        </option>
                      ))}
                    </select>
                  )}
                </td>
              </tr>
            ))}
          </tbody>
        </table>
        {!opponents?.length && <p className="muted small">Marking jobs need a next opponent.</p>}
      </section>

      <section className="card">
        <div className="row tight spread">
          <h2>The set-piece coach</h2>
          <button
            className="secondary small"
            disabled={disabled}
            onClick={() => {
              setAdviceError(null);
              api.setPieceAdvice().then(setAdvice).catch((e) => setAdviceError(String(e)));
            }}
            data-tip="Takers, routines and marking jobs worked out for your eleven and the next opponent"
          >
            Ask for advice
          </button>
        </div>
        {adviceError && <p className="error">{adviceError}</p>}
        {advice && (
          <>
            <ul className="plain">
              {advice.notes.map((n, i) => (
                <li key={i}>{n}</li>
              ))}
            </ul>
            <p className="muted small">
              {advice.set_pieces.routines.length} routines: {advice.set_pieces.routines.map((r) => r.name).join(", ")}.
            </p>
            <button
              disabled={disabled}
              onClick={() => {
                commit({ ...tactic, set_pieces: { ...advice.set_pieces, corner_marking: sp.corner_marking, free_kick_marking: sp.free_kick_marking, corner_forwards: sp.corner_forwards, defensive_throws: sp.defensive_throws }, takers: { ...advice.takers, captain: tactic.takers.captain } });
                setAdvice(null);
              }}
            >
              Use the coach's set-up
            </button>
          </>
        )}
        <h3>How the routines have done</h3>
        {stats && stats.length > 0 ? (
          <table className="grid">
            <thead>
              <tr>
                <th>Routine</th>
                <th className="num">Used</th>
                <th className="num">Shots</th>
                <th className="num">Goals</th>
                <th className="num" data-tip="Shots per use">Shot rate</th>
              </tr>
            </thead>
            <tbody>
              {stats.map((r) => (
                <tr key={r.name}>
                  <td>{r.name}</td>
                  <td className="num">{r.used}</td>
                  <td className="num">{r.shots}</td>
                  <td className="num">{r.goals}</td>
                  <td className="num">{r.used ? `${Math.round((r.shots / r.used) * 100)}%` : "—"}</td>
                </tr>
              ))}
            </tbody>
          </table>
        ) : (
          <p className="muted small">Nothing recorded yet: results appear after matches.</p>
        )}
      </section>
    </div>
  );
}
