import * as T from "three";

/**
 * The lamp banks are aimed at the playing surface. Their direct light should
 * fall away up the seating rake, leaving reflected light and the glow of the
 * concourses. Apply the same spill to baked crowd colours and lit geometry,
 * before fog and bloom. This also works on Low without a screen pass.
 */
export function lightBowl(roots: T.Object3D[], length: number, width: number, night: T.IUniform<number>) {
  const halfPitch = { value: new T.Vector2(length / 2, width / 2) };
  const visited = new Set<T.Material>();
  const banks: ((power: number) => void)[] = [];
  function shade(material: T.Material) {
    if (visited.has(material) || !material.colorWrite) return;
    visited.add(material);
    const lit = material instanceof T.MeshLambertMaterial || material instanceof T.MeshStandardMaterial
      || material instanceof T.MeshPhongMaterial;
    if (!lit && !(material instanceof T.MeshBasicMaterial)) return;
    // The model's small bulbs and the procedural banks should both exceed
    // diffuse white at night. Preserve the authored strength of signs, glass
    // and scoreboards, even if they share the roof's geometry.
    if (material.name === "Floodlight_Emissive" && material instanceof T.MeshStandardMaterial) {
      const peak = Math.max(8, material.emissiveIntensity);
      material.emissive.setRGB(0.87, 0.955, 1);
      material.fog = false;
      banks.push((power) => { material.emissiveIntensity = peak * power; });
    } else if (material instanceof T.MeshBasicMaterial && material.map?.name === "floodlights") {
      const colour = material.color.clone();
      banks.push((power) => { material.color.copy(colour).multiplyScalar(power); });
    } else if (material.name === "Floodlight_Halo") {
      banks.push((power) => { material.opacity = power; });
    }
    if (!material.fog || material.blending === T.AdditiveBlending) return;
    const compile = material.onBeforeCompile;
    // Keep each crowd, cloth and surface shader's original cache identity.
    const key = material.customProgramCacheKey();
    material.customProgramCacheKey = () => key + ":bowl";
    material.onBeforeCompile = function (shader, renderer) {
      compile.call(this, shader, renderer);
      const project = "#include <project_vertex>";
      const opaque = "#include <opaque_fragment>";
      if (!shader.vertexShader.includes(project) || !shader.fragmentShader.includes(opaque)) return;
      Object.assign(shader.uniforms, { bowlNight: night, halfPitch });
      // mvPosition already includes instancing, skinning and spectator poses.
      shader.vertexShader = "varying vec3 bowlWorld;\n" + shader.vertexShader.replace(project, `
        #include <project_vertex>
        bowlWorld=cameraPosition+mvPosition.xyz*mat3(viewMatrix);`);
      shader.fragmentShader = `
        varying vec3 bowlWorld;
        uniform vec2 halfPitch;
        uniform float bowlNight;
      ` + shader.fragmentShader.replace(opaque, `
        vec2 outside=abs(bowlWorld.xz-halfPitch)-halfPitch;
        float apron=max(outside.x,outside.y);
        float row=max(0.,apron-4.)+.84*max(0.,bowlWorld.y-1.);
        float covered=smoothstep(0.,10.,row);
        float indirect=.19+.40*exp(-.066*row);
        // Retain a pool of downward light near the dugouts and front row.
        float falloff=bowlNight*covered*(1.-indirect);
        vec3 emitted=${lit ? "totalEmissiveRadiance" : "vec3(0.)"};
        outgoingLight-=max(vec3(0.),outgoingLight-emitted)*falloff;
        #include <opaque_fragment>`);
    };
  }
  for (const root of roots) root.traverse((object) => {
    if (!(object instanceof T.Mesh)) return;
    if (Array.isArray(object.material)) object.material.forEach(shade);
    else shade(object.material);
  });
  return (power: number) => {
    for (const change of banks) change(power);
  };
}
