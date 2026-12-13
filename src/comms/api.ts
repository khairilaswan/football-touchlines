import { invoke } from "@tauri-apps/api/core";
import type { Id, TalkKind, TalkView, Who } from "../types";
import type { Action, ActionDone, CommsView, Mention, MentionKind, Message, Method, NegResult, NpcCard, Opening, Package, Place, Preview, Sent, Subject } from "./types";

export const commsApi = {
  personCard: (who: Who) => invoke<NpcCard>("person_card", { who }),
  view: () => invoke<CommsView>("comms_view"),
  preview: (who: Who, method: Method, subject: Subject, urgent: boolean) => invoke<Preview>("comms_preview", { who, method, subject, urgent }),
  send: (message: Message) => invoke<Sent>("comms_send", { message }),
  declineRequest: (id: number) => invoke<void>("request_decline", { id }),
  mentions: (query: string, kinds?: MentionKind[]) => invoke<Mention[]>("mention_search", { query, kinds: kinds && kinds.length ? kinds : null }),
  open: (kind: TalkKind, opening: Opening | null) => invoke<TalkView>("talk_start", { kind, opening }),
  act: (id: number, action: Action) => invoke<ActionDone>("talk_action", { id, action }),
  negOpen: (player: Id, conv: number | null) => invoke<NegResult>("negotiation_open", { player, conv }),
  negGet: (id: number) => invoke<NegResult>("negotiation_get", { id }),
  negDraft: (id: number, pkg: Package) => invoke<NegResult>("negotiation_draft", { id, package: pkg }),
  negSend: (id: number, pkg: Package) => invoke<NegResult>("negotiation_send", { id, package: pkg }),
  negSign: (id: number) => invoke<NegResult>("negotiation_sign", { id }),
  negWithdraw: (id: number) => invoke<NegResult>("negotiation_withdraw", { id }),
};

export const PLACE_LABEL: Record<Place, string> = {
  office: "Office",
  training_ground: "Training ground",
  stadium: "Stadium",
  town: "In town",
  away: "Away from the club",
};

export const METHOD_LABEL: Record<Method, string> = {
  face_to_face: "Face to face",
  phone: "Telephone",
  kick_chat: "KickChat",
  team_meeting: "Team meeting",
  intermediary: "Through someone else",
  social_media: "Social media",
  media: "Through the press",
};

export const SUBJECT_LABEL: Record<Subject, string> = {
  general: "A general chat",
  tactics: "Tactics",
  performance: "Performances",
  training: "Training",
  contract: "Contract",
  transfer: "Transfers",
  scouting: "Scouting",
  discipline: "Discipline",
  leave: "Time off",
  celebration: "Congratulations or birthday",
  welfare: "Recovery and welfare",
};

export const whoKey = (w: Who) => (w.kind === "user" ? "user" : `${w.kind}:${w.id}`);
