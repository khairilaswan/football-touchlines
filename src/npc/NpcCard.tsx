import { useEffect, useState } from "react";
import { commsApi } from "../comms/api";
import type { NpcCard as Card } from "../comms/types";
import Modal from "../ui/Modal";
import Face, { lookFromSeed } from "../components/Face";
import PortraitFrame from "../studio/PortraitFrame";
import AttributeSheet from "../attributes/AttributeSheet";
import type { TalkKind, Who } from "../types";
import { talkKindFor } from "./talkKind";

/** Loads the card once for a person. */
function useCard(who: Who): Card | null {
  const [card, setCard] = useState<Card | null>(null);
  const key = JSON.stringify(who);
  useEffect(() => {
    let live = true;
    commsApi
      .personCard(JSON.parse(key) as Who)
      .then((c) => live && setCard(c))
      .catch(() => {});
    return () => {
      live = false;
    };
  }, [key]);
  return card;
}

/** The short bio shown on hover. */
export function NpcBio({ who }: { who: Who }) {
  const card = useCard(who);
  if (!card) return <span className="muted small">Loading…</span>;
  return (
    <div className="npc-bio">
      <strong>{card.name}</strong>
      <div className="small">{card.role}</div>
      {card.club && <div className="small muted">{card.club}</div>}
      <div className="small">
        Trust {card.trust} · Respect {card.respect}
        {card.mood !== null && (
          <> · Mood {card.mood > 0 ? `+${card.mood}` : card.mood}</>
        )}
      </div>
      {card.injured && <div className="small warn-text">Injured</div>}
    </div>
  );
}

/** The full profile of anyone who is not a player (players have their own profile). */
export function NpcCardDialog({
  who,
  onClose,
  onContact,
}: {
  who: Who;
  onClose: () => void;
  onContact?: (kind: TalkKind) => void;
}) {
  const card = useCard(who);
  const talk = talkKindFor(who);
  return (
    <Modal
      title={card?.name ?? "Profile"}
      onClose={onClose}
      size={card && card.sheet?.length > 0 ? "wide" : undefined}
      footer={
        <>
          <button className="secondary" onClick={onClose}>
            Close
          </button>
          {talk && onContact && (
            <button
              onClick={() => {
                onClose();
                onContact(talk);
              }}
            >
              Contact
            </button>
          )}
        </>
      }
    >
      {!card && <p className="muted small">Loading…</p>}
      {card && who.kind !== "player" && (
        <div className="npc-portrait-row">
          <PortraitFrame
            target={who}
            width={104}
            label={card.name}
            fallback={<Face look={lookFromSeed(JSON.stringify(who))} size={104} shirt="#3a4a5a" />}
          />
          <p className="muted small">Hover the picture to create one with AI, edit it into your club's kit, or upload your own.</p>
        </div>
      )}
      {card && (
        <dl className="npc-profile">
          <dt>Role</dt>
          <dd>{card.role}</dd>
          <dt>Club</dt>
          <dd>{card.club || "No club"}</dd>
          <dt>Trust</dt>
          <dd>{card.trust}</dd>
          <dt>Respect</dt>
          <dd>{card.respect}</dd>
          {card.mood !== null && (
            <>
              <dt>Mood</dt>
              <dd>{card.mood}</dd>
            </>
          )}
          {card.injured && (
            <>
              <dt>Fitness</dt>
              <dd className="warn-text">Injured</dd>
            </>
          )}
        </dl>
      )}
      {card && card.sheet?.length > 0 && <AttributeSheet groups={card.sheet} />}
    </Modal>
  );
}
