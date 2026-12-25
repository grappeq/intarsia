// A part's shapes of a slant in the drawing: when they are wanted, how they are written and written anew, what is picked and said at a
// slant, and, where the page's copy of the core is built, a drilling made as the page makes it on a part with a flat at 30 degrees.

import { describe, expect, it, vi } from "vitest";

type Files = { readFileSync(path: URL): Uint8Array; existsSync(path: URL): boolean };
const { existsSync, readFileSync }: Files = await import("node:" + "fs");
const wasmFile = new URL("../wasm/inlay_wasm_bg.wasm", import.meta.url);
const built = existsSync(wasmFile);

type Wasm = typeof import("../wasm/inlay_wasm");
const mocks = vi.hoisted(() => ({ wasm: null as null | Wasm }));
vi.mock("../core/client", () => ({
  core: {
    call: async (method: string, project: unknown) => {
      if (method === "stepSides") return JSON.parse(mocks.wasm!.stepSides(JSON.stringify(project)));
      throw new Error(`no ${method} in a test`);
    },
  },
}));

if (built) {
  const wasm = await import("../wasm/inlay_wasm");
  wasm.initSync({ module: readFileSync(wasmFile) });
  mocks.wasm = wasm;
}

import { shapesOnPage } from "../components/EdgePage";
import { createAngleCalls } from "../core/angleCalls";
import type { Design, FoundShape, PlacedModel, Project, Ring, Step, StepSide, Tool } from "../core/types";
import { DEFAULT_MACHINE, DEFAULT_SETUP, newProject, newStepOn } from "../state/model";
import { sidesAskedKey, sidesQuestion } from "../state/sidesAsked";
import { sidesCache } from "../state/sidesCache";
import { stepWhereBy } from "../state/stepWhere";
import { initial, reducer, type AppState } from "../state/store";
import { anglesAsked, angleWhy, createAngleKeeper, surelySame, withAngleWritten } from "./angleShapes";
import { blockPart } from "./edgeMesh";
import { allShapesOf, carried } from "./features";
import { newStepSide, pickView, shownBy, switchSides } from "./pickingFace";
import type { PartFace } from "./reader";
import { angleOfKey, ofShown, slantShown } from "./shapeFaces";
import { stepWaiting } from "./undersideWaits";
import { partName } from "./scaledPart";

const square = (x0: number, y0: number, w: number, h: number): Ring => [[x0, y0], [x0 + w, y0], [x0 + w, y0 + h], [x0, y0 + h]];
const shape = (key: string, x: number, size = 4, floor = 3): FoundShape => ({ outer: square(x, 0, size, size), holes: [], feature: { model: 1, key, kind: "area", top: floor + 5, floor } });
const K = "a30:area@1.00,2.00,3.00/up+z,0,0,0,0";
const part: PlacedModel = { id: 1, fingerprint: "a".repeat(64), name: "flat.step", up: "+z", at: [60, 13], size: [20, 14, 10] };
const design: Design = { sourceName: "", width: 185, height: 44, scale: 1, mirror: false, layers: [{ id: 0, name: "Layer 1" }], regions: [], models: [part] };
const turnStep = (to: number, id = "t"): Step => ({ id, name: "Turn", material: "hardwood", regionIds: [], task: { type: "turn", to } });
const holding = (ids: number[]): Step => ({ id: "d", name: "Drill", material: "hardwood", regionIds: ids, task: { type: "drill", toolId: "d", depth: 5 } });
const bar = (steps: Step[], with_: Design = design): Project => {
  const made = newProject("Bar");
  return { ...made, base: { ...made.base, thickness: 30, held: "axis" }, design: with_, steps };
};

describe("the angles whose shapes are wanted", () => {
  it("are the slant turns that count and those of the shapes steps hold, on the axis alone", () => {
    expect(anglesAsked(bar([turnStep(30), turnStep(90, "u"), turnStep(390, "v")]))).toEqual([30]);
    expect(anglesAsked(bar([{ ...turnStep(30), suppressed: true }]))).toEqual([]);
    const written = withAngleWritten(design, 1, 45, [shape("a45:area@1.00,2.00,3.00", 0)], []);
    expect(anglesAsked(bar([holding([0]), turnStep(30)], written))).toEqual([30, 45]);
    const onBed = bar([turnStep(30)]);
    expect(anglesAsked({ ...onBed, base: { ...onBed.base, held: undefined } })).toEqual([]);
  });
});

describe("shapes of an angle written anew", () => {
  const first = withAngleWritten(design, 1, 30, [shape(K, 0)], []);
  const held = [{ regionIds: [first.regions[0].id] }];

  it("keeps the id where the key and the outline say it is the same, wherever it now lies", () => {
    const moved = withAngleWritten(first, 1, 30, [shape(K, 7)], held);
    expect(moved.regions.map((r) => [r.id, r.outer[0][0], r.feature!.lost])).toEqual([[first.regions[0].id, 7, undefined]]);
    expect(withAngleWritten(moved, 1, 30, [shape(K, 7)], held)).toBe(moved);
  });

  it("marks a held shape lost, and gives the found one a new id, where it is not surely the same", () => {
    for (const other of [shape(K, 0, 6), shape(K, 0, 4, 1) && { ...shape(K, 0), feature: { ...shape(K, 0).feature, floor: 1 } }, shape(K.replace("1.00", "9.00"), 0)]) {
      const now = withAngleWritten(first, 1, 30, [other], held);
      expect(now.regions).toHaveLength(2);
      expect(now.regions.find((r) => r.id === first.regions[0].id)!.feature!.lost).toBe(true);
      expect(now.regions.find((r) => r.id !== first.regions[0].id)!.feature!.lost).toBeUndefined();
      expect(withAngleWritten(now, 1, 30, [other], held)).toBe(now);
    }
    expect(surelySame(first.regions[0], shape(K, 3))).toBe(true);
    // Found again as it was, it is itself again.
    const lost = withAngleWritten(first, 1, 30, [], held);
    expect(lost.regions[0].feature!.lost).toBe(true);
    expect(withAngleWritten(lost, 1, 30, [shape(K, 2)], held).regions[0]).toMatchObject({ id: first.regions[0].id, feature: { key: K } });
  });

  it("drops a shape no step holds that is not found, and leaves those of other angles", () => {
    const both = withAngleWritten(first, 1, 45, [shape("a45:area@1.00,2.00,3.00", 0)], []);
    const now = withAngleWritten(both, 1, 30, [], []);
    expect(now.regions.map((r) => angleOfKey(r.feature!.key))).toEqual([45]);
  });
});

describe("the keeper", () => {
  const run = async (project: Project, find: () => Promise<FoundShape[]>) => {
    let now = project;
    const look = createAngleKeeper(find);
    const step = async () => {
      await Promise.all(look(now, (update) => void (now = update(now))));
    };
    return { step, get: () => now, set: (p: Project) => (now = p) };
  };

  it("asks once for a stamp, again for a part moved, and writes what it had after an undo", async () => {
    let at = 0;
    const find = vi.fn(async () => [shape(K, at)]);
    const app = await run(bar([turnStep(30)]), find);
    await app.step();
    await app.step();
    expect(find).toHaveBeenCalledTimes(1);
    const before = app.get();
    at = 5;
    app.set({ ...before, design: { ...before.design!, models: [{ ...part, at: [65, 13] }] } });
    await app.step();
    expect(app.get().design!.regions[0].outer[0][0]).toBe(5);
    // Undone: the old placing, with a drawing that still has the new place.
    app.set({ ...app.get(), design: { ...app.get().design!, models: [part] } });
    await app.step();
    expect(find).toHaveBeenCalledTimes(2);
    expect(app.get().design!.regions[0].outer[0][0]).toBe(0);
  });

  it("hands a find that is out to whoever asks next, so that it can be waited for", async () => {
    let answer = (_: FoundShape[]) => {};
    const find = vi.fn(() => new Promise<FoundShape[]>((resolve) => void (answer = resolve)));
    let now: Project = { ...bar([turnStep(30)]), id: "waited" };
    const look = createAngleKeeper(find);
    const apply = (update: (p: Project) => Project) => void (now = update(now));
    const first = look(now, apply);
    const second = look(now, apply);
    expect(second).toEqual(first);
    expect(second).toHaveLength(1);
    answer([shape(K, 0)]);
    await Promise.all(second);
    expect(now.design!.regions).toHaveLength(1);
    expect(find).toHaveBeenCalledTimes(1);
  });

  it("says why where none are found, and marks what a step holds lost", async () => {
    const had = withAngleWritten(design, 1, 30, [shape(K, 0)], []);
    const project = { ...bar([turnStep(30), holding([0])], had), id: "failing" };
    const app = await run(project, async () => Promise.reject(new Error("The part is not inside the bar.")));
    await app.step();
    expect(app.get().design!.regions[0].feature!.lost).toBe(true);
    expect(angleWhy(app.get(), 1, 30)).toBe("The part's shapes seen with the bar turned to 30° could not be found: The part is not inside the bar.");
  });

  it("takes away shapes of an angle nothing wants any more", async () => {
    const had = withAngleWritten(design, 1, 30, [shape(K, 0)], []);
    const app = await run(bar([], had), async () => []);
    await app.step();
    expect(app.get().design!.regions).toEqual([]);
  });
});

const side = (stepId: string, n: number, angle: number, size?: [number, number, number]): StepSide => ({
  stepId,
  side: n,
  sideName: `side ${n}`,
  face: angle === 0 ? "top" : angle === 90 ? "back" : null,
  angle,
  stretch: n - 1,
  lie: null,
  rotation: angle === 30 ? [[1, 0, 0], [0, Math.cos(Math.PI / 6), -0.5], [0, 0.5, Math.cos(Math.PI / 6)]] : [[1, 0, 0], [0, 1, 0], [0, 0, 1]],
  ...(size ? { size } : {}),
});

describe("what a side at a slant shows", () => {
  const sides = [side("t", 2, 30), side("d", 2, 30)];
  const steps = [turnStep(30), holding([])];

  it("the shapes of that angle alone, on the switch and for a step", () => {
    const view = pickView(sides, steps, "d", null);
    expect(view).toMatchObject({ side: 2, angle: 30 });
    expect(shownBy(view)).toBe("a30");
    expect(switchSides(sides)).toEqual([1, 2]);
    expect(newStepSide(sides, 2)).toBe(2);
    expect(ofShown({ key: K }, slantShown(390))).toBe(true);
    expect(ofShown({ key: "outline@0" }, "a30")).toBe(false);

    let drawn = withAngleWritten(design, 1, 30, [shape(K, 0)], []);
    drawn = withAngleWritten(drawn, 1, 45, [shape("a45:area@1.00,2.00,3.00", 0)], []);
    drawn = { ...drawn, regions: [...drawn.regions, { id: 9, outer: square(0, 0, 4, 4), holes: [], feature: { model: 1, key: "area@top", kind: "area", floor: 1 } }] };
    expect(shapesOnPage(drawn, "a30", { type: "drill" }).map((r) => angleOfKey(r.feature!.key))).toEqual([30]);

    // Clicks: the shape of the angle goes in; a top shape does not.
    const state: AppState = { ...initial, ready: true, project: bar([turnStep(30), holding([])], drawn), activeStepId: "d" };
    expect(reducer(state, { type: "clickRegion", id: 9 }).project.steps[1].regionIds).toEqual([]);
    expect(reducer(state, { type: "clickWholePart", shape: 9 }).project.steps[1].regionIds).toEqual([]);
    expect(reducer(state, { type: "clickRegion", id: drawn.regions[0].id }).project.steps[1].regionIds).toEqual([drawn.regions[0].id]);
  });

  it("takes a step's thickness from the core's size, and says it has none without", () => {
    const project = bar(steps);
    expect(stepWhereBy([side("t", 2, 30, [185, 53, 48]), side("d", 2, 30, [185, 53, 48])], "d", project)).toMatchObject({ thickness: 48 });
    expect(stepWhereBy(sides, "d", project)).toMatchObject({ sized: false });
  });

  it("says why a step waits, in faces' words on the axis", () => {
    const drawn = withAngleWritten(design, 1, 45, [shape("a45:area@1.00,2.00,3.00", 0)], []);
    const id = drawn.regions[0].id;
    expect(stepWaiting(holding([id]), drawn, sides, steps)!.detail).toBe("Its shapes are the part's seen with the bar turned to 45°, and here the bar is turned to 30°: choose the part's shapes seen with the bar turned to 30°, or move the step.");
    const lost = withAngleWritten(withAngleWritten(design, 1, 30, [shape(K, 0)], []), 1, 30, [], [{ regionIds: [0] }]);
    expect(stepWaiting(holding([0]), lost, sides, steps)!.line).toBe("Shapes are lost");
    expect(stepWaiting(holding([0]), lost, sides, steps, () => "No shapes, because.")!.detail).toBe("No shapes, because.");
    const back: Design = { ...design, regions: [{ id: 4, outer: square(0, 0, 4, 4), holes: [], feature: { model: 1, key: "back:area@1", kind: "area", floor: 1 } }] };
    expect(stepWaiting(holding([4]), back, sides, steps)!.detail).toContain("seen from the back face,");
    expect(stepWaiting(holding([4]), back, [side("d", 1, 0)], [holding([4])])!.line).toBe("Shapes are on the back face");
  });
});

// A block with a round hole in its top, tipped 30 degrees back in its file: its flat is up with the bar turned to 30.
const block = blockPart(20, 14, 10, { top: [10, 7, 3, 5] });
const [c, s] = [Math.cos(Math.PI / 6), 0.5];
const tip = ([x, y, z]: number[]): [number, number, number] => [x, y * c + z * s, -y * s + z * c];
const corners = [0, 20].flatMap((x) => [0, 14].flatMap((y) => [0, 10].map((z) => tip([x, y, z]))));
const low = [0, 1, 2].map((k) => Math.min(...corners.map((p) => p[k])));
const size = [0, 1, 2].map((k) => Math.max(...corners.map((p) => p[k])) - low[k]) as [number, number, number];
const tipped = (p: number[]) => tip(p).map((v, k) => v - low[k]) as [number, number, number];
const mesh = new Float32Array(block.mesh.length);
for (let i = 0; i < mesh.length; i += 3) mesh.set(tipped([...block.mesh.slice(i, i + 3)]), i);
const faces = block.faces.map((face) => (face.kind === "plane" ? { ...face, normal: tip(face.normal), reversed: false } : { ...face, axis: tip(face.axis), at: tipped(face.at) })) as unknown as PartFace[];

describe.skipIf(!built)("a drilling on a part with a flat at 30 degrees, made as the page makes it", () => {
  const drill = { id: "d", name: "Drill 4", kind: "drill", diameter: 4, shankDiameter: 4, flutes: 2, tipAngle: 118, fluteLength: 40, cutting: [{ material: "hardwood", rpm: 10000, feed: 1000, plunge: 300, stepover: 1, stepdown: 1 }] } as unknown as Tool;
  const placed: PlacedModel = { ...part, fingerprint: "0".repeat(64), at: [60, 12], lift: 5, size };
  const calls = () => createAngleCalls(mocks.wasm!, () => null, () => ({ part: { triangles: mesh, faces }, setAside: false }));
  const errors = (project: Project): string[] => {
    const timeline = mocks.wasm!.stockTimeline(JSON.stringify(project));
    const said = JSON.parse(timeline.info).steps.flatMap((step: { errors: string[] }) => step.errors);
    timeline.free();
    return said;
  };

  it("builds with no error, and after the part is moved the old shapes are not cut at the old place", async () => {
    const made = newProject("Bar");
    let project: Project = {
      ...made,
      base: { thickness: 40, material: "hardwood", held: "axis", inChuck: 15, tailstock: false } as Project["base"],
      machine: { ...DEFAULT_MACHINE, holderDiameter: 30, holderHeight: 20, spindleDiameter: 50, axis: { axisBelowTop: 80, backY: -20, jaws: "none", chuckDiameter: 50, tailstockDiameter: 70, jawsFace: 44 } } as Project["machine"],
      tools: [drill],
      steps: [turnStep(30)],
      design: { ...design, height: 44, models: [placed] },
    };
    const look = createAngleKeeper(async (model, now, angle) => calls().modelFeaturesOfAngle(partName(model), model, null, now, angle).shapes);
    const keep = () => Promise.all(look(project, (update) => void (project = reducer({ ...initial, ready: true, machine: project.machine!, tools: [drill], project }, { type: "updateProject", update }).project)));
    await keep();
    const hole = project.design!.regions.find((region) => region.feature!.hole && ofShown(region.feature, "a30"))!;
    expect(hole).toBeDefined();

    // The core's sides, so that the page's size of the step is the core's.
    const withStep = (steps: Step[]) => ({ ...project, steps, tools: [drill] });
    const askSides = async () => {
      sidesCache.ask(project.id, sidesAskedKey(project), async () => JSON.parse(mocks.wasm!.stepSides(JSON.stringify(sidesQuestion(project)))) as StepSide[]);
      await Promise.resolve();
    };
    await askSides();
    const where = stepWhereBy(sidesCache.peek(project.id, sidesAskedKey(project)), "t", project);
    expect(where.sized).not.toBe(false);
    const chosen = newStepOn("drill", [hole.id], project.design!, project.steps, DEFAULT_SETUP, where.thickness, {}, undefined, where.lie);
    if (!("step" in chosen)) throw new Error(chosen.refused);
    project = withStep([turnStep(30), { ...chosen.step, task: { ...chosen.step.task, toolId: "d" } as Step["task"] }]);
    expect(errors(project)).toEqual([]);
    await keep();
    const before = project.design!.regions.find((region) => region.id === hole.id)!;

    // Moved across the bar, as the page moves a part: the old shapes are not cut.
    const after = { ...placed, at: [60, 14] as [number, number] };
    project = { ...project, design: { ...carried(project.design!, placed, after), models: [after] } };
    expect(errors(project).join(" ")).toMatch(/found before the bar was changed, the part moved|not where the part is now/);
    // Even a drawing that did not mark them is refused by the core.
    const unmarked = { ...project, design: { ...project.design!, regions: project.design!.regions.map((r) => ({ ...r, feature: { ...r.feature!, lost: undefined } })) } };
    expect(errors(unmarked).join(" ")).toContain("are not where the part is now");

    await keep();
    const now = project.design!.regions.find((region) => region.id === hole.id)!;
    expect(now.feature!.lost).toBeUndefined();
    expect(now.outer[0][1] - before.outer[0][1]).toBeCloseTo(2 * c, 1);
    expect(errors(project)).toEqual([]);

    // Turned in its place it is another part to the eye: the step's shape is lost, not moved onto a new one.
    const turned = { ...after, turn: 90 };
    project = { ...project, design: { ...carried(project.design!, after, turned), models: [turned] } };
    await keep();
    expect(project.design!.regions.find((region) => region.id === hole.id)!.feature!.lost).toBe(true);
    expect(allShapesOf(project.design!, 1).filter((r) => !r.feature!.lost).map((r) => r.id)).not.toContain(hole.id);
    expect(errors(project).length).toBeGreaterThan(0);
  });
});
