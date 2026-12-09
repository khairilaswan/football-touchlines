import { type ReactNode, useEffect, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import Crest from "../components/Crest";
import Face, { lookFromSeed, type FaceLook } from "../components/Face";
import Flag from "../intl/Flag";
import HoverCard from "./HoverCard";
import { useGameNav } from "./GameNav";
import { refreshPlayerHighlights, usePlayerHighlight } from "./PlayerHighlightStore";
import type { Id, Who } from "../types";
import "./entity.css";

/** What a name can point at. */
export type EntityKind = "player" | "staff" | "owner" | "agent" | "journalist" | "referee" | "guardian" | "club" | "nation" | "competition";

interface Kit {
  primary: string;
  secondary: string;
  crest: number;
  code: string;
}

export interface EntityCardData {
  kind: EntityKind;
  id: Id;
  code: string | null;
  title: string;
  subtitle: string;
  kit: Kit | null;
  club_id: Id | null;
  club: string | null;
  look: (FaceLook & Record<string, unknown>) | null;
  facts: [string, string][];
  badges: string[];
  mood: number | null;
  trust: number | null;
  respect: number | null;
  ours: boolean;
  can_talk: boolean;
}

// One fetch per name per screen refresh; cleared when the game moves on.
const cache = new Map<string, Promise<EntityCardData | null>>();
export function clearEntityCards() {
  cache.clear();
  void refreshPlayerHighlights();
}

/** The card behind a name, fetched once per screen refresh. */
export function loadEntityCard(kind: EntityKind, id: Id, code?: string | null) {
  const key = `${kind}:${id}:${code ?? ""}`;
  let p = cache.get(key);
  if (!p) {
    p = invoke<EntityCardData | null>("entity_card", { kind, id, code: code ?? null }).catch(() => null);
    cache.set(key, p);
  }
  return p;
}

const KIND_WORD: Record<EntityKind, string> = {
  player: "Player",
  staff: "Staff",
  owner: "Owner",
  agent: "Agent",
  journalist: "Journalist",
  referee: "Referee",
  guardian: "Guardian",
  club: "Club",
  nation: "Nation",
  competition: "Competition",
};

function Meter({ label, value }: { label: string; value: number }) {
  // -100..100 shown from the middle.
  const v = Math.max(-100, Math.min(100, value));
  const tone = v >= 20 ? "good" : v <= -20 ? "bad" : "mid";
  return (
    <div className="ec-meter" data-tone={tone}>
      <span>{label}</span>
      <div className="ec-meter-bar">
        <i style={v >= 0 ? { left: "50%", width: `${v / 2}%` } : { left: `${50 + v / 2}%`, width: `${-v / 2}%` }} />
      </div>
      <b>{v > 0 ? `+${v}` : v}</b>
    </div>
  );
}

/** The card itself: crest or face, title, badges, facts and how they feel about you. */
export function EntityCardView({ kind, id, code, fallback }: { kind: EntityKind; id: Id; code?: string | null; fallback?: { title: string; detail?: string } }) {
  const [card, setCard] = useState<EntityCardData | null | undefined>(undefined);
  useEffect(() => {
    let live = true;
    loadEntityCard(kind, id, code).then((c) => live && setCard(c));
    return () => {
      live = false;
    };
  }, [kind, id, code]);
  if (card === undefined) {
    return (
      <div className="ec ec-loading">
        <strong>{fallback?.title ?? "…"}</strong>
        <div className="muted small">{fallback?.detail ?? KIND_WORD[kind]}</div>
      </div>
    );
  }
  if (!card) {
    return (
      <div className="ec">
        <strong>{fallback?.title ?? "Unknown"}</strong>
        {fallback?.detail && <div className="muted small">{fallback.detail}</div>}
      </div>
    );
  }
  const person = !["club", "nation", "competition"].includes(card.kind);
  const primary = card.kit?.primary ?? "#33475b";
  const secondary = card.kit?.secondary ?? "#ffffff";
  return (
    <div className="ec" style={{ ["--ec-club" as string]: primary, ["--ec-club-2" as string]: secondary }}>
      <div className="ec-band" />
      <div className="ec-head">
        <div className="ec-art">
          {person ? (
            <Face look={(card.look as FaceLook) ?? lookFromSeed(`${card.kind}-${card.id}`)} size={54} shirt={primary} collar={secondary} />
          ) : card.kit ? (
            <Crest seed={card.kit.crest} primary={card.kit.primary} secondary={card.kit.secondary} code={card.kit.code} size={52} />
          ) : card.kind === "nation" && card.code ? (
            <Flag code={card.code} size={36} title={card.title} />
          ) : (
            <div className="ec-flag">{(card.code ?? card.title).slice(0, 3).toUpperCase()}</div>
          )}
          {person && card.kit && (
            <span className="ec-mini-crest">
              <Crest seed={card.kit.crest} primary={card.kit.primary} secondary={card.kit.secondary} code={card.kit.code} size={20} />
            </span>
          )}
        </div>
        <div className="ec-titles">
          <div className="ec-kind">{KIND_WORD[card.kind]}</div>
          <strong className="ec-title">{card.title}</strong>
          <div className="ec-sub">{card.subtitle}</div>
        </div>
      </div>
      {card.badges.length > 0 && (
        <div className="ec-badges">
          {card.badges.map((b) => (
            <span key={b} className={`ec-badge ${/injur/i.test(b) ? "bad" : /captain|your club|home/i.test(b) ? "good" : ""}`}>
              {b}
            </span>
          ))}
        </div>
      )}
      {card.facts.length > 0 && (
        <dl className="ec-facts">
          {card.facts.map(([k, v]) => (
            <div key={k}>
              <dt>{k}</dt>
              <dd>{v}</dd>
            </div>
          ))}
        </dl>
      )}
      {(card.mood !== null || card.trust !== null) && (
        <div className="ec-meters">
          {card.mood !== null && <Meter label="Mood" value={card.mood} />}
          {card.trust !== null && <Meter label="Trust in you" value={card.trust} />}
          {card.respect !== null && <Meter label="Respect" value={card.respect} />}
        </div>
      )}
      <div className="ec-foot">{person ? (card.kind === "player" ? "Click for the full profile" : "Click for their profile") : card.kind === "club" ? "Click for the club page" : ""}</div>
    </div>
  );
}

/** Who a person-kind entity is. */
export function whoOf(kind: EntityKind, id: Id): Who | null {
  if (kind === "club" || kind === "nation" || kind === "competition") return null;
  return { kind, id } as Who;
}

/**
 * Rule #12 & Rule #15: A name anywhere in the game: a hover card after a moment,
 * a click that opens the profile/page, and a right-click that opens the tailored
 * context menu (Own vs External player, Club, Competition, Nation).
 */
export function EntityLink({
  kind,
  id,
  code,
  children,
  detail,
  className,
}: {
  kind: EntityKind;
  id: Id;
  code?: string | null;
  children: ReactNode;
  detail?: string;
  className?: string;
}) {
  const nav = useGameNav();
  const hl = usePlayerHighlight(id, kind === "player");
  const text = typeof children === "string" ? children : undefined;
  const open = (e: React.MouseEvent) => {
    e.stopPropagation();
    if (!nav) return;
    if (kind === "club") nav.openClub(id);
    else if (kind === "player") nav.openPlayer(id);
    else {
      const who = whoOf(kind, id);
      if (who) nav.openNpc(who);
    }
  };
  const clickable = !!nav && kind !== "nation" && kind !== "competition";
  const trackedCls = hl.kind ? "player-tracked" : "";
  const ctxProps = {
    "data-ctx-player": kind === "player" ? id : undefined,
    "data-ctx-club": kind === "club" ? id : undefined,
    "data-ctx-comp": kind === "competition" ? id : undefined,
    "data-ctx-nation": kind === "nation" && code ? code : undefined,
    "data-ctx-label": text,
    title: hl.title,
  };
  return (
    <HoverCard className="ec-anchor" card={() => <EntityCardView kind={kind} id={id} code={code} fallback={text ? { title: text, detail } : undefined} />}>
      {clickable ? (
        <button type="button" className={`link inline name-link entity-link k-${kind} ${trackedCls} ${className ?? ""}`} {...ctxProps} onClick={open}>
          {children}
        </button>
      ) : (
        <span className={`name-link entity-link k-${kind} ${trackedCls} ${className ?? ""}`} {...ctxProps}>
          {children}
        </span>
      )}
    </HoverCard>
  );
}
