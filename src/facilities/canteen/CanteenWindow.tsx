import { lazy, Suspense, useEffect, useRef, useState } from "react";
import { clockOf } from "../../agenda/types";
import type { Quality } from "../../screens/career/live/three/quality";
import { usePressView } from "../../talk/press3d/usePressView";
import type { TalkView } from "../../types";
import { useGameNav } from "../../ui/GameNav";
import Modal from "../../ui/Modal";
import { motionReduced } from "../../ui/prefs";
import { facilitiesApi } from "../api";
import PlayerCard, { moodOf, tone } from "../estate/PlayerCard";
import type { Canteen, CanteenTable } from "../types";
import { CANTEEN_VIEW, foodEffects, spread } from "./canteen";
import type { CanteenView, Eater } from "./room";
import "../estate/estate.css";
import "../estate/masterplan.css";
import "../estate/studio.css";
import "./canteen.css";

const ChatDialog = lazy(() => import("../../screens/career/ChatDialog"));

interface Props {
  refresh?: unknown;
  onClose: () => void;
  /** After a chat, which takes time. */
  onChange?: () => void;
}

/** Lunch in the canteen: who sits with whom, and a chair at one of the tables. To look costs no time. */
export default function CanteenWindow({ refresh, onClose, onChange }: Props) {
  const [canteen, setCanteen] = useState<Canteen>(),
    [error, setError] = useState<string>(),
    [round, setRound] = useState(0),
    [chat, setChat] = useState<TalkView>();
  useEffect(() => {
    let live = true;
    facilitiesApi
      .canteen()
      .then((c) => live && setCanteen(c))
      .catch((e) => live && setError(String(e)));
    return () => {
      live = false;
    };
  }, [refresh, round]);

  async function join(table: CanteenTable) {
    setError(undefined);
    try {
      setChat(await facilitiesApi.joinTable({ kind: table.staff ? "staff" : "player", id: table.seats[0] }));
    } catch (e) {
      setError(String(e));
    }
  }
  return (
    <>
      <Modal title="Canteen" size="huge" className="mp-window studio" onClose={onClose}>
        {canteen ? <Lunch canteen={canteen} away={!!chat} error={error} join={join} /> : error ? <p className="error">{error}</p> : <p className="muted">Opening the canteen…</p>}
      </Modal>
      {chat && (
        <Suspense fallback={null}>
          <ChatDialog
            kind={chat.kind}
            resumeId={chat.id}
            initialView={chat}
            onClose={() => {
              setChat(undefined);
              setRound(round + 1);
              // To sit down already took a quarter of an hour.
              onChange?.();
            }}
          />
        </Suspense>
      )}
    </>
  );
}

/** `away` while a chat covers the window: its own picture needs the graphics card. */
function Lunch({ canteen, away, error, join }: { canteen: Canteen; away: boolean; error?: string; join: (table: CanteenTable) => void }) {
  const { tables, players, staff, closed, lunch, not_now } = canteen,
    nav = useGameNav();
  const [table, setTable] = useState<number>(),
    [chosen, setChosen] = useState<Eater>(),
    [covered, setCovered] = useState(false);
  const view = usePressView(!closed, CANTEEN_VIEW),
    shown = !closed && view.view === "room";

  const at = table === undefined ? undefined : tables[table],
    one = chosen && !chosen.staff ? players.find((p) => p.player.id === chosen.id) : undefined,
    member = chosen?.staff ? staff.find((s) => s.id === chosen.id) : undefined;
  function pick(who: Eater | null) {
    setChosen(who ?? undefined);
    const own = who ? tables.findIndex((t) => t.staff === who.staff && t.seats.includes(who.id)) : -1;
    if (own >= 0) setTable(own);
  }
  const open = (i: number | undefined) => {
    setTable(i);
    setChosen(undefined);
  };
  const now = lunch !== null && canteen.minute >= lunch && canteen.minute < lunch + 60;
  return (
    <div className="ground canteen" onPointerMove={() => covered && setCovered(false)}>
      <div className="mp-tools">
        <span className="canteen-when">
          {lunch === null ? "No lunch today" : `Lunch ${clockOf(lunch)} to ${clockOf(lunch + 60)}`}
          {now && " · now"}
        </span>
        {!closed && view.view && (
          <div className="estate-switch" role="group" aria-label="How to show the canteen">
            <button type="button" aria-pressed={shown} onClick={() => view.show("room")}>
              3D canteen
            </button>
            <button type="button" aria-pressed={!shown} onClick={() => view.show("text")} title="Only the list of the tables. Easier on a slower PC.">
              List
            </button>
          </div>
        )}
        {shown && table !== undefined && (
          <button type="button" className="secondary" onClick={() => open(undefined)}>
            Whole room
          </button>
        )}
      </div>
      {error && <p className="error">{error}</p>}
      {view.trouble && shown === (view.trouble === "slow") && (
        <p className="fac-note">{view.trouble === "lost" ? "The canteen can't be shown in 3D right now, so this is the list." : "The 3D canteen runs slowly on this PC. The list is easier on it."}</p>
      )}
      <div className={shown ? "mp-grid" : "canteen-list"}>
        {shown && (
          <div className="mp-drawing">
            <div className="mp-surface">{!away && <Picture canteen={canteen} quality={view.quality} table={table} chosen={chosen} covered={covered} open={open} pick={pick} onLost={view.lost} onSlow={view.slow} />}</div>
            <div className="mp-hint">Drag to look around · scroll to zoom · click a table or somebody at it</div>
          </div>
        )}
        <div className="mp-sidebar">
          {closed ? (
            <p>{closed}</p>
          ) : one ? (
            <PlayerCard p={one} note={at && !at.alone ? `Eats at: ${at.name}` : at?.note} close={() => setChosen(undefined)} cover={() => setCovered(true)} />
          ) : member ? (
            <div className="ground-card">
              <header>
                <h3>{member.name}</h3>
                <button type="button" className="link" aria-label="Back to the tables" onClick={() => setChosen(undefined)}>
                  ✕
                </button>
              </header>
              <p>{member.role}</p>
              {nav?.openChat && (
                <button
                  type="button"
                  onClick={() => {
                    setCovered(true);
                    nav.openChat!({ kind: "staff", id: member.id });
                  }}
                >
                  Talk
                </button>
              )}
            </div>
          ) : null}
          {not_now && !closed && <p className="fac-note">{not_now}</p>}
          {tables.map((t, i) => (
            <section key={t.staff ? "staff" : t.seats.join()} className="canteen-table" data-open={i === table || undefined}>
              <button type="button" className="canteen-name" aria-expanded={!shown || i === table} onClick={() => open(i === table ? undefined : i)}>
                <strong>{t.name}</strong>
                {t.staff ? <span /> : <span className={"tag " + moodTone(t)}>{t.mood_word}</span>}
                <small>{t.alone ? "Alone" : t.seats.length}</small>
              </button>
              {(!shown || i === table) && (
                <>
                  <p>{t.note}</p>
                  {t.seats.map((id) => {
                    const p = t.staff ? undefined : players.find((x) => x.player.id === id),
                      s = t.staff ? staff.find((x) => x.id === id) : undefined;
                    return (
                      <button key={id} type="button" className="ground-row" aria-pressed={chosen?.id === id && chosen.staff === t.staff} onClick={() => pick({ staff: t.staff, id })}>
                        <span className={p ? `pos pos-${p.player.natural_position}` : "pos"}>{p?.player.natural_position ?? "Staff"}</span>
                        <span>{p?.player.name ?? s?.name}</span>
                        {p && tone(p) && <i className={"ground-mood " + tone(p)} data-tip={moodOf(p)} aria-label={moodOf(p)} />}
                      </button>
                    );
                  })}
                  <button type="button" className="primary" disabled={!!not_now || t.visited} onClick={() => join(t)}>
                    {t.visited ? "You ate here today" : t.alone ? "Sit down here (15 min)" : "Join the table (15 min)"}
                  </button>
                </>
              )}
            </section>
          ))}
          {canteen.away.length > 0 && !closed && (
            <section className="ground-group">
              <h4>Not here · {canteen.away.length}</h4>
              {canteen.away.map(([id, name, doing]) => (
                <p key={id}>
                  {name} <small>{doing}</small>
                </p>
              ))}
            </section>
          )}
          <p className="canteen-food">
            <strong>The food:</strong> level {canteen.level}, {canteen.level_name.toLowerCase()}. {foodEffects(canteen)}.
          </p>
        </div>
      </div>
    </div>
  );
}

const moodTone = ({ mood }: CanteenTable) => (mood >= 15 ? "good" : mood <= -40 ? "bad" : mood <= -15 ? "warn" : "");

/** Height of a sign with a little air, in pixels. */
const SIGN = 30;

interface PictureProps {
  canteen: Canteen;
  quality: Quality;
  table?: number;
  chosen?: Eater;
  /** A talk or a profile lies over it. */
  covered: boolean;
  open: (table: number) => void;
  pick: (who: Eater | null) => void;
  onLost: () => void;
  onSlow: () => void;
}

function Picture({ canteen, quality, table, chosen, covered, open, pick, onLost, onSlow }: PictureProps) {
  const host = useRef<HTMLDivElement>(null),
    signs = useRef<(HTMLButtonElement | null)[]>([]),
    tag = useRef<HTMLSpanElement>(null);
  const [view, setView] = useState<CanteenView>(),
    [over, setOver] = useState<Eater | null>(null);
  const named = over ?? chosen;
  const now = useRef({ named, pick, onLost, onSlow });
  now.current = { named, pick, onLost, onSlow };
  useEffect(() => {
    const canvas = document.createElement("canvas"),
      stop = new AbortController(),
      { signal } = stop;
    canvas.setAttribute("aria-label", "The squad at lunch. Drag to look around.");
    const lost = (e?: unknown) => {
      if (signal.aborted) return;
      if (e) console.warn("No canteen in 3D", e);
      now.current.onLost();
    };
    const put = (el: HTMLElement | null, at: [number, number] | null) => {
      if (!el) return;
      el.style.visibility = at ? "visible" : "hidden";
      if (at) el.style.transform = `translate(${at[0].toFixed(1)}px, ${Math.max(26, at[1]).toFixed(1)}px) translate(-50%, -100%)`;
    };
    void (async () => {
      const { forget, loadCanteen, mountCanteen } = await import("./room"),
        art = await loadCanteen(canteen, signal);
      if (signal.aborted) return forget(art);
      host.current!.replaceChildren(canvas);
      const mounted = await mountCanteen(
        canvas,
        canteen,
        art,
        { quality, still: motionReduced() },
        {
          pick: (who) => now.current.pick(who),
          hover: setOver,
          drawn: ({ table, person }) => {
            spread(canteen.tables.map((_, i) => table(i)), signs.current, SIGN).forEach((at, i) => put(signs.current[i], at));
            put(tag.current, now.current.named ? person(now.current.named) : null);
          },
          slow: () => now.current.onSlow(),
          lost,
        },
        signal,
      );
      if (mounted) setView(mounted);
    })().catch(lost);
    return () => {
      // The room goes with the signal.
      stop.abort();
      canvas.remove();
      setView(undefined);
    };
  }, [canteen, quality]);
  useEffect(() => view?.goTo(table), [view, table]);
  useEffect(() => view?.thinking(covered), [view, covered]);
  const person = named && (named.staff ? canteen.staff.find((s) => s.id === named.id)?.name : canteen.players.find((p) => p.player.id === named.id)?.player.name);
  return (
    <>
      <div className="estate-orbit" ref={host} />
      <div className="canteen-signs" style={{ visibility: view ? undefined : "hidden" }}>
        {canteen.tables.map((t, i) => (
          <button key={t.staff ? "staff" : t.seats.join()} ref={(el) => void (signs.current[i] = el)} type="button" className={moodTone(t)} hidden={table !== undefined} onClick={() => open(i)}>
            {t.name}
          </button>
        ))}
        <span ref={tag} hidden={!person}>
          {person}
        </span>
      </div>
      {!view && (
        <div className="estate-loading" role="status" aria-live="polite">
          <span className="estate-spinner" aria-hidden="true" />
          <strong>The squad sits down to eat…</strong>
        </div>
      )}
    </>
  );
}
