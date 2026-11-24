import type { Fact } from "../types";

/** Grouped label/value rows from the world database (identity, football background, looks). */
export default function Background({
  facts,
  groups,
}: {
  facts: Fact[] | undefined;
  groups?: string[];
}) {
  const list = (facts ?? []).filter((f) => !groups || groups.includes(f.group));
  const order = groups ?? [...new Set(list.map((f) => f.group))];
  return (
    <div className="background-grid">
      {order.map((g) => {
        const rows = list.filter((f) => f.group === g);
        if (rows.length === 0) return null;
        return (
          <section key={g} className="bg-card">
            <h3>{g}</h3>
            <dl className="bg-facts">
              {rows.map((f) => (
                <div key={f.label} className="bg-fact-row">
                  <dt>{f.label}</dt>
                  <dd>{f.value}</dd>
                </div>
              ))}
            </dl>
          </section>
        );
      })}
    </div>
  );
}
