import { useEffect, useRef, useState } from "react";
import type { SpotId } from "../home/desk";
import { tidy } from "../home/looks";
import { planOf } from "../home/plans";
import type { HomeView } from "../home/types";
import type { HomeViewer } from "../home/viewer";
import type { Quality } from "../screens/career/live/three/quality";
import { loadOffice, signsOf } from "./office";
import SpotLabels, { type LabelsHandle } from "./SpotLabels";
import "./office.css";

export const isDark = (minute: number) => minute < 7 * 60 || minute >= 18 * 60;

/** What the picture is made of, apart from the news on the desk. */
const madeOf = ({ city, seed, style, club, kit, cups, look, office }: HomeView) => JSON.stringify([city, seed, style, club, kit, cups, look, office]);
/** The last picture, so that somebody who comes back to this screen does not wait in the dark. */
let last: { of: string; url: string } | null = null;

/** The office from the player's own chair. What lies on the desk and hangs on the walls opens the screens of the game. */
export default function OfficeStage({ refresh, quality, onOpen, onLost }: { refresh: number; quality: Quality; onOpen: (id: SpotId) => void; onLost: () => void }) {
  const [home, setHome] = useState<HomeView | null>(null),
    [facts, setFacts] = useState<HomeView["facts"]>(),
    [ready, setReady] = useState(false);
  const surface = useRef<HTMLDivElement>(null),
    viewer = useRef<HomeViewer>(),
    labels = useRef<LabelsHandle>(null),
    now = useRef({ onOpen, onLost, home });
  now.current = { onOpen, onLost, home };

  useEffect(() => {
    let live = true;
    loadOffice()
      .then((next) => {
        if (!live) return;
        setFacts(next.facts);
        const old = now.current.home;
        if (!old || madeOf(old) !== madeOf(next)) return setHome(next);
        viewer.current?.facts(next.facts!);
        viewer.current?.evening(isDark(next.minute));
      })
      .catch((e) => {
        if (!live || now.current.home) return;
        console.warn("No office", e);
        now.current.onLost();
      });
    return () => {
      live = false;
    };
  }, [refresh]);

  useEffect(() => {
    if (!home) return;
    let live = true,
      frame = 0,
      kept = false;
    const canvas = document.createElement("canvas"),
      lost = (e?: unknown) => {
        if (!live) return;
        if (e) console.warn("The office can't be drawn", e);
        viewer.current = undefined;
        now.current.onLost();
      };
    canvas.setAttribute("aria-label", "3D view of your office from your chair. Drag or use the arrow keys to look around.");
    import("../home/viewer")
      .then(({ mountHome }) => {
        // The page is drawn once before the room takes the thread.
        frame = requestAnimationFrame(() => {
          frame = requestAnimationFrame(() => {
            if (!live || !surface.current) return;
            try {
              const plan = planOf(home),
                evening = isDark(home.minute);
              surface.current.replaceChildren(canvas);
              viewer.current = mountHome(canvas, home, plan, tidy(plan, home.look), quality, { evening, mode: "seat" }, {
                select() {},
                moved() {},
                entered() {},
                lost,
                labels: (list, w, h) => labels.current?.place(list, w, h),
                open: (id) => now.current.onOpen(id),
                still() {
                  if (kept) return;
                  kept = true;
                  last = { of: madeOf(home) + evening, url: canvas.toDataURL("image/jpeg", 0.85) };
                },
              });
              frame = requestAnimationFrame(() => live && setReady(true));
            } catch (e) {
              lost(e);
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
      setReady(false);
    };
  }, [home, quality]);

  // The photo of the old screen stands there the first time.
  const before = home && last?.of === madeOf(home) + isDark(home.minute) ? last.url : "/v2/office.jpg";
  return (
    <div className={`office-stage${ready ? " is-ready" : ""}`}>
      <img className="office-before" src={before} alt="" />
      <div className="office-surface" ref={surface} />
      {!ready && (
        <p className="office-wait" role="status">
          Opening your office…
        </p>
      )}
      {ready && facts && <SpotLabels signs={signsOf(facts)} margins={[58, 6]} onOpen={onOpen} onFace={(id) => viewer.current?.face(id)} handle={labels} />}
    </div>
  );
}
