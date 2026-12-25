import { Fragment, useEffect, useMemo, useState } from "react";
import { money, niceDate } from "../api";
import type { Id } from "../types";
import { ClubLink } from "../ui/GameNav";
import { EntityLink } from "../ui/EntityCard";
import { CompareDialog } from "./DeskTabs";
import { shortlistApi } from "./shortlistApi";
import type { ShortlistItemView, ShortlistPriority, ShortlistView } from "./shortlistApi";
import { Empty, Intro, Meter, RecBadge, Stars, TagChips, confidenceTone } from "./ui";

type StatusFilter = "all" | "expiring" | "free" | "listed" | "bid" | "injured" | "keep_scouted";

const PRIORITY_LABELS: Record<ShortlistPriority, string> = {
  high: "High",
  medium: "Medium",
  watch: "Watch",
};

export function ShortlistTab({ canAct, onOpen, onChange }: { canAct: boolean; onOpen: (id: Id) => void; onChange: () => void }) {
  const [data, setData] = useState<ShortlistView | null>(null);
  const [activeList, setActiveList] = useState<number | "all">("all");
  const [query, setQuery] = useState("");
  const [posFilter, setPosFilter] = useState("all");
  const [priFilter, setPriFilter] = useState<ShortlistPriority | "all">("all");
  const [statusFilter, setStatusFilter] = useState<StatusFilter>("all");
  const [sel, setSel] = useState<Id[]>([]);
  const [editing, setEditing] = useState<Id | null>(null);
  const [noteDraft, setNoteDraft] = useState("");
  const [creatingList, setCreatingList] = useState(false);
  const [newListName, setNewListName] = useState("");
  const [renamingList, setRenamingList] = useState<number | null>(null);
  const [renameDraft, setRenameDraft] = useState("");
  const [bulkListTarget, setBulkListTarget] = useState<number>(1);
  const [compare, setCompare] = useState(false);
  const [notice, setNotice] = useState<string | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [busy, setBusy] = useState(false);

  const load = () =>
    shortlistApi
      .view()
      .then((v) => {
        setData(v);
        setBulkListTarget((cur) => (v.lists.some((l) => l.id === cur) ? cur : v.default_list_id));
        const live = new Set(v.items.map((i) => i.player.id));
        setSel((prev) => prev.filter((id) => live.has(id)));
      })
      .catch((e) => setError(String(e)));

  useEffect(() => {
    load();
  }, []);

  const run = async (fn: () => Promise<unknown>, okMsg?: string) => {
    setBusy(true);
    setError(null);
    try {
      await fn();
      if (okMsg) setNotice(okMsg);
      await load();
      onChange();
    } catch (e) {
      setError(String(e));
    } finally {
      setBusy(false);
    }
  };

  const positions = useMemo(() => {
    if (!data) return [];
    return Array.from(new Set(data.items.map((i) => i.player.position))).sort();
  }, [data]);

  const listMap = useMemo(() => {
    const m = new Map<number, string>();
    for (const l of data?.lists ?? []) m.set(l.id, l.name);
    return m;
  }, [data]);

  const shown = useMemo(() => {
    if (!data) return [];
    const q = query.trim().toLowerCase();
    return data.items.filter((it) => {
      if (activeList !== "all" && !it.lists.includes(activeList)) return false;
      if (posFilter !== "all" && it.player.position !== posFilter) return false;
      if (priFilter !== "all" && it.priority !== priFilter) return false;
      if (statusFilter === "expiring" && !(it.contract_days_left !== null && it.contract_days_left <= 183)) return false;
      if (statusFilter === "free" && it.player.contract_expires !== null) return false;
      if (statusFilter === "listed" && !it.transfer_listed && !it.loan_listed) return false;
      if (statusFilter === "bid" && !it.has_external_bid) return false;
      if (statusFilter === "injured" && it.injured_days === 0) return false;
      if (statusFilter === "keep_scouted" && !it.keep_scouted) return false;
      if (q) {
        const hay = `${it.player.name} ${it.player.club} ${it.note} ${it.nation}`.toLowerCase();
        if (!hay.includes(q)) return false;
      }
      return true;
    });
  }, [data, activeList, posFilter, priFilter, statusFilter, query]);

  if (!data) return <p className="muted">{error ?? "Loading…"}</p>;

  const toggleSelect = (id: Id) => setSel((s) => (s.includes(id) ? s.filter((x) => x !== id) : [...s, id]));
  const allVisibleSelected = shown.length > 0 && shown.every((it) => sel.includes(it.player.id));
  const toggleAllVisible = () => {
    if (allVisibleSelected) {
      const visible = new Set(shown.map((it) => it.player.id));
      setSel((s) => s.filter((id) => !visible.has(id)));
    } else {
      const next = new Set(sel);
      for (const it of shown) next.add(it.player.id);
      setSel(Array.from(next));
    }
  };

  const startEdit = (it: ShortlistItemView) => {
    if (editing === it.player.id) {
      setEditing(null);
      return;
    }
    setEditing(it.player.id);
    setNoteDraft(it.note);
  };

  const countInList = (listId: number) => data.items.filter((i) => i.lists.includes(listId)).length;
  const activeListDef = activeList === "all" ? null : data.lists.find((l) => l.id === activeList) ?? null;

  return (
    <>
      <Intro
        action={
          <button disabled={sel.length === 0 || sel.length > 3} onClick={() => setCompare(true)} data-tip="Tick 1 to 3 players to compare side by side with your squad">
            Compare {sel.length > 0 ? `${Math.min(sel.length, 3)} ` : ""}with my squad
          </button>
        }
      >
        Organise targets into named shortlists, set priority tiers and notes, auto-refresh scouting, and get inbox alerts when rivals bid, contracts enter their final 6 months, or players are listed.
      </Intro>

      {error && <p className="error">{error}</p>}
      {notice && <p className="notice">{notice}</p>}

      {/* Named shortlist switcher */}
      <div className="row" style={{ flexWrap: "wrap", gap: "0.4rem", marginBottom: "0.6rem", alignItems: "center" }}>
        <button className={`small ${activeList === "all" ? "" : "secondary"}`} onClick={() => setActiveList("all")}>
          All ({data.items.length})
        </button>
        {data.lists.map((l) => (
          <button
            key={l.id}
            className={`small ${activeList === l.id ? "" : "secondary"}`}
            onClick={() => setActiveList(l.id)}
          >
            {l.name} ({countInList(l.id)})
          </button>
        ))}
        {canAct && !creatingList && (
          <button className="secondary small" disabled={busy} onClick={() => setCreatingList(true)}>
            + New list
          </button>
        )}
        {canAct && creatingList && (
          <span className="row" style={{ gap: "0.3rem", alignItems: "center" }}>
            <input
              type="text"
              value={newListName}
              maxLength={40}
              placeholder="List name (e.g. Summer CBs)"
              onChange={(e) => setNewListName(e.target.value)}
              onKeyDown={(e) => {
                if (e.key === "Enter" && newListName.trim()) {
                  run(async () => {
                    const created = await shortlistApi.createList(newListName);
                    setActiveList(created.id);
                    setNewListName("");
                    setCreatingList(false);
                  }, `Created shortlist "${newListName.trim()}".`);
                }
              }}
            />
            <button
              className="small"
              disabled={busy || !newListName.trim()}
              onClick={() =>
                run(async () => {
                  const created = await shortlistApi.createList(newListName);
                  setActiveList(created.id);
                  setNewListName("");
                  setCreatingList(false);
                }, `Created shortlist "${newListName.trim()}".`)
              }
            >
              Create
            </button>
            <button
              className="secondary small"
              onClick={() => {
                setCreatingList(false);
                setNewListName("");
              }}
            >
              Cancel
            </button>
          </span>
        )}
        {canAct && activeListDef && (
          <span className="row" style={{ gap: "0.3rem", marginLeft: "auto", alignItems: "center" }}>
            {renamingList === activeListDef.id ? (
              <>
                <input type="text" value={renameDraft} maxLength={40} onChange={(e) => setRenameDraft(e.target.value)} />
                <button
                  className="small"
                  disabled={busy || !renameDraft.trim()}
                  onClick={() =>
                    run(async () => {
                      await shortlistApi.renameList(activeListDef.id, renameDraft);
                      setRenamingList(null);
                    }, "Shortlist renamed.")
                  }
                >
                  Save
                </button>
                <button className="secondary small" onClick={() => setRenamingList(null)}>
                  Cancel
                </button>
              </>
            ) : (
              <>
                <button
                  className="secondary small"
                  disabled={busy}
                  onClick={() => {
                    setRenamingList(activeListDef.id);
                    setRenameDraft(activeListDef.name);
                  }}
                >
                  Rename
                </button>
                {activeListDef.id !== data.default_list_id && (
                  <button
                    className="secondary small"
                    disabled={busy}
                    onClick={() =>
                      run(async () => {
                        await shortlistApi.deleteList(activeListDef.id);
                        setActiveList("all");
                      }, `Deleted shortlist "${activeListDef.name}".`)
                    }
                  >
                    Delete list
                  </button>
                )}
              </>
            )}
          </span>
        )}
      </div>

      {/* Filters */}
      <div className="row" style={{ flexWrap: "wrap", gap: "0.45rem", marginBottom: "0.6rem", alignItems: "center" }}>
        <input
          type="search"
          placeholder="Search name, club, note…"
          value={query}
          onChange={(e) => setQuery(e.target.value)}
          style={{ minWidth: "180px" }}
        />
        <select value={posFilter} onChange={(e) => setPosFilter(e.target.value)}>
          <option value="all">All positions</option>
          {positions.map((pos) => (
            <option key={pos} value={pos}>
              {pos}
            </option>
          ))}
        </select>
        <select value={priFilter} onChange={(e) => setPriFilter(e.target.value as ShortlistPriority | "all")}>
          <option value="all">All priorities</option>
          <option value="high">High priority</option>
          <option value="medium">Medium priority</option>
          <option value="watch">Watch</option>
        </select>
        <select value={statusFilter} onChange={(e) => setStatusFilter(e.target.value as StatusFilter)}>
          <option value="all">All statuses</option>
          <option value="expiring">Contract ≤ 6 months</option>
          <option value="free">Free agents</option>
          <option value="listed">Transfer / loan listed</option>
          <option value="bid">External bid active</option>
          <option value="injured">Injured</option>
          <option value="keep_scouted">Auto-keep scouted</option>
        </select>
      </div>

      {/* Bulk actions bar */}
      {canAct && sel.length > 0 && (
        <div className="sc-box row" style={{ flexWrap: "wrap", gap: "0.45rem", alignItems: "center", marginBottom: "0.65rem", padding: "0.5rem 0.7rem" }}>
          <strong>{sel.length} selected</strong>
          <button
            className="secondary small"
            disabled={busy}
            onClick={() =>
              run(async () => {
                const res = await shortlistApi.bulkScout(sel);
                setNotice(res.message);
              })
            }
          >
            Scout selected
          </button>
          <select
            className="small"
            disabled={busy}
            value=""
            onChange={(e) => {
              const pri = e.target.value as ShortlistPriority;
              if (pri) run(() => shortlistApi.bulkPriority(sel, pri), `Set priority to ${PRIORITY_LABELS[pri]}.`);
            }}
          >
            <option value="">Set priority…</option>
            <option value="high">High</option>
            <option value="medium">Medium</option>
            <option value="watch">Watch</option>
          </select>
          {data.lists.length > 1 && (
            <span className="row" style={{ gap: "0.25rem", alignItems: "center" }}>
              <select value={bulkListTarget} onChange={(e) => setBulkListTarget(Number(e.target.value))}>
                {data.lists.map((l) => (
                  <option key={l.id} value={l.id}>
                    {l.name}
                  </option>
                ))}
              </select>
              <button
                className="secondary small"
                disabled={busy}
                onClick={() => run(() => shortlistApi.bulkList(sel, bulkListTarget, true), `Added selected to ${listMap.get(bulkListTarget) ?? "list"}.`)}
              >
                Add to list
              </button>
            </span>
          )}
          <button
            className="secondary small"
            disabled={busy}
            onClick={() =>
              run(async () => {
                const n = await shortlistApi.bulkRemove(sel);
                setSel([]);
                setNotice(`Removed ${n} player${n === 1 ? "" : "s"} from shortlist.`);
              })
            }
          >
            Remove selected
          </button>
          <button className="secondary small" onClick={() => setSel([])} style={{ marginLeft: "auto" }}>
            Clear selection
          </button>
        </div>
      )}

      {shown.length === 0 ? (
        <Empty>{data.items.length === 0 ? "No players shortlisted yet." : "No shortlisted players match the active filters."}</Empty>
      ) : (
        <table className="clickable sc-table">
          <thead>
            <tr>
              <th>
                <input type="checkbox" checked={allVisibleSelected} onChange={toggleAllVisible} aria-label="Select all visible" />
              </th>
              <th>Priority</th>
              <th>Verdict</th>
              <th>Player</th>
              <th>Pos</th>
              <th className="num">Age</th>
              <th>Club</th>
              <th>Now</th>
              <th>Potential</th>
              <th>Sure</th>
              <th className="num">Value</th>
              <th>Contract</th>
              {canAct && <th></th>}
            </tr>
          </thead>
          <tbody>
            {shown.map((r) => {
              const isOpen = editing === r.player.id;
              return (
                <Fragment key={r.player.id}>
                  <tr onClick={() => onOpen(r.player.id)}>
                    <td onClick={(e) => e.stopPropagation()}>
                      <input type="checkbox" checked={sel.includes(r.player.id)} onChange={() => toggleSelect(r.player.id)} />
                    </td>
                    <td onClick={(e) => e.stopPropagation()}>
                      {canAct ? (
                        <select
                          value={r.priority}
                          disabled={busy}
                          onChange={(e) => run(() => shortlistApi.updateEntry(r.player.id, { priority: e.target.value as ShortlistPriority }))}
                        >
                          <option value="high">High</option>
                          <option value="medium">Medium</option>
                          <option value="watch">Watch</option>
                        </select>
                      ) : (
                        <span className="sc-tag">{PRIORITY_LABELS[r.priority]}</span>
                      )}
                    </td>
                    <td>
                      <RecBadge rec={r.rec} label={r.rec_label} />
                    </td>
                    <td>
                      <strong>
                        <EntityLink kind="player" id={r.player.id}>
                          {r.player.name}
                        </EntityLink>
                      </strong>
                      {r.has_external_bid && (
                        <span className="sc-flag bad" data-tip="Another club has tabled a bid for this player">
                          ⚡ Bid
                        </span>
                      )}
                      {r.transfer_listed && <span className="sc-tag good">Listed</span>}
                      {r.loan_listed && <span className="sc-tag">Loan</span>}
                      {r.injured_days > 0 && <span className="sc-tag bad">Inj {r.injured_days}d</span>}
                      {r.keep_scouted && <span className="sc-tag" data-tip="Scouts refresh reports automatically on Mondays">Auto-scout</span>}
                      {r.until && <span className="muted small"> · until {niceDate(r.until, false)}</span>}
                      {r.lists.length > 0 && data.lists.length > 1 && (
                        <div className="muted small">
                          {r.lists.map((lid) => listMap.get(lid)).filter(Boolean).join(" · ")}
                        </div>
                      )}
                      {r.note && <div className="muted small">“{r.note}”</div>}
                      <div>
                        <TagChips tags={r.tags} />
                      </div>
                    </td>
                    <td>{r.player.position}</td>
                    <td className="num">{r.player.age}</td>
                    <td>
                      <ClubLink id={r.player.club_id} name={r.player.club} />
                      <div className="muted small">{r.nation}</div>
                    </td>
                    <td>
                      <Stars half={r.current_stars} tip={r.by ? `${r.by}'s view` : undefined} />
                    </td>
                    <td>
                      {r.by || r.player.potential ? (
                        <Stars half={r.potential_stars} tip={r.by ? `${r.by}'s view` : undefined} />
                      ) : (
                        <span className="muted small">Unknown</span>
                      )}
                    </td>
                    <td>
                      {r.confidence !== null ? (
                        <Meter value={r.confidence} tone={confidenceTone(r.confidence)} tip={`${r.confidence}% sure`} />
                      ) : (
                        <Meter value={r.knowledge} tip={`${r.knowledge}% known`} />
                      )}
                    </td>
                    <td className="num">{money(r.player.value)}</td>
                    <td className="small">
                      {r.player.contract_expires ? (
                        <span className={r.contract_days_left !== null && r.contract_days_left <= 183 ? "sc-tag good" : ""}>
                          {r.player.contract_expires.slice(0, 4)}
                        </span>
                      ) : (
                        "Free"
                      )}
                    </td>
                    {canAct && (
                      <td onClick={(e) => e.stopPropagation()} className="row" style={{ gap: "0.25rem" }}>
                        <button className="secondary small" onClick={() => startEdit(r)}>
                          {isOpen ? "Close" : "Details"}
                        </button>
                        <button
                          className="secondary small"
                          disabled={busy}
                          onClick={() => run(() => shortlistApi.bulkRemove([r.player.id]), `Removed ${r.player.name}.`)}
                        >
                          Remove
                        </button>
                      </td>
                    )}
                  </tr>
                  {canAct && isOpen && (
                    <tr key={`${r.player.id}-edit`} onClick={(e) => e.stopPropagation()}>
                      <td colSpan={13} style={{ padding: "0.6rem 0.8rem" }}>
                        <div className="row" style={{ flexWrap: "wrap", gap: "0.75rem", alignItems: "flex-start" }}>
                          <div style={{ flex: "1 1 240px" }}>
                            <label className="small muted" style={{ display: "block", marginBottom: "0.2rem" }}>
                              Manager note
                            </label>
                            <div className="row" style={{ gap: "0.3rem" }}>
                              <input
                                type="text"
                                value={noteDraft}
                                maxLength={240}
                                placeholder="e.g. Left-footed backup CB if we sell Jones"
                                onChange={(e) => setNoteDraft(e.target.value)}
                                style={{ flex: 1 }}
                              />
                              <button
                                className="small"
                                disabled={busy}
                                onClick={() => run(() => shortlistApi.updateEntry(r.player.id, { note: noteDraft }), "Note saved.")}
                              >
                                Save note
                              </button>
                            </div>
                          </div>

                          <div>
                            <label className="small muted" style={{ display: "block", marginBottom: "0.2rem" }}>
                              Lists
                            </label>
                            <div className="row" style={{ flexWrap: "wrap", gap: "0.4rem" }}>
                              {data.lists.map((l) => {
                                const member = r.lists.includes(l.id);
                                return (
                                  <label key={l.id} className="small row" style={{ gap: "0.25rem", alignItems: "center" }}>
                                    <input
                                      type="checkbox"
                                      checked={member}
                                      disabled={busy}
                                      onChange={(e) => {
                                        const next = e.target.checked ? [...r.lists, l.id] : r.lists.filter((x) => x !== l.id);
                                        run(() => shortlistApi.updateEntry(r.player.id, { lists: next }));
                                      }}
                                    />
                                    {l.name}
                                  </label>
                                );
                              })}
                            </div>
                          </div>

                          <div>
                            <label className="small muted" style={{ display: "block", marginBottom: "0.2rem" }}>
                              Expiry
                            </label>
                            <select
                              disabled={busy}
                              value=""
                              onChange={(e) => {
                                if (e.target.value === "") return;
                                run(() => shortlistApi.updateEntry(r.player.id, { expiry_days: Number(e.target.value) }), "Expiry updated.");
                              }}
                            >
                              <option value="">{r.until ? `Until ${niceDate(r.until, false)}` : "Indefinite"}</option>
                              <option value="0">Indefinite</option>
                              <option value="30">30 days</option>
                              <option value="90">90 days</option>
                              <option value="-1">End of season (Jun 30)</option>
                            </select>
                          </div>

                          <label className="small row" style={{ gap: "0.3rem", alignItems: "center", marginTop: "1.1rem" }}>
                            <input
                              type="checkbox"
                              checked={r.keep_scouted}
                              disabled={busy}
                              onChange={(e) => run(() => shortlistApi.updateEntry(r.player.id, { keep_scouted: e.target.checked }))}
                            />
                            Keep scouted automatically
                          </label>
                        </div>
                      </td>
                    </tr>
                  )}
                </Fragment>
              );
            })}
          </tbody>
        </table>
      )}

      {compare && <CompareDialog ids={sel.slice(0, 3)} onClose={() => setCompare(false)} onOpen={onOpen} />}
    </>
  );
}
