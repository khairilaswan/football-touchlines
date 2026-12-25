import { useEffect, useState } from "react";
import { diagnostics } from "./diagnostics";

/**
 * Options > Bug reports. Everything stays on this computer: the player copies
 * the report or opens the folder, and chooses what to send and where.
 */
export default function BugReportSettings() {
  const [folder, setFolder] = useState<string | null>(null);
  const [report, setReport] = useState<string | null>(null);
  const [note, setNote] = useState<string | null>(null);

  useEffect(() => {
    diagnostics.folder().then(setFolder, () => setFolder(null));
  }, []);

  const copy = async () => {
    setNote(null);
    try {
      const text = await diagnostics.report();
      setReport(text);
      try {
        await navigator.clipboard.writeText(text);
        setNote("Report copied. Paste it into your bug report, and add what you were doing when it went wrong.");
      } catch {
        setNote("Couldn't copy automatically. Select the text below and copy it.");
      }
    } catch (e) {
      setNote(`Couldn't make the report: ${String(e)}`);
    }
  };

  const open = (which: "logs" | "careers") => {
    setNote(null);
    diagnostics.openFolder(which).catch((e) => setNote(String(e)));
  };

  return (
    <>
      <section>
        <h3>Report a problem</h3>
        <p className="small muted">
          The game keeps a short log and a record of every crash on this computer. Nothing is sent anywhere. Copy the report to
          paste it into a bug report, or open the folder to attach the files yourself.
        </p>
        <div className="row tight">
          <button type="button" onClick={copy}>
            Copy report
          </button>
          <button type="button" className="secondary" onClick={() => open("logs")}>
            Open log folder
          </button>
          <button type="button" className="secondary" onClick={() => open("careers")}>
            Open saves folder
          </button>
        </div>
        {folder && <p className="small muted">Log folder: {folder}</p>}
        {note && <p className="small">{note}</p>}
        {report && (
          <textarea
            readOnly
            value={report}
            aria-label="Bug report text"
            style={{ width: "100%", minHeight: 180, fontFamily: "monospace", fontSize: 12 }}
            onFocus={(e) => e.currentTarget.select()}
          />
        )}
      </section>
    </>
  );
}
