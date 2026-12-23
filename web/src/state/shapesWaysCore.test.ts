// The ways the page changes a part's place or the stock, one by one: after each, the drawing's shapes of the part are those the core finds
// for the project as it now is, or are marked lost where the step that holds one then waits, and every step cuts where the part is. Against
// the core's own find and build, where the page's copy of the core is built (`npm run wasm`). Fit stock to shapes and undo across a change
// of the thickness are in `shapesFollowCore.test.ts`.

import { beforeAll, describe, expect, it, vi } from "vitest";
import type { Face, FoundShape, PlacedModel, Project } from "../core/types";
import { facesAsked } from "../model/facesUp";
import { replaceModel, type Replacing } from "../model/replace";
import { rewriteShapes } from "../model/rewrite";
import { withFacesFound } from "../model/undersides";
import { alignHolds, centreSelection, copySelection, flushWithTop, moveSelection, partTurnedInPlace, sitOnBottom, turnSelection, withSelectionZ } from "./arrangeParts";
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

describe.skipIf(!existsSync(wasmFile))("a part's shapes after each way the page changes its place or the stock", async () => {
  const wasm = await import("../wasm/inlay_wasm");
  wasm.initSync({ module: readFileSync(wasmFile) });
  mocks.wasm = wasm;
  const kit = makeKit(wasm);
  beforeAll(() => void vi.stubGlobal("confirm", () => true));

  const followed = (a: App, expected: Partial<Record<StepName, Held>> = EVERY) => expect(kit.check(a)).toEqual({ stale: [], steps: expected });

  /** A part's shapes written anew with `change` made to it, as "Its file" does: found for the faces the list asks and the drawing holds. */
  const rewrite = async (a: App, change?: (model: PlacedModel) => PlacedModel) => {
    const find = async (model: PlacedModel): Promise<FoundShape[]> => {
      const project = a.now().project;
      const ask = (face: Face) => [face, async () => ({ shapes: kit.found(model, project, face), notes: [] as string[] })] as const;
      return (await withFacesFound({ shapes: kit.found(model, project, "top"), notes: [] }, facesAsked(project).map(ask))).shapes;
    };
    const written = await rewriteShapes({ project: () => a.now().project, find, change: async (update) => (a.send({ type: "editDrawing", update }), a.now().project) }, 1, change);
    expect(written.how).toBe("written");
    await a.settle();
  };

  const place = (input: object) => (a: App) => a.cmd("model_place", { id: 1, ...input });
  const stock = (input: object) => (a: App) => a.cmd("stock_set", input);
  const undo = (a: App) => a.cmd("history_undo", {});
  const redo = (a: App) => a.cmd("history_redo", {});
  /** The turns of the list switched off or on again, as a step's menu does. */
  const turns = async (a: App, suppressed: boolean) => {
    a.send({ type: "updateProject", update: (p) => ({ ...p, steps: p.steps.map((s) => (s.task.type === "turn" ? { ...s, suppressed } : s)) }) });
    await a.settle();
  };
  const page = (width: number, height: number) => ({ sourceName: "new.svg", width, height, scale: 1, mirror: false, regions: [{ id: 0, outer: [[1, 1], [6, 1], [6, 6], [1, 6]] as [number, number][], holes: [] }] });

  /** A part turned in its place shows an edge other faces: the step on the front edge's shape lacks it, and waits. */
  const TURNED: Record<StepName, Held> = { ...EVERY, front: "waits" };
  /** The part's top hole is elsewhere in another body, with another key: the drilling lacks it, and waits. */
  const MOVED_HOLE: Record<StepName, Held> = { ...EVERY, drill: "waits" };

  type Way = [string, (a: App) => unknown, Partial<Record<StepName, Held>>?];
  const ways: Way[] = [
    // The part's place.
    ["model_place x", place({ x: 14 })],
    ["model_place y", place({ y: 13 })],
    ["model_place lift", place({ lift: 2 })],
    ["model_place x, y and lift together", place({ x: 7, y: 14, lift: 3 })],
    ["model_place turn 90", place({ turn: 90 }), TURNED],
    ["model_place turn 30", place({ turn: 30 }), TURNED],
    ["model_place turn 180 with a move and a lift", place({ turn: 180, x: 14, lift: 2 }), TURNED],
    ["moveSelection, as a drag and the arrows", (a) => a.edit((d) => moveSelection(d, [], [1], 3, 2))],
    ["the Z field (withSelectionZ)", (a) => a.edit((d) => withSelectionZ(d, [1], 14, "bottom", -11))],
    ["turnSelection 90", (a) => a.edit((d) => turnSelection(d, [], [1], 90, [0.5, 0.5])), TURNED],
    ["turnSelection 30", (a) => a.edit((d) => turnSelection(d, [], [1], 30, [0, 0])), TURNED],
    ["flushWithTop, then sitOnBottom", async (a) => {
      expect(alignHolds(a.now().project.design!, [1], 14)).toEqual({ flush: false, sit: true });
      await a.edit((d) => flushWithTop(d, [1], 14));
      followed(a);
      await a.edit((d) => sitOnBottom(d, [1]));
    }],
    ["flushWithTop", (a) => a.edit((d) => flushWithTop(d, [1], 14))],
    ["centreSelection", (a) => a.edit((d) => centreSelection(centreSelection(d, [], [1], "x"), [], [1], "y"))],
    ["another side up and back (model_place sideUp's writing)", async (a) => {
      await rewrite(a, (m) => ({ ...m, up: "-z" }));
      await rewrite(a, (m) => ({ ...m, up: "+z", lift: 2 }));
    }],
    ["turned a quarter about X four times (partTurnedInPlace)", async (a) => {
      for (let i = 0; i < 4; i++) await rewrite(a, (m) => partTurnedInPlace(m, "x", 1, [0.5, 0.5], "bottom"));
    }],
    ["the shapes written anew as they are", (a) => rewrite(a)],
    ["another body (rewriteShapes)", async (a) => {
      kit.version("e".repeat(64), { top: [25, 15, 3, 4], bottom: [20, 8, 30, 20, 3], front: [20, 3, 28, 7, 4] }, 1);
      await rewrite(a, (m) => ({ ...m, body: 1 }));
    }, MOVED_HOLE],
    // The stock.
    ["stock_set width", stock({ width: 95 })],
    ["stock_set height", stock({ height: 72 })],
    ["stock_set width and height made less", stock({ width: 62, height: 52 })],
    ["stock_set thickness", stock({ thickness: 18 })],
    ["stock_set thickness made less", stock({ thickness: 12 })],
    ["stock_set origin", stock({ origin: { x: "middle", y: "middle", z: "bed" } })],
    ["stock_set width, height, thickness and fitToShapes at once", stock({ width: 90, height: 70, thickness: 16, fitToShapes: 7 })],
    // Undo and redo.
    ["undo after a move", async (a) => { await place({ x: 14 })(a); await undo(a); }],
    ["undo and redo after a lift", async (a) => { await place({ lift: 2 })(a); await undo(a); followed(a); await redo(a); }],
    ["undo and redo of a stock width change", async (a) => { await stock({ width: 95 })(a); await undo(a); followed(a); await redo(a); }],
    // A project that comes in.
    ["openProject of a saved project", (a) => a.send({ type: "openProject", project: kit.accepted(a.now().project) })],
    ["loaded", (a) => {
      const s = a.now();
      a.send({ type: "loaded", tools: s.tools, lists: s.lists, home: s.home, machine: s.machine, defaults: s.defaults, project: kit.accepted(s.project), projects: [], folders: [] });
    }],
    // The list's turns.
    ["the turns switched off, the part moved, and on again", async (a) => { await turns(a, true); await place({ x: 14, y: 12, lift: 1 })(a); await turns(a, false); }],
    ["the turns switched off, the stock made thicker and wider, and on again", async (a) => { await turns(a, true); await stock({ thickness: 17, width: 90, height: 66 })(a); await turns(a, false); }],
    // Parts taken away, brought back and copied.
    ["model_remove and undo", async (a) => { await a.cmd("model_remove", { id: 1 }); await undo(a); }],
    ["model_remove, thickness, undo", async (a) => { await a.cmd("model_remove", { id: 1 }); await stock({ thickness: 18 })(a); await undo(a); }],
    ["a part copied (copySelection, which duplicate runs)", (a) => a.edit((d) => copySelection(d, [], [1]).design)],
    ["a part copied in a stock with room, then the original moved", async (a) => {
      await stock({ width: 140 })(a);
      await a.edit((d) => copySelection(d, [], [1]).design);
      expect(a.now().project.design!.models).toHaveLength(2);
      await place({ y: 14 })(a);
    }],
  ];

  it.each(ways)("%s", async (_name, way, expected) => {
    const a = await kit.app();
    await way(a);
    await a.settle();
    followed(a, expected ?? EVERY);
  });

  // A bar takes no turn by hand, so there is no shape of another face to carry here.
  it("the bar on the 4th axis and back to the bed", async () => {
    const a = await kit.app({ turns: false });
    await a.cmd("stock_set", { held: "axis" });
    expect(kit.check(a).stale).toEqual([]);
    await a.cmd("stock_set", { held: "bed" });
    followed(a, { drill: "follows", top: "follows" });
  });

  it.each([
    ["added beside the drawing", false],
    ["that replaces the drawing", true],
  ])("a drawing with a page of another size %s", async (_name, replace) => {
    const a = await kit.app();
    a.send({ type: "addDrawing", design: page(100, 90), replace });
    await a.settle();
    expect(a.now().project.design!.width).toBe(replace ? 100 : 80);
    // A drawing that replaces takes every step away: the shapes stay with the part.
    followed(a, replace ? {} : EVERY);
  });

  it("model_replace: a new version of the part's file with its hole deeper and its pockets elsewhere", async () => {
    const a = await kit.app();
    const next = "f".repeat(64);
    const old = kit.version("e".repeat(64), { top: [12, 15, 3, 4], bottom: [8, 8, 18, 20, 3], front: [8, 3, 16, 7, 4] });
    const made = kit.version(next, { top: [12, 15, 3, 5], bottom: [9, 9, 19, 21, 3], front: [10, 3, 18, 7, 4] });
    const part = (mesh: Float32Array) => ({ triangles: mesh, size: [40, 30, 10] as [number, number, number], bodies: 1, kinds: {} });
    const to: Replacing = {
      fingerprintOf: async () => next,
      read: async () => part(made.mesh),
      keep: async () => undefined,
      lookAgain: () => undefined,
      partOf: async () => part(old.mesh),
      refit: async (placed, before, after) => JSON.parse(wasm.modelRefitted(JSON.stringify(placed), before.triangles, after.triangles)),
      features: async (_part, placed) => {
        const project = a.now().project;
        const ask = (face: Face) => [face, async () => ({ shapes: kit.found(placed, project, face), notes: [] as string[] })] as const;
        return withFacesFound({ shapes: kit.found(placed, project, "top"), notes: [] }, facesAsked(project).map(ask));
      },
      match: async (was, now) => JSON.parse(wasm.matchFeatures(JSON.stringify(was), JSON.stringify(now))),
      carryLevels: async (picked, was, now) => JSON.parse(wasm.carriedLevels(JSON.stringify(picked), JSON.stringify(was), JSON.stringify(now))),
      project: () => a.now().project,
      change: async (update: (p: Project) => Project) => (a.send({ type: "editDrawing", update }), a.now().project),
    };
    expect((await replaceModel({ name: "new.step", bytes: new Uint8Array([1]) }, 1, to)).how).toBe("replaced");
    await a.settle();
    followed(a);
  });

  it.each([
    ["shapes_move", { dx: 3, dy: 0 }],
    ["shapes_rotate", { degrees: 90 }],
    ["shapes_scale", { factor: 2 }],
    ["shapes_mirror", { axis: "x" }],
    ["shapes_duplicate", {}],
    ["shapes_remove", {}],
  ])("%s refuses a part's shape, and the shapes stay as they were", async (command, input) => {
    const a = await kit.app();
    const before = a.now().project;
    await expect(a.cmd(command, { ids: [kit.shapeOf(a, "top")], ...input })).rejects.toThrow();
    expect(a.now().project).toBe(before);
  });
});
