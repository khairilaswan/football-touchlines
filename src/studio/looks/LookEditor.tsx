import { useCallback, useEffect, useMemo, useRef, useState, type ReactNode } from "react";
import { createPortal } from "react-dom";
import "../../cars/cars.css";
import Face from "../../components/Face";
import {
  ACCESSORIES,
  BEARDS,
  BROWS,
  BUILDS,
  CHINS,
  COMPLEXIONS,
  DYES,
  EYE_COLOURS,
  EYE_SHAPES,
  FACE_SHAPES,
  FRAME_SHAPES,
  HAIR_GROUPS,
  HAIR_LENGTHS,
  HAIR_TEXTURES,
  HAIRLINES,
  hairColour,
  JAWS,
  LIPS,
  NOSES,
  OUTFITS,
  PARTINGS,
  SIDEBURNS,
  SKIN_TEXTURES,
  SKIN_TONES,
  TOP_PATTERNS,
  TOPS,
  TROUSERS,
  UNDERTONES,
} from "../../components/looks";
import { usualLength } from "../../screens/career/live/three/hairStyles";
import { faceSeed } from "../../screens/career/live/three/identity";
import { portrait, sliders, type Line } from "../../screens/career/live/three/portrait";
import { usePressView } from "../../talk/press3d/usePressView";
import type { LookOutfit, MatchLook } from "../../types";
import { MainColour, Styles } from "../kits/KitEditor";
import { begin, change, redo, undo, type History } from "../kits/plan";
import LookStage, { type Sitter } from "./LookStage";
import { beardOf, changed, coloured, cut, dressedUp, IDEAS, marked, NATURALS, PARTS, partsFor, put, shaped, shaven, shuffled, type Mood, type Part, type Shot } from "./plan";
import { HAIR, Picture } from "./pictures";

const SHOTS: [Shot, string][] = [
  ["face", "Face"],
  ["side", "Side"],
  ["back", "Back"],
  ["bust", "Head and shoulders"],
  ["whole", "Whole person"],
];
const MOODS: [Mood, string][] = [
  ["calm", "Calm"],
  ["smile", "Smile"],
  ["stern", "Stern"],
];
const TATTOOS: [string, string][] = [["left_arm", "Left arm"], ["right_arm", "Right arm"], ["neck", "Neck"], ["hand", "Hand"], ["leg", "Leg"]];
const SCARS: [string, string][] = [["face", "Face"], ["left_arm", "Left arm"], ["right_arm", "Right arm"], ["leg", "Leg"]];
/** With long sleeves nobody sees an arm. */
const COVERED = /arm|leg/;
const SIZES = ["None", "Small", "Medium", "Large"];

const CLOTH = ["#17191c", "#262e3b", "#3f4349", "#8a8f94", "#a8997c", "#6a2b34", "#3c4a3c", "#eef0f2"],
  SHIRTS = ["#f2f2ee", "#dfe8f2", "#a9c1dc", "#17191c"],
  TIES = ["#7a2230", "#1f2f52", "#17191c", "#2f5b46", "#b08a3a"],
  LEGS = ["#17191c", "#262e3b", "#2f3c50", "#3d4d63", "#6f6552", "#a8997c"],
  SHOES = ["#131313", "#3a2619", "#5a3a24", "#e9e9e4"],
  RIMS = ["#1b1c1f", "#3a2a1e", "#8a5a2c", "#2b3f5c", "#8a8f94", "#b89a55", "#8c2f3a"],
  BANDS = ["#f0f0ec", "#17191c", "#b0222b", "#1f4f9a", "#2f8a4b"];

function Slider({ label, ends, value, min = 1, max = 100, unit = "", onPick }: { label: string; ends?: [string, string]; value: number; min?: number; max?: number; unit?: string; onPick: (value: number) => void }) {
  return (
    <label className="look-slider">
      <span className="kit-label">{label}</span>
      {unit && (
        <output>
          {value} {unit}
        </output>
      )}
      <input type="range" aria-label={label} min={min} max={max} value={value} onChange={(e) => onPick(Number(e.target.value))} />
      {ends && (
        <small>
          <span>{ends[0]}</span>
          <span>{ends[1]}</span>
        </small>
      )}
    </label>
  );
}

/** Colours with a name each, and any other. */
function Swatches({ label, all, value, onPick, free }: { label: string; all: Record<string, string>; value?: string | null; onPick: (name: string) => void; /** The colour of the field for any other, as a hex number. */ free?: string }) {
  const other = value?.startsWith("#") ? value : undefined;
  return (
    <div className="kit-field" role="group" aria-label={label}>
      <span className="kit-label">{label}</span>
      <div className="kit-swatches">
        {Object.entries(all).map(([name, hex]) => (
          <button type="button" className="kit-swatch" key={name} aria-pressed={name === value} title={name} aria-label={`${label}: ${name}`} onClick={() => onPick(name)}>
            <i style={{ background: hex }} />
          </button>
        ))}
        {free && (
          <label className="kit-swatch kit-any" data-on={!!other} title="Any other colour">
            <i style={{ background: other }} />
            <input type="color" aria-label={`${label}: any other colour`} value={other ?? free} onChange={(e) => onPick(e.target.value)} />
          </label>
        )}
      </div>
    </div>
  );
}

interface Props {
  name: string;
  role: string;
  /** How he or she looks now. */
  start: MatchLook;
  sitter: Sitter;
  /** What `null` clothes are called: the occasion decides then. */
  usual?: string;
  saveLabel?: string;
  /** Says what was saved. */
  onSave: (look: MatchLook) => Promise<string>;
  onClose: () => void;
}

/** Change how somebody looks, on a 3D model of them: the manager, a player, or anybody else of the game. */
export default function LookEditor({ name, role, start, sitter, usual = "Club track top", saveLabel = "Save look", onSave, onClose }: Props) {
  const player = sitter.kind === "player",
    sex = sitter.kind === "person" ? sitter.sex : "man",
    id = sitter.kind === "person" ? sitter.seed : sitter.wearer.player.id;
  const [history, setHistory] = useState<History<MatchLook>>(() => begin(start)),
    [saved, setSaved] = useState(start),
    [part, setPart] = useState<Part>(player ? "hair" : "ideas"),
    // A new object each time, so that the same button again turns the person back.
    [view, setView] = useState<{ shot: Shot }>({ shot: player ? "face" : "bust" }),
    [mood, setMood] = useState<Mood>("calm"),
    [error, setError] = useState<string | null>(null),
    [note, setNote] = useState<string | null>(null),
    [busy, setBusy] = useState(false),
    [leaving, setLeaving] = useState(false);
  const look = history.now,
    dirty = changed(look, saved);
  const page = useRef<HTMLElement>(null),
    press = usePressView(true, "fsw.looks.view");

  const edit = useCallback((mark: string, act: (look: MatchLook) => MatchLook) => {
    setNote(null);
    setHistory((h) => change(h, act(h.now), mark, Date.now()));
  }, []);
  const set = (patch: Partial<MatchLook>, mark = Object.keys(patch).join()) => edit(mark, (l) => put(l, patch));
  const step = useCallback((way: typeof undo) => {
    setNote(null);
    setHistory((h) => way(h));
  }, []);
  async function save() {
    setBusy(true);
    setError(null);
    try {
      setNote(await onSave(look));
      setSaved(look);
      return true;
    } catch (e) {
      setError(String(e));
      return false;
    } finally {
      setBusy(false);
    }
  }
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

  const open = (next: Part) => {
    setPart(next);
    setView({ shot: PARTS.find(([p]) => p === next)![2] });
  };
  /** Where the proportions of this face stand, chosen or not. */
  const lines = useMemo(() => sliders(portrait(faceSeed(id, look), look).lines), [id, look]);
  const line = (field: Line, label: string, ends: [string, string]) => <Slider key={field} label={label} ends={ends} value={look[field] || lines[field]} onPick={(v) => set({ [field]: v })} />;
  const scale = (field: "cheekbones" | "cheek_fullness" | "lip_fullness" | "ear_size" | "brow_thickness" | "hair_density" | "beard_density" | "muscularity" | "shoulder_width" | "arm_length" | "leg_length" | "torso_length", label: string, ends: [string, string]) => (
    <Slider key={field} label={label} ends={ends} value={look[field] || 50} onPick={(v) => set({ [field]: v })} />
  );
  /** Something that is not there at 0. */
  const amount = (field: "freckles" | "moles" | "blemishes" | "age_spots" | "wrinkles" | "greying" | "beard_greying", label: string, ends: [string, string] = ["None", "Many"]) => (
    <Slider key={field} label={label} ends={ends} min={0} value={look[field] ?? 0} onPick={(v) => set({ [field]: v })} />
  );
  const choice = (field: "undertone" | "complexion" | "skin_texture" | "brow_shape" | "hairline" | "sideburns", label: string, all: [string, string][], usual: string) => (
    <Styles key={field} label={label} all={all} value={look[field] || usual} onPick={(v) => set({ [field]: v })} />
  );
  const shape = (field: "face_shape" | "jaw" | "chin" | "nose" | "eye_shape" | "lip_shape", label: string, all: [string, string][], usual: string) => (
    <Styles key={field} label={label} all={all} value={look[field] || usual} onPick={(v) => edit(field, (l) => shaped(l, field, v))} />
  );
  const colours = (label: string, value: string, all: readonly string[], onPick: (hex: string) => void) => <MainColour key={label} label={label} value={value.toLowerCase()} club={all} onPick={onPick} />;

  const length = look.hair_length ? HAIR_LENGTHS.indexOf(look.hair_length) : usualLength(look),
    natural = usualLength(look);
  const outfit = look.outfit ?? null,
    wear = (patch: Partial<LookOutfit>) => outfit && edit(`outfit ${Object.keys(patch).join()}`, (l) => put(l, { outfit: { ...outfit, ...patch } }));
  const now = HAIR.find((s) => s.toLowerCase() === look.hair_style.toLowerCase());
  const beard = beardOf(look);

  const controls: Record<Part, () => ReactNode> = {
    ideas: () => (
      <>
        <p className="kit-note">Hair, clothes and glasses that go together. The face stays yours.</p>
        <div className="look-tiles look-big">
          {IDEAS[sex].map(([title, idea], i) => (
            <button type="button" key={title} onClick={() => edit(`idea ${title}`, (l) => dressedUp(l, idea))}>
              <Picture sheet={`ideas-${sex}`} at={i} />
              <span>{title}</span>
            </button>
          ))}
        </div>
      </>
    ),
    skin: () => (
      <>
        <div className="kit-field" role="group" aria-label="Skin tone">
          <span className="kit-label">Skin tone</span>
          <div className="look-tones">
            {SKIN_TONES.map((hex, i) => (
              <button type="button" key={hex} aria-pressed={look.skin_tone === i + 1} aria-label={`Skin tone ${i + 1}`} style={{ background: hex }} onClick={() => set({ skin_tone: i + 1 })} />
            ))}
          </div>
        </div>
        <Styles label="Shade" all={[["1", "Lighter"], ["2", "Middle"], ["3", "Darker"]]} value={String(look.skin_shade || 2)} onPick={(v) => set({ skin_shade: Number(v) })} />
        {choice("undertone", "Undertone", UNDERTONES, "neutral")}
        {choice("complexion", "Complexion", COMPLEXIONS, "even")}
        {choice("skin_texture", "Texture", SKIN_TEXTURES, "normal")}
        {amount("wrinkles", "Lines of age", ["Young", "Old"])}
        {amount("freckles", "Freckles")}
        {amount("moles", "Moles")}
        {amount("blemishes", "Blemishes")}
        {amount("age_spots", "Age spots")}
      </>
    ),
    face: () => (
      <>
        <button type="button" className="secondary small" onClick={() => edit(`face ${Date.now()}`, (l) => shuffled(l, "face", sex, Math.random))}>
          Another face
        </button>
        {shape("face_shape", "Face", FACE_SHAPES, "oval")}
        {line("face_width", "Width of the face", ["Narrow", "Wide"])}
        {scale("cheekbones", "Cheekbones", ["Flat", "High"])}
        {scale("cheek_fullness", "Cheeks", ["Hollow", "Full"])}
        {shape("jaw", "Jaw", JAWS, "rounded")}
        {line("jaw_width", "Width of the jaw", ["Narrow", "Wide"])}
        {shape("chin", "Chin", CHINS, "rounded")}
        {line("chin_length", "Length of the chin", ["Short", "Long"])}
        {line("chin_depth", "Chin", ["Back", "Forward"])}
        {shape("nose", "Nose", NOSES, "straight")}
        {line("nose_width", "Width of the nose", ["Narrow", "Wide"])}
        {line("nose_length", "Length of the nose", ["Short", "Long"])}
        {line("nose_bridge", "Bridge of the nose", ["Flat", "High"])}
        {shape("lip_shape", "Lips", LIPS, "bow")}
        {scale("lip_fullness", "Fullness of the lips", ["Thin", "Full"])}
        {line("mouth_width", "Width of the mouth", ["Narrow", "Wide"])}
        {line("mouth_corners", "Corners of the mouth", ["Down", "Up"])}
        {scale("ear_size", "Ears", ["Small", "Big"])}
      </>
    ),
    eyes: () => (
      <>
        <Swatches label="Colour" all={Object.fromEntries(EYE_COLOURS.map(([, label, hex]) => [label, hex]))} value={EYE_COLOURS.find(([key]) => key === (look.eye_colour || "brown"))?.[1]} onPick={(label) => set({ eye_colour: EYE_COLOURS.find(([, l]) => l === label)![0] })} />
        {shape("eye_shape", "Shape", EYE_SHAPES, "almond")}
        {line("eye_spacing", "Distance", ["Close", "Far apart"])}
        {line("eye_height", "Height", ["Low", "High"])}
        {line("eye_depth", "Depth", ["Deep", "Forward"])}
        {line("eye_tilt", "Outer corners", ["Down", "Up"])}
        {choice("brow_shape", "Eyebrows", BROWS, "rounded")}
        {scale("brow_thickness", "Thickness", ["Thin", "Bushy"])}
        <Swatches label="Colour of the eyebrows" all={NATURALS} value={look.brow_colour || look.hair_colour} onPick={(v) => set({ brow_colour: v })} />
      </>
    ),
    hair: () => (
      <>
        <Swatches label="Colour" all={NATURALS} value={look.dyed_hair_colour ? undefined : look.hair_colour} onPick={(v) => edit("hair colour", (l) => coloured(l, v))} />
        <Swatches label="Dyed" all={DYES} value={look.dyed_hair_colour} free={hairColour(look.hair_colour) ?? "#5a3b24"} onPick={(v) => edit("dye", (l) => coloured(l, v))} />
        {amount("greying", "Grey hair", ["None", "All grey"])}
        {HAIR_GROUPS.map(([group, styles]) => (
          <div className="kit-field" role="group" aria-label={group} key={group}>
            <span className="kit-label">{group}</span>
            <div className="look-tiles">
              {styles.map((style) => (
                <button type="button" key={style} aria-pressed={style === now} onClick={() => edit("hair style", (l) => cut(l, style))}>
                  <Picture sheet={`hair-${sex}`} at={HAIR.indexOf(style)} />
                  <span>{style}</span>
                </button>
              ))}
            </div>
          </div>
        ))}
        {natural > 0 && (
          <>
            <Styles
              label="Length"
              all={[["-1", "Shorter"], ["0", "As the style"], ["1", "Longer"]]}
              value={String(Math.sign(length - natural))}
              onPick={(v) => set({ hair_length: v === "0" ? undefined : HAIR_LENGTHS[Math.max(1, Math.min(5, natural + Number(v)))] })}
            />
            <Styles label="Texture" all={[["", "As the style"], ...HAIR_TEXTURES]} value={look.hair_texture ?? ""} onPick={(v) => set({ hair_texture: v || undefined })} />
            {scale("hair_density", "Thickness", ["Thin", "Thick"])}
            <Styles label="Parting" all={PARTINGS} value={look.parting || "none"} onPick={(v) => set({ parting: v })} />
            {choice("hairline", "Hairline", HAIRLINES, "straight")}
            <Slider label="Hair loss" ends={["None", "A lot"]} min={0} max={85} value={Math.min(85, look.baldness ?? 0)} onPick={(v) => set({ baldness: v })} />
            {sex === "man" && choice("sideburns", "Sideburns", SIDEBURNS, "medium")}
          </>
        )}
        <Styles label="In the hair" all={[["", "Nothing"], ...ACCESSORIES]} value={look.hair_accessory ?? ""} onPick={(v) => set({ hair_accessory: v || undefined })} />
        {look.hair_accessory && colours("Its colour", look.accessory_colour ?? "#f0f0ec", BANDS, (hex) => set({ accessory_colour: hex }))}
      </>
    ),
    beard: () => (
      <>
        <div className="look-tiles" role="group" aria-label="Facial hair">
          {BEARDS.map(([title, fields], i) => (
            <button type="button" key={title} aria-pressed={title === beard} onClick={() => edit("beard", (l) => shaven(l, fields))}>
              <Picture sheet="beards" at={i} />
              <span>{title}</span>
            </button>
          ))}
        </div>
        {beard !== "Clean-shaven" && (
          <>
            {scale("beard_density", "Thickness", ["Thin", "Thick"])}
            <Swatches label="Colour" all={NATURALS} value={look.beard_colour || look.hair_colour} onPick={(v) => set({ beard_colour: v })} />
            {amount("beard_greying", "Grey", ["None", "All grey"])}
          </>
        )}
      </>
    ),
    marks: () => {
      const row = (field: "tattoos" | "scars", label: string, places: [string, string][]) => (
        <div className="kit-field" role="group" aria-label={label}>
          <span className="kit-label">{label}</span>
          <div className="look-marks">
            {places
              .filter(([place]) => player || !COVERED.test(place))
              .map(([place, title]) => {
                const size = look[field]?.find((m) => m.place === place)?.size ?? 0;
                return (
                  <button type="button" key={place} aria-pressed={size > 0} onClick={() => set({ [field]: marked(look[field], place) })}>
                    <span>{title}</span>
                    <small>{SIZES[size]}</small>
                  </button>
                );
              })}
          </div>
        </div>
      );
      return (
        <>
          <p className="kit-note">Click again for a bigger one, and once more to take it away.</p>
          {row("tattoos", "Tattoos", TATTOOS)}
          {row("scars", "Scars", SCARS)}
        </>
      );
    },
    body: () => (
      <>
        <Styles label="Build" all={BUILDS.map((b) => [b, b[0].toUpperCase() + b.slice(1)])} value={look.build} onPick={(v) => set({ build: v })} />
        <Slider label="Height" unit="cm" min={150} max={210} value={look.height_cm || (sex === "woman" ? 167 : 180)} onPick={(v) => set({ height_cm: v })} />
        <Slider label="Weight" unit="kg" min={45} max={130} value={look.weight_kg || Math.round(23 * ((look.height_cm || (sex === "woman" ? 167 : 180)) / 100) ** 2)} onPick={(v) => set({ weight_kg: v })} />
        {player && (
          <>
            {scale("muscularity", "Muscles", ["Few", "Many"])}
            {scale("shoulder_width", "Shoulders", ["Narrow", "Wide"])}
            {scale("torso_length", "Upper body", ["Short", "Long"])}
            {scale("arm_length", "Arms", ["Short", "Long"])}
            {scale("leg_length", "Legs", ["Short", "Long"])}
          </>
        )}
      </>
    ),
    clothes: () => (
      <>
        <div className="kit-field" role="group" aria-label="Ready-made clothes">
          <span className="kit-label">Ready-made</span>
          <div className="kit-chips">
            <button type="button" aria-pressed={!outfit} onClick={() => set({ outfit: undefined })}>
              {usual}
            </button>
            {OUTFITS.map(([title, clothes]) => (
              <button type="button" key={title} aria-pressed={JSON.stringify(outfit) === JSON.stringify(clothes)} onClick={() => edit(`outfit ${title}`, (l) => put(l, { outfit: clothes }))}>
                {title}
              </button>
            ))}
          </div>
        </div>
        {outfit && (
          <>
            <Styles label="Top" all={TOPS} value={outfit.top} onPick={(top) => wear({ top, pattern: undefined })} />
            {colours("Colour", outfit.colour, CLOTH, (colour) => wear({ colour }))}
            {outfit.top !== "jacket" && <Styles label="Pattern" all={TOP_PATTERNS.filter(([p]) => p !== "hoops" || outfit.top === "jumper")} value={outfit.pattern ?? "plain"} onPick={(pattern) => wear({ pattern, second: outfit.second ?? "#8a8f94" })} />}
            {((outfit.pattern ?? "plain") !== "plain" || outfit.top === "zip") && colours("Second colour", outfit.second ?? outfit.colour, CLOTH, (second) => wear({ second }))}
            {outfit.top === "jacket" && colours("Shirt under it", outfit.under ?? "#f2f2ee", SHIRTS, (under) => wear({ under }))}
            {(outfit.top === "jacket" || outfit.top === "shirt") && (
              <>
                <label className="kit-check">
                  <input type="checkbox" checked={!!outfit.tie} onChange={(e) => wear({ tie: e.target.checked ? TIES[0] : undefined })} />
                  A tie
                </label>
                {outfit.tie && colours("Tie", outfit.tie, TIES, (tie) => wear({ tie }))}
              </>
            )}
            <Styles label="Trousers" all={TROUSERS} value={outfit.trousers} onPick={(trousers) => wear({ trousers })} />
            {colours("Their colour", outfit.trousers_colour, LEGS, (trousers_colour) => wear({ trousers_colour }))}
            {colours("Shoes", outfit.shoes, SHOES, (shoes) => wear({ shoes }))}
          </>
        )}
      </>
    ),
    glasses: () => {
      const on = look.eyewear === "glasses" || look.eyewear === "sunglasses";
      return (
        <>
          <Styles label="Glasses" quiet all={[["none", "None"], ["glasses", "Glasses"], ["sunglasses", "Sunglasses"]]} value={on ? look.eyewear! : "none"} onPick={(v) => set({ eyewear: v })} />
          {on && (
            <>
              <div className="look-tiles" role="group" aria-label="Frames">
                {FRAME_SHAPES.map(([key, title], i) => (
                  <button type="button" key={key} aria-pressed={key === (look.frames ?? "rectangle")} onClick={() => set({ frames: key })}>
                    <Picture sheet="frames" at={i} />
                    <span>{title}</span>
                  </button>
                ))}
              </div>
              {colours("Frame", look.frame_colour ?? "#1b1c1f", RIMS, (hex) => set({ frame_colour: hex }))}
            </>
          )}
        </>
      );
    },
  };

  const flat = press.view === "text";
  return createPortal(
    <section className="estate estate-wide car-page kit-page look-page" aria-label="Appearance editor" ref={page} tabIndex={-1}>
      <div className="estate-bar">
        <div className="estate-title">
          <span className="fac-eyebrow">Appearance editor · {role}</span>
          <h2>{name}</h2>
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
            {error && <span className="negative small">{error}</span>}
            {note && !dirty && (
              <span className="kit-saved small" role="status">
                {note}
              </span>
            )}
            <button type="button" className="secondary small" disabled={!history.past.length} onClick={() => step(undo)} title="Undo (Ctrl+Z)">
              Undo
            </button>
            <button type="button" className="secondary small" disabled={!history.next.length} onClick={() => step(redo)} title="Redo (Ctrl+Y)">
              Redo
            </button>
            <div className="estate-switch" role="group" aria-label="How to show the person">
              <button type="button" aria-pressed={!flat} onClick={() => press.show("room")}>
                3D
              </button>
              <button type="button" aria-pressed={flat} onClick={() => press.show("text")} title="A flat drawing. Easier on a slower PC.">
                Flat
              </button>
            </div>
            <button type="button" className="small" disabled={!dirty || busy} onClick={() => void save()}>
              {busy ? "Saving…" : saveLabel}
            </button>
            <button type="button" className="estate-expand" onClick={close}>
              Close
            </button>
          </>
        )}
      </div>
      <div className="estate-body">
        <div className="estate-stage">
          {press.view === "room" && (
            <>
              <LookStage {...{ sitter, look, view, mood }} quality={press.quality} onSlow={press.slow} onLost={press.lost} />
              <div className="kit-lights" role="group" aria-label="Expression">
                {MOODS.map(([key, title]) => (
                  <button type="button" key={key} aria-pressed={mood === key} onClick={() => setMood(key)}>
                    {title}
                  </button>
                ))}
              </div>
              <div className="estate-tools kit-shots" role="group" aria-label="Where to look from">
                {SHOTS.map(([key, title]) => (
                  <button type="button" key={key} aria-pressed={view.shot === key} onClick={() => setView({ shot: key })}>
                    {title}
                  </button>
                ))}
              </div>
            </>
          )}
          {flat && (
            <div className="kit-flat">
              <Face look={look} size={300} shirt={sitter.kind === "person" ? sitter.club?.primary : sitter.room.kits.home.primary} collar={sitter.kind === "person" ? sitter.club?.secondary : sitter.room.kits.home.secondary} />
              <p>{press.trouble === "lost" ? "The person can't be shown in 3D right now. " : ""}The flat drawing leaves out tattoos, scars and the fine lines of a face.</p>
            </div>
          )}
        </div>
        <aside className="estate-rail kit-rail look-rail" aria-label="The look">
          <div className="look-parts" role="tablist" aria-label="What to change">
            {partsFor(sex, player).map(([key, title]) => (
              <button type="button" role="tab" key={key} aria-selected={part === key} onClick={() => open(key)}>
                {title}
              </button>
            ))}
          </div>
          <div className="look-controls" role="tabpanel" key={part}>
            {press.trouble === "slow" && <p className="kit-note">The 3D view runs slowly on this PC. The flat drawing is easier on it.</p>}
            <div className="kit-controls">{controls[part]()}</div>
          </div>
          <div className="kit-more look-more">
            {part !== "ideas" && part !== "marks" && (
              <button type="button" className="secondary small" onClick={() => edit(`chance ${Date.now()}`, (l) => shuffled(l, part, sex, Math.random))} title="This part by chance. Everything else stays.">
                Shuffle this
              </button>
            )}
            <button type="button" className="secondary small" onClick={() => edit(`chance ${Date.now()}`, (l) => partsFor(sex, player).reduce((next, [p]) => (player && p === "body" ? next : shuffled(next, p, sex, Math.random)), l))} title="Somebody new from head to toe">
              Shuffle all
            </button>
            <button type="button" className="secondary small" disabled={!dirty} onClick={() => setHistory((h) => change(h, saved, "reset", Date.now()))} title="Back to the look as it was saved">
              Reset
            </button>
          </div>
        </aside>
      </div>
    </section>,
    document.body,
  );
}
