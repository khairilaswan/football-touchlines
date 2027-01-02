import { lazy, Suspense, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import type { Id, MatchLook } from "../../types";
import type { KitRoom, Wearer } from "../kits/plan";
import type { Sitter } from "./LookStage";

const LookEditor = lazy(() => import("./LookEditor"));

/** What the game sends: `LookRoom` in editor.rs. */
interface LookRoom {
  name: string;
  role: string;
  look: MatchLook;
  club: KitRoom | null;
  wearer: Wearer | null;
  keeper: boolean;
}

/** A player with a club stands in its kit. Everybody else sits in clothes. */
async function sitterOf({ name, club, wearer, keeper }: LookRoom, table: string, id: Id): Promise<Sitter> {
  if (wearer && club) return { kind: "player", room: club, wearer, keeper };
  const { isWoman } = await import("../../talk/press3d/plan");
  return {
    ...{ kind: "person", seed: id, sex: !wearer && isWoman(name) ? "woman" : "man" },
    // An owner comes in a suit, and not in the club's track top.
    club: club && table !== "owners" ? { name: club.club, primary: club.kits.home.primary, secondary: club.kits.home.secondary, brand: undefined } : undefined,
  };
}

/** The way from the database editor into the appearance editor. */
export default function PersonLook({ table, id, waiting, onSaved }: { table: string; id: Id; /** The form has changes of its own, which a saved look would undo. */ waiting: boolean; onSaved: () => void }) {
  const [open, setOpen] = useState<{ room: LookRoom; sitter: Sitter } | null>(null),
    [error, setError] = useState<string | null>(null);
  async function begin() {
    setError(null);
    try {
      const room = await invoke<LookRoom>("editor_look", { table, id });
      setOpen({ room, sitter: await sitterOf(room, table, id) });
    } catch (e) {
      setError(String(e));
    }
  }
  return (
    <div>
      <p className="small muted">Hair, face, beard, skin, tattoos and body, on a 3D model of this person.</p>
      <button type="button" className="small" disabled={waiting} onClick={() => void begin()}>
        Open the appearance editor
      </button>
      {waiting && <p className="small muted">Save your other changes first.</p>}
      {error && <p className="error small">{error}</p>}
      {open && (
        <Suspense>
          <LookEditor
            name={open.room.name}
            role={open.room.role}
            start={open.room.look}
            sitter={open.sitter}
            usual={table === "owners" ? "What the day asks for" : table === "players" ? "Own clothes" : undefined}
            onSave={async (look) => {
              const said = await invoke<string>("editor_look_save", { table, id, look });
              onSaved();
              return said;
            }}
            onClose={() => setOpen(null)}
          />
        </Suspense>
      )}
    </div>
  );
}
