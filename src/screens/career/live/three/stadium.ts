import * as T from "three";
import { broadcastLens } from "./lens";
import type { LiveStart, MatchEvent, PlayedMatch } from "../../../../types";
import type { MatchActors, MatchFrame, Pitch } from "../matchFrame";
import { resolveAwayKit } from "../kitColors";
import { buildPitch, ballMesh } from "./pitch";
import { buildStands } from "./stands";
import { buildPlayers } from "./players";
import { drawOverlays, heatLayer, type ViewOptions } from "./overlays";
export { loadStadiumArt } from "./surfaces";
import { randomStream, texture, type StadiumArt } from "./surfaces";

export type CameraMode = "broadcast" | "end" | "aerial" | "touchline";
const clamp = T.MathUtils.clamp;

function cameraOperator(camera: T.PerspectiveCamera) {
  const target = new T.Vector3();
  let previous: CameraMode | undefined;
  return (mode: CameraMode, f: MatchFrame, aspect: number, dt: number) => {
    const { L, W, bm, bym, bz } = f;
    // Smooth a short window of the recorded track. Ignore resets (e.g. a
    // kick-off after a goal) so that the lens never pans across a cut.
    const focus = new T.Vector3(bm, 0.86 + bz * 0.34, bym);
    let sum = 1;
    for (let k = f.f0 - 2; k <= f.f0 + 3; k++) {
      if (k < 0 || k >= f.total) continue;
      const x = f.fx(f.at(k, 0) / 10),
        z = f.fy(f.at(k, 1) / 10);
      if (Math.hypot(x - bm, z - bym) > 10) continue;
      const weight = Math.max(0, 1 - Math.abs(k - f.viewFrame) / 3);
      focus.x += x * weight;
      focus.z += z * weight;
      sum += weight;
    }
    focus.x /= sum;
    focus.z /= sum;
    const close = mode === "touchline";
    const alpha = 1 - Math.exp(-dt * (close ? 10 : 5.6));
    if (previous !== mode || dt < 0 || target.distanceTo(focus) > 22) target.copy(focus);
    else target.lerp(focus, alpha);
    previous = mode;
    const { x, y, z } = target;
    camera.aspect = aspect;
    let vertical = 0;
    if (mode === "aerial") {
      camera.position.set(L / 2, 105, W / 2 + 37);
      camera.lookAt(L / 2, 0, W / 2 + 3);
      const near = Math.hypot(105, 37) - W * 0.2;
      vertical = 2 * Math.atan(Math.max((L + 17) / aspect, W + 14) / (near * 2));
    } else {
      if (mode === "end") {
        camera.position.set(-5.1, 10 + x * 0.11, W / 2 + (z - W / 2) * 0.3);
      } else if (close) {
        // Move along the field side of the boards when play comes near.
        const shift = clamp(z - W + 17, 0, 17);
        camera.position.set(x - Math.tanh((x - L / 2) / 18) * (4 + shift * 0.7), 2.63 + shift * 0.24, Math.min(W + 3.1, z + 20));
      } else {
        camera.position.set(x * 0.63 + L * 0.185, 15, Math.min(W + 7, z + 39));
      }
      camera.lookAt(x, y, z);
      const distance = camera.position.distanceTo(target);
      const span = mode === "end" ? clamp(17 + distance * 0.67, 23, 62) : close ? 14.6 : 44;
      vertical = 2 * Math.atan(span / (2 * distance * clamp(aspect, 1.16, 2.12)));
      // Include high clearances as well as the patch of turf below them.
      vertical = Math.max(vertical, 2 * Math.atan((bz * 0.52 + 1.98) / distance));
    }
    camera.fov = clamp(T.MathUtils.radToDeg(vertical), 14, 100);
    camera.updateProjectionMatrix();
    camera.updateMatrixWorld();
  };
}

function atmosphere(scene: T.Scene, L: number, W: number, weather: string, night: boolean) {
  const cloudy = ["overcast", "rain", "snow"].includes(weather);
  scene.background = new T.Color(night ? 0x101934 : cloudy ? 0xb5c7d4 : 0x90c5ed);
  scene.fog = new T.Fog(night ? 0x27304a : cloudy ? 0xa5b2bf : 0x8da5bf, cloudy ? 26 : 38, cloudy ? 210 : 302);
  const key = new T.DirectionalLight(night ? 0xe6f3ff : 0xfff6df, cloudy ? 1.65 : 3.25);
  key.position.set(L / 2 - 49, 65, W / 2 - 36);
  key.target.position.set(L / 2, 0, W / 2);
  key.castShadow = true;
  const d = Math.hypot(L, W) * 0.54;
  Object.assign(key.shadow.camera, { left: -d, right: d, top: d, bottom: -d, near: 1, far: 205 });
  key.shadow.camera.updateProjectionMatrix();
  key.shadow.mapSize.set(2048, 2048);
  key.shadow.normalBias = 0.006;
  key.shadow.bias = -0.000034;
  scene.add(key, key.target, new T.HemisphereLight(night ? 0xddeaff : 0xe3eeff, 0xc4bc8c, cloudy ? 1.96 : 1.38));
  const fill = new T.DirectionalLight(0xc7dbf9, night ? 1.18 : 0.46);
  fill.position.set(25, 25, 48);
  scene.add(fill);
  if (weather !== "snow" && weather !== "rain") return () => {};
  const snow = weather === "snow";
  const geo = new T.BufferGeometry(),
    rng = randomStream(273);
  const points = new Float32Array((snow ? 2900 : 4800) * 3);
  for (let i = 0; i < points.length; i += 3) {
    points[i] = rng() * (L + 10) - 5;
    points[i + 1] = rng() * 22;
    points[i + 2] = rng() * (W + 10) - 5;
  }
  const position = new T.BufferAttribute(points.slice(), 3);
  geo.setAttribute("position", position);
  const drops = new T.Points(
    geo,
    new T.PointsMaterial({ color: 0xeaf6ff, transparent: true, opacity: snow ? 0.8 : 0.36, size: snow ? 0.095 : 0.05, depthWrite: false }),
  );
  scene.add(drops);
  return (time: number) => {
    for (let i = 0; i < points.length; i += 3) {
      const y = T.MathUtils.euclideanModulo(points[i + 1] - time * (snow ? 1.5 : 13), 22);
      position.setXYZ(i / 3, points[i] - y * 0.2, y, points[i + 2]);
    }
    position.needsUpdate = true;
  };
}

function contactShadows(scene: T.Scene, boots: T.Bone[], centres: T.Vector3[]) {
  const map = texture(64, 64, (g) => {
    const grad = g.createRadialGradient(32, 32, 0, 32, 32, 32);
    grad.addColorStop(0, "#000e09cb");
    grad.addColorStop(0.45, "#00120660");
    grad.addColorStop(1, "#00140600");
    g.fillStyle = grad;
    g.fillRect(0, 0, 64, 64);
  });
  const shadows = new T.InstancedMesh(
    new T.PlaneGeometry(1, 1).rotateX(-Math.PI / 2),
    new T.MeshBasicMaterial({ map, transparent: true, depthWrite: false }),
    26 + boots.length,
  );
  shadows.frustumCulled = false;
  scene.add(shadows);
  const m = new T.Matrix4(),
    foot = new T.Vector3();
  return (f: MatchFrame, actors: MatchActors) => {
    shadows.count = 0;
    const add = (x: number, z: number, r: number) =>
      shadows.setMatrixAt(shadows.count++, m.makeScale(r, 1, r * 0.76).setPosition(x, 0.018, z));
    f.coords.forEach((p, i) => {
      if (p) add(centres[i].x, centres[i].z, 1.09);
    });
    // Tight, height-weighted occlusion follows each planted boot.
    boots.forEach((boot, j) => {
      if (j < 44 && !f.coords[j >> 1]) return;
      foot.set(0, -0.078, 0.055);
      boot.localToWorld(foot);
      if (foot.y < 0.13) add(foot.x, foot.z, 0.42 * (1 - clamp(foot.y / 0.13, 0, 1)));
    });
    const o = actors.officials;
    add(o.refX, o.refY, 1.15);
    add(o.ar1X, -1.55, 1.15);
    add(o.ar2X, f.W + 1.55, 1.15);
    add(f.bm, f.bym, 0.44 + Math.min(1, f.bz * 0.23));
    shadows.instanceMatrix.needsUpdate = true;
  };
}

export function createStadium(match: LiveStart | PlayedMatch, pitch: Pitch, onError: (error: unknown) => void, art: StadiumArt) {
  const { pitch_length: L, pitch_width: W } = pitch;
  const { home, away } = match;
  const { visuals } = match;
  const night = visuals
    ? visuals.kickoff >= 18 * 60
    : "atmosphere" in match && (match.atmosphere === "electric" || match.atmosphere === "cauldron");
  const attendance = "fixture" in match ? match.fixture?.result : match;
  const weather = String(match.weather).toLowerCase();
  const scene = new T.Scene(),
    camera = new T.PerspectiveCamera(36, 1, 0.15, 365);
  const renderer = new T.WebGLRenderer({ antialias: false, powerPreference: "high-performance" });
  const canvas = renderer.domElement;
  renderer.shadowMap.enabled = true;
  renderer.shadowMap.type = T.PCFSoftShadowMap;
  canvas.addEventListener("webglcontextlost", onError);
  const lens = broadcastLens(renderer, camera);
  let disposed = false;
  function dispose() {
    if (disposed) return;
    disposed = true;
    canvas.removeEventListener("webglcontextlost", onError);
    const resources = new Set<{ dispose(): void }>();
    scene.traverse((object) => {
      if (object instanceof T.SkinnedMesh) resources.add(object.skeleton);
      if (object instanceof T.InstancedMesh) resources.add(object);
      if (object instanceof T.Light) resources.add(object);
      if (object instanceof T.Mesh || object instanceof T.Points || object instanceof T.Line) {
        resources.add(object.geometry);
        const materials = Array.isArray(object.material) ? object.material : [object.material];
        for (const material of materials) {
          resources.add(material);
          if (material.map) resources.add(material.map);
        }
      }
    });
    resources.forEach((r) => r.dispose());
    lens.dispose();
    renderer.dispose();
    if (!renderer.getContext().isContextLost()) renderer.forceContextLoss();
    canvas.remove();
  }
  try {
    const people = new Map([...home.starters, ...away.starters, ...home.bench, ...away.bench].map((p) => [p.id, p]));
    const colours = [home.kit_primary, resolveAwayKit(home.kit_primary, away.kit_primary, away.kit_secondary).primary];
    const weatherFx = atmosphere(scene, L, W, weather, night);
    const crowd = buildStands(scene, { ...match, ...attendance }, L, W, night, art.crowd);
    const players = buildPlayers(scene, home, away, art.faces, visuals?.looks);
    const pitchFx = buildPitch(scene, L, W, weather, match.conditions?.pitch ?? 75, night, art.turf, visuals?.surface);
    const heat = heatLayer(scene, L, W);
    const follow = cameraOperator(camera);
    const shadow = contactShadows(scene, players.boots, players.centres);
    const ball = ballMesh(weather === "snow");
    scene.add(ball);
    let last = -1,
      flip = false;
    const spin = new T.Vector3(),
      targetBall = new T.Vector3();
    function draw(
      mode: CameraMode,
      ctx: CanvasRenderingContext2D,
      f: MatchFrame,
      actors: MatchActors,
      events: MatchEvent[],
      opts: ViewOptions,
    ) {
      const { width, height } = opts;
      if (disposed || width < 1 || height < 1) return [];
      try {
        const ratio = Math.min(window.devicePixelRatio || 1, 1.65, Math.sqrt(2600000 / (width * height)));
        const hud = ctx.canvas;
        if (
          hud.width !== Math.round(width * ratio) ||
          hud.height !== Math.round(height * ratio) ||
          canvas.style.width !== width + "px" ||
          canvas.style.height !== height + "px"
        ) {
          hud.width = Math.round(width * ratio);
          hud.height = Math.round(height * ratio);
          hud.style.width = width + "px";
          hud.style.height = height + "px";
          renderer.setPixelRatio(ratio);
          renderer.setSize(width, height);
        }
        ctx.setTransform(ratio, 0, 0, ratio, 0, 0);
        const time = f.viewFrame / f.fps;
        const dt = last < 0 || time < last || time - last > 0.7 || flip !== f.flip ? -1 : time - last;
        last = time;
        flip = f.flip;
        follow(mode, f, width / height, dt);
        players.step(f, actors, events, dt);
        if (dt < 0) ball.quaternion.identity();
        else {
          spin.set(f.bym - ball.position.z, 0, ball.position.x - f.bm);
          const angle = spin.length() / 0.119;
          if (angle > 0) ball.rotateOnWorldAxis(spin.normalize(), angle);
        }
        // Keep the ball legible in compact windows and the high aerial view.
        const metresPerPixel =
          (2 * camera.position.distanceTo(targetBall.set(f.bm, f.bz, f.bym)) * Math.tan(T.MathUtils.degToRad(camera.fov / 2))) / height;
        const radius = clamp(2.6 * metresPerPixel, 0.119, 0.36);
        ball.scale.setScalar(radius / 0.119);
        ball.position.set(f.bm, radius + f.bz, f.bym);
        const goal = events.find((e) => e.kind.type === "goal" && e.frame <= f.viewFrame && f.viewFrame - e.frame < f.fps * 6);
        crowd(time, goal?.team ?? -1, goal ? time - goal.frame / f.fps : 10);
        pitchFx(f);
        shadow(f, actors);
        heat(opts.heat, f.flip);
        weatherFx(time);
        lens.render(scene, mode, camera.position.distanceTo(targetBall));
        return drawOverlays(ctx, camera, f, actors, opts, people, colours);
      } catch (error) {
        onError(error);
        return [];
      }
    }
    return { canvas, draw, dispose };
  } catch (error) {
    dispose();
    throw error;
  }
}
