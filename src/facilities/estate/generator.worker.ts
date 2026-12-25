import { paintLayer } from "./generator";
import type { Mapped } from "./layers";
import { paintLeaves } from "./leaves";

// Painting takes seconds of processor time in total. It must never hold up the page.
self.onmessage = ({ data }: MessageEvent<{ surface: Mapped; size: number } | { leaves: number }>) => {
  if ("leaves" in data) {
    const sheet = paintLeaves(data.leaves);
    self.postMessage(sheet, { transfer: sheet.levels.flatMap(({ colour, slope }) => [colour.buffer, slope.buffer]) });
    return;
  }
  const maps = paintLayer(data.surface, data.size);
  self.postMessage(maps, { transfer: [maps.colour.buffer, maps.relief.buffer] });
};
