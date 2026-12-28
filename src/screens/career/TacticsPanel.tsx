import { useEffect, useMemo, useRef, useState } from "react";
import { api } from "../../api";
import type { Catalogue, Id, Instructions, KitView, LabView, PartnerKind, Partnership, Slot, SlotPlan, SquadRow, Tactic, TacticView } from "../../types";
import { LinkLines, RoleArrows } from "./tactics/BoardLayers";
import RolesTab from "./tactics/RolesTab";
import "./tactics/tactics-v2.css";
import Tabs from "../../ui/Tabs";
import { Familiarity, FitDots, mentalityName, PlanEditor, roleShort, TeamInstructions } from "./tactics/controls";
import LabTab from "./tactics/LabTab";
import MatchPlanTab from "./tactics/MatchPlanTab";
import OppositionTab from "./tactics/OppositionTab";
import SetPiecesTab from "./tactics/SetPiecesTab";
import ShapeBoard from "./tactics/ShapeBoard";
import { PITCH_SPOTS, spotLabel } from "../../ui/pitchSpots";
import { PlayerLink } from "../../ui/GameNav";
import { CustomRolePicker, FamiliarityParts, HeadToHead, LeanButtons, PaintZones, PhaseSetups, RunPicker, ShareTab } from "./tactics/TacticsPlus";
import TacticsV3Instructions from "./tactics/TacticsV3Instructions";
import TacticsV3Screen from "./tactics/TacticsV3Screen";
import TacticsV4Screen from "./tactics/TacticsV4Screen";
import { applyTeamInstructionChange } from "./tactics/instructionConflicts";
import {
  EMPTY_TACTICS_HISTORY,
  peekRedoLabel,
  peekUndoLabel,
  popTacticsRedo,
  popTacticsUndo,
  pushTacticsHistory,
  type TacticsHistoryState,
} from "./tactics/tacticsHistory";
import { usePrefs } from "../../ui/prefs";
import { academyApi } from "../../academy/api";
import {
  academyTrainingCandidate,
  markPlayerWithFirstTeam,
  type AcademyPromptCandidate,
} from "./tactics/academyTrainingPrompt";

const BENCH_SIZE = 7;
type View = "overview" | "fit" | "in" | "transition" | "out" | "set_pieces" | "opposition" | "plan" | "lab" | "share";

/** How two linked players work together, as the screen offers it. */
export const PARTNER_KINDS: [PartnerKind, string, string][] = [
  ["one_two", "Play off each other", "They look for each other first and move closer when the other has the ball."],
  ["overlap", "Overlap partners", "When the ball is on their side, the first runs outside and the second comes inside."],
  ["drop_and_run", "One drops, one runs", "The first drops short to receive while the second runs in behind."],
  ["switch_flanks", "Swap flanks", "Two wide players swap sides every few minutes to confuse their markers."],
  ["cover_pair", "Step up and cover", "Without the ball the first steps up to the attacker and the second drops behind to cover."],
];
type Phase = "ip" | "oop";

export default function TacticsPanel({
  refresh,
  onPlayer,
  team,
  embedded = false,
  mirrorLocked = false,
}: {
  refresh: number;
  onPlayer?: (id: Id) => void;
  team?: "senior" | "reserve" | "youth";
  embedded?: boolean;
  mirrorLocked?: boolean;
}) {
  const [prefs] = usePrefs();
  const isV4 = prefs.uiVersion === "v4";
  const isV3 = prefs.uiVersion === "v3" || isV4;
  const [view, setView] = useState<TacticView | null>(null);
  const [catalogue, setCatalogue] = useState<Catalogue | null>(null);
  const [squad, setSquad] = useState<SquadRow[]>([]);
  const [error, setError] = useState<string | null>(null);
  const [pending, setPending] = useState(false);
  const [tab, setTab] = useState<View>("overview");
  const [phase, setPhase] = useState<Phase>("ip");
  const [v3PitchMode, setV3PitchMode] = useState<"ip" | "oop" | "both">("both");
  const [selected, setSelected] = useState(0);
  const [saveName, setSaveName] = useState("");
  const [lab, setLab] = useState<LabView | null>(null);
  const [showMoves, setShowMoves] = useState(true);
  const [showChem, setShowChem] = useState(true);
  // Players snap to the named spots unless free placement is on (kept for next time).
  const [freePlace, setFreePlace] = useState(() => localStorage.getItem("fsw.tactics.free") === "1");
  const toggleFree = (on: boolean) => {
    setFreePlace(on);
    localStorage.setItem("fsw.tactics.free", on ? "1" : "0");
  };
  const [partnerWith, setPartnerWith] = useState<number | "">("");
  const [partnerKind, setPartnerKind] = useState<PartnerKind>("one_two");
  const [note, setNote] = useState<string | null>(null);
  const [competition, setCompetition] = useState<Id | undefined>(undefined);
  const [kit, setKit] = useState<KitView | null>(null);
  const [history, setHistory] = useState<TacticsHistoryState>(EMPTY_TACTICS_HISTORY);
  const [academyPrompt, setAcademyPrompt] = useState<AcademyPromptCandidate | null>(null);
  const [academyNotice, setAcademyNotice] = useState<string | null>(null);
  const [academyBusy, setAcademyBusy] = useState(false);
  const dismissedAcademyRef = useRef<Set<Id>>(new Set());
  const instrBaseRef = useRef<Tactic | null>(null);
  const reloadView = () => api.tacticView(team).then(setView).catch((e) => setError(String(e)));

  useEffect(() => {
    setHistory(EMPTY_TACTICS_HISTORY);
    setAcademyPrompt(null);
    setAcademyNotice(null);
    dismissedAcademyRef.current = new Set();
    instrBaseRef.current = null;
  }, [team]);

  useEffect(() => {
    api.tacticView(team).then(setView).catch((e) => setError(String(e)));
    api.squad(undefined, team).then(setSquad);
  }, [refresh, team]);
  useEffect(() => {
    api.tacticsCatalogue().then(setCatalogue);
    api
      .careerHeader()
      .then((h) => {
        setCompetition(h.competition_id);
        setKit(h.kit);
      })
      .catch(() => {});
  }, []);
  // The analyst's view is worked out on demand and again after each change.
  const needsLab = tab === "lab" || tab === "set_pieces" || tab === "plan";
  useEffect(() => {
    if (needsLab) api.tacticsLab().then(setLab).catch((e) => setError(String(e)));
  }, [needsLab, view, refresh]);

  const byId = useMemo(() => new Map(squad.map((p) => [p.id, p])), [squad]);
  if (!view || !catalogue) return <p className="muted">{error ?? "Loading tactics…"}</p>;
  const { tactic, editable } = view;
  const disabled = !editable || pending;
  const lineup = tactic.auto_select ? view.lineup : tactic.lineup.length === view.slots.length ? tactic.lineup : view.lineup;
  const bench = tactic.auto_select ? view.bench : tactic.bench;
  const roleName = (r: string | null | undefined) => (r ? (catalogue.roles.find((x) => x.role === r)?.name ?? r) : "");

  async function run(p: Promise<TacticView>) {
    setPending(true);
    setError(null);
    try {
      setView(await p);
    } catch (e) {
      setError(String(e));
    } finally {
      setPending(false);
    }
  }
  const commitWithLabel = (next: Tactic, label: string, baseOverride?: Tactic) => {
    const prev = baseOverride ?? tactic;
    setHistory((h) => pushTacticsHistory(h, prev, next, label));
    return run(api.setTactic(next, team));
  };
  const commit = (next: Tactic) => {
    const label =
      next.formation !== tactic.formation
        ? `Change formation to ${next.formation}`
        : next.lineup.length > 0 && next.lineup.every((id) => id === null) && tactic.lineup.some((id) => id !== null)
          ? "Clear XI"
          : next.shape.length === 0 && tactic.shape.length > 0
            ? "Reset shape"
            : "Update tactic";
    return commitWithLabel(next, label);
  };

  const handleUndo = () => {
    instrBaseRef.current = null;
    const res = popTacticsUndo(history, tactic);
    if (!res) return;
    setHistory(res.state);
    setNote(`Undid: ${res.label}`);
    void run(api.setTactic(res.nextTactic, team));
  };

  const handleRedo = () => {
    instrBaseRef.current = null;
    const res = popTacticsRedo(history, tactic);
    if (!res) return;
    setHistory(res.state);
    setNote(`Redid: ${res.label}`);
    void run(api.setTactic(res.nextTactic, team));
  };

  const loadSavedWithHistory = (name: string) => {
    const prev = tactic;
    setPending(true);
    setError(null);
    api
      .savedTactic("load", name, team)
      .then((nextView) => {
        setHistory((h) => pushTacticsHistory(h, prev, nextView.tactic, `Load "${name}"`));
        setView(nextView);
      })
      .catch((e) => setError(String(e)))
      .finally(() => setPending(false));
  };

  const setInstructions = (candidate: Instructions, now: boolean) => {
    if (!now && instrBaseRef.current === null) {
      instrBaseRef.current = tactic;
    }
    const { next, cleared } = applyTeamInstructionChange(tactic.instructions, candidate);
    if (cleared.length > 0) setNote(`Replaced conflicting instruction: ${cleared.join(" & ")}.`);
    const t = { ...tactic, instructions: next, style: null };
    setView({ ...view, tactic: t });
    if (now) {
      const prev = instrBaseRef.current ?? tactic;
      instrBaseRef.current = null;
      const label =
        prev.instructions.mentality !== next.mentality
          ? `Mentality: ${mentalityName(next.mentality)}`
          : "Update instructions";
      void commitWithLabel(t, label, prev);
    }
  };

  const unavailable = (p: SquadRow) => p.injury_days > 0 || p.suspended > 0 || Boolean(p.on_leave_until);
  const name = (id: Id | null) => (id === null ? "Nobody" : (byId.get(id)?.name ?? "?"));
  const short = (id: Id | null | undefined) => (id == null ? "—" : (byId.get(id)?.name ?? "?").split(" ").slice(-1)[0]);

  const maybePromptAcademyTraining = (id: Id | null) => {
    const candidate = academyTrainingCandidate(id !== null ? byId.get(id) : undefined, {
      team,
      editable: editable && !mirrorLocked,
      dismissedIds: dismissedAcademyRef.current,
    });
    if (candidate) {
      setAcademyNotice(null);
      setAcademyPrompt(candidate);
    }
  };

  async function acceptAcademyFirstTeam() {
    if (!academyPrompt || academyBusy) return;
    const target = academyPrompt;
    setAcademyBusy(true);
    setError(null);
    try {
      const res = await academyApi.change({ kind: "first_team", player_id: target.id, on: true });
      setSquad((prev) => markPlayerWithFirstTeam(prev, target.id, true));
      setAcademyPrompt(null);
      const msg = res.message || `${target.name} will train with the first team.`;
      setNote(msg);
      setAcademyNotice(msg);
    } catch (e) {
      setError(String(e));
    } finally {
      setAcademyBusy(false);
    }
  }

  function dismissAcademyFirstTeam() {
    if (!academyPrompt) return;
    dismissedAcademyRef.current.add(academyPrompt.id);
    setAcademyPrompt(null);
  }

  function setSlot(i: number, id: Id | null) {
    const next = [...lineup];
    const j = id === null ? -1 : next.indexOf(id);
    if (j >= 0) next[j] = next[i];
    next[i] = id;
    maybePromptAcademyTraining(id);
    void commitWithLabel(
      { ...tactic, auto_select: false, lineup: next, bench: bench.filter((b) => b !== id) },
      id === null ? `Clear ${short(lineup[i])}` : `Pick ${short(id)}`,
    );
  }

  function swapSlots(a: number, b: number) {
    if (a === b || a < 0 || b < 0 || a >= lineup.length || b >= lineup.length) return;
    const next = [...lineup];
    const tmp = next[a];
    next[a] = next[b];
    next[b] = tmp;
    void commitWithLabel({ ...tactic, auto_select: false, lineup: next, bench }, `Swap ${short(lineup[a])} & ${short(lineup[b])}`);
  }

  function setBench(i: number, id: Id | null) {
    const next = [...bench];
    while (next.length < BENCH_SIZE) next.push(-1);
    next[i] = id ?? -1;
    maybePromptAcademyTraining(id);
    void commitWithLabel(
      { ...tactic, auto_select: false, lineup, bench: next.filter((b, k) => b >= 0 && next.indexOf(b) === k) },
      "Update substitutes",
    );
  }

  function setPlan(i: number, plan: SlotPlan) {
    const plans = view!.slots.map((_, k) => tactic.plans[k] ?? plan);
    plans[i] = plan;
    void commitWithLabel({ ...tactic, plans, style: null }, "Update player role");
  }

  /** Compute updated tactic after dragging slot `i` to `(x, y)` in the given phase. */
  function computeMovedTactic(targetPhase: Phase, i: number, x: number, y: number): { next: Tactic; note?: string } {
    const base: Slot[] = targetPhase === "ip" ? view!.slots : view!.oop_slots;
    const shape = base.map((s, k) => {
      if (k !== i) return s;
      // Keep goalkeeper as GK; infer outfield slot position from the nearest pitch spot.
      if (s.position === "GK") return { ...s, x, y };
      const outfieldSpots = PITCH_SPOTS.filter((p) => p.position !== "GK");
      const near = outfieldSpots.reduce((best, p) => {
        const da = Math.hypot((p.x - x) / 0.82, p.y - y);
        const db = Math.hypot((best.x - x) / 0.82, best.y - y);
        return da < db ? p : best;
      }, outfieldSpots[0]);
      return { ...s, x, y, position: near.position };
    });

    // Match the 10 outfield players against every known formation layout to pick the closest formation.
    const outfield = shape.filter((s, k) => !(k === 0 && s.position === "GK"));
    let bestFormation = targetPhase === "ip" ? tactic.formation : (tactic.oop_formation ?? tactic.formation);
    let bestScore = Number.POSITIVE_INFINITY;
    for (const [name, layout] of catalogue!.layouts) {
      const target = layout.filter((s, k) => !(k === 0 && s.position === "GK"));
      if (target.length !== outfield.length) continue;
      // Greedy minimum-distance assignment between dragged slots and canonical formation slots.
      const used = new Array(target.length).fill(false);
      let score = 0;
      const pairs: [number, number, number][] = [];
      for (let a = 0; a < outfield.length; a++) {
        for (let b = 0; b < target.length; b++) {
          const dx = (outfield[a].x - target[b].x) / 0.82;
          const dy = outfield[a].y - target[b].y;
          const posPenalty = outfield[a].position === target[b].position ? 0 : 0.04;
          pairs.push([dx * dx + dy * dy + posPenalty, a, b]);
        }
      }
      pairs.sort((p, q) => p[0] - q[0]);
      const matchedA = new Array(outfield.length).fill(false);
      let count = 0;
      for (const [cost, a, b] of pairs) {
        if (matchedA[a] || used[b]) continue;
        matchedA[a] = true;
        used[b] = true;
        score += cost;
        if (++count === outfield.length) break;
      }
      if (score < bestScore) {
        bestScore = score;
        bestFormation = name;
      }
    }

    // Reassign slot role to a valid default if the dragged position changed and old role no longer fits.
    const movedPos = shape[i]?.position;
    let plans = tactic.plans;
    if (movedPos && plans[i]) {
      const curPlan = plans[i];
      const defRole = catalogue!.defaults.find(([pos]) => pos === movedPos)?.[1];
      if (targetPhase === "ip") {
        const curRoleEntry = catalogue!.roles.find((r) => r.role === curPlan.role);
        if (defRole && (!curRoleEntry || !curRoleEntry.positions.includes(movedPos))) {
          plans = plans.map((p, k) => (k === i ? { ...p, role: defRole } : p));
        }
      } else {
        const curOop = curPlan.oop_role ?? curPlan.role;
        const curRoleEntry = catalogue!.roles.find((r) => r.role === curOop);
        if (defRole && (!curRoleEntry || !curRoleEntry.positions.includes(movedPos))) {
          plans = plans.map((p, k) => (k === i ? { ...p, oop_role: defRole } : p));
        }
      }
    }

    if (targetPhase === "ip") {
      const changedForm = bestFormation !== tactic.formation;
      return {
        next: { ...tactic, formation: bestFormation, shape, plans, style: null },
        note: changedForm ? `Formation updated to ${bestFormation}.` : undefined,
      };
    } else {
      const nextOop = bestFormation === tactic.formation ? null : bestFormation;
      return {
        next: { ...tactic, oop_formation: nextOop, oop_shape: shape, plans, style: null },
        note: nextOop !== tactic.oop_formation ? `Out-of-possession shape updated to ${bestFormation}.` : undefined,
      };
    }
  }

  /** Drag a player to a new spot in one of the two shapes, auto-updating the formation name. */
  function moveSlotFor(targetPhase: Phase, i: number, x: number, y: number) {
    const { next, note: msg } = computeMovedTactic(targetPhase, i, x, y);
    if (msg) setNote(msg);
    void commitWithLabel(next, "Move position");
  }

  /** Drop a squad player onto an empty pitch spot by moving the nearest vacant outfield slot there and assigning them. */
  function assignPlayerToEmptySpot(targetPhase: Phase, x: number, y: number, playerId: Id) {
    const base: Slot[] = targetPhase === "ip" ? view!.slots : view!.oop_slots;
    const vacantIndices = lineup
      .map((id, k) => (k !== 0 && id === null ? k : -1))
      .filter((k) => k >= 0);
    if (vacantIndices.length === 0) return;

    // Pick the vacant outfield slot closest to the dropped tactical spot.
    const vacantIdx = vacantIndices.reduce((best, k) => {
      const sb = base[best];
      const sk = base[k];
      const db = Math.hypot((sb.x - x) / 0.82, sb.y - y);
      const dk = Math.hypot((sk.x - x) / 0.82, sk.y - y);
      return dk < db ? k : best;
    }, vacantIndices[0]);

    const { next, note: msg } = computeMovedTactic(targetPhase, vacantIdx, x, y);
    const nextLineup = [...lineup];
    const prevIdx = nextLineup.indexOf(playerId);
    if (prevIdx >= 0) nextLineup[prevIdx] = null;
    nextLineup[vacantIdx] = playerId;
    if (msg) setNote(msg);
    maybePromptAcademyTraining(playerId);
    void commitWithLabel(
      {
        ...next,
        auto_select: false,
        lineup: nextLineup,
        bench: bench.filter((b) => b !== playerId),
      },
      `Assign ${short(playerId)}`,
    );
  }

  function applyStyle(styleName: string) {
    const s = catalogue!.styles.find((x) => x.name === styleName);
    if (!s) return;
    const sameShape = s.tactic.formation === tactic.formation;
    void commitWithLabel(
      {
        ...tactic,
        formation: s.tactic.formation,
        oop_formation: s.tactic.oop_formation,
        shape: [],
        oop_shape: [],
        instructions: s.tactic.instructions,
        plans: s.tactic.plans,
        style: s.name,
        lineup: sameShape ? tactic.lineup : [],
        auto_select: sameShape ? tactic.auto_select : true,
      },
      `Style: ${s.name}`,
    );
  }

  const slots = view.slots;
  const oopSlots = view.oop_slots;
  const slot = slots[selected] ?? slots[0];
  const oopSlot = oopSlots[selected] ?? slot;
  const plan = tactic.plans[selected];
  const inSlot = lineup[selected] ?? null;
  const ratingFor = (id: Id | null, role: string | null | undefined) => (id == null || !role ? undefined : view.role_ratings[id]?.[role]);
  const oopRoleOf = (k: number) => {
    const p = tactic.plans[k];
    if (!p) return null;
    if (p.oop_role) return p.oop_role;
    const ip = catalogue.roles.find((r) => r.role === p.role);
    const op = oopSlots[k]?.position ?? slots[k].position;
    return ip && ip.phase === "both" && ip.positions.includes(op) ? p.role : (catalogue.defaults.find(([pos]) => pos === op)?.[1] ?? p.role);
  };
  const partnerships: Partnership[] = tactic.instructions.advanced.partnerships ?? [];
  const setPartnerships = (list: Partnership[]) => commit({ ...tactic, instructions: { ...tactic.instructions, advanced: { ...tactic.instructions.advanced, partnerships: list } }, style: null });
  const roleEntry = (r: string | null | undefined) => (r ? catalogue.roles.find((x) => x.role === r) : undefined);
  const mine = partnerships.map((p, k) => [p, k] as const).filter(([p]) => p.a === selected || p.b === selected);
  const slotLabel = (k: number) => `${slots[k]?.position ?? ""} ${lineup[k] != null ? short(lineup[k]) : ""}`.trim();
  const weakSpots = view.fit.filter((f) => f.warning).length;
  const customIp = tactic.shape.length > 0;
  const customOop = tactic.oop_shape.length > 0;

  const picker = (value: Id | null, onPick: (id: Id | null) => void, label: string, role?: string) => (
    <select aria-label={label} value={value ?? ""} disabled={disabled} onChange={(e) => onPick(e.target.value === "" ? null : Number(e.target.value))}>
      <option value="">—</option>
      {squad
        .filter((p) => !p.loaned_to)
        .map((p) => {
          const fit = role ? view.role_ratings[p.id]?.[role] : undefined;
          return (
            <option key={p.id} value={p.id} disabled={unavailable(p)}>
              {p.position} {p.name} ({fit !== undefined ? `fit ${fit}` : p.ability}){unavailable(p) ? " unavailable" : ""}
            </option>
          );
        })}
    </select>
  );

  const isSubTeam = !!team && team !== "senior";
  const isPhaseSubTab = tab === "in" || tab === "transition" || tab === "out";
  const showV4Overview = isV4 && (tab === "overview" || isPhaseSubTab);
  const showV3Overview = isV3 && !isV4 && tab === "overview";

  return (
    <>
      {!isV3 && (
      <>
      <header className="page-head spread">
        {!isSubTeam && <h1>Tactics</h1>}
        <div className="row tight" style={{ flexWrap: "wrap" }}>
          {!editable && <span className="muted">The manager picks the team. You can see the plan here.</span>}
          <label className="field" data-tip="A complete way of playing: shape, instructions and roles. Your line-up stays when the shape is the same.">
            <span className="muted small">Playing style</span>
            <select value={tactic.style ?? ""} disabled={disabled} onChange={(e) => applyStyle(e.target.value)}>
              <option value="">{tactic.style ? tactic.style : "Custom"}</option>
              {catalogue.styles.map((s) => (
                <option key={s.name} value={s.name} title={s.description}>
                  {s.name}
                </option>
              ))}
            </select>
          </label>
          <label className="field" data-tip="The team's shape with the ball. Changing it resets the line-up, the roles and any custom spots.">
            <span className="muted small">With the ball</span>
            <select value={tactic.formation} disabled={disabled} onChange={(e) => commit({ ...tactic, formation: e.target.value, shape: [], oop_shape: [], lineup: [], bench: [], plans: [], style: null })}>
              {view.formations.map((f) => (
                <option key={f}>{f}</option>
              ))}
            </select>
          </label>
          <label className="field" data-tip="The shape the team drops into without the ball. Each player moves to the nearest spot of the new shape.">
            <span className="muted small">Without the ball</span>
            <select value={tactic.oop_formation ?? ""} disabled={disabled} onChange={(e) => commit({ ...tactic, oop_formation: e.target.value || null, oop_shape: [], style: null })}>
              <option value="">Same shape</option>
              {view.formations.map((f) => (
                <option key={f}>{f}</option>
              ))}
            </select>
          </label>
          <span className="field">
            <span className="muted small">Familiarity</span>
            {view.areas ? <FamiliarityParts areas={view.areas} /> : <Familiarity value={view.familiarity} label="Team familiarity with these shapes" />}
          </span>
        </div>
      </header>
      <div className="row tight saved-tactics" style={{ flexWrap: "wrap", marginBottom: 8 }}>
        <span className="muted small">Saved tactics ({view.saved.length}/{catalogue.max_saved})</span>
        {view.saved.map((n) => (
          <span key={n} className="chip-group">
            <button className="secondary small" disabled={disabled} onClick={() => run(api.savedTactic("load", n, team))} data-tip="Switch to this tactic. The current one is not kept unless saved.">
              {n}
            </button>
            <button className="secondary small" disabled={disabled} onClick={() => run(api.savedTactic("delete", n, team))} aria-label={`Delete ${n}`} data-tip="Delete this saved tactic">
              ✕
            </button>
          </span>
        ))}
        {editable && (
          <form
            className="row tight"
            onSubmit={(e) => {
              e.preventDefault();
              if (saveName.trim()) run(api.savedTactic("save", saveName.trim(), team)).then(() => setSaveName(""));
            }}
          >
            <input value={saveName} maxLength={24} placeholder="Name this tactic" onChange={(e) => setSaveName(e.target.value)} aria-label="Tactic name" />
            <button className="secondary small" disabled={disabled || !saveName.trim() || (view.saved.length >= catalogue.max_saved && !view.saved.includes(saveName.trim()))}>
              Save
            </button>
          </form>
        )}
        {editable && !isSubTeam && <LeanButtons disabled={disabled} onDone={(m) => (setNote(m), reloadView())} />}
        {note && <span className="muted small">{note}</span>}
        {error && <span className="error">{error}</span>}
      </div>
      </>
      )}
      <Tabs
        header={!embedded}
        variant={embedded ? "underline" : "default"}
        value={isV4 && isPhaseSubTab ? "overview" : tab}
        onChange={setTab}
        tabs={
          isV4
            ? [
                ["overview", "Shape & Instructions", undefined, "Formation, phase shapes, team instructions, roles and squad selection"],
                ["fit", "Roles & Fit", weakSpots || undefined, "Squad fit check for this tactic and a guide to every role"],
                ["set_pieces", "Set Pieces", tactic.set_pieces.routines.length || undefined, "Takers, routines and defending set pieces"],
                ["opposition", "Opposition", tactic.opposition.length || undefined, "Instructions about the opponent's players"],
                ["plan", "Match Plan", tactic.match_plan.rules.length + tactic.match_plan.subs.length || undefined, "Changes the team makes by itself during matches, and planned substitutions"],
                ["lab", "Analysis", lab?.review.conflicts.length || undefined, "The next opponent, head-to-head, a review of the tactic, recommendations, test matches and past matches"],
                ["share", "Share & Workshop", undefined, "Share codes for tactics and roles, and your Workshop library"],
              ]
            : [
                ["overview", "Shape and roles", undefined, "Both shapes, the line-up, roles and player instructions"],
                ["fit", "Roles and fit", weakSpots || undefined, "Squad fit check for this tactic and a guide to every role"],
                ["in", "In possession", mentalityName(tactic.instructions.mentality), "How the team attacks"],
                ["transition", "In transition", undefined, "The moments the ball changes hands"],
                ["out", "Out of possession", undefined, "How the team defends"],
                ["set_pieces", "Set pieces", tactic.set_pieces.routines.length || undefined, "Takers, routines and defending set pieces"],
                ["opposition", "Opposition", tactic.opposition.length || undefined, "Instructions about the opponent's players"],
                ["plan", "Match plan", tactic.match_plan.rules.length + tactic.match_plan.subs.length || undefined, "Changes the team makes by itself during matches, and planned substitutions"],
                ["lab", "Analysis", lab?.review.conflicts.length || undefined, "The next opponent, head-to-head, a review of the tactic, recommendations, test matches and past matches"],
                ["share", "Share and Workshop", undefined, "Share codes for tactics and roles, and your Workshop library"],
              ]
        }
      />

      {mirrorLocked && (
        <div className="yth-mirror-lock" role="status">
          <span>
            <strong>Mirroring First Team tactic ({tactic.formation})</strong> — tactical shape & instructions follow your senior setup. Untick <em>Mirror 1st team tactic</em> to customize.
          </span>
        </div>
      )}

      {academyPrompt && (
        <div className="tactics-academy-prompt" role="status" aria-live="polite">
          <span className="tactics-academy-prompt-copy">
            <strong>{academyPrompt.name}</strong>
            <span className="muted small">({academyPrompt.position} · Academy)</span>
            <span>trains with the academy. Also train with the first team?</span>
          </span>
          <span className="tactics-academy-prompt-actions">
            <button type="button" className="small" disabled={academyBusy} onClick={() => void acceptAcademyFirstTeam()}>
              {academyBusy ? "Moving…" : "Yes, train with first team"}
            </button>
            <button type="button" className="secondary small" disabled={academyBusy} onClick={dismissAcademyFirstTeam}>
              Keep in Academy
            </button>
          </span>
        </div>
      )}

      {!academyPrompt && academyNotice && (
        <div className="tactics-academy-prompt" role="status" aria-live="polite">
          <span>{academyNotice}</span>
          <button
            type="button"
            className="secondary small"
            aria-label="Dismiss training notice"
            onClick={() => setAcademyNotice(null)}
          >
            Dismiss
          </button>
        </div>
      )}

      {showV4Overview && (
        <>
          {error && <p className="error small" style={{ margin: "0 0 8px" }}>{error}</p>}
          <TacticsV4Screen
            view={view}
            catalogue={catalogue}
            squad={squad}
            lineup={lineup}
            bench={bench}
            kit={kit ?? undefined}
            disabled={disabled || mirrorLocked}
            editable={editable && !mirrorLocked}
            nextFixtureLabel={view.opponent ? `vs ${view.opponent.name} (${view.opponent.formation})` : null}
            onPlayer={onPlayer}
            onCommit={commit}
            onSetInstructions={setInstructions}
            onApplyStyle={applyStyle}
            onSetSlot={setSlot}
            onSwapSlots={swapSlots}
            onMoveSlot={(targetPhase, slotIndex, x, y) => moveSlotFor(targetPhase, slotIndex, x, y)}
            onAssignToEmptySpot={assignPlayerToEmptySpot}
            onSetBench={setBench}
            onSetPlan={setPlan}
            onLoadSaved={loadSavedWithHistory}
            onSaveNamed={(n) => run(api.savedTactic("save", n, team))}
            onDeleteSaved={(n) => run(api.savedTactic("delete", n, team))}
            onOpenAnalysis={() => setTab("lab")}
            canUndo={history.past.length > 0}
            canRedo={history.future.length > 0}
            undoLabel={peekUndoLabel(history)}
            redoLabel={peekRedoLabel(history)}
            onUndo={handleUndo}
            onRedo={handleRedo}
          />
        </>
      )}

      {showV3Overview && (
        <>
          {error && <p className="error small" style={{ margin: "0 0 8px" }}>{error}</p>}
          <TacticsV3Screen
            view={view}
            catalogue={catalogue}
            squad={squad}
            lineup={lineup}
            bench={bench}
            kit={kit ?? undefined}
            disabled={disabled}
            editable={editable}
            onPlayer={onPlayer}
            onCommit={commit}
            onSetInstructions={setInstructions}
            onApplyStyle={applyStyle}
            onSetSlot={setSlot}
            onSwapSlots={swapSlots}
            onMoveSlot={(targetPhase, slotIndex, x, y) => moveSlotFor(targetPhase, slotIndex, x, y)}
            onAssignToEmptySpot={assignPlayerToEmptySpot}
            onSetBench={setBench}
            onSetPlan={setPlan}
            onLoadSaved={(n) => run(api.savedTactic("load", n, team))}
            onSaveNamed={(n) => run(api.savedTactic("save", n, team))}
            onDeleteSaved={(n) => run(api.savedTactic("delete", n, team))}
            onOpenAnalysis={() => setTab("lab")}
          />
        </>
      )}

      {tab === "overview" && !isV3 && (
        <div className={`tactics-board ${isV3 && v3PitchMode === "both" ? "v3-dual-layout" : ""}`}>
          <section className={`card ${isV3 ? "v3-pitch-card" : ""}`}>
            <div className="row tight spread">
              {isV3 ? (
                <span className="seg v3-pitch-seg">
                  <button
                    className={v3PitchMode === "ip" ? "on" : ""}
                    onClick={() => {
                      setV3PitchMode("ip");
                      setPhase("ip");
                    }}
                    data-tip="Where each player stands when the team has the ball"
                  >
                    In Possession
                  </button>
                  <button
                    className={v3PitchMode === "oop" ? "on" : ""}
                    onClick={() => {
                      setV3PitchMode("oop");
                      setPhase("oop");
                    }}
                    data-tip="Where each player stands when the opponent has the ball"
                  >
                    Out of Possession
                  </button>
                  <button
                    className={v3PitchMode === "both" ? "on" : ""}
                    onClick={() => setV3PitchMode("both")}
                    data-tip="View In Possession and Out of Possession shapes side by side"
                  >
                    Both
                  </button>
                </span>
              ) : (
                <span className="seg">
                  <button className={phase === "ip" ? "on" : ""} onClick={() => setPhase("ip")} data-tip="Where each player stands when the team has the ball">
                    With the ball
                  </button>
                  <button className={phase === "oop" ? "on" : ""} onClick={() => setPhase("oop")} data-tip="Where each player stands when the opponent has the ball">
                    Without the ball
                  </button>
                </span>
              )}
              {editable && (phase === "ip" ? customIp : customOop) && (
                <button className="secondary small" disabled={disabled} onClick={() => commit(phase === "ip" ? { ...tactic, shape: [] } : { ...tactic, oop_shape: [] })}>
                  Reset spots
                </button>
              )}
            </div>
            <label className="check" data-tip="Before every match, the strongest available player is picked for each position.">
              <input type="checkbox" checked={tactic.auto_select} disabled={disabled} onChange={(e) => commit({ ...tactic, auto_select: e.target.checked, lineup: view.lineup, bench: view.bench })} />
              Pick the strongest fit eleven for me
            </label>
            <div className="board-toggles row tight">
              <label className="toggle" data-tip="Arrows show where each role moves: gold with the ball, red dashes without it.">
                <input type="checkbox" checked={showMoves} onChange={(e) => setShowMoves(e.target.checked)} /> Role movement
              </label>
              <label className="toggle" data-tip="Green lines join roles that work well together, red dashes roles that clash, blue lines your partnerships.">
                <input type="checkbox" checked={showChem} onChange={(e) => setShowChem(e.target.checked)} /> Chemistry and partnerships
              </label>
              <label className="toggle" data-tip="Off: a dragged player snaps to the nearest named spot (LCB, CDM, LAM, SS...). On: he stays exactly where you let go.">
                <input type="checkbox" checked={freePlace} onChange={(e) => toggleFree(e.target.checked)} /> Free placement
              </label>
            </div>
            {(() => {
              const renderPitch = (targetPhase: Phase, showPhaseBadge: boolean) => {
                const boardSlots = targetPhase === "ip" ? slots : oopSlots;
                const otherSlots = targetPhase === "ip" ? oopSlots : slots;
                const rolesForBoard = boardSlots.map((_, k) => roleEntry(targetPhase === "ip" ? tactic.plans[k]?.role : oopRoleOf(k)));
                return (
                  <div className={`v3-pitch-pane ${showPhaseBadge ? "has-badge" : ""}`}>
                    <ShapeBoard
                      className={isV3 ? "v3-emerald-pitch" : undefined}
                      layers={
                        <>
                          <LinkLines slots={boardSlots} links={view.chemistry} partnerships={partnerships} showChemistry={showChem} showPartners={showChem} />
                          {showMoves && <RoleArrows slots={boardSlots} roles={rolesForBoard} phase={targetPhase === "ip" ? "ball" : "def"} selected={selected} />}
                        </>
                      }
                      slots={boardSlots}
                      other={showPhaseBadge ? undefined : otherSlots}
                      selected={selected}
                      onSelect={(idx) => {
                        setPhase(targetPhase);
                        setSelected(idx);
                      }}
                      onMove={editable && !pending ? (idx, x, y) => moveSlotFor(targetPhase, idx, x, y) : undefined}
                      snapToSpots={!freePlace}
                      label={(i) => {
                        const s = boardSlots[i];
                        const id = lineup[i] ?? null;
                        const p = id !== null ? byId.get(id) : undefined;
                        const pl = tactic.plans[i];
                        const role = targetPhase === "ip" ? pl?.role : oopRoleOf(i);
                        const fit = ratingFor(id, role);
                        const off = !!p && p.position !== slots[i].position && !p.other_positions.includes(slots[i].position);
                        const fam = view.role_familiarity[i];
                        const roleCode = role ? roleShort(roleName(role)) : spotLabel(s.x, s.y, s.position);

                        if (isV3) {
                          return {
                            off,
                            tip: `${roleName(pl?.role)} with the ball, ${roleName(oopRoleOf(i))} without${fit !== undefined ? `\nRole fit ${fit}` : ""}${fam ? `\nKnows the roles: ${Math.round(fam[0] * 100)}% / ${Math.round(fam[1] * 100)}%` : ""}${off ? "\nPlaying out of position" : ""}${editable && i > 0 ? "\nDrag to move this spot" : ""}`,
                            body: (
                              <span className="v3-slot-token">
                                <span className={`v3-shirt ${s.position === "GK" ? "is-gk" : ""}`} aria-hidden="true">
                                  <svg viewBox="0 0 36 28" width="28" height="22">
                                    <path
                                      d="M11 3 L14 6 H22 L25 3 L33 9 L29 15 L26 13 V26 H10 V13 L7 15 L3 9 Z"
                                      fill={s.position === "GK" ? "#3b82f6" : "#dc2626"}
                                      stroke="rgba(0,0,0,0.45)"
                                      strokeWidth="1.2"
                                    />
                                  </svg>
                                  <span className="v3-shirt-num">{i + 1}</span>
                                </span>
                                <span className={`v3-role-band band-${s.position}`}>{roleCode}</span>
                                <span className="v3-token-plate">
                                  {fit !== undefined && <FitDots rating={fit} />}
                                  {p && id != null && onPlayer ? (
                                    <small
                                      className="slot-name link"
                                      role="link"
                                      data-tip="Open his profile (right-click for actions)"
                                      data-ctx-player={id}
                                      data-ctx-label={p.name}
                                      data-ctx-own="1"
                                      onPointerDown={(e) => e.stopPropagation()}
                                      onClick={(e) => {
                                        e.stopPropagation();
                                        onPlayer(id);
                                      }}
                                    >
                                      {short(id)}
                                    </small>
                                  ) : (
                                    <small>{p ? short(id) : "—"}</small>
                                  )}
                                </span>
                              </span>
                            ),
                          };
                        }

                        return {
                          off,
                          tip: `${roleName(pl?.role)} with the ball, ${roleName(oopRoleOf(i))} without${fit !== undefined ? `\nRole fit ${fit}` : ""}${fam ? `\nKnows the roles: ${Math.round(fam[0] * 100)}% / ${Math.round(fam[1] * 100)}%` : ""}${off ? "\nPlaying out of position" : ""}${editable && i > 0 ? "\nDrag to move this spot" : ""}`,
                          body: (
                            <>
                              <span className={`pos pos-${s.position}`}>{spotLabel(s.x, s.y, s.position)}</span>
                              {role && <span className="role-chip">{roleShort(roleName(role))}</span>}
                              {p && id != null && onPlayer ? (
                                <small
                                  className="slot-name link"
                                  role="link"
                                  data-tip="Open his profile (right-click for actions)"
                                  data-ctx-player={id}
                                  data-ctx-label={p.name}
                                  data-ctx-own="1"
                                  onPointerDown={(e) => e.stopPropagation()}
                                  onClick={(e) => {
                                    e.stopPropagation();
                                    onPlayer(id);
                                  }}
                                >
                                  {short(id)}
                                </small>
                              ) : (
                                <small>{p ? short(id) : "—"}</small>
                              )}
                              {fit !== undefined && <FitDots rating={fit} />}
                            </>
                          ),
                        };
                      }}
                    />
                    {showPhaseBadge && (
                      <span className="v3-pitch-phase-badge">
                        {targetPhase === "ip" ? "In Possession" : "Out of Possession"}
                      </span>
                    )}
                  </div>
                );
              };

              if (isV3 && v3PitchMode === "both") {
                return (
                  <div className="v3-dual-pitch">
                    {renderPitch("ip", true)}
                    {renderPitch("oop", true)}
                  </div>
                );
              }
              return renderPitch(isV3 ? (v3PitchMode === "oop" ? "oop" : "ip") : phase, isV3);
            })()}
            <div className="board-legend">
              <span><i className="lg move" /> Role movement</span>
              <span><i className="lg shift" /> Where they go when the ball changes hands</span>
              <span><i className="lg good" /> Good pair</span>
              <span><i className="lg bad" /> Clash</span>
              <span><i className="lg partner" /> Partnership</span>
            </div>
            <p className="muted small">
              Click a spot to set its roles and instructions; drag it to move it ({freePlace ? "it stays where you let go" : "it snaps to the nearest named spot"}). Click a name to open
              the profile. A yellow ring means the player is out of position.
            </p>
            {(view.chemistry.length > 0 || view.objections.length > 0) && (
              <div className="board-notes">
                {view.chemistry.length > 0 && (
                  <div>
                    <h3>Role chemistry</h3>
                    <ul className="note-list">
                      {view.chemistry.map((l, k) => (
                        <li key={k} className={l.good ? "good" : "bad"}>
                          <span className="note-mark" aria-hidden>
                            {l.good ? "✓" : "!"}
                          </span>
                          <span>
                            <span className="muted small">
                              {slotLabel(l.a)} + {slotLabel(l.b)}
                            </span>
                            <br />
                            {l.text}
                          </span>
                        </li>
                      ))}
                    </ul>
                  </div>
                )}
                {view.objections.length > 0 && (
                  <div>
                    <h3>Will they follow it?</h3>
                    <ul className="note-list">
                      {view.objections.map((o, k) => (
                        <li key={k} className={o.follows ? "ok" : "bad"}>
                          <span className="note-mark" aria-hidden>
                            {o.follows ? "✓" : "✕"}
                          </span>
                          <span>
                            <strong>{o.name}</strong> · {o.instruction}
                            <br />
                            <span className="muted small">
                              {o.why} {o.follows ? `He trusts you enough to do it anyway (trust ${o.trust}).` : `He will ignore it until he trusts you more (trust ${o.trust}).`}
                            </span>
                          </span>
                        </li>
                      ))}
                    </ul>
                  </div>
                )}
              </div>
            )}
          </section>

          <section style={{ display: "grid", gap: 12 }}>
            <div className="card">
              <div className="row tight spread">
                <h2>
                  <span className={`pos pos-${slot.position}`}>{spotLabel(slot.x, slot.y, slot.position)}</span>
                  {oopSlot.position !== slot.position && <span className={`pos pos-${oopSlot.position}`}>{oopSlot.position}</span>}{" "}
                  {inSlot !== null ? <PlayerLink id={inSlot} name={name(inSlot)} className="heading-link" /> : "Empty"}
                </h2>
                {inSlot !== null && onPlayer && (
                  <button className="secondary small" onClick={() => onPlayer(inSlot)}>
                    Profile
                  </button>
                )}
              </div>
              <div className="row tight" style={{ margin: "8px 0" }}>
                <span className="muted small">Player</span>
                <div style={{ flex: 1 }}>{editable ? picker(inSlot, (id) => setSlot(selected, id), `Slot ${selected + 1}`, plan?.role) : name(inSlot)}</div>
                {view.role_familiarity[selected] && (
                  <span className="row tight">
                    <Familiarity value={view.role_familiarity[selected]![0]} label="Knows the role with the ball" />
                    <Familiarity value={view.role_familiarity[selected]![1]} label="Knows the role without the ball" />
                  </span>
                )}
              </div>
              {plan && (
                <PlanEditor
                  plan={plan}
                  roles={catalogue.roles}
                  defaults={catalogue.defaults}
                  position={slot.position}
                  oopPosition={oopSlot.position}
                  ratings={inSlot !== null ? view.role_ratings[inSlot] : undefined}
                  disabled={disabled}
                  onChange={(p) => setPlan(selected, p)}
                  opponents={view.opponent?.players}
                  teammates={slots.map((s, k) => ({ slot: k, label: `${s.position} ${lineup[k] != null ? short(lineup[k]) : ""}`.trim() })).filter((t) => t.slot !== selected)}
                  likes={inSlot !== null ? view.likes[inSlot] : undefined}
                  dislikes={inSlot !== null ? view.dislikes[inSlot] : undefined}
                />
              )}
              {plan && slot.position !== "GK" && (
                <div className="two-col plus-slot">
                  <CustomRolePicker plan={plan} position={slot.position} library={view.custom_roles ?? []} roles={catalogue.roles} disabled={disabled} onChange={(p) => setPlan(selected, p)} onLibrary={reloadView} />
                  <RunPicker plan={plan} slot={slot} disabled={disabled} onChange={(p) => setPlan(selected, p)} />
                </div>
              )}
              {plan && slot.position !== "GK" && (
                <div className="partner-box">
                  <h3>Partnerships</h3>
                  {mine.length === 0 && <p className="muted small">Link this player with a teammate so the two work off each other.</p>}
                  {mine.map(([p, k]) => {
                    const other = p.a === selected ? p.b : p.a;
                    const kind = PARTNER_KINDS.find(([v]) => v === p.kind);
                    const role = p.a === selected ? "first" : "second";
                    return (
                      <div key={k} className="partner-row" data-tip={kind?.[2]}>
                        <span className="partner-dot" aria-hidden />
                        <span>
                          <strong>{kind?.[1]}</strong> with {slotLabel(other)}
                          <span className="muted small"> · {role === "first" ? (p.kind === "drop_and_run" ? "drops short" : p.kind === "overlap" ? "runs outside" : p.kind === "cover_pair" ? "steps up" : "first") : p.kind === "drop_and_run" ? "runs in behind" : p.kind === "overlap" ? "comes inside" : p.kind === "cover_pair" ? "covers behind" : "second"}</span>
                        </span>
                        {editable && (
                          <button className="secondary small" disabled={disabled} onClick={() => setPartnerships(partnerships.filter((_, j) => j !== k))} aria-label="Remove partnership">
                            ✕
                          </button>
                        )}
                      </div>
                    );
                  })}
                  {editable && partnerships.length < 6 && (
                    <div className="row tight partner-add">
                      <select aria-label="Partner" value={partnerWith} disabled={disabled} onChange={(e) => setPartnerWith(e.target.value === "" ? "" : Number(e.target.value))}>
                        <option value="">Link with…</option>
                        {slots.map((s, k) =>
                          k === selected || s.position === "GK" ? null : (
                            <option key={k} value={k}>
                              {slotLabel(k)}
                            </option>
                          ),
                        )}
                      </select>
                      <select aria-label="How they work together" value={partnerKind} disabled={disabled} onChange={(e) => setPartnerKind(e.target.value as PartnerKind)}>
                        {PARTNER_KINDS.map(([v, t, tip]) => (
                          <option key={v} value={v} title={tip}>
                            {t}
                          </option>
                        ))}
                      </select>
                      <button
                        className="secondary small"
                        disabled={disabled || partnerWith === "" || partnerships.some((p) => (p.a === selected && p.b === partnerWith) || (p.b === selected && p.a === partnerWith))}
                        onClick={() => {
                          if (partnerWith === "") return;
                          setPartnerships([...partnerships, { a: selected, b: partnerWith, kind: partnerKind }]);
                          setPartnerWith("");
                        }}
                      >
                        Add
                      </button>
                    </div>
                  )}
                  {editable && <p className="muted small">{PARTNER_KINDS.find(([v]) => v === partnerKind)?.[2]} This player is the first of the pair.</p>}
                </div>
              )}
            </div>
            <div className="two-col">
              <div>
                <h3>Starting eleven</h3>
                <table className="lineup-table">
                  <tbody>
                    {slots.map((s, i) => {
                      const pl = tactic.plans[i];
                      const oop = oopRoleOf(i);
                      return (
                        <tr key={i} className={`clickable ${selected === i ? "highlight" : ""}`} onClick={() => setSelected(i)}>
                          <td>
                            <span className={`pos pos-${s.position}`}>{spotLabel(s.x, s.y, s.position)}</span>
                          </td>
                          <td>{name(lineup[i] ?? null)}</td>
                          <td className="muted small">
                            {pl ? roleName(pl.role) : ""}
                            {pl && oop && oop !== pl.role ? ` / ${roleName(oop)}` : ""}
                          </td>
                          <td className="num muted">{lineup[i] != null ? `${Math.round((byId.get(lineup[i]!)?.condition ?? 0) * 100)}%` : ""}</td>
                        </tr>
                      );
                    })}
                  </tbody>
                </table>
              </div>
              <div>
                <h3>Substitutes</h3>
                <table className="lineup-table">
                  <tbody>
                    {Array.from({ length: BENCH_SIZE }, (_, i) => (
                      <tr key={i}>
                        <td className="muted">{i + 1}</td>
                        <td>{editable ? picker(bench[i] ?? null, (id) => setBench(i, id), `Substitute ${i + 1}`) : name(bench[i] ?? null)}</td>
                      </tr>
                    ))}
                  </tbody>
                </table>
                <p className="muted small">Unavailable players are dropped on match day and the gap is filled with the best fit. Up to five substitutes can be used; a substitute takes over the roles and instructions of the spot.</p>
              </div>
            </div>
          </section>
        </div>
      )}

      {(tab === "in" || tab === "transition" || tab === "out") && (
        <section className="card">
          {isV3 ? (
            <TacticsV3Instructions value={tactic.instructions} phase={tab} disabled={disabled} onChange={setInstructions} />
          ) : (
            <TeamInstructions value={tactic.instructions} phase={tab} disabled={disabled} onChange={setInstructions} />
          )}
        </section>
      )}
      {tab === "in" && <PhaseSetups value={tactic.instructions} disabled={disabled} onChange={(i) => setInstructions(i, true)} />}
      {tab === "out" && <PaintZones value={tactic.instructions} disabled={disabled} onChange={(i) => setInstructions(i, true)} />}
      {tab === "share" &&
        (isSubTeam ? (
          <section className="card">
            <p className="muted">
              To export or import tactics for this squad safely without altering your First Team tactic, use the <strong>Lab → Compare &amp; Share</strong> tab or save/load from the <strong>Saved tactics</strong> bar above.
            </p>
          </section>
        ) : (
          <ShareTab library={view.custom_roles ?? []} onChanged={reloadView} />
        ))}

      {tab === "set_pieces" && <SetPiecesTab tactic={tactic} slots={slots} lineup={lineup} squad={squad} disabled={disabled} commit={commit} opponents={view.opponent?.players} stats={lab?.routines} />}

      {tab === "fit" && (
        <RolesTab
          view={view}
          catalogue={catalogue}
          squad={squad}
          lineup={lineup}
          bench={bench}
          disabled={disabled}
          editable={editable}
          initialSlot={selected}
          onPlayer={onPlayer}
          onCommit={commit}
          onLoadSaved={(n) => run(api.savedTactic("load", n, team))}
          onSelectSlot={(k) => {
            setSelected(k);
            setTab("overview");
          }}
        />
      )}

      {tab === "plan" && <MatchPlanTab saved={view.saved} tactic={tactic} formations={view.formations} templates={lab?.plan_templates ?? []} lineup={lineup} bench={bench} name={name} disabled={disabled} commit={commit} />}

      {tab === "lab" &&
        (lab ? (
          <LabTab
            lab={lab}
            tactic={tactic}
            team={team}
            disabled={disabled}
            commit={commit}
            onPlayer={onPlayer}
            reload={(l) => (l ? setLab(l) : api.tacticsLab().then(setLab))}
            onImported={(p) => run(p as Promise<TacticView>)}
            headToHead={isSubTeam ? undefined : <HeadToHead competition={competition} disabled={disabled} onApplied={reloadView} />}
          />
        ) : (
          <p className="muted">The analyst is working…</p>
        ))}

      {tab === "opposition" && <OppositionTab view={view} disabled={disabled} commit={commit} />}
    </>
  );
}
