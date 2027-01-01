import { useState } from "react";
import { cupboards, curtains, cloths, features, floors, groups, kindOf, kinds, mostPieces, paints, suits, tones, worktops, type Kind, type KindId, type Swatch } from "./looks";
import { colourOf, turned, withPiece, withRoom, without } from "./edits";
import { roomAt, stretches, yawOf, type HomePlan } from "./plans";
import type { HomeLook, HomeView, Piece } from "./types";

interface Props {
  home: HomeView;
  plan: HomePlan;
  look: HomeLook;
  room: string;
  onRoom: (id: string) => void;
  piece: Piece | undefined;
  onPiece: (id: number | null) => void;
  /** `undefined` means that there is no room for it. */
  change: (next: HomeLook | undefined) => void;
  add: (kind: KindId) => void;
  undo: (() => void) | null;
  reset: () => void;
  /** How the save is going. */
  saved: string;
  note: string | null;
}

function Swatches({ label, list, value, club, onPick }: { label: string; list: Swatch[]; value: number; club: string; onPick: (i: number) => void }) {
  return (
    <div className="own-home-field" role="group" aria-label={label}>
      <p>
        {label} <span>{list[value]?.name}</span>
      </p>
      <div className="own-home-swatches">
        {list.map((s, i) => (
          <button
            type="button"
            key={s.name}
            aria-pressed={i === value}
            aria-label={s.name}
            data-tip={s.colour ? s.name : "Club colours"}
            className={s.name === "None" ? "own-home-none" : undefined}
            style={{ background: colourOf(s, club) }}
            onClick={() => i !== value && onPick(i)}
          />
        ))}
      </div>
    </div>
  );
}

function RoomFields({ home, plan, look, room, onRoom, change }: Props) {
  const own = look.rooms.find((r) => r.room === room),
    { kitchen } = plan,
    // The kitchen stands against a wall of this room.
    cooks = kitchen && roomAt(plan, kitchen.x + Math.sin(yawOf(kitchen.turn)) * 0.3, kitchen.z + Math.cos(yawOf(kitchen.turn)) * 0.3)?.id === room,
    windows = stretches(plan).some((s) => s.room.id === room && s.holes.some((h) => h.kind === "window" || h.kind === "glass")),
    club = home.kit.primary;
  return (
    <>
      {plan.rooms.length > 1 && (
        <div className="own-home-chips" role="group" aria-label="Room">
          {plan.rooms.map((r) => (
            <button type="button" key={r.id} aria-pressed={r.id === room} onClick={() => onRoom(r.id)}>
              {r.name}
            </button>
          ))}
        </div>
      )}
      {own && (
        <>
          <Swatches label="Walls" list={paints} value={own.paint} club={club} onPick={(paint) => change(withRoom(look, room, { paint }))} />
          <div className="own-home-field" role="group" aria-label="Main wall">
            <p>Main wall</p>
            <div className="own-home-chips">
              {features.map((f, i) => (
                <button type="button" key={f.name} aria-pressed={own.feature === i} onClick={() => change(withRoom(look, room, { feature: i }))}>
                  {f.name}
                </button>
              ))}
            </div>
          </div>
          <Swatches label="Floor" list={floors} value={own.floor} club={club} onPick={(floor) => change(withRoom(look, room, { floor }))} />
          {windows && <Swatches label="Curtains" list={curtains} value={own.curtain} club={club} onPick={(curtain) => change(withRoom(look, room, { curtain }))} />}
        </>
      )}
      {cooks && (
        <>
          <Swatches label="Kitchen cupboards" list={cupboards} value={look.kitchen[0]} club={club} onPick={(v) => change({ ...look, kitchen: [v, look.kitchen[1]] })} />
          <Swatches label="Worktop" list={worktops} value={look.kitchen[1]} club={club} onPick={(v) => change({ ...look, kitchen: [look.kitchen[0], v] })} />
        </>
      )}
    </>
  );
}

function PieceFields({ home, plan, look, piece, onPiece, change }: Props & { piece: Piece }) {
  const kind = kindOf(piece.kind)!,
    won = home.cups.length;
  return (
    <section className="own-home-piece" aria-label={kind.name}>
      <header>
        <h3>{kind.name}</h3>
        <button type="button" className="link small" onClick={() => onPiece(null)}>
          Done
        </button>
      </header>
      {piece.kind === "trophy_cabinet" && (
        <p className="small muted">
          {won
            ? `Holds the ${won === 1 ? "trophy" : `${won} trophies`} ${plan.office ? "this club" : "your clubs"} won with you there.`
            : `Empty until ${plan.office ? "this" : "your"} club wins something with you there.`}
        </p>
      )}
      {kind.tint && <Swatches label={kind.tint} list={cloths} value={piece.tint} club={home.kit.primary} onPick={(tint) => change(withPiece(look, { ...piece, tint }))} />}
      {kind.tone && <Swatches label={kind.tone} list={tones} value={piece.tone} club={home.kit.primary} onPick={(tone) => change(withPiece(look, { ...piece, tone }))} />}
      <div className="own-home-actions">
        {kind.layer !== "wall" && (
          <>
            <button type="button" className="secondary small" onClick={() => change(turned(plan, look, piece, 1))}>
              Turn left
            </button>
            <button type="button" className="secondary small" onClick={() => change(turned(plan, look, piece, -1))}>
              Turn right
            </button>
          </>
        )}
        {!kind.fixed && (
          <button type="button" className="secondary small" onClick={() => change(without(look, piece.id))}>
            Remove
          </button>
        )}
      </div>
      <p className="small muted">Drag it to move it, or use the arrow keys. R turns it{kind.fixed ? ". An office always has its desk." : ", Delete removes it."}</p>
    </section>
  );
}

const size = ({ size: [w, , d], layer }: Kind) => (layer === "wall" ? `${w.toFixed(1)} m wide` : `${w.toFixed(1)} × ${d.toFixed(1)} m`);

/** Everything that the player can change in the home. */
export default function DecoratePanel(props: Props) {
  const { plan, look, piece, add, undo, reset, saved, note } = props;
  const [tab, setTab] = useState<"rooms" | "things">("rooms"),
    [group, setGroup] = useState(groups[0]);
  // A piece that somebody picked in the picture is what they want to change now.
  const [last, setLast] = useState(piece?.id);
  if (piece?.id !== last) {
    setLast(piece?.id);
    if (piece) setTab("things");
  }
  const list = (Object.entries(kinds) as [KindId, Kind][]).filter(([, k]) => k.group === group && suits(plan, k));
  return (
    <aside className="estate-rail own-home-rail" aria-label="Decorate">
      <div className="own-home-tabs" role="tablist">
        <button type="button" role="tab" aria-selected={tab === "rooms"} onClick={() => setTab("rooms")}>
          {plan.office ? "Room" : "Rooms"}
        </button>
        <button type="button" role="tab" aria-selected={tab === "things"} onClick={() => setTab("things")}>
          Furniture
        </button>
      </div>
      <div className="own-home-scroll">
        {note && (
          <p className="notice small" role="status">
            {note}
          </p>
        )}
        {tab === "rooms" && <RoomFields {...props} />}
        {tab === "things" && piece && <PieceFields {...props} piece={piece} />}
        {tab === "things" && (
          <>
            {!piece && <p className="small muted">Click a piece in the picture to change it, or add a new one.</p>}
            <div className="own-home-chips" role="group" aria-label="Kind of furniture">
              {groups.map((g) => (
                <button type="button" key={g} aria-pressed={g === group} onClick={() => setGroup(g)}>
                  {plan.office && g === "Sleep and store" ? "Storage" : g}
                </button>
              ))}
            </div>
            <ul className="own-home-list">
              {list.map(([id, kind]) => (
                <li key={id}>
                  <button type="button" disabled={look.pieces.length >= mostPieces} onClick={() => add(id)}>
                    <span>{kind.name}</span>
                    <small>{size(kind)}</small>
                    <b>Add</b>
                  </button>
                </li>
              ))}
            </ul>
          </>
        )}
      </div>
      <footer>
        <div className="own-home-actions">
          <button type="button" className="secondary small" disabled={!undo} onClick={() => undo?.()}>
            Undo
          </button>
          <button type="button" className="secondary small" onClick={reset} data-tip="You can undo this">
            Back to the first look
          </button>
        </div>
        <p className="small muted" role="status">
          {saved} Decorating is free and takes no time.
        </p>
      </footer>
    </aside>
  );
}
