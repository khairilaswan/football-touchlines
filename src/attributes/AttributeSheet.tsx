import "./attributes.css";
import { formatAttr, usePrefs } from "../ui/prefs";

/** Mirrors fsw-core attrs::SheetGroup. */
export interface SheetRow {
  label: string;
  value: number | null;
  text: string | null;
  tip: string;
}

export interface SheetGroup {
  title: string;
  rows: SheetRow[];
}

function tier(v: number) {
  return v >= 85
    ? "t5"
    : v >= 70
      ? "t4"
      : v >= 55
        ? "t3"
        : v >= 40
          ? "t2"
          : "t1";
}

/** Ratings, preferences and character of a person, in groups. */
export default function AttributeSheet({ groups }: { groups: SheetGroup[] }) {
  const [prefs] = usePrefs();
  const shown = groups.filter((g) => g.rows.length > 0);
  if (shown.length === 0) return null;
  return (
    <div className="attr-sheet">
      {shown.map((g) => (
        <section
          key={g.title}
          className={g.rows.every((r) => r.value === null) ? "text-group" : ""}
        >
          <h4>{g.title}</h4>
          {g.rows.map((r) => (
            <div
              key={r.label}
              className="attr-row"
              data-tip={r.tip || undefined}
            >
              <span>{r.label}</span>
              {r.value !== null ? (
                <span className={`v ${tier(r.value)}`}>{formatAttr(r.value, prefs.attrScale)}</span>
              ) : (
                <span className="txt">{r.text}</span>
              )}
            </div>
          ))}
        </section>
      ))}
    </div>
  );
}
