import { loadEnv } from "vite";
import { defineConfig } from "vitest/config";
import react from "@vitejs/plugin-react";
import pkg from "./package.json";
import { coreBuild } from "./build/coreBuild.mjs";
import { devServerPort, devServerUrl } from "./build/devServer";
import { assetName, chunkName } from "./src/model/readerName";

// The reader of STEP files and the code that loads it are given out under names of their own: see src/model/readerName.ts.
const reader = pkg.dependencies["occt-wasm"];
const output = {
  assetFileNames: (asset: { names?: readonly string[]; name?: string }) => assetName(asset, reader),
  chunkFileNames: (chunk: { name?: string }) => chunkName(chunk, reader),
};

export default defineConfig(({ mode }) => {
  // INTARSIA_SERVER=http://localhost:8000 npm run dev: the dev server passes /api on to a
  // running inlay-server, so the page keeps its tool list there as it does when served by it.
  // INLAY_SERVER, the name before the rename, is read when that is not set.
  const server = devServerUrl(loadEnv(mode, ".", ["INTARSIA_", "INLAY_"]));
  return {
    plugins: [react(), coreBuild()],
    // Relative asset paths, so the built app works from any folder on a static host.
    base: "./",
    // The reader is asked for by its worker, so it is the worker's build that names it.
    worker: { format: "es", rolldownOptions: { output } },
    build: { rolldownOptions: { output } },
    server: { port: devServerPort(loadEnv(mode, ".", ["PORT"])), strictPort: true, proxy: server ? { "/api": server } : undefined },
    // The one place a test's time limit is set, for every test of the page. The tests run a
    // file a worker on every core, and beside a build of the core a sound test of 3 s has
    // passed vitest's own 5 s: see build/testLimit.test.ts.
    test: { testTimeout: 30_000 },
  };
});
