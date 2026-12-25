// What a part of another size is cut by, by the app's own reader and the core: the files of a part scaled are those of the same part
// drawn at that size. The stock, and a part scaled in a project: `scaledStockCore.test.ts`.

import { OcctKernel } from "occt-wasm";
import { describe, expect, it, vi } from "vitest";

const mocks = vi.hoisted(() => ({ wasm: null as unknown }));

vi.mock("../core/client", () => ({
  core: {
    call: async (method: string, ...args: unknown[]) => {
      const wasm = mocks.wasm as Record<string, (json: string) => string>;
      if (method === "modelChecks") return [];
      if (method === "projectToFile") return wasm.projectToFile(JSON.stringify(args[0]));
      if (["stepSides", "materialHeld"].includes(method)) return JSON.parse(wasm[method](JSON.stringify(args[0])));
      throw new Error(`no ${method} in a test`);
    },
  },
}));

import { AT, cutSteps, makeWorld, movesApart, partFile, stockOf, textsApart } from "./scaledKit";

type Files = { readFileSync(path: URL): Uint8Array; existsSync(path: URL): boolean };
const { existsSync, readFileSync }: Files = await import("node:" + "fs");
const wasmFile = new URL("../wasm/inlay_wasm_bg.wasm", import.meta.url);

describe.skipIf(!existsSync(wasmFile))("what a part of another size is cut by", async () => {
  const wasm = await import("../wasm/inlay_wasm");
  wasm.initSync({ module: readFileSync(wasmFile) });
  mocks.wasm = wasm;
  const k = await OcctKernel.init();
  const world = makeWorld(wasm, k, { 1: partFile(k, 1), a: partFile(k, 0.5), b: partFile(k, 1.2), c: partFile(k, 3) });

  it.each([[0.5, "a"], [1.2, "b"], [3, "c"]] as const)("at %s is as of the part drawn so", async (s, digit) => {
    const [mine, made] = [await world.open("1", { scale: s, at: AT }, stockOf(s)), await world.open(digit, { at: AT }, stockOf(s))];
    for (const app of [mine, made]) await cutSteps(app, s);
    const [files, others] = [await world.built(mine.now()), await world.built(made.now())];
    expect(Object.keys(files)).toEqual(["pocket", "drill", "contour", "bevel", "under"]);
    for (const [name, file] of Object.entries(files)) {
      const other = others[name];
      // What gives no file at this size, as the drill in a smaller hole, gives none of the part made so, for the same reason.
      if (typeof file === "string" && typeof other === "string") expect(movesApart(file, other), name).toBeNull();
      else expect(textsApart(JSON.stringify(file), JSON.stringify(other), 0.011), name).toBeNull();
    }
    expect(typeof files.drill).toBe(s < 1 ? "object" : "string");
    expect(typeof files.contour).toBe("string");
  });
});
