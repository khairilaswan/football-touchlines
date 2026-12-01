export type InboxKind = "message" | "decision" | "deadline";
export type InboxCategory = "board" | "staff" | "squad" | "transfers" | "scouting" | "money" | "media" | "matches" | "diary" | "other";

export interface InboxItem {
  key: string;
  kind: InboxKind;
  category: InboxCategory;
  date: string;
  due: string | null;
  days_left: number | null;
  from: string;
  subject: string;
  body: string;
  read: boolean;
  flagged: boolean;
  archived: boolean;
  urgent: boolean;
  /** Career screen (a Tab key) where it is dealt with. */
  screen: string | null;
  action: string | null;
  message_id: number | null;
}

export interface InboxView {
  today: string;
  items: InboxItem[];
  unread: number;
  decisions: number;
  deadlines: number;
  flagged: number;
  archived: number;
  categories: { category: InboxCategory; title: string; count: number }[];
}

export type InboxChange =
  | { kind: "read"; id: number; read: boolean }
  | { kind: "flag"; id: number; flagged: boolean }
  | { kind: "archive"; id: number; archived: boolean }
  | { kind: "read_all" }
  | { kind: "archive_read" }
  | { kind: "send_assistant_press" };
