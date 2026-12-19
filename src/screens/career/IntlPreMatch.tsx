import { useEffect, useState } from "react";
import { api } from "../../api";
import type { MatchDetails } from "../../types";

/**
 * Before a match of the national team the player coaches: who, where and
 * what for, who is missing, and the choice to play it (watching the
 * replay or straight to the result) or to change the squad and tactic.
 */
export default function IntlPreMatch({
  fixture,
  busy,
  onPlay,
  onSquad,
  onClose,
}: {
  fixture: number;
  busy: string | null;
  onPlay: (watch: boolean) => void;
  onSquad: () => void;
  onClose: () => void;
}) {
  const [d, setD] = useState<MatchDetails | null>(null);
  const [error, setError] = useState("");
  useEffect(() => {
    api.intlMatchDetails(fixture).then(setD, (e) => setError(String(e)));
  }, [fixture]);
  const f = d?.fixture;
  const absent = d ? [...d.absent[0], ...d.absent[1]] : [];
  return (
    <div className="modal-backdrop">
      <div className="modal">
        <h2>{f ? `${f.home} v ${f.away}` : "International match day"}</h2>
        {error && <p className="error">{error}</p>}
        {d && (
          <>
            <p>
              <strong>{d.competition}</strong>
              {f?.round_name ? ` · ${f.round_name}` : ""}
            </p>
            <p className="muted">
              {d.day}
              {d.kickoff ? `, ${d.kickoff}` : ""} · {d.venue}
            </p>
            {absent.length > 0 && (
              <p className="small">
                Missing: {absent.map((a) => `${a.name} (${a.reason})`).join("; ")}
              </p>
            )}
          </>
        )}
        <p className="small muted">
          Your national team plays the tactic set on the International page, with the best eleven of your squad on the day.
          Your assistant makes the substitutions.
        </p>
        <div className="row end">
          <button className="secondary" disabled={busy !== null} onClick={onClose}>
            Not yet
          </button>
          <button className="secondary" disabled={busy !== null} onClick={onSquad}>
            Squad and tactic
          </button>
          <button className="secondary" disabled={busy !== null} onClick={() => onPlay(false)}>
            Play (result only)
          </button>
          <button disabled={busy !== null} onClick={() => onPlay(true)}>
            Play and watch
          </button>
        </div>
      </div>
    </div>
  );
}
