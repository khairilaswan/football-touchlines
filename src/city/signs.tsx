import type { Venue } from "./types";

export const signs: Record<Venue, string> = {
  restaurant: "M7 3v8M4.5 3v5a2.5 2.5 0 0 0 5 0V3M7 11v10M17 21v-7M17 3c-3 2-3.5 7-1 11h1z",
  hotel: "M3 19V6M3 15h18v4M21 15v-2a3 3 0 0 0-3-3h-7v5M7 12a2 2 0 1 0 0-4 2 2 0 0 0 0 4z",
  estate_agent: "M14 10a4 4 0 1 0-4 4l8 8h3v-3l-7-7zM9 9.500h.01",
  car_dealer: "M3 16v-4l2-5h12l3 5v4zM5 16v2.500M18 16v2.500M3.500 12h16M7 14h.01M16 14h.01",
  pub: "M6 7h10v13H6zM16 10h3v7h-3M9 11v5M13 11v5M6 7a3 3 0 0 1 3-4 4 4 0 0 1 7 4",
  hospital: "M4 21V5a2 2 0 0 1 2-2h12a2 2 0 0 1 2 2v16M2 21h20M9 7v7M15 7v7M9 10.500h6M10 21v-3h4v3",
  golf_club: "M9 18V3l9 4-9 4M5 19c0-1 2-2 4-2s4 1 4 2-2 2-4 2-4-1-4-2zM18 19h.01",
};

export function Sign({ path, size = 14 }: { path: string; size?: number }) {
  return (
    <svg width={size} height={size} viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="2" strokeLinecap="round" strokeLinejoin="round" aria-hidden="true">
      <path d={path} />
    </svg>
  );
}
