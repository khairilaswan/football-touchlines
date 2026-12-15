import { useOpenChats, type OpenChat } from "./openChats";
import type { TalkKind, Who } from "../types";
import ChatFace from "../ui/ChatFace";

/** The person a one-to-one talk is with (meetings and the press have none). */
function whoOfTalk(k: TalkKind): Who | null {
  switch (k.kind) {
    case "player":
      return { kind: "player", id: k.player };
    case "staff":
      return { kind: "staff", id: k.staff };
    case "owner":
      return { kind: "owner", id: k.owner };
    default:
      return null;
  }
}

import { PLACE_LABEL } from "../comms/api";

/**
 * Top-right sticky reminder on every career screen for ongoing IN-PERSON
 * conversations (face-to-face talks and team meetings). Active phone calls
 * live on the Phone overlay instead.
 */
export default function OpenChatsPill({ onResume }: { onResume: (chat: OpenChat) => void }) {
  const chats = useOpenChats().filter((c) => c.method !== "phone");
  if (chats.length === 0) return null;
  return (
    <div className="open-chats" role="status" aria-live="polite">
      <span className="muted small">
        🗣️ {chats.length === 1 ? "Ongoing in person:" : `${chats.length} ongoing in person:`}
      </span>
      {chats.map((c) => {
        const where = c.place ? PLACE_LABEL[c.place] : null;
        return (
          <button
            key={c.id}
            type="button"
            className="secondary small open-chat"
            onClick={() => onResume(c)}
            data-tip={where ? `Resume face-to-face conversation (${where})` : "Pick this conversation up where you left it"}
          >
            {whoOfTalk(c.kind) && <ChatFace who={whoOfTalk(c.kind)} name={c.name} size={18} reaction={null} link={false} />}
            <span>Resume: {c.name}</span>
            {where && <span className="muted" style={{ fontSize: 10.5 }}>· {where}</span>}
          </button>
        );
      })}
    </div>
  );
}
