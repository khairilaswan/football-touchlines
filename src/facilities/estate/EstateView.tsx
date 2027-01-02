import { useEffect, useMemo, useRef, useState, type ReactNode } from "react";
import { savedQuality } from "../../screens/career/live/three/quality";
import Icon from "../../ui/icons";
import { facilitiesApi } from "../api";
import type { FacilityKind, FacilitiesView, FacilityRow } from "../types";
import { estatePlan, redesigned, type Identity, type Plot } from "./plan";
import { useGround } from "./useGround";
import { useSquad } from "./useSquad";
import type { Viewer } from "./viewer";
import "./estate.css";
import { Designer, Tour } from "./Studio";
import TrainingGround from "./TrainingGround";
import CanteenWindow from "../canteen/CanteenWindow";
import { money, niceDate } from "../../api";
import { Blueprint } from "./Blueprint";
import Masterplan, { SitePicker } from "./Masterplan";
import { progress, type Site } from "./layout";
import type { FacilitiesChange } from "../types";

interface Props {
  view: FacilitiesView;
  card: (facility: FacilityRow) => ReactNode;
  problems: () => void;
  board: () => void;
  submit: (c: FacilitiesChange) => Promise<boolean>;
  busy: boolean;
  error: string | null;
  /** After a chat in the canteen, which takes time. */
  onTime: () => void;
}

function note(p: Plot) {
  if (p.issues) return "Problem reported";
  if (p.works) return "Work underway";
  if (p.row.waiting != null) return "Awaiting board";
  return p.row.level ? p.row.condition_word : "Not installed";
}

function Dot({ p, index }: { p: Plot; index: number }) {
  const state = p.issues ? "alert" : p.works ? "work" : p.row.waiting != null ? "pending" : !p.row.level ? "empty" : "";
  return <span className={"estate-dot " + state}>{p.issues ? "!" : String(index + 1).padStart(2, "0")}</span>;
}

export default function EstateView({ view, card, problems, board, submit, busy, error, onTime }: Props) {
  const [planning, setPlanning] = useState(false);
  const [studio, open] = useState<"design" | "tour" | "history" | "training" | "gym" | "canteen">();
  const designWorks = view.stadium?.stand_works;
  const request = view.estate?.request?.stadium;
  const stadiumRow = view.facilities.find((f) => f.kind === "stadium");
  const [currentSite, setCurrentSite] = useState<Site>("home");
  const [preview, setPreview] = useState(false);
  const [showStadium, setShowStadium] = useState(false);
  const estate = view.estate,
    works = estate?.state.works,
    scheme = works ?? estate?.request;
  const planned = preview && !!scheme;
  const layout = planned ? scheme.layout : estate?.state.layout;
  const site = currentSite === "home" || layout?.land.includes(currentSite) ? currentSite : "home";
  const [identity, setIdentity] = useState<Identity | null | undefined>();
  const [key, select] = useState<FacilityKind>();
  const [map, setMap] = useState(false),
    [failed, setFailed] = useState(false),
    [viewerReady, setViewerReady] = useState(false);
  const [pins, setPins] = useState(true),
    [wide, setWide] = useState(false);
  const surface = useRef<HTMLDivElement>(null),
    markers = useRef<HTMLDivElement>(null),
    viewer = useRef<Viewer>();
  const [mounted, setMounted] = useState<Viewer>();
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
  const model = useGround(view.stadium, quality);
  const plan = useMemo(() => {
    const future = designWorks?.design ?? request?.design;
    const shown = (designWorks ? showStadium : preview) && future ? redesigned(view, future) : view;
    return estatePlan(shown, identity ?? null, site, layout, model ?? undefined);
  }, [view, identity, site, layout, designWorks, request, preview, showStadium, model]);
  const selected = plan.lots.find((p) => p.row.kind === key);
  const latest = useRef({ plan, selected });
  latest.current = { plan, selected };
  // The view stays open when the club changes. First the new site, then the way to the chosen facility.
  useEffect(() => viewer.current?.update(plan), [plan]);
  useEffect(() => viewer.current?.focus(selected), [selected]);
  const squad = useSquad(mounted, plan, !planned, view),
    { choose: watch } = squad;

  const known = identity !== undefined && model !== undefined;
  useEffect(() => {
    if (planning || studio || map || !known) {
      setViewerReady(false);
      return;
    }
    let live = true;
    let rafMount = 0;
    let rafReady = 0;
    setViewerReady(false);
    function fallback() {
      if (live) {
        setFailed(true);
        setMap(true);
        setViewerReady(false);
      }
    }
    import("./viewer")
      .then(({ mountEstate }) => {
        if (!live) return;
        // Let the browser paint the loading overlay before synchronous WebGL/Three.js scene construction.
        rafMount = requestAnimationFrame(() => {
          if (!live || !surface.current || !markers.current) return;
          try {
            // A released WebGL context cannot be used again.
            const canvas = document.createElement("canvas");
            canvas.setAttribute("aria-label", "3D club estate. Drag to orbit, right-drag to pan, scroll to zoom or choose a facility.");
            surface.current.replaceChildren(canvas);
            const { plan, selected } = latest.current;
            viewer.current = mountEstate(
              canvas,
              markers.current,
              plan,
              quality,
              (kind) => {
                watch(undefined);
                select(kind);
              },
              fallback,
            );
            viewer.current.focus(selected, false);
            setMounted(viewer.current);
            rafReady = requestAnimationFrame(() => {
              if (live) setViewerReady(true);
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
      viewer.current?.dispose();
      viewer.current = undefined;
      setMounted(undefined);
    };
  }, [planning, studio, map, quality, known, watch]);

  useEffect(() => {
    if (!wide || planning || studio) return;
    const escape = (e: KeyboardEvent) => {
      if (e.key === "Escape") setWide(false);
    };
    window.addEventListener("keydown", escape);
    return () => window.removeEventListener("keydown", escape);
  }, [wide, planning, studio]);
  const overview = () => {
    watch(undefined);
    select(undefined);
    viewer.current?.focus();
  };
  const choose = (k: FacilityKind) => {
    watch(undefined);
    if (k === key) viewer.current?.focus(selected);
    else select(k);
  };
  const list = plan.lots;
  const index = selected ? list.indexOf(selected) : -1;
  const move = (zoom: number, yaw = 0) => viewer.current?.move(zoom, yaw);
  const row = selected?.row;
  const props = { view, identity: identity ?? null, model: model ?? undefined, initialSite: site, close: () => open(undefined), busy, error, submit };
  return (
    <section className={"estate" + (wide ? " estate-wide" : "")} aria-label="Club Estate" onPointerMove={squad.back}>
      <div className="estate-bar">
        <div className="estate-title">
          <span className="fac-eyebrow">
            {view.club}
            {plan.town && " · " + plan.town}
          </span>
          <h2>Club Estate</h2>
        </div>
        {layout && (
          <SitePicker
            layout={layout}
            site={site}
            select={(s) => {
              setCurrentSite(s);
              select(undefined);
            }}
          />
        )}
        {estate && view.can_act && !scheme && (
          <button className="primary" onClick={() => setPlanning(true)}>
            Masterplan
          </button>
        )}
        {estate?.bowl &&
          view.stadium?.id != null &&
          view.can_act &&
          !designWorks &&
          !estate.request &&
          !stadiumRow?.work &&
          stadiumRow?.waiting == null && (
            <button className="secondary" onClick={() => open("design")}>
              Stadium designer
            </button>
          )}
        {estate && (
          <>
            <button className="secondary" onClick={() => open("tour")}>
              Club tour
            </button>
            <button className="secondary" onClick={() => open("training")}>
              Watch training
            </button>
            {!!view.facilities.find((f) => f.kind === "gym")?.level && (
              <button className="secondary" onClick={() => open("gym")}>
                Visit the gym
              </button>
            )}
            <button className="secondary" onClick={() => open("canteen")}>
              Canteen
            </button>
            <button className="secondary" onClick={() => open("history")}>
              Through the years
            </button>
          </>
        )}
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
      {studio === "design" && <Designer {...props} />}
      {(studio === "tour" || studio === "history") && <Tour {...props} history={studio === "history"} />}
      {(studio === "training" || studio === "gym") && <TrainingGround gym={studio === "gym"} refresh={view} onClose={() => open(undefined)} />}
      {studio === "canteen" && <CanteenWindow refresh={view} onClose={() => open(undefined)} onChange={onTime} />}
      {designWorks && estate && (
        <div className="mp-status">
          <strong>Stadium works · {estate.available.toLocaleString()} available</strong>
          <progress value={progress(estate.today, designWorks)} max="1" />
          <span>Handover {niceDate(designWorks.done)}</span>
          <button
            className="secondary"
            onClick={() => {
              setShowStadium(!showStadium);
              setCurrentSite("home");
            }}
          >
            {showStadium ? "Show current stadium" : "Preview finished stadium"}
          </button>
        </div>
      )}
      {planning && estate && (
        <Masterplan
          view={view}
          estate={estate}
          identity={identity ?? null}
          model={model ?? undefined}
          initialSite={site}
          close={() => setPlanning(false)}
          submit={submit}
          busy={busy}
          error={error}
        />
      )}
      {scheme && estate && (
        <div className="mp-status">
          <strong>
            {works ? "Estate works" : request ? "Stadium awaiting board" : "Masterplan awaiting board"} · {money(scheme.cost)}
          </strong>
          {works ? (
            <>
              <progress max="1" value={progress(estate.today, works)} />
              <span>
                {Math.floor(progress(estate.today, works) * 100)}% · Handover {niceDate(works.done)}
              </span>
            </>
          ) : (
            <button className="link" onClick={board}>
              Board requests
            </button>
          )}
          <button
            className="secondary"
            onClick={() => {
              setPreview(!preview);
              setCurrentSite("home");
              select(undefined);
            }}
          >
            {planned ? "Show current estate" : "Preview plan"}
          </button>
        </div>
      )}
      {failed && (
        <p role="status" className="fac-note">
          3D is unavailable. You can still explore the site plan or retry 3D view.
        </p>
      )}
      <div className="estate-body">
        <div className="estate-stage">
          <div
            className={map ? "estate-paper" : "estate-orbit"}
            style={
              map
                ? {
                    aspectRatio: plan.frame.width + "/" + plan.frame.depth,
                    width: "min(100cqw," + (100 * plan.frame.width) / plan.frame.depth + "cqh)",
                  }
                : undefined
            }
          >
            {map ? <Blueprint plan={plan} selected={selected} choose={choose} /> : <div className="estate-surface" ref={surface} />}
            <div
              key={map ? "plan" : "3d"}
              ref={markers}
              className={"estate-markers" + (map || (pins && viewerReady) ? "" : " estate-hide")}
            >
              {list.map((p, i) => (
                <button
                  key={p.row.kind}
                  data-plot={p.row.kind}
                  className={"estate-pin" + (p === selected ? " chosen" : "")}
                  style={
                    map
                      ? {
                          left: ((p.x - plan.frame.x + plan.frame.width / 2) / plan.frame.width) * 100 + "%",
                          top:
                            (((p.row.kind === "stadium" ? plan.pitch.z + plan.width / 2 + 14 : p.z) - plan.frame.z) / plan.frame.depth + 0.5) *
                              100 +
                            "%",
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
          {(map ? !known : !viewerReady) && (
            <div className="estate-loading" role="status" aria-live="polite">
              <span className="estate-spinner" aria-hidden="true" />
              <strong>Loading Club Estate…</strong>
              <span>Preparing 3D grounds and facilities</span>
            </div>
          )}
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
          {!map && squad.card ? (
            squad.card
          ) : selected && row ? (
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
                  {!map && squad.note && (
                    <>
                      <br />
                      {squad.note}
                    </>
                  )}
                </p>
              )}
              {selected.works && (
                <div className="mp-job">
                  <strong>
                    {selected.works.label} · {Math.floor(selected.works.progress * 100)}%
                  </strong>
                  <progress value={selected.works.progress} max="1" />
                  <span>
                    {selected.works.progress < 0.25 ? "Site preparation" : selected.works.progress < 0.75 ? "Main works" : "Finishing"} ·{" "}
                    {niceDate(selected.works.done)}
                  </span>
                </div>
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
              {list.length === 0 && <p className="muted small">No facilities on this site yet.</p>}
              {list.map((p, i) => (
                <button className="estate-row" key={p.row.kind} title={note(p)} onClick={() => choose(p.row.kind)}>
                  <Dot p={p} index={i} />
                  <span>{p.row.name}</span>
                  <small>
                    {p.issues
                      ? "Issue"
                      : p.works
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
        <span>{planned || (showStadium && designWorks) ? "Proposed layout · Preview only" : "Current club estate"}</span>
      </div>
    </section>
  );
}
