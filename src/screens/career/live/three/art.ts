/// <reference types="vite/client" />
import * as T from "three";
import { KTX2Loader } from "three/examples/jsm/loaders/KTX2Loader.js";
import transcoder from "three/examples/jsm/libs/basis/basis_transcoder.js?url";
import wasm from "three/examples/jsm/libs/basis/basis_transcoder.wasm?url";

async function decode(source: URL) {
  const image = new Image();
  image.src = source.href;
  await image.decode();
  return image;
}

const files = {
  turf: [new URL("./maps/turf.ktx2", import.meta.url), new URL("./maps/turf.webp", import.meta.url)],
  crowd: [new URL("./maps/crowd.ktx2", import.meta.url), new URL("./maps/crowd.webp", import.meta.url)],
};

// Use the renderer's actual compression extensions. Vite fingerprints the
// two Basis runtime files independently in an offline desktop build.
export async function maps(renderer: T.WebGLRenderer, signal: AbortSignal, names: (keyof typeof files)[]) {
  const manager = new T.LoadingManager();
  manager.setURLModifier((url) => (url === "basis_transcoder.js" ? transcoder : url === "basis_transcoder.wasm" ? wasm : url));
  const loader = new KTX2Loader(manager).setWorkerLimit(1).detectSupport(renderer);
  const loaded: T.Texture[] = [];
  // Changing a preset can unmount this renderer during a decode. Cancel
  // fetches and terminate its worker even if a transcode never responds.
  const job = new AbortController();
  const stop = () => job.abort();
  signal.addEventListener("abort", stop, { once: true });
  const timeout = window.setTimeout(stop, 12000);
  const ready = loader.init();
  try {
    const read = async () => {
      await ready;
      for (const [url] of names.map((name) => files[name])) {
        job.signal.throwIfAborted();
        const response = await fetch(url, { signal: job.signal });
        if (!response.ok) throw new Error("Missing stadium texture");
        const bytes = await response.arrayBuffer();
        job.signal.throwIfAborted();
        const texture = await new Promise<T.Texture>((resolve, reject) => loader.parse(bytes, resolve, reject));
        if (job.signal.aborted) texture.dispose();
        job.signal.throwIfAborted();
        loaded.push(texture);
      }
      return loaded;
    };
    return await Promise.race([
      read(),
      new Promise<never>((_, reject) => {
        job.signal.addEventListener("abort", () => reject(new Error("Texture load cancelled or timed out")), { once: true });
      }),
    ]);
  } catch (error) {
    loaded.forEach((map) => map.dispose());
    signal.throwIfAborted();
    console.warn("Using WebP stadium textures", error);
    const pictures = await Promise.all(names.map((name) => decode(files[name][1])));
    return pictures.map((picture) => {
      const texture = new T.Texture(picture);
      texture.needsUpdate = true;
      return texture;
    });
  } finally {
    clearTimeout(timeout);
    signal.removeEventListener("abort", stop);
    // init() allocates the worker URL asynchronously.
    void ready.then(
      () => loader.dispose(),
      () => loader.dispose(),
    );
  }
}

// Twelve additional faces with several expressions (tools/makehuman/crowd.py).
// The photo atlas alone can dress the whole crowd if this sheet is missing.
async function fanSheet() {
  try {
    const sheet = new T.Texture(await decode(new URL("./maps/fans.webp", import.meta.url)));
    sheet.colorSpace = T.SRGBColorSpace;
    sheet.anisotropy = 4;
    sheet.needsUpdate = true;
    return sheet;
  } catch (error) {
    console.warn("Using only the crowd photo atlas", error);
    return undefined;
  }
}

export async function loadStadiumArt(renderer: T.WebGLRenderer, signal: AbortSignal) {
  const [faces, fans] = await Promise.all([decode(new URL("./maps/faces.webp", import.meta.url)), fanSheet()]);
  signal.throwIfAborted();
  const [turf, crowd] = await maps(renderer, signal, ["turf", "crowd"]);
  crowd.colorSpace = T.SRGBColorSpace;
  crowd.anisotropy = 4;
  turf.colorSpace = T.NoColorSpace;
  return { turf, crowd, faces, fans };
}
export type StadiumArt = Awaited<ReturnType<typeof loadStadiumArt>>;
