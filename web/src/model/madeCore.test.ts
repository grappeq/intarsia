// A cuboid and a cylinder added and resized by the app's own reader and the core: the part has the size typed, and the steps keep
// its shapes and give their files, however much it changed and however it lies. Where the page's copy of the core is built
// (`npm run wasm`).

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

import { runCommand } from "../agent/commands";
import type { Host } from "../agent/host";
import type { PlacedModel, Project, Ring } from "../core/types";
import { modelBox } from "../state/arrange";
import { DEFAULT_MACHINE, DEFAULT_SETUP, newProject } from "../state/model";
import { initial, reducer, type Action, type AppState } from "../state/store";
import { addMade } from "./addMade";
import { bodyRange, rangeOf } from "./bodies";
import type { Bringing } from "./bring";
import { withFeatures } from "./features";
import { withMade } from "./madeRead";
import type { MadeShape, MadeSize } from "./madeShape";
import { stepOfMade } from "./madeStep";
import type { Found } from "./notes";
import { createParts } from "./parts";
import { ANGLE } from "./reader";
import { readStep } from "./readStep";
import type { Replacing } from "./replace";
import { resizeMade, type Fractions } from "./resizeMade";
import { TOOLS } from "./scaledKit";
import { readScaled, type PartOf } from "./scaledPart";

type Files = { readFileSync(path: URL): Uint8Array; existsSync(path: URL): boolean };
const { existsSync, readFileSync }: Files = await import("node:" + "fs");
const wasmFile = new URL("../wasm/inlay_wasm_bg.wasm", import.meta.url);

// Long enough to cut through the thick stock the largest part lies in, in few passes and so quickly.
const LONG = TOOLS.map((tool) => ({ ...tool, fluteLength: 200, cutting: tool.cutting.map((row) => ({ ...row, stepover: tool.diameter / 2, stepdown: 60 })) }));

const CUBOID: MadeShape = { kind: "cuboid", width: 80, height: 60, tall: 20 };
const CYLINDER: MadeShape = { kind: "cylinder", diameter: 30, tall: 20 };
const MIDDLE: Fractions = [0.5, 0.5, 0.5];

describe.skipIf(!existsSync(wasmFile))("a made shape in a project", async () => {
  const wasm = await import("../wasm/inlay_wasm");
  wasm.initSync({ module: readFileSync(wasmFile) });
  mocks.wasm = wasm;
  const k = await OcctKernel.init();
  const files = new Map<string, Uint8Array>();
  const read = withMade(
    readScaled(async (bytes, deflection) => {
      const part = readStep(k, bytes.buffer.slice(bytes.byteOffset, bytes.byteOffset + bytes.byteLength) as ArrayBuffer, { deflection, angle: ANGLE });
      k.releaseAll();
      return part;
    }),
  );
  const parts = createParts(read, async (fingerprint) => files.get(fingerprint));
  const triangles = async (model: PlacedModel) => {
    const part = await parts(model);
    return rangeOf(part.triangles, bodyRange(part, model.body));
  };
  const find = async (model: PlacedModel): Promise<Found> => {
    const part = await parts(model);
    return JSON.parse(wasm.modelFeaturesOfFace(part.triangles, JSON.stringify(model), JSON.stringify(part.faces ?? null), JSON.stringify(newProject("x")), "top"));
  };
  const fingerprintOf = async (bytes: Uint8Array) => wasm.modelFingerprint(bytes);

  function app(first: Partial<Project> = {}) {
    let state: AppState = { ...initial, ready: true, tools: LONG, machine: DEFAULT_MACHINE, defaults: DEFAULT_SETUP, project: { ...newProject("Made"), base: { thickness: 150, material: "hardwood" }, design: { sourceName: "", width: 260, height: 260, scale: 1, mirror: false, regions: [] }, ...first } as Project };
    const send = (action: Action) => void (state = reducer(state, action));
    const host: Host = { state: () => state, preview: (action) => reducer(state, action), apply: async (action) => (send(action), state) };
    const change = async (update: (p: Project) => Project) => (send({ type: "editDrawing", update }), state.project);
    const keep = async ({ fingerprint, bytes }: { fingerprint: string; bytes: Uint8Array }) => void files.set(fingerprint, bytes);
    const bringing: Bringing = {
      fingerprintOf,
      read: (of: PartOf, bytes) => (files.set(of.fingerprint, bytes), parts(of)),
      has: async (fingerprint) => files.has(fingerprint),
      keep,
      project: () => state.project,
      change,
      checks: async () => [],
      features: async (_part, placed) => (await find(placed)).shapes,
    };
    const replacing: Replacing = {
      fingerprintOf,
      read: (of, bytes) => (files.set(of.fingerprint, bytes), parts(of)),
      keep,
      lookAgain: () => {},
      partOf: (of) => parts(of),
      refit: async (placed, before, after, body) => JSON.parse(wasm.modelRefitted(JSON.stringify(placed), rangeOf(before.triangles, bodyRange(before, placed.body)), rangeOf(after.triangles, bodyRange(after, body)))),
      features: async (_part, placed) => find(placed),
      match: async (old, found) => JSON.parse(wasm.matchFeatures(JSON.stringify(old), JSON.stringify(found))),
      carryLevels: async (picked, old, found) => JSON.parse(wasm.carriedLevels(JSON.stringify(picked), JSON.stringify(old), JSON.stringify(found))),
      project: () => state.project,
      change,
    };
    const model = () => state.project.design!.models![0];
    const regions = () => state.project.design!.regions;
    const add = async (type: string, shape: number, task: object) => void (await runCommand("step_add", { type, shapeIds: [shape], task }, host));
    /** The files of the steps, or why there is none. */
    const built = async () => {
      const project = state.project;
      const text = JSON.stringify(project);
      for (const id of JSON.parse(wasm.buildPartsLacking(text)) as number[]) wasm.buildPartKeep(await triangles(model()), JSON.stringify(project.design!.models!.find((m) => m.id === id)));
      return project.steps.map((step) => {
        try {
          return String(JSON.parse(wasm.exportSteps(text, JSON.stringify([step.id]))).gcode).length > 100;
        } catch (error) {
          return `${step.task.type}: ${(error as Error).message ?? error}`;
        }
      });
    };
    return { state: () => state, send, bringing, replacing, model, regions, add, built };
  }

  /** The part added, made to stand as `stance` says, with a pocket and a contour on its outline and a chamfer on its top rim where it has one. */
  async function opened(shape: MadeShape, stance: Partial<PlacedModel>, files = true) {
    const a = app();
    const got = await addMade(shape, a.bringing);
    expect(got.how).toBe("placed");
    if (Object.keys(stance).length > 0) {
      const first = { ...a.model(), ...stance, at: [70, 70] as [number, number] };
      const placed: PlacedModel = JSON.parse(wasm.modelRefitted(JSON.stringify(first), await triangles(first), await triangles(first)));
      const design = { ...a.state().project.design!, models: [placed], regions: [], layers: undefined };
      const shapes = (await find(placed)).shapes;
      a.send({ type: "editDrawing", update: (p) => ({ ...p, design: withFeatures(design, placed.id, shapes, []) }) });
    }
    const outline = a.regions().find((r) => r.feature!.kind === "outline")!.id;
    // A cylinder lying down has no flat floor over the bottom to pocket: its outline is a contour's alone.
    if (!(shape.kind === "cylinder" && stance.up === "+x")) await a.add("pocket", outline, { clearingToolIds: ["l"] });
    await a.add("contour", outline, { toolId: "l" });
    const rim = a.regions().find((r) => r.feature!.kind === "edge");
    if (rim) await a.add("chamfer", rim.id, { toolId: "v", width: 0.5 });
    if (files) expect(await a.built()).toEqual(a.state().project.steps.map(() => true));
    return a;
  }

  /** How wide and deep the part's outline is, mm, along the part's own axes. */
  const outlineSize = (a: Awaited<ReturnType<typeof opened>>) => {
    const turn = (-(a.model().turn ?? 0) * Math.PI) / 180;
    const ring: Ring = a.regions().find((r) => r.feature!.kind === "outline" && !r.feature!.lost)!.outer.map(([x, y]) => [x * Math.cos(turn) - y * Math.sin(turn), x * Math.sin(turn) + y * Math.cos(turn)]);
    return [0, 1].map((i) => Math.max(...ring.map((p) => p[i])) - Math.min(...ring.map((p) => p[i])));
  };

  const CHANGES: Record<MadeShape["kind"], [string, Partial<Record<MadeSize, number>>][]> = {
    cuboid: [
      ["wider", { width: 95 }],
      ["narrower", { width: 55 }],
      ["much smaller", { width: 20, height: 20 }],
      ["much larger", { width: 140, height: 105 }],
      ["taller", { tall: 45 }],
      ["lower", { tall: 5 }],
      ["several at once", { width: 25, height: 140, tall: 35 }],
    ],
    cylinder: [
      ["wider", { diameter: 38 }],
      ["narrower", { diameter: 22 }],
      ["much smaller", { diameter: 9 }],
      ["much larger", { diameter: 110 }],
      ["taller", { tall: 45 }],
      ["lower", { tall: 5 }],
      ["several at once", { diameter: 17, tall: 40 }],
    ],
  };
  const STANCES: [string, Partial<PlacedModel>][] = [
    ["as added", {}],
    ["scaled before", { scale: 1.5 }],
    ["turned by 30 degrees", { turn: 30 }],
    ["on another side", { up: "+x" }],
    ["lifted", { lift: 9 }],
  ];

  describe.each([CUBOID, CYLINDER])("of kind $kind", (shape) => {
    describe.each(STANCES)("%s", (_name, stance) => {
      it.each(CHANGES[shape.kind])("keeps the steps' shapes made %s, and back", async (change, sizes) => {
        // The files are made for the change of every size alone: they take the most of the time.
        const files = change === "several at once";
        const a = await opened(shape, stance, files);
        const ids = a.state().project.steps.map((s) => s.regionIds);
        const s = stance.scale ?? 1;
        const first: Partial<Record<MadeSize, number>> = Object.fromEntries(Object.entries(shape).filter(([key]) => key !== "kind").map(([key, v]) => [key, (v as number) * s]));
        for (const typed of [sizes, first]) {
          // A lifted part is held by its bottom, which a size cannot take down to the stock's.
          const got = await resizeMade(a.replacing, 1, typed, stance.lift ? [0.5, 0.5, 0] : MIDDLE);
          if (got.how !== "replaced") throw new Error(got.text);
          expect([got.what.lost, got.what.gone, got.what.added]).toEqual([[], [], []]);
          expect(a.state().project.steps.map((step) => step.regionIds)).toEqual(ids);
          expect(a.regions().filter((r) => ids.flat().includes(r.id) && !r.feature!.lost).length).toBe(new Set(ids.flat()).size);
          expect("scale" in a.model()).toBe(false);
          const now = { ...first, ...sizes, ...(typed === first ? first : {}) };
          const [x, y, z] = [now.width ?? now.diameter!, now.height ?? now.diameter!, now.tall!];
          const stood = stance.up === "+x" ? [z, y, x] : [x, y, z];
          stood.forEach((v, i) => expect(Math.abs(a.model().size[i] - v)).toBeLessThan(0.01));
          outlineSize(a).forEach((v, i) => expect(Math.abs(v - stood[i])).toBeLessThan(0.01));
          if (files) expect(await a.built()).toEqual(a.state().project.steps.map(() => true));
        }
      });
    });
  });

  it("keeps the point held where it was, is one step to undo, and says nothing changed for the size it has", async () => {
    const a = app();
    await addMade(CUBOID, a.bringing, undefined, { x: 100, y: 120 });
    expect(modelBox(a.model())).toEqual([100, 120, 180, 180]);
    const was = structuredClone(a.state().project);
    const undo = a.state().undo.length;
    expect((await resizeMade(a.replacing, 1, { width: 80 }, MIDDLE)).how).toBe("same");
    expect(a.state().undo.length).toBe(undo);
    await resizeMade(a.replacing, 1, { width: 40, height: 20 }, [1, 1, 0]);
    modelBox(a.model()).forEach((v, i) => expect(v).toBeCloseTo([140, 160, 180, 180][i], 3));
    expect(a.state().undo.length).toBe(undo + 1);
    a.send({ type: "undoDrawing" });
    expect(a.state().project.design).toEqual(was.design);
  });

  it("refuses a lifted part a size that reaches the bottom, and changes nothing", async () => {
    const a = await opened(CUBOID, { lift: 9 });
    const was = a.state().project;
    await expect(resizeMade(a.replacing, 1, { tall: 40 }, [0.5, 0.5, 1])).rejects.toThrow("reaches the stock's bottom");
    expect(a.state().project).toBe(was);
    await resizeMade(a.replacing, 1, { tall: 40 }, [0.5, 0.5, 0]);
    expect(a.model().lift).toBeCloseTo(9, 6);
  });

  it("refuses a part it did not make, a size the kind has not, and one out of the limits", async () => {
    const a = app();
    await addMade(CYLINDER, a.bringing);
    await expect(resizeMade(a.replacing, 1, { width: 5 }, MIDDLE)).rejects.toThrow("A cylinder has no width");
    await expect(resizeMade(a.replacing, 1, { tall: 6000 }, MIDDLE)).rejects.toThrow("at most 5000");
    await expect(resizeMade(a.replacing, 2, { tall: 6 }, MIDDLE)).rejects.toThrow("no part 2");
    const theirs = new TextEncoder().encode(new TextDecoder().decode(stepOfMade(CYLINDER)) + "\n");
    const fingerprint = await fingerprintOf(theirs);
    files.set(fingerprint, theirs);
    a.send({ type: "editDrawing", update: (p) => ({ ...p, design: { ...p.design!, models: [{ ...p.design!.models![0], fingerprint }] } }) });
    await expect(resizeMade(a.replacing, 1, { tall: 6 }, MIDDLE)).rejects.toThrow("not a cuboid or a cylinder made here");
  });

  it("is added as a part like any other: named in turn, placed again where its file is not kept, and on the axis a cylinder lies along the bar", async () => {
    const a = app();
    expect((await addMade(CUBOID, a.bringing)).text).toBe("Cuboid 1: 80 × 60 × 20 mm.");
    await addMade(CUBOID, a.bringing);
    expect(a.state().project.design!.models!.map((m) => m.name)).toEqual(["Cuboid 1", "Cuboid 2"]);
    files.clear();
    expect((await addMade(CUBOID, a.bringing)).how).toBe("placed");
    const bar = app({ base: { thickness: 30, material: "hardwood", held: "axis", bar: "round" }, design: { sourceName: "", width: 200, height: 30, scale: 1, mirror: false, regions: [] } } as Partial<Project>);
    await addMade({ kind: "cylinder", diameter: 20, tall: 90 }, bar.bringing);
    expect(bar.model().up).toBe("+x");
    [90, 20, 20].forEach((v, i) => expect(Math.abs(bar.model().size[i] - v)).toBeLessThan(0.01));
  });

  it("makes the page of a project without a drawing, from the part", async () => {
    const a = app({ design: null });
    await addMade(CUBOID, a.bringing);
    expect([a.state().project.design!.width, a.state().project.design!.height, a.model().at]).toEqual([90, 70, [5, 5]]);
  });
});
