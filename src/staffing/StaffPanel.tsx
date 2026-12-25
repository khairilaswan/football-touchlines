import { useEffect, useState } from "react";
import Face, { lookFromSeed } from "../components/Face";
import PortraitFrame from "../studio/PortraitFrame";
import { money, niceDate, ordinal } from "../api";
import type { CareerHeader, Id } from "../types";
import Modal from "../ui/Modal";
import Tabs from "../ui/Tabs";
import { StaffTab } from "../screens/career/RecruitmentPanel";
import { parseMoney } from "../screens/career/market";
import { recruitApi } from "../recruitment/api";
import { staffApi } from "./api";
import type { StaffProfile, StaffRow, StaffView } from "./types";
import AttributeSheet from "../attributes/AttributeSheet";
import "./staffing.css";
import { EntityLink } from "../ui/EntityCard";

type Section = "overview" | "contracts" | "hire";

function Bar({ value, width = 60 }: { value: number; width?: number }) {
  const cls = value >= 65 ? "high" : value >= 40 ? "mid" : "low";
  return (
    <span className="staff-bar">
      <span className="track" style={{ width }}>
        <span className={`fill ${cls}`} style={{ width: `${value}%` }} />
      </span>
      <span className="num small">{value}</span>
    </span>
  );
}

function contractText(r: StaffRow) {
  if (!r.expires) return "–";
  return niceDate(r.expires);
}

/** Club > Staff: departments, profiles, contracts and hiring. Duties live on the Responsibilities screen. */
export default function StaffPanel({
  refresh,
  onChange,
}: {
  refresh: number;
  onChange: () => void;
  header?: CareerHeader;
}) {
  const [v, setV] = useState<StaffView | null>(null);
  const [section, setSection] = useState<Section>("overview");
  const [open, setOpen] = useState<Id | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [note, setNote] = useState<string | null>(null);

  const load = () =>
    staffApi
      .view()
      .then(setV)
      .catch((e) => setError(String(e)));
  useEffect(() => {
    load();
  }, [refresh]);

  if (!v)
    return error ? (
      <p className="error">{error}</p>
    ) : (
      <p className="muted">Loading…</p>
    );
  const all = v.departments.flatMap((d) => d.staff);
  const flagged = all.filter((r) => r.flags.length > 0).length;

  return (
    <div className="staff">
      <h2 className="screen-title">Staff</h2>
      {(note || error) && (
        <p className={error ? "error" : "office-note"}>{error ?? note}</p>
      )}
      <Tabs<Section> header
        value={section}
        onChange={setSection}
        tabs={[
          [
            "overview",
            "Overview",
            flagged || undefined,
            "Departments, ratings and warnings",
          ],
          [
            "contracts",
            "Contracts",
            v.expiring || undefined,
            "Wages, contract ends and renewals",
          ],
          ["hire", "Find staff", undefined, "Search for and hire new staff"],
        ]}
      />

      {section === "overview" && (
        <>
          <div className="staff-summary">
            <section className="card">
              <h4>Staff wages</h4>
              <p className="big">{money(v.staff_wages)} / wk</p>
              <p className="muted small">
                Players {money(v.player_wages)} / wk. Wage budget{" "}
                {money(v.wage_budget)} / wk,{" "}
                <span className={v.wage_room < 0 ? "negative" : ""}>
                  {money(v.wage_room)} free
                </span>
                .
              </p>
            </section>
            <section className="card staff-slots">
              <h4>Places</h4>
              <div>
                {v.slots.map((s) => (
                  <span
                    key={s.role}
                    className={`staff-slot ${s.have === 0 ? "empty" : ""}`}
                    data-tip={`${s.have} of the ${s.limit} the club may employ`}
                  >
                    {s.title} <b>{s.have}</b>/{s.limit}
                  </span>
                ))}
              </div>
            </section>
          </div>
          {v.departments.map((d) => (
            <section className="card staff-dept" key={d.department}>
              <div className="staff-dept-head">
                <h3>{d.title}</h3>
                <span
                  className="muted small"
                  data-tip="Average rating of the department's best people, against the other clubs in your division"
                >
                  Strength <Bar value={d.strength} /> {ordinal(d.rank)} of{" "}
                  {d.clubs} in the division
                </span>
              </div>
              {d.staff.length === 0 ? (
                <p className="muted small">
                  Nobody in this department. Hire someone on the Find staff tab.
                </p>
              ) : (
                <table className="clickable staff-table">
                  <thead>
                    <tr>
                      <th>Name</th>
                      <th>Job</th>
                      <th className="num">Age</th>
                      <th>Rating</th>
                      <th>Also does</th>
                      <th className="num">Wage</th>
                      <th>Contract</th>
                      <th></th>
                    </tr>
                  </thead>
                  <tbody>
                    {d.staff.map((r) => (
                      <tr key={r.id} onClick={() => setOpen(r.id)}>
                        <td>
                          <strong>{r.is_me ? r.name : <EntityLink kind="staff" id={r.id}>{r.name}</EntityLink>}</strong>
                          {r.is_me && (
                            <span className="muted small"> (you)</span>
                          )}
                          <div className="muted small">{r.nationality}</div>
                        </td>
                        <td>{r.role_title}</td>
                        <td className="num">{r.age}</td>
                        <td>
                          <Bar value={r.rating} />
                        </td>
                        <td className="small">
                          {[
                            ...r.duties,
                            ...r.coaches.map((c) => `${c} coaching`),
                          ].map((x) => (
                            <span key={x} className="staff-chip">
                              {x}
                            </span>
                          ))}
                        </td>
                        <td className="num">{r.wage ? money(r.wage) : "–"}</td>
                        <td className="small">{contractText(r)}</td>
                        <td className="small">
                          {r.flags.map((f) => (
                            <span key={f} className="staff-flag">
                              {f}
                            </span>
                          ))}
                        </td>
                      </tr>
                    ))}
                  </tbody>
                </table>
              )}
            </section>
          ))}
        </>
      )}

      {section === "contracts" && (
        <section className="card">
          <label
            className="check"
            data-tip="Off: staff whose contracts run out on 30 June leave, and you get warnings in January, April and June"
          >
            <input
              type="checkbox"
              checked={v.auto_renew}
              disabled={!v.can_manage}
              onChange={(e) =>
                staffApi
                  .autoRenew(e.target.checked)
                  .then(setV)
                  .catch((x) => setError(String(x)))
              }
            />
            Let the club secretary renew expiring staff contracts on the same
            terms
          </label>
          <table className="clickable staff-table">
            <thead>
              <tr>
                <th>Name</th>
                <th>Job</th>
                <th className="num">Wage</th>
                <th>Contract ends</th>
                <th className="num">Months left</th>
                <th></th>
              </tr>
            </thead>
            <tbody>
              {[...all]
                .filter((r) => r.role !== "manager")
                .sort((a, b) => (a.months_left ?? 999) - (b.months_left ?? 999))
                .map((r) => (
                  <tr key={r.id} onClick={() => setOpen(r.id)}>
                    <td>
                      <strong>{r.is_me ? r.name : <EntityLink kind="staff" id={r.id}>{r.name}</EntityLink>}</strong>
                    </td>
                    <td>{r.role_title}</td>
                    <td className="num">{r.wage ? money(r.wage) : "–"}</td>
                    <td>{contractText(r)}</td>
                    <td
                      className={`num ${r.months_left !== null && r.months_left < 6 ? "negative" : ""}`}
                    >
                      {r.months_left ?? "–"}
                    </td>
                    <td>
                      {v.can_manage && (
                        <button className="small secondary">
                          Talk contract
                        </button>
                      )}
                    </td>
                  </tr>
                ))}
            </tbody>
          </table>
        </section>
      )}

      {section === "hire" && (
        <StaffTab
          canAct={v.can_manage}
          hideMine
          onChange={() => {
            load();
            onChange();
          }}
        />
      )}

      {open !== null && (
        <ProfileDialog
          id={open}
          onClose={() => setOpen(null)}
          onDone={(msg, view) => {
            setNote(msg);
            if (view) setV(view);
            else load();
            onChange();
          }}
        />
      )}
    </div>
  );
}

function ProfileDialog({
  id,
  onClose,
  onDone,
}: {
  id: Id;
  onClose: () => void;
  onDone: (msg: string, view?: StaffView) => void;
}) {
  const [p, setP] = useState<StaffProfile | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [wage, setWage] = useState("");
  const [years, setYears] = useState(2);
  const [reply, setReply] = useState<string | null>(null);
  const [releasing, setReleasing] = useState(false);

  const load = () =>
    staffApi
      .profile(id)
      .then((x) => {
        setP(x);
        if (x.ask) {
          setWage(String(x.ask.wage));
          setYears(x.ask.years);
        }
      })
      .catch((e) => setError(String(e)));
  useEffect(() => {
    load();
  }, [id]);

  if (!p)
    return (
      <Modal onClose={onClose}>
        {error ? (
          <p className="error">{error}</p>
        ) : (
          <p className="muted">Loading…</p>
        )}
      </Modal>
    );
  const r = p.row;

  const renew = async () => {
    setError(null);
    const w = parseMoney(wage);
    if (w === null) {
      setError("Enter a weekly wage, e.g. 1500 or 1.5k.");
      return;
    }
    try {
      const res = await staffApi.renew(r.id, w, years);
      setReply(res.message);
      onDone(res.message, res.view);
      load();
    } catch (e) {
      setError(String(e));
    }
  };
  const move = async (role: StaffProfile["fits"][number]["role"]) => {
    setError(null);
    try {
      const res = await staffApi.changeRole(r.id, role);
      onDone(res.message, res.view);
      load();
    } catch (e) {
      setError(String(e));
    }
  };
  const release = async () => {
    setError(null);
    try {
      const msg = await recruitApi.releaseStaff(r.id);
      onDone(msg);
      onClose();
    } catch (e) {
      setError(String(e));
    }
  };

  return (
    <Modal title={r.name} onClose={onClose} size="wide">
      <div className="npc-portrait-row">
        <PortraitFrame
          target={{ kind: "staff", id: r.id }}
          width={92}
          label={r.name}
          fallback={<Face look={lookFromSeed(`staff-${r.id}`)} size={92} shirt="#3a4a5a" />}
        />
        <p className="muted">
          {r.role_title}, {r.age}, {r.nationality}. Reputation {r.reputation}.
          Prefers {p.preferred_formation}, {p.preferred_style} football.
        </p>
      </div>
      <p className="small">
        <strong>The job:</strong> {p.job}
        {p.can_do.length > 0 && (
          <>
            {" "}
            <span className="muted" data-tip="Hand these over on the Responsibilities screen (Club menu)">
              Can take on: {p.can_do.join(", ")}.
            </span>
          </>
        )}
      </p>
      {r.flags.length > 0 && (
        <p>
          {r.flags.map((f) => (
            <span key={f} className="staff-flag">
              {f}
            </span>
          ))}
        </p>
      )}
      <div className="staff-profile">
        <section>
          <AttributeSheet groups={p.sheet} />
        </section>
        <section>
          <h4>Fit for each job</h4>
          {[...p.fits]
            .sort((a, b) => b.rating - a.rating)
            .map((f) => (
              <div
                className={`staff-attr ${f.role === r.role ? "current" : ""}`}
                key={f.role}
              >
                <span>
                  {f.title}
                  {f.role === r.role && (
                    <span className="muted small"> (now)</span>
                  )}
                </span>
                <Bar value={f.rating} width={90} />
                {p.can_manage && f.open && (
                  <button
                    className="link small"
                    onClick={() => move(f.role)}
                    data-tip="Move him to this job"
                  >
                    Move
                  </button>
                )}
              </div>
            ))}
          {(r.duties.length > 0 || r.coaches.length > 0) && (
            <>
              <h4>Also does</h4>
              <ul className="staff-list">
                {r.duties.map((d) => (
                  <li key={d}>{d}</li>
                ))}
                {r.coaches.map((c) => (
                  <li key={c}>{c} coaching</li>
                ))}
              </ul>
            </>
          )}
        </section>
        <section>
          <h4>Contract</h4>
          <p>
            {r.wage ? `${money(r.wage)} a week` : "No contract"}
            {r.expires && `, until ${niceDate(r.expires)}`}.
          </p>
          {p.ask && p.can_manage && (
            <>
              <p className="muted small">
                Wants about {money(p.ask.wage)} a week for {p.ask.years}{" "}
                {p.ask.years === 1 ? "year" : "years"}. A longer deal lowers the
                weekly wage a little; a shorter one costs a little more a week.{" "}
                {p.ask.rounds_left === 0
                  ? "He will not talk again this season."
                  : `${p.ask.rounds_left} offers left this season.`}
              </p>
              <div className="row wrap">
                <label className="field">
                  <span>Wage per week</span>
                  <input
                    value={wage}
                    onChange={(e) => setWage(e.target.value)}
                  />
                </label>
                <label className="field">
                  <span>Years</span>
                  <select
                    value={years}
                    onChange={(e) => setYears(Number(e.target.value))}
                  >
                    {[1, 2, 3, 4].map((y) => (
                      <option key={y} value={y}>
                        {y}
                      </option>
                    ))}
                  </select>
                </label>
              </div>
              <div className="row">
                <button onClick={renew} disabled={p.ask.rounds_left === 0}>
                  Offer new contract
                </button>
              </div>
              {reply && <p className="office-note">{reply}</p>}
              <h4>Release</h4>
              <p className="muted small">
                The club pays off half of what is left on his contract:{" "}
                {money(p.release_cost)}.
              </p>
              <button
                className={releasing ? "danger" : "secondary"}
                onClick={() => (releasing ? release() : setReleasing(true))}
              >
                {releasing
                  ? `Confirm: release for ${money(p.release_cost)}`
                  : "Release"}
              </button>
            </>
          )}
        </section>
      </div>
      {error && <p className="error small">{error}</p>}
    </Modal>
  );
}
