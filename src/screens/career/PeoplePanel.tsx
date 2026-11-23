import { useEffect, useState } from "react";
import { api, label, niceDate } from "../../api";
import type { FactLine, Knowledge, Person, Rel, Who } from "../../types";

const QUADRANTS: { key: "open" | "blind" | "hidden"; title: string; help: string }[] = [
  { key: "open", title: "Open", help: "They know it, and so do others." },
  { key: "blind", title: "Blind", help: "Others know it about them; they don't." },
  { key: "hidden", title: "Hidden", help: "They know it and keep it to themselves." },
];

function same(a: Who, b: Who) {
  return a.kind === b.kind && ("id" in a ? a.id : 0) === ("id" in b ? b.id : 0);
}

function RelRow({ title, r }: { title: string; r: Rel }) {
  return (
    <p className="small">
      <strong>{title}:</strong> trust {r.trust}, respect {r.respect}
      {r.rivalry > 0 ? `, rivalry ${r.rivalry}` : ""}
    </p>
  );
}

function Line({ f }: { f: FactLine }) {
  return (
    <li>
      <span className={`truth-${f.truth}`}>{f.text}</span>{" "}
      <span className="muted">
        · {niceDate(f.date, false)} · {label(f.topic)}
        {f.truth !== "true" ? ` · ${f.truth}` : ""}
        {f.share_at !== null ? ` · shares at trust ${f.share_at}` : ""}
      </span>
    </li>
  );
}

/** The "god view": who knows what, and how people feel about each other. */
export default function PeoplePanel({ refresh }: { refresh: number }) {
  const [query, setQuery] = useState("");
  const [people, setPeople] = useState<Person[]>([]);
  const [who, setWho] = useState<Who>({ kind: "user" });
  const [k, setK] = useState<Knowledge | null>(null);
  const [error, setError] = useState<string | null>(null);

  useEffect(() => {
    const t = setTimeout(() => api.knowledgePeople(query).then(setPeople).catch((e) => setError(String(e))), 200);
    return () => clearTimeout(t);
  }, [query, refresh]);

  useEffect(() => {
    api
      .knowledge(who)
      .then(setK)
      .catch((e) => setError(String(e)));
  }, [who, refresh]);

  return (
    <>
      <header className="page-head">
        <h1>Who knows what</h1>
      </header>
      <p className="muted small">
        A look behind the curtain: what each person knows, what is said about them, and what they keep to themselves. In a normal game you would only see
        your own column.
      </p>
      {error && <p className="error">{error}</p>}
      <div className="row tight wrap">
        <input placeholder="Find anyone: player, agent, reporter…" value={query} onChange={(e) => setQuery(e.target.value)} />
        <select
          value={people.findIndex((p) => same(p.who, who))}
          onChange={(e) => {
            const p = people[Number(e.target.value)];
            if (p) setWho(p.who);
          }}
        >
          {people.findIndex((p) => same(p.who, who)) < 0 && <option value={-1}>{k?.name ?? "…"}</option>}
          {people.map((p, i) => (
            <option key={i} value={i}>
              {p.name} · {p.role}
            </option>
          ))}
        </select>
      </div>
      {k && (
        <>
          <section className="card">
            <h3>{k.name}</h3>
            <p className="muted small">{k.role}</p>
            {k.who.kind !== "user" && (
              <>
                <RelRow title="Towards you" r={k.towards_you} />
                <RelRow title="You towards them" r={k.from_you} />
              </>
            )}
            {k.mood !== null && <p className="small">Mood {k.mood > 0 ? `+${k.mood}` : k.mood}</p>}
            <p className="small muted">{k.facts_total} facts in the world.</p>
          </section>
          <div className="quadrants">
            {QUADRANTS.map((q) => (
              <section key={q.key} className="card">
                <h3>
                  {q.title} <span className="muted small">({k.quadrants[q.key].length})</span>
                </h3>
                <p className="muted small">{q.help}</p>
                {k.quadrants[q.key].length === 0 ? (
                  <p className="muted small">Nothing.</p>
                ) : (
                  <ul>
                    {k.quadrants[q.key].slice(0, 40).map((f) => (
                      <Line key={f.id} f={f} />
                    ))}
                  </ul>
                )}
              </section>
            ))}
            <section className="card">
              <h3>
                Unknown <span className="muted small">({k.quadrants.unknown.length})</span>
              </h3>
              <p className="muted small">Truths nobody knows yet.</p>
              {k.quadrants.unknown.length === 0 ? (
                <p className="muted small">Nothing.</p>
              ) : (
                <ul>
                  {k.quadrants.unknown.map((u, i) => (
                    <li key={i}>{u}</li>
                  ))}
                </ul>
              )}
            </section>
          </div>
        </>
      )}
    </>
  );
}
