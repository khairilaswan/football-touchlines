import { money } from "../api";
import type { SituationAnswer, SituationRow } from "./types";

/** The three answers to a reported problem; shared between FacilitiesPanel and SituationAlert. */
export function SituationButtons({ s, onAnswer, busy }: { s: SituationRow; onAnswer: (a: SituationAnswer) => void; busy: boolean }) {
  return (
    <div className="row tight wrap">
      <button
        className="primary"
        disabled={busy}
        onClick={() => onAnswer("fix")}
        data-tip={s.fix_to_board ? "Beyond what you can sign off: the repair goes to the next board meeting." : "Proper repair. Condition goes well up."}
      >
        {s.fix_to_board ? `Put it to the board (${money(s.fix_cost)})` : `Fix it properly (${money(s.fix_cost)})`}
      </button>
      <button className="secondary" disabled={busy} onClick={() => onAnswer("patch")} data-tip="A cheap patch. It helps a little, and it may come back.">
        Patch it up ({money(s.patch_cost)})
      </button>
      <button className="secondary" disabled={busy} onClick={() => onAnswer("leave")} data-tip="Costs nothing now. Condition drops, and whoever reported it notices.">
        Leave it
      </button>
    </div>
  );
}
