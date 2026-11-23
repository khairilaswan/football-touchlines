import { useEffect, useRef, useState } from "react";
import { api, money, niceDate, ordinal } from "../api";
import Crest from "../components/Crest";
import type { SaveInfo } from "../types";
import Icon from "../ui/icons";
import Modal from "../ui/Modal";
import { ago, savesApi } from "./api";
import type { SavePreview, SlotInfo } from "./types";
import "./load-game.css";

/** Old saves without sidecars still get a readable club name. */
function title(save: SaveInfo) {
  const club = save.slots.find((slot) => slot.main)?.club || save.slots.find((slot) => slot.club)?.club;
  if (club) return club;
  const match = save.kind === "career" ? /^(.*)-(\d+)-(\d+)$/.exec(save.name) : null;
  return match ? match[1].split("-").filter(Boolean).map((word) => word[0].toUpperCase() + word.slice(1)).join(" ") : save.name;
}

function newest(save: SaveInfo) {
  return Math.max(save.saved_at, ...save.slots.map((slot) => slot.saved_at));
}

function timestamp(seconds: number) {
  return seconds ? new Date(seconds * 1000).toLocaleString(undefined, { dateStyle: "medium", timeStyle: "short" }) : "Not recorded";
}

function fileSize(bytes: number) {
  return bytes < 1024 * 1024 ? `${Math.max(1, Math.round(bytes / 1024))} KB` : `${(bytes / (1024 * 1024)).toFixed(1)} MB`;
}

type DeleteTarget = { path: string; name: string; career: boolean; slots: number };

function DeleteDialog({ target, busy, error, onCancel, onConfirm }: {
  target: DeleteTarget; busy: boolean; error: string | null; onCancel: () => void; onConfirm: () => void;
}) {
  const content = useRef<HTMLDivElement>(null);
  const cancel = useRef<HTMLButtonElement>(null);
  useEffect(() => {
    const previous = document.activeElement as HTMLElement | null;
    cancel.current?.focus();
    return () => previous?.focus();
  }, []);
  return (
    <Modal title={target.career ? "Delete this career?" : "Delete this saved game?"} onClose={() => { if (!busy) onCancel(); }}>
      <div ref={content} className="load-delete-dialog" onKeyDown={(event) => {
        if (event.key !== "Tab") return;
        const buttons = Array.from(content.current?.querySelectorAll<HTMLButtonElement>("button:not(:disabled)") ?? []);
        const first = buttons[0];
        const last = buttons[buttons.length - 1];
        if (!first) { event.preventDefault(); return; }
        if (event.shiftKey && document.activeElement === first) { event.preventDefault(); last.focus(); }
        if (!event.shiftKey && document.activeElement === last) { event.preventDefault(); first.focus(); }
      }}>
        <p><strong>{target.name}</strong></p>
        <p className="muted">{target.career
          ? `This will permanently delete the main save${target.slots ? ` and ${target.slots} other ${target.slots === 1 ? "save" : "saves"}, including named saves and autosaves` : ""} for this career.`
          : "This will permanently delete this save file. Other saves will be kept."} This cannot be undone.</p>
        {error && <p className="error" role="alert">{error}</p>}
        <div className="load-dialog-actions">
          <button ref={cancel} className="secondary" disabled={busy} onClick={onCancel}>Cancel</button>
          <button className="load-danger-fill" disabled={busy} onClick={onConfirm}>{busy ? "Deleting…" : target.career ? "Delete career" : "Delete save"}</button>
        </div>
      </div>
    </Modal>
  );
}

export default function LoadGameScreen({ saves, busy, error, onBack, onLoad, onSavesChanged }: {
  saves: SaveInfo[]; busy: boolean; error: string | null;
  onBack: () => void; onLoad: (path: string) => void; onSavesChanged: (saves: SaveInfo[]) => void;
}) {
  const [query, setQuery] = useState("");
  const [filter, setFilter] = useState("all");
  const [sort, setSort] = useState("recent");
  const [selection, setSelection] = useState<{ game: string; slot: string } | null>(null);
  const [preview, setPreview] = useState<{ path: string; data?: SavePreview; error?: string } | null>(null);
  const [deleting, setDeleting] = useState(false);
  const [target, setTarget] = useState<DeleteTarget | null>(null);
  const [deleteError, setDeleteError] = useState<string | null>(null);
  const [notice, setNotice] = useState("");
  const [refreshing, setRefreshing] = useState(false);
  const [refreshError, setRefreshError] = useState<string | null>(null);
  const locked = busy || deleting || refreshing;

  const latest = saves.flatMap((save) => save.slots)
    .reduce<SlotInfo | null>((best, slot) => !best || slot.saved_at > best.saved_at ? slot : best, null);
  const visible = saves.filter((save) => (filter === "all" || save.kind === filter)
    && `${title(save)} ${save.name} ${save.slots.map((slot) => `${slot.label} ${slot.seat}`).join(" ")}`.toLowerCase().includes(query.trim().toLowerCase()))
    .sort((a, b) => sort === "name" ? title(a).localeCompare(title(b)) : newest(b) - newest(a) || title(a).localeCompare(title(b)));
  const selected = visible.find((save) => save.path === selection?.game) ?? visible[0];
  const selectedSlot = selected?.slots.find((slot) => slot.path === selection?.slot)
    ?? selected?.slots.find((slot) => slot.main) ?? selected?.slots[0];
  const path = selectedSlot?.path ?? selected?.path;

  useEffect(() => {
    if (!path) return;
    let active = true;
    setPreview({ path });
    savesApi.preview(path).then(
      (data) => { if (active) setPreview({ path, data }); },
      (reason) => { if (active) setPreview({ path, error: String(reason) }); },
    );
    return () => { active = false; };
  }, [path]);

  const snapshot = preview?.path === path ? preview.data : undefined;
  const previewError = preview?.path === path ? preview.error : undefined;
  const career = snapshot?.snapshot.career;
  const world = snapshot?.snapshot.summary;
  const savedAt = selectedSlot?.saved_at || snapshot?.saved_at || selected?.saved_at || 0;

  function askDelete(file: string, name: string, wholeCareer = false) {
    setDeleteError(null);
    setTarget({ path: file, name, career: wholeCareer, slots: wholeCareer ? (saves.find((save) => save.path === file)?.slots.filter((slot) => !slot.main).length ?? 0) : 0 });
  }

  async function remove() {
    if (!target || locked) return;
    setDeleting(true);
    setDeleteError(null);
    try {
      const remaining = await savesApi.deleteSave(target.path);
      onSavesChanged(remaining);
      setNotice(`${target.name} deleted.`);
      setTarget(null);
    } catch (reason) {
      setDeleteError(String(reason));
    } finally {
      setDeleting(false);
    }
  }

  async function refresh() {
    setRefreshing(true);
    setRefreshError(null);
    try { onSavesChanged(await api.listSaves()); }
    catch (reason) { setRefreshError(String(reason)); }
    finally { setRefreshing(false); }
  }

  return (
    <main className="load-screen">
      <header className="load-page-head">
        <button className="secondary load-back" disabled={locked} onClick={onBack}>← Back</button>
        <div><span className="load-eyebrow">Your football stories</span><h1>Load game</h1><p className="muted">Pick a saved game to preview your career and continue where you left off.</p></div>
        <span className="load-count">{saves.length} saved {saves.length === 1 ? "game" : "games"}</span>
      </header>

      {latest && <section className="load-continue" aria-label="Most recent save">
        <span className="load-continue-icon"><Icon name="history" size={24} /></span>
        <div><span className="load-eyebrow">Jump back in</span><strong>{latest.club || "Your latest career"}</strong><span className="muted small">{latest.label}{latest.date && ` · ${niceDate(latest.date)}`} · Saved {ago(latest.saved_at) || "at an unknown time"}</span></div>
        <button disabled={locked} onClick={() => onLoad(latest.path)}>{busy ? "Loading…" : "Continue latest"}<span aria-hidden="true"> →</span></button>
      </section>}

      {(error || refreshError) && <p className="error load-message" role="alert">{error || refreshError}</p>}
      {notice && <p className="load-message" role="status">{notice}</p>}

      <div className="load-workspace">
        <section className="load-library" aria-labelledby="save-library-heading">
          <div className="load-section-head"><h2 id="save-library-heading">Saved games</h2><button className="secondary small" disabled={locked} onClick={refresh}>{refreshing ? "Refreshing…" : "Refresh"}</button></div>
          <div className="load-tools">
            <input type="search" aria-label="Search saved games" placeholder="Search club or saved game…" value={query} onChange={(event) => setQuery(event.target.value)} disabled={locked} />
            <div><select aria-label="Save type" value={filter} onChange={(event) => setFilter(event.target.value)} disabled={locked}><option value="all">All games</option><option value="career">Careers</option><option value="world">Worlds</option></select>
              <select aria-label="Sort saved games" value={sort} onChange={(event) => setSort(event.target.value)} disabled={locked}><option value="recent">Recently saved</option><option value="name">Club name A–Z</option></select></div>
          </div>
          <p className="load-results muted small">{visible.length} {visible.length === 1 ? "game" : "games"}{query || filter !== "all" ? ` of ${saves.length}` : ""} · Select to preview</p>
          <ul className="load-game-list" aria-label="Saved games">
            {visible.map((save) => {
              const main = save.slots.find((slot) => slot.main) ?? save.slots[0];
              const active = selected?.path === save.path;
              return <li key={save.path} className={active ? "is-selected" : ""}>
                <button className="load-game-select" disabled={locked} aria-pressed={active} onClick={() => setSelection({ game: save.path, slot: save.path })}>
                  <span className="load-game-mark"><Icon name={save.kind === "career" ? "club" : "tactics"} size={22} /></span>
                  <span className="load-game-copy"><strong>{title(save)}</strong><span className="muted small">{main?.seat || (save.kind === "career" ? "Career" : "World exploration")}{main?.date && ` · ${niceDate(main.date)}`}</span><span className="load-game-meta muted small">{newest(save) ? `Saved ${ago(newest(save))}` : "Save date unavailable"}<span>·</span>{save.slots.length || 1} {save.slots.length === 1 || !save.slots.length ? "save" : "saves"}</span></span>
                  <span className="load-game-arrow" aria-hidden="true">›</span>
                </button>
                <button className="load-delete secondary small" aria-label={`Delete ${title(save)}${save.kind === "career" ? " career" : " world"}`} disabled={locked} onClick={() => askDelete(save.path, title(save), save.kind === "career")}>Delete</button>
              </li>;
            })}
          </ul>
          {!visible.length && <div className="load-empty"><Icon name="history" size={32} /><h2>{saves.length ? "No matching games" : "No saved games yet"}</h2><p className="muted">{saves.length ? "Try a different club name or save type." : "Start a new career to begin your football story."}</p>{saves.length > 0 && <button className="secondary" onClick={() => { setQuery(""); setFilter("all"); }}>Clear filters</button>}</div>}
        </section>

        <section className="load-preview" aria-labelledby="save-preview-heading" aria-busy={!!path && !snapshot && !previewError}>
          <div className="load-section-head"><h2 id="save-preview-heading">Save preview</h2>{selected && <span className="load-kind">{selected.kind === "career" ? "Career" : "World"}</span>}</div>
          {!selected ? <div className="load-empty"><Icon name="club" size={36} /><p className="muted">Your selected saved game will appear here.</p></div> : <>
            <div className="load-preview-body">
              <div className="load-club-heading">
                {career ? <Crest seed={career.kit.crest} primary={career.kit.primary} secondary={career.kit.secondary} code={career.kit.code} size={54} /> : <span className="load-club-placeholder"><Icon name={selected.kind === "career" ? "club" : "tactics"} size={34} /></span>}
                <div><span className="load-eyebrow">{career?.competition || (selected.kind === "career" ? "Saved career" : "Saved world")}</span><h2>{career?.club || title(selected)}</h2><p className="muted">{career?.person_name ? `${career.person_name} · ` : ""}{career?.seat_title || selectedSlot?.seat || "Preview details below"}</p></div>
              </div>

              <label className="load-slot-picker">Save version
                {selected.slots.length ? <select value={selectedSlot?.path} disabled={locked} onChange={(event) => setSelection({ game: selected.path, slot: event.target.value })}>{selected.slots.map((slot) => <option key={slot.path} value={slot.path}>{slot.main ? "Main save" : slot.auto ? "Autosave" : "Named save"} · {slot.label}{slot.date ? ` · ${niceDate(slot.date)}` : ""}</option>)}</select>
                  : <span className="small">World save</span>}
              </label>

              {!snapshot && !previewError && <p className="load-preview-status muted" role="status">Reading saved game details…</p>}
              {previewError && <div className="load-preview-status"><p className="error" role="alert">Could not read this save preview.</p><p className="muted small">{previewError}</p><p className="muted small">You can try loading it, choose another save version, or delete it.</p></div>}

              {career && <>
                <dl className="load-facts">
                  <div><dt>Game date</dt><dd>{niceDate(career.date)}</dd></div>
                  <div><dt>Season</dt><dd>{career.season}/{String(career.season + 1).slice(-2)}</dd></div>
                  <div><dt>League position</dt><dd>{career.position ? ordinal(career.position) : "Not ranked"}<small className="muted">{career.points} pts · {career.played} played</small></dd></div>
                  <div><dt>Club balance</dt><dd className={career.balance < 0 ? "negative" : ""}>{money(career.balance)}</dd></div>
                </dl>
                {career.sacked && <p className="load-career-warning">This career was saved after your role at the club ended.</p>}
                <div className="load-next-match"><span className="load-eyebrow">Next fixture</span>{career.next_fixture ? <><strong>{career.next_fixture.home} <span className="muted">vs</span> {career.next_fixture.away}</strong><span className="muted small">{niceDate(career.next_fixture.date)} · {career.next_fixture.competition}</span></> : <p className="muted small">No upcoming fixture scheduled.</p>}</div>
              </>}
              {world && !career && <dl className="load-facts"><div><dt>Country</dt><dd>{world.country}</dd></div><div><dt>Start date</dt><dd>{niceDate(world.start_date)}</dd></div><div><dt>Clubs</dt><dd>{world.clubs.toLocaleString()}</dd></div><div><dt>Players</dt><dd>{world.players.toLocaleString()}</dd></div></dl>}
              <dl className="load-file-facts"><dt>Last saved</dt><dd>{timestamp(savedAt)}</dd>{snapshot && <><dt>File size</dt><dd>{fileSize(snapshot.size_bytes)}</dd></>}<dt>Save type</dt><dd>{selectedSlot?.auto ? "Autosave" : selectedSlot?.main ? "Main save" : selected.kind === "world" ? "World save" : "Named save"}</dd></dl>
              <details className="load-file-details"><summary>File details</summary><dl><dt>File</dt><dd>{path?.split(/[\\/]/).pop()}</dd>{snapshot && <><dt>World seed</dt><dd>{snapshot.world_seed}</dd></>}<dt>Location</dt><dd>{path}</dd></dl></details>
            </div>
            <div className="load-preview-actions">
              <button disabled={locked || !path} onClick={() => path && onLoad(path)}>{busy ? "Loading game…" : "Load selected save"}<span aria-hidden="true"> →</span></button>
              <button className="secondary load-delete" disabled={locked} onClick={() => askDelete(path!, (selectedSlot && !selectedSlot.main ? selectedSlot.label : title(selected)), selected.kind === "career" && (!selectedSlot || selectedSlot.main))}>{selectedSlot?.main || (selected.kind === "career" && !selectedSlot) ? "Delete career" : "Delete this save"}</button>
              <p className="small muted">{selectedSlot?.main ? "Deleting the career also removes its other saves." : "Load this version to continue from its saved progress."}</p>
            </div>
          </>}
        </section>
      </div>
      {target && <DeleteDialog target={target} busy={deleting} error={deleteError} onCancel={() => setTarget(null)} onConfirm={remove} />}
    </main>
  );
}
