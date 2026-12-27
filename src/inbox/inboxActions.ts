import { api } from "../api";
import { dutiesApi } from "../duties/api";
import { facilitiesApi } from "../facilities/api";
import { inboxApi } from "./api";
import type { EmailInlineActionCommand } from "./types";

export interface InlineActionOutcome {
  message: string;
}

/**
 * Executes a Phase 3 inline email decision directly against the career backend
 * without requiring the manager to leave the inbox.
 */
export async function executeInlineEmailAction(
  command: EmailInlineActionCommand,
): Promise<InlineActionOutcome> {
  switch (command.kind) {
    case "answer_bid": {
      await api.answerBid(command.dealId, command.answer, null);
      return {
        message: command.answer === "accept" ? "Transfer bid accepted." : "Transfer bid rejected.",
      };
    }
    case "accept_counter": {
      await api.acceptCounter(command.dealId);
      return { message: "Counter-offer accepted — moving to personal terms." };
    }
    case "withdraw_deal": {
      await api.withdrawDeal(command.dealId);
      return { message: "Withdrew from transfer negotiations." };
    }
    case "duty_decision": {
      const res = await dutiesApi.change({
        kind: command.approve ? "approve" : "decline",
        id: command.proposalId,
      });
      return {
        message: res.message || (command.approve ? "Staff proposal approved." : "Staff proposal declined."),
      };
    }
    case "sponsor_decision": {
      const res = await api.commercialAction({
        kind: command.accept ? "accept" : "reject",
        offer_id: command.offerId,
      });
      return {
        message: res.message || (command.accept ? "Sponsor offer signed." : "Sponsor offer declined."),
      };
    }
    case "facility_answer": {
      const res = await facilitiesApi.change({
        kind: "answer",
        id: command.situationId,
        answer: command.answer,
      });
      const fallback =
        command.answer === "fix"
          ? "Full repair work authorised."
          : command.answer === "patch"
            ? "Temporary patch approved."
            : "Left as-is for now.";
      return { message: res.message || fallback };
    }
    case "send_assistant_press": {
      await inboxApi.change({ kind: "send_assistant_press" });
      return { message: "Assistant manager sent to handle the press conference." };
    }
    case "toggle_training_emails": {
      const current = await api.trainingView();
      const prefs = current.email_prefs ?? { first_team: true, u21: true, u18: true };
      const next = { ...prefs, [command.squad]: !prefs[command.squad] };
      await api.trainingChange({ kind: "email_prefs", prefs: next });
      const squadLabel = command.squad === "first_team" ? "First Team" : command.squad === "u21" ? "U21s" : "U18s";
      return {
        message: next[command.squad]
          ? `Weekly training review emails enabled for ${squadLabel}.`
          : `Weekly training review emails muted for ${squadLabel}.`,
      };
    }
  }
}
