// Which build of the core the page is made with: a hash of the core's wasm, given
// to the page as the module `virtual:core-build`. What is kept from one visit
// to the next and follows from the core is kept under it, so that what an older
// core found is never taken for the present one's. While the dev server runs,
// a core built anew gives another hash and the page is loaded again. Without a
// wasm, as in a test, the hash is "" and nothing is to be kept.

import { createHash } from "node:crypto";
import { readFileSync } from "node:fs";
import { resolve } from "node:path";

export const CORE_BUILD_ID = "virtual:core-build";
const RESOLVED = `\0${CORE_BUILD_ID}`;

/** The hash of the file's bytes, or "" when it cannot be read. */
export function hashOfCore(file) {
  try {
    return createHash("sha256").update(readFileSync(file)).digest("hex").slice(0, 32);
  } catch {
    return "";
  }
}

export function coreBuild(file = resolve(import.meta.dirname, "../src/wasm/inlay_wasm_bg.wasm")) {
  const same = (path) => resolve(path) === resolve(file);
  return {
    name: "core-build",
    resolveId: (id) => (id === CORE_BUILD_ID ? RESOLVED : undefined),
    load(id) {
      if (id === RESOLVED) return `export default ${JSON.stringify(hashOfCore(file))};`;
    },
    configureServer(server) {
      server.watcher.add(file);
      server.watcher.on("all", (_event, path) => {
        if (!same(path)) return;
        const made = server.moduleGraph.getModuleById(RESOLVED);
        if (!made) return;
        server.moduleGraph.invalidateModule(made);
        server.ws.send({ type: "full-reload" });
      });
    },
  };
}
