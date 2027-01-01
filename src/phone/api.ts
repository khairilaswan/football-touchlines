import { invoke } from "@tauri-apps/api/core";
import type { Id, Who } from "../types";
import type { Subject } from "../comms/types";
import type {
  AskContactResult,
  CallAttemptResult,
  CallRecord,
  ContactCheck,
  CreateGroupResult,
  PhoneBadge,
  PhoneIntent,
  PhoneView,
  SendKickChatResult,
  ThreadView,
  WorldTarget,
} from "./types";

export const phoneApi = {
  badge: () => invoke<PhoneBadge>("phone_badge"),
  view: () => invoke<PhoneView>("phone_view"),
  openDm: (who: Who) => invoke<ThreadView>("phone_open_dm", { who }),
  sendKickchat: (threadId: string, text: string, subject: Subject | null = null) =>
    invoke<SendKickChatResult>("phone_send_kickchat", { threadId, text, subject }),
  markRead: (threadId: string) => invoke<void>("phone_mark_read", { threadId }),
  markCallsRead: () => invoke<void>("phone_mark_calls_read"),
  setSilent: (silent: boolean) => invoke<void>("phone_set_silent", { silent }),
  placeCall: (who: Who, subject: Subject, urgent: boolean) =>
    invoke<CallAttemptResult>("phone_place_call", { who, subject, urgent }),
  answerIncoming: () => invoke<CallAttemptResult>("phone_answer_incoming"),
  declineIncoming: (quickText: string | null = null) =>
    invoke<CallRecord>("phone_decline_incoming", { quickText }),
  createGroup: (title: string, topic: string, invitees: Who[]) =>
    invoke<CreateGroupResult>("phone_create_group", { title, topic, invitees }),
  respondGroupInvite: (inviteId: number, accept: boolean) =>
    invoke<ThreadView | null>("phone_respond_group_invite", { inviteId, accept }),
  searchTargets: (query: string) => invoke<WorldTarget[]>("phone_search_targets", { query }),
  askContact: (via: Who, target: Who, targetPlayer: Id | null = null) =>
    invoke<AskContactResult>("phone_ask_contact", { via, target, targetPlayer }),
  saveContactCard: (threadId: string, msgId: number) =>
    invoke<unknown>("phone_save_contact_card", { threadId, msgId }),
  bookMeeting: (who: Who, subject: Subject, threadId: string | null = null, msgId: number | null = null) =>
    invoke<string>("phone_book_meeting", { who, subject, threadId, msgId }),
  checkContact: (who: Who, targetPlayer: Id | null = null) =>
    invoke<ContactCheck>("phone_check_contact", { who, targetPlayer }),
};

// Lightweight event bus so any screen (PlayerProfile, Home, Comms, etc.) can slide up the Phone to a specific app/contact/discovery target.
type Listener = (intent: PhoneIntent) => void;
const listeners = new Set<Listener>();

export function openPhone(intent: PhoneIntent = {}) {
  for (const fn of listeners) fn(intent);
}

export function subscribePhoneOpen(fn: Listener): () => void {
  listeners.add(fn);
  return () => listeners.delete(fn);
}

export function formatClock(minute: number): string {
  const h = Math.floor(minute / 60) % 24;
  const m = minute % 60;
  return `${String(h).padStart(2, "0")}:${String(m).padStart(2, "0")}`;
}
