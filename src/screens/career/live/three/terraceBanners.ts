import * as T from "three";
import type { Matchday, TeamEmotion } from "../../../../matchday";
import type { Seats } from "./supporters";

export function bannerText(end: TeamEmotion) {
  const player = end.response;
  if (player?.name && (player.kind === "chant" || player.kind === "ovation" || player.kind === "welcome"))
    return (player.kind === "welcome" ? "WELCOME BACK  " : "") + player.name.toUpperCase();
  if (end.campaign) return end.campaign.target === "board" ? "BOARD OUT" : "MANAGER OUT";
}

// Find a contiguous front rail. Never hang a banner across an aisle or
// across two sets of supporters. Authored grounds can have reversed rows.
function rail(groups: Seats[], side: number) {
  let lowest = Infinity;
  let place: T.Matrix4 | undefined;
  for (const { matrices, data } of groups) {
    let first = 0;
    for (let i = 0; i < matrices.length; i++) {
      if (data[4 * i + 1] !== side) { first = i + 1; continue; }
      const e = matrices[i].elements;
      if (i > first) {
        const prev = matrices[i - 1].elements;
        if (Math.abs(prev[13] - e[13]) > 0.16 || Math.hypot(e[12] - prev[12], e[14] - prev[14]) > 1.25) first = i;
      }
      if (i - first < 6 || e[13] >= lowest) continue;
      const a = matrices[i - 6].elements;
      const dx = e[12] - a[12], dz = e[14] - a[14];
      const sign = Math.sign(dx * e[10] - dz * e[8]);
      const angle = Math.atan2(-dz * sign, dx * sign);
      place = new T.Matrix4().makeRotationY(angle);
      place.setPosition((e[12] + a[12]) * 0.5 + 1.01 * Math.sin(angle), e[13] - 0.36,
        (e[14] + a[14]) * 0.5 + 1.01 * Math.cos(angle));
      lowest = e[13];
    }
  }
  return place;
}

export function terraceBanners(scene: T.Scene, groups: Seats[], colours: string[]) {
  if (typeof document === "undefined") return () => {};
  const flags = colours.map((colour, side) => {
    const place = rail(groups, side);
    if (!place) return;
    const canvas = document.createElement("canvas");
    canvas.width = 768;
    canvas.height = 144;
    const pen = canvas.getContext("2d");
    if (!pen) return;
    const map = new T.CanvasTexture(canvas);
    map.colorSpace = T.SRGBColorSpace;
    const cloth = new T.PlaneGeometry(3.78, 0.71, 32, 4);
    const vertices = cloth.attributes.position;
    const banner = new T.Mesh(cloth, new T.MeshLambertMaterial({ map }));
    banner.applyMatrix4(place);
    banner.visible = false;
    scene.add(banner);
    let previous = "";
    return (end?: TeamEmotion) => {
      const text = end && bannerText(end);
      banner.visible = !!text;
      if (!text || !end) return;
      if (text !== previous) {
        previous = text;
        pen.fillStyle = "#ece8d7";
        pen.fillRect(0, 0, 768, 144);
        pen.fillStyle = end.campaign ? "#ae201a" : colour;
        for (const y of [4, 128]) pen.fillRect(6, y, 756, 12);
        pen.font = "900 96px Arial, sans-serif";
        pen.fillStyle = "#17181c";
        pen.textAlign = "center";
        pen.fillText(text, 384, 107, 704);
        for (let i = 0; i < 768; i += 4) {
          pen.fillStyle = "rgba(20,16,12," + (0.06 + 0.055 * Math.sin(i * 0.094)) + ")";
          pen.fillRect(i, 0, 4, 144);
        }
        map.needsUpdate = true;
      }
      for (let i = 0; i < vertices.count; i++) {
        const u = cloth.attributes.uv.getX(i), v = cloth.attributes.uv.getY(i);
        const slack = Math.sin(u * Math.PI);
        vertices.setY(i, (v - 0.5) * 0.71 - 0.08 * slack);
        vertices.setZ(i, slack * (0.06 * Math.sin(21 * u + v - end.seconds * 2) + 0.035 * Math.sin(49 * u)));
      }
      vertices.needsUpdate = true;
      cloth.computeVertexNormals();
    };
  });
  return (day?: Matchday) => flags.forEach((flag, side) => flag?.(day?.teams[side]));
}
