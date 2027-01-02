import * as T from "three";
import { entrance } from "../../../../facilities/estate/dressingRoom";
import { Blocks } from "../three/surfaces";
import type { progress } from "./arrival";

/** The return leg of the tunnel. The same opening in the actual fourth wall is
 * visible from both sides. Fixtures are batched independently of the moving door. */
export function passage(scene: T.Scene, primary: string, name: string, home: boolean) {
  const { x, z, width: w, height: h } = entrance;
  const hall = new T.Group(), hinge = new T.Group();
  hall.position.set(x, 0, z);
  hinge.position.set(x - w / 2, 0, z - 0.032);
  scene.add(hall, hinge);
  const wall = new Blocks(), door = new Blocks(), lights = new Blocks();
  const concrete = 0x858d96, steel = 0x9ea9b3, trim = 0x232d39;
  const band = new T.Color(primary).lerp(new T.Color(0x132231), 0.28);
  wall.add(0, -0.048, 5, 4.46, 0.095, 10.1, 0x343f49);
  wall.add(0, 3.06, 5, 4.46, 0.12, 10, 0x343b42);
  wall.add(0, 2.61, 0.141, 4.4, 1.02, 0.06, concrete);
  for (const d of [-1, 1]) {
    wall.add(d * 1.334, 1.051, 0.14, 1.718, 2.102, 0.06, concrete);
    wall.add(d * (w / 2 + 0.035), 1.085, 0.081, 0.071, 2.17, 0.224, trim);
    wall.add(d * 2.14, 1.53, 5, 0.12, 3.06, 10, concrete);
    wall.add(d * 2.068, 0.57, 5, 0.026, 1.14, 10, band);
    wall.add(d * 2.058, 1.23, 5, 0.028, 0.07, 10, band);
    wall.add(d * 2.038, 0.086, 5, 0.056, 0.17, 10, trim);
    wall.add(d * 1.964, 0.945, 5.1, 0.049, 0.05, 9.75, steel);
    wall.add(d * 1.24, 0, 5, 0.056, 0.003, 9.89, 0xc8ced3);
    for (let i = 0; i < 9; i++) {
      const at = i * 1.18 + 0.3;
      wall.add(d * 2.014, 0.927, at, 0.11, 0.032, 0.041, trim);
      wall.add(d * 2.063, 2.14, at, 0.05, 1.72, 0.014, 0x5b6068);
      wall.add(d * 1.32, 2.92, at, 0.52, 0.12, 0.04, steel);
    }
    for (let i = 0; i < 3; i++) wall.add(d * (1.14 + 0.16 * i), 2.91, 5, 0.085, 0.085, 10, trim);
    for (const at of [2.6, 6.1, 9.6]) {
      wall.add(d * 2.02, 2.05, at, 0.13, 1.86, 0.17, trim);
      wall.add(d * 1.99, 1.98, at, 0.16, 1.52, 0.068, band);
    }
    door.add(w / 2, 0.142, d * 0.026, w - 0.064, 0.21, 0.005, steel);
    door.add(w - 0.088, 1.04, d * 0.03, 0.073, 0.26, 0.014, steel);
    door.add(w - 0.088, 1.09, d * 0.068, 0.021, 0.021, 0.102, trim);
    door.add(w - 0.158, 1.09, d * 0.109, 0.154, 0.025, 0.027, steel);
    door.add(w / 2, 1.55, d * 0.026, 0.288, 0.614, 0.006, steel);
    door.add(w / 2, 1.55, d * 0.031, 0.235, 0.561, 0.006, 0x111921);
  }
  door.add(w / 2, h / 2, 0, w - 0.009, h - 0.011, 0.048, 0x294159);
  wall.add(0, h + 0.04, 0.081, w, 0.08, 0.22, trim);
  for (const at of [1.28, 4.08, 6.88, 9.68]) {
    wall.add(0, 2.917, at, 2.06, 0.14, 0.29, trim);
    lights.add(0, 2.839, at, 1.98, 0.025, 0.21, new T.Color(2.6, 2.86, 3));
  }
  lights.build(hall);
  const shell = wall.build(hall)!;
  const panel = door.build(hinge)!;
  const mat = shell.material as T.MeshBasicMaterial;
  (panel.material as T.Material).dispose();
  panel.material = mat;
  // Analytic light pools and contact falloff keep the tunnel cheap on the shared match GPU.
  mat.onBeforeCompile = (shader) => {
    shader.vertexShader = "varying vec3 vHall;\n" + shader.vertexShader.replace("#include <project_vertex>",
      "#include <project_vertex>\nvHall=(modelMatrix*instanceMatrix*vec4(position,1.)).xyz;");
    shader.fragmentShader = "varying vec3 vHall;\n" + shader.fragmentShader.replace("#include <color_fragment>", `
      #include <color_fragment>
      vec3 p=vHall-vec3(${x},0.,${z});
      float cycle=cos(2.244*(p.z-1.28));
      float lamp=.36+.22*cycle+.19*smoothstep(1.5,3.,p.y);
      float grain=fract(sin(dot(floor(p*280.),vec3(23.2,53.3,11.8)))*4123.89);
      float edge=smoothstep(0.,.32,2.12-abs(p.x));
      float ground=1.-smoothstep(.001,.03,p.y);
      float bounce=ground*.13*pow(.5+.5*cycle,5.)*exp(-p.x*p.x);
      float seams=step(.984,fract(p.z*1.19))*ground;
      diffuseColor.rgb=diffuseColor.rgb*(lamp+.052*grain)*(.66+.34*max(edge,1.-ground))*(1.-.5*seams)+bounce;
    `);
  };
  const sign = document.createElement("canvas");
  sign.width = 1024;
  sign.height = 168;
  const ctx = sign.getContext("2d")!;
  ctx.fillStyle = "#142231";
  ctx.fillRect(0, 0, sign.width, sign.height);
  ctx.fillStyle = "#d0dbe5";
  ctx.textAlign = "center";
  ctx.font = "600 38px sans-serif";
  ctx.fillText(home ? "HOME   /   DRESSING ROOM" : "VISITORS   /   DRESSING ROOM", 512, 51);
  ctx.fillStyle = "#fff";
  ctx.font = "bold 71px sans-serif";
  ctx.fillText(name.toUpperCase(), 512, 132, 946);
  const print = new T.CanvasTexture(sign);
  print.colorSpace = T.SRGBColorSpace;
  const plaque = new T.Mesh(new T.PlaneGeometry(1.93, 0.317), new T.MeshBasicMaterial({ map: print }));
  plaque.position.set(0, 2.406, 0.192);
  hall.add(plaque);
  return (state: ReturnType<typeof progress>) => {
    hinge.rotation.y = state.open * Math.PI * 0.51;
    if (hall.parent && state.through === 1) {
      // The leaf stays in the room. Retire the corridor as soon as it is behind the camera.
      hall.removeFromParent();
      hall.traverse((obj) => {
        if (!(obj instanceof T.Mesh)) return;
        if (obj instanceof T.InstancedMesh) obj.dispose();
        obj.geometry.dispose();
        if (obj.material !== panel.material) obj.material.dispose();
      });
      print.dispose();
    }
  };
}
