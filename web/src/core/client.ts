import { CoreClient } from "./coreClient";
import { SplitCore } from "./quick";

export { CoreClient };

/** A core in a worker of its own. */
export const newCore = (): CoreClient => new CoreClient(() => new Worker(new URL("./worker.ts", import.meta.url), { type: "module" }));

/**
 * The core shared by the whole app, but for a long search that must not make it wait (`model/shapesSearch.ts`): two workers, so
 * that the quick calls do not wait behind the long ones (`quick.ts`).
 */
export const core = new SplitCore(newCore(), newCore());
