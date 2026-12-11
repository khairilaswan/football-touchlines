import { useEffect, useState } from "react";
import { api } from "../../api";
import { ClubLink } from "../../ui/GameNav";
import type { LastMatchState, PlayedMatch, SavedMatch, SavedMatchInfo } from "../../types";

/**
 * Matches > Saved matches: matches kept in full, to watch again in 2D with
 * the events, offside replays, stats and ratings.
 */
export default function SavedMatchesPanel({
  refresh,
  onWatch,
  onWatchLast,
}: {
  refresh: number;
  onWatch: (m: SavedMatch) => void;
  onWatchLast?: (played: PlayedMatch) => void;
}) {
  const [list, setList] = useState<SavedMatchInfo[] | null>(null);
  const [last, setLast] = useState<LastMatchState | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [busy, setBusy] = useState<string | null>(null);
  const [editing, setEditing] = useState<{ id: string; title: string } | null>(
    null,
  );
  const [confirm, setConfirm] = useState<string | null>(null);

  const load = () => {
    api
      .savedMatches()
      .then(setList)
      .catch((e) => setError(String(e)));
    api
      .savedMatchState()
      .then(setLast)
      .catch(() => setLast(null));
  };
  useEffect(load, [refresh]);

  const run = (key: string, f: () => Promise<unknown>) => {
    setBusy(key);
    setError(null);
    f()
      .then(load)
      .catch((e) => setError(String(e)))
      .finally(() => setBusy(null));
  };

  const watch = (id: string) => {
    setBusy(id);
    api
      .savedMatchOpen(id)
      .then(onWatch)
      .catch((e) => setError(String(e)))
      .finally(() => setBusy(null));
  };

  const watchLast = () => {
    if (!onWatchLast) return;
    setBusy("last");
    setError(null);
    api
      .lastMatch()
      .then((played) => {
        if (!played || !played.outcome.replay) {
          setError("No full 2D recording is available for the last match.");
          return;
        }
        onWatchLast(played);
      })
      .catch((e) => setError(String(e)))
      .finally(() => setBusy(null));
  };

  const mb = (b: number) =>
    b > 1e6
      ? `${(b / 1e6).toFixed(1)} MB`
      : `${Math.max(1, Math.round(b / 1e3))} KB`;

  return (
    <div className="panel saved-matches">
      <div className="page-head">
        <h2>Saved matches</h2>
        <p className="muted">
          Matches you kept in full. Watch the whole match again in 2D, with the
          events, every offside shown with its line, the stats and the ratings.
        </p>
      </div>
      {error && <p className="negative">{error}</p>}
      {last?.can_save && (
        <div className="card row wrap">
          <span>
            {last.saved
              ? "Your last match is ready to replay in full."
              : "Your last match is buffered in full and not saved yet."}
          </span>
          <div className="row tight">
            {onWatchLast && (
              <button
                type="button"
                disabled={busy === "last"}
                onClick={watchLast}
              >
                {busy === "last" ? "Opening…" : "Watch last match"}
              </button>
            )}
            {!last.saved && (
              <button
                type="button"
                className={onWatchLast ? "secondary" : undefined}
                disabled={busy === "save"}
                onClick={() => run("save", () => api.savedMatchSave())}
              >
                {busy === "save" ? "Saving…" : "Save last match"}
              </button>
            )}
          </div>
        </div>
      )}
      {list === null ? (
        <p className="muted">Loading…</p>
      ) : list.length === 0 ? (
        <p className="muted">
          No saved matches yet. Use "Save full match" on the full-time screen to
          keep one.
        </p>
      ) : (
        <table>
          <thead>
            <tr>
              <th>Match</th>
              <th>Score</th>
              <th>Competition</th>
              <th>Date</th>
              <th className="num">Size</th>
              <th></th>
            </tr>
          </thead>
          <tbody>
            {list.map((m) => (
              <tr key={m.id}>
                <td>
                  {editing?.id === m.id ? (
                    <form
                      className="row"
                      onSubmit={(e) => {
                        e.preventDefault();
                        const t = editing.title;
                        setEditing(null);
                        run(m.id, () => api.savedMatchRename(m.id, t));
                      }}
                    >
                      <input
                        autoFocus
                        value={editing.title}
                        maxLength={80}
                        onChange={(e) =>
                          setEditing({ id: m.id, title: e.target.value })
                        }
                      />
                      <button className="small">Save</button>
                      <button
                        type="button"
                        className="secondary small"
                        onClick={() => setEditing(null)}
                      >
                        Cancel
                      </button>
                    </form>
                  ) : (
                    <>
                      <strong>{m.title}</strong>
                      <div className="muted small">
                        <ClubLink id={m.home_id} name={m.home} /> v{" "}
                        <ClubLink id={m.away_id} name={m.away} />
                      </div>
                    </>
                  )}
                </td>
                <td className="strong">
                  {m.home_goals}–{m.away_goals}
                </td>
                <td>
                  {m.competition}
                  {m.round && <span className="muted small"> · {m.round}</span>}
                </td>
                <td>{m.date}</td>
                <td className="num muted">{mb(m.bytes)}</td>
                <td className="row end">
                  <button
                    className="small"
                    disabled={!m.has_replay || busy === m.id}
                    onClick={() => watch(m.id)}
                    data-tip={
                      m.has_replay
                        ? "Watch the whole match again"
                        : "This match has no recording"
                    }
                  >
                    {busy === m.id ? "Opening…" : "Watch"}
                  </button>
                  <button
                    className="secondary small"
                    onClick={() => setEditing({ id: m.id, title: m.title })}
                  >
                    Rename
                  </button>
                  {confirm === m.id ? (
                    <>
                      <button
                        className="danger small"
                        onClick={() => (
                          setConfirm(null),
                          run(m.id, () => api.savedMatchDelete(m.id))
                        )}
                      >
                        Delete for good
                      </button>
                      <button
                        className="secondary small"
                        onClick={() => setConfirm(null)}
                      >
                        Keep
                      </button>
                    </>
                  ) : (
                    <button
                      className="secondary small"
                      onClick={() => setConfirm(m.id)}
                    >
                      Delete
                    </button>
                  )}
                </td>
              </tr>
            ))}
          </tbody>
        </table>
      )}
    </div>
  );
}
