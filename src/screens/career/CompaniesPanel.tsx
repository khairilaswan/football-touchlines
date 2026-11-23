import { useEffect, useMemo, useState } from "react";
import { api } from "../../api";
import { ClubLink } from "../../ui/GameNav";
import type { Companies, Company, SponsorSize } from "../../officeTypes";
import SponsorLogo from "../../studio/SponsorLogo";

const SIZES: SponsorSize[] = ["global", "national", "regional", "local"];
const SIZE_TIP: Record<SponsorSize, string> = {
  global: "Global brand: deals only with top-division clubs and pays the most",
  national: "National brand: top two divisions",
  regional: "Regional business: divisions one to four",
  local: "Local firm: the lower leagues, small money",
};

type Draft = { id: number; name: string; industry: string; size: SponsorSize; main: string; second: string; logo: string };

const blank: Draft = { id: 0, name: "", industry: "", size: "regional", main: "#1d3557", second: "#ffffff", logo: "" };

/**
 * World > Companies: every sponsor company in the game (the same brands in
 * every new career), how big each one is, which clubs it sponsors, and
 * editing, adding and removing companies.
 */
export default function CompaniesPanel({ refresh, onLogo }: { refresh: number; onLogo?: (c: Company) => void }) {
  const [view, setView] = useState<Companies | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [note, setNote] = useState<string | null>(null);
  const [kind, setKind] = useState<"all" | "kit" | "other">("all");
  const [size, setSize] = useState<SponsorSize | "">("");
  const [query, setQuery] = useState("");
  const [open, setOpen] = useState<number | null>(null);
  const [draft, setDraft] = useState<Draft | null>(null);
  const [confirm, setConfirm] = useState<number | null>(null);

  useEffect(() => {
    api
      .companiesView()
      .then(setView)
      .catch((e) => setError(String(e)));
  }, [refresh]);

  const shown = useMemo(() => {
    const q = query.trim().toLowerCase();
    return (view?.companies ?? []).filter(
      (c) =>
        (kind === "all" || (kind === "kit") === c.kit_maker) &&
        (!size || c.size === size) &&
        (!q || c.name.toLowerCase().includes(q) || c.industry.toLowerCase().includes(q)),
    );
  }, [view, kind, size, query]);

  const act = (action: Parameters<typeof api.companyAction>[0]) => {
    setError(null);
    api
      .companyAction(action)
      .then((r) => {
        setView(r.view);
        setNote(r.message);
        setDraft(null);
        setConfirm(null);
      })
      .catch((e) => setError(String(e)));
  };

  const save = (d: Draft) =>
    act({ kind: "save", id: d.id, name: d.name, industry: d.industry, size: d.size, colours: [d.main, d.second], logo: d.logo });

  const edit = (c: Company) =>
    setDraft({ id: c.id, name: c.name, industry: c.industry, size: c.size, main: c.colours[0] ?? "#1d3557", second: c.colours[1] ?? "#ffffff", logo: c.logo });

  return (
    <div className="panel companies">
      <div className="page-head spread">
        <div>
          <h2>Companies</h2>
          <p className="muted">
            Every sponsor in the game: kit makers first, then the other brands. The same companies appear in every new career, so you learn which ones are
            the big names. Size decides which clubs a company deals with and how much it pays.
          </p>
        </div>
        <button onClick={() => setDraft({ ...blank })}>Add company</button>
      </div>
      {view && !view.catalogue && (
        <p className="muted small">This career was started before the fixed brands, so it keeps its own invented companies.</p>
      )}
      {error && <p className="negative">{error}</p>}
      {note && <p className="positive small">{note}</p>}
      {draft && draft.id === 0 && <Editor draft={draft} industries={view?.industries ?? []} onChange={setDraft} onSave={save} onCancel={() => setDraft(null)} />}
      <div className="row wrap filters">
        <div className="seg">
          {(
            [
              ["all", "All"],
              ["kit", "Kit makers"],
              ["other", "Other sponsors"],
            ] as const
          ).map(([k, label]) => (
            <button key={k} className={kind === k ? "on" : ""} onClick={() => setKind(k)}>
              {label}
            </button>
          ))}
        </div>
        <select value={size} onChange={(e) => setSize(e.target.value as SponsorSize | "")}>
          <option value="">Any size</option>
          {SIZES.map((s) => (
            <option key={s} value={s}>
              {s[0].toUpperCase() + s.slice(1)}
            </option>
          ))}
        </select>
        <input placeholder="Name or industry" value={query} onChange={(e) => setQuery(e.target.value)} />
        <span className="muted small">{shown.length} companies</span>
      </div>
      {!view ? (
        <p className="muted">Loading…</p>
      ) : (
        <table className="companies-table">
          <thead>
            <tr>
              <th></th>
              <th>Company</th>
              <th>Industry</th>
              <th data-tip="Global, national, regional or local">Size</th>
              <th className="num">Clubs</th>
              <th>With your club</th>
              <th></th>
            </tr>
          </thead>
          <tbody>
            {shown.map((c) => (
              <CompanyRow
                key={c.id}
                c={c}
                open={open === c.id}
                onToggle={() => setOpen(open === c.id ? null : c.id)}
                editing={draft?.id === c.id ? draft : null}
                industries={view.industries}
                onEdit={() => edit(c)}
                onDraft={setDraft}
                onSave={save}
                onCancel={() => setDraft(null)}
                confirm={confirm === c.id}
                onDelete={() => setConfirm(c.id)}
                onConfirm={() => act({ kind: "delete", id: c.id })}
                onKeep={() => setConfirm(null)}
                onLogo={onLogo}
              />
            ))}
          </tbody>
        </table>
      )}
    </div>
  );
}

function Stars({ n, size }: { n: number; size: SponsorSize }) {
  return (
    <span className="stars" data-tip={SIZE_TIP[size]}>
      {"★".repeat(n)}
      <span className="muted">{"★".repeat(4 - n)}</span>
    </span>
  );
}

function CompanyRow(props: {
  c: Company;
  open: boolean;
  onToggle: () => void;
  editing: Draft | null;
  industries: string[];
  onEdit: () => void;
  onDraft: (d: Draft) => void;
  onSave: (d: Draft) => void;
  onCancel: () => void;
  confirm: boolean;
  onDelete: () => void;
  onConfirm: () => void;
  onKeep: () => void;
  onLogo?: (c: Company) => void;
}) {
  const { c } = props;
  return (
    <>
      <tr>
        <td>
          <SponsorLogo company={c} size={28} />
        </td>
        <td>
          <strong>{c.name}</strong>
          {c.kit_maker && <span className="tag small">Kit maker</span>}
        </td>
        <td>{c.industry}</td>
        <td>
          <Stars n={c.stars} size={c.size} /> <span className="muted small">{c.size_title}</span>
        </td>
        <td className="num">
          {c.clubs.length > 0 ? (
            <button className="link" onClick={props.onToggle} data-tip="Show the clubs">
              {c.clubs.length}
            </button>
          ) : (
            <span className="muted">0</span>
          )}
        </td>
        <td className="small">{c.yours.length ? c.yours.join(", ") : <span className="muted">-</span>}</td>
        <td className="row end">
          {props.onLogo && (
            <button className="secondary small" onClick={() => props.onLogo!(c)} data-tip="Draw or upload this company's logo in the Image Studio">
              Logo
            </button>
          )}
          <button className="secondary small" onClick={props.onEdit}>
            Edit
          </button>
          {props.confirm ? (
            <>
              <button className="danger small" onClick={props.onConfirm} data-tip={c.yours.length ? "Their deal with your club ends today" : undefined}>
                Remove for good
              </button>
              <button className="secondary small" onClick={props.onKeep}>
                Keep
              </button>
            </>
          ) : (
            <button className="secondary small" onClick={props.onDelete}>
              Remove
            </button>
          )}
        </td>
      </tr>
      {props.editing && (
        <tr>
          <td colSpan={7}>
            <Editor draft={props.editing} industries={props.industries} onChange={props.onDraft} onSave={props.onSave} onCancel={props.onCancel} />
          </td>
        </tr>
      )}
      {props.open && (
        <tr className="company-clubs">
          <td></td>
          <td colSpan={6}>
            <div className="row wrap small">
              {c.clubs.map((x) => (
                <span key={`${x.club_id}-${x.slot}`} className="chip">
                  <ClubLink id={x.club_id} name={x.club} /> <span className="muted">{x.slot_title.toLowerCase()}</span>
                </span>
              ))}
            </div>
          </td>
        </tr>
      )}
    </>
  );
}

function Editor({
  draft,
  industries,
  onChange,
  onSave,
  onCancel,
}: {
  draft: Draft;
  industries: string[];
  onChange: (d: Draft) => void;
  onSave: (d: Draft) => void;
  onCancel: () => void;
}) {
  const set = (p: Partial<Draft>) => onChange({ ...draft, ...p });
  return (
    <form
      className="card company-editor"
      onSubmit={(e) => {
        e.preventDefault();
        onSave(draft);
      }}
    >
      <label className="field">
        <span>Name</span>
        <input autoFocus value={draft.name} maxLength={40} onChange={(e) => set({ name: e.target.value })} />
      </label>
      <label className="field">
        <span>Industry</span>
        <input list="company-industries" value={draft.industry} maxLength={30} onChange={(e) => set({ industry: e.target.value })} />
        <datalist id="company-industries">
          {industries.map((i) => (
            <option key={i} value={i} />
          ))}
        </datalist>
      </label>
      <label className="field">
        <span>Size</span>
        <select value={draft.size} onChange={(e) => set({ size: e.target.value as SponsorSize })}>
          {SIZES.map((s) => (
            <option key={s} value={s}>
              {s[0].toUpperCase() + s.slice(1)}
            </option>
          ))}
        </select>
      </label>
      <label className="field">
        <span>Colours</span>
        <span className="row">
          <input type="color" value={draft.main} onChange={(e) => set({ main: e.target.value })} />
          <input type="color" value={draft.second} onChange={(e) => set({ second: e.target.value })} />
        </span>
      </label>
      <label className="field grow">
        <span>Logo idea (for the Image Studio)</span>
        <input value={draft.logo} maxLength={80} placeholder="e.g. a leaping falcon" onChange={(e) => set({ logo: e.target.value })} />
      </label>
      <div className="row end">
        <button type="submit">{draft.id ? "Save" : "Add"}</button>
        <button type="button" className="secondary" onClick={onCancel}>
          Cancel
        </button>
      </div>
      <p className="muted small">Set the industry to "Sportswear" for a company that makes kits.</p>
    </form>
  );
}
