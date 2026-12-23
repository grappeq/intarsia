// A part's shapes after "Fit stock to shapes" and after an undo or redo across a change of the stock's thickness, against the core's own
// find, where the page's copy of the core is built (`npm run wasm`). See `shapesKit.ts`.

import { beforeAll, describe, expect, it, vi } from "vitest";
import { fitStock } from "./axisFit";
import { keepOnly } from "./arrange";
import { EVERY, makeKit, type App, type Held, type StepName, type Wasm } from "./shapesKit";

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

describe.skipIf(!existsSync(wasmFile))("a part's shapes after a fit of the stock and after undo", async () => {
  const wasm = await import("../wasm/inlay_wasm");
  wasm.initSync({ module: readFileSync(wasmFile) });
  mocks.wasm = wasm;
  const kit = makeKit(wasm);
  beforeAll(() => void vi.stubGlobal("confirm", () => true));

  const followed = (a: App, expected: Partial<Record<StepName, Held>> = EVERY) => expect(kit.check(a)).toEqual({ stale: [], steps: expected });

  /** The button's own way: `useFit`. */
  const button = async (a: App, margin: number) => {
    const made = fitStock(a.now().project, margin);
    if ("refused" in made) throw new Error(made.refused);
    a.send({
      type: "editDrawing",
      update: (p) => {
        const again = fitStock(p, margin);
        return "project" in again ? again.project : p;
      },
    });
    await a.settle();
  };
  const agent = async (a: App, margin: number) => void (await a.cmd("stock_set", { fitToShapes: margin }));

  it("has a part whose every step cuts where the core says before anything changes", async () => followed(await kit.app()));

  describe.each([
    ["the button", button],
    ["stock_set fitToShapes", agent],
  ] as const)("Fit stock to shapes by %s", (_name, fit) => {
    it.each([3, 9, 11, 12, 14])("margin %i: the shapes of the top, the underside and the front edge go with the part", async (margin) => {
      const a = await kit.app();
      await fit(a, margin);
      expect(a.now().project.design!.models![0].at).toEqual([margin, margin]);
      followed(a);
      // And the file the core is given is one it takes, as it is saved and opened again.
      a.send({ type: "openProject", project: kit.accepted(a.now().project) });
      followed(a);
    });
  });

  it("keepOnly: what is kept beside a part is fitted with the part's shapes carried", async () => {
    const a = await kit.app();
    await a.edit((d) => ({ ...d, regions: [...d.regions, { id: 100, outer: [[60, 40], [70, 40], [70, 50], [60, 50]], holes: [] }, { id: 101, outer: [[1, 1], [5, 1], [5, 5], [1, 5]], holes: [] }] }));
    a.send({ type: "editDrawing", update: (p) => keepOnly(p, [100], 5) });
    await a.settle();
    expect(a.now().project.design!.models![0].at).toEqual([5, 5]);
    followed(a);
  });

  /** The thickness changed as the stock's settings change it: no step of the drawing to undo. */
  const thickness = (a: App, value: number) => a.cmd("stock_set", { thickness: value });
  const undo = (a: App) => a.cmd("history_undo", {});
  const redo = (a: App) => a.cmd("history_redo", {});
  const move = (a: App) => a.cmd("model_place", { id: 1, x: 14 });
  const lift = (a: App) => a.cmd("model_place", { id: 1, lift: 2 });

  it.each([15, 16, 18])("move, thickness %i, undo: the shapes hang on the thickness the stock has now", async (to) => {
    const a = await kit.app();
    await move(a);
    await thickness(a, to);
    await undo(a);
    expect(a.now().project.base.thickness).toBe(to);
    followed(a);
  });

  it.each([15, 16, 18])("move, undo, thickness %i, redo: the same", async (to) => {
    const a = await kit.app();
    await move(a);
    await undo(a);
    await thickness(a, to);
    await redo(a);
    expect(a.now().project.base.thickness).toBe(to);
    followed(a);
  });

  it("thickness made less, then undone", async () => {
    const a = await kit.app();
    await thickness(a, 18);
    await lift(a);
    await thickness(a, 13);
    await undo(a);
    followed(a);
  });

  it("thickness changed between an undo and a redo of a stock width change", async () => {
    const a = await kit.app();
    await a.cmd("stock_set", { width: 90, height: 70 });
    await thickness(a, 16);
    await undo(a);
    followed(a);
    await thickness(a, 19);
    await redo(a);
    expect(a.now().project.design!.width).toBe(90);
    followed(a);
  });

  it("a fit undone and redone, with the thickness changed in between", async () => {
    const a = await kit.app();
    await agent(a, 12);
    await undo(a);
    followed(a);
    await redo(a);
    followed(a);
    await thickness(a, 18);
    await undo(a);
    followed(a);
    await redo(a);
    followed(a);
  });
});
