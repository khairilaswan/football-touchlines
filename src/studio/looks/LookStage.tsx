import { useEffect, useRef, useState } from "react";
import "../../facilities/estate/estate.css";
import "../kits/kits.css";
import "./looks.css";
import type { Quality } from "../../screens/career/live/three/quality";
import type { Club } from "../../talk/press3d/board";
import type { Person } from "../../talk/press3d/person";
import type { MatchLook } from "../../types";
import { drawn, printed } from "../kits/KitStage";
import type { KitRoom, Wearer } from "../kits/plan";
import type { Mood, Sex, Shot } from "./plan";
import type { LookStage as Stage, Model } from "./stage";

/** Who it is: a player in the kit of the club, or anybody else with their number in the game. */
export type Sitter = { kind: "player"; room: KitRoom; wearer: Wearer; keeper: boolean } | { kind: "person"; seed: number; sex: Sex; /** Works for this club, and wears its track top without clothes of his or her own. */ club?: Club };

interface Props {
  sitter: Sitter;
  look: MatchLook;
  view: { shot: Shot };
  mood?: Mood;
  quality: Quality;
  onSlow?: () => void;
  onLost: () => void;
}

/** What somebody wears who picked nothing: the track top of the club, or a suit. */
async function usual({ club, seed }: Extract<Sitter, { kind: "person" }>, signal: AbortSignal) {
  const [{ badges, ground, tracksuit }, { JACKETS, SHOES, TROUSERS, clothesOf }] = await Promise.all([import("../../talk/press3d/board"), import("../../talk/press3d/plan")]);
  const chest = club && badges(club, ground(club));
  signal.addEventListener("abort", () => chest?.dispose(), { once: true });
  const plain = club && chest ? tracksuit(club, chest) : { top: JACKETS[seed % JACKETS.length], trousers: TROUSERS[2], shoes: SHOES[1], socks: "#1d2024" };
  return ({ outfit }: MatchLook): Pick<Person, "top" | "trousers" | "shoes" | "socks"> => (outfit ? clothesOf(outfit) : plain);
}

/** Somebody in 3D, as the look says. Drag to turn them, scroll to look closer. */
export default function LookStage({ sitter, look, view, mood = "calm", quality, onSlow, onLost }: Props) {
  const host = useRef<HTMLDivElement>(null),
    [stage, setStage] = useState<Stage>(),
    latest = useRef({ look, view, onSlow, onLost }),
    clothes = useRef<Awaited<ReturnType<typeof usual>>>();
  latest.current = { look, view, onSlow, onLost };
  const own = sitter.kind === "person" ? sitter : undefined;

  useEffect(() => {
    const away = new AbortController(),
      { signal } = away;
    const fail = (why?: unknown) => {
      if (signal.aborted) return;
      if (why) console.warn("The look can't be drawn in 3D", why);
      latest.current.onLost();
    };
    async function model(): Promise<Model> {
      const { loadAthlete, freeAthlete } = await import("../../screens/career/live/three/athleteModel");
      if (sitter.kind === "player") {
        const { room, wearer, keeper } = sitter,
          kit = room.kits[keeper ? "keeper" : "home"],
          [art, print] = await Promise.all([loadAthlete(signal), printed(room, signal)]);
        signal.addEventListener("abort", () => freeAthlete(art), { once: true });
        return { kind: "player", art, wearer, kit, keeper, crest: room.crest, brand: { ...print, crest: print.crest ?? (await drawn(room, room.kits).catch(() => undefined)) } };
      }
      const [{ loadWardrobe }, wear] = await Promise.all([import("../../talk/press3d/wardrobe"), usual(sitter, signal)]),
        art = await loadWardrobe(signal);
      clothes.current = wear;
      signal.addEventListener("abort", () => (Object.values(art.people).forEach(freeAthlete), art.dispose()), { once: true });
      return { kind: "person", art, person: { seed: sitter.seed, sex: sitter.sex, ...wear(latest.current.look) } };
    }
    async function open() {
      const [{ mountLook }, who] = await Promise.all([import("./stage"), model()]);
      if (signal.aborted || !host.current) return;
      // A canvas whose picture was given back can not be drawn on again, so each stage gets its own.
      const canvas = document.createElement("canvas");
      canvas.tabIndex = 0;
      canvas.setAttribute("aria-label", "The person in 3D. Drag or use the arrow keys to turn, scroll to look closer.");
      host.current.replaceChildren(canvas);
      const mounted = mountLook(canvas, { quality, look: latest.current.look, model: who }, { slow: () => latest.current.onSlow?.(), lost: () => fail() }, signal);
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
    };
    // A person is known by the number and the club. Another object with the same ones is the same person.
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [quality, sitter.kind === "player" ? sitter : `${own?.seed} ${own?.sex} ${own?.club?.name} ${own?.club?.primary}`]);

  useEffect(() => stage?.wear(look, own && clothes.current && { seed: own.seed, sex: own.sex, ...clothes.current(look) }), [stage, look]); // eslint-disable-line react-hooks/exhaustive-deps
  useEffect(() => stage?.look(view.shot), [stage, view]);
  useEffect(() => stage?.feel(mood), [stage, mood]);

  return (
    <>
      <div className="estate-orbit" ref={host} />
      {!stage && (
        <div className="kit-wait" role="status" aria-live="polite">
          <span className="estate-spinner" aria-hidden="true" />
          Getting ready for the camera…
        </div>
      )}
    </>
  );
}
