import { selectAngle, followSlot, lead, specialShot, lineUp, huddlePose, type Angle, type CameraMode } from "./director";
import { drawBroadcast } from "./television";
export type { CameraMode } from "./director";
import { matchPulse } from "./atmosphere";
import { touchline } from "./touchline";
import { ballResponse } from "../impacts";
import * as T from "three";
import { broadcastLens } from "./lens";
import type { LiveStart, MatchEvent, PlayedMatch } from "../../../../types";
import type { MatchActors, MatchFrame, Pitch } from "../matchFrame";
import { resolveAwayKit } from "../kitColors";
import { buildPitch, ballMesh } from "./pitch";
import { buildStands } from "./stands";
import { buildPlayers } from "./players";
import { drawOverlays, heatLayer, type ViewOptions } from "./overlays";
import { loadStadiumArt } from "./art";
import { loadAthlete, type AthleteArt } from "./athleteModel";
import { lights } from "./lighting";
import { minuteParts } from "../presentation";
import { presets, ResolutionGovernor, pixelRatio, type Quality } from "./quality";
import { randomStream, texture } from "./surfaces";

const clamp = T.MathUtils.clamp;

function cameraOperator(camera: T.PerspectiveCamera) {
  const target = new T.Vector3();
  let previous: Angle | undefined;
  let end = 0,
    spanNow = 44,
    direction = 1;
  return (mode: Angle, f: MatchFrame, aspect: number, dt: number, automatic: boolean, opts: ViewOptions) => {
    const { L, W, bm, bym, bz } = f;
    // Smooth a short window of the recorded track. Ignore resets (e.g. a
    // kick-off after a goal) so that the lens never pans across a cut.
    const focus = new T.Vector3(bm, 0.86 + bz * 0.34, bym);
    let sum = 1;
    for (let k = f.f0 - 2; k <= f.f0 + (automatic ? 0 : 3); k++) {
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
    let requested = 44;
    if (automatic && mode === "broadcast") {
      const ahead = lead(f);
      focus.x = clamp(focus.x + ahead.x, -1, L + 1);
      focus.z = clamp(focus.z + ahead.z, -1, W + 1);
      requested = clamp(31 + Math.min(bm, L - bm) * 0.26 + ahead.speed * 0.56, 32, 53);
    }
    const reset = previous !== mode || dt < 0;
    spanNow = reset ? requested : spanNow + (requested - spanNow) * (1 - Math.exp(-dt * 2.2));
    if (mode === "follow") {
      const i = followSlot(f, opts.focus?.actor_id);
      const player = f.coords[i];
      if (player) {
        focus.set(player.xm, 1.13, player.ym);
        const facing = player.team === Number(f.flip) ? 1 : -1;
        direction = reset ? facing : direction + (facing - direction) * (1 - Math.exp(-dt * 3));
      }
    }
    if (reset || bm < L * 0.38 || bm > L * 0.62) end = bm > L / 2 ? L : 0;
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
      if (mode === "follow") {
        camera.position.set(x - direction * 5.4, 3.6, z + 4.4);
      } else if (mode === "goalLine") {
        camera.position.set(end + (end === 0 ? -1 : 1) * 1.15, 3.42, W + 4);
      } else if (mode === "end") {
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
      const span =
        mode === "follow"
          ? 8.6
          : mode === "goalLine"
            ? clamp(12 + distance * 0.31, 15, 36)
            : mode === "end"
              ? clamp(17 + distance * 0.67, 23, 62)
              : close
                ? 14.6
                : spanNow;
      vertical = 2 * Math.atan(span / (2 * distance * clamp(aspect, 1.16, 2.12)));
      // Include high clearances as well as the patch of turf below them.
      vertical = Math.max(vertical, 2 * Math.atan((bz * 0.52 + 1.98) / distance));
    }
    camera.fov = clamp(T.MathUtils.radToDeg(vertical), 14, 100);
    camera.updateProjectionMatrix();
    camera.updateMatrixWorld();
    return camera.position.distanceTo(target);
  };
}

function precipitation(scene: T.Scene, L: number, W: number, weather: string, detail: number) {
  if (weather !== "snow" && weather !== "rain") return () => {};
  const snow = weather === "snow";
  const geo = new T.BufferGeometry(),
    rng = randomStream(273);
  const points = new Float32Array(Math.round((snow ? 2900 : 4800) * [0.24, 0.53, 1, 1.5][detail]) * 3);
  for (let i = 0; i < points.length; i += 3) {
    points[i] = rng() * (L + 10) - 5;
    points[i + 1] = rng() * 22;
    points[i + 2] = rng() * (W + 10) - 5;
  }
  const position = new T.BufferAttribute(snow ? points.slice() : new Float32Array(points.length * 2), 3);
  geo.setAttribute("position", position);
  scene.add(
    snow
      ? new T.Points(geo, new T.PointsMaterial({ color: 0xeaf6ff, transparent: true, opacity: 0.8, size: 0.095, depthWrite: false }))
      : new T.LineSegments(geo, new T.LineBasicMaterial({ color: 0xdcedff, transparent: true, opacity: 0.28, depthWrite: false })),
  );
  return (time: number) => {
    for (let i = 0; i < points.length; i += 3) {
      const y = T.MathUtils.euclideanModulo(points[i + 1] - time * (snow ? 1.5 : 13), 22);
      const x = points[i] - y * 0.2,
        z = points[i + 2];
      if (snow) position.setXYZ(i / 3, x + 0.25 * Math.sin(time * 2 + z), y, z);
      else {
        position.setXYZ((2 * i) / 3, x, y, z);
        position.setXYZ((2 * i) / 3 + 1, x - 0.051, y + 0.255, z);
      }
    }
    position.needsUpdate = true;
  };
}

function contactShadows(
  scene: T.Scene,
  boots: T.Bone[],
  centres: T.Vector3[],
  sideline: T.SkinnedMesh[],
  sun: { direction: T.Vector3; night: boolean },
  mapped: boolean,
) {
  // A dark core for the turf right under a boot, and a wide soft falloff
  // for the occlusion a whole body throws on the grass around it.
  const blob = (core: string, mid: string, stop: number) =>
    texture(64, 64, (g) => {
      const grad = g.createRadialGradient(32, 32, 0, 32, 32, 32);
      grad.addColorStop(0, core);
      grad.addColorStop(stop, mid);
      grad.addColorStop(1, "#00140600");
      g.fillStyle = grad;
      g.fillRect(0, 0, 64, 64);
    });
  const layer = (map: T.Texture, opacity: number, count: number) => {
    const mesh = new T.InstancedMesh(
      new T.PlaneGeometry(1, 1).rotateX(-Math.PI / 2),
      new T.MeshBasicMaterial({ map, transparent: true, depthWrite: false, opacity, toneMapped: false }),
      count,
    );
    mesh.frustumCulled = false;
    mesh.renderOrder = 1;
    scene.add(mesh);
    return mesh;
  };
  // Without a shadow map the painted shadows carry all of the grounding.
  const shadows = layer(blob("#000e09d8", "#0012066a", 0.42), mapped ? 0.78 : 1, 26 + sideline.length);
  const contacts = layer(blob("#000a06f2", "#000e0880", 0.36), mapped ? 0.9 : 1, boots.length);
  // Long soft shadows towards the low side of the sun on Low, in daylight.
  const cast = !mapped && !sun.night ? layer(blob("#00100895", "#0012064a", 0.5), 1, 25) : null;
  const m = new T.Matrix4(),
    q = new T.Quaternion(),
    up = new T.Vector3(0, 1, 0),
    foot = new T.Vector3(),
    stretch = new T.Vector3(),
    at = new T.Vector3();
  return (f: MatchFrame, actors: MatchActors, intro: boolean) => {
    shadows.count = contacts.count = 0;
    if (cast) cast.count = 0;
    const add = (x: number, z: number, r: number) => shadows.setMatrixAt(shadows.count++, m.makeScale(r, 1, r * 0.76).setPosition(x, 0.018, z));
    // Ground projection of a 1.8 m body, clamped for a low winter sun.
    const d = sun.direction;
    const reach = Math.min(3.2, 1.8 / Math.max(0.45, d.y / Math.max(0.05, Math.hypot(d.x, d.z))));
    const heading = Math.atan2(-d.x, -d.z);
    const throwShadow = (x: number, z: number) => {
      if (!cast) return;
      q.setFromAxisAngle(up, heading);
      at.set(x - (d.x / Math.hypot(d.x, d.z)) * reach * 0.5, 0.017, z - (d.z / Math.hypot(d.x, d.z)) * reach * 0.5);
      cast.setMatrixAt(cast.count++, m.compose(at, q, stretch.set(0.62, 1, reach + 0.5)));
    };
    for (const m of sideline)
      if (m.visible) {
        const c = m.boundingSphere!.center;
        add(c.x, c.z, 0.93);
      }
    f.coords.forEach((p, i) => {
      if (!p) return;
      add(centres[i].x, centres[i].z, mapped ? 1.05 : 1.2);
      throwShadow(centres[i].x, centres[i].z);
    });
    // Tight, height-weighted occlusion follows each planted boot.
    boots.forEach((boot, j) => {
      if (j < 44 ? !f.coords[j >> 1] : intro) return;
      foot.set(0, -0.078, 0.06);
      boot.localToWorld(foot);
      const lift = clamp(foot.y / 0.16, 0, 1);
      if (lift < 1) {
        // Stretch the footprint along the boot.
        at.set(0, -0.078, 0.2);
        boot.localToWorld(at);
        const r = 0.36 * (1 - 0.55 * lift);
        q.setFromAxisAngle(up, Math.atan2(at.x - foot.x, at.z - foot.z));
        contacts.setMatrixAt(contacts.count++, m.compose(foot.setY(0.019), q, stretch.set(r * 0.72, 1, r * 1.3)));
      }
    });
    if (!intro) {
      const o = actors.officials;
      add(o.refX, o.refY, 1.15);
      add(o.ar1X, -1.55, 1.15);
      add(o.ar2X, f.W + 1.55, 1.15);
      throwShadow(o.refX, o.refY);
      add(f.bm, f.bym, 0.44 + Math.min(1, f.bz * 0.23));
    }
    shadows.instanceMatrix.needsUpdate = contacts.instanceMatrix.needsUpdate = true;
    if (cast) cast.instanceMatrix.needsUpdate = true;
  };
}

export async function createStadium(
  match: LiveStart | PlayedMatch,
  pitch: Pitch,
  onError: (error: unknown) => void,
  quality: Quality,
  signal: AbortSignal,
) {
  const budget = presets[quality];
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
  const renderer = new T.WebGLRenderer({ antialias: false, powerPreference: quality === "low" ? "low-power" : "high-performance" });
  const canvas = renderer.domElement;
  canvas.dataset.quality = quality;
  const governor = new ResolutionGovernor();
  const maxSize = Math.min(
    renderer.capabilities.maxTextureSize,
    renderer.getContext().getParameter(renderer.getContext().MAX_RENDERBUFFER_SIZE),
  );

  renderer.shadowMap.enabled = !!budget.shadow;
  renderer.shadowMap.type = T.PCFSoftShadowMap;
  canvas.addEventListener("webglcontextlost", onError);
  const lens = broadcastLens(renderer, camera, budget, { night, weather });
  const resources = new Set<{ dispose(): void }>();
  let shared: Map<number, T.BufferGeometry> | undefined;
  let athlete: AthleteArt | undefined;
  let disposed = false;
  function dispose() {
    if (disposed) return;
    disposed = true;
    canvas.removeEventListener("webglcontextlost", onError);
    if (scene.environment) resources.add(scene.environment);
    shared?.forEach((geometry) => resources.add(geometry));
    athlete?.geometries.forEach((geometry) => resources.add(geometry));
    if (athlete) [athlete.features, ...athlete.skins].forEach((map) => resources.add(map));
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
          if (material.userData.prints) resources.add(material.userData.prints);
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
    // The MakeHuman athlete; on any failure the code-built body stands in.
    const [art, modelled] = await Promise.all([
      loadStadiumArt(renderer, signal),
      loadAthlete(signal).catch((error) => {
        signal.throwIfAborted();
        console.warn("Using the code-built athlete", error);
        return undefined;
      }),
    ]);
    athlete = modelled;
    resources.add(art.turf);
    resources.add(art.crowd);
    if (art.fans) resources.add(art.fans);
    signal.throwIfAborted();
    canvas.dataset.texture = art.turf instanceof T.CompressedTexture ? "ktx2" : "webp";
    const people = new Map([...home.starters, ...away.starters, ...home.bench, ...away.bench].map((p) => [p.id, p]));
    const colours = [home.kit_primary, resolveAwayKit(home.kit_primary, away.kit_primary, away.kit_secondary).primary];
    const weatherFx = precipitation(scene, L, W, weather, budget.detail);
    const sun = lights(scene, L, W, night, weather, visuals?.kickoff ?? 900, budget, renderer);
    const crowd = buildStands(scene, { ...match, ...attendance }, L, W, night, art.crowd, budget, art.fans);
    const players = buildPlayers(scene, home, away, art.faces, visuals?.looks, budget, weather === "rain", athlete);
    shared = players.geometries;
    const staff = touchline(scene, L, W, [home, away], colours, art.faces, visuals?.looks, players.geometry, budget, weather === "rain", athlete, players.outfits);
    const pitchFx = buildPitch(
      scene,
      L,
      W,
      weather,
      match.conditions?.pitch ?? 75,
      night,
      art.turf,
      budget,
      Math.min(maxSize, budget.turf),
      visuals?.surface,
    );
    const heat = heatLayer(scene, L, W);
    const follow = cameraOperator(camera);
    const shadow = contactShadows(scene, players.boots, players.centres, staff.models, sun, !!budget.shadow);
    const ball = new T.Group();
    // One ball design per competition; mud in the rain or on a poor pitch.
    const competition = "fixture" in match ? match.fixture.competition_id : match.competition_id;
    const ground = match.conditions?.pitch ?? 75;
    const leather = ballMesh(weather === "snow", competition, weather === "rain", weather === "rain" ? 0.35 : ground < 45 ? 0.2 : 0.04);
    ball.add(leather);
    scene.add(ball);
    let last = -1,
      flip = false;
    const spin = new T.Vector3(),
      targetBall = new T.Vector3();
    let lastRatio = 0;
    let lastAngle: Angle | undefined;
    let wasIntro = false;
    const intervals: number[] = [];
    let lastDraw = 0;
    const metrics = { fps: 0, p95: 0, nearFans: 0, draws: 0, triangles: 0, textureCount: 0, resolution: 1 };
    renderer.info.autoReset = false;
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
        const time = f.viewFrame / f.fps;
        const [minute, extra] = minuteParts(f.periods, f.fps, f.viewFrame);
        const pulse = matchPulse(events, f.viewFrame, f.fps, minute + extra);
        const angle = selectAngle(mode, f, pulse, opts, attendance?.attendance !== 0);
        const intro = angle === "stadium_pan" || angle === "procession" || angle === "photo" || angle === "huddle";
        const cut = lastAngle !== angle;
        lastAngle = angle;
        const dt = (wasIntro && !intro) || last < 0 || time < last || time - last > 0.7 || flip !== f.flip ? -1 : time - last;
        last = time;
        flip = f.flip;
        const now = performance.now();
        governor.observe(now, dt > 0);
        const gap = now - lastDraw;
        if (dt <= 0 || gap >= 1000) {
          lastDraw = 0;
          intervals.length = 0;
        } else {
          if (lastDraw && gap > 0) intervals.push(gap);
          lastDraw = now;
          if (intervals.length >= 45) {
            metrics.fps = Math.round((1000 * intervals.length) / intervals.reduce((sum, n) => sum + n, 0));
            metrics.p95 = Math.round(intervals.sort((a, b) => a - b)[Math.ceil(intervals.length * 0.95) - 1]);
            intervals.length = 0;
          }
        }
        const hudRatio = pixelRatio(budget, width, height, window.devicePixelRatio, maxSize);
        const ratio = hudRatio * governor.scale;
        const hud = ctx.canvas;
        if (hud.width !== Math.round(width * hudRatio) || hud.height !== Math.round(height * hudRatio)) {
          hud.width = Math.round(width * hudRatio);
          hud.height = Math.round(height * hudRatio);
        }
        // The 2D pitch is letterboxed. Its inline CSS dimensions must follow
        // the full viewport in 3D so overlays and hit tests line up with play.
        if (hud.style.width !== width + "px" || hud.style.height !== height + "px") {
          hud.style.width = width + "px";
          hud.style.height = height + "px";
        }
        if (lastRatio !== ratio || canvas.style.width !== width + "px" || canvas.style.height !== height + "px") {
          renderer.setDrawingBufferSize(width, height, ratio);
          canvas.style.width = width + "px";
          canvas.style.height = height + "px";
          lastRatio = ratio;
        }
        ctx.setTransform(hudRatio, 0, 0, hudRatio, 0, 0);
        sun(time, f.bm, f.bym);
        players.step(f, actors, events, dt);
        if (angle === "stadium_pan") {
          players.models.forEach((m) => {
            m.visible = false;
          });
        } else if (angle === "huddle") {
          huddlePose(players.models, players.profiles, L, W, Math.max(0, (opts.intro ?? 7.4) - 7.4));
        } else if (intro) {
          lineUp(players.models, players.profiles, L, W, opts.intro!);
        }
        wasIntro = intro;
        const special = specialShot(camera, angle, f, opts, pulse, players.models);
        const focusDistance = special ?? follow(angle, f, width / height, cut ? -1 : dt, mode === "director", opts);
        ball.visible = !intro;
        players.detail(camera, canvas.height);
        const { omega, age: spinAge, squash, axis } = ballResponse(f.moves, f.viewFrame, f.fps);
        if (omega && f.bz > 0.015) {
          const sign = f.flip ? 1 : -1;
          spin.set(sign * omega[0], -omega[2], sign * omega[1]);
          const angle = (spin.length() * (1 - Math.exp(-0.22 * spinAge))) / 0.22;
          if (angle > 0) leather.quaternion.setFromAxisAngle(spin.normalize(), angle);
          else leather.quaternion.identity();
        } else if (dt < 0) leather.quaternion.identity();
        else {
          spin.set(f.bym - ball.position.z, 0, ball.position.x - f.bm);
          const angle = spin.length() / 0.119;
          if (angle > 0) leather.rotateOnWorldAxis(spin.normalize(), angle);
        }
        // Keep the ball legible in compact windows and the high aerial view.
        const metresPerPixel =
          (2 * camera.position.distanceTo(targetBall.set(f.bm, f.bz, f.bym)) * Math.tan(T.MathUtils.degToRad(camera.fov / 2))) / height;
        const radius = clamp(2.6 * metresPerPixel, 0.119, 0.36);
        ball.scale.setScalar(radius / 0.119 / Math.sqrt(1 - squash));
        ball.scale[axis] *= (1 - squash) ** 1.5;
        ball.position.set(f.bm, radius + f.bz, f.bym);
        staff.step(f, pulse, opts.warming);
        metrics.nearFans = crowd(time, pulse.reaction, pulse.age, camera, canvas.height, minute + extra, pulse.score.join(" – "), pulse);
        pitchFx(f, angle === "touchline" || angle === "follow" || angle === "portrait", players.boots);
        shadow(f, actors, intro);
        heat(special ? null : opts.heat, f.flip);
        weatherFx(time);
        renderer.info.reset();
        lens.render(scene, angle, focusDistance, cut ? -1 : dt);
        metrics.draws = renderer.info.render.calls;
        metrics.triangles = renderer.info.render.triangles;
        metrics.textureCount = renderer.info.memory.textures;
        metrics.resolution = governor.scale;
        if (special) ctx.clearRect(0, 0, width, height);
        const hits = special ? [] : drawOverlays(ctx, camera, f, actors, opts, people, colours);
        if (mode === "director") drawBroadcast(ctx, f, pulse, opts, [home, away], people, colours, match.stadium, angle);
        return hits;
      } catch (error) {
        onError(error);
        return [];
      }
    }
    return { canvas, draw, dispose, metrics };
  } catch (error) {
    dispose();
    throw error;
  }
}
