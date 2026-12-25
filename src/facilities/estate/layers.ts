// What each wall, floor and roof is made of. Kept free of three.js, because
// the map generator reads the same table inside a small worker.
export interface Layer {
  /** Side of one square map, in metres. */
  metres: number;
  /** Mean linear colour of the map. The shader divides by it, so the colour given to a box stays its average colour. */
  albedo: [number, number, number];
  roughness: number;
  metalness: number;
  /** Scale of the stored slopes. 1 keeps the depth that the map was made with. */
  relief: number;
  /** Radius of the edges of a box, in metres. Without it, walls and slabs that meet stay one face. */
  edge?: number;
  /** Whole patterns across and up one map. Shifts by these steps keep bricks, joints and ribs aligned. */
  repeat: [number, number];
  /** What it is laid from: pieces across and up one map, shift of every second row, and how much their tones differ. */
  pieces?: [across: number, up: number, shift: number, tone: number];
  /** Grain follows the longer side of a face. Slabs of ground or turf share one world grid. Worn turf dries out. */
  lie?: "grain" | "ground" | "turf";
}

// The order is the order of the texture layers. Glass comes last, without a map.
export const layers = {
  paint: { metres: 1.4, albedo: [0.6, 0.6, 0.6], roughness: 0.46, metalness: 0, relief: 1, edge: 0.008, repeat: [64, 64] },
  brick: {
    metres: 1.8,
    albedo: [0.33, 0.18, 0.125],
    roughness: 0.88,
    metalness: 0,
    relief: 1,
    repeat: [8, 12],
    pieces: [8, 24, 0.5, 0.34],
  },
  render: { metres: 2, albedo: [0.58, 0.56, 0.52], roughness: 0.92, metalness: 0, relief: 1, repeat: [64, 64] },
  concrete: { metres: 2.4, albedo: [0.4, 0.39, 0.37], roughness: 0.86, metalness: 0, relief: 1, edge: 0.014, repeat: [16, 64] },
  paving: {
    metres: 2.4,
    albedo: [0.4, 0.385, 0.355],
    roughness: 0.85,
    metalness: 0,
    relief: 1,
    repeat: [4, 3],
    pieces: [4, 6, 0.5, 0.17],
    lie: "ground",
  },
  asphalt: { metres: 2.2, albedo: [0.13, 0.13, 0.132], roughness: 0.9, metalness: 0, relief: 1, repeat: [64, 64], lie: "ground" },
  rooftile: { metres: 2.4, albedo: [0.24, 0.215, 0.2], roughness: 0.82, metalness: 0, relief: 1, repeat: [8, 8], pieces: [8, 8, 0, 0.24] },
  cladding: {
    metres: 2,
    albedo: [0.6, 0.6, 0.6],
    roughness: 0.42,
    metalness: 0.15,
    relief: 1,
    edge: 0.006,
    repeat: [8, 2],
    pieces: [2, 2, 0, 0.05],
  },
  steel: { metres: 1, albedo: [0.56, 0.56, 0.56], roughness: 0.4, metalness: 0.65, relief: 1, edge: 0.006, repeat: [64, 64], lie: "grain" },
  timber: {
    metres: 1.2,
    albedo: [0.36, 0.225, 0.125],
    roughness: 0.66,
    metalness: 0,
    relief: 1,
    edge: 0.008,
    repeat: [8, 64],
    lie: "grain",
  },
  lawn: { metres: 1.6, albedo: [0.1, 0.17, 0.045], roughness: 0.93, metalness: 0, relief: 1, repeat: [64, 64], lie: "turf" },
  soil: { metres: 2, albedo: [0.17, 0.115, 0.07], roughness: 0.97, metalness: 0, relief: 1, repeat: [64, 64], lie: "ground" },
  bark: { metres: 1, albedo: [0.17, 0.13, 0.095], roughness: 0.95, metalness: 0, relief: 1, repeat: [64, 64] },
  rubber: {
    metres: 0.9,
    albedo: [0.12, 0.12, 0.125],
    roughness: 0.9,
    metalness: 0,
    relief: 1,
    edge: 0.01,
    repeat: [64, 64],
    lie: "ground",
  },
  tile: {
    metres: 1.2,
    albedo: [0.55, 0.55, 0.54],
    roughness: 0.24,
    metalness: 0,
    relief: 1,
    edge: 0.006,
    repeat: [4, 4],
    pieces: [4, 4, 0, 0.07],
  },
  fabric: { metres: 0.4, albedo: [0.42, 0.42, 0.42], roughness: 0.94, metalness: 0, relief: 1, edge: 0.03, repeat: [16, 16] },
  glass: { metres: 1, albedo: [0.5, 0.5, 0.5], roughness: 0.05, metalness: 0, relief: 0, repeat: [1, 1] },
} satisfies Record<string, Layer>;

export type Surface = keyof typeof layers;
export type Mapped = Exclude<Surface, "glass">;
export const surfaces = Object.keys(layers) as Surface[];
export const mapped = surfaces.slice(0, -1) as Mapped[];
