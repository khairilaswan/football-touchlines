import { useEffect, useMemo, useRef, useState } from "react";
import { money, niceDate } from "../../api";
import Modal from "../../ui/Modal";
import type { FacilitiesView, FacilitiesChange } from "../types";
import { estatePlan, type Identity, type Plan } from "./plan";
import { ways, type GroundModel } from "./spread";
import { Blueprint, type PointerTool } from "./Blueprint";
import type { Viewer } from "./viewer";
import { savedQuality } from "../../screens/career/live/three/quality";
import {
  blocked,
  boxFor,
  edit,
  estimate,
  featureNames,
  landNames,
  movable,
  siteNames,
  type Estate,
  type Facility,
  type Feature,
  type Land,
  type Layout,
  type Pose,
  type Site,
  type Tool,
} from "./layout";
import "./masterplan.css";

function Model({ plan, pointer, failed }: { plan: Plan; pointer: PointerTool; failed: () => void }) {
  const host = useRef<HTMLDivElement>(null),
    api = useRef<Viewer>();
  const current = useRef({ plan, pointer, failed });
  current.current = { plan, pointer, failed };
  useEffect(() => {
    let live = true;
    function fallback() {
      if (live) current.current.failed();
    }
    import("./viewer")
      .then(({ mountEstate }) => {
        if (!live) return;
        const canvas = document.createElement("canvas");
        host.current!.replaceChildren(canvas);
        const quality = savedQuality(localStorage.getItem("fsw.match.quality"), navigator.hardwareConcurrency);
        api.current = mountEstate(
          canvas,
          host.current!,
          current.current.plan,
          quality,
          () => {},
          fallback,
          (x, z, apply) => current.current.pointer(x, z, apply),
        );
      })
      .catch(fallback);
    return () => {
      live = false;
      api.current?.dispose();
      api.current = undefined;
    };
  }, []);
  useEffect(() => {
    api.current?.update(plan);
  }, [plan]);
  return (
    <>
      <div ref={host} className="estate-orbit" />
      <button className="mp-reset" onClick={() => api.current?.focus()}>
        Reset camera
      </button>
    </>
  );
}

export function SitePicker({ layout, site, select }: { layout: Layout; site: Site; select: (s: Site) => void }) {
  return (
    <select aria-label="Estate site" value={site} onChange={(e) => select(e.target.value as Site)}>
      {(["home", "training", "academy"] as const)
        .filter((k) => k === "home" || layout.land.includes(k))
        .map((k) => (
          <option key={k} value={k}>
            {siteNames[k]}
          </option>
        ))}
    </select>
  );
}

// A number input is briefly empty while the user types a minus sign.
// Keep that intermediate value out of the placement preview.
function Coordinate({ value, change }: { value: number; change: (n: number) => void }) {
  const [draft, setDraft] = useState<string | null>(null);
  return (
    <input
      type="number"
      step="1"
      min={-300}
      max={300}
      value={draft ?? value}
      onChange={(ev) => {
        setDraft(ev.target.value);
        const n = ev.target.valueAsNumber;
        if (Number.isFinite(n)) change(Math.trunc(n));
      }}
      onBlur={() => setDraft(null)}
    />
  );
}

interface Props {
  view: FacilitiesView;
  estate: Estate;
  identity: Identity | null;
  model?: GroundModel;
  initialSite: Site;
  close: () => void;
  submit: (c: FacilitiesChange) => Promise<boolean>;
  error: string | null;
  busy: boolean;
}
type Page = "Move" | "Land" | "Build";
export default function Masterplan({ view, estate: e, identity, model: ground, initialSite, close, submit, error, busy }: Props) {
  const { state, rules } = e;
  const [steps, setSteps] = useState<Layout[]>([state.layout]),
    [redo, setRedo] = useState<Layout[]>([]);
  const layout = steps[steps.length - 1];
  const [site, setSite] = useState(initialSite),
    [page, setPage] = useState<Page>("Move");
  const [model, setModel] = useState(false),
    [fallback, setFallback] = useState(false);
  const [kind, setKind] = useState<Facility>("training_ground"),
    [feature, setFeature] = useState<Feature>("road");
  const [length, setLength] = useState(30),
    [turn, setTurn] = useState(state.layout.placements.training_ground.turn),
    [snap, setSnap] = useState(5);
  const [pos, setPos] = useState<{ x: number; z: number } | null>(null);
  const [confirm, setConfirm] = useState<"discard" | "submit" | null>(null);
  const [notice, setNotice] = useState("");
  const plan = useMemo(() => estatePlan(view, identity, site, layout, ground), [view, identity, site, layout, ground]);
  // Every number on this page is a place of the plain estate, as the rules know it. Only the drawings are spread.
  const { plain, shift } = ways(plan.spread);
  const quote = useMemo(() => estimate(e, layout, view.facilities), [e, layout, view.facilities]);
  const selected = view.facilities.find((f) => f.kind === kind)!;
  const original = layout.placements[kind];
  const tool: Tool = page === "Build" ? { kind: "place", feature, length } : { kind: "move", facility: kind };
  const pose = (x: number, z: number): Pose => ({ x, z, site, turn: page === "Build" ? turn % 2 : turn });
  const target = pose(pos?.x ?? (page === "Move" ? original.x : 0), pos?.z ?? (page === "Move" ? original.z : 0));
  function problem(p: Pose) {
    if (page === "Move" && (selected.work || selected.waiting != null)) return "This facility already has work or a board request.";
    return blocked(e, layout, tool, p);
  }
  const reason = page === "Land" ? null : problem(target);
  const owner = view.seat === "owner";
  const bounds = boxFor(rules, tool, target);
  function apply(next: Layout, message: string) {
    if (next === layout) {
      setNotice("Already in this position.");
      return;
    }
    setSteps([...steps, next]);
    setRedo([]);
    setNotice(message);
    setPos(null);
  }
  function place(p: Pose) {
    const invalid = problem(p);
    if (invalid) {
      setNotice(invalid);
      return;
    }
    apply(edit(e, layout, tool, p), page === "Move" ? selected.name + " repositioned." : featureNames[feature] + " added.");
  }
  const pointer: PointerTool = (x, z, commit) => {
    if (page === "Land") return;
    const spot = plain(x, z);
    const p = pose(Math.round(spot.x / snap) * snap, Math.round(spot.z / snap) * snap);
    if (commit) place(p);
    else setPos((prev) => (prev?.x === p.x && prev.z === p.z ? prev : { x: p.x, z: p.z }));
    return { box: shift(boxFor(rules, tool, p)), invalid: !!problem(p) };
  };
  function changeSite(s: Site) {
    setSite(s);
    setPos(null);
    setNotice("");
  }
  function undo() {
    if (steps.length < 2) return;
    const prev = steps[steps.length - 2];
    setSteps(steps.slice(0, -1));
    setRedo([layout, ...redo]);
    changeSite(site !== "home" && !prev.land.includes(site) ? "home" : site);
  }
  function askClose() {
    if (!busy) {
      if (quote.cost) setConfirm("discard");
      else close();
    }
  }
  const moveLabel = (k: Facility) => view.facilities.find((r) => r.kind === k)?.name;
  const missingFunds = owner && quote.cost > view.balance;
  const submitText = owner ? "Commission work" : "Submit to board";
  const ghost = pos && page !== "Land" ? { box: shift(bounds), invalid: !!reason } : undefined;
  const existing = layout.items.map((item, i) => ({ item, i })).filter(({ item }) => item.pose.site === site);
  return (
    <Modal size="huge" className="mp-window" title="Masterplan" onClose={askClose}>
      <div className="mp-tools">
        <SitePicker layout={layout} site={site} select={changeSite} />
        <div className="estate-switch">
          <button aria-pressed={!model} onClick={() => setModel(false)}>
            Blueprint
          </button>
          <button
            aria-pressed={model}
            onClick={() => {
              setModel(true);
              setFallback(false);
            }}
          >
            3D view
          </button>
        </div>
        <button className="secondary" disabled={steps.length < 2} onClick={undo}>
          Undo
        </button>
        <button
          className="secondary"
          disabled={!redo.length}
          onClick={() => {
            setSteps([...steps, redo[0]]);
            setRedo(redo.slice(1));
            setPos(null);
            setNotice("");
          }}
        >
          Redo
        </button>
        <span className="muted small">Club balance {money(view.balance)}</span>
      </div>
      <div className="mp-grid">
        <div className="mp-drawing">
          <div className={"mp-surface" + (model ? "" : " mp-paper")}>
            {model ? (
              <Model
                plan={plan}
                pointer={pointer}
                failed={() => {
                  setFallback(true);
                  setModel(false);
                }}
              />
            ) : (
              <Blueprint
                plan={plan}
                edit={pointer}
                ghost={ghost}
                selected={page === "Move" ? plan.lots.find((p) => p.row.kind === kind) : undefined}
              />
            )}
          </div>
          <div className="mp-hint">
            <strong>
              {fallback
                ? "3D unavailable · Blueprint active"
                : page === "Land"
                  ? "Select a parcel or a separate site"
                  : model
                    ? "Click to place · Drag to orbit · Scroll to zoom"
                    : "Click the grid to place · Each square is 5 m"}
            </strong>
            <span className={ghost?.invalid ? "negative" : "muted"}>
              {ghost ? (reason ?? "Clear footprint") : notice || "Draft only. Nothing is charged until approval."}
            </span>
          </div>
        </div>
        <div className="mp-sidebar">
          <div className="estate-switch">
            {(["Move", "Land", "Build"] as const).map((k) => (
              <button
                key={k}
                aria-pressed={page === k}
                onClick={() => {
                  setPage(k);
                  setPos(null);
                  setNotice("");
                  setTurn(k === "Move" ? original.turn : 0);
                }}
              >
                {k}
              </button>
            ))}
          </div>
          {page === "Land" ? (
            <>
              <strong>Expand the estate</strong>
              <p>West and east parcels extend the main grounds across the perimeter road. Training and academy sites have separate maps.</p>
              {(Object.keys(landNames) as Land[]).map((k) => {
                const owned = state.layout.land.includes(k),
                  added = layout.land.includes(k),
                  a = rules.annex[k];
                return (
                  <button
                    key={k}
                    className="secondary mp-purchase"
                    onClick={() => {
                      changeSite(k === "west" || k === "east" ? "home" : k);
                      if (!added) apply({ ...layout, land: [...layout.land, k] }, landNames[k] + " added to draft.");
                    }}
                  >
                    <span>
                      {landNames[k]} · {((a.width * a.depth) / 10000).toFixed(2)} ha
                    </span>
                    <small>{owned ? "Owned · View" : added ? "In draft · View" : "+ " + money(rules.prices[k])}</small>
                  </button>
                );
              })}
            </>
          ) : (
            <>
              {page === "Move" ? (
                <>
                  <label>
                    Facility
                    <select
                      value={kind}
                      onChange={(ev) => {
                        const k = ev.target.value as Facility;
                        setKind(k);
                        setTurn(layout.placements[k].turn);
                        setPos(null);
                        setNotice("");
                      }}
                    >
                      {view.facilities.map(
                        (r) =>
                          movable(r.kind) && (
                            <option key={r.kind} value={r.kind}>
                              {r.name}
                              {!r.level ? " (vacant)" : ""}
                            </option>
                          ),
                      )}
                    </select>
                  </label>
                  <p>
                    {siteNames[original.site]} · {original.x}, {original.z} m · {money(rules.moves[kind])} to relocate
                  </p>
                  {!selected.level && <p>Moving this empty plot reserves space only. Install the facility separately.</p>}
                </>
              ) : (
                <>
                  <label>
                    Improvement
                    <select
                      value={feature}
                      onChange={(ev) => {
                        setFeature(ev.target.value as Feature);
                        setPos(null);
                        setNotice("");
                      }}
                    >
                      {Object.entries(featureNames).map(([k, n]) => (
                        <option key={k} value={k}>
                          {n}
                        </option>
                      ))}
                    </select>
                  </label>
                  <label>
                    Length · {length} m · {money(length * rules.features[feature][1])}
                    <input
                      aria-label="Length"
                      type="range"
                      min={5}
                      max={100}
                      step={5}
                      value={length}
                      onChange={(ev) => setLength(Number(ev.target.value))}
                    />
                  </label>
                </>
              )}
              <div className="mp-pair">
                <button
                  className="secondary"
                  onClick={() => {
                    setTurn((turn + 1) % 4);
                    setNotice("");
                  }}
                >
                  Rotate · {target.turn * 90}°
                </button>
                <select aria-label="Grid snap" value={snap} onChange={(ev) => setSnap(Number(ev.target.value))}>
                  {[1, 5, 10].map((n) => (
                    <option key={n} value={n}>
                      {n} m snap
                    </option>
                  ))}
                </select>
              </div>
              <div className="mp-pair">
                {(["x", "z"] as const).map((axis) => (
                  <label key={axis}>
                    {axis.toUpperCase()} (m)
                    <Coordinate value={target[axis]} change={(n) => setPos({ x: target.x, z: target.z, [axis]: n })} />
                  </label>
                ))}
              </div>
              <button className="secondary" disabled={!!reason} onClick={() => place(target)}>
                Place here · {bounds.width} × {bounds.depth} m
              </button>
              {reason && (pos || !notice) && <p className="negative">{reason}</p>}
              {page === "Move" ? (
                <p>Change the site above to transfer a facility. The stadium and pitch stay together at the main grounds.</p>
              ) : (
                <>
                  <p>Roads and paths can cross. Buried power and drainage routes can pass beneath other improvements.</p>
                  {existing.map(({ item, i }) => (
                    <button
                      key={i}
                      className="secondary"
                      onClick={() => apply({ ...layout, items: layout.items.filter((_, j) => j !== i) }, "Improvement removed.")}
                    >
                      Remove {featureNames[item.feature]} · {item.length} m ({item.pose.x}, {item.pose.z})
                    </button>
                  ))}
                </>
              )}
            </>
          )}
        </div>
      </div>
      <div className="mp-total">
        <span>
          Land <b>{money(quote.purchase)}</b>
        </span>
        <span>
          Moves <b>{money(quote.relocations)}</b>
        </span>
        <span>
          Site works <b>{money(quote.infrastructure)}</b>
        </span>
        <strong>
          {money(quote.cost)}
          {quote.cost > 0 ? " · " + quote.days + " days" : ""}
        </strong>
        <button className="primary" onClick={() => setConfirm("submit")} disabled={!quote.cost || busy || missingFunds}>
          {missingFunds ? "Insufficient club funds" : "Review plan"}
        </button>
      </div>
      {error && <p className="error">{error}</p>}
      {confirm && (
        <Modal
          style={{ maxHeight: "90vh", overflowY: "auto" }}
          title={confirm === "discard" ? "Discard this draft?" : "Review Masterplan"}
          onClose={() => {
            if (!busy) setConfirm(null);
          }}
          footer={
            <>
              <button className="secondary" disabled={busy} onClick={() => setConfirm(null)}>
                Keep editing
              </button>
              <button
                className="primary"
                disabled={busy}
                onClick={async () => {
                  if (confirm === "discard") {
                    close();
                    return;
                  }
                  const ok = await submit({ kind: "masterplan", club: e.club_id, revision: state.revision, layout, expected: quote.cost });
                  if (ok) close();
                  else setConfirm(null);
                }}
              >
                {confirm === "discard" ? "Discard" : submitText}
              </button>
            </>
          }
        >
          {confirm === "discard" ? (
            <p>Your proposed changes will be lost. The existing estate is unchanged.</p>
          ) : (
            <>
              <p>
                {view.club} · {niceDate(e.today)}
              </p>
              {!!quote.land.length && <p>Acquire {quote.land.map((k) => landNames[k]).join(", ")}.</p>}
              {quote.moves.map((k) => (
                <p key={k}>
                  {moveLabel(k)} → {siteNames[layout.placements[k].site]} ({layout.placements[k].x}, {layout.placements[k].z}) ·{" "}
                  {layout.placements[k].turn * 90}°
                </p>
              ))}
              <p>
                {quote.added.length} improvements added · {quote.removed.length} removed
              </p>
              {!!(quote.added.length + quote.removed.length) && (
                <details>
                  <summary>Itemised works</summary>
                  {[...quote.added, ...quote.removed].map((item, i) => (
                    <p key={i} className="small">
                      {i < quote.added.length ? "Add" : "Remove"} {featureNames[item.feature]} · {siteNames[item.pose.site]} ({item.pose.x},{" "}
                      {item.pose.z}) · {item.length} m
                    </p>
                  ))}
                </details>
              )}
              <strong>
                £{quote.cost.toLocaleString("en-GB")} · {quote.days} days from approval
              </strong>
              <p>
                {owner ? "The club pays now." : "The board decides at a meeting. The club pays only if approved."} The new layout opens at
                handover.
              </p>
            </>
          )}
        </Modal>
      )}
    </Modal>
  );
}
