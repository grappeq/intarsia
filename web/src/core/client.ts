import { CoreClient } from "./coreClient";

export { CoreClient };

/** A core in a worker of its own. */
export const newCore = (): CoreClient => new CoreClient(() => new Worker(new URL("./worker.ts", import.meta.url), { type: "module" }));

/** The one core worker shared by the whole app, but for a long search that must not make it wait (`model/shapesSearch.ts`). */
export const core = newCore();
