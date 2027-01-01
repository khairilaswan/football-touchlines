import { useEffect, useState } from "react";
import Modal from "../ui/Modal";
import { facilitiesApi } from "./api";
import { SituationButtons } from "./SituationButtons";
import type { SituationRow } from "./types";
import "./facilities.css";

/**
 * Pops up when someone has just reported a problem with the club's
 * facilities (a new situation from today). Each one shows once.
 */
export default function SituationAlert({
  refresh,
  today,
  alertCount,
  onChange,
  onOpen,
}: {
  refresh: number;
  today: string;
  alertCount?: number;
  onChange: () => void;
  onOpen: () => void;
}) {
  const [seen, setSeen] = useState<Set<number>>(() => new Set());
  const [s, setS] = useState<SituationRow | null>(null);
  const [busy, setBusy] = useState(false);
  const [result, setResult] = useState<string | null>(null);
  const [error, setError] = useState<string | null>(null);

  useEffect(() => {
    if (alertCount === 0) return;
    facilitiesApi
      .view()
      .then((v) => {
        const fresh = v.situations.find((x) => x.date === today && !seen.has(x.id));
        if (fresh) {
          setSeen((old) => new Set(old).add(fresh.id));
          setS(fresh);
          setResult(null);
          setError(null);
        }
      })
      .catch(() => undefined);
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [refresh, today, alertCount]);

  if (!s) return null;
  const close = () => setS(null);

  return (
    <Modal title={s.title} onClose={close}>
      <p className="small muted">
        {s.from} finds you at the {s.place_title.toLowerCase()}.
      </p>
      <p>{s.text}</p>
      {result ? (
        <>
          <p className="fac-note">{result}</p>
          <div className="row end">
            <button className="primary" onClick={close}>
              OK
            </button>
          </div>
        </>
      ) : (
        <>
          <SituationButtons
            s={s}
            busy={busy}
            onAnswer={async (a) => {
              setBusy(true);
              setError(null);
              try {
                const r = await facilitiesApi.change({ kind: "answer", id: s.id, answer: a });
                setResult(r.message);
                onChange();
              } catch (e) {
                setError(String(e));
              } finally {
                setBusy(false);
              }
            }}
          />
          {error && <p className="error small">{error}</p>}
          <div className="row end">
            <button
              className="link small"
              onClick={() => {
                close();
                onOpen();
              }}
            >
              Decide later (Facilities)
            </button>
          </div>
        </>
      )}
    </Modal>
  );
}
