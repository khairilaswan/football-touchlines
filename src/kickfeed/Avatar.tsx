import Crest from "../components/Crest";
import Face from "../components/Face";
import { useStudioArt } from "../studio/art";
import type { AuthorView } from "./types";

const FAN_COLOURS = ["#3b6ea8", "#7a4fb0", "#b0503b", "#2f8a6a", "#a8783b", "#4f5fb0", "#9a3f74", "#3f8a9a"];

function initials(name: string) {
  const parts = name.replace(/[^\p{L}\p{N} ]/gu, " ").trim().split(/\s+/);
  return ((parts[0]?.[0] ?? "?") + (parts.length > 1 ? parts[parts.length - 1][0] : "")).toUpperCase();
}

function hash(s: string) {
  let h = 0;
  for (let i = 0; i < s.length; i++) h = (h * 31 + s.charCodeAt(i)) | 0;
  return Math.abs(h);
}

/** A round picture for an account: crest, face (studio portrait when there is one), or initials. */
export default function Avatar({ a, size = 40, onClick }: { a: AuthorView; size?: number; onClick?: () => void }) {
  const studio = useStudioArt(a.who && a.author.kind !== "user" ? a.who : null, "face");
  let inner;
  if (a.author.kind === "club" && a.kit) {
    inner = <Crest club={a.club ?? undefined} seed={a.kit.crest} primary={a.kit.primary} secondary={a.kit.secondary} code={a.kit.code} size={size * 0.72} />;
  } else if (studio) {
    inner = <img src={studio.url} alt="" style={{ objectPosition: `${studio.focus[0]}% ${studio.focus[1]}%` }} />;
  } else if (a.look) {
    inner = <Face look={a.look} size={size * 1.15} shirt={a.kit?.primary} collar={a.kit?.secondary} />;
  } else {
    const bg = a.author.kind === "journalist" ? "#3a4250" : FAN_COLOURS[hash(a.key) % FAN_COLOURS.length];
    inner = (
      <span className="kf-initials" style={{ background: bg, fontSize: size * 0.38 }}>
        {initials(a.name)}
      </span>
    );
  }
  return (
    <button
      type="button"
      className={`kf-avatar kind-${a.author.kind} ${a.author.kind === "club" ? "crest" : ""}`}
      style={{ width: size, height: size }}
      onClick={onClick}
      title={a.name}
      tabIndex={onClick ? 0 : -1}
    >
      {inner}
    </button>
  );
}

/** The blue tick for verified accounts. */
export function Verified() {
  return (
    <svg className="kf-verified" width="14" height="14" viewBox="0 0 24 24" aria-label="Verified">
      <path fill="currentColor" d="M12 2l2.4 2.1 3.2-.4.9 3.1 2.9 1.5-1 3 1 3-2.9 1.5-.9 3.1-3.2-.4L12 22l-2.4-2.1-3.2.4-.9-3.1-2.9-1.5 1-3-1-3 2.9-1.5.9-3.1 3.2.4z" />
      <path fill="none" stroke="#fff" strokeWidth="2.2" strokeLinecap="round" strokeLinejoin="round" d="M8 12.3l2.7 2.7L16.2 9.5" />
    </svg>
  );
}

export function fmtCount(n: number) {
  if (n >= 1_000_000) return `${(n / 1_000_000).toFixed(n >= 10_000_000 ? 0 : 1)}M`;
  if (n >= 10_000) return `${Math.round(n / 1000)}K`;
  if (n >= 1000) return `${(n / 1000).toFixed(1)}K`;
  return String(n);
}
