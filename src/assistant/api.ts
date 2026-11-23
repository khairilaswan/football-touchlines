import { invoke } from "@tauri-apps/api/core";
import type { AssistantJob, AssistantPrefs, AssistantReply, MenuScreen } from "./types";

export const assistantApi = {
  /** `history`: earlier lines, oldest first, as [from the player, text]. */
  say: (text: string, screens: MenuScreen[], history: [boolean, string][]) => invoke<AssistantReply>("assistant_say", { text, screens, history }),
  briefing: () => invoke<AssistantReply>("assistant_briefing"),
  /** The player said yes to a job: the game does it. */
  doJob: (job: AssistantJob, screens: MenuScreen[]) => invoke<AssistantReply>("assistant_do", { job, screens }),
  prefs: () => invoke<AssistantPrefs>("assistant_prefs"),
  setPrefs: (prefs: AssistantPrefs) => invoke<AssistantPrefs>("assistant_set_prefs", { prefs }),
};
