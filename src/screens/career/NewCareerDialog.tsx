import { useEffect, useState } from "react";
import { api } from "../../api";
import type { CareerHeader, Id, Seat, SeatOptions, StaffJob } from "../../types";

import { EARLY_ACCESS_LOCK_TIP, isRoleAvailable } from "../../intro/roleOptions";

type Key = "both" | "manager" | "owner" | "director" | StaffJob | "footballer" | "agent" | "journalist";

const CLUB_SEATS: { key: Key; title: string; body: string }[] = [
  { key: "manager", title: "Manager", body: "Pick the team and the tactics. The owner sets the budget and the board can sack you." },
  { key: "owner", title: "Owner", body: "Set ticket prices, budgets and invest your own money. Hire and fire the manager; the AI picks the team." },
  { key: "both", title: "Owner and manager", body: "Run everything: the money, the stadium and the team you pick every week. Nobody can sack you." },
  {
    key: "director",
    title: "Director of football",
    body: "Run recruitment, contracts and the wage structure, and appoint the manager. Judged on squad value, wages and the board's confidence.",
  },
];

const STAFF: { key: StaffJob; title: string; body: string }[] = [
  { key: "coach", title: "First-team coach", body: "Set the weekly training focus. Players improve and your reputation grows." },
  { key: "scout", title: "Chief scout", body: "Set a brief, read the weekly reports and recommend players to the director." },
  { key: "physio", title: "Head physio", body: "Choose recovery plans: rush players back or protect them." },
  { key: "analyst", title: "Performance analyst", body: "Study each opponent and tell the manager where to hurt them." },
];

const PEOPLE: { key: Key; title: string; body: string }[] = [
  { key: "footballer", title: "Footballer", body: "One player's career: training, lifestyle, your agent, and which moves you take." },
  { key: "agent", title: "Agent", body: "Sign players, pitch them to clubs and push for the best wage. Earn a cut of everything." },
  { key: "journalist", title: "Journalist", body: "Cover this club: work sources, interview players and publish. The truth catches up with you." },
];

export default function NewCareerDialog({ clubId, onCancel, onStarted }: { clubId: Id; onCancel: () => void; onStarted: (h: CareerHeader) => void }) {
  const [seat, setSeat] = useState<Key>("manager");
  const [options, setOptions] = useState<SeatOptions | null>(null);
  const [person, setPerson] = useState<Id | null>(null);
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);

  useEffect(() => {
    api
      .seatOptions(clubId)
      .then(setOptions)
      .catch((e) => setError(String(e)));
  }, [clubId]);

  const pick = (k: Key) => {
    if (!isRoleAvailable(k)) return;
    setSeat(k);
    setPerson(null);
  };

  // People to choose from for the person seats.
  const choices =
    seat === "footballer" ? options?.players : seat === "agent" ? options?.agents : seat === "journalist" ? options?.journalists : undefined;
  const staffRow = options?.staff.find(([j]) => j === seat)?.[1];
  const chosen = person ?? choices?.[0]?.id ?? null;

  function build(): Seat | null {
    switch (seat) {
      case "both":
        return { owner: true, manager: true };
      case "manager":
        return { owner: false, manager: true };
      case "owner":
        return { owner: true, manager: false };
      case "director":
        return { owner: false, manager: false, director: true };
      case "coach":
      case "scout":
      case "physio":
      case "analyst":
        return staffRow ? { owner: false, manager: false, person: { kind: "staff", id: staffRow.id, job: seat } } : null;
      case "footballer":
      case "agent":
      case "journalist":
        return chosen !== null ? { owner: false, manager: false, person: { kind: seat, id: chosen } } : null;
    }
  }

  async function start() {
    const s = build();
    if (!s) {
      setError("Nobody is available for that role at this club.");
      return;
    }
    setBusy(true);
    setError(null);
    try {
      onStarted(await api.newCareer(clubId, s));
    } catch (e) {
      setError(String(e));
      setBusy(false);
    }
  }

  const group = (title: string, items: { key: Key; title: string; body: string }[]) => (
    <>
      <h3 className="seat-group">{title}</h3>
      <div className="seat-list">
        {items.map((s) => {
          const available = isRoleAvailable(s.key);
          return (
            <label
              key={s.key}
              className={`seat ${available && seat === s.key ? "active" : ""} ${available ? "" : "disabled"}`}
              aria-disabled={!available}
              data-tip={available ? undefined : EARLY_ACCESS_LOCK_TIP}
            >
              <input type="radio" name="seat" checked={available && seat === s.key} disabled={!available} onChange={() => pick(s.key)} />
              <div>
                <strong>{s.title}</strong>
                {!available && <span className="tag">Coming soon</span>}
                <p className="muted small">{s.body}</p>
              </div>
            </label>
          );
        })}
      </div>
    </>
  );

  return (
    <div className="modal-backdrop" onClick={onCancel}>
      <div className="modal wide" role="dialog" aria-label="Start a career" onClick={(e) => e.stopPropagation()}>
        <h2>Start a career</h2>
        <p className="muted">Choose who you are. Only Manager is available in Early Access — more roles unlock in later updates.</p>
        <div className="seat-columns">
          <div>{group("Run the club", CLUB_SEATS)}</div>
          <div>
            {group("Club staff", STAFF)}
            {group("A person in the game", PEOPLE)}
          </div>
        </div>
        {staffRow && (
          <p className="small">
            You will be <strong>{staffRow.name}</strong> ({staffRow.detail}).
          </p>
        )}
        {choices && (
          <label className="row tight small">
            Play as
            <select value={chosen ?? ""} onChange={(e) => setPerson(Number(e.target.value))}>
              {choices.map((c) => (
                <option key={c.id} value={c.id}>
                  {c.name} · {c.detail}
                </option>
              ))}
            </select>
          </label>
        )}
        {seat === "agent" && <p className="muted small">An agent works across the whole league; this club is the one you follow on the home screen.</p>}
        {error && <p className="error">{error}</p>}
        <div className="row end">
          <button className="secondary" onClick={onCancel} disabled={busy}>
            Cancel
          </button>
          <button onClick={start} disabled={busy || !options}>
            {busy ? "Setting up the season…" : "Start career"}
          </button>
        </div>
      </div>
    </div>
  );
}
