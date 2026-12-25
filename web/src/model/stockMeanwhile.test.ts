// A part scaled, given a new file or turned, while the stock's size, how it is held or the turns of the list change under it: the
// shapes found of its underside and its edges are the old stock's, and none is written. With a core that is made up, over the
// app's own reducer.

import { describe, expect, it, vi } from "vitest";

vi.mock("../core/client", () => ({ core: { call: () => Promise.reject(new Error("no core in a test")) } }));

import type { FoundShape, PlacedModel, Project, Ring, Step } from "../core/types";
import { newProject } from "../state/model";
import { initial, reducer, type Action, type AppState } from "../state/store";
import { withFeatures } from "./features";
import type { Found } from "./notes";
import type { ReadPart } from "./reader";
import { replaceModel, type Replacing } from "./replace";
import { scaleOf } from "./scaledPart";
import { scalePart, type Scaling } from "./scalePart";
import { turnPart, type Turning } from "./turnPart";

const part: PlacedModel = { id: 1, fingerprint: "a".repeat(64), name: "bracket.step", up: "+z", at: [20, 30], size: [80, 60, 12] };
const ring: Ring = [[20, 30], [100, 30], [90, 90]];
const turn = (id: string, extra: object) => ({ id, name: id, material: "hardwood", regionIds: [], task: { type: "turn", about: "x", angle: 180, ...extra } }) as Step;
const OVER = turn("over", {});
const EDGE = turn("edge", { angle: 90 });
/** What the core finds: the underside's floor is counted from the other face, so it hangs on the thickness. */
const shapesOf = (project: Project): FoundShape[] => [
  { outer: ring, holes: [], feature: { model: 1, key: "outline@0", kind: "outline", floor: 0 } },
  ...(project.steps.length > 0 ? [{ outer: ring, holes: [], feature: { model: 1, key: "bottom:area@1", kind: "area" as const, floor: project.base.thickness - 5 } }] : []),
];
const read = (scale = 1): ReadPart => ({ triangles: new Float32Array(9), size: [80 * scale, 60 * scale, 12 * scale], bodies: 1, kinds: {} });

type Update = (p: Project) => Project;
const WAYS = ["scaled", "replaced", "turned"] as const;

/** An app with the part and `steps`, where `meanwhile` is done once the core has found the shapes; `run` does one of the three to it. */
function open(steps: Step[], meanwhile?: Update, base: Partial<Project["base"]> = {}) {
  const blank = newProject("Bracket");
  let project: Project = { ...blank, base: { ...blank.base, thickness: 20, ...base }, steps, design: { sourceName: "", width: 200, height: 150, scale: 1, mirror: false, regions: [], models: [part] } };
  project = { ...project, design: withFeatures(project.design!, 1, shapesOf(project), []) };
  let state: AppState = { ...initial, ready: true, project };
  const send = (update: Update) => void (state = reducer(state, { type: "updateProject", update } as Action));
  const find = async (): Promise<Found> => {
    const shapes = shapesOf(state.project);
    if (meanwhile) send(meanwhile);
    return { shapes, notes: [] };
  };
  const base2 = {
    project: () => state.project,
    change: async (update: Update) => (state = reducer(state, { type: "editDrawing", update } as Action)).project,
    partOf: async (of: { scale?: number }) => read(scaleOf(of)),
    features: find,
  };
  const same = (old: unknown[]) => old.map((_, i) => i);
  const scaling: Scaling = {
    ...base2,
    scaled: async (model, _b, after, scale, about) => ({ placed: { ...model, scale, size: after.size }, about }),
    match: async (_p, old) => ({ shapes: old, matches: same(old), levels: old.map(() => []) }),
  };
  const replacing: Replacing = {
    ...base2,
    fingerprintOf: async () => "b".repeat(64),
    read: async (of) => read(of.scale),
    keep: async () => undefined,
    lookAgain: () => undefined,
    refit: async (placed) => placed,
    match: async (old) => same(old),
    carryLevels: async (picked) => picked,
  };
  const turning: Turning = { ...base2, find: async () => (await find()).shapes, turned: async (model, _angles, about) => ({ placed: { ...model, tilt: [30, 0] }, about }) };
  const run = {
    scaled: () => scalePart(scaling, 1, 2, [60, 60, 0]),
    replaced: () => replaceModel({ name: "new.step", bytes: new Uint8Array(1) }, 1, replacing),
    turned: () => turnPart(turning, 1, [30, 0, 0], [60, 60, 0]),
  };
  return { run, send, now: () => state.project };
}

const thicker: Update = (p) => ({ ...p, base: { ...p.base, thickness: 26 } });
const wider: Update = (p) => ({ ...p, design: { ...p.design!, width: 220 } });
const round: Update = (p) => ({ ...p, base: { ...p.base, bar: "round" } });
const renamed: Update = (p) => ({ ...p, name: "Another name", base: { ...p.base, material: "aluminium", color: "#112233" } });

describe.each(WAYS)("a part %s while the stock or the turns change", (way) => {
  it.each([
    ["the stock made thicker, turned over", [OVER], thicker, {}],
    ["the stock made wider, stood on an edge", [EDGE], wider, {}],
    ["a turn over put in", [], (p: Project) => ({ ...p, steps: [OVER] }), {}],
    ["the turn over taken out", [OVER], (p: Project) => ({ ...p, steps: [] }), {}],
    ["the turn over made one onto an edge", [OVER], (p: Project) => ({ ...p, steps: [EDGE] }), {}],
    ["the bar made round, at a slant", [turn("slant", { angle: 0, to: 30 })], round, { held: "axis" }],
    ["the bar laid on the bed", [turn("slant", { angle: 0, to: 30 })], (p: Project) => ({ ...p, steps: [], base: { ...p.base, held: "bed" as const } }), { held: "axis" }],
  ] as [string, Step[], Update, Partial<Project["base"]>][])("is left as it is: %s", async (_name, steps, meanwhile, base) => {
    const app = open(steps, meanwhile, base);
    // The same change with nothing under way: the shapes are what the store makes of them for it, and none is of the late answer.
    const still = open(steps, meanwhile, base);
    still.send(meanwhile);
    const got = await app.run[way]();
    expect(got.how).toBe("dropped");
    expect(app.now().design!.models).toEqual([part]);
    expect(app.now().design!.regions).toEqual(still.now().design!.regions);
    if (way === "replaced") expect((got as { text: string }).text).toContain("the stock or the turns were changed meanwhile: it was not replaced");
  });

  it.each([
    ["nothing changed", [OVER], undefined],
    ["the stock thicker, with no side seen but the first", [], thicker],
    ["the stock wider, turned over, whose heights hang on the thickness alone", [OVER], wider],
    ["a name, a material and a colour", [OVER], renamed],
    ["another step put in", [OVER], (p: Project) => ({ ...p, steps: [...p.steps, turn("again", { angle: 0 })] })],
  ] as [string, Step[], Update | undefined][])("is made all the same: %s", async (_name, steps, meanwhile) => {
    const app = open(steps, meanwhile);
    expect((await app.run[way]()).how).toBe(way === "turned" ? "written" : way);
  });
});
