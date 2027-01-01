import type { Id, TalkKind, Who } from "../types";
import type { Subject } from "../comms/types";

export type ContactSource = "club" | "personal_roots" | "introduced" | "career_history";
export type CoreGroupCode = "coaching_staff" | "transfer_room" | "first_team";
export type MsgStatus = "sent" | "delivered" | "seen" | "ignored" | "replied";
export type InviteStatus = "pending" | "accepted" | "declined";
export type CallDirection = "outgoing" | "incoming";
export type CallOutcome =
  | "answered"
  | "missed"
  | "declined_busy"
  | "voicemail"
  | "declined_by_user"
  | "wants_face_to_face";
export type AvailabilityState =
  | "available"
  | "in_training"
  | "social"
  | "busy"
  | "sleeping"
  | "match_prep"
  | "on_leave";

export type ThreadKind =
  | { kind: "direct"; who: Who }
  | { kind: "core_group"; code: CoreGroupCode }
  | { kind: "custom_group"; creator: Who }
  | { kind: "npc_group"; creator: Who };

export interface Availability {
  state: AvailabilityState;
  label: string;
  dislikes_calls_now: boolean;
  call_penalty: number;
  warning: string | null;
}

export interface ContactView {
  who: Who;
  key: string;
  name: string;
  role: string;
  club: string;
  nation: string;
  category: "club" | "staff" | "board" | "agents" | "personal" | "external";
  source: ContactSource;
  note: string;
  referred_by_name: string | null;
  chain_names: string[];
  represents: Id | null;
  trust: number;
  mood: number | null;
  availability: Availability;
  wants_talk: boolean;
  can_meet_in_person: boolean;
}

export interface ContactCard {
  who: Who;
  name: string;
  role: string;
  club: string;
  represents: Id | null;
  note: string;
  referred_by: Who | null;
  chain: Who[];
  saved: boolean;
  stepping_stone_for: string | null;
}

export interface MeetingSuggestion {
  who: Who;
  subject: Subject;
  label: string;
  booked: boolean;
}

export interface KickMessage {
  id: number;
  from: Who;
  from_name: string;
  date: string;
  minute: number;
  text: string;
  status: MsgStatus;
  subject: Subject | null;
  contact_card: ContactCard | null;
  suggest_meeting: MeetingSuggestion | null;
  system: boolean;
}

export interface ThreadMemberView {
  who: Who;
  name: string;
  role: string;
}

export interface ThreadView {
  id: string;
  kind: ThreadKind;
  title: string;
  topic: string;
  members: ThreadMemberView[];
  messages: KickMessage[];
  unread: number;
  muted: boolean;
  last_date: string;
  last_minute: number;
  availability: Availability | null;
}

export interface GroupInvite {
  id: number;
  title: string;
  topic: string;
  from: Who;
  from_name: string;
  members: Who[];
  reason: string;
  date: string;
  status: InviteStatus;
}

export interface CallRecord {
  id: number;
  who: Who;
  name: string;
  direction: CallDirection;
  outcome: CallOutcome;
  date: string;
  minute: number;
  note: string;
  conv_id: number | null;
  urgent: boolean;
  unread: boolean;
}

export interface IncomingCall {
  id: number;
  who: Who;
  name: string;
  role: string;
  subject: Subject;
  reason: string;
  urgent: boolean;
  date: string;
  minute: number;
}

export interface PhoneBadge {
  clock: string;
  silent: boolean;
  unread_kickchat: number;
  unread_calls: number;
  pending_invites: number;
  unread_news: number;
  incoming_call: IncomingCall | null;
}

export interface PhoneView {
  date: string;
  minute: number;
  clock: string;
  place: string;
  silent: boolean;
  unread_kickchat: number;
  unread_calls: number;
  pending_invites: number;
  unread_news: number;
  contacts: ContactView[];
  threads: ThreadView[];
  group_invites: GroupInvite[];
  calls: CallRecord[];
  incoming_call: IncomingCall | null;
  pending_lookups: number;
}

export interface CallAttemptResult {
  outcome: CallOutcome;
  note: string;
  record: CallRecord;
  talk_kind: TalkKind | null;
  thread_id: string | null;
  suggest_meeting: MeetingSuggestion | null;
}

export interface SendKickChatResult {
  thread_id: string;
  user_msg: KickMessage;
  replies: KickMessage[];
  status: MsgStatus;
  note: string | null;
}

export interface InviteeDecision {
  who: Who;
  name: string;
  accepted: boolean;
  reason: string;
}

export interface CreateGroupResult {
  thread: ThreadView | null;
  decisions: InviteeDecision[];
  summary: string;
}

export interface AskContactResult {
  thread_id: string;
  outcome: "shared" | "stepping_stone" | "pending" | "no_lead" | "refused";
  summary: string;
  card: ContactCard | null;
  pending_until: string | null;
}

export interface BridgeHint {
  who: Who;
  name: string;
  role: string;
  strength: "Strong" | "Good" | "Possible";
  reason: string;
}

export interface WorldTarget {
  who: Who;
  name: string;
  role: string;
  club: string;
  nation: string;
  age: number | null;
  has_contact: boolean;
  guardian: [Who, string, boolean] | null;
  agent: [Who, string, boolean] | null;
  suggested_bridges: BridgeHint[];
}

export interface ContactCheck {
  has_contact: boolean;
  availability: Availability;
  suggested_bridges: BridgeHint[];
}

export type PhoneApp = "kickchat" | "calls" | "contacts" | "kickfeed" | "news";

export interface PhoneIntent {
  app?: PhoneApp;
  dmWho?: Who;
  callWho?: Who;
  findQuery?: string;
  findTarget?: { who: Who; name: string; playerId?: Id };
}
