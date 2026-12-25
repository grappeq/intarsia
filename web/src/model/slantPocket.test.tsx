// A pocket in a flat at 30 degrees, picked on the page of 30 degrees as a user picks it (its level of the part's outline) and built
// by the core where the page's copy of it is built.

import { describe, expect, it, vi } from "vitest";

type Files = { readFileSync(path: URL): Uint8Array; existsSync(path: URL): boolean };
const { existsSync, readFileSync }: Files = await import("node:" + "fs");
const wasmFile = new URL("../wasm/inlay_wasm_bg.wasm", import.meta.url);
const built = existsSync(wasmFile);

vi.mock("react", async (original) => {
  const react = await original<typeof import("react")>();
  return { ...react, useSyncExternalStore: <T,>(hear: (on: () => void) => () => void, get: () => T) => react.useSyncExternalStore(hear, get, get) };
});
vi.mock("../core/client", () => ({ core: { call: () => Promise.reject(new Error("no core in a test")) } }));
const seen = vi.hoisted(() => ({ app: null as object | null }));
vi.mock("../state/store", async (original) => {
  const store = await original<typeof import("../state/store")>();
  return { ...store, useApp: () => ({ ...store.useApp(), ...seen.app }) };
});

type Wasm = typeof import("../wasm/inlay_wasm");
let wasm: Wasm;
if (built) {
  wasm = await import("../wasm/inlay_wasm");
  wasm.initSync({ module: readFileSync(wasmFile) });
}

import { renderToStaticMarkup } from "react-dom/server";
import { EdgePage, shapeOnPage, wholeOnPage } from "../components/EdgePage";
import { createAngleCalls } from "../core/angleCalls";
import type { Design, PlacedModel, Project, SeenAtAngle, Step, StepSide, Tool } from "../core/types";
import { DEFAULT_MACHINE, DEFAULT_SETUP, newProject, newStepOn } from "../state/model";
import { sidesQuestion } from "../state/sidesAsked";
import { stepWhereBy } from "../state/stepWhere";
import { initial, reducer, type AppState } from "../state/store";
import { slantSize } from "./edgeView";
import { createAngleKeeper } from "./angleShapes";
import { blockPart } from "./edgeMesh";
import { levelsOf } from "./levels";
import type { PartFace } from "./reader";
import { ofShown } from "./shapeFaces";
import { partName } from "./scaledPart";

// A block 30 by 20 by 10, tipped 30 degrees back in its file: its flat is up with the bar turned to 30.
const [c, s] = [Math.cos(Math.PI / 6), 0.5];
const tip = ([x, y, z]: number[]): [number, number, number] => [x, y * c + z * s, -y * s + z * c];
const corners = [0, 30].flatMap((x) => [0, 20].flatMap((y) => [0, 10].map((z) => tip([x, y, z]))));
const low = [0, 1, 2].map((k) => Math.min(...corners.map((p) => p[k])));
const size = [0, 1, 2].map((k) => Math.max(...corners.map((p) => p[k])) - low[k]) as [number, number, number];
const tipped = (p: number[]) => tip(p).map((v, k) => v - low[k]) as [number, number, number];
const tippedBlock = (top: Parameters<typeof blockPart>[3]["top"]) => {
  const block = blockPart(30, 20, 10, { top });
  const mesh = new Float32Array(block.mesh.length);
  for (let i = 0; i < mesh.length; i += 3) mesh.set(tipped([...block.mesh.slice(i, i + 3)]), i);
  const faces = block.faces.map((face) => (face.kind === "plane" ? { ...face, normal: tip(face.normal), reversed: false } : { ...face, axis: tip(face.axis), at: tipped(face.at) })) as unknown as PartFace[];
  return { triangles: mesh, faces };
};
/** With a pocket 4 deep in its top, and with a round hole of 4 mm, 5 deep. */
const POCKETED = tippedBlock([5, 5, 20, 15, 4]);
const HOLED = tippedBlock([15, 10, 2, 5]);

const part: PlacedModel = { id: 1, fingerprint: "0".repeat(64), name: "pocket.step", up: "+z", at: [60, 10], lift: 6, size };
const design: Design = { sourceName: "", width: 185, height: 44, scale: 1, mirror: false, layers: [{ id: 0, name: "Layer 1" }], regions: [], models: [part] };
const mill = { id: "m", name: "Ø3", kind: "flat_end", diameter: 3, shankDiameter: 3, flutes: 2, fluteLength: 45, cutting: [{ material: "hardwood", rpm: 10000, feed: 1000, plunge: 300, stepover: 1.5, stepdown: 1 }] } as unknown as Tool;
const turn: Step = { id: "t", name: "Turn", material: "hardwood", regionIds: [], task: { type: "turn", to: 30 } };

describe.skipIf(!built)("a pocket in a flat at 30 degrees, picked on the page of 30 degrees", () => {
  const made = newProject("Bar");
  const start: Project = {
    ...made,
    base: { thickness: 40, material: "hardwood", held: "axis", inChuck: 15, tailstock: false } as Project["base"],
    machine: { ...DEFAULT_MACHINE, holderDiameter: 20, holderHeight: 20, spindleDiameter: 50, axis: { axisBelowTop: 80, backY: -20, jaws: "none", chuckDiameter: 50, tailstockDiameter: 70, jawsFace: 44 } } as Project["machine"],
    tools: [mill],
    steps: [turn],
    design,
  };

  const written = async (of: typeof POCKETED) => {
    let project = start;
    const calls = createAngleCalls(wasm, () => null, () => ({ part: of, setAside: false }));
    const look = createAngleKeeper(async (model, now, angle) => calls.modelFeaturesOfAngle(partName(model), model, null, now, angle).shapes);
    await Promise.all(look(project, (update) => void (project = update(project))));
    return project;
  };
  const found = async () => {
    const project = await written(POCKETED);
    const outline = project.design!.regions.find((region) => region.feature!.kind === "outline" && ofShown(region.feature, "a30"))!;
    const levels = levelsOf(outline);
    // The pocket's floor is the lower of the two: the flat at 30 degrees round it is the other.
    return { project, outline, flat: levels[0], pocket: levels[levels.length - 1] };
  };
  const sides = (project: Project): StepSide[] => JSON.parse(wasm.stepSides(JSON.stringify(sidesQuestion(project))));
  const page = (project: Project) => sides(project)[0].size!;
  const draw = (project: Project, app: Partial<AppState>) => {
    const [w, h, t] = page(project);
    seen.app = { project, ...app };
    try {
      return renderToStaticMarkup(<EdgePage design={project.design!} face="top" slant={{ angle: 30, size: [w, h, t] }} />);
    } finally {
      seen.app = null;
    }
  };

  it("draws the pocket's level to be picked, with nothing open and with a pocket step, and not with a drilling", async () => {
    const { project, pocket } = await found();
    expect(draw(project, {})).toContain(`data-level="${pocket.key}"`);
    expect(draw(project, {})).toContain("level-edge");
    const open = (type: "pocket" | "drill") => {
      const made = newStepOn(type, [], project.design!, project.steps, DEFAULT_SETUP, page(project)[2]);
      if (!("step" in made)) throw new Error(made.refused);
      return draw({ ...project, steps: [turn, made.step] }, { activeStepId: made.step.id });
    };
    expect(open("pocket")).toContain(`data-level="${pocket.key}"`);
    expect(open("drill")).not.toContain("data-level");
  });

  it("has the hole over the outline and its levels, and a drilling takes it by a click", async () => {
    const project = await written(HOLED);
    const hole = project.design!.regions.find((region) => region.feature!.hole && ofShown(region.feature, "a30"))!;
    const drawn = draw(project, {});
    expect(drawn.lastIndexOf("data-level=")).toBeGreaterThan(0);
    expect(drawn.indexOf(`data-region="${hole.id}"`)).toBeGreaterThan(drawn.lastIndexOf("data-level="));
    const drill = { id: "m", name: "Drill 4", kind: "drill", diameter: 4, shankDiameter: 4, flutes: 2, tipAngle: 118, fluteLength: 45, cutting: mill.cutting } as unknown as Tool;
    const made = newStepOn("drill", [], project.design!, project.steps, DEFAULT_SETUP, page(project)[2]);
    if (!("step" in made)) throw new Error(made.refused);
    const open = { ...made.step, task: { ...made.step.task, toolId: "m" } as Step["task"] };
    const state = reducer({ ...initial, ready: true, project: { ...project, steps: [turn, open], tools: [drill] }, machine: project.machine!, tools: [drill], activeStepId: open.id }, { type: "clickRegion", id: hole.id });
    expect(state.project.steps[1].regionIds).toEqual([hole.id]);
    const timeline = wasm.stockTimeline(JSON.stringify(state.project));
    expect(JSON.parse(timeline.info).steps.flatMap((one: { errors: string[] }) => one.errors)).toEqual([]);
    timeline.free();
  });

  it("builds a pocket step made from the level picked with nothing open, at its place and to its floor", async () => {
    const { project, outline, flat, pocket } = await found();
    const state = reducer({ ...initial, ready: true, project, machine: project.machine!, tools: [mill] }, { type: "clickLevel", shape: outline.id, key: pocket.key! });
    expect(state.selectedLevels).toEqual({ [outline.id]: [pocket.key] });
    const where = stepWhereBy(sides(project), "t", project);
    const chosen = newStepOn("pocket", [...state.selection], project.design!, project.steps, DEFAULT_SETUP, where.thickness, state.selectedLevels, undefined, where.lie);
    if (!("step" in chosen)) throw new Error(chosen.refused);
    const step = { ...chosen.step, task: { ...chosen.step.task, clearingToolIds: ["m"] } as Step["task"] };
    const cut = { ...project, steps: [turn, step] };
    const timeline = wasm.stockTimeline(JSON.stringify(cut));
    expect(JSON.parse(timeline.info).steps.flatMap((one: { errors: string[] }) => one.errors)).toEqual([]);
    const view = wasm.seenAtAngle(JSON.stringify(cut), 2, 30)!;
    const { nx, ny, cell, start: [x0, y0], thickness } = JSON.parse(view.info) as SeenAtAngle;
    const heights = view.heights;
    // Heights are told from the top of the material as it lies.
    const height = (x: number, y: number) => thickness + heights[Math.floor((y - y0) / cell) * nx + Math.floor((x - x0) / cell)];
    expect(heights.length).toBe(nx * ny);
    const middle = (ring: readonly (readonly [number, number])[]) => [0, 1].map((k) => (Math.min(...ring.map((p) => p[k])) + Math.max(...ring.map((p) => p[k]))) / 2);
    const [px, py] = middle(pocket.outer);
    expect(height(px, py)).toBeCloseTo(pocket.floor, 1);
    // Beside the pocket, on the flat round it, the material is as high as before.
    expect(height(Math.min(...pocket.outer.map((p) => p[0])) - 2, py)).toBeGreaterThan(flat.floor - 0.05);
    expect(flat.floor).toBeCloseTo(pocket.floor + 4, 1);
    timeline.free();
    view.free();
  });

  it("builds a pocket step that is open when the level is clicked", async () => {
    const { project, outline, pocket } = await found();
    const empty = newStepOn("pocket", [], project.design!, project.steps, DEFAULT_SETUP, page(project)[2]);
    if (!("step" in empty)) throw new Error(empty.refused);
    const open = { ...empty.step, task: { ...empty.step.task, clearingToolIds: ["m"] } as Step["task"] };
    const state = reducer({ ...initial, ready: true, project: { ...project, steps: [turn, open] }, machine: project.machine!, tools: [mill], activeStepId: open.id }, { type: "clickLevel", shape: outline.id, key: pocket.key! });
    expect(state.project.steps[1].regionIds).toEqual([outline.id]);
    const timeline = wasm.stockTimeline(JSON.stringify(state.project));
    expect(JSON.parse(timeline.info).steps.flatMap((one: { errors: string[] }) => one.errors)).toEqual([]);
    timeline.free();
  });
});

describe("an edge's page", () => {
  it("draws an outline's levels too, to be picked", () => {
    const ring = (x: number, y: number, w: number, h: number): [number, number][] => [[x, y], [x + w, y], [x + w, y + h], [x, y + h]];
    const areas = [
      { key: "front:area@1", outer: ring(10, 2, 20, 8), floor: 12 },
      { key: "front:area@2", outer: ring(12, 3, 5, 4), top: 12, floor: 8 },
    ];
    const made = newProject("Edge");
    const drawing: Design = { ...design, regions: [{ id: 3, outer: ring(10, 2, 20, 8), holes: [], feature: { model: 1, key: "front:outline@1", kind: "outline", floor: 0, areas } }] };
    seen.app = { project: { ...made, design: drawing } };
    try {
      const out = renderToStaticMarkup(<EdgePage design={drawing} face="front" />);
      expect(out).toContain('data-level="front:area@1"');
      expect(out).toContain('data-level="front:area@2"');
      expect(out).toContain("level-edge");
    } finally {
      seen.app = null;
    }
  });
});

describe("the footer of a slant's page", () => {
  it("rounds as the heading does, to a tenth", () => {
    expect(slantSize([120, 44.641016, 37.32], "rectangular")).toBe("120 mm long, 44.6 wide, 37.3 tall as it stands");
  });
});

describe("shapes on a page that are lines, and the part taken whole", () => {
  const ring: [number, number][] = [[0, 0], [20, 0], [20, 10], [0, 10]];
  const of = (id: number, key: string, kind: string, more: object = {}) => ({ id, outer: ring, holes: [], feature: { model: 1, key, kind, floor: 0, ...more } }) as unknown as Design["regions"][number];

  it("draws a bevel along part of a rim as a line, so that nothing under it is covered", () => {
    const stretch = shapeOnPage(of(2, "a30:edge@1", "edge", { edge: { along: [0, 1] } }), 10);
    expect(stretch.line).toBe(true);
    expect(stretch.d.endsWith("Z")).toBe(false);
    expect(shapeOnPage(of(1, "a30:outline@1", "outline"), 10).line).toBe(false);
  });

  it("takes the outline of the page's own shapes, and none where the page shows none", () => {
    const shown = [of(3, "front:hole@1", "area"), of(4, "front:outline@1", "outline")];
    expect(wholeOnPage(shown, 3)).toBe(4);
    expect(wholeOnPage([shown[0]], 3)).toBeNull();
  });
});
