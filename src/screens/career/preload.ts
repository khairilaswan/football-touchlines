/** Preloads the CareerScreen chunk so save loading and JS module loading run in parallel. */
let careerScreenPromise: Promise<typeof import("./CareerScreen")> | null = null;

export function loadCareerScreenModule(): Promise<typeof import("./CareerScreen")> {
  if (!careerScreenPromise) {
    careerScreenPromise = import("./CareerScreen").catch((err) => {
      careerScreenPromise = null;
      throw err;
    });
  }
  return careerScreenPromise;
}

export function preloadCareerScreen(): Promise<void> {
  return loadCareerScreenModule().then(() => undefined, () => undefined);
}
