import type { Id, TalkKind, Who } from "../types";

/** Something the interface does for the assistant (career/assistant.rs). */
export type AssistantAction =
  | { kind: "open"; screen: string }
  | { kind: "options" }
  | { kind: "save" }
  | { kind: "continue" }
  | { kind: "talk"; talk: TalkKind }
  | { kind: "contact"; who: Who; name: string }
  | { kind: "player"; id: Id }
  | { kind: "club"; id: Id }
  | { kind: "ask"; text: string }
  /** The player said yes: the game does the job. */
  | { kind: "do"; job: AssistantJob }
  /** The player said no to a job. */
  | { kind: "dismiss" };

/** A job the assistant does once the player says yes (career/assistant_do.rs). */
export type AssistantJob =
  | { job: "friendly"; opponent: Id; date: string; home: boolean }
  | { job: "cancel_friendly"; fixture: number }
  | { job: "shortlist"; player: Id; add: boolean }
  | { job: "reschedule"; entry: number; date: string; slot: string | null }
  | { job: "cancel_meeting"; entry: number }
  | { job: "run"; command: string };

export type AssistantPersona = "secretary" | "assistant_manager" | "analyst";
export type AssistantLight = "auto" | "on" | "off";

/** The player's assistant settings (kept in the save). */
export interface AssistantPrefs {
  persona: AssistantPersona;
  /** The language replies are written in; empty = English. */
  language: string;
  /** Things the player asked the assistant to remember. */
  notes: string[];
  light: AssistantLight;
  /** Whether light mode is on right now (Auto follows the PC). */
  light_now?: boolean;
}

export interface AssistantButton {
  label: string;
  action: AssistantAction;
}

export type AssistantIntent =
  | "help"
  | "open"
  | "save"
  | "continue"
  | "news"
  | "inbox"
  | "agenda"
  | "travel"
  | "remind"
  | "contact"
  | "lookup"
  | "status"
  | "refused"
  | "chat"
  | "confirm"
  | "unknown";

export interface AssistantRedirect {
  topic: string;
  who: Who | null;
  name: string;
  role: string;
}

export interface AssistantReply {
  intent: AssistantIntent;
  text: string;
  run: AssistantAction[];
  buttons: AssistantButton[];
  redirect: AssistantRedirect | null;
  changed: boolean;
  /** "ai" when the language model answered, "classic" for the game's own rules. */
  voice?: "ai" | "classic";
  /** Why the classic reply was used although AI is on. */
  ai_note?: string | null;
}

/** One line in the assistant panel. */
export interface AssistantLine {
  id: number;
  mine: boolean;
  text: string;
  date: string;
  buttons?: AssistantButton[];
  redirect?: AssistantRedirect | null;
  ai_note?: string | null;
  briefing?: boolean;
}

/** One screen on the career menu, as the assistant learns it: every menu
 * entry is sent with each request, so new pages are known automatically. */
export interface MenuScreen {
  key: string;
  label: string;
  tip: string;
  /** Where it sits on the menu: "Squad", or "Squad > More" for a rarer screen in the Simple menu. */
  group?: string;
}
