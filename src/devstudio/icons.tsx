/** Category icons for the Developer Studio (original line drawings). */
const PATHS: Record<string, string> = {
  pitch: "M3 5h18v14H3zM12 5v14M12 9.5a2.5 2.5 0 1 0 0 5 2.5 2.5 0 0 0 0-5zM3 9h3v6H3M21 9h-3v6h3",
  whistle: "M4 13a5 5 0 1 0 10 0 5 5 0 0 0-10 0zM9 8h11v4h-6M9 13h.01",
  board: "M4 4h16v12H4zM8 20l4-4 4 4M8 9l3 3 5-5",
  pulse: "M3 12h4l2-6 4 12 2-6h6",
  people: "M9 11a3 3 0 1 0 0-6 3 3 0 0 0 0 6zM3 20c0-3.3 2.7-6 6-6s6 2.7 6 6M17 11a2.5 2.5 0 1 0 0-5M21 20c0-2.6-1.6-4.8-4-5.6",
  mic: "M12 3a3 3 0 0 0-3 3v6a3 3 0 0 0 6 0V6a3 3 0 0 0-3-3zM5 11a7 7 0 0 0 14 0M12 18v3",
  clock: "M12 21a9 9 0 1 0 0-18 9 9 0 0 0 0 18zM12 7v5l3 2",
  feed: "M4 5h16v11H9l-5 4zM8 9h8M8 12h5",
  cone: "M9 4h6l4 15H5zM7.5 10h9M6.5 14h11M3 19h18",
  sprout: "M12 21v-8M12 13c0-4 3-7 8-7 0 4-3 7-8 7zM12 15c0-3-2.5-5.5-7-5.5 0 3 2.5 5.5 7 5.5z",
  cross: "M9 3h6v6h6v6h-6v6H9v-6H3V9h6z",
  swap: "M4 8h14l-3-3M20 16H6l3 3",
  coins: "M8 8a5 2 0 1 0 0 .01M3 8v4c0 1.1 2.2 2 5 2s5-.9 5-2V8M11 13.5v2.5c0 1.1 2.2 2 5 2s5-.9 5-2v-4c0-1.1-2.2-2-5-2-1 0-2 .1-2.7.4",
  briefcase: "M4 8h16v11H4zM9 8V5h6v3M4 13h16",
  building: "M3 20h18M4 20V9l5-3v14M9 20V4l11 5v11M13 11h3M13 14h3M13 17h3",
  trophy: "M7 4h10v5a5 5 0 0 1-10 0zM7 6H4a3 3 0 0 0 3 4m10-4h3a3 3 0 0 1-3 4M10 14h4v3h-4zM8 20h8",
  globe: "M12 21a9 9 0 1 0 0-18 9 9 0 0 0 0 18zM3 12h18M12 3c2.5 2.5 3.8 5.5 3.8 9s-1.3 6.5-3.8 9c-2.5-2.5-3.8-5.5-3.8-9S9.5 5.5 12 3z",
  spark: "M12 3v4M12 17v4M3 12h4M17 12h4M6 6l2.5 2.5M15.5 15.5 18 18M6 18l2.5-2.5M15.5 8.5 18 6",
  all: "M4 4h7v7H4zM13 4h7v7h-7zM4 13h7v7H4zM13 13h7v7h-7z",
  changed: "M4 20h4L19 9l-4-4L4 16zM14 6l4 4",
  search: "M10.5 17a6.5 6.5 0 1 0 0-13 6.5 6.5 0 0 0 0 13zM15.5 15.5 21 21",
  reset: "M4 12a8 8 0 1 0 3-6.3M4 4v4h4",
  copy: "M8 8h12v12H8zM4 16V4h12",
  match: "M13 2 4 14h7l-1 8 9-12h-7l1-8Z",
  studio: "M4 21v-7M4 10V3M12 21v-9M12 8V3M20 21v-5M20 12V3M2 14h4M10 8h4M18 16h4",
  layout: "M3 4h18v16H3zM9 4v16M9 11h12",
  plus: "M12 5v14M5 12h14",
  eye: "M2 12s4-7 10-7 10 7 10 7-4 7-10 7-10-7-10-7zM12 9a3 3 0 1 0 0 6 3 3 0 0 0 0-6z",
};

export default function StudioIcon({ name, size = 16 }: { name: string; size?: number }) {
  return (
    <svg className="ds-icon" width={size} height={size} viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth={1.7} strokeLinecap="round" strokeLinejoin="round" aria-hidden>
      <path d={PATHS[name] ?? PATHS.all} />
    </svg>
  );
}
