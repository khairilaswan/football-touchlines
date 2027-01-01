import { useCallback, useEffect, useMemo, useRef, useState, type ReactNode } from "react";
import { createPortal } from "react-dom";
import "../facilities/estate/estate.css";
import { savedQuality } from "../screens/career/live/three/quality";
import { homeApi } from "./api";
import DecoratePanel from "./DecoratePanel";
import { pushed, turned, withPiece, without } from "./edits";
import "./home.css";
import { firstLook, kindOf, place, tidy, type KindId } from "./looks";
import { planOf } from "./plans";
import { loadOffice, officeApi, signsOf } from "../office/office";
import SpotLabels, { type LabelsHandle } from "../office/SpotLabels";
import type { SpotId } from "./desk";
import type { HomeKind, HomeLook, HomeView } from "./types";
import type { HomeViewer, Mode } from "./viewer";

const steps: Record<string, [number, number]> = { ArrowLeft: [-1, 0], ArrowRight: [1, 0], ArrowUp: [0, -1], ArrowDown: [0, 1] };

interface Props {
  onClose: () => void;
  /** What the agent said when the player got the keys. */
  notice?: string;
  /** A home that the agent has, to look at before it is paid for. Without it, the page shows the player's own. */
  listed?: HomeKind;
  /** What the agent says about that home. */
  children?: ReactNode;
  /** The player's office instead of a home. Its things open the screens of the game. */
  office?: (id: SpotId) => void;
}

/** A home or the office, straight from the inside: to walk through and to look into from above. The player can decorate their own. */
export default function HomePage({ onClose, notice, listed, children, office }: Props) {
  const [home, setHome] = useState<HomeView>(),
    [failed, setFailed] = useState<string>(),
    [look, setLook] = useState<HomeLook>(),
    [past, setPast] = useState<HomeLook[]>([]);
  const [mode, setMode] = useState<Mode>(office ? "seat" : "inside"),
    [evening, setEvening] = useState(false),
    [decorating, setDecorating] = useState(false),
    [room, setRoom] = useState(office ? "office" : "living"),
    [chosen, setChosen] = useState<number | null>(null);
  const [ready, setReady] = useState(false),
    [flat, setFlat] = useState(false),
    [note, setNote] = useState<string | null>(null),
    [saving, setSaving] = useState<"" | "busy" | "done">("");
  const surface = useRef<HTMLDivElement>(null),
    page = useRef<HTMLElement>(null),
    viewer = useRef<HomeViewer>();
  const [quality] = useState(() => savedQuality(localStorage.getItem("fsw.match.quality"), navigator.hardwareConcurrency));
  const atWork = !!office,
    labels = useRef<LabelsHandle>(null);
  const plan = useMemo(() => home && planOf(home), [home]);

  useEffect(() => page.current?.focus(), []);
  useEffect(() => {
    let live = true;
    setReady(false);
    setFailed(undefined);
    (atWork ? loadOffice() : homeApi.view(listed))
      .then((v) => {
        if (!live) return;
        setLook(tidy(planOf(v), v.look));
        // The next home is shown in the same light.
        if (!latest.current.look) setEvening(v.minute < 7 * 60 || v.minute >= 18 * 60);
        if (!atWork) setRoom("living");
        setHome(v);
      })
      .catch((e) => live && setFailed(String(e)));
    return () => {
      live = false;
    };
  }, [listed, atWork]);

  // ---------------------------------------------------------- saving
  // Shortly after the last change, and at once when the page closes.
  const waiting = useRef<{ look: HomeLook | null; timer: number } | null>(null);
  const store = useCallback(() => {
    const next = waiting.current;
    if (!next) return;
    clearTimeout(next.timer);
    waiting.current = null;
    (atWork ? officeApi : homeApi)
      .decorate(next.look)
      .then(() => {
        setFailed(undefined);
        setSaving((s) => (s && !waiting.current ? "done" : s));
      })
      .catch((e) => {
        setSaving("");
        setFailed("Your changes were not saved. " + String(e));
      });
  }, [atWork]);
  const keep = useCallback(
    (next: HomeLook | null) => {
      if (waiting.current) clearTimeout(waiting.current.timer);
      waiting.current = { look: next, timer: window.setTimeout(store, 700) };
      setSaving("busy");
    },
    [store],
  );
  useEffect(() => store, [store]);

  const latest = useRef({ look, mode, evening, chosen, decorating, past });
  latest.current = { look, mode, evening, chosen, decorating, past };
  const change = useCallback(
    (next: HomeLook | undefined) => {
      const { look } = latest.current;
      if (!look) return;
      if (!next) return setNote("There is no free place for that.");
      setNote(null);
      setPast((p) => [...p.slice(-60), look]);
      setLook(next);
      viewer.current?.look(next);
      keep(next);
    },
    [keep],
  );
  const undo = useCallback(() => {
    const { past } = latest.current,
      before = past[past.length - 1];
    if (!before) return;
    setNote(null);
    setPast(past.slice(0, -1));
    setLook(before);
    viewer.current?.look(before);
    keep(before);
  }, [keep]);

  // ---------------------------------------------------------- the picture
  const ends = useRef(onClose),
    opens = useRef(office);
  ends.current = onClose;
  opens.current = office;
  useEffect(() => {
    if (!home || !plan) return;
    let live = true,
      frame = 0;
    const lost = () => {
      if (!live) return;
      viewer.current = undefined;
      setFlat(true);
    };
    import("./viewer")
      .then(({ mountHome }) => {
        // The page draws its loading note before the home takes the thread.
        frame = requestAnimationFrame(() => {
          frame = requestAnimationFrame(() => {
            if (!live || !surface.current) return;
            try {
              const canvas = document.createElement("canvas"),
                { look, mode, evening } = latest.current;
              canvas.setAttribute("aria-label", `3D view of the ${atWork ? "office" : "home"}. Drag to look around, and walk with W, A, S and D or the arrow keys.`);
              surface.current.replaceChildren(canvas);
              viewer.current = mountHome(canvas, home, plan, look!, quality, { evening, mode }, {
                select: setChosen,
                moved: (piece) => change(withPiece(latest.current.look!, piece)),
                entered: setRoom,
                lost,
                labels: (list, w, h) => labels.current?.place(list, w, h),
                open: atWork ? (id) => opens.current?.(id) : undefined,
              });
              // Somebody who goes from home to home with the keys stays on the button.
              if (!page.current?.querySelector(":focus-visible")) canvas.focus({ preventScroll: true });
              frame = requestAnimationFrame(() => live && setReady(true));
            } catch (e) {
              console.warn("The home can't be drawn", e);
              lost();
            }
          });
        });
      })
      .catch(lost);
    return () => {
      live = false;
      cancelAnimationFrame(frame);
      viewer.current?.dispose();
      viewer.current = undefined;
    };
  }, [home, plan, quality, change, atWork]);
  useEffect(() => viewer.current?.evening(evening), [evening]);
  useEffect(() => viewer.current?.edit(decorating, chosen), [decorating, chosen, ready]);

  const go = (next: Mode, id?: string) => {
    setMode(next);
    if (id) setRoom(id);
    viewer.current?.enter(next, id);
  };
  const decorate = (on: boolean) => {
    // Nobody can move the chair that they sit on.
    if (on && mode === "seat") go("above");
    setDecorating(on);
    setChosen(null);
    setNote(null);
  };
  const add = (kind: KindId) => {
    const { look } = latest.current,
      at = viewer.current?.aim();
    if (!plan || !look || !at) return;
    const piece = place(plan, look.pieces, kind, at.x, at.z);
    if (!piece) return setNote(`There is no free place for this: ${kindOf(kind)!.name}. Move or remove something first.`);
    change({ ...look, pieces: [...look.pieces, piece] });
    setChosen(piece.id);
  };

  useEffect(() => {
    const keys = (e: KeyboardEvent) => {
      if (document.querySelector(".modal-backdrop")) return;
      const { look, chosen, decorating } = latest.current,
        piece = look?.pieces.find((p) => p.id === chosen);
      if (e.key === "Escape") {
        // Out of one thing at a time: the piece, the panel, the page
        e.stopImmediatePropagation();
        if (piece) setChosen(null);
        else if (decorating) setDecorating(false);
        else ends.current();
        return;
      }
      if (!decorating || !plan || !look || e.altKey) return;
      if ((e.ctrlKey || e.metaKey) && e.key.toLowerCase() === "z") {
        e.preventDefault();
        undo();
        return;
      }
      if (!piece || e.ctrlKey || e.metaKey) return;
      if (e.key.toLowerCase() === "r") change(turned(plan, look, piece, e.shiftKey ? -1 : 1));
      else if ((e.key === "Delete" || e.key === "Backspace") && !kindOf(piece.kind)!.fixed) {
        change(without(look, piece.id));
        setChosen(null);
      } else if (steps[e.key]) {
        // The piece moves, and nobody walks.
        e.preventDefault();
        e.stopImmediatePropagation();
        const [dx, dz] = viewer.current?.across(...steps[e.key]) ?? steps[e.key];
        change(pushed(plan, look, piece, dx * 0.15, dz * 0.15));
      }
    };
    window.addEventListener("keydown", keys, { capture: true });
    return () => window.removeEventListener("keydown", keys, { capture: true });
  }, [plan, change, undo]);

  const piece = look?.pieces.find((p) => p.id === chosen),
    name = office ? "Your office" : listed ? "A home to look at" : "Your home",
    short = office ? "your office" : listed ? "this home" : "your home";
  return createPortal(
    <section className="estate estate-wide own-home" aria-label={name} ref={page} tabIndex={-1}>
      <div className="estate-bar">
        <div className="estate-title">
          <span className="fac-eyebrow">{home ? `${home.city} · ${home.held.replace(/\.$/, "")}` : listed ? "Estate agent" : name}</span>
          <h2>{home?.title ?? name}</h2>
        </div>
        {!flat && (
          <>
            <div className="estate-switch" role="group" aria-label="View">
              {office && (
                <button type="button" aria-pressed={mode === "seat"} disabled={decorating} onClick={() => go("seat")}>
                  At your desk
                </button>
              )}
              <button type="button" aria-pressed={mode === "inside"} onClick={() => go("inside", mode === "inside" ? undefined : room)}>
                Walk through
              </button>
              <button type="button" aria-pressed={mode === "above"} onClick={() => go("above")}>
                From above
              </button>
            </div>
            <div className="estate-switch" role="group" aria-label="Light">
              <button type="button" aria-pressed={!evening} onClick={() => setEvening(false)}>
                Day
              </button>
              <button type="button" aria-pressed={evening} onClick={() => setEvening(true)}>
                Evening
              </button>
            </div>
            {!listed && (
              <button type="button" className={decorating ? "secondary" : ""} disabled={!ready} aria-expanded={decorating} onClick={() => decorate(!decorating)}>
                {decorating ? "Finish decorating" : "Decorate"}
              </button>
            )}
          </>
        )}
        <button type="button" className="estate-expand" onClick={onClose}>
          Close
        </button>
      </div>
      <div className="own-home-notes" role="status">
        {failed && <p className="error">{failed}</p>}
        {flat && <p className="fac-note">3D is unavailable here, so {short} can't be shown.</p>}
        {notice && <p className="notice">{notice}</p>}
      </div>
      {!flat && (
        <div className={"estate-body" + (decorating || listed ? "" : " own-home-full")}>
          <div className="estate-stage">
            <div className="estate-orbit">
              <div className="estate-surface" ref={surface} />
            </div>
            {!ready && !failed && (
              <div className="estate-loading" role="status" aria-live="polite">
                <span className="estate-spinner" aria-hidden="true" />
                <strong>Opening {short}…</strong>
              </div>
            )}
            {ready && plan && (
              <>
                <p className="own-home-hint">
                  {decorating
                    ? piece
                      ? "Drag the marked piece to move it"
                      : "Click a piece to change it"
                    : mode === "seat"
                      ? "Drag to look around. Click a thing to open it"
                      : mode === "inside"
                        ? "Drag to look around. Walk with W A S D or the arrow keys"
                        : "Drag to turn. Scroll to zoom"}
                </p>
                {plan.rooms.length > 1 && (
                  <div className="estate-tools own-home-rooms" role="group" aria-label="Rooms">
                    {plan.rooms.map((r) => (
                      <button type="button" key={r.id} aria-pressed={mode === "inside" && r.id === room} onClick={() => go(mode, r.id)}>
                        {r.name}
                      </button>
                    ))}
                  </div>
                )}
                {office && mode === "seat" && home?.facts && (
                  <SpotLabels signs={signsOf(home.facts)} margins={[44, 8]} onOpen={office} onFace={(id) => viewer.current?.face(id)} handle={labels} />
                )}
              </>
            )}
          </div>
          {decorating && home && plan && look && (
            <DecoratePanel
              home={home}
              plan={plan}
              look={look}
              room={room}
              onRoom={(id) => go(mode, id)}
              piece={piece}
              onPiece={setChosen}
              change={change}
              add={add}
              undo={past.length ? undo : null}
              reset={() => {
                setChosen(null);
                change(firstLook(plan));
              }}
              saved={saving === "busy" ? "Saving…" : saving === "done" ? "Saved." : ""}
              note={note}
            />
          )}
          {children}
        </div>
      )}
    </section>,
    document.body,
  );
}
