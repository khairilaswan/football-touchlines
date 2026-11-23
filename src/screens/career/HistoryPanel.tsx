import { useEffect, useState } from "react";
import { api, ordinal } from "../../api";
import type { HistoryView } from "../../types";

export default function HistoryPanel({ refresh }: { refresh: number }) {
  const [rows, setRows] = useState<HistoryView[]>([]);
  useEffect(() => {
    api.history().then(setRows);
  }, [refresh]);
  return (
    <>
      <header className="page-head">
        <h1>History</h1>
      </header>
      {rows.length === 0 && <p className="muted">Finished seasons appear here.</p>}
      {rows.map((h) => (
        <section key={h.year} className="card history">
          <h2>
            {h.year}/{String((h.year + 1) % 100).padStart(2, "0")}: {ordinal(h.position)} in {h.competition}
          </h2>
          <div className="two-col">
            <dl>
              {h.champions.map(([comp, club]) => (
                <div key={comp} className="pair">
                  <dt>{comp}</dt>
                  <dd>{club}</dd>
                </div>
              ))}
            </dl>
            <dl>
              {h.cup_winners.map(([comp, club]) => (
                <div key={comp} className="pair">
                  <dt>{comp}</dt>
                  <dd>{club}</dd>
                </div>
              ))}
            </dl>
          </div>
        </section>
      ))}
    </>
  );
}
