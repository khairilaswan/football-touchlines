import { useEffect, useMemo, useState } from "react";
import { api } from "../../../api";
import type {
  Painted,
  Amount,
  AttackPhase,
  ClubRow,
  CodePeek,
  CustomRole,
  CustomRun,
  FamiliarityAreas,
  Id,
  Instructions,
  MatchupDot,
  MatchupPreview,
  PhasePlans,
  PhaseSetup,
  Position,
  Reception,
  RoleEntry,
  RoleTweaks,
  RunWhen,
  Slot,
  SlotPlan,
  WorkshopEntry,
  ZoneCount,
} from "../../../types";
import Modal from "../../../ui/Modal";
import { Seg } from "./controls";
import "./tactics-plus.css";

// ---------------------------------------------------------------- familiarity by part

const AREAS: [keyof FamiliarityAreas, string, string][] = [
  ["shape", "Shape", "The formations with and without the ball. Shape work and practice matches teach it."],
  ["pressing", "Pressing", "The pressing scheme: how high, how hard, the traps and painted press zones. Pressing drills and defensive shape teach it."],
  ["passing", "Passing", "The passing game: tempo, directness, width, build-up and the phase setups. Build-up and attacking sessions teach it."],
  ["set_pieces", "Set pieces", "The routines and set-piece marking. Set-piece sessions teach them."],
];

/** Four small bars: how well the players know each part of the tactic. */
export function FamiliarityParts({ areas }: { areas?: FamiliarityAreas }) {
  if (!areas) return null;
  return (
    <span className="fam-parts" aria-label="Familiarity by part of the tactic">
      {AREAS.map(([k, label, tip]) => {
        const v = areas[k];
        const word = v >= 90 ? "Fluid" : v >= 75 ? "Familiar" : v >= 50 ? "Learning" : "New";
        return (
          <span key={k} className="fam-part" data-tip={`${label}: ${v}% (${word}). ${tip} Changing this part of the tactic loses some of it; below 75% the team is a step slow in this part on match day.`}>
            <small>
              {label} <b>{v}%</b>
            </small>
            <span className="bar">
              <i style={{ width: `${v}%` }} className={v < 50 ? "low" : v < 75 ? "mid" : ""} />
            </span>
          </span>
        );
      })}
    </span>
  );
}

// ---------------------------------------------------------------- phase setups

const PHASES: [AttackPhase, string, string][] = [
  ["build_up", "Build-up", "Our third: how we play out from the back."],
  ["progression", "Progression", "Midfield: how we move the ball up the pitch."],
  ["final_third", "Final third", "Their third: how we create and finish."],
];

const SLIDERS: [keyof PhaseSetup, string, string, string][] = [
  ["mentality", "Mentality", "Cautious", "Attacking"],
  ["tempo", "Tempo", "Slower", "Quicker"],
  ["width", "Width", "Narrower", "Wider"],
  ["directness", "Passing", "Shorter", "More direct"],
  ["creative_freedom", "Freedom", "Disciplined", "Expressive"],
];

const EMPTY_PHASES: PhasePlans = { build_up: {}, progression: {}, final_third: {} };

/**
 * Separate setups for build-up, progression and the final third. Each
 * setting left on "Main" follows the main instructions.
 */
export function PhaseSetups({ value, disabled, onChange }: { value: Instructions; disabled?: boolean; onChange: (next: Instructions) => void }) {
  const phases = value.phases ?? EMPTY_PHASES;
  const set = (p: AttackPhase, k: keyof PhaseSetup, v: unknown) => onChange({ ...value, phases: { ...phases, [p]: { ...phases[p], [k]: v } } });
  const changed = (p: AttackPhase) => Object.values(phases[p] ?? {}).filter((v) => v !== null && v !== undefined).length;
  return (
    <section className="card phase-setups">
      <div className="row spread">
        <h2>Setups by phase</h2>
        {PHASES.some(([p]) => changed(p) > 0) && (
          <button className="secondary small" disabled={disabled} onClick={() => onChange({ ...value, phases: EMPTY_PHASES })}>
            Clear all
          </button>
        )}
      </div>
      <p className="muted small">
        Play out from the back one way, through midfield another and in the final third another. Settings left on <em>Main</em> follow the instructions above. The team switches as the ball moves up the pitch.
      </p>
      <div className="phase-cols">
        {PHASES.map(([p, label, tip]) => (
          <div key={p} className="phase-col">
            <h3 data-tip={tip}>
              {label} {changed(p) > 0 && <span className="badge">{changed(p)}</span>}
            </h3>
            {SLIDERS.map(([k, name, lo, hi]) => {
              const v = phases[p]?.[k] as number | null | undefined;
              const main = value[k as keyof Instructions] as number;
              const on = v !== null && v !== undefined;
              return (
                <div key={k} className="phase-row">
                  <label className="toggle small" data-tip={on ? "Use the main setting here" : `Set ${name.toLowerCase()} for this phase`}>
                    <input type="checkbox" checked={on} disabled={disabled} onChange={(e) => set(p, k, e.target.checked ? main : null)} />
                    {name}
                  </label>
                  {on ? (
                    <input type="range" min={0} max={100} step={5} value={v} disabled={disabled} aria-label={`${label} ${name}`} onChange={(e) => set(p, k, Number(e.target.value))} data-tip={`${lo} ← → ${hi} (${v})`} />
                  ) : (
                    <span className="muted small">Main ({main})</span>
                  )}
                </div>
              );
            })}
            <div className="phase-row">
              <span className="small">Dribbling</span>
              <select value={(phases[p]?.dribbling as string) ?? ""} disabled={disabled} onChange={(e) => set(p, "dribbling", (e.target.value || null) as Amount | null)}>
                <option value="">Main</option>
                <option value="less">Less</option>
                <option value="standard">Standard</option>
                <option value="more">More</option>
              </select>
            </div>
            <div className="phase-row">
              <span className="small">Passes to</span>
              <select value={(phases[p]?.reception as string) ?? ""} disabled={disabled} onChange={(e) => set(p, "reception", (e.target.value || null) as Reception | null)}>
                <option value="">Main</option>
                <option value="feet">Feet</option>
                <option value="balanced">Either</option>
                <option value="space">Space</option>
              </select>
            </div>
            {p === "final_third" && (
              <div className="phase-row">
                <span className="small">Shooting</span>
                <select value={(phases[p]?.shots as string) ?? ""} disabled={disabled} onChange={(e) => set(p, "shots", (e.target.value || null) as Amount | null)}>
                  <option value="">Main</option>
                  <option value="less">Work a better chance</option>
                  <option value="standard">Standard</option>
                  <option value="more">Shoot on sight</option>
                </select>
              </div>
            )}
          </div>
        ))}
      </div>
    </section>
  );
}

// ---------------------------------------------------------------- painted zones

const ZX = 6;
const ZY = 5;

/** Paint the areas to press in and to protect on a 6 x 5 grid. */
export function PaintZones({ value, disabled, onChange }: { value: Instructions; disabled?: boolean; onChange: (next: Instructions) => void }) {
  const [mode, setMode] = useState<"press" | "protect">("press");
  // Shown at once and kept between quick clicks, before the saved tactic
  // comes back, so fast painting never drops a square.
  const [painted, setPainted] = useState<Painted>(value.advanced.painted ?? { press: [], protect: [] });
  const saved = JSON.stringify(value.advanced.painted ?? null);
  useEffect(() => setPainted(value.advanced.painted ?? { press: [], protect: [] }), [saved]);
  const toggle = (c: number) => {
    const list = painted[mode];
    const next = { ...painted, [mode]: list.includes(c) ? list.filter((x) => x !== c) : [...list, c].sort((a, b) => a - b) };
    setPainted(next);
    onChange({ ...value, advanced: { ...value.advanced, painted: next } });
  };
  const rows = [];
  for (let cx = ZX - 1; cx >= 0; cx--) {
    for (let cy = 0; cy < ZY; cy++) {
      const c = cy * ZX + cx;
      const press = painted.press.includes(c);
      const protect = painted.protect.includes(c);
      rows.push(
        <button
          key={c}
          className={`zone ${press ? "press" : ""} ${protect ? "protect" : ""}`}
          disabled={disabled}
          onClick={() => toggle(c)}
          aria-pressed={mode === "press" ? press : protect}
          aria-label={`Zone ${cx + 1} up, ${cy + 1} across`}
          data-tip={`${press ? "Press here. " : ""}${protect ? "Protect this area. " : ""}Click to ${(mode === "press" ? press : protect) ? "clear" : mode === "press" ? "press here" : "protect this area"}.`}
        />,
      );
    }
  }
  return (
    <section className="card paint-zones">
      <div className="row spread">
        <h2>Painted zones</h2>
        <Seg<"press" | "protect">
          value={mode}
          onChange={setMode}
          options={[
            ["press", "Press here", "Where the team closes the ball down hardest: extra players join the press when the ball is in these areas, and press less elsewhere"],
            ["protect", "Protect", "Areas to defend first: the shape leans towards them and defenders mark tighter inside them"],
          ]}
        />
      </div>
      <div className="zone-wrap">
        <div className="zone-pitch" style={{ gridTemplateColumns: `repeat(${ZY}, 1fr)` }}>
          {rows}
          <div className="zone-mark half" />
          <div className="zone-mark box own" />
          <div className="zone-mark box their" />
        </div>
        <div className="zone-help">
          <p className="small">
            Their goal is at the top. <span className="sw press" /> Press here: {painted.press.length ? `${painted.press.length} ${painted.press.length === 1 ? "area" : "areas"}` : "none (the press zone setting applies)"}. <span className="sw protect" /> Protect: {painted.protect.length ? `${painted.protect.length} ${painted.protect.length === 1 ? "area" : "areas"}` : "none"}.
          </p>
          <p className="muted small">Painted press zones replace the "press wide / press centrally" choice. Protected zones pull the defensive shape towards them, so leave some of the pitch unpainted: protecting everything protects nothing.</p>
          {(painted.press.length > 0 || painted.protect.length > 0) && (
            <button className="secondary small" disabled={disabled} onClick={() => onChange({ ...value, advanced: { ...value.advanced, painted: { press: [], protect: [] } } })}>
              Clear the paint
            </button>
          )}
        </div>
      </div>
    </section>
  );
}

// ---------------------------------------------------------------- drawn runs

const WHEN: [RunWhen, string][] = [
  ["always", "Whenever we have the ball"],
  ["ball_on_side", "When the ball is on his side"],
  ["final_third", "When we reach the final third"],
  ["counter", "On the counter"],
];

/** Draw one player's run: click where he should head and choose when. */
export function RunPicker({ plan, slot, disabled, onChange }: { plan: SlotPlan; slot: Slot; disabled?: boolean; onChange: (p: SlotPlan) => void }) {
  const run = plan.instructions.run ?? null;
  const set = (r: CustomRun | null) => onChange({ ...plan, instructions: { ...plan.instructions, run: r } });
  // Where he stands with the ball, roughly, on a full pitch.
  const home = { x: Math.min(0.92, slot.x + 0.22), y: slot.y };
  const pct = (x: number, y: number) => ({ left: `${y * 100}%`, top: `${(1 - x) * 100}%` });
  return (
    <div className="run-picker">
      <div className="row spread">
        <h3>Drawn run</h3>
        {run && (
          <button className="secondary small" disabled={disabled} onClick={() => set(null)}>
            Remove
          </button>
        )}
      </div>
      <div
        className={`run-pitch ${disabled ? "off" : ""}`}
        onClick={(e) => {
          if (disabled) return;
          const r = (e.currentTarget as HTMLDivElement).getBoundingClientRect();
          const y = Math.min(0.98, Math.max(0.02, (e.clientX - r.left) / r.width));
          const x = Math.min(0.97, Math.max(0.1, 1 - (e.clientY - r.top) / r.height));
          set({ x: Math.round(x * 50) / 50, y: Math.round(y * 50) / 50, when: run?.when ?? "always" });
        }}
        data-tip="Click where he should run to. Their goal is at the top."
      >
        <div className="run-mark half" />
        <div className="run-mark box their" />
        <svg viewBox="0 0 100 100" preserveAspectRatio="none" aria-hidden>
          {run && <line x1={home.y * 100} y1={(1 - home.x) * 100} x2={run.y * 100} y2={(1 - run.x) * 100} className="run-line" vectorEffect="non-scaling-stroke" />}
        </svg>
        <span className="run-dot home" style={pct(home.x, home.y)} />
        {run && <span className="run-dot target" style={pct(run.x, run.y)} />}
      </div>
      {run ? (
        <select value={run.when} disabled={disabled} onChange={(e) => set({ ...run, when: e.target.value as RunWhen })} aria-label="When he makes the run">
          {WHEN.map(([v, t]) => (
            <option key={v} value={v}>
              {t}
            </option>
          ))}
        </select>
      ) : (
        <p className="muted small">No run drawn: he moves as his role says. Click the pitch to draw one.</p>
      )}
    </div>
  );
}

// ---------------------------------------------------------------- custom roles

const TWEAKS: [keyof RoleTweaks, string, string, string][] = [
  ["advance", "Height", "Deeper", "Higher"],
  ["width", "Width", "Narrower", "Wider"],
  ["runs", "Runs beyond", "Fewer", "More"],
  ["roam", "Freedom", "Holds his spot", "Roams"],
  ["risk", "Passing", "Safer", "Riskier"],
  ["press", "Pressing", "Less", "More"],
  ["shoot", "Shooting", "Less", "More"],
  ["dribble", "Dribbling", "Less", "More"],
];

const NO_TWEAKS: RoleTweaks = { advance: 0, width: 0, runs: 0, roam: 0, risk: 0, press: 0, shoot: 0, dribble: 0 };

export function tweakWords(t: RoleTweaks) {
  return TWEAKS.filter(([k]) => t[k] !== 0)
    .map(([k, , lo, hi]) => `${Math.abs(t[k]) >= 2 ? "much " : ""}${(t[k] < 0 ? lo : hi).toLowerCase()} ${k === "advance" || k === "width" || k === "roam" ? "" : TWEAKS.find((x) => x[0] === k)![1].toLowerCase()}`.trim())
    .join(", ");
}

/** Builds or edits a custom role. */
export function RoleBuilder({ roles, start, onClose, onSaved }: { roles: RoleEntry[]; start?: Partial<CustomRole>; onClose: () => void; onSaved: (r: CustomRole) => void }) {
  const base = roles.filter((r) => r.phase !== "out_of_possession");
  const [role, setRole] = useState<CustomRole>({ id: "", name: "", base: base[0]?.role, tweaks: NO_TWEAKS, note: "", legend: null, ...start } as CustomRole);
  const [error, setError] = useState<string | null>(null);
  const info = roles.find((r) => r.role === role.base);
  const save = async () => {
    try {
      onSaved(await api.tacticsPlus<CustomRole>("save_role", { role }));
    } catch (e) {
      setError(String(e));
    }
  };
  return (
    <Modal
      title={role.id ? `Edit ${role.name}` : "New custom role"}
      onClose={onClose}
      footer={
        <>
          <button className="secondary" onClick={onClose}>
            Cancel
          </button>
          <button onClick={save} disabled={!role.name.trim()}>
            Save role
          </button>
        </>
      }
    >
      <div className="role-builder">
        <label className="field">
          <span className="muted small">Name</span>
          <input value={role.name} maxLength={40} placeholder="e.g. Shadow striker" onChange={(e) => setRole({ ...role, name: e.target.value })} autoFocus />
        </label>
        <label className="field">
          <span className="muted small">Built on</span>
          <select value={role.base} onChange={(e) => setRole({ ...role, base: e.target.value as CustomRole["base"] })}>
            {base.map((r) => (
              <option key={r.role} value={r.role}>
                {r.name} ({r.positions.join(", ")})
              </option>
            ))}
          </select>
        </label>
        {info && <p className="muted small">{info.description}</p>}
        <div className="tweaks">
          {TWEAKS.map(([k, label, lo, hi]) => (
            <div key={k} className="tweak">
              <span className="small">{label}</span>
              <Seg<number>
                value={role.tweaks[k]}
                onChange={(v) => setRole({ ...role, tweaks: { ...role.tweaks, [k]: v } })}
                options={[
                  [-2, `${lo}+`],
                  [-1, lo],
                  [0, "As the role"],
                  [1, hi],
                  [2, `${hi}+`],
                ]}
              />
            </div>
          ))}
        </div>
        <label className="field">
          <span className="muted small">Note (what it is for)</span>
          <input value={role.note} maxLength={200} onChange={(e) => setRole({ ...role, note: e.target.value })} />
        </label>
        <p className="small">
          <strong>{role.name || "This role"}</strong>: {info?.name ?? ""}
          {tweakWords(role.tweaks) ? `, ${tweakWords(role.tweaks)}` : " as the game plays it"}.
        </p>
        {error && <p className="error">{error}</p>}
      </div>
    </Modal>
  );
}

/** Pick one of the club's own roles or a legend role for a slot. */
export function CustomRolePicker({
  plan,
  position,
  library,
  roles,
  disabled,
  onChange,
  onLibrary,
}: {
  plan: SlotPlan;
  position: Position;
  library: CustomRole[];
  roles: RoleEntry[];
  disabled?: boolean;
  onChange: (p: SlotPlan) => void;
  onLibrary: () => void;
}) {
  const [building, setBuilding] = useState<Partial<CustomRole> | null>(null);
  const fits = library.filter((r) => roles.find((e) => e.role === r.base)?.positions.includes(position));
  const cur = plan.custom ?? null;
  return (
    <div className="custom-role">
      <div className="row tight spread">
        <h3>Custom role</h3>
        <span className="row tight">
          {cur && !cur.legend && (
            <button className="secondary small" disabled={disabled} onClick={() => setBuilding(cur)}>
              Edit
            </button>
          )}
          <button className="secondary small" disabled={disabled} onClick={() => setBuilding({ base: plan.role })} data-tip="Build a role of your own on top of one of the game's roles">
            New role
          </button>
        </span>
      </div>
      <select
        value={cur?.id ?? ""}
        disabled={disabled}
        aria-label="Custom role"
        onChange={(e) => {
          const r = library.find((x) => x.id === e.target.value) ?? null;
          onChange({ ...plan, custom: r, role: r ? r.base : plan.role });
        }}
      >
        <option value="">None: play the role as the game does</option>
        {fits.filter((r) => !r.legend).length > 0 && (
          <optgroup label="Your roles">
            {fits
              .filter((r) => !r.legend)
              .map((r) => (
                <option key={r.id} value={r.id}>
                  {r.name}
                </option>
              ))}
          </optgroup>
        )}
        {fits.filter((r) => r.legend).length > 0 && (
          <optgroup label="Legend roles">
            {fits
              .filter((r) => r.legend)
              .map((r) => (
                <option key={r.id} value={r.id}>
                  {r.name}
                </option>
              ))}
          </optgroup>
        )}
      </select>
      {cur ? (
        <p className="muted small">
          {roles.find((e) => e.role === cur.base)?.name}
          {tweakWords(cur.tweaks) ? `: ${tweakWords(cur.tweaks)}` : ""}.{cur.legend ? ` Named after ${cur.legend}.` : ""} {cur.note}
        </p>
      ) : (
        fits.length === 0 && <p className="muted small">No custom or legend roles fit this position yet.</p>
      )}
      {building && (
        <RoleBuilder
          roles={roles}
          start={building}
          onClose={() => setBuilding(null)}
          onSaved={(r) => {
            setBuilding(null);
            const fitsHere = roles.find((e) => e.role === r.base)?.positions.includes(position);
            if (fitsHere) onChange({ ...plan, custom: r, role: r.base });
            onLibrary();
          }}
        />
      )}
    </div>
  );
}

// ---------------------------------------------------------------- left / right versions

export function LeanButtons({ disabled, onDone }: { disabled?: boolean; onDone: (msg: string) => void }) {
  const go = async (side: "left" | "right", save: boolean) => {
    try {
      onDone(await api.tacticsPlus<string>("lean", { side, save }));
    } catch (e) {
      onDone(String(e));
    }
  };
  return (
    <span className="row tight lean-buttons">
      <span className="muted small">One click:</span>
      {(["left", "right"] as const).map((side) => (
        <span key={side} className="chip-group">
          <button className="secondary small" disabled={disabled} onClick={() => go(side, false)} data-tip={`Lean the tactic ${side}: the shape shifts over, the attack focuses and overloads down the ${side}, that full-back overlaps and the other one holds.`}>
            {side === "left" ? "◧ Left-heavy" : "Right-heavy ◨"}
          </button>
          <button className="secondary small" disabled={disabled} onClick={() => go(side, true)} data-tip={`Save a ${side}-heavy version as a new tactic, to switch to during a match`} aria-label={`Save a ${side}-heavy version`}>
            +
          </button>
        </span>
      ))}
    </span>
  );
}

// ---------------------------------------------------------------- share codes and the Workshop

async function copy(text: string) {
  try {
    await navigator.clipboard.writeText(text);
    return true;
  } catch {
    return false;
  }
}

/** Share codes for the tactic and roles, and the local Workshop library. */
export function ShareTab({ library, onChanged }: { library: CustomRole[]; onChanged: () => void }) {
  const [name, setName] = useState("");
  const [code, setCode] = useState("");
  const [paste, setPaste] = useState("");
  const [peek, setPeek] = useState<CodePeek | null>(null);
  const [msg, setMsg] = useState<string | null>(null);
  const [entries, setEntries] = useState<WorkshopEntry[]>([]);
  const [filter, setFilter] = useState("");
  const [kind, setKind] = useState<"all" | "tactic" | "role">("all");
  const [adding, setAdding] = useState<{ code: string; name: string; description: string; tags: string } | null>(null);

  useEffect(() => {
    api.workshopList().then(setEntries).catch(() => setEntries([]));
  }, []);
  const say = (m: string) => setMsg(m);
  const run = async (p: Promise<unknown>, after?: () => void) => {
    try {
      const r = await p;
      if (typeof r === "string") say(r);
      after?.();
      onChanged();
    } catch (e) {
      say(String(e));
    }
  };

  const shown = useMemo(() => {
    const f = filter.trim().toLowerCase();
    return entries.filter((e) => (kind === "all" || e.kind === kind) && (!f || `${e.name} ${e.description} ${e.tags.join(" ")}`.toLowerCase().includes(f)));
  }, [entries, filter, kind]);

  const use = (c: string, save: boolean) => run(api.tacticsPlus<string>("import_tactic", { code: c, save }));
  const addRole = (c: string) => run(api.tacticsPlus<CustomRole>("import_role", { code: c }).then((r) => `${r.name} is in your roles.`));

  return (
    <div className="share-tab">
      {msg && <p className="note-line">{msg}</p>}
      <div className="two-col">
        <section className="card">
          <h2>Share this tactic</h2>
          <p className="muted small">A share code holds the whole plan (shapes, instructions, roles, custom roles, set pieces and match plan) but not your players. Copy it into a message; whoever pastes it into their game gets the same tactic. Nothing goes online.</p>
          <div className="row tight">
            <input value={name} maxLength={40} placeholder="Name it (optional)" onChange={(e) => setName(e.target.value)} aria-label="Tactic name" />
            <button onClick={() => run(api.tacticsPlus<string>("tactic_code", { name }).then((c) => (setCode(c), "Code ready.")))}>Make the code</button>
          </div>
          {code && (
            <>
              <textarea className="code-box" readOnly value={code} rows={4} onFocus={(e) => e.currentTarget.select()} aria-label="Share code" />
              <div className="row tight">
                <button className="secondary small" onClick={() => copy(code).then((ok) => say(ok ? "Copied." : "Select the code and copy it."))}>
                  Copy
                </button>
                <button className="secondary small" onClick={() => setAdding({ code, name: name || "My tactic", description: "", tags: "" })}>
                  Add to the Workshop
                </button>
              </div>
            </>
          )}
          <h3>Your roles</h3>
          {library.filter((r) => !r.legend).length === 0 && <p className="muted small">No custom roles yet: build one from a slot on the Shape and roles tab.</p>}
          <ul className="plain">
            {library
              .filter((r) => !r.legend)
              .map((r) => (
                <li key={r.id} className="row tight spread">
                  <span>
                    <strong>{r.name}</strong> <span className="muted small">{tweakWords(r.tweaks)}</span>
                  </span>
                  <span className="row tight">
                    <button className="secondary small" onClick={() => run(api.tacticsPlus<string>("role_code", { id: r.id }).then(async (c) => ((await copy(c)) ? `Code for ${r.name} copied.` : c)))}>
                      Copy code
                    </button>
                    <button className="secondary small" onClick={() => api.tacticsPlus<string>("role_code", { id: r.id }).then((c) => setAdding({ code: c, name: r.name, description: r.note, tags: "Role" }))}>
                      To Workshop
                    </button>
                  </span>
                </li>
              ))}
          </ul>
        </section>
        <section className="card">
          <h2>Use a code</h2>
          <textarea className="code-box" value={paste} rows={4} placeholder="Paste a code that starts with FSW…" onChange={(e) => (setPaste(e.target.value), setPeek(null))} aria-label="Paste a share code" />
          <div className="row tight">
            <button disabled={!paste.trim()} onClick={() => api.tacticsPlus<CodePeek>("peek_code", { code: paste }).then(setPeek).catch((e) => say(String(e)))}>
              Read the code
            </button>
          </div>
          {peek && (
            <div className="peek">
              <p>
                <span className="badge">{peek.kind === "tactic" ? "Tactic" : "Role"}</span> <strong>{peek.name}</strong>
              </p>
              <p className="muted small">{peek.summary}</p>
              <div className="row tight" style={{ flexWrap: "wrap" }}>
                {peek.kind === "tactic" ? (
                  <>
                    <button onClick={() => use(paste, false)} data-tip="Your line-up and set-piece takers are kept">
                      Play it now
                    </button>
                    <button className="secondary" onClick={() => use(paste, true)}>
                      Save it as a tactic
                    </button>
                  </>
                ) : (
                  <button onClick={() => addRole(paste)}>Add to my roles</button>
                )}
                <button className="secondary" onClick={() => setAdding({ code: paste, name: peek.name, description: peek.summary, tags: "" })}>
                  Keep in the Workshop
                </button>
              </div>
            </div>
          )}
        </section>
      </div>
      <section className="card">
        <div className="row spread" style={{ flexWrap: "wrap" }}>
          <h2>Workshop</h2>
          <span className="row tight">
            <input value={filter} placeholder="Search names and tags" onChange={(e) => setFilter(e.target.value)} aria-label="Search the Workshop" />
            <Seg<"all" | "tactic" | "role">
              value={kind}
              onChange={setKind}
              options={[
                ["all", "All"],
                ["tactic", "Tactics"],
                ["role", "Roles"],
              ]}
            />
          </span>
        </div>
        <p className="muted small">Your library of tactics and roles, kept on this computer and shared between all your saves. The classics come with the game.</p>
        <div className="workshop-grid">
          {shown.map((e) => (
            <article key={e.id} className="workshop-card">
              <header>
                <span className="badge">{e.kind === "tactic" ? "Tactic" : "Role"}</span>
                <strong>{e.name}</strong>
              </header>
              <p className="small">{e.description}</p>
              <p className="tags">
                {e.tags.map((t) => (
                  <span key={t} className="tag">
                    {t}
                  </span>
                ))}
                {e.saved && <span className="muted small">{e.saved}</span>}
              </p>
              <footer className="row tight" style={{ flexWrap: "wrap" }}>
                {e.kind === "tactic" ? (
                  <>
                    <button className="small" onClick={() => use(e.code, false)}>
                      Play it
                    </button>
                    <button className="secondary small" onClick={() => use(e.code, true)}>
                      Save
                    </button>
                  </>
                ) : (
                  <button className="small" onClick={() => addRole(e.code)}>
                    Add role
                  </button>
                )}
                <button className="secondary small" onClick={() => copy(e.code).then((ok) => say(ok ? `Code for ${e.name} copied.` : e.code))}>
                  Copy code
                </button>
                {!e.builtin && (
                  <button className="secondary small danger" onClick={() => api.workshopDelete(e.id).then(setEntries).catch((x) => say(String(x)))}>
                    Delete
                  </button>
                )}
              </footer>
            </article>
          ))}
          {shown.length === 0 && <p className="muted">Nothing matches.</p>}
        </div>
      </section>
      {adding && (
        <Modal
          title="Add to the Workshop"
          onClose={() => setAdding(null)}
          footer={
            <>
              <button className="secondary" onClick={() => setAdding(null)}>
                Cancel
              </button>
              <button
                onClick={() =>
                  api
                    .workshopSave(adding.name, adding.description, adding.tags.split(",").map((t) => t.trim()).filter(Boolean), adding.code)
                    .then((l) => (setEntries(l), setAdding(null), say(`${adding.name} is in the Workshop.`)))
                    .catch((x) => say(String(x)))
                }
              >
                Add
              </button>
            </>
          }
        >
          <label className="field">
            <span className="muted small">Name</span>
            <input value={adding.name} onChange={(e) => setAdding({ ...adding, name: e.target.value })} />
          </label>
          <label className="field">
            <span className="muted small">Description</span>
            <textarea rows={3} value={adding.description} onChange={(e) => setAdding({ ...adding, description: e.target.value })} />
          </label>
          <label className="field">
            <span className="muted small">Tags, separated by commas</span>
            <input value={adding.tags} placeholder="Pressing, 4-3-3, away games" onChange={(e) => setAdding({ ...adding, tags: e.target.value })} />
          </label>
        </Modal>
      )}
    </div>
  );
}

// ---------------------------------------------------------------- head-to-head

function MatchupPitch({ us, them, zones, title }: { us: MatchupDot[]; them: MatchupDot[]; zones: ZoneCount[]; title: string }) {
  const pos = (d: MatchupDot) => ({ left: `${d.y * 100}%`, top: `${(1 - d.x) * 100}%` });
  return (
    <figure className="h2h-pitch-wrap">
      <figcaption className="small">{title}</figcaption>
      <div className="h2h-pitch">
        <div className="h2h-grid">
          {[2, 1, 0].flatMap((third) =>
            [0, 1, 2].map((lane) => {
              const z = zones.find((c) => c.third === third && c.lane === lane);
              const diff = (z?.us ?? 0) - (z?.them ?? 0);
              return (
                <div key={`${third}-${lane}`} className={`h2h-zone ${diff > 0 ? "plus" : diff < 0 ? "minus" : ""}`} data-tip={`${z?.us ?? 0} of ours against ${z?.them ?? 0} of theirs`}>
                  <span>
                    {z?.us ?? 0}v{z?.them ?? 0}
                  </span>
                </div>
              );
            }),
          )}
        </div>
        {them.map((d) => (
          <span key={`t${d.id}`} className="h2h-dot them" style={pos(d)} data-tip={`${d.name} (${d.position})`}>
            {d.number}
          </span>
        ))}
        {us.map((d) => (
          <span key={`u${d.id}`} className="h2h-dot us" style={pos(d)} data-tip={`${d.name} (${d.position})`}>
            {d.number}
          </span>
        ))}
      </div>
    </figure>
  );
}

/** Both shapes on one pitch, the duels that matter, and a counter-tactic. */
export function HeadToHead({ competition, disabled, onApplied }: { competition?: Id; disabled?: boolean; onApplied: () => void }) {
  const [club, setClub] = useState<Id | null>(null);
  const [clubs, setClubs] = useState<ClubRow[]>([]);
  const [view, setView] = useState<MatchupPreview | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [pick, setPick] = useState<string[] | null>(null);
  const [msg, setMsg] = useState<string | null>(null);
  useEffect(() => {
    if (competition) api.leagueClubs(competition).then(setClubs).catch(() => {});
  }, [competition]);
  useEffect(() => {
    setError(null);
    api
      .tacticsPlus<MatchupPreview>("matchup", club ? { club } : {})
      .then((v) => {
        setView(v);
        setPick(v.counter.map((c) => c.key));
      })
      .catch((e) => setError(String(e)));
  }, [club]);
  const build = (save: boolean) =>
    api
      .tacticsPlus<string>("counter", { club: view?.club, keys: pick, save })
      .then((m) => {
        setMsg(m);
        onApplied();
      })
      .catch((e) => setMsg(String(e)));

  return (
    <div className="h2h">
      <div className="row tight">
        <span className="muted small">Opponent</span>
        <select value={club ?? ""} onChange={(e) => setClub(e.target.value ? Number(e.target.value) : null)} aria-label="Opponent">
          <option value="">Next opponent{view && !club ? ` (${view.club_name})` : ""}</option>
          {clubs.map((c) => (
            <option key={c.id} value={c.id}>
              {c.name}
            </option>
          ))}
        </select>
      </div>
      {error && <p className="muted">{error}</p>}
      {view && (
        <>
          {view.memory && <p className="note-line warn">{view.memory}</p>}
          <div className="h2h-cols">
            <MatchupPitch us={view.attack_us} them={view.attack_them} zones={view.attack_zones} title={`We attack: our ${view.formation} against their shape without the ball`} />
            <MatchupPitch us={view.defend_us} them={view.defend_them} zones={view.defend_zones} title={`They attack: their ${view.their_formation} against our shape without the ball`} />
            <section className="card">
              <h3>What the shapes say</h3>
              <ul className="plain">
                {view.notes.map((n, i) => (
                  <li key={i}>{n}</li>
                ))}
                {view.notes.length === 0 && <li className="muted">The shapes cancel out: the duels decide it.</li>}
              </ul>
              <h3>Duels</h3>
              <ul className="plain duels">
                {view.duels.map((d, i) => (
                  <li key={i} className={d.edge > 0 ? "good" : "bad"}>
                    {d.text} <span className="muted small">({d.area})</span>
                  </li>
                ))}
                {view.duels.length === 0 && <li className="muted">No duel stands out.</li>}
              </ul>
            </section>
          </div>
          <section className="card">
            <h3>Counter-tactic against {view.club_name}</h3>
            <p className="muted small">The analyst's changes to your tactic for this opponent. Tick the ones you want, then apply them now or save the result as a new tactic.</p>
            <ul className="plain counter-list">
              {view.counter.map((c) => (
                <li key={c.key}>
                  <label className="check">
                    <input type="checkbox" checked={pick?.includes(c.key) ?? false} disabled={disabled} onChange={(e) => setPick(e.target.checked ? [...(pick ?? []), c.key] : (pick ?? []).filter((k) => k !== c.key))} />
                    <strong>{c.label}</strong>
                  </label>
                  <span className="muted small">{c.why}</span>
                </li>
              ))}
            </ul>
            <div className="row tight">
              <button disabled={disabled || !pick?.length} onClick={() => build(false)}>
                Apply to my tactic
              </button>
              <button className="secondary" disabled={disabled || !pick?.length} onClick={() => build(true)}>
                Save as a new tactic
              </button>
              {msg && <span className="muted small">{msg}</span>}
            </div>
          </section>
        </>
      )}
    </div>
  );
}
