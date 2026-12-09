import { resolveFlagCode } from "./flagCodes";
import "./intl.css";

/**
 * Bundled offline MIT-licensed official 4:3 vector flags from `flag-icons`.
 * Vite emits only the 4:3 SVGs into the bundle (no external CDN requests).
 */
const FLAG_SVGS = import.meta.glob<string>(
  "../../node_modules/flag-icons/flags/4x3/*.svg",
  { eager: true, import: "default", query: "?url" },
);

const FLAG_URL_BY_ISO: Record<string, string> = {};
for (const [filePath, url] of Object.entries(FLAG_SVGS)) {
  const match = filePath.match(/\/([^/]+)\.svg$/);
  if (match) {
    FLAG_URL_BY_ISO[match[1].toLowerCase()] = url;
  }
}

/**
 * Renders an official, high-precision 4:3 national flag SVG bundled offline via `flag-icons`.
 * Accepts FIFA 3-letter codes ("MAS", "SIN", "IND", "ENG", "USA"), ISO alpha-3 ("MYS", "SGP"),
 * ISO alpha-2 ("MY", "SG", "IN"), or a country name fallback via `title`.
 */
export default function Flag({
  code,
  size = 18,
  title,
}: {
  code: string;
  size?: number;
  title?: string;
}) {
  const iso = resolveFlagCode(code, title);
  const src = iso ? FLAG_URL_BY_ISO[iso] : undefined;
  const width = Math.max(10, Math.round((size * 4) / 3));
  const label = title ?? code;

  if (!src) {
    return (
      <svg
        className="flag flag-fallback"
        width={width}
        height={size}
        viewBox="0 0 24 18"
        role="img"
        aria-label={label}
      >
        {title && <title>{title}</title>}
        <rect width="24" height="18" rx="2" fill="#2c3543" />
        <rect x="0.5" y="0.5" width="23" height="17" rx="1.5" fill="none" stroke="rgba(255,255,255,0.22)" />
        <text
          x="12"
          y="12"
          textAnchor="middle"
          fill="#94a3b8"
          fontSize="7"
          fontWeight="700"
          fontFamily="system-ui, sans-serif"
        >
          {(code || "?").slice(0, 3).toUpperCase()}
        </text>
      </svg>
    );
  }

  return (
    <img
      className="flag flag-img"
      src={src}
      width={width}
      height={size}
      alt={label}
      title={title}
      draggable={false}
      decoding="async"
    />
  );
}
