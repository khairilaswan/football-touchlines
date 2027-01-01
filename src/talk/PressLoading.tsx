import "./pressFloor.css";

/** Rows of the press from the back to the front: how big, how high, and how many people. */
const ROWS = [
  { size: 0.62, y: 92, n: 9, gap: 42 },
  { size: 0.82, y: 124, n: 8, gap: 55 },
  { size: 1.08, y: 166, n: 7, gap: 70 },
];
/** In which order they come in: here and there, and not from left to right. */
const SEATS = ROWS.flatMap((row, r) => Array.from({ length: row.n }, (_, i) => ({ ...row, r, x: 240 + (i - (row.n - 1) / 2) * row.gap, when: (i * 5 + r * 3) % 11 })));

/** The press takes its seats until the room is there, and then makes way for it. */
export function PressLoading({ text, done = false, stopped = false }: { text: string; done?: boolean; stopped?: boolean }) {
  return (
    <div className={`press-loading${done ? " is-done" : ""}${stopped ? " is-stopped" : ""}`} role="status" aria-hidden={done || undefined}>
      <svg viewBox="0 0 480 210" aria-hidden="true">
        <defs>
          <linearGradient id="press-beam" x1="0" y1="0" x2="0" y2="1">
            <stop offset="0" stopColor="#dfe9f7" stopOpacity=".34" />
            <stop offset="1" stopColor="#dfe9f7" stopOpacity="0" />
          </linearGradient>
        </defs>
        <path className="beam" d="M150 0 L96 190 L224 190 Z" fill="url(#press-beam)" />
        <path className="beam is-right" d="M330 0 L256 190 L384 190 Z" fill="url(#press-beam)" />
        {SEATS.map(({ r, x, y, size, when }, i) => (
          <g key={i} transform={`translate(${x} ${y}) scale(${size})`}>
            <rect className="chair" x="-17" y="6" width="34" height="26" rx="6" />
            <g className={`person row-${r}`} style={{ animationDelay: `${when * 0.16}s` }}>
              <path d="M-21 32 C-21 11 -12 4 0 4 C12 4 21 11 21 32 Z" />
              <ellipse cx="0" cy="-8" rx="9" ry="10.5" />
            </g>
          </g>
        ))}
      </svg>
      <p>{text}</p>
      <span className="bar" aria-hidden="true">
        <i />
      </span>
    </div>
  );
}

/** Where the words will be, before there are any. */
export function PressWordsLoading() {
  return (
    <div className="press-words-loading" role="status">
      <p className="small muted">Preparing the first question…</p>
      {[0, 1, 2].map((i) => (
        <div key={i} className="ghost" aria-hidden="true">
          <i />
          <span>
            <b />
            <b />
          </span>
        </div>
      ))}
    </div>
  );
}
