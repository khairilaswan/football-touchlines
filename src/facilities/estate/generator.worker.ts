import { paintLayer } from "./generator";
import type { Mapped } from "./layers";

// Painting takes seconds of processor time in total. It must never hold up the page.
self.onmessage = ({ data }: MessageEvent<{ surface: Mapped; size: number }>) => {
  const maps = paintLayer(data.surface, data.size);
  self.postMessage(maps, { transfer: [maps.colour.buffer, maps.relief.buffer] });
};
