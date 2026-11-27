import type { ReactNode } from "react";
import type { Catalogue, Id, LivePlayer, MatchPlayer } from "../../../types";
import HoverCard from "../../../ui/HoverCard";

const LABEL = (k: string) => k.replace(/_/g, " ").replace(/^./, (c) => c.toUpperCase());

/** Everything the match screen knows about a player. */
export interface Known {
  player: MatchPlayer;
  team: number;
  teamName: string;
}

function tier(v: number) {
  return v >= 85 ? "t5" : v >= 70 ? "t4" : v >= 55 ? "t3" : v >= 40 ? "t2" : "t1";
}

export function LivePlayerCard({ k, live, catalogue }: { k: Known; live?: LivePlayer; catalogue: Catalogue | null }) {
  const p = k.player;
  const role = live ? catalogue?.roles.find((r) => r.role === live.role) : undefined;
  const attrs = Object.entries(p.attributes);
  const keys = role ? role.key : attrs.sort((a, b) => b[1] - a[1]).slice(0, 6).map(([n]) => n);
  return (
    <div className="live-card">
      <div className="row tight">
        <span className={`pos pos-${live?.position ?? p.natural_position}`}>{live?.position ?? p.natural_position}</span>
        <strong>
          {p.number}. {p.name}
        </strong>
      </div>
      <div className="muted small">
        {k.teamName} · {p.height_cm} cm{role && live ? ` · ${role.name}` : ""}
      </div>
      {live && (
        <div className="live-card-stats">
          <span>
            Rating <strong>{live.rating.toFixed(1)}</strong>
          </span>
          <span>
            Fitness <strong>{Math.round(live.fitness * 100)}%</strong>
          </span>
          <span>
            Energy <strong>{Math.round(live.energy * 100)}%</strong>
            {live.overdrafting && <span className="negative"> ⚠</span>}
          </span>
          {live.goals > 0 && <span>Goals {live.goals}</span>}
          {live.assists > 0 && <span>Assists {live.assists}</span>}
          {live.yellow > 0 && <span className="card-y" />}
          {live.red && <span className="card-r" />}
        </div>
      )}
      <div className="live-card-attrs">
        {keys.map((n) => (
          <span key={n}>
            {LABEL(n)} <b className={`v ${tier(p.attributes[n] ?? 0)}`}>{p.attributes[n] ?? "–"}</b>
          </span>
        ))}
      </div>
      <div className="muted small">{role ? "Key attributes for the role. " : "Best attributes. "}Click for the full profile.</div>
    </div>
  );
}

/** A player's name with a hover card; a click opens the full profile. */
export default function PlayerName({
  id,
  known,
  live,
  catalogue,
  onPlayer,
  children,
}: {
  id: Id;
  known: Map<Id, Known>;
  live?: LivePlayer;
  catalogue: Catalogue | null;
  onPlayer?: (id: Id) => void;
  children: ReactNode;
}) {
  const k = known.get(id);
  if (!k) return <>{children}</>;
  return (
    <HoverCard card={() => <LivePlayerCard k={k} live={live} catalogue={catalogue} />}>
      <button type="button" className="link name-link" data-ctx-player={id} data-ctx-label={k.player.name} onClick={() => onPlayer?.(id)}>
        {children}
      </button>
    </HoverCard>
  );
}
