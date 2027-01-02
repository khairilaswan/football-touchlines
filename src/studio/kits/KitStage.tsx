import { useEffect, useRef, useState } from "react";
import { loadBrands } from "../../screens/career/live/three/brandArt";
import type { Mark, TeamBrand } from "../../screens/career/live/three/brand";
import type { Quality } from "../../screens/career/live/three/quality";
import { crestSvg } from "../art";
import { wearers, type KitRoom, type KitSet, type Shot, type Which } from "./plan";
import type { Light } from "./sets";
import type { KitStage as Stage } from "./stage";

interface Props {
  room: KitRoom;
  kits: KitSet;
  which: Which;
  view: { shot: Shot };
  light: Light;
  quality: Quality;
  onPick: (which: Which) => void;
  onSlow: () => void;
  onLost: () => void;
  /** The pitch can't be shown. */
  onDark: () => void;
}

/** What is printed on the chest of a club that has no sponsor yet, so that its place can be seen. */
const STAND_IN: Mark = { name: "Your sponsor", colours: ["#ffffff"] };

/** What is printed on the shirts: the pictures of the image studio, or names and the drawn crest. */
export async function printed(room: KitRoom, signal: AbortSignal): Promise<TeamBrand> {
  const sheet = { club_id: room.club_id },
    own = (await loadBrands({ home: sheet, away: sheet, visuals: { brands: [room.brand, room.brand] } }, signal).catch(() => undefined))?.[0];
  return { ...own, shirt: own?.shirt ?? STAND_IN };
}
/** The drawn crest has the colours of the home kit, and changes with them. */
export async function drawn(room: KitRoom, { home }: KitSet) {
  const image = new Image();
  image.src = crestSvg({ crest: room.crest, code: room.brand.code, home });
  await image.decode();
  return image;
}

/** A player of the club in the kit that is being designed. Drag him round, scroll to look closer. */
export default function KitStage({ room, kits, which, view, light, quality, onPick, onSlow, onLost, onDark }: Props) {
  const host = useRef<HTMLDivElement>(null),
    [stage, setStage] = useState<Stage>(),
    [lit, setLit] = useState<Light>("studio");
  const brand = useRef<TeamBrand>({}),
    latest = useRef({ room, kits, which, view, onPick, onSlow, onLost, onDark });
  latest.current = { room, kits, which, view, onPick, onSlow, onLost, onDark };

  useEffect(() => {
    const away = new AbortController(),
      { signal } = away;
    const fail = (why?: unknown) => {
      if (signal.aborted) return;
      if (why) console.warn("The kits can't be drawn in 3D", why);
      latest.current.onLost();
    };
    async function open() {
      const [{ mountKits }, { loadAthlete, freeAthlete }] = await Promise.all([import("./stage"), import("../../screens/career/live/three/athleteModel")]);
      const { room, kits } = latest.current,
        [athlete, print] = await Promise.all([loadAthlete(signal), printed(room, signal)]);
      signal.addEventListener("abort", () => freeAthlete(athlete), { once: true });
      if (signal.aborted || !host.current) return freeAthlete(athlete);
      brand.current = { ...print, crest: print.crest ?? (await drawn(room, kits).catch(() => undefined)) };
      if (signal.aborted) return;
      // A canvas whose picture was given back can not be drawn on again, so each stage gets its own.
      const canvas = document.createElement("canvas");
      canvas.tabIndex = 0;
      canvas.setAttribute("aria-label", "A player in the kit. Drag or use the arrow keys to turn him, scroll to look closer.");
      host.current.replaceChildren(canvas);
      const mounted = mountKits(
        canvas,
        { quality, wearers: wearers(room), kits: latest.current.kits, brand: brand.current, crest: room.crest },
        athlete,
        { pick: (kit) => latest.current.onPick(kit), slow: () => latest.current.onSlow(), lost: fail },
        signal,
      );
      mounted.show(latest.current.which);
      mounted.look(latest.current.view.shot);
      canvas.addEventListener("keydown", (e) => {
        const by = { ArrowLeft: -0.3, ArrowRight: 0.3 }[e.key];
        if (!by) return;
        e.preventDefault();
        mounted.turn(by);
      });
      setStage(mounted);
    }
    open().catch(fail);
    return () => {
      away.abort();
      setStage(undefined);
      setLit("studio");
    };
  }, [room, quality]);

  useEffect(() => stage?.dress(kits), [stage, kits]);
  useEffect(() => stage?.show(which), [stage, which]);
  useEffect(() => stage?.look(view.shot), [stage, view]);
  // The pitch takes a moment the first time.
  useEffect(() => {
    if (!stage) return;
    let gone = false;
    stage
      .light(light)
      .then(() => gone || setLit(light))
      .catch((why) => {
        if (gone) return;
        console.warn("The kit editor has no match light", why);
        latest.current.onDark();
      });
    return () => {
      gone = true;
    };
  }, [stage, light]);
  const { primary, secondary } = kits.home,
    crest = useRef(primary + secondary);
  useEffect(() => {
    if (!stage || crest.current === primary + secondary || (brand.current.crest && !(brand.current.crest as HTMLImageElement).src?.startsWith("data:image/svg"))) return;
    // Not for every step of a colour that is being dragged.
    const timer = setTimeout(async () => {
      const next = await drawn(room, latest.current.kits).catch(() => undefined);
      if (!next) return;
      crest.current = primary + secondary;
      brand.current = { ...brand.current, crest: next };
      stage.dress(latest.current.kits, brand.current);
    }, 250);
    return () => clearTimeout(timer);
  }, [stage, room, primary, secondary]);

  return (
    <>
      <div className="estate-orbit" ref={host} />
      {(!stage || lit !== light) && (
        <div className="kit-wait" role="status" aria-live="polite">
          <span className="estate-spinner" aria-hidden="true" />
          {stage ? "Walking out to the pitch…" : "The kit is being put on…"}
        </div>
      )}
    </>
  );
}
