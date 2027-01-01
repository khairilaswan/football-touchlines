import { useImperativeHandle, useRef, type Ref } from "react";
import { spread, type Label, type SpotId } from "../home/desk";
import type { Sign } from "./office";
import "./office.css";

export interface LabelsHandle {
  /** After each picture: where the things are now. */
  place(labels: Label[], width: number, height: number): void;
}
/** As in office.css */
const SIZE: [number, number] = [146, 40];
const ORDER: SpotId[] = ["inbox", "match", "phone", "diary", "tactics", "table", "trophies", "door"];

/** The names of the things in the office. Each is a button, so that the keys reach what the mouse reaches. */
export default function SpotLabels({
  signs,
  margins,
  onOpen,
  onFace,
  handle,
}: {
  signs: Record<SpotId, Sign>;
  /** Pixels at the top and the bottom that other things cover. */
  margins: [top: number, bottom: number];
  onOpen: (id: SpotId) => void;
  /** Somebody reached a label with the keys, and wants to see its thing. */
  onFace: (id: SpotId) => void;
  handle: Ref<LabelsHandle>;
}) {
  const buttons = useRef(new Map<SpotId, HTMLButtonElement>());
  useImperativeHandle(
    handle,
    () => ({
      place(labels, width, height) {
        const put = spread(labels.map((l) => ({ ...l, y: l.y - 12 })), [width, height], SIZE, margins);
        for (const [id, button] of buttons.current) {
          const at = put.find((l) => l.id === id);
          button.hidden = !at;
          if (!at) continue;
          button.style.transform = `translate(${at.x.toFixed(1)}px, ${at.y.toFixed(1)}px) translate(-50%, -100%)`;
          button.classList.toggle("is-away", at.away);
        }
      },
    }),
    // eslint-disable-next-line react-hooks/exhaustive-deps
    [...margins],
  );
  return (
    <div className="office-labels" role="group" aria-label="Things in your office">
      {ORDER.map((id) => {
        const { icon, title, sub, badge } = signs[id];
        return (
          <button
            key={id}
            type="button"
            ref={(el) => {
              if (el) buttons.current.set(id, el);
              else buttons.current.delete(id);
            }}
            hidden
            onClick={() => onOpen(id)}
            onFocus={(e) => e.currentTarget.matches(":focus-visible") && onFace(id)}
          >
            <span aria-hidden="true">{icon}</span>
            <b>{title}</b>
            <small>{sub}</small>
            {badge !== undefined && (
              <i aria-hidden="true">{badge > 99 ? "99+" : badge}</i>
            )}
          </button>
        );
      })}
    </div>
  );
}
