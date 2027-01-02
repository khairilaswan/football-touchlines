import * as T from "three";

/**
 * A picture of the stage all around one place, for a car to mirror. Each side is drawn at twice its size and then made
 * smaller with soft edges: paint shows a lamp from so close that the steps of a hard edge would be seen.
 */
export function surround(gl: T.WebGLRenderer, stage: T.Scene, place: T.Vector3, size: number) {
  const target = new T.WebGLCubeRenderTarget(size, { type: T.HalfFloatType, generateMipmaps: true, minFilter: T.LinearMipmapLinearFilter }),
    big = new T.WebGLRenderTarget(size * 2, size * 2, { type: T.HalfFloatType }),
    eye = new T.CubeCamera(0.05, 30, target),
    shrink = new T.ShaderMaterial({
      uniforms: { big: { value: big.texture } },
      vertexShader: "varying vec2 at; void main(){ at = uv; gl_Position = vec4(position.xy,0.,1.); }",
      // Nine looks, each between four points
      fragmentShader: `uniform sampler2D big; varying vec2 at;
        void main(){
          vec3 sum = vec3(0.);
          vec2 one = 2./vec2(textureSize(big,0));
          for(int y=-1;y<2;y++) for(int x=-1;x<2;x++) sum += texture2D(big,at+vec2(x,y)*one).rgb*float((2-abs(x))*(2-abs(y)));
          gl_FragColor = vec4(sum/16.,1.);
        }`,
      depthTest: false,
      depthWrite: false,
    }),
    sheet = new T.Mesh(new T.PlaneGeometry(2, 2), shrink),
    flat = new T.Scene().add(sheet),
    front = new T.Camera(),
    before = gl.getRenderTarget();
  sheet.frustumCulled = false;
  eye.position.copy(place);
  eye.coordinateSystem = gl.coordinateSystem;
  eye.updateCoordinateSystem();
  eye.updateMatrixWorld(true);
  target.texture.generateMipmaps = false;
  eye.children.forEach((side, k) => {
    gl.setRenderTarget(big);
    gl.render(stage, side as T.PerspectiveCamera);
    // The smaller sizes are made once, after the last side.
    target.texture.generateMipmaps = k === eye.children.length - 1;
    gl.setRenderTarget(target, k);
    gl.render(flat, front);
  });
  gl.setRenderTarget(before);
  for (const thing of [big, shrink, sheet.geometry]) thing.dispose();
  return target;
}
