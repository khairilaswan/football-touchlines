import * as T from "three";
import type { lights } from "./lighting";

type LightState = ReturnType<typeof lights>["state"];

// The shadow on the grass cannot darken the object itself. Attenuate light
// reaching downward-facing surfaces within a few centimetres of the turf.
// Both Phong and Physical materials already have the skinned view position.
export function turfOcclusion(shader: { fragmentShader: string }) {
  shader.fragmentShader = shader.fragmentShader.replace(
    "#include <opaque_fragment>",
    `vec3 turfUp=viewMatrix[1].xyz;
     float turfHeight=cameraPosition.y-dot(vViewPosition,turfUp);
     float turfFacing=1.-smoothstep(-.95,.45,dot(normal,turfUp));
     outgoingLight*=1.-(.19+.65*turfFacing)*(1.-smoothstep(.012,.135,turfHeight));
     #include <opaque_fragment>`,
  );
}

// One quad per projected segment. The two ends have independent radii and
// opacity, so a planted toe can stay dark as the heel rolls off the pitch.
// All actors, both balls and the fallback light projections share one draw.
function groundLayer(scene: T.Object3D, capacity: number) {
  const geometry = new T.InstancedBufferGeometry();
  const plane = new T.PlaneGeometry(1, 1).rotateX(-Math.PI / 2);
  geometry.setIndex(plane.index);
  geometry.setAttribute("position", plane.attributes.position);
  const end = () => new T.InstancedBufferAttribute(new Float32Array(capacity * 4), 4).setUsage(T.DynamicDrawUsage);
  const start = end(), finish = end();
  geometry.setAttribute("startShade", start);
  geometry.setAttribute("endShade", finish);
  geometry.instanceCount = 0;
  const material = new T.ShaderMaterial({
    transparent: true,
    depthWrite: false,
    toneMapped: false,
    vertexShader: `
      attribute vec4 startShade,endShade;
      varying vec2 point;
      flat varying vec4 ends;
      flat varying float span;
      void main(){
        vec2 axis=endShade.xy-startShade.xy;
        span=length(axis);
        axis=span>.0001?axis/span:vec2(0.,1.);
        ends=vec4(startShade.zw,endShade.zw);
        float pad=max(ends.x,ends.z);
        point=position.xz*vec2(2.*pad,span+2.*pad)+vec2(0.,span*.5);
        vec2 xz=startShade.xy+axis*point.y+vec2(axis.y,-axis.x)*point.x;
        gl_Position=projectionMatrix*modelViewMatrix*vec4(xz.x,.019,xz.y,1.);
      }`,
    fragmentShader: `
      varying vec2 point;
      flat varying vec4 ends;
      flat varying float span;
      void main(){
        float t=clamp(point.y/max(span,.0001),0.,1.);
        // A near-vertical segment projects to a point. Blend to the near
        // end there so tiny rotations cannot flip a sharp seam across it.
        vec2 profile=mix(ends.xy,ends.zw,mix(step(ends.y,ends.w),t,smoothstep(0.,.08,span)));
        vec2 offset=vec2(point.x,point.y-t*span)/profile.x;
        float rim=max(0.,1.-dot(offset,offset));
        // Compact core and a smooth penumbra with zero slope at the edge.
        float falloff=rim*rim;
        gl_FragColor=vec4(0.,0.,0.,profile.y*falloff*(.48+.52*falloff));
      }`,
  });
  const mesh = new T.Mesh(geometry, material);
  mesh.name = "Pitch contact shadows";
  mesh.frustumCulled = false;
  mesh.renderOrder = 1;
  scene.add(mesh);
  return {
    begin() { geometry.instanceCount = 0; },
    add(a: T.Vector3, b: T.Vector3, radius: number, opacity: number, farRadius = radius, farOpacity = opacity) {
      if (Math.max(opacity, farOpacity) < 0.002) return;
      const i = geometry.instanceCount++;
      start.setXYZW(i, a.x, a.z, radius, opacity);
      finish.setXYZW(i, b.x, b.z, farRadius, farOpacity);
    },
    upload() {
      start.needsUpdate = finish.needsUpdate = true;
    },
  };
}

export function contactShadows(
  scene: T.Object3D,
  players: T.SkinnedMesh[],
  sideline: T.SkinnedMesh[],
  balls: T.Object3D[],
  light: LightState,
  mapped: boolean,
) {
  // Torso, head, two boots, two shins, two forearms. Low can also cast
  // from the sun and every bank simultaneously at dusk.
  const casts = mapped ? 0 : 1 + light.places.length;
  const layer = groundLayer(scene, (8 + casts) * players.length + 3 * sideline.length + (2 + casts) * balls.length);
  const a = new T.Vector3(), b = new T.Vector3(), pelvis = new T.Vector3(), head = new T.Vector3();
  const direction = new T.Vector3(), projected = new T.Vector3();
  const { smoothstep, clamp } = T.MathUtils;

  // Shadow-map-free projection on Low. A ball in flight has a displaced,
  // diffuse shadow, separate from the tight contact directly below it.
  function cast(from: T.Vector3, height: number, radius: number, ball: boolean) {
    if (mapped) return;
    for (let i = -1; i < light.places.length; i++) {
      const strength = i < 0 ? light.sun : 0.33 * light.lamps;
      if (strength <= 0) continue;
      if (i < 0) direction.copy(light.direction);
      else direction.set(...light.places[i]).sub(from);
      const distance = Math.min(height / Math.max(0.1, direction.y), 3.2 / Math.max(0.01, Math.hypot(direction.x, direction.z)));
      projected.copy(from).addScaledVector(direction, -distance);
      if (ball) {
        const spread = radius * 1.35 + height * 0.12;
        layer.add(projected, projected, spread, strength * 0.44 / (1 + height * height));
      } else layer.add(from, projected, radius, strength * 0.34, radius * 1.36, strength * 0.18);
    }
  }

  function boot(ankle: T.Bone) {
    // Same stud offsets as soleHeight in gait.ts. matrixWorld includes
    // player height, ankle roll, pose and the direction of travel.
    a.set(0, -0.079, -0.042).applyMatrix4(ankle.matrixWorld);
    b.set(0, -0.079, 0.153).applyMatrix4(ankle.matrixWorld);
    const heel = smoothstep(a.y, 0, 0.21), toe = smoothstep(b.y, 0, 0.21);
    layer.add(a, b, 0.164 + 0.12 * heel, 0.78 * (1 - heel), 0.172 + 0.12 * toe, 0.81 * (1 - toe));
  }

  function limb(joint: T.Bone, tip: T.Bone, radius: number, shin = false) {
    a.setFromMatrixPosition(joint.matrixWorld);
    const near = smoothstep(a.y, 0.065, 0.29);
    // The ankle already has a boot shadow when the knee is off the grass.
    if (shin && near === 1) return;
    b.setFromMatrixPosition(tip.matrixWorld);
    const far = smoothstep(b.y, 0.065, 0.29);
    layer.add(a, b, radius * (1 + near), 0.48 * (1 - near), radius * (1 + far), 0.41 * (1 - far) * (shin ? 1 - near : 1));
  }

  function person(mesh: T.SkinnedMesh, field: boolean) {
    if (!mesh.visible) return;
    const bones = mesh.skeleton.bones;
    const root = bones[0];
    if (!field && !mesh.castShadow) {
      layer.add(root.position, root.position, 0.48, 0.36);
      return;
    }
    root.updateWorldMatrix(true, true);
    pelvis.setFromMatrixPosition(root.matrixWorld);
    head.setFromMatrixPosition(bones[2].matrixWorld);
    const standing = smoothstep(pelvis.y, 0.2, 0.9);
    const lift = smoothstep(pelvis.y, 1.02, 1.7);
    const shade = (0.62 - 0.23 * standing) * (1 - 0.87 * lift);
    const width = 0.37 + 0.22 * standing + 0.19 * lift;
    layer.add(pelvis, head, width, shade, width * 0.91, shade * (1 - 0.45 * standing));
    boot(bones[5]);
    boot(bones[11]);
    if (!field) return;
    cast(pelvis, clamp(head.y, 0.18, 1.9), 0.31, false);
    // Extend along a diving keeper or a sliding tackle as limbs touch down.
    layer.add(head, head, 0.235, 0.48 * (1 - smoothstep(head.y, 0.12, 0.39)));
    limb(bones[4], bones[5], 0.177, true);
    limb(bones[10], bones[11], 0.177, true);
    limb(bones[7], bones[8], 0.146);
    limb(bones[13], bones[14], 0.146);
  }

  return () => {
    layer.begin();
    for (const mesh of players) person(mesh, true);
    for (const mesh of sideline) person(mesh, false);
    for (const ball of balls) {
      if (!ball.visible) continue;
      const p = ball.position;
      const radius = 0.119 * ball.scale.y;
      const gap = Math.max(0, p.y - radius);
      const amount = radius / (radius + gap);
      layer.add(p, p, 2.35 * radius + Math.min(0.54, gap * 0.72), 0.49 * amount);
      layer.add(p, p, 1.22 * radius, 0.87 * amount * amount);
      cast(p, p.y, radius, true);
    }
    layer.upload();
  };
}
