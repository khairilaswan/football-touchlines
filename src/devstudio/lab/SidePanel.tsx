// One side of a lab match: where its players come from, its tactic and
// line-up, its players' attributes (up to 200%), and everything else the
// lab can set for it (fitness, mood, drill, who runs the touchline).
import { useEffect, useMemo, useState } from "react";
import Modal from "../../ui/Modal";
import { TeamInstructions } from "../../screens/career/tactics/controls";
import type { Catalogue as TacticsCatalogue, Instructions, SlotPlan, Tactic } from "../../types";
import { labApi } from "./labApi";
import PlanDialog, { instructionCount, NO_INSTRUCTIONS, roleWords } from "./PlanDialog";
import type { AttrScope, Change, ClubRow, Id, LabCatalogue, LabView, PlayerRow, PlayerScope, PoolPlayer, Position, SideSetup, SideView, Tweak } from "./labTypes";

type Busy = <T>(p: Promise<T>) => Promise<T | undefined>;

const POSITIONS: Position[] = ["GK", "LB", "CB", "RB", "DM", "CM", "LW", "RW", "AM", "ST"] as Position[];

function label(s: string) {
  const t = s.replace(/_/g, " ");
  return t.charAt(0).toUpperCase() + t.slice(1);
}

export default function SidePanel({
  team,
  side,
  view,
  cat,
  tcat,
  run,
}: {
  team: 0 | 1;
  side: SideSetup;
  view: SideView | null;
  cat: LabCatalogue;
  tcat: TacticsCatalogue | null;
  /** Runs a lab command that returns the new lab view. */
  run: Busy;
}) {
  const [source, setSource] = useState<"club" | "custom" | "synthetic">(side.source.kind);
  const [editing, setEditing] = useState<Id | null>(null);
  const [showTactic, setShowTactic] = useState(false);
  const [phase, setPhase] = useState<"in" | "transition" | "out">("in");
  const [showMore, setShowMore] = useState(false);
  /** The slot whose roles and player instructions are open. */
  const [planSlot, setPlanSlot] = useState<number | null>(null);
  useEffect(() => setSource(side.source.kind), [side.source.kind]);

  const players = view?.players ?? [];
  const byId = useMemo(() => new Map(players.map((p) => [p.id, p])), [players]);
  const setSide = (next: SideSetup) => run(labApi.setSide(team, next));
  const tactic = view?.tactic.tactic ?? side.tactic;
  const slots = view?.tactic.slots ?? [];
  const oopSlots = view?.tactic.oop_slots ?? [];
  const lineup = view?.lineup ?? [];
  const bench = view?.bench ?? [];
  const plans = view?.tactic.tactic.plans ?? side.tactic.plans;
  const roles = tcat?.roles ?? [];
  const sideTitle = team === 0 ? "Home" : "Away";

  function setTactic(t: Tactic, manualRoles = false) {
    setSide({ ...side, tactic: { ...t, lineup: [], bench: [], auto_select: true }, auto_roles: manualRoles ? false : side.auto_roles });
  }
  function setSlot(k: number, id: Id | null) {
    const next = [...lineup];
    while (next.length < slots.length) next.push(null);
    const j = id === null ? -1 : next.indexOf(id);
    if (j >= 0) next[j] = next[k];
    next[k] = id;
    setSide({ ...side, lineup: next, bench: bench.filter((b) => b !== id) });
  }
  const planAt = (k: number): SlotPlan =>
    plans[k] ?? { role: tcat?.defaults.find(([p]) => p === slots[k]?.position)?.[1] ?? roles.find((r) => r.positions.includes(slots[k]?.position))?.role ?? "", oop_role: null, instructions: { ...NO_INSTRUCTIONS } };
  /** A slot's roles and instructions; a hand-picked role turns AI roles off so it stays. */
  function setPlan(k: number, plan: SlotPlan, rolesChanged: boolean) {
    const ps: SlotPlan[] = slots.map((_, i) => planAt(i));
    ps[k] = plan;
    setTactic({ ...tactic, plans: ps, style: null }, rolesChanged);
  }
  function setRole(k: number, role: string) {
    setPlan(k, { ...planAt(k), role, custom: null }, true);
  }
  function setBench(ids: Id[]) {
    setSide({ ...side, lineup: [...lineup], bench: ids });
  }

  return (
    <section className={`lab-side ${team === 0 ? "home" : "away"}`}>
      <header className="lab-side-head">
        <span className="lab-kit" style={{ background: view?.kit[0] ?? "#888", borderColor: view?.kit[1] ?? "#444" }} />
        <div>
          <small className="muted">{sideTitle}</small>
          <h3>{view?.name ?? (side.name || "…")}</h3>
          {view && (
            <small className={view.xi_lab_ability !== view.xi_ability ? "ds-changed-text" : "muted"}>
              XI ability {view.xi_ability.toFixed(1)}
              {view.xi_lab_ability !== view.xi_ability && <> → {view.xi_lab_ability.toFixed(1)} in the lab</>}
            </small>
          )}
        </div>
      </header>

      <div className="ds-segment lab-source">
        {(["club", "custom", "synthetic"] as const).map((k) => (
          <button key={k} className={source === k ? "active" : ""} onClick={() => setSource(k)}>
            {k === "club" ? "Club" : k === "custom" ? "Custom XI" : "Synthetic"}
          </button>
        ))}
      </div>
      {source === "club" && <ClubPicker onPick={(id) => run(labApi.pickClub(team, id))} />}
      {source === "custom" && <CustomPicker team={team} side={side} run={run} />}
      {source === "synthetic" && <SyntheticPicker team={team} run={run} formations={cat.formations} />}

      {/* Tactic */}
      <div className="lab-block">
        <div className="lab-row">
          <label className="lab-inline">
            Shape
            <select value={tactic.formation} onChange={(e) => setTactic({ ...tactic, formation: e.target.value, shape: [], plans: [], style: null })}>
              {cat.formations.map((f) => (
                <option key={f}>{f}</option>
              ))}
            </select>
          </label>
          <label className="lab-inline">
            Without the ball
            <select value={tactic.oop_formation ?? ""} onChange={(e) => setTactic({ ...tactic, oop_formation: e.target.value || null, oop_shape: [] })}>
              <option value="">Same</option>
              {cat.formations.map((f) => (
                <option key={f}>{f}</option>
              ))}
            </select>
          </label>
        </div>
        {tcat && (
          <div className="lab-row">
            <label className="lab-inline">
              Style
              <select
                value=""
                onChange={(e) => {
                  const st = tcat.styles.find((s) => s.name === e.target.value);
                  if (st) setTactic({ ...st.tactic, style: st.name });
                }}
              >
                <option value="">{tactic.style ?? "Choose a style…"}</option>
                {tcat.styles.map((s) => (
                  <option key={s.name} value={s.name} title={s.description}>
                    {s.name}
                  </option>
                ))}
              </select>
            </label>
            <label className="lab-inline">
              Instructions
              <select
                value=""
                onChange={(e) => {
                  const pr = tcat.presets.find((s) => s.name === e.target.value);
                  if (pr) setTactic({ ...tactic, instructions: pr.instructions, style: null });
                }}
              >
                <option value="">Preset…</option>
                {tcat.presets.map((s) => (
                  <option key={s.name} value={s.name} title={s.description}>
                    {s.name}
                  </option>
                ))}
              </select>
            </label>
          </div>
        )}
        <div className="lab-row">
          <button className="secondary small" onClick={() => setShowTactic(true)}>
            Team instructions…
          </button>
          <ImportTactic onTactic={(t) => setTactic(t)} />
          <label className="lab-check" title="Drop a role a player does badly for his position's standard role, as AI managers do.">
            <input type="checkbox" checked={side.auto_roles} onChange={(e) => setSide({ ...side, auto_roles: e.target.checked })} /> AI roles
          </label>
          <label className="lab-check" title="Work out corner and free-kick routines when the tactic has none.">
            <input type="checkbox" checked={side.auto_set_pieces} onChange={(e) => setSide({ ...side, auto_set_pieces: e.target.checked })} /> Auto set pieces
          </label>
        </div>
      </div>

      {/* Line-up */}
      <div className="lab-lineup">
        {slots.map((s, k) => {
          const id = lineup[k] ?? null;
          const p = id !== null ? byId.get(id) : undefined;
          const plan = plans[k];
          const fits = roles.filter((r) => r.positions.includes(s.position) && r.phase !== "out_of_possession");
          const pis = instructionCount(plan);
          return (
            <div key={k} className={`lab-slot ${p?.edited ? "edited" : ""}`}>
              <span className="lab-pos">{s.position}</span>
              <select value={id ?? ""} onChange={(e) => setSlot(k, e.target.value ? Number(e.target.value) : null)}>
                <option value="">Best available</option>
                {players.map((q) => (
                  <option key={q.id} value={q.id}>
                    {q.name} ({q.position}, {q.lab_ability})
                  </option>
                ))}
              </select>
              {fits.length > 0 && (
                <select className="lab-role" value={plan?.role ?? ""} onChange={(e) => setRole(k, e.target.value)} title={`Role: ${roleWords(plan, tcat)}`}>
                  {fits.map((r) => (
                    <option key={r.role} value={r.role} title={r.description}>
                      {r.name}
                    </option>
                  ))}
                </select>
              )}
              {fits.length === 0 && <span />}
              <button
                className={`link small lab-pi ${pis > 0 ? "set" : ""}`}
                disabled={!tcat}
                onClick={() => setPlanSlot(k)}
                title={`Roles with and without the ball, and player instructions${pis > 0 ? ` (${pis} set)` : ""}`}
              >
                PI{pis > 0 && ` ${pis}`}
              </button>
              {p ? (
                <button className="link small" onClick={() => setEditing(p.id)} title="Edit attributes">
                  {p.lab_ability}
                  {p.edited && "*"}
                </button>
              ) : (
                <span />
              )}
            </div>
          );
        })}
      </div>
      <div className="lab-bench">
        <small className="muted">Bench</small>
        {bench.map((id) => (
          <span key={id} className="lab-chip">
            <button className="link small" onClick={() => setEditing(id)}>
              {byId.get(id)?.name ?? id}
            </button>
            <button className="link small" aria-label="Take off the bench" onClick={() => setBench(bench.filter((b) => b !== id))}>
              ×
            </button>
          </span>
        ))}
        <select
          value=""
          onChange={(e) => {
            const id = Number(e.target.value);
            if (id) setBench([...bench, id]);
          }}
        >
          <option value="">Add…</option>
          {players
            .filter((p) => !lineup.includes(p.id) && !bench.includes(p.id))
            .map((p) => (
              <option key={p.id} value={p.id}>
                {p.name} ({p.position})
              </option>
            ))}
        </select>
      </div>

      <BulkBar team={team} run={run} cat={cat} />

      <details className="lab-block" open={showMore} onToggle={(e) => setShowMore((e.target as HTMLDetailsElement).open)}>
        <summary>Squad, fitness, mood and touchline</summary>
        <div className="lab-row">
          <label className="lab-check" title="The AI manager makes substitutions, shouts and plan changes for this side.">
            <input type="checkbox" checked={side.ai} onChange={(e) => setSide({ ...side, ai: e.target.checked })} /> AI runs the touchline
          </label>
          <label className="lab-check" title="Injured, suspended and tired players can be picked and start fresh.">
            <input type="checkbox" checked={side.ignore_availability} onChange={(e) => setSide({ ...side, ignore_availability: e.target.checked })} /> Ignore injuries and bans
          </label>
        </div>
        <Slider label="Kick-off fitness" min={0.3} max={1} step={0.05} value={side.condition} fmt={(v) => `${Math.round(v * 100)}%`} onDone={(v) => setSide({ ...side, condition: v })} />
        {(["mood", "fire", "focus"] as const).map((k) => (
          <Slider key={k} label={label(k)} min={-1} max={1} step={0.1} value={side.mood[k]} fmt={(v) => (v > 0 ? `+${v.toFixed(1)}` : v.toFixed(1))} onDone={(v) => setSide({ ...side, mood: { ...side.mood, [k]: v } })} />
        ))}
        <p className="muted small">Drill: how well the side knows each part of the plan (1 = fully drilled).</p>
        {(Object.keys(side.drill) as (keyof SideSetup["drill"])[]).map((k) => (
          <Slider key={k} label={label(k)} min={0} max={1} step={0.05} value={side.drill[k]} fmt={(v) => v.toFixed(2)} onDone={(v) => setSide({ ...side, drill: { ...side.drill, [k]: v } })} />
        ))}
        <Slider label="Talk power" min={0} max={2} step={0.1} value={side.pds.talk_power} fmt={(v) => `${v.toFixed(1)}×`} onDone={(v) => setSide({ ...side, pds: { talk_power: v } })} />
        <div className="lab-squad">
          {players.map((p) => (
            <button key={p.id} className={`lab-squad-row ${p.edited ? "edited" : ""}`} onClick={() => setEditing(p.id)}>
              <span className="lab-pos">{p.position}</span>
              <span>{p.name}</span>
              <span className="muted small">{p.virtual ? "lab" : p.club}</span>
              <span className={p.lab_ability !== p.ability ? "ds-changed-text" : ""}>{p.lab_ability}</span>
            </button>
          ))}
        </div>
      </details>

      {view?.warnings.map((w, i) => (
        <p key={i} className="lab-warning small">
          {w}
        </p>
      ))}

      {showTactic && (
        <Modal title={`${view?.name ?? sideTitle}: team instructions`} onClose={() => setShowTactic(false)} size="wide">
          <div className="ds-segment">
            {(["in", "transition", "out"] as const).map((p) => (
              <button key={p} className={phase === p ? "active" : ""} onClick={() => setPhase(p)}>
                {p === "in" ? "In possession" : p === "out" ? "Out of possession" : "Transition"}
              </button>
            ))}
          </div>
          <TeamInstructions value={tactic.instructions} phase={phase} onChange={(next: Instructions, commit: boolean) => commit && setTactic({ ...tactic, instructions: next, style: null })} />
        </Modal>
      )}
      {planSlot !== null && tcat && slots[planSlot] && (
        <PlanDialog
          title={`${view?.name ?? sideTitle}: ${slots[planSlot].position}${lineup[planSlot] != null ? ` ${byId.get(lineup[planSlot]!)?.name ?? ""}` : ""}, roles and player instructions`}
          plan={planAt(planSlot)}
          tcat={tcat}
          slot={slots[planSlot]}
          oopPosition={oopSlots[planSlot]?.position ?? slots[planSlot].position}
          ratings={lineup[planSlot] != null ? view?.tactic.role_ratings[lineup[planSlot]!] : undefined}
          likes={lineup[planSlot] != null ? view?.tactic.likes[lineup[planSlot]!] : undefined}
          dislikes={lineup[planSlot] != null ? view?.tactic.dislikes[lineup[planSlot]!] : undefined}
          opponents={view?.tactic.opponent?.players}
          teammates={slots.map((s, k) => ({ slot: k, label: `${s.position} ${lineup[k] != null ? (byId.get(lineup[k]!)?.name ?? "") : ""}`.trim() })).filter((t) => t.slot !== planSlot)}
          onApply={(next, rolesChanged) => setPlan(planSlot, next, rolesChanged)}
          onClose={() => setPlanSlot(null)}
        />
      )}
      {editing !== null && byId.get(editing) && <PlayerEditor team={team} player={byId.get(editing)!} cat={cat} side={side} run={run} onClose={() => setEditing(null)} />}
    </section>
  );
}

function Slider({ label, min, max, step, value, fmt, onDone }: { label: string; min: number; max: number; step: number; value: number; fmt: (v: number) => string; onDone: (v: number) => void }) {
  const [v, setV] = useState(value);
  useEffect(() => setV(value), [value]);
  return (
    <label className="lab-slider">
      <span>{label}</span>
      <input type="range" min={min} max={max} step={step} value={v} onChange={(e) => setV(Number(e.target.value))} onMouseUp={() => v !== value && onDone(v)} onKeyUp={() => v !== value && onDone(v)} onTouchEnd={() => v !== value && onDone(v)} />
      <span className="lab-slider-value">{fmt(v)}</span>
    </label>
  );
}

function ClubPicker({ onPick }: { onPick: (id: Id) => void }) {
  const [q, setQ] = useState("");
  const [rows, setRows] = useState<ClubRow[]>([]);
  useEffect(() => {
    const t = window.setTimeout(() => labApi.clubs(q).then(setRows).catch(() => setRows([])), 150);
    return () => window.clearTimeout(t);
  }, [q]);
  return (
    <div className="lab-picker">
      <input placeholder="Search clubs" value={q} onChange={(e) => setQ(e.target.value)} />
      <div className="lab-picker-list">
        {rows.slice(0, 40).map((c) => (
          <button key={c.id} className="lab-picker-row" onClick={() => onPick(c.id)} title={`${c.league}, ${c.nation}`}>
            <span className="lab-kit small" style={{ background: c.kit[0], borderColor: c.kit[1] }} />
            <span>{c.name}</span>
            <span className="muted small">{c.league}</span>
            <span className="muted small">{c.xi.toFixed(0)}</span>
          </button>
        ))}
      </div>
    </div>
  );
}

function CustomPicker({ team, side, run }: { team: 0 | 1; side: SideSetup; run: Busy }) {
  const [q, setQ] = useState("");
  const [pos, setPos] = useState<Position | "">("");
  const [rows, setRows] = useState<PlayerRow[]>([]);
  const [picked, setPicked] = useState<PlayerRow[]>([]);
  const [name, setName] = useState(side.source.kind === "custom" ? side.name : "Custom XI");
  useEffect(() => {
    const t = window.setTimeout(() => labApi.players(q, pos || null, 60).then(setRows).catch(() => setRows([])), 150);
    return () => window.clearTimeout(t);
  }, [q, pos]);
  const add = (p: PlayerRow) => !picked.some((x) => x.id === p.id) && setPicked([...picked, p]);
  return (
    <div className="lab-picker">
      <div className="lab-row">
        <input placeholder="Search any player" value={q} onChange={(e) => setQ(e.target.value)} />
        <select value={pos} onChange={(e) => setPos(e.target.value as Position | "")}>
          <option value="">Any position</option>
          {POSITIONS.map((p) => (
            <option key={p}>{p}</option>
          ))}
        </select>
      </div>
      <div className="lab-picker-list">
        {rows.map((p) => (
          <div key={p.id} className="lab-picker-row">
            <span className="lab-pos">{p.position}</span>
            <span>{p.name}</span>
            <span className="muted small">{p.club}</span>
            <span className="muted small">{p.ability}</span>
            <button className="link small" onClick={() => add(p)}>
              Add
            </button>
            {side.source.kind !== "club" && (
              <button className="link small" title="Add copies of this player to the side (lab only)" onClick={() => run(labApi.copyPlayer(team, p.id, 1))}>
                Copy
              </button>
            )}
          </div>
        ))}
      </div>
      {picked.length > 0 && (
        <div className="lab-picked">
          {picked.map((p) => (
            <span key={p.id} className="lab-chip">
              {p.position} {p.name}
              <button className="link small" onClick={() => setPicked(picked.filter((x) => x.id !== p.id))}>
                ×
              </button>
            </span>
          ))}
        </div>
      )}
      <div className="lab-row">
        <input value={name} onChange={(e) => setName(e.target.value)} style={{ width: 140 }} />
        <button className="small" disabled={picked.length < 11} onClick={() => run(labApi.custom(team, name, picked.map((p) => p.id))).then(() => setPicked([]))}>
          Use these {picked.length} players
        </button>
        {picked.length < 11 && <span className="muted small">Pick at least 11.</span>}
      </div>
    </div>
  );
}

function SyntheticPicker({ team, run, formations }: { team: 0 | 1; run: Busy; formations: string[] }) {
  const [level, setLevel] = useState(100);
  const [formation, setFormation] = useState("4-4-2");
  return (
    <div className="lab-picker">
      <p className="muted small">Eighteen made-up players with every attribute at one level, a neutral build and no traits: the cleanest test of the engine.</p>
      <label className="lab-slider">
        <span>Every attribute</span>
        <input type="range" min={1} max={200} value={level} onChange={(e) => setLevel(Number(e.target.value))} />
        <span className="lab-slider-value">{level}</span>
      </label>
      <div className="lab-row">
        <select value={formation} onChange={(e) => setFormation(e.target.value)}>
          {formations.map((f) => (
            <option key={f}>{f}</option>
          ))}
        </select>
        <button className="small" onClick={() => run(labApi.synthetic(team, level, `Level ${level}`, formation))}>
          Make the side
        </button>
      </div>
    </div>
  );
}

function ImportTactic({ onTactic }: { onTactic: (t: Tactic) => void }) {
  const [open, setOpen] = useState(false);
  const [text, setText] = useState("");
  const [error, setError] = useState<string | null>(null);
  if (!open)
    return (
      <button className="secondary small" onClick={() => setOpen(true)} title="Paste a tactic exported from Tactics (fsw_tactic)">
        Import tactic…
      </button>
    );
  return (
    <Modal title="Import a tactic" onClose={() => setOpen(false)}>
      <p className="muted small">Paste a tactic exported from the Tactics screen. Line-ups and player-specific orders stay behind.</p>
      <textarea rows={8} value={text} onChange={(e) => setText(e.target.value)} style={{ width: "100%" }} />
      {error && <p className="error small">{error}</p>}
      <div className="row end">
        <button
          onClick={() => {
            try {
              const v = JSON.parse(text);
              const t = (v && typeof v === "object" && "tactic" in v ? v.tactic : v) as Tactic;
              if (!t || typeof t.formation !== "string") throw new Error("That is not a tactic.");
              onTactic(t);
              setOpen(false);
            } catch (e) {
              setError(String(e));
            }
          }}
        >
          Use it
        </button>
      </div>
    </Modal>
  );
}

function BulkBar({ team, run, cat }: { team: 0 | 1; run: Busy; cat: LabCatalogue }) {
  const [who, setWho] = useState<"lineup" | "all" | string>("lineup");
  const [what, setWhat] = useState<string>("all");
  const [how, setHow] = useState<"percent" | "value" | "reset">("percent");
  const [amount, setAmount] = useState(120);
  const groups = Array.from(new Set(cat.attributes.map((a) => a[1])));
  const apply = () => {
    const players: PlayerScope = who === "lineup" ? { kind: "lineup" } : who === "all" ? { kind: "all" } : { kind: "positions", positions: [who as Position] };
    const attrs: AttrScope = what === "all" ? { kind: "all" } : what.startsWith("g:") ? { kind: "group", group: what.slice(2) } : { kind: "one", name: what };
    const change: Change = how === "percent" ? { kind: "percent", pct: amount } : how === "value" ? { kind: "value", value: Math.round(amount) } : { kind: "reset" };
    run(labApi.bulk(team, players, attrs, change));
  };
  return (
    <div className="lab-bulk">
      <select value={who} onChange={(e) => setWho(e.target.value)} title="Players">
        <option value="lineup">The XI</option>
        <option value="all">Everyone</option>
        {POSITIONS.map((p) => (
          <option key={p} value={p}>
            {p}s
          </option>
        ))}
      </select>
      <select value={what} onChange={(e) => setWhat(e.target.value)} title="Attributes">
        <option value="all">Every attribute</option>
        {groups.map((g) => (
          <option key={g} value={`g:${g}`}>
            {label(g)}
          </option>
        ))}
        {cat.attributes.map(([a]) => (
          <option key={a} value={a}>
            {label(a)}
          </option>
        ))}
      </select>
      <select value={how} onChange={(e) => setHow(e.target.value as typeof how)}>
        <option value="percent">to % of original</option>
        <option value="value">set to</option>
        <option value="reset">reset</option>
      </select>
      {how !== "reset" && <input type="number" min={1} max={how === "percent" ? 200 : 200} value={amount} onChange={(e) => setAmount(Number(e.target.value))} style={{ width: 64 }} />}
      <button className="secondary small" onClick={apply}>
        Apply
      </button>
    </div>
  );
}

function PlayerEditor({ team, player, cat, side, run, onClose }: { team: 0 | 1; player: PoolPlayer; cat: LabCatalogue; side: SideSetup; run: Busy; onClose: () => void }) {
  const [vals, setVals] = useState(player.value);
  useEffect(() => setVals(player.value), [player.value]);
  const [tw, setTw] = useState<Tweak>(player.tweak ?? { player: player.id });
  const ceilings = new Map(cat.ceilings.map((c) => [c.attr, c]));
  const groups = Array.from(new Set(cat.attributes.map((a) => a[1])));
  const commit = (i: number, v: number) => {
    const name = cat.attributes[i][0];
    if (v !== player.value[i]) run(labApi.edit(team, player.id, name, v));
  };
  const one: PlayerScope = { kind: "one", id: player.id };
  const saveTweak = (t: Tweak) => {
    setTw(t);
    run(labApi.tweak(team, t));
  };
  const num = (k: keyof Tweak, lo: number, hi: number, base: number, step = 1) => (
    <label className="lab-inline">
      {label(String(k))}
      <input
        type="number"
        min={lo}
        max={hi}
        step={step}
        value={(tw[k] as number | null | undefined) ?? base}
        onChange={(e) => setTw({ ...tw, [k]: Number(e.target.value) })}
        onBlur={() => saveTweak(tw)}
        style={{ width: 70 }}
      />
    </label>
  );
  return (
    <Modal
      title={
        <>
          {player.name} <small className="muted">{player.position}, {player.age}, {player.virtual ? "lab player" : player.club}</small>
        </>
      }
      onClose={onClose}
      size="huge"
    >
      <div className="lab-row">
        <span>
          Ability {player.ability}
          {player.lab_ability !== player.ability && <strong className="ds-changed-text"> → {player.lab_ability}</strong>}
        </span>
        <span className="ds-status-fill" />
        <button className="secondary small" onClick={() => run(labApi.bulk(team, one, { kind: "all" }, { kind: "percent", pct: 200 }))}>
          Everything ×2
        </button>
        <button className="secondary small" onClick={() => run(labApi.bulk(team, one, { kind: "all" }, { kind: "value", value: 1 }))}>
          Everything to 1
        </button>
        <button className="secondary small" onClick={() => run(labApi.bulk(team, one, { kind: "all" }, { kind: "reset" }))}>
          Reset
        </button>
      </div>
      <p className="muted small">Up to 200% of his own value (any value to 200 for lab players). Ability shown above 99 counts as 99; the engine plays the full value.</p>
      <div className="lab-attrs">
        {groups.map((g) => (
          <div key={g} className="lab-attr-group">
            <h4>{label(g)}</h4>
            {cat.attributes.map(([a, ag], i) =>
              ag !== g ? null : (
                <div key={a} className={`lab-attr ${vals[i] !== player.original[i] ? "edited" : ""}`}>
                  <span title={ceilings.get(a)?.note}>
                    {label(a)}
                    {ceilings.has(a) && <small className="muted"> (pays up to {ceilings.get(a)!.at})</small>}
                  </span>
                  <input
                    type="range"
                    min={1}
                    max={player.cap[i]}
                    value={vals[i]}
                    onChange={(e) => setVals(vals.map((x, j) => (j === i ? Number(e.target.value) : x)))}
                    onMouseUp={() => commit(i, vals[i])}
                    onKeyUp={() => commit(i, vals[i])}
                    onTouchEnd={() => commit(i, vals[i])}
                  />
                  <input
                    type="number"
                    min={1}
                    max={player.cap[i]}
                    value={vals[i]}
                    onChange={(e) => setVals(vals.map((x, j) => (j === i ? Math.max(1, Math.min(player.cap[i], Number(e.target.value) || 1)) : x)))}
                    onBlur={() => commit(i, vals[i])}
                  />
                  <small className="muted">{player.original[i] ? `${Math.round((vals[i] / player.original[i]) * 100)}%` : ""}</small>
                </div>
              ),
            )}
          </div>
        ))}
      </div>
      <h4>Lab tweaks</h4>
      <div className="lab-row wrap">
        <label className="lab-inline">
          Fitness at kick-off
          <input
            type="number"
            min={5}
            max={100}
            value={Math.round(((tw.condition ?? player.condition) || 1) * 100)}
            onChange={(e) => setTw({ ...tw, condition: Number(e.target.value) / 100 })}
            onBlur={() => saveTweak(tw)}
            style={{ width: 64 }}
          />
          %
        </label>
        {num("height_cm", 140, 230, player.height_cm)}
        {num("left_foot", 1, 100, player.left_foot)}
        {num("right_foot", 1, 100, player.right_foot)}
        {num("discipline", 1, 100, player.discipline)}
        {num("injury_proneness", 0, 100, player.injury_proneness)}
        {num("pds_sensitivity", 0.35, 1.65, 1, 0.05)}
        <label className="lab-check">
          <input type="checkbox" checked={!!tw.hothead} onChange={(e) => saveTweak({ ...tw, hothead: e.target.checked })} /> Hothead
        </label>
        <label className="lab-check">
          <input type="checkbox" checked={!!tw.debut} onChange={(e) => saveTweak({ ...tw, debut: e.target.checked })} /> Debut nerves
        </label>
        <button className="link small" onClick={() => saveTweak({ player: player.id })}>
          Clear tweaks
        </button>
      </div>
      {player.traits.length > 0 && (
        <p className="small">
          Traits:{" "}
          {player.traits.map((t) => (
            <label key={t} className="lab-check">
              <input
                type="checkbox"
                checked={(tw.traits ?? player.traits).includes(t)}
                onChange={(e) => {
                  const now = tw.traits ?? player.traits;
                  saveTweak({ ...tw, traits: e.target.checked ? [...now, t] : now.filter((x) => x !== t) });
                }}
              />{" "}
              {label(t)}
            </label>
          ))}
        </p>
      )}
      {side.source.kind !== "club" && (
        <p>
          <button className="secondary small" onClick={() => run(labApi.copyPlayer(team, player.id, 1))}>
            Add a copy of him to this side
          </button>
        </p>
      )}
    </Modal>
  );
}

export type { LabView };
