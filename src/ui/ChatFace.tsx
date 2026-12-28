import { useEffect, useMemo, useState } from "react";
import type { Who } from "../types";
import { useStudioArt } from "../studio/art";
import Face, { lookFromSeed, type FaceLook } from "../components/Face";
import { introApi } from "../intro/api";
import HoverCard from "./HoverCard";
import { EntityCardView, loadEntityCard, type EntityCardData } from "./EntityCard";
import { useGameNav } from "./GameNav";
import { defaultAttireForWho, resolveAvatarSource, userAvatarLabel } from "../talk/chatHelpers";
import "./chatface.css";

/** How someone took a line: -2 angry, -1 unhappy, 0 neutral, +1 pleased, +2 delighted. */
export type Reaction = -2 | -1 | 0 | 1 | 2;

export const REACTION_WORD: Record<Reaction, string> = {
  [-2]: "Angry",
  [-1]: "Not happy",
  0: "Neutral",
  1: "Pleased",
  2: "Delighted",
};

/** Clamps any number to a reaction step. */
export function toReaction(n: number): Reaction {
  return Math.max(-2, Math.min(2, Math.round(n))) as Reaction;
}

/** A standing feeling (-100 to 100, e.g. mood or trust in you) as a reaction step. */
export function standing(v: number | null | undefined): Reaction | null {
  if (v === null || v === undefined) return null;
  if (v >= 40) return 2;
  if (v >= 15) return 1;
  if (v <= -40) return -2;
  if (v <= -15) return -1;
  return 0;
}

/** A press reporter's warmth (-5 to 5) as a reaction step. */
export function fromWarmth(w: number): Reaction {
  if (w >= 5) return 2;
  if (w >= 2) return 1;
  if (w <= -5) return -2;
  if (w <= -2) return -1;
  return 0;
}

export function initials(name: string): string {
  const parts = name
    .replace(/[^\p{L}\p{N} ]/gu, " ")
    .trim()
    .split(/\s+/)
    .filter(Boolean);
  return ((parts[0]?.[0] ?? "?") + (parts.length > 1 ? parts[parts.length - 1][0] : "")).toUpperCase();
}

const keyOf = (w: Who) => ("id" in w ? `${w.kind}:${w.id}` : w.kind);

/** Cached manager profile look so user bubbles render their customized procedural face when no studio photo exists. */
let cachedUserLookPromise: Promise<FaceLook | null> | null = null;
function loadUserLook(): Promise<FaceLook | null> {
  if (!cachedUserLookPromise) {
    cachedUserLookPromise = introApi
      .myProfile()
      .then((p) => {
        const l = p?.profile?.look;
        if (!l || !l.hair_style) return null;
        return {
          skin_tone: l.skin_tone,
          hair_style: l.hair_style,
          hair_colour: l.hair_colour,
          build: "athletic",
          face_seed: l.face_seed,
          attire: "tracksuit",
        } as FaceLook;
      })
      .catch(() => null);
  }
  return cachedUserLookPromise;
}

function useUserLook(isUser: boolean): FaceLook | null {
  const [look, setLook] = useState<FaceLook | null>(null);
  useEffect(() => {
    if (!isUser) {
      setLook(null);
      return;
    }
    let live = true;
    loadUserLook().then((l) => live && setLook(l));
    return () => {
      live = false;
    };
  }, [isUser]);
  return look;
}

/** The card behind a person (kit colours, mood, trust), or null. */
function useCard(who: Who | null): EntityCardData | null {
  const [card, setCard] = useState<EntityCardData | null>(null);
  const key = who ? keyOf(who) : "";
  useEffect(() => {
    if (!who || who.kind === "user") {
      setCard(null);
      return;
    }
    let live = true;
    setCard(null);
    loadEntityCard(who.kind, who.id).then((c) => live && setCard(c));
    return () => {
      live = false;
    };
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [key]);
  return card;
}

/**
 * Someone's face beside what they say:
 * 1. Image Studio generated/edited/uploaded picture (highest priority)
 * 2. Procedural <Face /> portrait (database/profile look or seeded look)
 * 3. Initials only when no person identity exists (e.g. "The room").
 *
 * The ring round it is their mood: how they took the last thing said (`reaction`),
 * or, if the line carries none, how they feel about you in general. Hover for
 * their card; click for their profile (players) or contact card.
 */
export default function ChatFace({
  who,
  name,
  size = 34,
  reaction,
  className,
  link = true,
  portraitUrl,
}: {
  who: Who | null;
  name: string;
  size?: number;
  reaction?: number | null;
  className?: string;
  /** False inside another button: no hover card or click. */
  link?: boolean;
  /** Optional explicit portrait URL override (e.g. preview or preloaded studio pic). */
  portraitUrl?: string | null;
}) {
  const art = useStudioArt(who, "face");
  const card = useCard(who);
  const isUser = who?.kind === "user";
  const userLook = useUserLook(isUser);
  const nav = useGameNav();
  const person = !!who && who.kind !== "user";
  const fallback = person ? standing(card?.mood ?? card?.trust ?? null) : null;
  const r: Reaction | null = reaction === null ? null : reaction === undefined ? fallback : toReaction(reaction);
  const bg = card?.kit?.primary ?? (isUser ? "#1f344d" : who?.kind === "owner" ? "#1e293b" : who?.kind === "journalist" ? "#3a4250" : "#334155");
  const fg = card?.kit?.secondary ?? (isUser ? "#b8ff3c" : "#e2e8f0");
  const userChip = isUser ? userAvatarLabel(name) : null;
  const mood = r === null ? "" : `, ${REACTION_WORD[r].toLowerCase()}`;
  const label = `${userChip ? userChip.title : name}${mood}`;

  const resolvedUrl = portraitUrl?.trim() || art?.url || null;
  const source = resolveAvatarSource({ studioUrl: resolvedUrl, who });

  const faceLook = useMemo<FaceLook | null>(() => {
    if (source !== "face" || !who) return null;
    const baseLook: FaceLook = isUser
      ? (userLook ?? lookFromSeed(`user-${name.trim().toLowerCase() || "manager"}`))
      : ((card?.look as FaceLook | null) ?? lookFromSeed(`${who.kind}-${"id" in who ? who.id : name}`));
    return {
      ...baseLook,
      attire: baseLook.attire ?? defaultAttireForWho(who),
    };
  }, [source, who, isUser, userLook, card?.look, name]);

  const inner =
    source === "studio" && resolvedUrl ? (
      <img
        src={resolvedUrl}
        alt=""
        style={{ objectPosition: art ? `${art.focus[0]}% ${art.focus[1]}%` : "50% 25%" }}
        draggable={false}
      />
    ) : source === "face" && faceLook ? (
      <Face
        look={faceLook}
        size={Math.max(size, 28)}
        shirt={bg}
        collar={fg}
      />
    ) : (
      <span
        className="cf-initials"
        style={{
          background: bg,
          color: fg,
          fontWeight: 700,
          fontSize: Math.max(9, size * (userChip ? (userChip.isInitials ? 0.36 : 0.3) : 0.36)),
        }}
      >
        {userChip ? userChip.text : initials(name)}
      </span>
    );
  const ring = r === null ? "none" : String(r);
  const face = (
    <span
      className={`chat-face ${source === "studio" ? "has-art" : source === "face" ? "has-face" : ""} ${className ?? ""}`}
      data-mood={ring}
      data-avatar-source={source}
      style={{ width: size, height: size }}
      role="img"
      aria-label={label}
      title={person && link ? undefined : label}
    >
      {/* Keyed on the mood so the ring pulses when it changes. */}
      <span key={ring} className="cf-ring" aria-hidden />
      <span className="cf-pic">{inner}</span>
    </span>
  );
  if (!person || !who || !link) return face;
  const open = (e: React.MouseEvent) => {
    e.stopPropagation();
    if (!nav) return;
    if (who.kind === "player") nav.openPlayer(who.id);
    else nav.openNpc(who);
  };
  return (
    <HoverCard className="cf-anchor" card={() => <EntityCardView kind={who.kind} id={who.id} fallback={{ title: name, detail: r === null ? undefined : REACTION_WORD[r] }} />}>
      {nav ? (
        <button type="button" className="cf-button" onClick={open} aria-label={`${label}. Open their profile`}>
          {face}
        </button>
      ) : (
        face
      )}
    </HoverCard>
  );
}
