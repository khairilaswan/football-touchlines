import { useState, useMemo, useRef, useEffect } from "react";
import { money, niceDate } from "../../api";
import Modal from "../../ui/Modal";
import { savedQuality } from "../../screens/career/live/three/quality";
import { motionReduced } from "../../ui/prefs";
import type { FacilitiesView, FacilitiesChange } from "../types";
import { Blueprint } from "./Blueprint";
import { SitePicker } from "./Masterplan";
import { estatePlan, type Identity, type Plan, type Plot } from "./plan";
import type { GroundModel } from "./spread";
import type { Site } from "./layout";
import { ends, historicView, reshapes, stadiumQuote, type Bowl, type Stand } from "./stadium";
import { Farewell } from "./Farewell";
import type { Viewer } from "./viewer";
import { useSquad } from "./useSquad";
import { cameras, stops, type CameraMode, type Sky } from "./cameras";
import "./studio.css";

interface Props {
  view: FacilitiesView;
  identity: Identity | null;
  /** The authored 3D model of the ground, if it has one. */
  model?: GroundModel;
  initialSite: Site;
  close: () => void;
  submit: (c: FacilitiesChange) => Promise<boolean>;
  busy: boolean;
  error: string | null;
}
function BowlMap({ design, closed, select }: { design: Bowl; closed: boolean[]; select: (i: number) => void }) {
  return (
    <svg viewBox="0 0 600 410" aria-label="Stadium plan" role="img" className="studio-map">
      <rect x={136} y={100} width={328} height={210} fill="#247653" stroke="white" />
      <path d="M300 100v210 M136 150h48v110h-48 M464 150h-48v110h48" stroke="white" fill="none" />
      <circle cx={300} cy={205} r={32} fill="none" stroke="white" />
      {design.corners.map(
        (fill, i) =>
          fill && (
            <rect
              key={i}
              x={i < 2 ? 479 : 47}
              y={i === 0 || i === 3 ? 319 : 17}
              width="74"
              height="74"
              rx="12"
              fill={design.sides[i].colour}
            />
          ),
      )}
      {design.sides.map((s, i) => (
        <g
          key={i}
          onClick={() => select(i)}
          transform={["translate(300 356)", "translate(516 205) rotate(-90)", "translate(300 54)", "translate(84 205) rotate(90)"][i]}
        >
          <rect x={i % 2 ? -105 : -164} y={-37} width={i % 2 ? 210 : 328} height={74} rx={4} fill={s.colour} />
          <rect x={i % 2 ? -105 : -164} y={-37} width={i % 2 ? 210 : 328} height={74} fill="black" opacity={0.45} />
          <text textAnchor="middle" fill="white" y={-4}>
            {s.name.slice(0, 21)}
          </text>
          <text textAnchor="middle" fill="white" y={16} fontSize={13}>
            {closed[i]
              ? Math.ceil(s.capacity / 2).toLocaleString() + " open · works"
              : s.capacity.toLocaleString() + " · " + s.tiers + "T · " + s.cover + "% roof"}
          </text>
        </g>
      ))}
    </svg>
  );
}
function Stage({
  plan,
  mode,
  plot,
  sky,
  children,
  description,
  mounted,
}: {
  plan: Plan;
  mode: CameraMode;
  plot?: Plot;
  sky: Sky;
  children: React.ReactNode;
  description: string;
  /** Gets the view when it is ready, and nothing when it is gone. */
  mounted?: (viewer: Viewer | undefined) => void;
}) {
  const host = useRef<HTMLDivElement>(null),
    api = useRef<Viewer>();
  const [failed, setFailed] = useState(false),
    [map, setMap] = useState(false),
    [loading3d, setLoading3d] = useState(true),
    [stats, setStats] = useState("");
  const current = useRef({ plan, mode, plot, sky, mounted });
  current.current = { plan, mode, plot, sky, mounted };
  useEffect(() => {
    if (map) {
      setLoading3d(false);
      return;
    }
    let live = true;
    let rafMount = 0;
    let rafReady = 0;
    setLoading3d(true);
    const fallback = () => {
      if (live) {
        setFailed(true);
        setMap(true);
        setLoading3d(false);
      }
    };
    import("./viewer")
      .then(({ mountEstate }) => {
        if (!live) return;
        rafMount = requestAnimationFrame(() => {
          if (!live || !host.current) return;
          try {
            const canvas = document.createElement("canvas");
            canvas.setAttribute("aria-label", "Club Estate camera. Use arrows to look around and W A S D to travel in walk and drone modes.");
            host.current.replaceChildren(canvas);
            const { plan, mode, plot, sky } = current.current;
            const quality = savedQuality(localStorage.getItem("fsw.match.quality"), navigator.hardwareConcurrency);
            const v = mountEstate(canvas, document.createElement("div"), plan, quality, () => {}, fallback);
            api.current = v;
            v.angle(mode, plot);
            v.sky(sky);
            current.current.mounted?.(v);
            rafReady = requestAnimationFrame(() => {
              if (live) setLoading3d(false);
            });
          } catch {
            fallback();
          }
        });
      })
      .catch(fallback);
    return () => {
      live = false;
      if (rafMount) cancelAnimationFrame(rafMount);
      if (rafReady) cancelAnimationFrame(rafReady);
      api.current?.dispose();
      api.current = undefined;
      current.current.mounted?.(undefined);
    };
  }, [map]);
  useEffect(() => {
    const v = api.current;
    if (!v) return;
    v.update(plan);
    v.sky(sky);
    setStats("");
  }, [plan, sky]);
  useEffect(() => {
    setStats("");
    api.current?.angle(mode, plot);
  }, [mode, plot, plan.lots]);
  function inspect() {
    const s = api.current?.stats();
    if (s) setStats(s.calls + " draw calls · " + s.geometries + " geometries · " + s.textures + " textures");
  }
  return (
    <div className="mp-drawing">
      <div className="mp-surface mp-paper">
        {map ? children : <div className="estate-orbit" ref={host} />}
        {!map && loading3d && (
          <div className="estate-loading" role="status" aria-live="polite">
            <span className="estate-spinner" aria-hidden="true" />
            <strong>Loading 3D view…</strong>
            <span>Preparing club grounds</span>
          </div>
        )}
        <div className="studio-overlay">
          {!map && (
            <>
              <button onClick={() => api.current?.capture()} title="Save this camera view without the controls">
                Save PNG
              </button>
              <button onClick={inspect}>Render stats</button>
            </>
          )}
          <button
            onClick={() => {
              setMap(!map);
              setFailed(false);
              setStats("");
            }}
          >
            {map ? (failed ? "Retry 3D" : "3D view") : "Site plan"}
          </button>
        </div>
      </div>
      <div className="mp-hint" aria-live="polite">
        {failed ? "3D unavailable. Showing the site plan." : description}
        {stats && <span>{stats}</span>}
      </div>
    </div>
  );
}

export function Designer({ view, identity, model, close, busy, submit, error }: Props) {
  const e = view.estate!,
    s = view.stadium!,
    original = e.bowl!.design;
  const [draft, edit] = useState(original),
    [i, setIndex] = useState(0),
    [section, setSection] = useState<"Stands" | "Ground">("Stands");
  const [review, setReview] = useState(false),
    [discard, setDiscard] = useState(false),
    [works, setWorks] = useState(false);
  const [preview, setPreview] = useState(draft);
  const cost = stadiumQuote(original, draft, e.unit, e.limit);
  const disabled = !!cost.reason || !cost.cost || busy || (view.seat === "owner" && cost.cost > view.balance);
  useEffect(() => {
    const timer = setTimeout(() => setPreview(draft), 180);
    return () => clearTimeout(timer);
  }, [draft]);
  // The custom 3D ground can't show other stands. It stays up while the builders are in, and goes at the handover.
  const custom = !!model && !e.bowl!.rebuilt;
  const goes = custom && !cost.reason && reshapes(original, draft);
  const rebuilt = !custom || (!works && reshapes(original, preview));
  const campus = useMemo(
    () => estatePlan({ ...view, estate: { ...e, bowl: { ...e.bowl!, rebuilt } } }, identity, "home", undefined, model),
    [view, e, identity, model, rebuilt],
  );
  const plan = useMemo(() => {
    const { design, closed } = works
      ? { design: original, closed: stadiumQuote(original, preview, e.unit, e.limit).closed }
      : { design: preview, closed: [false, false, false, false] };
    return { ...campus, bowl: { design, closed, rebuilt } };
  }, [campus, original, preview, e, works, rebuilt]);
  const stand = draft.sides[i];
  function side(p: Partial<Stand>) {
    edit({ ...draft, sides: draft.sides.map((a, j) => (i === j ? { ...a, ...p } : a)) });
  }
  const toggle = (label: string, checked: boolean, change: (b: boolean) => void) => (
    <label className="studio-check">
      <input type="checkbox" checked={checked} onChange={(ev) => change(ev.target.checked)} />
      {label}
    </label>
  );
  const exit = () => {
    if (busy) return;
    if (review) setReview(false);
    else if (discard) setDiscard(false);
    else if (cost.cost) setDiscard(true);
    else close();
  };
  const owner = view.seat === "owner";
  return (
    <Modal size="huge" className="mp-window studio" onClose={exit} title="Stadium designer">
      <div className="mp-tools">
        <strong>{s.name}</strong>
        <span>
          {s.capacity.toLocaleString()} → <b>{cost.capacity.toLocaleString()}</b> seats
        </span>
        <span className="muted">Site limit {e.limit.toLocaleString()}</span>
        <button className="secondary" aria-pressed={works} onClick={() => setWorks(!works)}>
          {works ? "Show finished design" : "Preview construction"}
        </button>
      </div>
      <div className="mp-grid">
        <Stage
          plan={plan}
          mode="Orbit"
          plot={plan.lots.find((p) => p.row.kind === "stadium")}
          sky="Day"
          description={
            works
              ? "During works · " + Math.min(e.available, cost.available).toLocaleString() + (custom ? " available · the ground looks the same until the handover" : " available · striped bays are closed")
              : "Finished design · drag to orbit, scroll to zoom"
          }
        >
          <BowlMap
            design={plan.bowl.design}
            closed={plan.bowl.closed}
            select={(i) => {
              setIndex(i);
              setSection("Stands");
            }}
          />
        </Stage>
        <div className="mp-sidebar">
          {discard ? (
            <>
              <h3>Discard changes?</h3>
              <button onClick={close}>Discard design</button>
              <button className="secondary" onClick={() => setDiscard(false)}>
                Keep editing
              </button>
            </>
          ) : review ? (
            <>
              <h3>Review stadium works</h3>
              {cost.changes.map((a) => (
                <div key={a.label} className="studio-line">
                  <span>{a.label}</span>
                  <strong>£{a.cost.toLocaleString()}</strong>
                </div>
              ))}
              <p>
                {cost.days} days from approval. Capacity during works is {Math.min(cost.available, e.available).toLocaleString()}. Half the
                seats in each stand undergoing structural work will close.
              </p>
              <p>{owner ? "The club pays once when you commission the work." : "The club pays only if the board approves."}</p>
              {goes && <Farewell name={s.name} />}
              <button disabled={busy} className="secondary" onClick={() => setReview(false)}>
                Edit design
              </button>
              {error && <p role="alert">{error}</p>}
            </>
          ) : (
            <>
              <div className="mp-pair">
                {(["Stands", "Ground"] as const).map((k) => (
                  <button key={k} className={section === k ? "primary" : "secondary"} onClick={() => setSection(k)}>
                    {k}
                  </button>
                ))}
              </div>
              {goes && <Farewell name={s.name} />}
              {section === "Stands" ? (
                <>
                  <label>
                    Stand
                    <select value={i} onChange={(ev) => setIndex(+ev.target.value)}>
                      {ends.map((end, j) => (
                        <option key={end} value={j}>
                          {end} · {draft.sides[j].capacity.toLocaleString()}
                        </option>
                      ))}
                    </select>
                  </label>
                  <label>
                    Stand name
                    <input maxLength={36} value={stand.name} onChange={(ev) => side({ name: ev.target.value })} />
                  </label>
                  <div className="mp-pair">
                    <label>
                      Capacity
                      <input
                        type="number"
                        min={50}
                        max={20000 * stand.tiers}
                        step={1}
                        value={stand.capacity || ""}
                        onChange={(ev) => side({ capacity: Math.max(0, Math.min(60000, Math.floor(+ev.target.value))) })}
                      />
                    </label>
                    <label>
                      Tiers
                      <select value={stand.tiers} onChange={(ev) => side({ tiers: +ev.target.value })}>
                        {[1, 2, 3].map((t) => (
                          <option key={t}>{t}</option>
                        ))}
                      </select>
                    </label>
                  </div>
                  <label>
                    Roof coverage · {stand.cover}%
                    <input
                      type="range"
                      min={0}
                      max={100}
                      step={1}
                      value={stand.cover}
                      onChange={(ev) => side({ cover: +ev.target.value })}
                    />
                  </label>
                  <label>
                    Seat colour
                    <input type="color" value={stand.colour} onChange={(ev) => side({ colour: ev.target.value })} />
                  </label>
                  {toggle("Hospitality boxes", stand.hospitality, (b) => side({ hospitality: b }))}
                  {toggle(ends[i] + " / " + ends[(i + 1) % 4] + " corner", draft.corners[i], (b) =>
                    edit({ ...draft, corners: draft.corners.map((x, j) => (j === i ? b : x)) }),
                  )}
                </>
              ) : (
                <>
                  <label>
                    Exterior
                    <select value={draft.style} onChange={(ev) => edit({ ...draft, style: ev.target.value as Bowl["style"] })}>
                      <option value="heritage">Heritage brick</option>
                      <option value="contemporary">Contemporary concrete</option>
                      <option value="arena">Steel arena</option>
                    </select>
                  </label>
                  <label>
                    Scoreboards
                    <select value={draft.screens} onChange={(ev) => edit({ ...draft, screens: +ev.target.value })}>
                      {[0, 1, 2].map((n) => (
                        <option key={n}>{n}</option>
                      ))}
                    </select>
                  </label>
                  {toggle("Corner floodlight towers", draft.towers, (b) => edit({ ...draft, towers: b }))}
                  {toggle("Players’ tunnel", draft.tunnel, (b) => edit({ ...draft, tunnel: b }))}
                  {toggle("Dugout shelters", draft.dugouts, (b) => edit({ ...draft, dugouts: b }))}
                  {toggle("Digital advertising", draft.digital, (b) => edit({ ...draft, digital: b }))}
                </>
              )}
              <button className="secondary" disabled={!cost.cost} onClick={() => edit(original)}>
                Reset design
              </button>
            </>
          )}
        </div>
      </div>
      <div className="mp-total">
        <span>Balance {money(view.balance)}</span>
        <span className="negative" role="status">
          {cost.reason || (owner && cost.cost > view.balance ? "Insufficient funds" : "")}
        </span>
        <strong>
          £{cost.cost.toLocaleString()} · {cost.cost ? cost.days : 0} days
        </strong>
        <button
          className="primary"
          disabled={disabled || discard}
          onClick={async () => {
            if (!review) {
              setReview(true);
              return;
            }
            if (
              await submit({
                kind: "stadium_design",
                club: e.club_id,
                plan: { venue: s.id!, original, design: draft },
                expected: cost.cost,
              })
            )
              close();
          }}
        >
          {review ? (owner ? "Commission stadium works" : "Submit to board") : "Review design"}
        </button>
      </div>
    </Modal>
  );
}

export function Tour({ view, identity, model, initialSite, close, history = false }: Props & { history?: boolean }) {
  const e = view.estate!;
  const archive = e.history ?? [];
  const [index, setIndex] = useState(history ? 0 : archive.length),
    [playing, setPlaying] = useState(false);
  const [selected, setSite] = useState<Site>(initialSite),
    [mode, changeMode] = useState<CameraMode>("Orbit"),
    [sky, setSky] = useState<Sky>("Day");
  const [step, changeStep] = useState(0),
    [guided, setGuided] = useState(false);
  const frame = archive[index];
  const v = useMemo(() => (frame ? historicView(view, frame) : view), [view, frame]);
  const state = v.estate!.state;
  const site = selected !== "home" && !state.layout.land.includes(selected) ? "home" : selected;
  const plan = useMemo(() => estatePlan(v, identity, site, undefined, model), [v, identity, site, model]);
  const list = useMemo(() => stops(plan), [plan]);
  const work = list.find((p) => p.works);
  const [viewer, setViewer] = useState<Viewer>();
  // Only the estate of today, not that of an earlier season.
  const squad = useSquad(viewer, plan, !frame, view);
  const active = mode === "Works" ? work : mode === "Guided" || mode === "Cinema" ? list[step % list.length] : undefined;
  const current = frame ? frame.year + " / " + String(frame.year + 1).slice(-2) : "Today";
  const prior = archive[index - 1];
  const capacity = v.stadium?.capacity ?? 0;
  useEffect(() => {
    if (!playing) return;
    if (index >= archive.length) {
      setPlaying(false);
      return;
    }
    const t = window.setTimeout(() => setIndex(index + 1), 2700);
    return () => clearTimeout(t);
  }, [playing, index, archive.length]);
  useEffect(() => {
    if (!guided || mode !== "Guided") return;
    const t = window.setInterval(() => changeStep((s) => (s + 1) % Math.max(1, list.length)), 5400);
    return () => clearInterval(t);
  }, [guided, mode, list.length]);
  const select = (mode: CameraMode) => {
    squad.choose(undefined);
    changeMode(mode);
    setGuided(mode === "Guided" && !motionReduced());
    changeStep(0);
  };
  const target = (i: number) => {
    squad.choose(undefined);
    setGuided(false);
    changeStep(i);
    changeMode("Guided");
  };
  return (
    <Modal title={history ? "Through the years" : "Club tour"} size="huge" className="mp-window studio" onClose={close}>
      <div className="mp-tools">
        <SitePicker
          site={site}
          layout={state.layout}
          select={(s) => {
            setSite(s);
            select("Orbit");
          }}
        />
        {history ? (
          <>
            <strong>{current}</strong>
            <input
              type="range"
              aria-label="Season"
              value={index}
              min={0}
              max={archive.length}
              step={1}
              disabled={!archive.length}
              onChange={(ev) => {
                setPlaying(false);
                setIndex(+ev.target.value);
              }}
            />
            <button
              disabled={!archive.length}
              onClick={() => {
                if (index === archive.length) setIndex(0);
                setPlaying(!playing);
              }}
            >
              {playing ? "Pause" : "Play timelapse"}
            </button>
          </>
        ) : (
          cameras.map((m) => (
            <button
              key={m}
              disabled={
                (m === "Works" && !work) ||
                (m === "Inside" && !list.some((p) => p.row.kind === "locker_room" && p.row.level)) ||
                (m === "Manager" && !list.some((p) => ["stadium", "training_ground"].includes(p.row.kind))) ||
                (!list.length && (m === "Cinema" || m === "Guided"))
              }
              className={mode === m ? "primary" : "secondary"}
              onClick={() => select(m)}
            >
              {m === "Inside" ? "Dressing room" : m}
            </button>
          ))
        )}
        <select disabled={mode === "Inside"} aria-label="Lighting" value={sky} onChange={(ev) => setSky(ev.target.value as Sky)}>
          {["Day", "Dusk", "Overcast"].map((s) => (
            <option key={s}>{s}</option>
          ))}
        </select>
      </div>
      <div className="mp-grid" onPointerMove={squad.back}>
        <Stage
          plan={plan}
          mode={mode}
          sky={sky}
          plot={active}
          mounted={setViewer}
          description={
            history
              ? current + " · " + niceDate(v.estate!.today)
              : mode === "Inside"
                ? "Dressing room · W A S D to walk · drag or arrows to look"
                : mode === "Drone" || mode === "Walk"
                  ? "Click the view · W A S D to move · drag or arrows to look · Shift for speed" +
                    (mode === "Drone" ? " · Q / E for height" : "")
                  : mode === "Manager"
                    ? "From the technical area · drag or use arrow keys to look around"
                    : active
                      ? active.row.name +
                        " · " +
                        (active.works?.label ?? (active.row.kind === "training_ground" && squad.note ? squad.note : active.row.level_name))
                      : "Drag to orbit · scroll to zoom · right-drag to pan"
          }
        >
          <Blueprint plan={plan} />
        </Stage>
        <div className="mp-sidebar">
          {squad.card}
          <h3>{v.stadium?.name || v.club}</h3>
          <strong>{capacity.toLocaleString()} capacity</strong>
          {!frame && e.available < capacity && <span>{e.available.toLocaleString()} open for matches</span>}
          {history ? (
            <>
              <p>
                {frame ? "Season snapshot" : "Live estate"} · {niceDate(v.estate!.today)}
              </p>
              {!archive.length && <p>Season history starts when you advance the career.</p>}
              {prior && (
                <>
                  {prior.capacity !== capacity && (
                    <b>
                      {capacity > prior.capacity ? "+" : ""}
                      {(capacity - prior.capacity).toLocaleString()} capacity
                    </b>
                  )}
                  {state.layout.land
                    .filter((x) => !prior.state.layout.land.includes(x))
                    .map((k) => (
                      <span key={k}>New land · {k}</span>
                    ))}
                  {v.facilities
                    .filter((r) => prior.items.some((s) => s.kind === r.kind && s.level !== r.level))
                    .map((r) => (
                      <span key={r.kind}>
                        {r.name} · level {r.level}
                      </span>
                    ))}
                </>
              )}
              {v.statues?.map((s) => (
                <span key={s.id}>
                  Statue · {s.honouree} · {niceDate(s.built_date)}
                </span>
              ))}
              <h4>Seasons</h4>
              {archive.map((a, i) => (
                <button
                  className={i === index ? "primary" : "secondary"}
                  key={a.year}
                  onClick={() => {
                    setPlaying(false);
                    setIndex(i);
                  }}
                >
                  {a.year} · {a.stadium} · {a.capacity.toLocaleString()}
                </button>
              ))}
              <button
                className={frame ? "secondary" : "primary"}
                onClick={() => {
                  setPlaying(false);
                  setIndex(archive.length);
                }}
              >
                Today
              </button>
            </>
          ) : (
            <>
              <p>
                {plan.matchday ? "Home matchday" : "Around the club"} · {list.length} stops
              </p>
              {mode === "Guided" && <button onClick={() => setGuided(!guided)}>{guided ? "Pause tour" : "Resume tour"}</button>}
            </>
          )}
          {work && (
            <p>
              {work.works?.label} · {work.row.name} · {Math.round(work.works!.progress * 100)}% · {niceDate(work.works!.done)}
            </p>
          )}
          {list.map((p, i) => (
            <button key={p.row.kind} className={p === active ? "primary" : "secondary"} onClick={() => target(i)}>
              {String(i + 1).padStart(2, "0")} · {p.row.name}
              {p.works ? " · Works" : ""}
            </button>
          ))}
        </div>
      </div>
    </Modal>
  );
}
