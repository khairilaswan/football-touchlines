import { useStudioArt } from "./art";

/** What a logo needs to know about its company. */
export interface LogoCompany {
  id: number;
  name: string;
  colours: string[];
}

/**
 * A company's logo: the Image Studio picture when there is one, otherwise a
 * drawn roundel with its initials in the brand colours.
 */
export default function SponsorLogo({ company, size = 32 }: { company: LogoCompany; size?: number }) {
  const art = useStudioArt({ kind: "sponsor", id: company.id }, "logo");
  const main = company.colours[0] ?? "#334";
  const second = company.colours[1] ?? "#fff";
  if (art) {
    return <img className="sponsor-logo" src={art.url} alt={company.name} width={size} height={size} style={{ objectFit: "contain", background: "#fff", borderRadius: 4 }} />;
  }
  const initials = company.name
    .split(/[\s&]+/)
    .filter((w) => /^[A-Za-z]/.test(w))
    .slice(0, 2)
    .map((w) => w[0].toUpperCase())
    .join("");
  return (
    <svg className="sponsor-logo" width={size} height={size} viewBox="0 0 32 32" aria-label={company.name}>
      <rect x="1" y="1" width="30" height="30" rx="7" fill={main} stroke={second} strokeWidth="1.5" />
      <text x="16" y="20.5" textAnchor="middle" fontSize={initials.length > 1 ? 12 : 15} fontWeight="700" fill={second} fontFamily="system-ui, sans-serif">
        {initials}
      </text>
    </svg>
  );
}
