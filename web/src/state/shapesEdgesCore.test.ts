// A part's shapes of the back, left and right edges after each change that carries them (the front's are in `shapesFollowCore.test.ts`
// and `shapesWaysCore.test.ts`), against the core's own find where the page's copy of the core is built (`npm run wasm`). See
// `shapesKit.ts`.

import { beforeAll, describe, expect, it, vi } from "vitest";
import { facesBroughtUp } from "../model/facesUp";
import type { Pocket } from "../model/edgeMesh";
import { fitStock } from "./axisFit";
import { makeKit, type App, type Wasm } from "./shapesKit";

const mocks = vi.hoisted(() => ({ wasm: null as unknown }));

vi.mock("../core/client", () => ({
  core: {
    call: async (method: string, ...args: unknown[]) => {
      const wasm = mocks.wasm as Wasm;
      const json = JSON.stringify(args[0]);
      if (method === "projectToFile") return wasm.projectToFile(json);
      if (method === "stepSides") return JSON.parse(wasm.stepSides(json));
      if (method === "materialHeld") return JSON.parse(wasm.materialHeld(json));
      if (method === "modelChecks") return [];
      throw new Error(`no ${method} in a test`);
    },
  },
}));

type Files = { readFileSync(path: URL): Uint8Array; existsSync(path: URL): boolean };
const { existsSync, readFileSync }: Files = await import("node:" + "fs");
const wasmFile = new URL("../wasm/inlay_wasm_bg.wasm", import.meta.url);

describe.skipIf(!existsSync(wasmFile))("a part's shapes of the back, left and right edges", async () => {
  const wasm = await import("../wasm/inlay_wasm");
  wasm.initSync({ module: readFileSync(wasmFile) });
  mocks.wasm = wasm;
  const kit = makeKit(wasm);
  // The block of the kit, with a pocket off the middle in each of these edges too.
  const notch: Pocket = [8, 3, 16, 7, 4];
  kit.version("e".repeat(64), { top: [12, 15, 3, 4], bottom: [8, 8, 18, 20, 3], front: notch, back: notch, left: notch, right: notch });
  beforeAll(() => void vi.stubGlobal("confirm", () => true));

  /** Each edge, and the one quarter turn that brings it up. */
  const EDGES = [
    ["back", "x", 90],
    ["left", "y", 90],
    ["right", "y", 270],
  ] as const;

  const fit = async (a: App, margin: number) => {
    a.send({
      type: "editDrawing",
      update: (p) => {
        const made = fitStock(p, margin);
        if (!("project" in made)) throw new Error(made.refused);
        return made.project;
      },
    });
    await a.settle();
  };
  const stock = (input: object) => (a: App) => a.cmd("stock_set", input);

  const followed = (a: App) => expect(kit.check(a)).toEqual({ stale: [], steps: { drill: "follows", top: "follows", edge: "follows" } });

  const changes: [string, (a: App) => Promise<unknown>][] = [
    ["a fit with margin 3", (a) => fit(a, 3)],
    ["a fit with margin 12", (a) => fit(a, 12)],
    ["a move of the part", (a) => a.cmd("model_place", { id: 1, x: 17, y: 13 })],
    ["a stock width change", stock({ width: 84 })],
    ["a stock height change", stock({ height: 72 })],
    ["a stock thickness change", stock({ thickness: 18 })],
    ["a move, a thickness change and undo", async (a) => {
      await a.cmd("model_place", { id: 1, x: 14, lift: 1 });
      await a.cmd("stock_set", { thickness: 17 });
      followed(a);
      await a.cmd("history_undo", {});
      expect(a.now().project.base.thickness).toBe(17);
    }],
  ];

  describe.each(EDGES)("the %s edge", (face, about, angle) => {
    it.each(changes)("goes with the part through %s", async (_name, change) => {
      const a = await kit.app({ turns: false });
      await a.turn("edge", angle, about);
      expect(facesBroughtUp(a.now().project.steps)).toEqual([face]);
      await a.add("edge", "pocket", kit.shapeOf(a, face), { clearingToolIds: ["m"] });
      followed(a);
      const before = a.now().project;
      await change(a);
      expect(a.now().project).not.toBe(before);
      followed(a);
    });
  });
});
