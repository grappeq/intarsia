// What the drawing and the page of a slant say of depths, held to what the core cuts: a 60 wide, 40 thick bar turned to 30 degrees,
// with a pocket in a flat of the part picked there. The depth is below the top of the bar as it stands, not of its 40 mm.

import { describe, expect, it, vi } from "vitest";

type Files = { readFileSync(path: URL): Uint8Array; existsSync(path: URL): boolean };
const { existsSync, readFileSync }: Files = await import("node:" + "fs");
const wasmFile = new URL("../wasm/inlay_wasm_bg.wasm", import.meta.url);
const built = existsSync(wasmFile);

vi.mock("react", async (original) => {
  const react = await original<typeof import("react")>();
  return { ...react, useSyncExternalStore: <T,>(hear: (on: () => void) => () => void, get: () => T) => react.useSyncExternalStore(hear, get, get) };
});
vi.mock("../core/client", () => ({ core: { call: () => Promise.reject(new Error("no core in a test")), work: () => Promise.reject(new Error("no core in a test")), cancel: () => undefined } }));
const seen = vi.hoisted(() => ({ app: null as object | null, sides: [] as unknown[] }));
vi.mock("../state/useStepSides", () => ({ useStepSides: () => seen.sides, useSidesOf: () => seen.sides }));
vi.mock("../state/store", async (original) => {
  const store = await original<typeof import("../state/store")>();
  return { ...store, useApp: () => ({ ...store.useApp(), ...seen.app }) };
});
vi.mock("../components/PickingFor", () => ({ PickingFor: () => null }));
vi.stubGlobal("localStorage", { getItem: () => null, setItem: () => undefined });

type Wasm = typeof import("../wasm/inlay_wasm");
let wasm: Wasm;
if (built) {
  wasm = await import("../wasm/inlay_wasm");
  wasm.initSync({ module: readFileSync(wasmFile) });
}

import { renderToStaticMarkup } from "react-dom/server";
import { DesignCanvas } from "../components/DesignCanvas";
import { createAngleCalls } from "../core/angleCalls";
import type { Design, PlacedModel, Project, SeenAtAngle, Step, StepSide, Tool } from "../core/types";
import { DEFAULT_MACHINE, DEFAULT_SETUP, newProject, newStepOn } from "../state/model";
import { sidesQuestion } from "../state/sidesAsked";
import { viewChoice } from "../state/solidView";
import { stepWhereBy } from "../state/stepWhere";
import { createAngleKeeper } from "./angleShapes";
import { blockPart } from "./edgeMesh";
import { levelsOf, levelSpan } from "./levels";
import { lowPart } from "./rapid";
import { slantRotation } from "./slant";
import type { PartFace } from "./reader";
import { ofShown } from "./shapeFaces";
import { partName } from "./scaledPart";
import { shownThickness } from "./slantThickness";

// A block 30 by 20 by 10 with a pocket 4 deep, tipped 30 degrees back in its file: its flat is up with the bar turned to 30.
const [c, s] = [Math.cos(Math.PI / 6), 0.5];
const tip = ([x, y, z]: number[]): [number, number, number] => [x, y * c + z * s, -y * s + z * c];
const corners = [0, 30].flatMap((x) => [0, 20].flatMap((y) => [0, 10].map((z) => tip([x, y, z]))));
const low = [0, 1, 2].map((k) => Math.min(...corners.map((p) => p[k])));
const size = [0, 1, 2].map((k) => Math.max(...corners.map((p) => p[k])) - low[k]) as [number, number, number];
const tipped = (p: number[]) => tip(p).map((v, k) => v - low[k]) as [number, number, number];
const block = blockPart(30, 20, 10, { top: [5, 5, 20, 15, 4] });
const mesh = new Float32Array(block.mesh.length);
for (let i = 0; i < mesh.length; i += 3) mesh.set(tipped([...block.mesh.slice(i, i + 3)]), i);
const faces = block.faces.map((face) => (face.kind === "plane" ? { ...face, normal: tip(face.normal), reversed: false } : { ...face, axis: tip(face.axis), at: tipped(face.at) })) as unknown as PartFace[];
const POCKETED = { triangles: mesh, faces };

const part: PlacedModel = { id: 1, fingerprint: "0".repeat(64), name: "pocket.step", up: "+z", at: [45, 34], lift: 20, size };
const design: Design = { sourceName: "", width: 170, height: 60, scale: 1, mirror: false, layers: [{ id: 0, name: "Layer 1" }], regions: [], models: [part] };
const mill = { id: "m", name: "Ø3", kind: "flat_end", diameter: 3, shankDiameter: 3, flutes: 2, fluteLength: 25, cutting: [{ material: "hardwood", rpm: 10000, feed: 1000, plunge: 300, stepover: 1.5, stepdown: 1 }] } as unknown as Tool;
const turn: Step = { id: "t", name: "Turn", material: "hardwood", regionIds: [], task: { type: "turn", to: 30 } };

describe.skipIf(!built)("the depths said of a level on a 60 by 40 bar turned to 30 degrees", () => {
  const start: Project = {
    ...newProject("Bar"),
    base: { thickness: 40, material: "hardwood", held: "axis" } as Project["base"],
    machine: { ...DEFAULT_MACHINE, holderDiameter: 20, holderHeight: 20, spindleDiameter: 50, axis: { backY: -20, jaws: "none", chuckDiameter: 50, tailstockDiameter: 70, jawsFace: 44 } } as Project["machine"],
    tools: [mill],
    steps: [turn],
    design,
  };

  /** The project with a pocket step on the pocket's level, open; the sides the core says; and how deep the core cuts that level. */
  const made = async () => {
    let project = start;
    const calls = createAngleCalls(wasm, () => null, () => ({ part: POCKETED, setAside: false }));
    const look = createAngleKeeper(async (model, now, angle) => calls.modelFeaturesOfAngle(partName(model), model, null, now, angle).shapes);
    await Promise.all(look(project, (update) => void (project = update(project))));
    const sidesOf = (of: Project): StepSide[] => JSON.parse(wasm.stepSides(JSON.stringify(sidesQuestion(of))));
    const outline = project.design!.regions.find((region) => region.feature!.kind === "outline" && ofShown(region.feature, "a30"))!;
    const pocket = levelsOf(outline)[levelsOf(outline).length - 1];
    const where = stepWhereBy(sidesOf(project), "t", project);
    const chosen = newStepOn("pocket", [], project.design!, project.steps, DEFAULT_SETUP, where.thickness, { [outline.id]: [pocket.key!] }, undefined, where.lie);
    if (!("step" in chosen)) throw new Error(chosen.refused);
    const step: Step = { ...chosen.step, regionIds: [outline.id], task: { ...chosen.step.task, clearingToolIds: ["m"], fromModel: { levels: { [outline.id]: [pocket.key!] } } } as Step["task"] };
    const cut = { ...project, steps: [turn, step] };
    const sides = sidesOf(cut);
    const timeline = wasm.stockTimeline(JSON.stringify(cut));
    expect(JSON.parse(timeline.info).steps.flatMap((one: { errors: string[] }) => one.errors)).toEqual([]);
    timeline.free();
    const view = wasm.seenAtAngle(JSON.stringify(cut), 2, 30)!;
    const { nx, cell, start: [x0, y0] } = JSON.parse(view.info) as SeenAtAngle;
    const middle = [0, 1].map((k) => (Math.min(...pocket.outer.map((p) => p[k])) + Math.max(...pocket.outer.map((p) => p[k]))) / 2);
    // Heights are told from the top of the material as it stands: what is cut there lies that far below it.
    const depth = -view.heights[Math.floor((middle[1] - y0) / cell) * nx + Math.floor((middle[0] - x0) / cell)];
    view.free();
    return { project: cut, sides, step, outline, pocket, depth };
  };

  const draw = ({ project, sides, step }: Awaited<ReturnType<typeof made>>, said = sides) => {
    seen.sides = said;
    seen.app = { project, activeStepId: step.id };
    // The flat page was asked for: at a slant 3D is what opens.
    viewChoice.set(project.id, { pick: false });
    try {
      return renderToStaticMarkup(<DesignCanvas design={project.design!} narrow={[]} cuttable={[]} />);
    } finally {
      seen.sides = [];
      seen.app = null;
    }
  };

  it("says the depth the cut has, at every place the level is named, on the page and in the drawing behind it", async () => {
    const of = await made();
    // The bar stands 60 sin 30 + 40 cos 30 tall.
    expect(of.sides[1].size![2]).toBeCloseTo(30 + 40 * c, 3);
    const out = draw(of);
    const labels = [...out.matchAll(new RegExp(`data-level="${of.pocket.key}"[^>]*aria-label="([^"]*)"`, "g"))].map((m) => m[1]);
    // The drawing's, out of sight at a slant, and the page's.
    expect(labels).toHaveLength(2);
    for (const label of labels) {
      expect(label).not.toContain("above the stock");
      expect(Number(/Level ([\d.]+) mm down/.exec(label)![1])).toBeCloseTo(of.depth, 1);
    }
    expect(out).not.toContain("above the stock");
    // The open step's row of the level, as its card says it.
    expect(levelSpan(of.pocket, stepWhereBy(of.sides, of.step.id, of.project).thickness)).toContain(of.depth.toFixed(2).replace(/0+$/, "").replace(/\.$/, ""));
  });

  it("says no depth of a part's shape while the bar's size at the slant is not in", async () => {
    const of = await made();
    const unsized = of.sides.map(({ size: _size, ...side }) => side);
    expect(draw(of, unsized)).not.toMatch(/mm (deep|down|above the stock)/);
  });

  it("is the bar as it stands at a slant, the material as it lies at a face, and none where the slant's size is not in", async () => {
    const { project, sides } = await made();
    expect(shownThickness({ side: 2, lie: null, angle: 30 }, sides, project.design, 40)).toBeCloseTo(30 + 40 * c, 3);
    expect(shownThickness({ side: 1, lie: null }, sides, project.design, 40)).toBe(40);
    expect(shownThickness({ side: 2, lie: null, angle: 30 }, [], project.design, 40)).toBeNull();
  });
});

describe("the part that lies below the stock's top, as a cause of rapid moves", () => {
  it("is not said at a slant, where the tops of the parts as they stand are not known to the page", () => {
    const low: PlacedModel = { ...part, lift: 2, size: [30, 20, 10] };
    const step: Step = { id: "p", name: "Pocket", material: "hardwood", regionIds: [1], task: { type: "pocket", depth: 3, fromModel: {} } as Step["task"] };
    const project = { steps: [step], base: { thickness: 40 } as Project["base"], design: { ...design, models: [low], regions: [{ id: 1, outer: [[0, 0], [1, 0], [1, 1]], holes: [], feature: { model: 1, key: "a30:area@1", kind: "area", floor: 0 } }] } as Design };
    const side = { stepId: "p", side: 2, sideName: "side 2", stretch: 1, face: null, lie: null, rotation: slantRotation(30), angle: 30 } as StepSide;
    expect(lowPart(project, "p")).not.toBeNull();
    expect(lowPart(project, "p", [side])).toBeNull();
  });
});
