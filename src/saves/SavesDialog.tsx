import { useEffect, useState } from "react";
import { api, niceDate } from "../api";
import Modal from "../ui/Modal";
import type { CareerBootstrap, Loaded } from "../types";
import { ago, savesApi } from "./api";
import type { SaveSettings, SlotInfo, SlotsView } from "./types";
import "./saves.css";

const INTERVALS: [number, string][] = [
  [0, "After every Continue and match"],
  [1, "Every game day"],
  [7, "Every week"],
  [14, "Every two weeks"],
  [30, "Every month"],
];

/** Save slots for the running career, and the autosave options. */
export default function SavesDialog({
  onClose,
  onLoaded,
  gameDate,
}: {
  onClose: () => void;
  onLoaded: (l: Loaded, bootstrap?: CareerBootstrap | null) => void;
  gameDate: string;
}) {
  const [view, setView] = useState<SlotsView | null>(null);
  const [label, setLabel] = useState("");
  const [error, setError] = useState<string | null>(null);
  const [busy, setBusy] = useState(false);
  const [note, setNote] = useState<string | null>(null);
  /** A slot whose button was pressed once and waits for a second press. */
  const [confirm, setConfirm] = useState<{ path: string; what: "load" | "delete" | "over" } | null>(null);

  useEffect(() => {
    savesApi
      .slots()
      .then(setView)
      .catch((e) => setError(String(e)));
  }, []);

  async function run(task: () => Promise<SlotsView | void>, done?: string) {
    setBusy(true);
    setError(null);
    setNote(null);
    try {
      const v = await task();
      if (v) setView(v);
      if (done) setNote(done);
    } catch (e) {
      setError(String(e));
    } finally {
      setBusy(false);
      setConfirm(null);
    }
  }

  const twice = (s: SlotInfo, what: "load" | "delete" | "over", act: () => void) => {
    if (confirm?.path === s.path && confirm.what === what) act();
    else setConfirm({ path: s.path, what });
  };
  const asking = (s: SlotInfo, what: "load" | "delete" | "over") => confirm?.path === s.path && confirm.what === what;

  const setSettings = (s: SaveSettings) => run(() => savesApi.settings(s));

  const current = view?.slots.find((s) => s.current);
  return (
    <Modal title="Saved games" onClose={onClose} size="wide">
      <p className="muted small">
        Pressing Save (Ctrl+S) writes the slot you are playing{current ? `: ${current.label}` : ""}. Autosaves go into their own slots, so a save you made by hand is never
        written over by one.
      </p>
      <div className="save-new">
        <input
          placeholder={`New slot name, for example "Before the derby"`}
          value={label}
          maxLength={40}
          onChange={(e) => setLabel(e.target.value)}
          onKeyDown={(e) => e.key === "Enter" && !busy && run(() => savesApi.saveTo(label || `Saved ${niceDate(gameDate, false)}`, null).then((v) => (setLabel(""), v)), "Saved to a new slot. You are now playing from it.")}
          aria-label="New slot name"
        />
        <button disabled={busy} onClick={() => run(() => savesApi.saveTo(label || `Saved ${niceDate(gameDate, false)}`, null).then((v) => (setLabel(""), v)), "Saved to a new slot. You are now playing from it.")}>
          Save as new slot
        </button>
      </div>
      {!view ? (
        <p className="muted">{error ?? "Loading…"}</p>
      ) : (
        <ul className="save-list">
          {view.slots.map((s) => (
            <li key={s.path} className={s.current ? "current" : ""}>
              <span className="save-what">
                <strong>
                  {s.label}
                  {s.current && <span className="tag good">Playing</span>}
                  {s.auto && <span className="tag">Autosave</span>}
                  {s.main && <span className="tag">Main</span>}
                </strong>
                <small className="muted">
                  {s.date ? `Game date ${niceDate(s.date, false)}` : "Game date not recorded"} · saved {ago(s.saved_at)}
                </small>
              </span>
              {!s.current && (
                <button
                  className={asking(s, "load") ? "" : "secondary"}
                  disabled={busy}
                  onClick={() =>
                    twice(s, "load", () =>
                      run(async () => {
                        const loaded = await api.loadSave(s.path);
                        const bootstrap = loaded.career ? await api.careerBootstrap().catch(() => null) : null;
                        onLoaded(loaded, bootstrap);
                      }),
                    )
                  }
                >
                  {asking(s, "load") ? "Load: lose unsaved progress?" : "Load"}
                </button>
              )}
              <button
                className="secondary"
                disabled={busy}
                data-tip={s.auto ? "Saves to a new named slot instead, so the autosave rotation cannot write over it" : "Write the game as it is now into this slot"}
                onClick={() =>
                  s.current
                    ? run(() => savesApi.saveTo(s.label, s.path), "Saved.")
                    : twice(s, "over", () => run(() => savesApi.saveTo(s.auto ? `Saved ${niceDate(gameDate, false)}` : s.label, s.path), "Saved. You are now playing from that slot."))
                }
              >
                {s.current ? "Save" : asking(s, "over") ? "Write over it?" : "Save here"}
              </button>
              {!s.current && !s.main && (
                <button className="secondary" disabled={busy} onClick={() => twice(s, "delete", () => run(() => savesApi.remove(s.path), "Slot deleted."))}>
                  {asking(s, "delete") ? "Delete for good?" : "Delete"}
                </button>
              )}
            </li>
          ))}
        </ul>
      )}
      {note && <p className="small">{note}</p>}
      {error && <p className="error small">{error}</p>}
      {view && (
        <section>
          <h3>Autosave</h3>
          <div className="save-auto">
            <label>
              <input type="checkbox" checked={view.settings.enabled} onChange={(e) => setSettings({ ...view.settings, enabled: e.target.checked })} />
              Autosave
            </label>
            <label>
              How often
              <select disabled={!view.settings.enabled} value={view.settings.every_days} onChange={(e) => setSettings({ ...view.settings, every_days: Number(e.target.value) })}>
                {INTERVALS.map(([d, t]) => (
                  <option key={d} value={d}>
                    {t}
                  </option>
                ))}
                {!INTERVALS.some(([d]) => d === view.settings.every_days) && <option value={view.settings.every_days}>Every {view.settings.every_days} days</option>}
              </select>
            </label>
            <label>
              Keep
              <select disabled={!view.settings.enabled} value={view.settings.keep} onChange={(e) => setSettings({ ...view.settings, keep: Number(e.target.value) })}>
                {[1, 2, 3, 5, 10].map((n) => (
                  <option key={n} value={n}>
                    {n} {n === 1 ? "autosave" : "autosaves"}
                  </option>
                ))}
              </select>
            </label>
          </div>
          <p className="muted small">The game also autosaves when you close the window, even with autosave off.</p>
        </section>
      )}
    </Modal>
  );
}
