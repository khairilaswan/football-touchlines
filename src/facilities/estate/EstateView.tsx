import { useEffect, useMemo, useRef, useState, type ReactNode } from "react";
import { savedQuality } from "../../screens/career/live/three/quality";
import Icon from "../../ui/icons";
import { facilitiesApi } from "../api";
import type { FacilityKind, FacilitiesView, FacilityRow } from "../types";
import { estatePlan, type Identity, type Plan, type Plot } from "./plan";
import type { Viewer } from "./viewer";
import "./estate.css";

interface Props {
  view: FacilitiesView;
  card: (facility: FacilityRow) => ReactNode;
  problems: () => void;
}

function note(p: Plot) {
  if (p.issues) return "Problem reported";
  if (p.row.work) return "Work underway";
  if (p.row.waiting != null) return "Awaiting board";
  return p.row.level ? p.row.condition_word : "Not installed";
}

function MapView({ plan, selected, choose }: { plan: Plan; selected?: Plot; choose: (kind: FacilityKind) => void }) {
  return (
    <svg className="estate-plan" viewBox="-221 -130 442 260" aria-label="Club estate site plan">
      <defs>
        <pattern id="estate-lines" width="8" height="8" patternUnits="userSpaceOnUse">
          <path d="M0 8V0H8" fill="none" stroke="#c8e2d6" strokeWidth=".24" opacity=".24" />
        </pattern>
      </defs>
      <rect x="-221" y="-130" width="442" height="260" fill="url(#estate-lines)" />
      <path d="M-210 -111H210V115H-210ZM0 -111V115" fill="none" stroke="#93ada7" opacity=".45" strokeWidth="5" />
      {[...plan.lots]
        .sort((a, b) => Number(a.row.kind === "pitch") - Number(b.row.kind === "pitch"))
        .map((p) => {
          const { row: r, width: w, depth: d } = p,
            field = r.kind === "pitch" || r.kind === "training_ground";
          return (
            <g
              key={r.kind}
              onClick={() => choose(r.kind)}
              transform={`translate(${p.x} ${p.z})`}
              stroke={selected === p ? "#e7ff6c" : "#b8d4cc"}
              strokeWidth={selected === p ? 1.8 : 0.65}
            >
              <title>
                {r.name} · {note(p)}
              </title>
              <rect
                x={-w / 2}
                y={-d / 2}
                width={w}
                height={d}
                rx={r.kind === "stadium" ? 16 : 2}
                fill={!r.level ? "#224047" : field ? "#35775b" : "#45606a"}
                strokeDasharray={r.level ? undefined : "3 2"}
              />
              {field && r.level > 0 && (
                <g fill="none" strokeWidth=".55">
                  <circle r="9.15" />
                  <path d={`M0 ${-d / 2}v${d}M${-w / 2} -20h16v40h-16M${w / 2} -20h-16v40h16`} />
                </g>
              )}
            </g>
          );
        })}
    </svg>
  );
}

function Dot({ p, index }: { p: Plot; index: number }) {
  const state = p.issues ? "alert" : p.row.work ? "work" : p.row.waiting != null ? "pending" : !p.row.level ? "empty" : "";
  return <span className={"estate-dot " + state}>{p.issues ? "!" : String(index + 1).padStart(2, "0")}</span>;
}

export default function EstateView({ view, card, problems }: Props) {
  const [identity, setIdentity] = useState<Identity | null | undefined>();
  const [key, select] = useState<FacilityKind>();
  const [map, setMap] = useState(false),
    [failed, setFailed] = useState(false);
  const [pins, setPins] = useState(true),
    [wide, setWide] = useState(false);
  const surface = useRef<HTMLDivElement>(null),
    markers = useRef<HTMLDivElement>(null),
    viewer = useRef<Viewer>();
  const [quality] = useState(() => savedQuality(localStorage.getItem("fsw.match.quality"), navigator.hardwareConcurrency));
  useEffect(() => {
    let live = true;
    facilitiesApi
      .info()
      .then((i) => {
        if (live) setIdentity(i ?? null);
      })
      .catch(() => {
        if (live) setIdentity(null);
      });
    return () => {
      live = false;
    };
  }, [view.club]);
  const plan = useMemo(() => estatePlan(view, identity ?? null), [view, identity]);
  const selected = plan.lots.find((p) => p.row.kind === key);
  const latest = useRef(selected);
  useEffect(() => {
    latest.current = selected;
    viewer.current?.focus(selected);
  }, [selected]);

  useEffect(() => {
    if (map || identity === undefined) return;
    let live = true;
    function fallback() {
      if (live) {
        setFailed(true);
        setMap(true);
      }
    }
    import("./viewer")
      .then(({ mountEstate }) => {
        if (!live) return;
        // A released WebGL context cannot be reused on a refreshed save.
        const canvas = document.createElement("canvas");
        canvas.setAttribute("aria-label", "3D club estate. Drag to orbit, right-drag to pan, scroll to zoom or choose a facility.");
        surface.current!.replaceChildren(canvas);
        viewer.current = mountEstate(canvas, markers.current!, plan, quality, select, fallback);
        viewer.current.focus(latest.current, false);
      })
      .catch(fallback);
    return () => {
      live = false;
      viewer.current?.dispose();
      viewer.current = undefined;
    };
  }, [map, plan, quality, identity]);

  useEffect(() => {
    if (!wide) return;
    const escape = (e: KeyboardEvent) => {
      if (e.key === "Escape") setWide(false);
    };
    window.addEventListener("keydown", escape);
    return () => window.removeEventListener("keydown", escape);
  }, [wide]);
  const overview = () => {
    select(undefined);
    viewer.current?.focus();
  };
  const choose = (k: FacilityKind) => {
    if (k === key) viewer.current?.focus(selected);
    else select(k);
  };
  const list = plan.lots;
  const index = selected ? list.indexOf(selected) : -1;
  const move = (zoom: number, yaw = 0) => viewer.current?.move(zoom, yaw);
  const row = selected?.row;
  return (
    <section className={"estate" + (wide ? " estate-wide" : "") + (failed ? " estate-fallback" : "")} aria-label="Club Estate">
      <div className="estate-bar">
        <div className="estate-title">
          <span className="fac-eyebrow">
            {view.club}
            {plan.town && " · " + plan.town}
          </span>
          <h2>Club Estate</h2>
        </div>
        <div className="estate-switch">
          <button
            aria-pressed={!map}
            onClick={() => {
              setFailed(false);
              setMap(false);
            }}
          >
            3D view
          </button>
          <button aria-pressed={map} onClick={() => setMap(true)}>
            Site plan
          </button>
        </div>
        <button className="estate-expand" onClick={() => setWide(!wide)}>
          {wide ? "Exit full view" : "Expand"}
        </button>
      </div>
      {failed && (
        <p role="status" className="fac-note">
          3D is unavailable. You can still explore the site plan or retry 3D view.
        </p>
      )}
      <div className="estate-body">
        <div className="estate-stage">
          <div className={map ? "estate-paper" : "estate-orbit"}>
            {map ? <MapView plan={plan} selected={selected} choose={choose} /> : <div className="estate-surface" ref={surface} />}
            <div key={map ? "plan" : "3d"} ref={markers} className={"estate-markers" + (pins || map ? "" : " estate-hide")}>
              {list.map((p, i) => (
                <button
                  key={p.row.kind}
                  data-plot={p.row.kind}
                  className={"estate-pin" + (p === selected ? " chosen" : "")}
                  style={
                    map
                      ? {
                          left: ((p.x + 221) / 442) * 100 + "%",
                          top: ((p.z + (p.row.kind === "stadium" ? plan.width / 2 + 14 : 0) + 130) / 260) * 100 + "%",
                        }
                      : undefined
                  }
                  aria-label={"Inspect " + p.row.name}
                  title={p.row.name + " · " + note(p)}
                  onClick={() => choose(p.row.kind)}
                >
                  <Dot p={p} index={i} />
                  <span className="estate-caption">{p.row.name}</span>
                </button>
              ))}
            </div>
          </div>
          {!map && (
            <div className="estate-tools">
              <button onClick={overview} aria-label="Reset camera">
                <Icon name="home" size={16} />
              </button>
              <button onClick={() => move(1, -0.42)} aria-label="Orbit left">
                ↶
              </button>
              <button onClick={() => move(1, 0.42)} aria-label="Orbit right">
                ↷
              </button>
              <button onClick={() => move(0.79)} aria-label="Zoom in">
                +
              </button>
              <button onClick={() => move(1.26)} aria-label="Zoom out">
                −
              </button>
              <button onClick={() => setPins(!pins)} aria-pressed={pins}>
                <Icon name="location" size={15} /> Pins
              </button>
            </div>
          )}
        </div>
        <aside className="estate-rail" aria-label="Estate directory">
          {selected && row ? (
            <div className="estate-detail" key={row.kind}>
              <div className="estate-nav">
                <button onClick={overview}>‹ Directory</button>
                <button aria-label="Previous facility" onClick={() => choose(list[(index + list.length - 1) % list.length].row.kind)}>
                  ‹
                </button>
                <button aria-label="Next facility" onClick={() => choose(list[(index + 1) % list.length].row.kind)}>
                  ›
                </button>
              </div>
              {row.kind === "stadium" && view.stadium && (
                <p>
                  <strong>{view.stadium.name}</strong>
                  <br />
                  {view.stadium.capacity.toLocaleString("en-GB")} seats · {view.stadium.covered_pct}% covered
                </p>
              )}
              {row.kind === "pitch" && view.stadium && (
                <p>
                  {view.stadium.pitch_length_m} × {view.stadium.pitch_width_m} m · {view.stadium.surface}
                </p>
              )}
              {row.kind === "training_ground" && (
                <p>
                  <strong>{view.training_ground}</strong>
                </p>
              )}
              {card(row)}
              {!!selected.issues && (
                <button className="secondary" onClick={problems}>
                  View problems ({selected.issues})
                </button>
              )}
              {row.kind === "stadium" && plan.statues.length > 0 && (
                <div>
                  <h4>Plaza statues</h4>
                  {plan.statues.map((s) => (
                    <p key={s.id}>
                      {s.honouree} · {s.role}
                    </p>
                  ))}
                </div>
              )}
            </div>
          ) : (
            <>
              <div className="estate-rail-head">
                <strong>Directory</strong>
                <span>
                  {list.filter((p) => p.row.level).length} / {list.length} installed
                </span>
              </div>
              {list.map((p, i) => (
                <button className="estate-row" key={p.row.kind} title={note(p)} onClick={() => choose(p.row.kind)}>
                  <Dot p={p} index={i} />
                  <span>{p.row.name}</span>
                  <small>
                    {p.issues
                      ? "Issue"
                      : p.row.work
                        ? "Works"
                        : p.row.waiting != null
                          ? "Board"
                          : p.row.level
                            ? "Lv " + p.row.level
                            : "Vacant"}
                  </small>
                </button>
              ))}
            </>
          )}
        </aside>
      </div>
      <div className="estate-foot">
        <span>{map ? "Select a plot to inspect its facilities." : "Drag to orbit · Right-drag to pan · Scroll to zoom"}</span>
        <span>Illustrative layout · Current club data</span>
      </div>
    </section>
  );
}
