let cachedSoftwareGl: boolean | null = null;
/** Whether WebGL runs without a graphics card. Asks once, because it opens a test canvas. */
export function isSoftwareRenderer(): boolean {
  if (cachedSoftwareGl !== null) return cachedSoftwareGl;
  try {
    const probe = document.createElement("canvas").getContext("webgl2");
    if (!probe) {
      cachedSoftwareGl = true;
      return true;
    }
    const ext = probe.getExtension("WEBGL_debug_renderer_info");
    const gpu = String(probe.getParameter(ext ? ext.UNMASKED_RENDERER_WEBGL : probe.RENDERER));
    probe.getExtension("WEBGL_lose_context")?.loseContext();
    cachedSoftwareGl = /SwiftShader|llvmpipe|softpipe|Software|Basic Render/i.test(gpu);
    return cachedSoftwareGl;
  } catch {
    cachedSoftwareGl = false;
    return false;
  }
}
