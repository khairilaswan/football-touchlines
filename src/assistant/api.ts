import { invoke } from "@tauri-apps/api/core";
import type { AssistantJob, AssistantLine, AssistantPrefs, AssistantReply, MenuScreen } from "./types";

export interface SavedChatLine {
  id: number;
  mine: boolean;
  text: string;
  date: string;
  briefing?: boolean;
  ai_note?: string | null;
}

export function toSavedChatLines(lines: AssistantLine[]): SavedChatLine[] {
  return lines.map((l) => ({
    id: l.id,
    mine: l.mine,
    text: l.text,
    date: l.date,
    briefing: !!l.briefing,
    ai_note: l.ai_note ?? null,
  }));
}

export const assistantApi = {
  /** `history`: earlier lines, oldest first, as [from the player, text]. */
  say: (text: string, screens: MenuScreen[], history: [boolean, string][]) => invoke<AssistantReply>("assistant_say", { text, screens, history }),
  briefing: () => invoke<AssistantReply>("assistant_briefing"),
  /** The player said yes to a job: the game does it. */
  doJob: (job: AssistantJob, screens: MenuScreen[]) => invoke<AssistantReply>("assistant_do", { job, screens }),
  prefs: () => invoke<AssistantPrefs>("assistant_prefs"),
  setPrefs: (prefs: AssistantPrefs) => invoke<AssistantPrefs>("assistant_set_prefs", { prefs }),
  /** Load the assistant chat log saved inside the active career file. */
  log: () => invoke<SavedChatLine[]>("assistant_log"),
  /** Persist the assistant chat log inside the active career file. */
  setLog: (lines: SavedChatLine[]) => invoke<void>("assistant_set_log", { lines }),
};
