import { useEffect, useState } from "react";
import { api, label, money } from "../api";
import type { ClubDetail, Id, PlayerRow } from "../types";
import Crest from "../components/Crest";
import Kit from "../components/Kit";
import { usePrefs } from "../ui/prefs";
import { V4ClubViewBroadcastHeader } from "../ui/V4EntityHeaders";

type Tab = "squad" | "reserves" | "youth" | "staff";

function PlayerTable({ rows, onPlayer }: { rows: PlayerRow[]; onPlayer: (id: Id) => void }) {
  return (
    <table>
      <thead>
        <tr>
          <th className="num">No.</th>
          <th>Name</th>
          <th>Pos</th>
          <th className="num">Age</th>
          <th>Nat</th>
          <th className="num">Ability</th>
          <th className="num">Potential</th>
          <th className="num">Value</th>
          <th className="num">Wage / wk</th>
          <th>Contract</th>
        </tr>
      </thead>
      <tbody>
        {rows.map((p) => (
          <tr key={p.id} className="clickable" data-ctx-player={p.id} data-ctx-label={p.name} onClick={() => onPlayer(p.id)}>
            <td className="num muted">{p.squad_number ?? ""}</td>
            <td>
              <strong>{p.name}</strong>
            </td>
            <td>
              <span className={`pos pos-${p.position}`}>{p.position}</span>
              {p.other_positions.length > 0 && <small className="muted"> {p.other_positions.join(" ")}</small>}
            </td>
            <td className="num">{p.age}</td>
            <td className="muted">{p.nationality}</td>
            <td className="num">{p.ability}</td>
            <td className="num muted">{p.potential}</td>
            <td className="num">{money(p.value)}</td>
            <td className="num">{p.wage_weekly !== null ? money(p.wage_weekly) : ""}</td>
            <td className="muted">{p.contract_expires?.slice(0, 4) ?? ""}</td>
          </tr>
        ))}
      </tbody>
    </table>
  );
}

export default function ClubView({
  clubId,
  onBack,
  onClub,
  onPlayer,
  onStartCareer,
}: {
  clubId: Id;
  onBack: () => void;
  onClub: (id: Id) => void;
  onPlayer: (id: Id) => void;
  onStartCareer?: (id: Id) => void;
}) {
  const [prefs] = usePrefs();
  const isV4 = prefs.uiVersion === "v4";
  const [detail, setDetail] = useState<ClubDetail | null>(null);
  const [tab, setTab] = useState<Tab>("squad");
  const [error, setError] = useState<string | null>(null);

  useEffect(() => {
    setDetail(null);
    setTab("squad");
    api.clubDetail(clubId).then(setDetail).catch((e) => setError(String(e)));
  }, [clubId]);

  if (error) return <p className="error">{error}</p>;
  if (!detail) return <p className="muted">Loading club…</p>;
  const { club, stadium, owner } = detail;

  return (
    <>
      <button className="link" onClick={onBack}>
        ← {detail.competition}
      </button>
      {isV4 ? (
        <V4ClubViewBroadcastHeader
          detail={detail}
          actions={
            onStartCareer ? (
              <button onClick={() => onStartCareer(clubId)}>Start career</button>
            ) : undefined
          }
        />
      ) : (
        <header className="page-head club-head">
          <Crest seed={detail.crest} primary={club.home_kit.primary} secondary={club.home_kit.secondary} code={club.code} size={56} title={`${club.name} crest`} />
          <Kit primary={club.home_kit.primary} secondary={club.home_kit.secondary} pattern={club.home_kit.pattern} details={club.home_kit.details} size={48} />
          <Kit primary={club.away_kit.primary} secondary={club.away_kit.secondary} pattern={club.away_kit.pattern} details={club.away_kit.details} size={48} />
          <div>
            <h1>{club.name}</h1>
            <p className="muted">
              “{club.nickname}” · {club.town}, {club.region}, {detail.nation_name} · founded {club.founded} · {club.colours.join(" and ")}
            </p>
          </div>
          {onStartCareer && (
            <button className="push" onClick={() => onStartCareer(clubId)}>
              Start career
            </button>
          )}
        </header>
      )}

      <div className="cards">
        <section className="card">
          <h3>Stadium</h3>
          {stadium && (
            <>
              <p className="big">{stadium.name}</p>
              <dl>
                <dt>Capacity</dt>
                <dd>{stadium.capacity.toLocaleString()}</dd>
                <dt>Pitch</dt>
                <dd>
                  {stadium.pitch_length_m} × {stadium.pitch_width_m} m, {stadium.surface}
                </dd>
                <dt>Covered seats</dt>
                <dd>{stadium.covered_pct}%</dd>
                <dt>Opened</dt>
                <dd>{stadium.opened}</dd>
              </dl>
            </>
          )}
        </section>
        <section className="card">
          <h3>Owner</h3>
          {owner && (
            <>
              <p className="big">{owner.name}</p>
              <dl>
                <dt>Type</dt>
                <dd>{label(owner.kind)}</dd>
                <dt>Wealth</dt>
                <dd>{money(owner.wealth)}</dd>
                <dt>Ambition</dt>
                <dd>{owner.ambition}</dd>
                <dt>Patience</dt>
                <dd>{owner.patience}</dd>
              </dl>
            </>
          )}
        </section>
        <section className="card">
          <h3>Finances</h3>
          <dl>
            <dt>Balance</dt>
            <dd className={club.finances.balance < 0 ? "negative" : ""}>{money(club.finances.balance)}</dd>
            <dt>Wage budget</dt>
            <dd>{money(club.finances.wage_budget_weekly)} / wk</dd>
            <dt>Wage bill</dt>
            <dd>{money(detail.wage_bill_weekly)} / wk</dd>
            <dt>Transfer budget</dt>
            <dd>{money(club.finances.transfer_budget)}</dd>
          </dl>
        </section>
        <section className="card">
          <h3>Club</h3>
          <dl>
            <dt>Reputation</dt>
            <dd>{club.reputation}</dd>
            <dt>Fan base</dt>
            <dd>{club.fan_base.toLocaleString()}</dd>
            <dt>Rivals</dt>
            <dd>
              {detail.rivals.length === 0
                ? "None"
                : detail.rivals.map(([id, name], i) => (
                    <span key={id}>
                      {i > 0 && ", "}
                      <button className="link inline" onClick={() => onClub(id)}>
                        {name}
                      </button>
                    </span>
                  ))}
            </dd>
          </dl>
        </section>
      </div>

      <nav className="tabs" role="tablist">
        {(["squad", "reserves", "youth", "staff"] as Tab[]).map((t) => (
          <button key={t} role="tab" aria-selected={tab === t} className={tab === t ? "active" : ""} onClick={() => setTab(t)}>
            {t === "reserves" ? "U21 / Reserves" : label(t)} (
            {t === "squad"
              ? detail.squad.length
              : t === "reserves"
                ? (detail.reserves?.length ?? 0)
                : t === "youth"
                  ? detail.youth.length
                  : detail.staff.length}
            )
          </button>
        ))}
      </nav>

      {tab === "squad" && <PlayerTable rows={detail.squad} onPlayer={onPlayer} />}
      {tab === "reserves" &&
        ((detail.reserves?.length ?? 0) > 0 ? (
          <PlayerTable rows={detail.reserves!} onPlayer={onPlayer} />
        ) : (
          <p className="muted">This club does not run a separate U21 / Reserves squad.</p>
        ))}
      {tab === "youth" &&
        (detail.youth.length ? (
          <PlayerTable rows={detail.youth} onPlayer={onPlayer} />
        ) : (
          <p className="muted">This club has no academy.</p>
        ))}
      {tab === "staff" && (
        <table>
          <thead>
            <tr>
              <th>Name</th>
              <th>Role</th>
              <th className="num">Age</th>
              <th>Nat</th>
              <th className="num">Reputation</th>
              <th>Formation</th>
              <th>Style</th>
            </tr>
          </thead>
          <tbody>
            {detail.staff.map((s) => (
              <tr key={s.id}>
                <td>
                  <strong>{s.name}</strong>
                </td>
                <td>{label(s.role)}</td>
                <td className="num">{s.age}</td>
                <td className="muted">{s.nationality}</td>
                <td className="num">{s.reputation}</td>
                <td>{s.preferred_formation}</td>
                <td>{label(s.preferred_style)}</td>
              </tr>
            ))}
          </tbody>
        </table>
      )}
    </>
  );
}
