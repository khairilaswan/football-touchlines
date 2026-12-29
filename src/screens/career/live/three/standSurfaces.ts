import * as T from "three";
import type { Mapped, Surface } from "../../../../facilities/estate/layers";
import { surfaces } from "../../../../facilities/estate/layers";
import { palette } from "../../../../facilities/estate/materials";
import type { Quality } from "./quality";

// What the stands are made of. `buildStands` gives every box a colour, and
// this table turns the colour into brick, concrete, metal or glass, both in a
// match and on the club estate. Colours that are not listed are painted or
// plastic parts.

export const step = [0x85867f, 0x7b7d77],
  bank = 0x5d7a3c,
  skylight = 0xa9bfc7;
const colours: [Surface, number[]][] = [
  ["brick", [0x894a39]],
  ["concrete", [...step, 0xb5babc, 0x202938, 0x69717a, 0x434f61, 0x32404f, 0x111c29, 0xb8b5a9, 0xe9dcc0, 0x4a525a]],
  ["cladding", [0x43556a, 0x757c80, 0xb3bec5, 0x738394, 0x435068, 0x151f2b, 0x152132, 0x2b353f]],
  ["glass", [0x1d2b3a, 0x7a9eac, 0x384c58, 0x30495b, 0x203847]],
  ["timber", [0x6d767d]],
  ["lawn", [bank]],
  [
    "steel",
    [
      0x4e3830, 0x98aabb, 0x515c65, 0xb8bdc1, 0x9ba1a5, 0xb5b7b5, 0xb4bcc3, 0xabb4bf, 0xd1dae3, 0xa7b0b7, 0x92b8cc, 0xafb4b5, 0xb8bfc1,
      0x637486, 0x98a9b7, 0x758395, 0x81909e, 0x8a98a6, 0x657386, 0x919fad, 0x718196, 0x384552, 0xb2bdcb, 0x4a546b, 0x8191a7, 0xa2abb2,
      0xabb6b9, 0x414852,
    ],
  ],
];
const table = new Map(colours.flatMap(([surface, list]) => list.map((c) => [c, surface] as const)));
export const surfaceOf = (colour: number): Surface => table.get(colour) ?? "paint";

/** Metres from the middle of one seat to the next. */
export const seatPitch = 0.56;

/**
 * Rows of seats in one box. The shader cuts a row into moulded backs with gaps
 * between them, and melts them into their average before they get smaller than
 * a pixel, so a full bank costs one box and never shimmers.
 */
export function seatMaterial() {
  const m = new T.MeshLambertMaterial();
  m.onBeforeCompile = (shader) => {
    shader.vertexShader = shader.vertexShader
      .replace("#include <common>", "#include <common>\nvarying vec3 vSeat;\nflat varying float vRow;")
      .replace(
        "#include <begin_vertex>",
        `#include <begin_vertex>
        // Seats along the row, height on the back, and whether this side of the box shows a back.
        vSeat=vec3(((position.x+.5)*length(instanceMatrix[0].xyz)+.02)/${seatPitch.toFixed(2)},position.y+.5,abs(normal.z));
        vRow=dot(instanceMatrix[3].xyz,vec3(3.7,5.3,7.1));`,
      );
    shader.fragmentShader = shader.fragmentShader
      .replace("#include <common>", "#include <common>\nvarying vec3 vSeat;\nflat varying float vRow;")
      .replace(
        "#include <color_fragment>",
        `#include <color_fragment>
        {
          float pixel=fwidth(vSeat.x), far=smoothstep(.3,.9,pixel), up=max(0.,vSeat.y-.62)/.38;
          float across=abs(fract(vSeat.x)-.5)*2., edge=mix(1.,.86-.3*up*up,step(.5,vSeat.z));
          float gap=mix(smoothstep(edge-pixel,edge+pixel,across),1.-edge,far);
          float own=fract(sin(floor(vSeat.x)*12.9898+vRow)*43758.5453);
          // The shell curves around its sitter and fades a little differently on each seat.
          diffuseColor.rgb*=mix((.9+.26*vSeat.y-.2*across*across)*(.93+.16*own),1.,far);
          diffuseColor.rgb*=1.-.8*gap;
        }`,
      );
  };
  return m;
}

const needed: Mapped[] = ["paint", "brick", "concrete", "cladding", "steel", "timber", "lawn"];
/** Surface maps for a match. Its cameras stay further away than somebody who walks through the estate, so smaller maps do. */
const maps = { low: 0, medium: 256, high: 512, ultra: 512 } satisfies Record<Quality, number>;

/** The surfaces for the stands of one match. Low keeps flat colours and loads nothing. */
export function standFinish(quality: Quality, { night, wet }: { night: boolean; wet: boolean }) {
  const size = maps[quality];
  const coats = size
    ? palette(
        { maps: size, anisotropy: quality === "medium" ? 2 : 4, blend: false, rooms: quality !== "medium", near: 0 },
        () => {},
        { kinds: needed },
      )
    : undefined;
  const first = new T.MeshBasicMaterial({ colorWrite: false, polygonOffset: true, polygonOffsetFactor: 1, polygonOffsetUnits: 2 });
  // Lamps behind the windows, daylight in them, and the light that falls through clear roof panels.
  coats?.rooms.set(night ? 1.1 : 0.03, night ? 0.01 : 0.12, night ? 0.03 : 0.42);
  return {
    wet,
    /** Turn the flat boxes of one batch into their real materials. */
    dress(mesh: T.InstancedMesh | undefined, wear: number) {
      if (!mesh || !coats) return;
      const paints: number[] = mesh.userData.paints;
      const finish = new Float32Array(mesh.count * 2);
      paints.forEach((colour, i) => finish.set([surfaces.indexOf(surfaceOf(colour)), colour === skylight ? -1 : wear], i * 2));
      mesh.geometry.setAttribute("finish", new T.InstancedBufferAttribute(finish, 2));
      (mesh.material as T.Material).dispose();
      mesh.material = coats.box;
      // Most boxes stand behind others or behind the crowd. Their depth goes
      // first and their surface last, so it is only worked out where it shows.
      mesh.renderOrder = 1;
      const depth = new T.InstancedMesh(mesh.geometry, first, mesh.count);
      depth.instanceMatrix = mesh.instanceMatrix;
      depth.renderOrder = -1;
      mesh.parent?.add(depth);
    },
    dispose() {
      coats?.dispose();
      first.dispose();
    },
  };
}
export type StandFinish = ReturnType<typeof standFinish>;
