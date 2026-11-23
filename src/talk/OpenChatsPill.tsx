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

/**
 * A reminder, on every career screen, that conversations are still going.
 * Clicking one picks it up where it was left.
 */
export default function OpenChatsPill({ onResume }: { onResume: (chat: OpenChat) => void }) {
  const chats = useOpenChats();
  if (chats.length === 0) return null;
  return (
    <div className="open-chats" role="status" aria-live="polite">
      <span className="muted small">
        {chats.length === 1 ? "A conversation is still open:" : `${chats.length} conversations are still open:`}
      </span>
      {chats.map((c) => (
        <button key={c.id} type="button" className="secondary small open-chat" onClick={() => onResume(c)} data-tip="Pick this conversation up where you left it">
          {whoOfTalk(c.kind) && <ChatFace who={whoOfTalk(c.kind)} name={c.name} size={18} reaction={null} link={false} />} Resume: {c.name}
        </button>
      ))}
    </div>
  );
}
