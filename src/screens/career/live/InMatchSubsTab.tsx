import { useEffect, useMemo, useState } from "react";
import type {
  Catalogue,
  Id,
  LivePlayer,
  LiveSnapshot,
  MatchCommand,
  MatchPlayer,
  Position,
  Slot,
  SlotPlan,
} from "../../../types";
import { roleShort } from "../tactics/controls";
import { toBoard } from "../tactics/ShapeBoard";
import { spotLabel } from "../../../ui/pitchSpots";
import { autoAssign, energyColour, EnergyMeter, energyTip, SubWord } from "./TouchlineDialog";
import { computeSubAllowance, queueSubPair, swapPitchAssignment } from "./matchUiHelpers";
import "../tactics/tactics-v3.css";
import "../tactics/roles-fm.css";
import "./in-match-tactics.css";

const planOf = (p: LivePlayer): SlotPlan => ({
  role: p.role,
  oop_role: p.oop_role,
  instructions: p.instructions,
});

const GROUP: Record<Position, string> = {
  GK: "gk",
  LB: "def",
  CB: "def",
  RB: "def",
  DM: "mid",
  CM: "mid",
  AM: "mid",
  LW: "att",
  RW: "att",
  ST: "att",
};

function fitBadge(natural: Position, slot: Position): { cls: string; label: string } {
  if (natural === slot) return { cls: "good", label: "Natural" };
  if (GROUP[natural] === GROUP[slot]) return { cls: "mid", label: "Can cover" };
  if ((natural === "GK") !== (slot === "GK")) return { cls: "bad", label: "Out of pos." };
  return { cls: "low", label: "Unfamiliar" };
}

function fitRank(natural: Position, slot: Position): number {
  return natural === slot ? 0 : GROUP[natural] === GROUP[slot] ? 1 : (natural === "GK") !== (slot === "GK") ? 3 : 2;
}

function lineTone(pos: Position): "gk" | "def" | "mid" | "att" {
  if (pos === "GK") return "gk";
  if (pos === "CB" || pos === "LB" || pos === "RB") return "def";
  if (pos === "DM" || pos === "CM" || pos === "AM") return "mid";
  return "att";
}

function bodyLanguage(p: LivePlayer): { text: string; tone: "good" | "warn" | "bad" | "neutral" } {
  const st = (p.states ?? []).map((s) => s.toLowerCase());
  if (st.some((s) => s.includes("fired") || s.includes("inspired") || s.includes("zone"))) {
    return { text: "Inspired", tone: "good" };
  }
  if (st.some((s) => s.includes("confidence") || s.includes("boost") || s.includes("determined") || s.includes("prove"))) {
    return { text: "Motivated", tone: "good" };
  }
  if (st.some((s) => s.includes("rattled") || s.includes("angry") || s.includes("frustrated"))) {
    return { text: "Rattled", tone: "bad" };
  }
  if (st.some((s) => s.includes("nervous") || s.includes("anxious") || s.includes("burnout") || s.includes("distracted"))) {
    return { text: "Anxious", tone: "warn" };
  }
  if (p.overdrafting || p.fitness < 0.48) {
    return { text: "Jaded", tone: "warn" };
  }
  if (p.rating >= 7.4) return { text: "Confident", tone: "good" };
  if (p.rating <= 6.0 && p.minutes >= 20) return { text: "Frustrated", tone: "warn" };
  return { text: "Composed", tone: "neutral" };
}

export interface InMatchSubsTabProps {
  catalogue: Catalogue;
  snapshot: LiveSnapshot;
  side: number;
  name: (id: Id) => string;
  natural: (id: Id) => Position;
  bench: MatchPlayer[];
  subsMade: { off: Id; on: Id; minute: string }[];
  preselectOff: Id | null;
  onSnapshot: (s: LiveSnapshot) => void;
  onCommand: (c: MatchCommand) => Promise<string | null>;
  onFeedback: (msg: string) => void;
  onOpenTactics?: () => void;
}

export default function InMatchSubsTab({
  catalogue,
  snapshot,
  side,
  name,
  natural,
  bench,
  subsMade,
  preselectOff,
  onSnapshot,
  onCommand,
  onFeedback,
  onOpenTactics,
}: InMatchSubsTabProps) {
  const onPitch = useMemo(
    () => snapshot.players.filter((p) => p.team === side && p.on_pitch),
    [snapshot.players, side],
  );
  const used = useMemo(
    () => new Set(snapshot.players.filter((p) => p.team === side).map((p) => p.id)),
    [snapshot.players, side],
  );
  const freeBench = useMemo(() => bench.filter((p) => !used.has(p.id)), [bench, used]);
  const surname = (id: Id) => name(id).split(" ").slice(-1)[0];

  const [pairs, setPairs] = useState<[Id, Id][]>([]);
  const [pickOff, setPickOff] = useState<Id | null>(preselectOff);
  const [dragBenchId, setDragBenchId] = useState<Id | null>(null);
  const [dragSlotIdx, setDragSlotIdx] = useState<number | null>(null);
  const [dragPitchId, setDragPitchId] = useState<Id | null>(null);
  const [hoverSlot, setHoverSlot] = useState<number | null>(null);
  const [hoverBenchId, setHoverBenchId] = useState<Id | null>(null);
  const [shapeDirty, setShapeDirty] = useState(false);
  const [applying, setApplying] = useState(false);

  useEffect(() => {
    if (preselectOff !== null) setPickOff(preselectOff);
  }, [preselectOff]);

  const layout: Slot[] = useMemo(
    () => catalogue.layouts.find(([n]) => n === snapshot.formation[side])?.[1] ?? catalogue.layouts[0][1],
    [catalogue.layouts, snapshot.formation, side],
  );

  const baseAssignment = useMemo(
    () =>
      autoAssign(
        layout.map((s) => s.position),
        onPitch.map((p) => ({ id: p.id, position: p.position, natural: natural(p.id) })),
      ),
    [layout, onPitch, natural],
  );

  const [assignment, setAssignment] = useState<(Id | null)[]>(baseAssignment);

  useEffect(() => {
    if (!shapeDirty) {
      setAssignment(baseAssignment);
    }
  }, [baseAssignment, shapeDirty]);

  const displaySlots: Slot[] = useMemo(
    () =>
      layout.map((s, i) => {
        const pid = baseAssignment[i];
        const p = pid != null ? onPitch.find((x) => x.id === pid) : undefined;
        if (!p) return s;
        return p.ip_slot.position === s.position ? p.ip_slot : s;
      }),
    [layout, baseAssignment, onPitch],
  );

  const byPitchId = useMemo(() => new Map(onPitch.map((p) => [p.id, p])), [onPitch]);
  const byBenchId = useMemo(() => new Map(bench.map((p) => [p.id, p])), [bench]);
  const slotPosOf = (id: Id): Position => {
    const idx = assignment.indexOf(id);
    if (idx >= 0 && displaySlots[idx]) return displaySlots[idx].position;
    return byPitchId.get(id)?.position ?? natural(id);
  };

  const allowance = computeSubAllowance(snapshot.subs_used[side], snapshot.max_subs, pairs.length);

  const benchSorted = useMemo(() => {
    if (pickOff === null) return freeBench;
    return [...freeBench].sort(
      (a, b) => fitRank(a.natural_position, slotPosOf(pickOff)) - fitRank(b.natural_position, slotPosOf(pickOff)),
    );
  }, [freeBench, pickOff, assignment, displaySlots, byPitchId]);

  const xiOrder = useMemo(
    () =>
      displaySlots
        .map((s, idx) => ({ s, idx }))
        .sort((a, b) => b.s.x - a.s.x || a.s.y - b.s.y)
        .map((x) => x.idx),
    [displaySlots],
  );

  const clearDragState = () => {
    setDragBenchId(null);
    setDragSlotIdx(null);
    setDragPitchId(null);
    setHoverSlot(null);
    setHoverBenchId(null);
  };

  const swapSlots = (fromIdx: number, toIdx: number) => {
    if (fromIdx === toIdx) return;
    setAssignment((prev) => swapPitchAssignment(prev, fromIdx, toIdx));
    setShapeDirty(true);
  };

  const queueSub = (offId: Id, onId: Id) => {
    const res = queueSubPair(pairs, offId, onId, allowance.canQueueMore);
    if (!res.changed) {
      if (res.reason) onFeedback(res.reason);
      return;
    }
    setPairs(res.pairs);
    setPickOff(null);
  };

  const hasChanges = pairs.length > 0 || shapeDirty;

  const confirmSubs = async () => {
    if (applying || !hasChanges) return;
    setApplying(true);
    const notes: string[] = [];
    try {
      if (shapeDirty) {
        const stagedPlans: SlotPlan[] = assignment.map((_, k) => {
          const origPid = baseAssignment[k];
          const origLp = origPid != null ? byPitchId.get(origPid) : undefined;
          if (origLp) return planOf(origLp);
          const curPid = assignment[k];
          const curLp = curPid != null ? byPitchId.get(curPid) : undefined;
          if (curLp) return planOf(curLp);
          const pos = layout[k]?.position ?? "CM";
          const defRole = catalogue.defaults.find(([p]) => p === pos)?.[1] ?? "central_midfielder";
          return {
            role: defRole,
            oop_role: null,
            instructions: {
              shooting: 0,
              dribbling: 0,
              passing: 0,
              crossing: 0,
              forward_runs: 0,
              width: 0,
              channels: false,
              hold_position: false,
              roam: false,
              dribble_direction: "standard",
              hold_up: false,
              cross_from: "standard",
              cross_target: "any",
              pressing: 0,
              tackling: 0,
              mark_tightly: false,
              mark_position: null,
              mark_player: null,
              stay_back: false,
              attack_space: "auto",
              through_balls: 0,
              cutbacks: false,
              weak_side: false,
              third_man: false,
              stay_forward: false,
              drop_deeper: false,
              press_player: null,
              protect: null,
              shadow_playmaker: false,
              cover_full_back: false,
              zone: null,
              effort: 0,
            },
          };
        });
        const line = await onCommand({
          type: "formation",
          formation: snapshot.formation[side],
          assignment,
          plans: stagedPlans,
          oop_formation: null,
        });
        if (line) notes.push(line);
        setShapeDirty(false);
      }
      if (pairs.length > 0) {
        const line = await onCommand({ type: "substitutions", pairs });
        if (line !== null) {
          setPairs([]);
          setPickOff(null);
          notes.push(line);
        }
      }
      if (notes.length > 0) {
        onFeedback(notes.join(" · "));
      }
    } finally {
      setApplying(false);
    }
  };

  return (
    <div className="v3t-root ims-root">
      {/* Top allowance & guidance strip */}
      <div className="ims-top-bar">
        <div className="ims-top-left">
          <span className="subs-count" data-tip="Substitutions left in this match">
            {Array.from({ length: allowance.max }, (_, k) => (
              <span
                key={k}
                className={
                  k < allowance.used
                    ? "used"
                    : k < allowance.used + allowance.queued
                      ? "queued"
                      : ""
                }
              />
            ))}
            <strong>{allowance.remaining}</strong> / {allowance.max} subs left
          </span>
          <span className="ims-step-hint">
            {pickOff !== null ? (
              <>
                Replacing <strong>{name(pickOff)}</strong> ({slotPosOf(pickOff)}) — choose a substitute from the bench
              </>
            ) : (
              "Drag players on the pitch or XI list to swap positions, or drag between pitch and bench to substitute."
            )}
          </span>
        </div>
        {onOpenTactics && (
          <button type="button" className="secondary small" onClick={onOpenTactics}>
            Edit Tactics &amp; Shape →
          </button>
        )}
      </div>

      {/* 2-Column Substitutions Workspace */}
      <div className="ims-body">
        {/* LEFT: Live emerald pitch with instant sub & position-swap targets */}
        <section className="v3t-center-stage ims-pitch-stage">
          <div className="ims-stage-head">
            <span>LIVE MATCHDAY XI · {snapshot.formation[side]}</span>
            <span className="muted small">Drag to swap positions or drop a sub</span>
          </div>
          <div className="v3t-green-pitch imt-pitch">
            <div className="v3t-pitch-lines" aria-hidden="true">
              <div className="v3t-pl-half" />
              <div className="v3t-pl-circle" />
              <div className="v3t-pl-box-top" />
              <div className="v3t-pl-six-top" />
              <div className="v3t-pl-box-bot" />
              <div className="v3t-pl-six-bot" />
            </div>

            {displaySlots.map((s, idx) => {
              const pid = assignment[idx] ?? null;
              const lp = pid != null ? byPitchId.get(pid) : undefined;
              const pos = toBoard(s.x, s.y);
              const queued = pid != null ? pairs.find(([o]) => o === pid) : undefined;
              const subIn = queued ? byBenchId.get(queued[1]) : undefined;
              const origPid = baseAssignment[idx] ?? null;
              const origLp = origPid != null ? byPitchId.get(origPid) : undefined;
              const roleHolder = origLp ?? lp;
              const rEntry = roleHolder ? catalogue.roles.find((r) => r.role === roleHolder.role) : undefined;
              const rCode = rEntry ? roleShort(rEntry.name) : spotLabel(s.x, s.y, s.position);
              const isSelectedOff = pid != null && pickOff === pid;
              const isMoved = shapeDirty && pid !== origPid;
              const isHoverSwap = hoverSlot === idx && dragSlotIdx !== null && dragSlotIdx !== idx;
              const isHoverSub = hoverSlot === idx && dragBenchId !== null;

              return (
                <div
                  key={`sub-slot-${idx}`}
                  className={`imt-pitch-node ${isHoverSub ? "is-hover" : ""} ${isHoverSwap ? "is-swap-hover" : ""} ${queued ? "is-queued" : ""} ${isSelectedOff ? "is-pick-off" : ""} ${isMoved ? "is-moved" : ""}`}
                  style={{ left: `${pos.left}%`, top: `${pos.top}%` }}
                  draggable={lp != null}
                  onDragStart={(e) => {
                    if (!lp) return;
                    setDragSlotIdx(idx);
                    setDragPitchId(lp.id);
                    e.dataTransfer.setData("text/fsw-ims-slot", String(idx));
                    e.dataTransfer.setData("text/fsw-ims-pitch-player", String(lp.id));
                    e.dataTransfer.effectAllowed = "move";
                  }}
                  onDragEnd={clearDragState}
                  onDragOver={(e) => {
                    e.preventDefault();
                    if (hoverSlot !== idx) setHoverSlot(idx);
                  }}
                  onDragLeave={() => {
                    if (hoverSlot === idx) setHoverSlot(null);
                  }}
                  onDrop={(e) => {
                    e.preventDefault();
                    const fromSlotRaw = e.dataTransfer.getData("text/fsw-ims-slot");
                    const fromBenchRaw = e.dataTransfer.getData("text/fsw-ims-bench");
                    if (dragSlotIdx !== null) {
                      swapSlots(dragSlotIdx, idx);
                    } else if (fromSlotRaw !== "") {
                      swapSlots(Number(fromSlotRaw), idx);
                    } else if (dragBenchId != null && pid != null) {
                      queueSub(pid, dragBenchId);
                    } else if (fromBenchRaw !== "" && pid != null) {
                      queueSub(pid, Number(fromBenchRaw));
                    }
                    clearDragState();
                  }}
                >
                  <div className={`imt-shirt ${s.position === "GK" ? "is-gk" : ""}`}>
                    <span>{lp?.number ?? "?"}</span>
                    {lp && lp.yellow > 0 && <i className="imt-card-y" title="Yellow card" />}
                    {lp?.injured && <i className="imt-inj" title="Injured">+</i>}
                    {lp && <em className="imt-rat">{lp.rating.toFixed(1)}</em>}
                  </div>
                  <div className="imt-card-box">
                    <span className="imt-role-pill ims-role-static">{rCode}</span>
                    <button
                      type="button"
                      className="imt-name-pill"
                      disabled={!lp || (!queued && !allowance.canQueueMore)}
                      onClick={() => lp && setPickOff(pickOff === lp.id ? null : lp.id)}
                      title={
                        queued
                          ? `Queued off for ${subIn?.name ?? "sub"} — drag onto another slot to swap or drop a different sub`
                          : lp
                            ? `Click to replace ${name(lp.id)}, or drag onto another spot to swap positions`
                            : undefined
                      }
                    >
                      {subIn ? `▲ ${subIn.name.split(" ").slice(-1)[0]}` : lp ? surname(lp.id) : "Empty"}
                    </button>
                    {lp && (
                      <div className="imt-mini-bar" title={energyTip(lp)}>
                        <span style={{ width: `${Math.round(lp.fitness * 100)}%`, background: energyColour(lp.fitness) }} />
                      </div>
                    )}
                  </div>
                </div>
              );
            })}
          </div>
        </section>

        {/* RIGHT: Queued subs + On-Pitch XI + Bench */}
        <aside className="ims-right-col">
          {pairs.length > 0 && (
            <div className="imt-queued-box">
              <div className="imt-queued-head">
                <strong>Queued substitutions ({pairs.length})</strong>
                <button type="button" className="link small" onClick={() => setPairs([])}>
                  Clear all
                </button>
              </div>
              {pairs.map(([o, n], k) => (
                <div className="imt-sub-item" key={`${o}-${n}`}>
                  <div className="imt-sub-item-main">
                    <div className="small">
                      <span className="sub-off">▼ {name(o)}</span> →{" "}
                      <span className="sub-on">▲ {name(n)}</span>
                    </div>
                    <SubWord player={n} name={name(n)} snapshot={snapshot} side={side} onSnapshot={onSnapshot} />
                  </div>
                  <button
                    type="button"
                    className="secondary small"
                    aria-label={`Remove ${surname(o)} off for ${surname(n)}`}
                    onClick={() => setPairs(pairs.filter((_, j) => j !== k))}
                  >
                    ×
                  </button>
                </div>
              ))}
            </div>
          )}

          <div className="ims-lists-grid">
            {/* On Pitch XI */}
            <section className="ims-panel">
              <div className="ims-panel-head">
                <strong>On the pitch ({onPitch.length})</strong>
                <span className="muted small">Drag to swap or sub</span>
              </div>
              <div className="ims-panel-scroll">
                <table className="v3t-squad-table imt-squad-table">
                  <thead>
                    <tr>
                      <th>POS</th>
                      <th>PLAYER</th>
                      <th className="center-text">CON</th>
                      <th>STATUS</th>
                      <th className="center-text">RAT</th>
                      <th />
                    </tr>
                  </thead>
                  <tbody>
                    {xiOrder.map((idx) => {
                      const s = displaySlots[idx];
                      const pid = assignment[idx] ?? null;
                      const lp = pid != null ? byPitchId.get(pid) : undefined;
                      if (!lp) return null;
                      const bl = bodyLanguage(lp);
                      const queued = pairs.find(([o]) => o === lp.id);
                      const isOff = pickOff === lp.id;
                      const isRowSwapHover = hoverSlot === idx && dragSlotIdx !== null && dragSlotIdx !== idx;
                      return (
                        <tr
                          key={`ims-xi-${lp.id}`}
                          className={`v3t-sq-row is-xi ${isOff ? "is-pick-off" : ""} ${queued ? "is-queued" : ""} ${isRowSwapHover ? "is-swap-hover" : ""}`}
                          draggable
                          onDragStart={(e) => {
                            setDragSlotIdx(idx);
                            setDragPitchId(lp.id);
                            e.dataTransfer.setData("text/fsw-ims-slot", String(idx));
                            e.dataTransfer.setData("text/fsw-ims-pitch-player", String(lp.id));
                            e.dataTransfer.effectAllowed = "move";
                          }}
                          onDragEnd={clearDragState}
                          onDragOver={(e) => {
                            e.preventDefault();
                            if (hoverSlot !== idx) setHoverSlot(idx);
                          }}
                          onDragLeave={() => {
                            if (hoverSlot === idx) setHoverSlot(null);
                          }}
                          onDrop={(e) => {
                            e.preventDefault();
                            const fromSlotRaw = e.dataTransfer.getData("text/fsw-ims-slot");
                            const fromBenchRaw = e.dataTransfer.getData("text/fsw-ims-bench");
                            if (dragSlotIdx !== null) {
                              swapSlots(dragSlotIdx, idx);
                            } else if (fromSlotRaw !== "") {
                              swapSlots(Number(fromSlotRaw), idx);
                            } else if (dragBenchId != null) {
                              queueSub(lp.id, dragBenchId);
                            } else if (fromBenchRaw !== "") {
                              queueSub(lp.id, Number(fromBenchRaw));
                            }
                            clearDragState();
                          }}
                        >
                          <td>
                            <span className={`v3t-pos-tag tone-${lineTone(s.position)}`}>{s.position}</span>
                          </td>
                          <td>
                            <span className="muted">{lp.number}</span> <strong>{surname(lp.id)}</strong>
                            {lp.yellow > 0 && <span className="card-y" title="Booked" />}
                            {lp.injured && <span className="negative small"> Inj</span>}
                            {queued && <span className="sub-out-tag"> ▼ {surname(queued[1])}</span>}
                          </td>
                          <td className="center-text" data-tip={energyTip(lp)}>
                            <EnergyMeter p={lp} />
                          </td>
                          <td className={`small imt-bl-${bl.tone}`}>{bl.text}</td>
                          <td className="center-text">
                            <strong>{lp.rating.toFixed(1)}</strong>
                          </td>
                          <td className="ims-act-cell">
                            <button
                              type="button"
                              className={`secondary small ims-sub-btn ${isOff ? "is-picked" : ""}`}
                              disabled={!!queued || (!isOff && !allowance.canQueueMore)}
                              onClick={() => setPickOff(isOff ? null : lp.id)}
                            >
                              {queued ? "Queued" : isOff ? "Cancel" : "Sub"}
                            </button>
                          </td>
                        </tr>
                      );
                    })}
                  </tbody>
                </table>
              </div>
            </section>

            {/* Bench */}
            <section className="ims-panel">
              <div className="ims-panel-head">
                <strong>Substitutes bench ({freeBench.length})</strong>
                <span className="muted small">
                  {pickOff !== null ? `Sorted by fit for ${slotPosOf(pickOff)}` : "Drag onto pitch or drop a starter here"}
                </span>
              </div>
              <div className="ims-panel-scroll">
                {freeBench.length === 0 ? (
                  <p className="muted small" style={{ padding: 12 }}>
                    No substitutes remaining on the bench.
                  </p>
                ) : (
                  <table className="v3t-squad-table imt-squad-table">
                    <thead>
                      <tr>
                        <th>SUB</th>
                        <th>PLAYER</th>
                        <th className="center-text">CON</th>
                        <th>PREP</th>
                        <th />
                      </tr>
                    </thead>
                    <tbody>
                      {benchSorted.map((bp, bi) => {
                        const queued = pairs.some(([, n]) => n === bp.id);
                        const f = pickOff != null ? fitBadge(bp.natural_position, slotPosOf(pickOff)) : null;
                        const prep = snapshot.bench_prep?.find((b) => b.team === side && b.player === bp.id);
                        const canBringOn = !queued && pickOff !== null && allowance.canQueueMore;
                        const isBenchDrop = hoverBenchId === bp.id && dragPitchId !== null && !queued;
                        return (
                          <tr
                            key={`ims-bench-${bp.id}`}
                            className={`v3t-sq-row is-sub ${queued ? "is-queued" : ""} ${isBenchDrop ? "is-drop-target" : ""}`}
                            draggable={!queued && allowance.canQueueMore}
                            onDragStart={(e) => {
                              setDragBenchId(bp.id);
                              e.dataTransfer.setData("text/fsw-ims-bench", String(bp.id));
                              e.dataTransfer.effectAllowed = "move";
                            }}
                            onDragEnd={clearDragState}
                            onDragOver={(e) => {
                              if (queued) return;
                              e.preventDefault();
                              if (hoverBenchId !== bp.id) setHoverBenchId(bp.id);
                            }}
                            onDragLeave={() => {
                              if (hoverBenchId === bp.id) setHoverBenchId(null);
                            }}
                            onDrop={(e) => {
                              e.preventDefault();
                              const fromPitchRaw = e.dataTransfer.getData("text/fsw-ims-pitch-player");
                              if (dragPitchId != null) {
                                queueSub(dragPitchId, bp.id);
                              } else if (fromPitchRaw !== "") {
                                queueSub(Number(fromPitchRaw), bp.id);
                              }
                              clearDragState();
                            }}
                          >
                            <td>
                              <span className="v3t-pos-tag tone-sub">S{bi + 1}</span>
                            </td>
                            <td>
                              <span className="muted">{bp.number}</span> <strong>{bp.name}</strong>{" "}
                              <span className={`v3t-pos-tag tone-${lineTone(bp.natural_position)}`}>{bp.natural_position}</span>
                              {f && <span className={`imt-fit-${f.cls}`}> · {f.label}</span>}
                              {queued && <span className="sub-in-tag"> ▲ on</span>}
                            </td>
                            <td className="center-text">
                              <span className="energy" title={`Condition ${Math.round(bp.condition * 100)}%`}>
                                <span style={{ width: `${bp.condition * 100}%`, background: energyColour(bp.condition) }} />
                              </span>
                            </td>
                            <td className="small muted">
                              {prep?.ready ? "Warmed up" : prep?.warming != null ? `Warming ${prep.warming}'` : "Ready"}
                            </td>
                            <td className="ims-act-cell">
                              <button
                                type="button"
                                className={`small ims-bring-btn ${canBringOn ? "" : "secondary"}`}
                                disabled={!canBringOn}
                                onClick={() => pickOff !== null && queueSub(pickOff, bp.id)}
                                title={
                                  pickOff !== null
                                    ? `Bring ${bp.name} on for ${surname(pickOff)}`
                                    : "Select a player to take off first, or drag them here"
                                }
                              >
                                {queued ? "On" : "Bring on"}
                              </button>
                            </td>
                          </tr>
                        );
                      })}
                    </tbody>
                  </table>
                )}
              </div>
            </section>
          </div>

          {subsMade.length > 0 && (
            <div className="imt-subs-made">
              <span className="muted small">Already made: </span>
              {subsMade.map((m) => (
                <span key={`${m.off}-${m.on}`} className="small" style={{ marginRight: 10 }}>
                  {m.minute} ▼ {surname(m.off)} / ▲ {surname(m.on)}
                </span>
              ))}
            </div>
          )}
        </aside>
      </div>

      {/* Bottom confirmation bar */}
      <div className="imt-confirm-bar">
        <button
          type="button"
          className="secondary"
          disabled={(!hasChanges && pickOff === null) || applying}
          onClick={() => {
            setPairs([]);
            setPickOff(null);
            setShapeDirty(false);
            setAssignment(baseAssignment);
          }}
        >
          Clear
        </button>
        <div className="imt-confirm-status small muted">
          {pairs.length > 0 && shapeDirty ? (
            <span>
              <strong>{pairs.length}</strong> {pairs.length === 1 ? "substitution" : "substitutions"} queued + <strong>position swaps</strong> staged — click Confirm to apply.
            </span>
          ) : pairs.length > 0 ? (
            <span>
              <strong>{pairs.length}</strong> {pairs.length === 1 ? "substitution" : "substitutions"} queued — click Confirm to send {pairs.length === 1 ? "him" : "them"} on at the next stoppage.
            </span>
          ) : shapeDirty ? (
            <span>
              <strong>Position swaps</strong> staged — click Confirm to apply on the pitch.
            </span>
          ) : (
            <span>No substitutions or position swaps queued yet.</span>
          )}
        </div>
        <button
          type="button"
          disabled={!hasChanges || applying}
          onClick={() => void confirmSubs()}
        >
          {applying
            ? "Applying…"
            : pairs.length > 0 && shapeDirty
              ? "Confirm Subs & Swaps"
              : shapeDirty
                ? "Confirm Position Swaps"
                : pairs.length > 1
                  ? `Confirm ${pairs.length} Substitutions`
                  : "Confirm Substitution"}
        </button>
      </div>
    </div>
  );
}
