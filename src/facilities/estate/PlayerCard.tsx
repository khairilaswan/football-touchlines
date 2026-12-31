import { FreshnessTag } from "../../screens/career/SquadPanel";
import { useGameNav } from "../../ui/GameNav";
import type { GroundPlayer } from "../types";

export const share = (part: number) => Math.round(part * 100) + "%";

export const moodOf = (p: GroundPlayer) => p.mood_word[0].toUpperCase() + p.mood_word.slice(1);
export const tone = ({ mood }: GroundPlayer) => (mood >= 15 ? "good" : mood <= -40 ? "bad" : mood <= -15 ? "warn" : "");

interface Props {
  p: GroundPlayer;
  note?: string;
  close: () => void;
  /** Before a talk or a profile covers the view. */
  cover: () => void;
}

/** Somebody at training: how he is, and the ways to talk to him and to his profile. */
export default function PlayerCard({ p, note, close, cover }: Props) {
  const nav = useGameNav();
  const go = (open: () => void) => () => {
    cover();
    open();
  };
  return (
    <div className="ground-card">
      <header>
        <h3>{p.player.name}</h3>
        <button type="button" className="link" aria-label="Back to the squad" onClick={close}>
          ✕
        </button>
      </header>
      {note && <p>{note}</p>}
      <dl>
        <dt>Fitness</dt>
        <dd>{share(p.player.condition)}</dd>
        <dt>Match sharpness</dt>
        <dd>{share(p.sharpness)}</dd>
        <dt>Mood</dt>
        <dd>
          <span className={tone(p) && "tag " + tone(p)}>{moodOf(p)}</span>
        </dd>
        {p.freshness !== "fresh" && (
          <>
            <dt>Workload</dt>
            <dd>
              <FreshnessTag f={p.freshness} />
            </dd>
          </>
        )}
        {p.injury_days > 0 && (
          <>
            <dt>Injured</dt>
            <dd>{p.injury_days === 1 ? "1 more day" : p.injury_days + " more days"}</dd>
          </>
        )}
      </dl>
      <div className="mp-pair">
        {nav?.openChat && (
          <button type="button" onClick={go(() => nav.openChat!({ kind: "player", id: p.player.id }))}>
            Talk
          </button>
        )}
        {nav && (
          <button type="button" className="secondary" onClick={go(() => nav.openPlayer(p.player.id))}>
            Profile
          </button>
        )}
      </div>
    </div>
  );
}
