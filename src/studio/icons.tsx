/** Line icons for the image studio (original drawings, 24 x 24). */
const P: Record<string, string> = {
  portrait: "M12 12a4 4 0 1 0 0-8 4 4 0 0 0 0 8zM4 21c0-4.4 3.6-7 8-7s8 2.6 8 7",
  action: "M13 4a2 2 0 1 0 0 .01M9 21l3-6 3 2v4M7 12l3-4 4 1 3 3M17 18a3 3 0 1 0 0 .01",
  celebration: "M12 7a2 2 0 1 0 0-.01M5 4l4 6h6l4-6M10 10l-1 11M14 10l1 11M3 9l1 1M20 9l1-1M7 2l.5 1M17 2l-.5 1",
  pose: "M12 7a3 3 0 1 0 0-.01M6 21v-6c0-2 2-4 6-4s6 2 6 4v6M8 14h8",
  background: "M3 5h18v14H3zM3 15l5-5 4 4 3-3 6 6M16 9a1.5 1.5 0 1 0 0-.01",
  press: "M5 18h14M8 18v-5a4 4 0 0 1 8 0v5M12 9V4M10 4h4M19 9l2-1M5 9 3 8",
  crest: "M12 3 4 6v6c0 5 4 8 8 9 4-1 8-4 8-9V6zM9 11l2 2 4-4",
  logo: "M4 8h16v8H4zM7 11h2m2 0h2m2 0h2M7 13h10",
  kit: "M8 3 4 5 2 10l4 1v10h12V11l4-1-2-5-4-2c-1 2-2.5 3-4 3S9 5 8 3z",
  stadium: "M2 18c0-4 4.5-7 10-7s10 3 10 7M2 18h20M5 11V6m14 5V6M4 6h2m12 0h2M8 18v-3m8 3v-3",
  facility: "M3 20h18M4 20V9l5-3v14M9 20V4l11 5v11M13 11h3M13 14h3M13 17h3",
  sparkle: "M12 3l1.8 5.2L19 10l-5.2 1.8L12 17l-1.8-5.2L5 10l5.2-1.8zM19 16l.8 2.2L22 19l-2.2.8L19 22l-.8-2.2L16 19l2.2-.8zM5 2l.6 1.4L7 4l-1.4.6L5 6l-.6-1.4L3 4l1.4-.6z",
  wand: "M4 20 16 8M14 6l4 4M18 3v3M21 6h-3M20 12v2M11 2h2",
  upload: "M12 16V4M7 9l5-5 5 5M4 16v4h16v-4",
  download: "M12 4v12M7 11l5 5 5-5M4 20h16",
  settings: "M12 15a3 3 0 1 0 0-6 3 3 0 0 0 0 6zM4 12h2M18 12h2M12 4v2M12 18v2M6.3 6.3l1.4 1.4M16.3 16.3l1.4 1.4M6.3 17.7l1.4-1.4M16.3 7.7l1.4-1.4",
  close: "M6 6l12 12M18 6 6 18",
  minimise: "M5 17h14",
  stop: "M7 7h10v10H7z",
  bolt: "M13 2 4 14h7l-1 8 9-12h-7z",
  star: "M12 3l2.7 5.6 6.1.9-4.4 4.3 1 6.1L12 17l-5.4 2.9 1-6.1L3.2 9.5l6.1-.9z",
  focus: "M4 8V4h4M16 4h4v4M20 16v4h-4M8 20H4v-4M12 10v4M10 12h4",
  info: "M12 21a9 9 0 1 0 0-18 9 9 0 0 0 0 18zM12 11v5M12 7.5v.5",
  trash: "M4 7h16M9 7V4h6v3M6 7l1 13h10l1-13M10 11v6M14 11v6",
  check: "M5 12l5 5L20 7",
  search: "M11 18a7 7 0 1 0 0-14 7 7 0 0 0 0 14zM20 20l-4-4",
  layers: "M12 3 3 8l9 5 9-5zM3 13l9 5 9-5M3 17.5l9 5 9-5",
  suit: "M8 3h8l3 4-3 14H8L5 7zM12 3v6l-2 3M12 9l2 3M10 21l2-9 2 9",
  trophy: "M7 4h10v5a5 5 0 0 1-10 0zM7 6H4a3 3 0 0 0 3 4m10-4h3a3 3 0 0 1-3 4M10 14h4v3h-4zM8 20h8",
  night: "M20 14A8 8 0 1 1 10 4a6 6 0 0 0 10 10z",
  camera: "M4 7h4l2-3h4l2 3h4v12H4zM12 17a4 4 0 1 0 0-8 4 4 0 0 0 0 8z",
};

export function StudioIcon({ name, size = 18 }: { name: string; size?: number }) {
  const d = P[name] ?? P.sparkle;
  return (
    <svg width={size} height={size} viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="1.8" strokeLinecap="round" strokeLinejoin="round" aria-hidden="true">
      <path d={d} />
    </svg>
  );
}
