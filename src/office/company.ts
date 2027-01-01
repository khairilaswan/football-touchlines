import * as T from "three";
import { desk, placeOf, seatsFor } from "../home/desk";
import { yawOf } from "../home/plans";
import type { Piece } from "../home/types";
import type { Company } from "../home/viewer";
import { contactShadows } from "../screens/career/live/three/contactShadows";
import { presets, type Quality } from "../screens/career/live/three/quality";
import { badges, ground, type Club } from "../talk/press3d/board";
import { Guest, type Reaction, type Scene } from "../talk/press3d/guest";
import { dress, type Person } from "../talk/press3d/person";
import { forget, type Loaded } from "../talk/press3d/room";
import { JACKETS, KNITS, SHIRTS, SHOES, TROUSERS } from "../talk/press3d/plan";
import type { Visitor } from "./visitors";

// The people across the desk in a meeting.

/** What somebody wears who comes to the office. Those of the club come in its tracksuit. */
function worn({ kind, id }: Visitor, club: Club, chest: T.Texture): Pick<Person, "top" | "trousers" | "shoes" | "socks"> {
  const of = <V>(list: readonly V[]) => list[id % list.length];
  if (kind === "player" || kind === "staff")
    return {
      top: { kind: "zip", weave: "jersey", colour: ground(club), second: club.secondary, badges: chest },
      trousers: { weave: "chino", colour: "#1f2328" },
      shoes: ["#1d1f22", "#1d1f22", "#e8e8e3"],
      socks: "#1a1c1f",
    };
  const top = kind === "owner" || kind === "agent" ? of(JACKETS) : kind === "guardian" ? of(KNITS) : of(SHIRTS);
  return { top, trousers: TROUSERS[2], shoes: SHOES[1], socks: "#1d2024" };
}

/** Everybody takes a seat at the desk. `drawn` tells where each head is in the picture, from -1 to 1. */
export function receive(wardrobe: Loaded, club: Club, visitors: Visitor[], own: Piece, quality: Quality, still: boolean, drawn: (i: number, x: number, y: number) => void) {
  const q = presets[quality],
    // The light of the room falls only on the materials from Medium on.
    skin = q.detail ? q : presets.medium,
    group = new T.Group(),
    chest = badges(club, ground(club)),
    spots = seatsFor(visitors.length);
  const people = visitors.map((visitor, i) => {
    const { id, sex, look } = visitor,
      body = dress(wardrobe, q, skin, { seed: id, sex, look, ...worn(visitor, club, chest) }),
      [x, , z] = placeOf(own, [spots[i], 0, desk.visitors]),
      guest = new Guest({ x, z, floor: 0, seat: desk.seat, yaw: yawOf(own.turn) + Math.PI }, "listen", body, (id * 0.6180339887) % 1);
    group.add(body.mesh);
    return { guest, body };
  });
  const shadows = contactShadows(
    group,
    people.map((p) => p.body.mesh),
    [],
    [],
    { sun: 0, lamps: 0, direction: new T.Vector3(0, 1, 0), places: [] } as unknown as Parameters<typeof contactShadows>[4],
    true,
  );
  let time = 0,
    speaker = -1,
    until = 0;
  const above = new T.Vector3();
  const shared: Scene = { time: 0, manager: new T.Vector3(), heat: 0 };
  function step(dt: number, camera: T.PerspectiveCamera, focal: number) {
    time += dt;
    if (time > until) speaker = -1;
    shared.time = time;
    shared.manager.copy(camera.position);
    people.forEach(({ guest, body }, i) => {
      if (!body.mesh.visible) return;
      // They listen to each other as well.
      shared.asker = speaker >= 0 && speaker !== i ? people[speaker].guest.head : undefined;
      guest.step(dt, shared, still);
      body.detail((1.82 * focal) / Math.max(0.5, camera.position.distanceTo(guest.head)));
    });
    shadows();
    people.forEach(({ guest }, i) => {
      above.copy(guest.head).setY(guest.head.y + 0.2).project(camera);
      drawn(i, above.x, above.z > 1 ? Infinity : above.y);
    });
  }
  const company: Company = {
    group,
    materials: people.flatMap(({ body }) => body.materials).filter((m): m is T.MeshStandardMaterial => m instanceof T.MeshStandardMaterial),
    step,
    dispose() {
      people.forEach(({ body }) => body.dispose());
      group.traverse((o) => {
        // The bodies belong to the wardrobe. Only the shadows on the floor are left.
        if (o instanceof T.Mesh && !(o instanceof T.SkinnedMesh) && o.material instanceof T.ShaderMaterial) {
          o.geometry.dispose();
          o.material.dispose();
        }
      });
      chest.dispose();
      forget(wardrobe);
    },
  };
  return {
    /** For the picture of the office. It gives everything back when the picture goes. */
    company,
    /** From -1 (cannot stand the manager) to 1 (a friend). `null` is somebody who has left. */
    feel(moods: (number | null)[]) {
      moods.forEach((mood, i) => {
        people[i].body.mesh.visible = mood !== null;
        if (mood !== null) people[i].guest.warmth = mood;
      });
    },
    react(i: number, kind: Reaction, after: number, strength = 1) {
      people[i].guest.react(kind, time, after, strength);
    },
    speak(i: number, seconds: number) {
      people.forEach(({ guest }) => guest.quiet(time));
      people[i].guest.speak(time, seconds);
      speaker = i;
      until = time + seconds;
    },
    hush() {
      people.forEach(({ guest }) => guest.quiet(time));
      speaker = -1;
    },
  };
}
export type Reception = ReturnType<typeof receive>;
