import { useCallback, useEffect, useMemo, useRef, useState, type ReactNode } from "react";
import { createPortal } from "react-dom";
import { invoke } from "@tauri-apps/api/core";
import "../../cars/cars.css";
import "../../facilities/estate/estate.css";
import "./kits.css";
import Kit, { FullKit } from "../../components/Kit";
import type { KitDetails, NumberStyle } from "../../components/kitDesign";
import { numberInks, paintNumber } from "../../screens/career/live/three/numbers";
import { usePressView } from "../../talk/press3d/usePressView";
import type { Id } from "../../types";
import KitStage from "./KitStage";
import {
  begin,
  change,
  COLLARS,
  colourOf,
  copyDesign,
  CREST_PLACES,
  detail,
  madeUp,
  NAMES,
  NUMBERS,
  openedAll,
  PATTERNS,
  redo,
  SHORTS,
  shuffled,
  SOCKS,
  SPONSOR_PLACES,
  SPONSOR_SIZES,
  styled,
  undo,
  unsaved,
  warnings,
  wearers,
  WHICH,
  type History,
  type KitFull,
  type KitRoom,
  type Shot,
  type Which,
} from "./plan";
import type { Light } from "./sets";

const KITS_VIEW = "fsw.kits.view";

const SHOTS: [Shot, string][] = [
  ["front", "Front"],
  ["back", "Back"],
  ["side", "Side"],
  ["chest", "Chest"],
  ["number", "Number"],
  ["legs", "Shorts and socks"],
  ["all", "All four kits"],
];
const LIGHTS: [Light, string][] = [
  ["studio", "Studio"],
  ["day", "Day match"],
  ["night", "Night match"],
];
type Part = "colours" | "pattern" | "collar" | "legs" | "number" | "sponsor";
/** Opening a part turns the player so that it can be seen. */
const PARTS: [Part, string, Shot][] = [
  ["colours", "Colours", "front"],
  ["pattern", "Pattern", "front"],
  ["collar", "Collar, sleeves and sides", "chest"],
  ["legs", "Shorts and socks", "legs"],
  ["number", "Name and number", "number"],
  ["sponsor", "Crest and sponsor", "chest"],
];

type ColourKey = { [K in keyof KitDetails]-?: KitDetails[K] extends string | undefined ? (K extends `${string}colour` | `${string}trim` | `${string}edge` | "sleeves" | "cuffs" | "sides" | "piping" ? K : never) : never }[keyof KitDetails];
interface Swatches {
  name: ColourKey;
  label: string;
  /** How it is when nobody picks a colour: one of the kit's own two, or something else, which needs a name. */
  usual: "main" | "trim" | { name: string };
  /** The part can be left out, although it is usually there. */
  none?: boolean;
}

/** One of the styles of a part, as a row of buttons. */
export function Styles<V extends string>({ label, quiet, all, value, onPick, draw }: { label: string; /** The heading above it already says it. */ quiet?: boolean; all: [V, string][]; value: V; onPick: (v: V) => void; draw?: (v: V) => ReactNode }) {
  return (
    <div className="kit-field" role="group" aria-label={label}>
      {!quiet && <span className="kit-label">{label}</span>}
      <div className={draw ? "kit-tiles" : "kit-chips"}>
        {all.map(([v, name]) => (
          <button type="button" key={v} aria-pressed={v === value} onClick={() => onPick(v)}>
            {draw?.(v)}
            <span>{name}</span>
          </button>
        ))}
      </div>
    </div>
  );
}

/** A colour of a part: the kit's own two, none, or any other. */
function Colour({ kit, part, onPick }: { kit: KitFull; part: Swatches; onPick: (value: string | undefined) => void }) {
  const { name, label, usual, none } = part,
    value = kit.details?.[name] as string | undefined,
    now = value ?? (typeof usual === "string" ? usual : undefined),
    own = value?.startsWith("#") ? value : undefined;
  const swatch = (key: "main" | "trim", title: string) => (
    <button type="button" className="kit-swatch" aria-pressed={now === key} title={title} aria-label={`${label}: ${title}`} onClick={() => onPick(key === usual ? undefined : key)}>
      <i style={{ background: colourOf(kit, key) }} />
    </button>
  );
  return (
    <div className="kit-field kit-line" role="group" aria-label={label}>
      <span className="kit-label">{label}</span>
      <div className="kit-swatches">
        {typeof usual !== "string" && (
          <button type="button" className="kit-word" aria-pressed={!value} onClick={() => onPick(undefined)}>
            {usual.name}
          </button>
        )}
        {none && (
          <button type="button" className="kit-word" aria-pressed={value === "none"} onClick={() => onPick("none")}>
            None
          </button>
        )}
        {swatch("main", "the shirt colour")}
        {swatch("trim", "the detail colour")}
        <label className="kit-swatch kit-any" data-on={!!own} title="Any other colour">
          <i style={{ background: own }} />
          <input type="color" aria-label={`${label}: any other colour`} value={own ?? colourOf(kit, now) ?? kit.secondary} onChange={(e) => onPick(e.target.value)} />
        </label>
      </div>
    </div>
  );
}

/** One of the kit's four main colours, with those the club already has. */
export function MainColour({ label, value, club, onPick }: { label: string; value: string; club: readonly string[]; onPick: (v: string) => void }) {
  return (
    <div className="kit-field kit-line" role="group" aria-label={label}>
      <span className="kit-label">{label}</span>
      <div className="kit-swatches">
        {club.map((c) => (
          <button type="button" className="kit-swatch" key={c} aria-pressed={c === value} aria-label={`${label}: ${c}`} title={c} onClick={() => onPick(c)}>
            <i style={{ background: c }} />
          </button>
        ))}
        <label className="kit-swatch kit-any" data-on={!club.includes(value)} title="Any other colour">
          <i style={{ background: club.includes(value) ? undefined : value }} />
          <input type="color" aria-label={`${label}: any other colour`} value={value} onChange={(e) => onPick(e.target.value)} />
        </label>
      </div>
    </div>
  );
}

/** A number as it is printed on this shirt. */
function Digits({ kit, style, text }: { kit: KitFull; style: NumberStyle; text: string }) {
  const canvas = useRef<HTMLCanvasElement>(null);
  const inks = numberInks({ shirt: kit.primary, trim: kit.secondary, pattern: kit.pattern, shorts: kit.shorts, details: kit.details });
  useEffect(() => {
    const g = canvas.current?.getContext("2d");
    if (!g) return;
    g.clearRect(0, 0, 112, 88);
    paintNumber(g, text, 56, 76, 62, 96, style, inks.shirt, inks.edge);
  }, [style, text, inks.shirt, inks.edge]);
  return <canvas ref={canvas} width={112} height={88} style={{ background: kit.primary }} />;
}

interface Props {
  /** A club of the database. Without it, the club of the career. */
  club?: Id;
  onClose: () => void;
  onSaved?: () => void;
}

/** Design the four kits of a club on a player in 3D, in the light of a studio or a match. */
export default function KitEditor({ club, onClose, onSaved }: Props) {
  const [room, setRoom] = useState<KitRoom | null>(null),
    [history, setHistory] = useState<History | null>(null),
    [saved, setSaved] = useState<History["now"] | null>(null);
  const [which, setWhich] = useState<Which>("home"),
    [part, setPart] = useState<Part | null>("colours"),
    // A new object each time, so that the same button again turns the player back.
    [view, setView] = useState<{ shot: Shot }>({ shot: "front" }),
    [light, setLight] = useState<Light>("studio");
  const [error, setError] = useState<string | null>(null),
    [note, setNote] = useState<string | null>(null),
    [busy, setBusy] = useState(false),
    [leaving, setLeaving] = useState(false);
  const look = (shot: Shot) => setView({ shot });
  const page = useRef<HTMLElement>(null),
    press = usePressView(true, KITS_VIEW);

  const load = useCallback(async () => {
    const room = await (club === undefined ? invoke<KitRoom>("kits_view") : invoke<KitRoom>("editor_kits", { club }));
    return { ...room, kits: openedAll(room.kits) };
  }, [club]);
  useEffect(() => {
    load()
      .then((room) => {
        setRoom(room);
        setHistory(begin(room.kits));
        setSaved(room.kits);
      })
      .catch((e) => setError(String(e)));
  }, [load]);

  const set = history?.now,
    kit = set?.[which],
    dirty = !!set && !!saved && unsaved(set, saved);
  const edit = useCallback(
    (mark: string, act: (kit: KitFull) => KitFull) => {
      setNote(null);
      setHistory((h) => h && change(h, { ...h.now, [which]: { ...act(h.now[which]), designed: true } }, `${which} ${mark}`, Date.now()));
    },
    [which],
  );
  const step = useCallback((way: typeof undo) => {
    setNote(null);
    setHistory((h) => h && way(h));
  }, []);
  const save = useCallback(async () => {
    if (!set) return false;
    setBusy(true);
    setError(null);
    try {
      setNote(club === undefined ? await invoke<string>("kits_save", { kits: set }) : await invoke<string>("editor_kits_save", { club, kits: set }));
      setSaved(set);
      onSaved?.();
      // The game makes up the kits that nobody designed to go with the others.
      const { kits } = await load();
      setSaved(madeUp(set, kits));
      setHistory((h) => h && { ...h, now: madeUp(h.now, kits) });
      return true;
    } catch (e) {
      setError(String(e));
      return false;
    } finally {
      setBusy(false);
    }
  }, [set, club, load, onSaved]);

  const close = () => (dirty && !leaving ? setLeaving(true) : onClose());
  const keys = useRef({ close, step });
  keys.current = { close, step };
  useEffect(() => {
    page.current?.focus();
    const down = (e: KeyboardEvent) => {
      if (document.querySelector(".modal-backdrop")) return;
      const key = e.key.toLowerCase();
      if (key === "escape") keys.current.close();
      else if ((e.ctrlKey || e.metaKey) && (key === "z" || key === "y")) keys.current.step(key === "y" || e.shiftKey ? redo : undo);
      else return;
      e.preventDefault();
      e.stopImmediatePropagation();
    };
    window.addEventListener("keydown", down, { capture: true });
    return () => window.removeEventListener("keydown", down, { capture: true });
  }, []);

  const wrong = useMemo(() => (set ? warnings(set, which) : []), [set, which]);
  // The colours that the club already has, those of this kit first.
  const clubColours = useMemo(() => {
    if (!saved) return [];
    const all = [saved[which], ...WHICH.map((w) => saved[w])].flatMap((k) => [k.primary, k.secondary, k.shorts, k.socks]);
    return [...new Set([...all, "#ffffff", "#111111"].map((c) => c.toLowerCase()))].slice(0, 6);
  }, [saved, which]);

  function show(next: Which) {
    setWhich(next);
    if (view.shot === "all") look("front");
  }
  function open(next: Part, shot: Shot) {
    const shut = part === next;
    setPart(shut ? null : next);
    if (!shut) look(shot);
  }

  const colour = (spec: Swatches) =>
    kit && <Colour key={spec.name} kit={kit} part={spec} onPick={(value) => edit(spec.name, (k) => detail(k, spec.name, value))} />;
  const main = (label: string, key: "primary" | "secondary" | "shorts" | "socks") =>
    kit && <MainColour label={label} value={kit[key].toLowerCase()} club={clubColours} onPick={(value) => edit(key, (k) => ({ ...k, [key]: value }))} />;
  const d = kit?.details ?? {};
  const number = String(room ? wearers(room)[which].player.number : 10);

  const controls: Record<Part, () => ReactNode> = {
    colours: () => (
      <>
        {main("Shirt", "primary")}
        {main("Detail", "secondary")}
        {main("Shorts", "shorts")}
        {main("Socks", "socks")}
        <button type="button" className="secondary small" onClick={() => edit("swap", (k) => ({ ...k, primary: k.secondary, secondary: k.primary }))}>
          Swap shirt and detail
        </button>
      </>
    ),
    pattern: () => (
      <>
        <Styles
          label="Pattern"
          quiet
          all={PATTERNS}
          value={kit!.pattern}
          onPick={(pattern) => edit("pattern", (k) => ({ ...k, pattern }))}
          draw={(pattern) => <Kit primary={kit!.primary} secondary={kit!.secondary} pattern={pattern} details={d} size={42} />}
        />
        {kit!.pattern !== "plain" && (
          <>
            {colour({ name: "pattern_colour", label: "Pattern colour", usual: "trim" })}
            {colour({ name: "pattern_edge", label: "Line around it", usual: { name: "None" } })}
            <label className="kit-check">
              <input type="checkbox" checked={!!d.plain_back} onChange={(e) => (edit("back", (k) => detail(k, "plain_back", e.target.checked || undefined)), look("back"))} />
              Plain back, so that the number is easy to read
            </label>
          </>
        )}
      </>
    ),
    collar: () => (
      <>
        <Styles
          label="Collar"
          all={COLLARS}
          value={d.collar ?? "crew"}
          onPick={(v) => edit("collar", (k) => detail(k, "collar", v))}
          draw={(collar) => <Kit primary={kit!.primary} secondary={kit!.secondary} pattern={kit!.pattern} details={{ ...d, collar }} size={42} />}
        />
        {colour({ name: "collar_colour", label: "Collar colour", usual: "trim" })}
        {colour({ name: "sleeves", label: "Sleeves", usual: { name: "As the body" } })}
        {colour({ name: "cuffs", label: "Cuffs", usual: "trim", none: true })}
        {colour({ name: "sides", label: "Side panels", usual: { name: "None" } })}
        {colour({ name: "piping", label: "Seams", usual: { name: "Thin" }, none: true })}
      </>
    ),
    legs: () => (
      <>
        <Styles label="Shorts" all={SHORTS} value={d.shorts_style ?? "piping"} onPick={(v) => edit("shorts style", (k) => styled(k, "shorts", v))} />
        {d.shorts_style !== "plain" && colour({ name: "shorts_trim", label: "Second colour", usual: "trim" })}
        <Styles label="Socks" all={SOCKS} value={d.socks_style ?? "bands"} onPick={(v) => edit("socks style", (k) => styled(k, "socks", v))} />
        {d.socks_style !== "plain" && colour({ name: "socks_trim", label: "Second colour", usual: "trim" })}
      </>
    ),
    number: () => (
      <>
        <Styles
          label="Style"
          all={NUMBERS}
          value={d.number_style ?? "block"}
          onPick={(v) => edit("number style", (k) => detail(k, "number_style", v))}
          draw={(style) => <Digits kit={kit!} style={style} text={number} />}
        />
        {colour({ name: "number_colour", label: "Colour", usual: { name: "Automatic" } })}
        {colour({ name: "number_edge", label: "Edge", usual: { name: "Automatic" }, none: true })}
      </>
    ),
    sponsor: () => (
      <>
        <Styles label="Crest" all={CREST_PLACES} value={d.crest_place ?? "left"} onPick={(v) => edit("crest", (k) => detail(k, "crest_place", v))} />
        <Styles label="Sponsor" all={SPONSOR_PLACES} value={d.sponsor_place ?? "middle"} onPick={(v) => edit("sponsor place", (k) => detail(k, "sponsor_place", v))} />
        <Styles label="Size" all={SPONSOR_SIZES} value={d.sponsor_size ?? "regular"} onPick={(v) => edit("sponsor size", (k) => detail(k, "sponsor_size", v))} />
        {colour({ name: "sponsor_colour", label: "One colour", usual: { name: "Automatic" } })}
        {!room?.brand.shirt && <p className="kit-note">The club has no shirt sponsor {club === undefined ? "yet" : "in the database"}. The words on the chest only show where one goes.</p>}
      </>
    ),
  };

  const flat = press.view === "text";
  return createPortal(
    <section className="estate estate-wide car-page kit-page" aria-label="Kit editor" ref={page} tabIndex={-1}>
      <div className="estate-bar">
        <div className="estate-title">
          <span className="fac-eyebrow">Kit editor</span>
          <h2>{room?.club ?? "Kits"}</h2>
        </div>
        {leaving ? (
          <div className="kit-leaving" role="alertdialog" aria-label="Changes are not saved">
            <strong>Your changes are not saved.</strong>
            <button type="button" className="small" disabled={busy} onClick={() => void save().then((ok) => (ok ? onClose() : setLeaving(false)))}>
              Save and close
            </button>
            <button type="button" className="secondary small" onClick={onClose}>
              Close without saving
            </button>
            <button type="button" className="secondary small" onClick={() => setLeaving(false)}>
              Keep editing
            </button>
          </div>
        ) : (
          <>
            {error && set && <span className="negative small">{error}</span>}
            {note && !dirty && (
              <span className="kit-saved small" role="status">
                {note}
              </span>
            )}
            <button type="button" className="secondary small" disabled={!history?.past.length} onClick={() => step(undo)} title="Undo (Ctrl+Z)">
              Undo
            </button>
            <button type="button" className="secondary small" disabled={!history?.next.length} onClick={() => step(redo)} title="Redo (Ctrl+Y)">
              Redo
            </button>
            <div className="estate-switch" role="group" aria-label="How to show the kits">
              <button type="button" aria-pressed={!flat} onClick={() => press.show("room")}>
                3D
              </button>
              <button type="button" aria-pressed={flat} onClick={() => press.show("text")} title="A flat drawing. Easier on a slower PC.">
                Flat
              </button>
            </div>
            <button type="button" className="small" disabled={!dirty || busy} onClick={() => void save()}>
              {busy ? "Saving…" : "Save kits"}
            </button>
            <button type="button" className="estate-expand" onClick={close}>
              Close
            </button>
          </>
        )}
      </div>
      <div className="estate-body">
        <div className="estate-stage">
          {room && set && kit && (
            <>
              {press.view === "room" && (
                <KitStage
                  {...{ room, which, view, light }}
                  kits={set}
                  quality={press.quality}
                  onPick={(next) => {
                    setWhich(next);
                    look("front");
                  }}
                  onSlow={press.slow}
                  onLost={press.lost}
                  onDark={() => {
                    setLight("studio");
                    setError("The pitch could not be loaded.");
                  }}
                />
              )}
              {flat && (
                <div className="kit-flat">
                  <FullKit kit={kit} size={300} />
                  {press.trouble === "lost" && <p>The kit can't be shown in 3D right now. Everything can still be changed here.</p>}
                </div>
              )}
              {press.view === "room" && (
                <>
                  <div className="kit-lights" role="group" aria-label="Light">
                    {LIGHTS.map(([id, name]) => (
                      <button type="button" key={id} aria-pressed={light === id} onClick={() => (setError(null), setLight(id))}>
                        {name}
                      </button>
                    ))}
                  </div>
                  <div className="estate-tools kit-shots" role="group" aria-label="Where to look from">
                    {SHOTS.map(([id, name]) => (
                      <button type="button" key={id} aria-pressed={view.shot === id} onClick={() => look(id)}>
                        {name}
                      </button>
                    ))}
                  </div>
                </>
              )}
            </>
          )}
        </div>
        <aside className="estate-rail kit-rail" aria-label="The design">
          {!set && (error ? <p className="negative">{error}</p> : <p className="muted">Loading…</p>)}
          {set && kit && (
            <>
              <div className="kit-tabs" role="tablist" aria-label="Which kit">
                {WHICH.map((w) => (
                  <button type="button" role="tab" key={w} aria-selected={which === w} onClick={() => show(w)}>
                    <FullKit kit={set[w]} size={46} />
                    <span>{NAMES[w]}</span>
                    {warnings(set, w).length > 0 && <i className="kit-flag" title="Something to look at" />}
                  </button>
                ))}
              </div>
              {!kit.designed && <p className="kit-note">The club never designed this kit, so the game made one up. Change anything to make it your own.</p>}
              {press.trouble === "slow" && <p className="kit-note">The 3D view runs slowly on this PC. The flat drawing is easier on it.</p>}
              {wrong.map((w) => (
                <div className="kit-warning" role="status" key={w.kind + w.text}>
                  <span>{w.text}</span>
                  {w.fix && (
                    <button type="button" className="secondary small" onClick={() => edit("fix", () => w.fix!.kit)}>
                      {w.fix.label}
                    </button>
                  )}
                </div>
              ))}
              <div className="kit-parts">
                {PARTS.map(([id, name, shot]) => (
                  <section key={id} className={part === id ? "open" : undefined}>
                    <button type="button" className="kit-part" aria-expanded={part === id} onClick={() => open(id, shot)}>
                      {name}
                    </button>
                    {part === id && <div className="kit-controls">{controls[id]()}</div>}
                  </section>
                ))}
              </div>
              <div className="kit-more">
                <button type="button" className="secondary small" onClick={() => edit(`idea ${Date.now()}`, (k) => shuffled(k, Math.random))} title="Another design in the same colours">
                  Surprise me
                </button>
                <select
                  aria-label="Copy the design of another kit"
                  value=""
                  onChange={(e) => {
                    const from = set[e.target.value as Which];
                    if (from) edit("copy", (k) => copyDesign(from, k));
                  }}
                >
                  <option value="">Copy design from…</option>
                  {WHICH.filter((w) => w !== which).map((w) => (
                    <option key={w} value={w}>
                      {NAMES[w]}
                    </option>
                  ))}
                </select>
                <button
                  type="button"
                  className="secondary small"
                  disabled={!saved || JSON.stringify(saved[which]) === JSON.stringify(kit)}
                  onClick={() => setHistory((h) => h && saved && change(h, { ...h.now, [which]: saved[which] }, `${which} reset`, Date.now()))}
                  title="Back to the kit as it was saved"
                >
                  Reset
                </button>
              </div>
            </>
          )}
        </aside>
      </div>
    </section>,
    document.body,
  );
}
