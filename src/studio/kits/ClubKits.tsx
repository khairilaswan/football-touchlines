import { useEffect, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { FullKit } from "../../components/Kit";
import type { Id } from "../../types";
import KitEditor from "./KitEditor";
import "./kits.css";
import { NAMES, WHICH, type KitRoom, type KitSet } from "./plan";

/** The four kits of a club in the database editor, and the way into the kit editor. */
export default function ClubKits({ club, waiting, version, onSaved }: { club: Id; /** The form has changes of its own, which a saved kit would undo. */ waiting: boolean; /** Another one means that the club was read again. */ version: unknown; onSaved: () => void }) {
  const [kits, setKits] = useState<KitSet | null>(null),
    [open, setOpen] = useState(false);
  useEffect(() => {
    let gone = false;
    invoke<KitRoom>("editor_kits", { club })
      .then((room) => gone || setKits(room.kits))
      .catch(() => gone || setKits(null));
    return () => {
      gone = true;
    };
  }, [club, version]);
  return (
    <div className="club-kits">
      {kits &&
        WHICH.map((w) => (
          <figure key={w}>
            <FullKit kit={kits[w]} size={64} />
            <figcaption className="small muted">{NAMES[w]}</figcaption>
          </figure>
        ))}
      <div>
        <button type="button" className="small" disabled={waiting || !kits} onClick={() => setOpen(true)}>
          Open the kit editor
        </button>
        {waiting && <p className="small muted">Save your other changes to the club first.</p>}
      </div>
      {open && <KitEditor club={club} onClose={() => setOpen(false)} onSaved={onSaved} />}
    </div>
  );
}
